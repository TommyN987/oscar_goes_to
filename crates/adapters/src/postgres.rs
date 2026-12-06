//! The Postgres adapter: the connection pool, the schema migrations, the reachability check, and storage.

mod ballot;
mod identity;
mod season;

use std::error::Error;
use std::time::Duration;

use application::storage::StorageError;
use domain::time::UtcInstant;
use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::PgPoolOptions;
use sqlx::types::time::OffsetDateTime;

use crate::config::DatabaseUrl;
use crate::telemetry;

/// One Cloud Run instance on Neon's free tier needs no more (spec rule 2.5.4).
pub const MAX_CONNECTIONS: u32 = 5;

/// How long a request waits for a connection before it fails.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

static MIGRATOR: Migrator = sqlx::migrate!();

/// The storage ports, kept in Postgres.
#[derive(Clone)]
pub struct PostgresStorage {
    database: PgPool,
}

impl PostgresStorage {
    pub const fn new(database: PgPool) -> Self {
        Self { database }
    }

    /// Whether a query currently makes the round trip to the database. A failure is logged with its cause.
    #[tracing::instrument(name = "postgres.ping", skip_all, fields(otel.kind = "client", db.system.name = "postgresql"))]
    pub async fn is_reachable(&self) -> bool {
        match sqlx::query("SELECT 1").execute(&self.database).await {
            Ok(_) => true,
            Err(error) => {
                tracing::warn!(%error, "the database did not answer");
                false
            }
        }
    }
}

/// Opens the connection pool. Fails if the database cannot be reached, so the server never starts without it.
pub async fn connect(database_url: &DatabaseUrl) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect(database_url.expose())
        .await
}

/// Applies every pending migration, each exactly once (spec rule 2.4.6).
/// Migrations are forward-only; afterwards the schema is the one this build was compiled against.
#[tracing::instrument(name = "postgres.migrate", skip_all, fields(otel.kind = "client", db.system.name = "postgresql"))]
pub async fn migrate(database: &PgPool) -> Result<(), MigrateError> {
    MIGRATOR.run(database).await
}

/// How the database's applied migrations differ from this build's, by version, in order.
#[derive(Debug, PartialEq, Eq)]
pub struct UnmatchedMigrations {
    /// This build's migrations the database has not applied. A database no migration has reached lacks them all.
    pub missing: Vec<i64>,
    /// Migrations the database has applied that this build does not carry: a newer build applied them.
    pub unknown: Vec<i64>,
}

/// Compares the database's applied migrations with this build's.
pub async fn unmatched_migrations(database: &PgPool) -> Result<UnmatchedMigrations, sqlx::Error> {
    const UNDEFINED_TABLE: &str = "42P01";
    let applied: Vec<i64> = match sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success")
        .fetch_all(database)
        .await
    {
        Ok(applied) => applied,
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some(UNDEFINED_TABLE) => Vec::new(),
        Err(error) => return Err(error),
    };
    let carried: Vec<i64> = MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .map(|migration| migration.version)
        .collect();
    Ok(UnmatchedMigrations {
        missing: carried
            .iter()
            .copied()
            .filter(|version| !applied.contains(version))
            .collect(),
        unknown: applied
            .iter()
            .copied()
            .filter(|version| !carried.contains(version))
            .collect(),
    })
}

/// Turns a failure into the port's error. It logs the failure, once, and marks the span of the storage call
/// as failed, so a trace shows which statement it was. Call it inside that span.
pub(super) fn storage_error(cause: impl Into<Box<dyn Error + Send + Sync>>) -> StorageError {
    let error = StorageError::from(cause.into());
    tracing::error!(error = &error as &dyn Error, "storage failed");
    telemetry::mark_current_span_failed(&error.to_string());
    error
}

/// Postgres keeps microseconds, so every instant the application writes comes back unchanged.
pub(super) fn timestamp(instant: UtcInstant) -> Result<OffsetDateTime, StorageError> {
    let nanos = i128::from(instant.millis_since_epoch()) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos).map_err(storage_error)
}

/// The instant a stored timestamp names, to the millisecond, as the application wrote it.
pub(super) fn instant(stored: OffsetDateTime) -> Result<UtcInstant, StorageError> {
    let millis = i64::try_from(stored.unix_timestamp_nanos() / 1_000_000).map_err(storage_error)?;
    Ok(UtcInstant::from_millis_since_epoch(millis))
}
