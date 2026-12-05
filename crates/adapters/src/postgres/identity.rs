//! Players, their sessions and the blocked Google accounts in Postgres.

use std::error::Error;

use application::session_token::SessionTokenHash;
use application::storage::{
    AddOrRefreshPlayerError, BlockedAccount, BlockedAccountStore, DeleteAndBlockError, ListedPlayer, PlayerStore,
    SessionStore, StorageError, StoreDisplayNameError,
};
use domain::player::{DisplayName, Player, PlayerId, PlayerName, VerifiedIdentity};
use domain::time::UtcInstant;
use sqlx::types::time::OffsetDateTime;
use sqlx::{Postgres, Transaction};

use super::PostgresStorage;
use crate::telemetry;

/// Turns a failure into the port's error. It logs the failure, once, and marks the span of the storage call
/// as failed, so a trace shows which statement it was. Call it inside that span.
fn storage_error(cause: impl Into<Box<dyn Error + Send + Sync>>) -> StorageError {
    let error = StorageError::from(cause.into());
    tracing::error!(error = &error as &dyn Error, "storage failed");
    telemetry::mark_current_span_failed(&error.to_string());
    error
}

/// Postgres keeps microseconds, so every instant the application writes comes back unchanged.
fn timestamp(instant: UtcInstant) -> Result<OffsetDateTime, StorageError> {
    let nanos = i128::from(instant.millis_since_epoch()) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos).map_err(storage_error)
}

/// The instant a stored timestamp names, to the millisecond, as the application wrote it.
fn instant(stored: OffsetDateTime) -> Result<UtcInstant, StorageError> {
    let millis = i64::try_from(stored.unix_timestamp_nanos() / 1_000_000).map_err(storage_error)?;
    Ok(UtcInstant::from_millis_since_epoch(millis))
}

impl PlayerStore for PostgresStorage {
    #[tracing::instrument(
        name = "postgres.player.add_or_refresh",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn add_or_refresh_player(
        &self,
        identity: &VerifiedIdentity,
        now: UtcInstant,
    ) -> Result<PlayerId, AddOrRefreshPlayerError> {
        let created_at = timestamp(now)?;
        let mut transaction = self.database.begin().await.map_err(storage_error)?;
        lock_account(&mut transaction, identity.subject()).await?;
        let blocked = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM blocked_accounts WHERE google_subject = $1) AS "blocked!""#,
            identity.subject()
        )
        .fetch_one(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if blocked {
            return Err(AddOrRefreshPlayerError::Blocked);
        }
        let player = sqlx::query_scalar!(
            "INSERT INTO players (google_subject, email, suggested_name, created_at)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT ON CONSTRAINT players_google_subject_unique DO UPDATE SET email = EXCLUDED.email
             RETURNING id",
            identity.subject(),
            identity.email(),
            identity.name(),
            created_at,
        )
        .fetch_one(&mut *transaction)
        .await
        .map_err(storage_error)?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(PlayerId::new(player))
    }

    #[tracing::instrument(
        name = "postgres.player.set_display_name",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn set_display_name(&self, player: PlayerId, name: &DisplayName) -> Result<(), StoreDisplayNameError> {
        let updated = sqlx::query!(
            "UPDATE players SET display_name = $2, display_name_key = $3, suggested_name = NULL WHERE id = $1",
            player.value(),
            name.as_str(),
            name.uniqueness_key(),
        )
        .execute(&self.database)
        .await;
        match updated {
            Ok(done) if done.rows_affected() == 0 => Err(StoreDisplayNameError::NoSuchPlayer),
            Ok(_) => Ok(()),
            // A refusal the player can act on, not a failure: nothing is logged.
            Err(sqlx::Error::Database(refusal)) if refusal.constraint() == Some(DISPLAY_NAME_KEY_UNIQUE) => {
                Err(StoreDisplayNameError::Taken)
            }
            Err(failure) => Err(storage_error(failure).into()),
        }
    }

    /// Every foreign key to `players` cascades or nulls on delete, so one statement removes the player's references.
    #[tracing::instrument(
        name = "postgres.player.delete",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn delete_player(&self, player: PlayerId) -> Result<(), StorageError> {
        sqlx::query!("DELETE FROM players WHERE id = $1", player.value())
            .execute(&self.database)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    #[tracing::instrument(
        name = "postgres.player.list",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn list_players(&self) -> Result<Vec<ListedPlayer>, StorageError> {
        let rows =
            sqlx::query!("SELECT id, email, display_name, created_at FROM players ORDER BY created_at DESC, id DESC")
                .fetch_all(&self.database)
                .await
                .map_err(storage_error)?;
        rows.into_iter()
            .map(|row| {
                Ok(ListedPlayer {
                    id: PlayerId::new(row.id),
                    email: row.email,
                    display_name: row
                        .display_name
                        .map(|chosen| DisplayName::parse(&chosen).map_err(storage_error))
                        .transpose()?,
                    joined_at: instant(row.created_at)?,
                })
            })
            .collect()
    }

    /// The player's row goes, and every row that references it with it, as `delete_player` says;
    /// the block is written from what the deleted row held, in the same transaction.
    #[tracing::instrument(
        name = "postgres.player.delete_and_block",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn delete_and_block_player(&self, player: PlayerId, now: UtcInstant) -> Result<(), DeleteAndBlockError> {
        let removed_at = timestamp(now)?;
        let mut transaction = self.database.begin().await.map_err(storage_error)?;
        let Some(subject) = sqlx::query_scalar!("SELECT google_subject FROM players WHERE id = $1", player.value())
            .fetch_optional(&mut *transaction)
            .await
            .map_err(storage_error)?
        else {
            return Err(DeleteAndBlockError::NoSuchPlayer);
        };
        lock_account(&mut transaction, &subject).await?;
        // Another removal may have taken the player while this one waited for the lock.
        let Some(deleted) = sqlx::query!(
            "DELETE FROM players WHERE id = $1 RETURNING google_subject, email",
            player.value()
        )
        .fetch_optional(&mut *transaction)
        .await
        .map_err(storage_error)?
        else {
            return Err(DeleteAndBlockError::NoSuchPlayer);
        };
        // A blocked account cannot be added again, as the lock makes sure, so its subject is blocked at most once.
        sqlx::query!(
            "INSERT INTO blocked_accounts (google_subject, email, removed_at) VALUES ($1, $2, $3)",
            deleted.google_subject,
            deleted.email,
            removed_at,
        )
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(())
    }
}

impl BlockedAccountStore for PostgresStorage {
    #[tracing::instrument(
        name = "postgres.blocked_account.list",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn list_blocked_accounts(&self) -> Result<Vec<BlockedAccount>, StorageError> {
        let rows = sqlx::query!("SELECT email, removed_at FROM blocked_accounts ORDER BY removed_at DESC, email")
            .fetch_all(&self.database)
            .await
            .map_err(storage_error)?;
        rows.into_iter()
            .map(|row| {
                Ok(BlockedAccount {
                    email: row.email,
                    removed_at: instant(row.removed_at)?,
                })
            })
            .collect()
    }
}

/// Holds the lock on the Google account keyed by `subject` until `transaction` ends.
///
/// Adding or refreshing a player and removing one take it before they read the account's state, so a sign-in
/// never adds back a player whose removal is under way, and both take it before any row lock, so neither waits
/// on the other in a cycle. It is a transaction-scoped advisory lock, on a 64-bit hash of the subject:
/// two subjects that share a hash only wait for each other.
async fn lock_account(transaction: &mut Transaction<'_, Postgres>, subject: &str) -> Result<(), StorageError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(subject)
        .execute(&mut **transaction)
        .await
        .map_err(storage_error)?;
    Ok(())
}

/// The unique index on the display name's uniqueness key (migration `20261120200000_identity.sql`).
const DISPLAY_NAME_KEY_UNIQUE: &str = "players_display_name_key_unique";

impl SessionStore for PostgresStorage {
    #[tracing::instrument(
        name = "postgres.session.start",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn start_session(
        &self,
        token_hash: &SessionTokenHash,
        player: PlayerId,
        now: UtcInstant,
    ) -> Result<(), StorageError> {
        sqlx::query!(
            "INSERT INTO sessions (token_hash, player_id, last_used_at) VALUES ($1, $2, $3)",
            token_hash.as_bytes().as_slice(),
            player.value(),
            timestamp(now)?,
        )
        .execute(&self.database)
        .await
        .map_err(storage_error)?;
        Ok(())
    }

    #[tracing::instrument(
        name = "postgres.session.use",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn use_session(
        &self,
        token_hash: &SessionTokenHash,
        now: UtcInstant,
        live_if_used_after: UtcInstant,
        record_if_used_before: UtcInstant,
    ) -> Result<Option<Player>, StorageError> {
        let Some(row) = sqlx::query!(
            "SELECT players.id, players.email, players.display_name, players.suggested_name,
                    sessions.last_used_at < $3 AS \"stale!\"
             FROM sessions JOIN players ON players.id = sessions.player_id
             WHERE sessions.token_hash = $1 AND sessions.last_used_at > $2",
            token_hash.as_bytes().as_slice(),
            timestamp(live_if_used_after)?,
            timestamp(record_if_used_before)?,
        )
        .fetch_optional(&self.database)
        .await
        .map_err(storage_error)?
        else {
            return Ok(None);
        };
        if row.stale {
            // A sign-out between the read and this write leaves nothing to update, and the request still ends.
            // Of two requests that both read a stale use, the later instant stays, whichever writes last.
            sqlx::query!(
                "UPDATE sessions SET last_used_at = $2 WHERE token_hash = $1 AND last_used_at < $2",
                token_hash.as_bytes().as_slice(),
                timestamp(now)?,
            )
            .execute(&self.database)
            .await
            .map_err(storage_error)?;
        }

        let name = match row.display_name {
            Some(chosen) => PlayerName::Chosen(DisplayName::parse(&chosen).map_err(storage_error)?),
            None => PlayerName::NotChosen {
                suggested: row.suggested_name,
            },
        };
        Ok(Some(Player {
            id: PlayerId::new(row.id),
            email: row.email,
            name,
        }))
    }

    #[tracing::instrument(
        name = "postgres.session.purge_ended",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn purge_ended_sessions(&self, live_if_used_after: UtcInstant) -> Result<(), StorageError> {
        sqlx::query!(
            "DELETE FROM sessions WHERE last_used_at <= $1",
            timestamp(live_if_used_after)?
        )
        .execute(&self.database)
        .await
        .map_err(storage_error)?;
        Ok(())
    }

    #[tracing::instrument(
        name = "postgres.session.end",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn end_session(&self, token_hash: &SessionTokenHash) -> Result<(), StorageError> {
        sqlx::query!(
            "DELETE FROM sessions WHERE token_hash = $1",
            token_hash.as_bytes().as_slice()
        )
        .execute(&self.database)
        .await
        .map_err(storage_error)?;
        Ok(())
    }

    #[tracing::instrument(
        name = "postgres.session.end_all_of_player",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn end_sessions_of(&self, player: PlayerId) -> Result<(), StorageError> {
        sqlx::query!("DELETE FROM sessions WHERE player_id = $1", player.value())
            .execute(&self.database)
            .await
            .map_err(storage_error)?;
        Ok(())
    }
}
