//! The players' picks in Postgres. A pick names its category and nominee by ID; the ballot speaks in keys.

use application::storage::{BallotStore, CurrentBallot, PickWrite, PickWriteOutcome, StorageError};
use domain::ballot::{Ballot, PickKind};
use domain::player::PlayerId;
use domain::season::{CategoryKey, NomineeKey, Season};

use super::season::read_season;
use super::{PostgresStorage, storage_error};

impl BallotStore for PostgresStorage {
    #[tracing::instrument(
        name = "postgres.ballot.read",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn read_ballot(&self, player: PlayerId) -> Result<Option<CurrentBallot>, StorageError> {
        // One snapshot, so an import committing meanwhile is read whole or not at all.
        let mut transaction = self
            .database
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .await
            .map_err(storage_error)?;
        let Some(ceremony) = sqlx::query_scalar!("SELECT max(ceremony) FROM seasons")
            .fetch_one(&mut *transaction)
            .await
            .map_err(storage_error)?
        else {
            return Ok(None);
        };
        let rows = sqlx::query!(
            "SELECT categories.key AS category, picks.kind, nominees.key AS nominee
             FROM picks
             JOIN categories ON categories.id = picks.category_id
             JOIN nominees ON nominees.id = picks.nominee_id
             WHERE picks.player_id = $1 AND categories.ceremony = $2",
            player.value(),
            ceremony
        )
        .fetch_all(&mut *transaction)
        .await
        .map_err(storage_error)?;
        transaction.commit().await.map_err(storage_error)?;

        let mut ballot = Ballot::default();
        for row in rows {
            ballot.write(
                CategoryKey::parse(&row.category).map_err(storage_error)?,
                pick_kind(&row.kind)?,
                Some(NomineeKey::parse(&row.nominee).map_err(storage_error)?),
            );
        }
        Ok(Some(CurrentBallot {
            ceremony: u32::try_from(ceremony).map_err(storage_error)?,
            ballot,
        }))
    }

    #[tracing::instrument(
        name = "postgres.ballot.write_pick",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn write_pick<Refusal: Send>(
        &self,
        player: PlayerId,
        write: &PickWrite,
        decide: impl FnOnce(&Season) -> Result<(), Refusal> + Send,
    ) -> Result<PickWriteOutcome<Refusal>, StorageError> {
        let mut transaction = self.database.begin().await.map_err(storage_error)?;
        // The import locks this row for update while it writes; a share lock waits for it, and holds it off.
        let Some(ceremony) =
            sqlx::query_scalar!("SELECT ceremony FROM seasons ORDER BY ceremony DESC LIMIT 1 FOR SHARE")
                .fetch_optional(&mut *transaction)
                .await
                .map_err(storage_error)?
        else {
            return Ok(PickWriteOutcome::NoSeason);
        };
        let season = read_season(&mut transaction, ceremony)
            .await?
            .ok_or_else(|| storage_error("the locked season was not there to read"))?;
        if let Err(refusal) = decide(&season) {
            // At once, so the share lock holds an import back no longer than needed.
            transaction.rollback().await.map_err(storage_error)?;
            return Ok(PickWriteOutcome::Refused(refusal));
        }
        let kind = kind_name(write.kind);
        match &write.nominee {
            Some(nominee) => {
                let written = sqlx::query!(
                    "INSERT INTO picks (player_id, category_id, kind, nominee_id)
                     SELECT $1, categories.id, $3, nominees.id
                     FROM categories JOIN nominees ON nominees.category_id = categories.id
                     WHERE categories.ceremony = $2 AND categories.key = $4 AND nominees.key = $5
                     ON CONFLICT (player_id, category_id, kind) DO UPDATE SET nominee_id = EXCLUDED.nominee_id",
                    player.value(),
                    ceremony,
                    kind,
                    write.category.as_str(),
                    nominee.as_str()
                )
                .execute(&mut *transaction)
                .await
                .map_err(storage_error)?;
                if written.rows_affected() != 1 {
                    return Err(storage_error("the allowed pick named no stored nominee"));
                }
            }
            None => {
                sqlx::query!(
                    "DELETE FROM picks USING categories
                     WHERE picks.category_id = categories.id
                       AND picks.player_id = $1 AND categories.ceremony = $2 AND picks.kind = $3 AND categories.key = $4",
                    player.value(),
                    ceremony,
                    kind,
                    write.category.as_str()
                )
                .execute(&mut *transaction)
                .await
                .map_err(storage_error)?;
            }
        }
        transaction.commit().await.map_err(storage_error)?;
        Ok(PickWriteOutcome::Written)
    }
}

/// The `kind` column's name for a pick kind (the `picks_kind_is_known` constraint).
fn kind_name(kind: PickKind) -> &'static str {
    match kind {
        PickKind::WillWin => "will_win",
        PickKind::ShouldWin => "should_win",
    }
}

fn pick_kind(stored: &str) -> Result<PickKind, StorageError> {
    match stored {
        "will_win" => Ok(PickKind::WillWin),
        "should_win" => Ok(PickKind::ShouldWin),
        other => Err(storage_error(format!("a pick of kind `{other}`"))),
    }
}
