//! The storage ports, one per aggregate.

use std::collections::BTreeMap;
use std::error::Error;
use std::future::Future;

use domain::ballot::{Ballot, PickKind};
use domain::player::{DisplayName, Player, PlayerId, VerifiedIdentity};
use domain::season::{CategoryKey, NomineeKey, Season};
use domain::seed_diff::Usage;
use domain::time::UtcInstant;

use crate::session_token::SessionTokenHash;

/// Storage could not answer. The cause is for the log; no use case can act on it.
/// The message names the cause, because a log line prints an error's message and not its source.
#[derive(Debug, thiserror::Error)]
#[error("storage failed: {0}")]
pub struct StorageError(#[from] Box<dyn Error + Send + Sync>);

pub trait PlayerStore: Sync {
    /// Finds the player keyed by the identity's subject, or adds them without a display name, at `now`.
    ///
    /// Afterwards the stored email is the identity's. A display name already chosen is left alone,
    /// and the provider's name is kept as a suggestion only when the player is added.
    /// Refused as `Blocked`, writing nothing, when the admin has removed the Google account (spec rule 1.6.7).
    /// A removal of the same account under way is waited for, so it is never undone.
    fn add_or_refresh_player(
        &self,
        identity: &VerifiedIdentity,
        now: UtcInstant,
    ) -> impl Future<Output = Result<PlayerId, AddOrRefreshPlayerError>> + Send;

    /// Gives `player` the display name `name`, and drops the provider's name kept as a suggestion (spec rule 3.5.1).
    ///
    /// Refused as `Taken` when another player holds a name with the same uniqueness key (spec rule 1.6.2);
    /// the store's unique index decides, so of two simultaneous claims only one is stored.
    /// Refused as `NoSuchPlayer` when the player no longer exists, such as after removal.
    fn set_display_name(
        &self,
        player: PlayerId,
        name: &DisplayName,
    ) -> impl Future<Output = Result<(), StoreDisplayNameError>> + Send;

    /// Deletes `player` and every row that references them: each such row is deleted with the player,
    /// or loses its reference (spec rule 1.6.6). Deleting a player that does not exist is not an error.
    fn delete_player(&self, player: PlayerId) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Every player, newest first: by the instant they joined, and the later added first when two share it.
    fn list_players(&self) -> impl Future<Output = Result<Vec<ListedPlayer>, StorageError>> + Send;

    /// Deletes `player` as `delete_player` does, and blocks their Google account from `now` on (spec rule 1.6.7):
    /// both or neither, in one transaction.
    /// Refused as `NoSuchPlayer` when the player does not exist, and then nothing is blocked.
    /// A sign-in of the same account under way is waited for.
    fn delete_and_block_player(
        &self,
        player: PlayerId,
        now: UtcInstant,
    ) -> impl Future<Output = Result<(), DeleteAndBlockError>> + Send;
}

/// A player as the admin's list shows them (spec rule 4.8.8.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedPlayer {
    pub id: PlayerId,
    pub email: String,
    /// `None` until the player has chosen one.
    pub display_name: Option<DisplayName>,
    pub joined_at: UtcInstant,
}

/// The Google accounts the admin has removed (spec rule 1.6.7).
pub trait BlockedAccountStore: Sync {
    /// Every blocked account, the most recently removed first.
    fn list_blocked_accounts(&self) -> impl Future<Output = Result<Vec<BlockedAccount>, StorageError>> + Send;
}

/// One pick to set, or to clear with no nominee (spec rule 4.2.18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickWrite {
    pub category: CategoryKey,
    pub kind: PickKind,
    pub nominee: Option<NomineeKey>,
}

/// A player's picks in the season with the highest ceremony number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentBallot {
    pub ceremony: u32,
    pub ballot: Ballot,
}

/// What became of a pick write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickWriteOutcome<Refusal> {
    /// No season is stored, so there is nothing to pick in.
    NoSeason,
    /// `decide` refused the write; nothing was written.
    Refused(Refusal),
    Written,
}

/// Each player's picks; a player reaches only their own (spec rules 1.2.6 and 1.6.4).
pub trait BallotStore: Sync {
    /// Reads `player`'s picks in the season with the highest ceremony number, as one snapshot;
    /// `None` when no season is stored.
    fn read_ballot(&self, player: PlayerId)
    -> impl Future<Output = Result<Option<CurrentBallot>, StorageError>> + Send;

    /// In one transaction: reads the season with the highest ceremony number with a shared lock on its row and
    /// hands it to `decide`; when `decide` allows it, sets or clears `player`'s pick and commits.
    /// An import holds the row's lock while it writes, so the write waits for it, then checks the season the import
    /// left, and an import waits for the write: what `decide` saw is what holds when the pick is written
    /// (finding 2.4 of the P4.3 review). A write that took its season while an import of a higher ceremony
    /// commits lands in the season it checked, as if it had come just before that import.
    fn write_pick<Refusal: Send>(
        &self,
        player: PlayerId,
        write: &PickWrite,
        decide: impl FnOnce(&Season) -> Result<(), Refusal> + Send,
    ) -> impl Future<Output = Result<PickWriteOutcome<Refusal>, StorageError>> + Send;
}

/// The seasons, written only by the import (spec rule 4.1.3).
pub trait SeasonStore: Sync {
    /// In one transaction: reads the season stored under `incoming`'s ceremony number, with what its entries are
    /// used by, and hands it to `decide`, `None` when no such season is stored. When `decide` answers
    /// `WriteSeason`, writes `incoming` over the stored season and commits; otherwise writes nothing.
    /// Returns what `decide` returned.
    ///
    /// Entries are matched by key: a stored entry whose key `incoming` lacks is deleted, with whatever names it.
    /// Until the transaction ends, no pick or result can be added to a stored nominee or category, so what
    /// `decide` saw used is what the write deletes; and imports of one ceremony take turns.
    /// A pick write reads the lock instant with its own lock on the season's row, so it never commits
    /// against a lock instant an import has moved (finding 2.4 of the P4.3 review, P6.1).
    fn import_season<Outcome: Send>(
        &self,
        incoming: &Season,
        decide: impl FnOnce(Option<StoredSeason>) -> (SeasonWrite, Outcome) + Send,
    ) -> impl Future<Output = Result<Outcome, StorageError>> + Send;

    /// Reads the season with the highest ceremony number, with its latest results, as one snapshot;
    /// `None` when no season is stored.
    fn read_season_with_highest_ceremony(
        &self,
    ) -> impl Future<Output = Result<Option<SeasonWithResults>, StorageError>> + Send;
}

/// A season as stored, with the winners its results name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeasonWithResults {
    pub season: Season,
    /// For each category with a result entry, the winners its latest entry names: none once that result
    /// was cleared, or its winners removed by a forced import (spec rule 4.1.6).
    pub latest_winners: BTreeMap<CategoryKey, Vec<NomineeKey>>,
}

/// A season as stored, and what its entries are used by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSeason {
    pub season: Season,
    pub usage: Usage,
}

/// Whether an import writes the incoming season.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeasonWrite {
    WriteSeason,
    WriteNothing,
}

/// A blocked account as the admin's list shows it (spec rule 4.8.8.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedAccount {
    pub email: String,
    pub removed_at: UtcInstant,
}

/// Why a player was not added or refreshed.
#[derive(Debug, thiserror::Error)]
pub enum AddOrRefreshPlayerError {
    #[error("the Google account is blocked")]
    Blocked,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Why a player was not deleted and blocked.
#[derive(Debug, thiserror::Error)]
pub enum DeleteAndBlockError {
    #[error("the player does not exist")]
    NoSuchPlayer,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Why a display name was not stored.
#[derive(Debug, thiserror::Error)]
pub enum StoreDisplayNameError {
    #[error("another player holds a display name with the same uniqueness key")]
    Taken,
    #[error("the player does not exist")]
    NoSuchPlayer,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

pub trait SessionStore: Sync {
    /// Stores a session of `player`, last used at `now`.
    fn start_session(
        &self,
        token_hash: &SessionTokenHash,
        player: PlayerId,
        now: UtcInstant,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Returns the session's player, if the session exists and was last used after `live_if_used_after`.
    /// Records `now` as its last use only when the recorded one is before `record_if_used_before`;
    /// otherwise nothing is written.
    fn use_session(
        &self,
        token_hash: &SessionTokenHash,
        now: UtcInstant,
        live_if_used_after: UtcInstant,
        record_if_used_before: UtcInstant,
    ) -> impl Future<Output = Result<Option<Player>, StorageError>> + Send;

    /// Deletes every session last used at or before `live_if_used_after`, which have ended (spec rule 3.2.7).
    fn purge_ended_sessions(
        &self,
        live_if_used_after: UtcInstant,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Ends one session. Ending a session that does not exist is not an error.
    fn end_session(&self, token_hash: &SessionTokenHash) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Ends every session of `player`.
    fn end_sessions_of(&self, player: PlayerId) -> impl Future<Output = Result<(), StorageError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The log prints an error's message, not its source chain, so the message carries the cause.
    #[test]
    fn a_storage_error_says_what_caused_it() {
        let error = StorageError::from(Box::<dyn Error + Send + Sync>::from("the pool timed out"));

        assert_eq!(error.to_string(), "storage failed: the pool timed out");
    }
}
