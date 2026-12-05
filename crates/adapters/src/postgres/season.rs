//! The seasons in Postgres: their films, categories and nominees, written only by the import (spec rule 4.1.3).

use std::collections::BTreeMap;

use application::storage::{SeasonStore, SeasonWrite, StorageError, StoredSeason};
use domain::season::{Category, CategoryKey, Film, FilmKey, Lead, Nominee, NomineeKey, Season};
use domain::seed_diff::{NomineeUse, Usage};
use sqlx::{Postgres, Transaction};

use super::{PostgresStorage, instant, storage_error, timestamp};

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
}

/// Reads the season stored under `ceremony`, and locks its rows until the transaction ends.
///
/// The categories and nominees are locked before their uses are counted: a pick or a result being added waits
/// for the lock, or has committed before it and is counted, so the counts hold until the import commits.
async fn read_stored(
    transaction: &mut Transaction<'_, Postgres>,
    ceremony: i32,
) -> Result<Option<StoredSeason>, StorageError> {
    let Some(lock_at) = sqlx::query_scalar!("SELECT lock_at FROM seasons WHERE ceremony = $1 FOR UPDATE", ceremony)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(storage_error)?
    else {
        return Ok(None);
    };
    // `Season::new` puts the films in key order.
    let films = sqlx::query!("SELECT key, title FROM films WHERE ceremony = $1", ceremony)
        .fetch_all(&mut **transaction)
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
        "SELECT id, key, name, leads_with FROM categories WHERE ceremony = $1 ORDER BY position FOR UPDATE",
        ceremony
    )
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
    let nominee_rows = sqlx::query!(
        r#"SELECT nominees.category_id, nominees.key, films.key AS film, nominees.credit, nominees.title,
                  (SELECT count(*) FROM picks
                   WHERE picks.category_id = nominees.category_id AND picks.nominee_id = nominees.id) AS "picks!",
                  (SELECT count(*) FROM result_entry_winners AS wins
                   WHERE wins.category_id = nominees.category_id AND wins.nominee_id = nominees.id) AS "wins!"
           FROM nominees
           JOIN categories ON categories.id = nominees.category_id
           JOIN films ON films.id = nominees.film_id
           WHERE categories.ceremony = $1
           ORDER BY categories.position, nominees.position"#,
        ceremony
    )
    .fetch_all(&mut **transaction)
    .await
    .map_err(storage_error)?;
    let entry_rows = sqlx::query!(
        r#"SELECT categories.key, count(result_entries.id) AS "entries!"
           FROM categories LEFT JOIN result_entries ON result_entries.category_id = categories.id
           WHERE categories.ceremony = $1
           GROUP BY categories.key"#,
        ceremony
    )
    .fetch_all(&mut **transaction)
    .await
    .map_err(storage_error)?;

    let mut usage = Usage::default();
    let mut categories = Vec::with_capacity(category_rows.len());
    for category in category_rows {
        let key = CategoryKey::parse(&category.key).map_err(storage_error)?;
        let lead = match category.leads_with.as_str() {
            "film" => Lead::Film,
            "credit" => Lead::Credited,
            other => return Err(storage_error(format!("a category leads with `{other}`"))),
        };
        let mut nominees = Vec::new();
        for row in nominee_rows.iter().filter(|row| row.category_id == category.id) {
            let nominee = NomineeKey::parse(&row.key).map_err(storage_error)?;
            let used = NomineeUse {
                picks: u64::try_from(row.picks).map_err(storage_error)?,
                wins: u64::try_from(row.wins).map_err(storage_error)?,
            };
            usage.nominees.insert((key.clone(), nominee.clone()), used);
            nominees.push(Nominee {
                key: nominee,
                film: FilmKey::parse(&row.film).map_err(storage_error)?,
                credited: row.credit.clone(),
                title: row.title.clone(),
            });
        }
        categories.push(Category {
            key,
            name: category.name,
            lead,
            nominees,
        });
    }
    usage.result_entries = entry_rows
        .into_iter()
        .map(|row| {
            let key = CategoryKey::parse(&row.key).map_err(storage_error)?;
            Ok((key, u64::try_from(row.entries).map_err(storage_error)?))
        })
        .collect::<Result<BTreeMap<_, _>, StorageError>>()?;

    let ceremony_number = u32::try_from(ceremony).map_err(storage_error)?;
    let season = Season::new(ceremony_number, instant(lock_at)?, films, categories).map_err(storage_error)?;
    Ok(Some(StoredSeason { season, usage }))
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
    sqlx::query!(
        "INSERT INTO seasons (ceremony, lock_at) VALUES ($1, $2)
         ON CONFLICT (ceremony) DO UPDATE SET lock_at = EXCLUDED.lock_at",
        ceremony,
        lock_at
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
