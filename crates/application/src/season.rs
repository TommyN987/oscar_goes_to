//! The current season, as anyone may read it (spec rules 1.1.4 and 4.6.2).

use std::error::Error;

use domain::results::{ResultRefusal, Results};
use domain::season::{Phase, Season};
use domain::time::UtcInstant;

use crate::clock::Clock;
use crate::storage::{SeasonStore, StorageError};

/// The season players play, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentSeason {
    pub season: Season,
    pub phase: Phase,
    /// The clock's reading the phase was judged at, which a page counts down to the lock from (spec rule 4.2.8).
    pub read_at: UtcInstant,
}

/// Reads the current season, the one with the highest ceremony number (spec rule 1.1.4), and derives its phase
/// from the clock and each category's latest result (spec rule 1.1.5). `None` when no season is stored.
#[tracing::instrument(skip_all)]
pub async fn current_season(
    storage: &impl SeasonStore,
    clock: &dyn Clock,
) -> Result<Option<CurrentSeason>, StorageError> {
    let Some(stored) = storage.read_season_with_highest_ceremony().await? else {
        return Ok(None);
    };
    let now = clock.now();
    let mut results = Results::default();
    for (category, winners) in stored.latest_winners {
        match stored.season.winner_set(now, &category, winners) {
            Ok(winners) => results.record(category, winners),
            // Before the lock the phase reads no result (spec rule 1.1.6); an entry naming no winner clears one.
            Err(ResultRefusal::BeforeLock | ResultRefusal::NoWinners) => {}
            // Postgres keeps each winner to a nominee of its entry's category, and the store reads one snapshot.
            Err(refusal @ (ResultRefusal::NoSuchCategory | ResultRefusal::NomineeNotInCategory(_))) => {
                tracing::error!(category = %category, "a stored result does not fit the season: {refusal}");
                return Err(StorageError::from(Box::<dyn Error + Send + Sync>::from(refusal)));
            }
        }
    }
    let phase = stored.season.phase(now, &results);
    Ok(Some(CurrentSeason {
        season: stored.season,
        phase,
        read_at: now,
    }))
}
