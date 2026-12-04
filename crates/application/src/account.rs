//! The signed-in player's own account: choosing a display name (spec rules 1.6.2 and 3.1.3),
//! and deleting it (spec rule 1.6.6).

use domain::player::{DisplayName, DisplayNameError};
use tracing::field::Empty;

use crate::actor::{Actor, NotSignedIn};
use crate::storage::{PlayerStore, StorageError, StoreDisplayNameError};

/// Why a display name was not set.
#[derive(Debug, thiserror::Error)]
pub enum SetDisplayNameError {
    #[error(transparent)]
    NotSignedIn(#[from] NotSignedIn),
    /// Outside the bounds of spec rule 6.5.2.
    #[error(transparent)]
    Invalid(#[from] DisplayNameError),
    /// Another player holds the name, in this case or another (spec rule 1.6.2).
    #[error("another player holds that display name")]
    Taken,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl From<StoreDisplayNameError> for SetDisplayNameError {
    fn from(refusal: StoreDisplayNameError) -> Self {
        match refusal {
            StoreDisplayNameError::Taken => Self::Taken,
            // Removed since this request was authenticated: it acts for nobody now.
            StoreDisplayNameError::NoSuchPlayer => Self::NotSignedIn(NotSignedIn),
            StoreDisplayNameError::Storage(failure) => Self::Storage(failure),
        }
    }
}

/// Gives the signed-in player `input` as their display name: on the name step of a first sign-in (spec rule 3.1.3),
/// and whenever they change it (spec rule 1.6.2). The span records the player's ID and never the name.
#[tracing::instrument(skip_all, fields(player.id = Empty))]
pub async fn set_display_name<S: PlayerStore>(
    actor: &Actor,
    input: &str,
    storage: &S,
) -> Result<(), SetDisplayNameError> {
    let player = actor.require_player()?;
    tracing::Span::current().record("player.id", player.id.value());
    let name = DisplayName::parse(input)?;
    storage.set_display_name(player.id, &name).await?;
    Ok(())
}

/// Why an account was not deleted.
#[derive(Debug, thiserror::Error)]
pub enum DeleteAccountError {
    #[error(transparent)]
    NotSignedIn(#[from] NotSignedIn),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Deletes the signed-in player and everything that references them, their sessions included (spec rules 1.6.6
/// and 3.2.5). The Google account is not blocked: a later sign-in starts a new player at the name step.
#[tracing::instrument(skip_all, fields(player.id = Empty))]
pub async fn delete_account<S: PlayerStore>(actor: &Actor, storage: &S) -> Result<(), DeleteAccountError> {
    let player = actor.require_player()?;
    tracing::Span::current().record("player.id", player.id.value());
    storage.delete_player(player.id).await?;
    Ok(())
}
