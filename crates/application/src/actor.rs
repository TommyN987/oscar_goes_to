//! Who is asking: a use case takes an actor and decides itself what that actor may do (spec rule 3.3.1).
//! The two that take none are the ones that establish who is asking: sign-in and authenticate.

use domain::player::{Player, PlayerName};

/// The actor is not a signed-in player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the actor is not signed in")]
pub struct NotSignedIn;

/// Why an actor may not play: they are not signed in, or have no display name yet (plan decision D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlayerRefusal {
    #[error(transparent)]
    NotSignedIn(#[from] NotSignedIn),
    #[error("the player has not chosen a display name")]
    DisplayNameRequired,
}

/// Why an actor may not do what only the admin may (spec rule 3.3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AdminRefusal {
    #[error(transparent)]
    NotSignedIn(#[from] NotSignedIn),
    #[error("the actor is a player, not the admin")]
    NotAdmin,
    /// The admin has not chosen a display name yet (plan decision D7).
    #[error("the admin has not chosen a display name")]
    DisplayNameRequired,
}

/// Who a use case acts for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    /// A request without a live session.
    Anonymous,
    Player(Player),
    /// A player whose email the configuration names as an admin (spec rule 1.6.3).
    Admin(Player),
    /// The command line, which no HTTP request can be (spec rule 3.3.5).
    System,
}

impl Actor {
    /// The signed-in player this actor is, admin or not. A use case that acts for a player starts here.
    pub const fn require_player(&self) -> Result<&Player, NotSignedIn> {
        match self {
            Self::Player(player) | Self::Admin(player) => Ok(player),
            Self::Anonymous | Self::System => Err(NotSignedIn),
        }
    }

    /// The signed-in player this actor is, admin or not, once they have a display name. Every use case but who am
    /// I, set display name, sign out and delete my account starts here or at `require_admin` (plan decision D7).
    pub const fn require_named_player(&self) -> Result<&Player, PlayerRefusal> {
        match self.require_player() {
            Ok(player) if has_a_display_name(player) => Ok(player),
            Ok(_) => Err(PlayerRefusal::DisplayNameRequired),
            Err(refusal) => Err(PlayerRefusal::NotSignedIn(refusal)),
        }
    }

    /// The admin this actor is, once they have a display name (plan decision D7). A use case only the admin may
    /// run starts here. A player who is not the admin is told so first, named or not.
    pub const fn require_admin(&self) -> Result<&Player, AdminRefusal> {
        match self {
            Self::Admin(admin) if has_a_display_name(admin) => Ok(admin),
            Self::Admin(_) => Err(AdminRefusal::DisplayNameRequired),
            Self::Player(_) => Err(AdminRefusal::NotAdmin),
            // No command runs an admin's use case for a player yet; the system has no player to act as.
            Self::Anonymous | Self::System => Err(AdminRefusal::NotSignedIn(NotSignedIn)),
        }
    }

    pub const fn is_admin(&self) -> bool {
        matches!(self, Self::Admin(_))
    }
}

const fn has_a_display_name(player: &Player) -> bool {
    matches!(player.name, PlayerName::Chosen(_))
}

#[cfg(test)]
mod tests {
    use domain::player::{DisplayName, PlayerId, PlayerName};

    use super::*;

    fn player() -> Player {
        Player {
            id: PlayerId::new(7),
            email: "player@example.com".into(),
            name: PlayerName::NotChosen { suggested: None },
        }
    }

    fn named() -> Player {
        Player {
            name: PlayerName::Chosen(DisplayName::parse("Pat").unwrap()),
            ..player()
        }
    }

    #[test]
    fn a_player_and_an_admin_are_signed_in_and_nobody_else_is() {
        assert_eq!(Actor::Player(player()).require_player(), Ok(&player()));
        assert_eq!(Actor::Admin(player()).require_player(), Ok(&player()));
        assert_eq!(Actor::Anonymous.require_player(), Err(NotSignedIn));
        assert_eq!(Actor::System.require_player(), Err(NotSignedIn));
    }

    #[test]
    fn only_the_admin_actor_passes_as_the_admin() {
        assert_eq!(Actor::Admin(named()).require_admin(), Ok(&named()));
        assert_eq!(Actor::Player(named()).require_admin(), Err(AdminRefusal::NotAdmin));
        // A player who is not the admin learns that first, with or without a name.
        assert_eq!(Actor::Player(player()).require_admin(), Err(AdminRefusal::NotAdmin));
        assert_eq!(
            Actor::Anonymous.require_admin(),
            Err(AdminRefusal::NotSignedIn(NotSignedIn))
        );
    }

    /// Plan decision D7: until they choose a display name, a player, the admin too, may only read who they are,
    /// set a name, sign out or delete the account.
    #[test]
    fn decision_d7_a_player_without_a_display_name_is_refused_with_its_own_reason() {
        assert_eq!(Actor::Player(named()).require_named_player(), Ok(&named()));
        assert_eq!(Actor::Admin(named()).require_named_player(), Ok(&named()));
        assert_eq!(
            Actor::Player(player()).require_named_player(),
            Err(PlayerRefusal::DisplayNameRequired)
        );
        assert_eq!(
            Actor::Anonymous.require_named_player(),
            Err(PlayerRefusal::NotSignedIn(NotSignedIn))
        );
        assert_eq!(
            Actor::Admin(player()).require_admin(),
            Err(AdminRefusal::DisplayNameRequired)
        );
    }

    #[test]
    fn only_the_admin_actor_is_an_admin() {
        assert!(Actor::Admin(player()).is_admin());
        assert!(!Actor::Player(player()).is_admin());
        assert!(!Actor::Anonymous.is_admin());
        assert!(!Actor::System.is_admin());
    }
}
