//! The one JSON shape every API error shares (spec rule 6.4.1).

use application::account::{DeleteAccountError, SetDisplayNameError};
use application::actor::{AdminRefusal, NotSignedIn, PlayerRefusal};
use application::admin::{ListBlockedAccountsError, ListPlayersError, RemovePlayerError};
use application::ballot::{ReadBallotError, SetPickError};
use application::session::{SignInError, SignOutError};
use application::storage::StorageError;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use domain::ballot::PickRefusal;
use serde::Serialize;
use utoipa::ToSchema;

/// A stable, machine-readable error code. Clients branch on it, so a code is never renamed.
#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    NotFound,
    PayloadTooLarge,
    DatabaseUnavailable,
    /// The request has no live session. Only this and `SessionEnded` answer 401; an operation refuses with this,
    /// and the ended-session layer reports a request that presented a token as `SessionEnded`.
    NotSignedIn,
    /// The request carries a session token the server no longer knows: expired, signed out or never issued
    /// (spec rule 4.8.10.4).
    SessionEnded,
    Internal,
    /// A mutation came from a page of another origin, or from no page at all (spec rule 3.2.6).
    OriginRefused,
    /// A mutation's body was not declared as JSON (spec rule 3.2.6).
    JsonRequired,
    /// A body declared as JSON is not what the operation takes.
    InvalidBody,
    /// The path is an operation's, but the method is not.
    MethodNotAllowed,
    /// The server has no Google client configured, so nobody can sign in with Google.
    SignInUnavailable,
    /// Another player holds the display name, in this case or another (spec rule 1.6.2).
    DisplayNameTaken,
    /// The display name is outside the bounds of spec rule 6.5.2.
    DisplayNameInvalid,
    /// Only the admin may call the operation (spec rule 3.3.3).
    AdminOnly,
    /// The admin asked to remove themself (spec rule 4.8.8.3).
    CannotRemoveYourself,
    /// No player has the ID: removed or deleted meanwhile, or never there.
    PlayerNotFound,
    /// The client or session went past its rate limit (spec rule 6.5.3).
    TooManyRequests,
    /// Sign-in was fetched as something other than a page, such as an image another site embeds; only a navigation
    /// reaches sign-in, so no site can spend its visitors' sign-in limit.
    NavigationRequired,
    /// No season is stored yet, so there is no current season.
    NoSeason,
    /// The player has not chosen a display name yet, and may only read who they are, set a name, sign out or
    /// delete the account (plan decision D7).
    DisplayNameRequired,
    /// The season's lock instant has passed, so no pick can change (spec rule 1.2.5).
    Locked,
    /// The season has no nominees yet, so there is nothing to pick (spec rule 4.2.18).
    NotOpen,
    /// The category is not the season's, or the nominee is not one of that category's (spec rule 1.2.2).
    InvalidPick,
}

impl ErrorCode {
    fn status(self) -> StatusCode {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::DatabaseUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::NotSignedIn | Self::SessionEnded => StatusCode::UNAUTHORIZED,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::OriginRefused => StatusCode::FORBIDDEN,
            Self::JsonRequired => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::InvalidBody => StatusCode::BAD_REQUEST,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::SignInUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::DisplayNameTaken => StatusCode::CONFLICT,
            Self::DisplayNameInvalid => StatusCode::BAD_REQUEST,
            Self::AdminOnly => StatusCode::FORBIDDEN,
            Self::CannotRemoveYourself => StatusCode::CONFLICT,
            Self::PlayerNotFound => StatusCode::NOT_FOUND,
            Self::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            Self::NavigationRequired => StatusCode::FORBIDDEN,
            Self::NoSeason => StatusCode::NOT_FOUND,
            Self::DisplayNameRequired => StatusCode::FORBIDDEN,
            Self::Locked | Self::NotOpen => StatusCode::CONFLICT,
            Self::InvalidPick => StatusCode::UNPROCESSABLE_ENTITY,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct ApiError {
    code: ErrorCode,
    message: String,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// Refuses a body larger than any operation takes, whether its length was declared or found while reading.
    pub fn payload_too_large() -> Self {
        Self::new(ErrorCode::PayloadTooLarge, "The request body is too large.")
    }

    pub fn too_many_requests() -> Self {
        Self::new(
            ErrorCode::TooManyRequests,
            "Too many requests at once. Wait a moment, then try again.",
        )
    }

    pub fn navigation_required() -> Self {
        Self::new(ErrorCode::NavigationRequired, "Sign in from the app's sign-in page.")
    }

    pub fn session_ended() -> Self {
        Self::new(
            ErrorCode::SessionEnded,
            "You've been signed out. Sign in to pick up where you left off.",
        )
    }

    pub fn sign_in_unavailable() -> Self {
        Self::new(
            ErrorCode::SignInUnavailable,
            "Sign-in with Google is not set up on this server.",
        )
    }

    pub fn no_season() -> Self {
        Self::new(ErrorCode::NoSeason, "No season has been set up yet.")
    }

    /// The failure is the server's own, and has been logged where it happened.
    pub fn internal() -> Self {
        Self::new(ErrorCode::Internal, SERVER_FAILED)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.code.status(), Json(self)).into_response()
    }
}

/// What a client is told when the failure is the server's own: the frontend's `SERVER_FAILED` too.
const SERVER_FAILED: &str = "Something went wrong on our side. Try again.";

impl From<NotSignedIn> for ApiError {
    fn from(_: NotSignedIn) -> Self {
        Self::new(ErrorCode::NotSignedIn, "Sign in to continue.")
    }
}

/// The storage adapter has logged the cause; the client learns only that the failure is not its own.
/// A pool timeout is a storage failure too, so it answers 500; of the storage failures, only readiness answers 503 (plan decision D25).
impl From<StorageError> for ApiError {
    fn from(_: StorageError) -> Self {
        Self::new(ErrorCode::Internal, SERVER_FAILED)
    }
}

impl From<SignInError> for ApiError {
    fn from(error: SignInError) -> Self {
        match error {
            // No JSON route signs in with unverified claims: the callback redirects with `failure=unverified_email`,
            // and the fake route's claims are always verified. Reaching this is the server's own fault.
            SignInError::UnverifiedEmail(_) => Self::internal(),
            // The callback and the fake route both redirect a blocked account to its refusal.
            SignInError::Blocked => Self::internal(),
            // The use case has logged the cause.
            SignInError::NoToken(_) => Self::internal(),
            SignInError::Storage(failure) => failure.into(),
        }
    }
}

impl From<AdminRefusal> for ApiError {
    fn from(refusal: AdminRefusal) -> Self {
        match refusal {
            AdminRefusal::NotSignedIn(refusal) => refusal.into(),
            AdminRefusal::NotAdmin => Self::new(ErrorCode::AdminOnly, "Only the admin can do that."),
            AdminRefusal::DisplayNameRequired => display_name_required(),
        }
    }
}

impl From<PlayerRefusal> for ApiError {
    fn from(refusal: PlayerRefusal) -> Self {
        match refusal {
            PlayerRefusal::NotSignedIn(refusal) => refusal.into(),
            PlayerRefusal::DisplayNameRequired => display_name_required(),
        }
    }
}

fn display_name_required() -> ApiError {
    ApiError::new(ErrorCode::DisplayNameRequired, "Choose a display name first.")
}

impl From<ReadBallotError> for ApiError {
    fn from(error: ReadBallotError) -> Self {
        match error {
            ReadBallotError::NotPlaying(refusal) => refusal.into(),
            ReadBallotError::NoSeason => Self::no_season(),
            ReadBallotError::Storage(failure) => failure.into(),
        }
    }
}

/// The ballot page shows the message beside the category whose save failed (spec rule 6.4.2).
impl From<SetPickError> for ApiError {
    fn from(error: SetPickError) -> Self {
        match error {
            SetPickError::NotPlaying(refusal) => refusal.into(),
            SetPickError::NoSeason => Self::no_season(),
            SetPickError::Refused(PickRefusal::Locked) => {
                Self::new(ErrorCode::Locked, "Picks are locked: the ceremony has begun.")
            }
            SetPickError::Refused(PickRefusal::NotOpen) => Self::new(ErrorCode::NotOpen, "The nominees aren’t in yet."),
            SetPickError::Refused(PickRefusal::NoSuchCategory | PickRefusal::NomineeNotInCategory) => {
                Self::new(ErrorCode::InvalidPick, "That nominee isn’t in this category.")
            }
            SetPickError::Storage(failure) => failure.into(),
        }
    }
}

impl From<ListPlayersError> for ApiError {
    fn from(error: ListPlayersError) -> Self {
        match error {
            ListPlayersError::Refused(refusal) => refusal.into(),
            ListPlayersError::Storage(failure) => failure.into(),
        }
    }
}

impl From<ListBlockedAccountsError> for ApiError {
    fn from(error: ListBlockedAccountsError) -> Self {
        match error {
            ListBlockedAccountsError::Refused(refusal) => refusal.into(),
            ListBlockedAccountsError::Storage(failure) => failure.into(),
        }
    }
}

/// The admin page shows the message in the confirmation it came from.
impl From<RemovePlayerError> for ApiError {
    fn from(error: RemovePlayerError) -> Self {
        match error {
            RemovePlayerError::Refused(refusal) => refusal.into(),
            RemovePlayerError::Themself => Self::new(ErrorCode::CannotRemoveYourself, "You can’t remove yourself."),
            RemovePlayerError::NoSuchPlayer => {
                Self::new(ErrorCode::PlayerNotFound, "That player has already left the game.")
            }
            RemovePlayerError::Storage(failure) => failure.into(),
        }
    }
}

/// The name step shows both messages beside the field (spec rule 4.8.2.3).
impl From<SetDisplayNameError> for ApiError {
    fn from(error: SetDisplayNameError) -> Self {
        match error {
            SetDisplayNameError::NotSignedIn(refusal) => refusal.into(),
            SetDisplayNameError::Invalid(_) => Self::new(ErrorCode::DisplayNameInvalid, "Use 1–40 characters."),
            SetDisplayNameError::Taken => Self::new(ErrorCode::DisplayNameTaken, "That name is taken. Try another."),
            SetDisplayNameError::Storage(failure) => failure.into(),
        }
    }
}

impl From<DeleteAccountError> for ApiError {
    fn from(error: DeleteAccountError) -> Self {
        match error {
            DeleteAccountError::NotSignedIn(refusal) => refusal.into(),
            DeleteAccountError::Storage(failure) => failure.into(),
        }
    }
}

impl From<SignOutError> for ApiError {
    fn from(error: SignOutError) -> Self {
        match error {
            SignOutError::NotSignedIn(refusal) => refusal.into(),
            SignOutError::Storage(failure) => failure.into(),
        }
    }
}

/// Answers any `/api` path that is not an operation (spec rule 2.4.2).
pub async fn unknown_operation() -> ApiError {
    ApiError::new(ErrorCode::NotFound, "No such API operation.")
}

/// Answers an operation's path called with a method it does not take, in the shared shape (spec rule 6.4.1).
pub async fn unsupported_method() -> ApiError {
    ApiError::new(ErrorCode::MethodNotAllowed, "This operation does not take that method.")
}
