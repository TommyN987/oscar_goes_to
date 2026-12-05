//! Importing a season from its file into storage (spec rules 4.1.3, 4.1.5, 4.1.6, 1.1.6, 1.1.7 and 1.1.8).
//! The command line reads and checks the file; this use case decides what the import writes.

use domain::season::Season;
use domain::seed_diff::{Deletions, SeasonDiff, diff, everything_added};

use crate::storage::{SeasonStore, SeasonWrite, StorageError, StoredSeason};

/// What an import may write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    /// Writes nothing, and reports what an apply would write (spec rule 4.1.5).
    DryRun,
    /// Writes the season, unless a removal would delete picks or results.
    Apply,
    /// Writes the season, deleting what its removals delete (spec rule 4.1.6).
    ForcedApply,
}

/// What an import found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// The season as stored before the import; `None` when the import adds it.
    pub stored: Option<Season>,
    /// What the import changes, matched by key.
    pub diff: SeasonDiff,
    /// What the import's removals delete with them.
    pub deletions: Deletions,
    /// Whether the season was written: never on a dry run, a refusal, or a file that changes nothing.
    pub written: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// A removal would delete picks or results, which only a forced import does (spec rules 1.1.8 and 4.1.6).
    /// Nothing was written; the report says what the removals would delete.
    #[error("the import would delete picks or results, which needs force")]
    NeedsForce(Box<ImportReport>),
    /// Nothing was written.
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Imports `incoming` over the season stored under its ceremony number, or adds it.
///
/// Pre: `incoming` is a valid season, as `Season::new` makes sure.
/// Post: on `Ok`, the stored season is `incoming` if the report says it was written, and is unchanged otherwise;
/// on `Err`, it is unchanged. A dry run never writes.
#[tracing::instrument(skip_all)]
pub async fn import_season(
    incoming: &Season,
    mode: ImportMode,
    storage: &impl SeasonStore,
) -> Result<ImportReport, ImportError> {
    let (report, needs_force) = storage
        .import_season(incoming, |stored| {
            let (stored, diff, deletions) = match stored {
                None => (None, everything_added(incoming), Deletions::default()),
                Some(StoredSeason { season, usage }) => {
                    let diff = diff(&season, incoming);
                    let deletions = diff.deletions(&usage);
                    (Some(season), diff, deletions)
                }
            };
            let needs_force = mode == ImportMode::Apply && !deletions.is_empty();
            let write = mode != ImportMode::DryRun && !needs_force && !diff.is_empty();
            let report = ImportReport {
                stored,
                diff,
                deletions,
                written: write,
            };
            let write = if write {
                SeasonWrite::WriteSeason
            } else {
                SeasonWrite::WriteNothing
            };
            (write, (report, needs_force))
        })
        .await?;
    if needs_force {
        return Err(ImportError::NeedsForce(Box::new(report)));
    }
    Ok(report)
}
