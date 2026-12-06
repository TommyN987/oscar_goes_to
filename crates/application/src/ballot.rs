//! A player's ballot: get my ballot, and set or clear one pick (spec rules 4.2.18, 1.2.1, 1.2.6 and 1.6.4).
//! Neither takes a player's ID: each acts for the player who asks, the admin too.

use tracing::field::Empty;

use crate::actor::{Actor, PlayerRefusal};
use crate::clock::Clock;
use crate::storage::{BallotStore, CurrentBallot, PickWrite, PickWriteOutcome, StorageError};
use domain::ballot::PickRefusal;

/// Why the ballot was not read.
#[derive(Debug, thiserror::Error)]
pub enum ReadBallotError {
    #[error(transparent)]
    NotPlaying(#[from] PlayerRefusal),
    #[error("no season is stored")]
    NoSeason,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// The asking player's picks in the current season, in every phase (spec rule 1.2.6).
#[tracing::instrument(skip_all, fields(player.id = Empty))]
pub async fn read_my_ballot<S: BallotStore>(actor: &Actor, storage: &S) -> Result<CurrentBallot, ReadBallotError> {
    let player = actor.require_named_player()?;
    tracing::Span::current().record("player.id", player.id.value());
    storage.read_ballot(player.id).await?.ok_or(ReadBallotError::NoSeason)
}

/// Why a pick was not written: the five outcomes of spec rule 4.2.18 but "saved", and no season at all.
#[derive(Debug, thiserror::Error)]
pub enum SetPickError {
    /// Unauthenticated, or without a display name (plan decision D7).
    #[error(transparent)]
    NotPlaying(#[from] PlayerRefusal),
    #[error("no season is stored")]
    NoSeason,
    /// Locked, not open, or an invalid nominee.
    #[error(transparent)]
    Refused(PickRefusal),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Sets the asking player's pick of `write.kind` in `write.category`, or clears it, in the current season, by the
/// server's time (spec rules 1.2.1, 1.2.4 and 1.2.5). A second write replaces the first.
#[tracing::instrument(skip_all, fields(player.id = Empty))]
pub async fn set_pick<S: BallotStore>(
    actor: &Actor,
    write: PickWrite,
    storage: &S,
    clock: &dyn Clock,
) -> Result<(), SetPickError> {
    let player = actor.require_named_player()?;
    tracing::Span::current().record("player.id", player.id.value());
    let now = clock.now();
    let outcome = storage
        .write_pick(player.id, &write, |season| {
            season.check_pick_write(now, &write.category, write.nominee.as_ref())
        })
        .await?;
    match outcome {
        PickWriteOutcome::Written => Ok(()),
        PickWriteOutcome::Refused(refusal) => Err(SetPickError::Refused(refusal)),
        PickWriteOutcome::NoSeason => Err(SetPickError::NoSeason),
    }
}
