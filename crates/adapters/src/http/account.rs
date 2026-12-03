//! The account operations: set display name (spec rules 1.6.2 and 3.1.3).

use application::account;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use utoipa::ToSchema;

use super::ApiState;
use super::error::ApiError;
use super::json_body::ApiJson;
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
