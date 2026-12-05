//! The session operations: who am I, sign out, and the actor a request acts for.

use application::actor::Actor;
use application::session::{self, SignedIn};
use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use domain::player::PlayerName;
use serde::Serialize;
use utoipa::ToSchema;

use super::ApiState;
use super::cookies::{CLEARED_SESSION_COOKIE, SetCookies, presented_token, set_cookies};
use super::error::ApiError;
use super::json_body::{ApiJson, EmptyObject};

/// Who the request acts for, read from its session cookie. A request without a live session is anonymous;
/// each use case decides what that means for it.
pub struct RequestActor(pub Actor);

impl FromRequestParts<ApiState> for RequestActor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &ApiState) -> Result<Self, Self::Rejection> {
        let presented = presented_token(&parts.headers);
        let actor = session::authenticate(
            presented.as_ref(),
            &state.storage,
            state.clock.as_ref(),
            &state.admin_emails,
        )
        .await?;
        Ok(Self(actor))
    }
}

/// A request with a live session, refused with 401 otherwise. A mutation takes it before its body,
/// so a missing session outranks a malformed body (spec rule 3.3.2). The use case still decides what the
/// actor may do.
pub struct SignedInActor(pub Actor);

impl FromRequestParts<ApiState> for SignedInActor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &ApiState) -> Result<Self, Self::Rejection> {
        let RequestActor(actor) = RequestActor::from_request_parts(parts, state).await?;
        actor.require_player()?;
        Ok(Self(actor))
    }
}

/// The signed-in player, as only that player sees themself.
#[derive(Serialize, ToSchema)]
pub struct WhoAmI {
    player_id: i64,
    email: String,
    /// Null until the player has chosen one.
    #[schema(required = true)]
    display_name: Option<String>,
    /// The name to offer while the player has chosen none.
    suggested_name: Option<String>,
    is_admin: bool,
}

impl From<SignedIn<'_>> for WhoAmI {
    fn from(signed_in: SignedIn<'_>) -> Self {
        let (display_name, suggested_name) = match &signed_in.player.name {
            PlayerName::Chosen(name) => (Some(name.as_str().to_owned()), None),
            PlayerName::NotChosen { suggested } => (None, suggested.clone()),
        };
        Self {
            player_id: signed_in.player.id.value(),
            email: signed_in.player.email.clone(),
            display_name,
            suggested_name,
            is_admin: signed_in.is_admin,
        }
    }
}

/// Who am I
///
/// The signed-in player, and whether the configuration names them an admin (spec rule 3.3.4).
#[utoipa::path(
    get,
    path = "/session",
    operation_id = "who_am_i",
    tag = "session",
    responses(
        (status = OK, description = "The signed-in player.", body = WhoAmI),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn who_am_i(RequestActor(actor): RequestActor) -> Result<Json<WhoAmI>, ApiError> {
    Ok(Json(session::who_am_i(&actor)?.into()))
}

/// Sign out
///
/// Ends every session of the signed-in player, on every device (spec rule 3.2.5).
#[utoipa::path(
    post,
    path = "/session/sign-out",
    operation_id = "sign_out",
    tag = "session",
    request_body = EmptyObject,
    responses(
        (status = NO_CONTENT, description = "The player is signed out everywhere."),
        (status = BAD_REQUEST, description = "The body cannot be read as this operation's input.", body = ApiError),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The request did not come from the app.", body = ApiError),
        (status = PAYLOAD_TOO_LARGE, description = "The body is too large.", body = ApiError),
        (status = TOO_MANY_REQUESTS, description = "The session went past its write limit (`too_many_requests`).", body = ApiError, headers(("Retry-After" = u64, description = "Whole seconds until a retry can pass."))),
        (status = UNSUPPORTED_MEDIA_TYPE, description = "The body is not declared as JSON.", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn sign_out(
    State(state): State<ApiState>,
    SignedInActor(actor): SignedInActor,
    ApiJson(EmptyObject {}): ApiJson<EmptyObject>,
) -> Result<(StatusCode, SetCookies<1>), ApiError> {
    session::sign_out(&actor, &state.storage).await?;
    Ok((StatusCode::NO_CONTENT, set_cookies([CLEARED_SESSION_COOKIE])))
}
