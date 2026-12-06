//! The seasons in Postgres: their films, categories and nominees, written only by the import (spec rule 4.1.3).

use std::collections::BTreeMap;

use application::storage::{SeasonStore, SeasonWithResults, SeasonWrite, StorageError, StoredSeason};
use domain::season::{Category, CategoryKey, Film, FilmKey, Lead, Nominee, NomineeKey, Season};
use domain::seed_diff::{NomineeUse, Usage};
use sqlx::{PgConnection, Postgres, Transaction};

use super::{PostgresStorage, instant, storage_error, timestamp};
use crate::calendar_date::{calendar_date, date};

impl SeasonStore for PostgresStorage {
    #[tracing::instrument(
        name = "postgres.season.import",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn import_season<Outcome: Send>(
        &self,
        incoming: &Season,
        decide: impl FnOnce(Option<StoredSeason>) -> (SeasonWrite, Outcome) + Send,
    ) -> Result<Outcome, StorageError> {
        let ceremony = i32::try_from(incoming.ceremony_number()).map_err(storage_error)?;
        let mut transaction = self.database.begin().await.map_err(storage_error)?;
        // Imports of one ceremony take turns, even while no season is stored to lock its row.
        sqlx::query!("SELECT pg_advisory_xact_lock(hashtext('season import'), $1)", ceremony)
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        let stored = read_stored(&mut transaction, ceremony).await?;
        let (write, outcome) = decide(stored);
        match write {
            SeasonWrite::WriteSeason => {
                write_season(&mut transaction, ceremony, incoming).await?;
                transaction.commit().await.map_err(storage_error)?;
            }
            SeasonWrite::WriteNothing => transaction.rollback().await.map_err(storage_error)?,
        }
        Ok(outcome)
    }

    #[tracing::instrument(
        name = "postgres.season.read_highest",
        skip_all,
        fields(otel.kind = "client", db.system.name = "postgresql")
    )]
    async fn read_season_with_highest_ceremony(&self) -> Result<Option<SeasonWithResults>, StorageError> {
        // One snapshot for every read, so an import committing meanwhile is read whole or not at all.
        let mut transaction = self
            .database
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .await
            .map_err(storage_error)?;
        let highest = sqlx::query_scalar!("SELECT max(ceremony) FROM seasons")
            .fetch_one(&mut *transaction)
            .await
            .map_err(storage_error)?;
        let Some(ceremony) = highest else {
            return Ok(None);
        };
        let Some(season) = read_season(&mut transaction, ceremony).await? else {
            return Ok(None);
        };
        let latest_winners = read_latest_winners(&mut transaction, ceremony).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(Some(SeasonWithResults { season, latest_winners }))
    }
}

/// Locks the rows of the season stored under `ceremony` until the transaction ends, then reads it with what its
/// entries are used by.
///
/// The categories and nominees are locked before their uses are counted: a pick or a result being added waits
/// for the lock, or has committed before it and is counted, so the counts hold until the import commits.
async fn read_stored(
    transaction: &mut Transaction<'_, Postgres>,
    ceremony: i32,
) -> Result<Option<StoredSeason>, StorageError> {
    let stored = sqlx::query_scalar!("SELECT ceremony FROM seasons WHERE ceremony = $1 FOR UPDATE", ceremony)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(storage_error)?;
    if stored.is_none() {
        return Ok(None);
    }
    sqlx::query!("SELECT id FROM categories WHERE ceremony = $1 FOR UPDATE", ceremony)
        .fetch_all(&mut **transaction)
        .await
        .map_err(storage_error)?;
    sqlx::query!(
        "SELECT nominees.id FROM nominees JOIN categories ON categories.id = nominees.category_id
         WHERE categories.ceremony = $1 FOR UPDATE OF nominees",
        ceremony
    )
    .fetch_all(&mut **transaction)
    .await
    .map_err(storage_error)?;
    let Some(season) = read_season(transaction, ceremony).await? else {
        return Ok(None);
    };
    let usage = read_usage(transaction, ceremony).await?;
    Ok(Some(StoredSeason { season, usage }))
}

/// Reads the season stored under `ceremony`, `None` when there is none.
pub(super) async fn read_season(connection: &mut PgConnection, ceremony: i32) -> Result<Option<Season>, StorageError> {
    let Some(stored) = sqlx::query!(
        "SELECT lock_at, nominations_on FROM seasons WHERE ceremony = $1",
        ceremony
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(storage_error)?
    else {
        return Ok(None);
    };
    // `Season::new` puts the films in key order.
    let films = sqlx::query!("SELECT key, title FROM films WHERE ceremony = $1", ceremony)
        .fetch_all(&mut *connection)
        .await
        .map_err(storage_error)?
        .into_iter()
        .map(|row| {
            Ok(Film {
                key: FilmKey::parse(&row.key).map_err(storage_error)?,
                title: row.title,
            })
        })
        .collect::<Result<Vec<_>, StorageError>>()?;
    let category_rows = sqlx::query!(
        "SELECT id, key, name, leads_with FROM categories WHERE ceremony = $1 ORDER BY position",
        ceremony
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(storage_error)?;
    let nominee_rows = sqlx::query!(
        "SELECT nominees.category_id, nominees.key, films.key AS film, nominees.credit, nominees.title
         FROM nominees
         JOIN categories ON categories.id = nominees.category_id
         JOIN films ON films.id = nominees.film_id
         WHERE categories.ceremony = $1
         ORDER BY categories.position, nominees.position",
        ceremony
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(storage_error)?;

    let mut categories = Vec::with_capacity(category_rows.len());
    for category in category_rows {
        let lead = match category.leads_with.as_str() {
            "film" => Lead::Film,
            "credit" => Lead::Credited,
            other => return Err(storage_error(format!("a category leads with `{other}`"))),
        };
        let nominees = nominee_rows
            .iter()
            .filter(|row| row.category_id == category.id)
            .map(|row| {
                Ok(Nominee {
                    key: NomineeKey::parse(&row.key).map_err(storage_error)?,
                    film: FilmKey::parse(&row.film).map_err(storage_error)?,
                    credited: row.credit.clone(),
                    title: row.title.clone(),
                })
            })
            .collect::<Result<Vec<_>, StorageError>>()?;
        categories.push(Category {
            key: CategoryKey::parse(&category.key).map_err(storage_error)?,
            name: category.name,
            lead,
            nominees,
        });
    }
    let ceremony_number = u32::try_from(ceremony).map_err(storage_error)?;
    Season::new(ceremony_number, instant(stored.lock_at)?, films, categories)
        .map(|season| Some(season.with_nominations_on(stored.nominations_on.map(calendar_date))))
        .map_err(storage_error)
}

/// Counts the picks and wins of each nominee of the season stored under `ceremony`, and the result entries of
/// each of its categories.
async fn read_usage(connection: &mut PgConnection, ceremony: i32) -> Result<Usage, StorageError> {
    let nominee_rows = sqlx::query!(
        r#"SELECT categories.key AS category, nominees.key AS nominee,
                  (SELECT count(*) FROM picks
                   WHERE picks.category_id = nominees.category_id AND picks.nominee_id = nominees.id) AS "picks!",
                  (SELECT count(*) FROM result_entry_winners AS wins
                   WHERE wins.category_id = nominees.category_id AND wins.nominee_id = nominees.id) AS "wins!"
           FROM nominees JOIN categories ON categories.id = nominees.category_id
           WHERE categories.ceremony = $1"#,
        ceremony
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(storage_error)?;
    let entry_rows = sqlx::query!(
        r#"SELECT categories.key, count(result_entries.id) AS "entries!"
           FROM categories LEFT JOIN result_entries ON result_entries.category_id = categories.id
           WHERE categories.ceremony = $1
           GROUP BY categories.key"#,
        ceremony
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(storage_error)?;

    let nominees = nominee_rows
        .into_iter()
        .map(|row| {
            let nominee = (
                CategoryKey::parse(&row.category).map_err(storage_error)?,
                NomineeKey::parse(&row.nominee).map_err(storage_error)?,
            );
            let used = NomineeUse {
                picks: u64::try_from(row.picks).map_err(storage_error)?,
                wins: u64::try_from(row.wins).map_err(storage_error)?,
            };
            Ok((nominee, used))
        })
        .collect::<Result<BTreeMap<_, _>, StorageError>>()?;
    let result_entries = entry_rows
        .into_iter()
        .map(|row| {
            let key = CategoryKey::parse(&row.key).map_err(storage_error)?;
            Ok((key, u64::try_from(row.entries).map_err(storage_error)?))
        })
        .collect::<Result<BTreeMap<_, _>, StorageError>>()?;
    Ok(Usage {
        nominees,
        result_entries,
    })
}

/// For each category of the season stored under `ceremony` that has a result entry, the winners its latest
/// entry names. The latest entry is the one with the highest ID, since two may share `recorded_at`.
async fn read_latest_winners(
    connection: &mut PgConnection,
    ceremony: i32,
) -> Result<BTreeMap<CategoryKey, Vec<NomineeKey>>, StorageError> {
    let rows = sqlx::query!(
        r#"SELECT categories.key AS category, nominees.key AS "winner?"
           FROM categories
           JOIN LATERAL (
               SELECT id FROM result_entries WHERE result_entries.category_id = categories.id ORDER BY id DESC LIMIT 1
           ) AS latest ON true
           LEFT JOIN result_entry_winners AS winners ON winners.entry_id = latest.id
           LEFT JOIN nominees ON nominees.id = winners.nominee_id
           WHERE categories.ceremony = $1"#,
        ceremony
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(storage_error)?;
    let mut latest_winners: BTreeMap<CategoryKey, Vec<NomineeKey>> = BTreeMap::new();
    for row in rows {
        let winners = latest_winners
            .entry(CategoryKey::parse(&row.category).map_err(storage_error)?)
            .or_default();
        if let Some(winner) = row.winner {
            winners.push(NomineeKey::parse(&winner).map_err(storage_error)?);
        }
    }
    Ok(latest_winners)
}

/// Writes `season` over what is stored under `ceremony`, matching each entry by its key.
/// An entry `season` lacks is deleted, and what names it with it; films go last, once no nominee names them.
/// A position may be held twice until the transaction ends, when Postgres checks it.
async fn write_season(
    transaction: &mut Transaction<'_, Postgres>,
    ceremony: i32,
    season: &Season,
) -> Result<(), StorageError> {
    let lock_at = timestamp(season.lock_instant())?;
    let nominations_on = season
        .nominations_on()
        .map(|day| date(day).ok_or_else(|| storage_error("a nominations date outside the calendar")))
        .transpose()?;
    sqlx::query!(
        "INSERT INTO seasons (ceremony, lock_at, nominations_on) VALUES ($1, $2, $3)
         ON CONFLICT (ceremony) DO UPDATE SET lock_at = EXCLUDED.lock_at, nominations_on = EXCLUDED.nominations_on",
        ceremony,
        lock_at,
        nominations_on
    )
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;

    let film_keys: Vec<String> = season.films().iter().map(|film| film.key.as_str().to_owned()).collect();
    let film_titles: Vec<String> = season.films().iter().map(|film| film.title.clone()).collect();
    sqlx::query!(
        "INSERT INTO films (ceremony, key, title) SELECT $1, * FROM UNNEST($2::text[], $3::text[])
         ON CONFLICT (ceremony, key) DO UPDATE SET title = EXCLUDED.title",
        ceremony,
        &film_keys,
        &film_titles
    )
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;

    let categories = season.categories();
    let category_keys: Vec<String> = categories
        .iter()
        .map(|category| category.key.as_str().to_owned())
        .collect();
    let category_names: Vec<String> = categories.iter().map(|category| category.name.clone()).collect();
    let category_positions = positions(categories.len())?;
    let category_leads: Vec<String> = categories
        .iter()
        .map(|category| match category.lead {
            Lead::Film => "film".to_owned(),
            Lead::Credited => "credit".to_owned(),
        })
        .collect();
    sqlx::query!(
        "INSERT INTO categories (ceremony, key, name, position, leads_with)
         SELECT $1, * FROM UNNEST($2::text[], $3::text[], $4::integer[], $5::text[])
         ON CONFLICT (ceremony, key)
         DO UPDATE SET name = EXCLUDED.name, position = EXCLUDED.position, leads_with = EXCLUDED.leads_with",
        ceremony,
        &category_keys,
        &category_names,
        &category_positions,
        &category_leads
    )
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;

    let mut nominee_categories = Vec::new();
    let mut nominee_keys = Vec::new();
    let mut nominee_positions = Vec::new();
    let mut nominee_films = Vec::new();
    let mut nominee_credits: Vec<Option<String>> = Vec::new();
    let mut nominee_titles: Vec<Option<String>> = Vec::new();
    for category in categories {
        nominee_positions.extend(positions(category.nominees.len())?);
        for nominee in &category.nominees {
            nominee_categories.push(category.key.as_str().to_owned());
            nominee_keys.push(nominee.key.as_str().to_owned());
            nominee_films.push(nominee.film.as_str().to_owned());
            nominee_credits.push(nominee.credited.clone());
            nominee_titles.push(nominee.title.clone());
        }
    }
    let inserted = sqlx::query!(
        "INSERT INTO nominees (category_id, key, position, film_id, credit, title)
         SELECT categories.id, incoming.key, incoming.position, films.id, incoming.credit, incoming.title
         FROM UNNEST($2::text[], $3::text[], $4::integer[], $5::text[], $6::text[], $7::text[])
              AS incoming (category, key, position, film, credit, title)
         JOIN categories ON categories.ceremony = $1 AND categories.key = incoming.category
         JOIN films ON films.ceremony = $1 AND films.key = incoming.film
         ON CONFLICT (category_id, key) DO UPDATE SET position = EXCLUDED.position, film_id = EXCLUDED.film_id,
             credit = EXCLUDED.credit, title = EXCLUDED.title",
        ceremony,
        &nominee_categories,
        &nominee_keys,
        &nominee_positions,
        &nominee_films,
        &nominee_credits as &[Option<String>],
        &nominee_titles as &[Option<String>]
    )
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    // A nominee whose category or film the joins miss would be dropped; `Season::new` rules it out.
    if usize::try_from(inserted.rows_affected()).ok() != Some(nominee_keys.len()) {
        return Err(storage_error("a nominee's category or film was not written before it"));
    }

    sqlx::query!(
        "DELETE FROM nominees USING categories
         WHERE nominees.category_id = categories.id AND categories.ceremony = $1
           AND (categories.key, nominees.key) NOT IN (SELECT * FROM UNNEST($2::text[], $3::text[]))",
        ceremony,
        &nominee_categories,
        &nominee_keys
    )
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    sqlx::query!(
        "DELETE FROM categories WHERE ceremony = $1 AND key <> ALL($2::text[])",
        ceremony,
        &category_keys
    )
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    sqlx::query!(
        "DELETE FROM films WHERE ceremony = $1 AND key <> ALL($2::text[])",
        ceremony,
        &film_keys
    )
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(())
}

/// The positions 1 to `count`, as stored.
fn positions(count: usize) -> Result<Vec<i32>, StorageError> {
    (1..=count)
        .map(|position| i32::try_from(position).map_err(storage_error))
        .collect()
}
