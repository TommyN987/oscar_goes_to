//! The admin's player use cases: list players, remove a player and list the blocked accounts
//! (spec rules 1.6.7, 3.3.3 and 4.8.8.1–4.8.8.4).

use tracing::field::Empty;

use crate::actor::{Actor, AdminRefusal};
use crate::clock::Clock;
use crate::storage::{
    BlockedAccount, BlockedAccountStore, DeleteAndBlockError, ListedPlayer, PlayerStore, StorageError,
};
use domain::player::PlayerId;

/// Why the players were not listed.
#[derive(Debug, thiserror::Error)]
pub enum ListPlayersError {
    #[error(transparent)]
    Refused(#[from] AdminRefusal),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Every player, newest first, for the admin only (spec rules 3.3.3 and 4.8.8.1).
#[tracing::instrument(skip_all, fields(player.id = Empty))]
pub async fn list_players<S: PlayerStore>(actor: &Actor, storage: &S) -> Result<Vec<ListedPlayer>, ListPlayersError> {
    let admin = actor.require_admin()?;
    tracing::Span::current().record("player.id", admin.id.value());
    Ok(storage.list_players().await?)
}

/// Why the blocked accounts were not listed.
#[derive(Debug, thiserror::Error)]
pub enum ListBlockedAccountsError {
    #[error(transparent)]
    Refused(#[from] AdminRefusal),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Every blocked account, the most recently removed first, for the admin only (spec rules 3.3.3 and 4.8.8.4).
#[tracing::instrument(skip_all, fields(player.id = Empty))]
pub async fn list_blocked_accounts<S: BlockedAccountStore>(
    actor: &Actor,
    storage: &S,
) -> Result<Vec<BlockedAccount>, ListBlockedAccountsError> {
    let admin = actor.require_admin()?;
    tracing::Span::current().record("player.id", admin.id.value());
    Ok(storage.list_blocked_accounts().await?)
}

/// Why a player was not removed.
#[derive(Debug, thiserror::Error)]
pub enum RemovePlayerError {
    #[error(transparent)]
    Refused(#[from] AdminRefusal),
    /// The admin asked to remove themself (spec rule 4.8.8.3).
    #[error("the admin cannot remove themself")]
    Themself,
    #[error("the player does not exist")]
    NoSuchPlayer,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Removes `player` for the admin: deletes them with everything that references them, their sessions included,
/// and blocks their Google account, so their next sign-in is refused (spec rules 1.6.7 and 3.2.5).
/// The admin cannot remove themself (spec rule 4.8.8.3).
#[tracing::instrument(skip_all, fields(player.id = Empty))]
pub async fn remove_player<S: PlayerStore>(
    actor: &Actor,
    player: PlayerId,
    storage: &S,
    clock: &dyn Clock,
) -> Result<(), RemovePlayerError> {
    let admin = actor.require_admin()?;
    tracing::Span::current().record("player.id", admin.id.value());
    if admin.id == player {
        return Err(RemovePlayerError::Themself);
    }
    match storage.delete_and_block_player(player, clock.now()).await {
        Ok(()) => Ok(()),
        Err(DeleteAndBlockError::NoSuchPlayer) => Err(RemovePlayerError::NoSuchPlayer),
        Err(DeleteAndBlockError::Storage(failure)) => Err(failure.into()),
    }
}
