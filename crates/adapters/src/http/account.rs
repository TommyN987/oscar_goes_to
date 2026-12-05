//! The account operations: set display name (spec rules 1.6.2 and 3.1.3) and delete my account (spec rule 1.6.6).

use application::account;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::ToSchema;

use super::ApiState;
use super::cookies::{CLEARED_SESSION_COOKIE, SetCookies, set_cookies};
use super::error::ApiError;
use super::json_body::{ApiJson, EmptyObject};
use super::session::SignedInActor;

/// The name a player asks to be shown as.
#[derive(Deserialize, ToSchema)]
pub struct DisplayNameInput {
    /// 1 to 40 characters, without control characters; surrounding whitespace is dropped.
    display_name: String,
}

/// Set display name
///
/// Gives the signed-in player a display name, unique ignoring case: on the name step of a first sign-in
/// (spec rule 3.1.3), and whenever they change it (spec rule 1.6.2).
#[utoipa::path(
    put,
    path = "/account/display-name",
    operation_id = "set_display_name",
    tag = "account",
    request_body = DisplayNameInput,
    responses(
        (status = NO_CONTENT, description = "The name is the player's."),
        (status = BAD_REQUEST, description = "The body cannot be read as this operation's input (`invalid_body`), or the name is out of bounds (`display_name_invalid`).", body = ApiError),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The request did not come from the app.", body = ApiError),
        (status = CONFLICT, description = "Another player holds the name, in this case or another (`display_name_taken`).", body = ApiError),
        (status = PAYLOAD_TOO_LARGE, description = "The body is too large.", body = ApiError),
        (status = TOO_MANY_REQUESTS, description = "The session went past its write limit (`too_many_requests`).", body = ApiError, headers(("Retry-After" = u64, description = "Whole seconds until a retry can pass."))),
        (status = UNSUPPORTED_MEDIA_TYPE, description = "The body is not declared as JSON.", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn set_display_name(
    State(state): State<ApiState>,
    SignedInActor(actor): SignedInActor,
    ApiJson(input): ApiJson<DisplayNameInput>,
) -> Result<StatusCode, ApiError> {
    account::set_display_name(&actor, &input.display_name, &state.storage).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Delete my account
///
/// Deletes the signed-in player and everything that references them, their sessions included,
/// and clears the session cookie (spec rules 1.6.6 and 3.2.5). The Google account is not blocked.
#[utoipa::path(
    delete,
    path = "/account",
    operation_id = "delete_my_account",
    tag = "account",
    request_body = EmptyObject,
    responses(
        (status = NO_CONTENT, description = "The account is deleted, and the browser's session cookie cleared."),
        (status = BAD_REQUEST, description = "The body cannot be read as this operation's input.", body = ApiError),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The request did not come from the app.", body = ApiError),
        (status = PAYLOAD_TOO_LARGE, description = "The body is too large.", body = ApiError),
        (status = TOO_MANY_REQUESTS, description = "The session went past its write limit (`too_many_requests`).", body = ApiError, headers(("Retry-After" = u64, description = "Whole seconds until a retry can pass."))),
        (status = UNSUPPORTED_MEDIA_TYPE, description = "The body is not declared as JSON.", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn delete_my_account(
    State(state): State<ApiState>,
    SignedInActor(actor): SignedInActor,
    ApiJson(EmptyObject {}): ApiJson<EmptyObject>,
) -> Result<(StatusCode, SetCookies<1>), ApiError> {
    account::delete_account(&actor, &state.storage).await?;
    Ok((StatusCode::NO_CONTENT, set_cookies([CLEARED_SESSION_COOKIE])))
}
