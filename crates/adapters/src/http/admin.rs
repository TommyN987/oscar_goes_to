//! The admin's player operations: list players, remove a player and list the blocked accounts
//! (spec rules 1.6.7, 3.3.3 and 4.8.8.1–4.8.8.4).

use application::admin;
use application::storage::{BlockedAccount, ListedPlayer};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use domain::player::PlayerId;
use domain::time::UtcInstant;
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::ToSchema;

use super::ApiState;
use super::error::ApiError;
use super::json_body::{ApiJson, EmptyObject};
use super::session::{RequestActor, SignedInActor};

/// A player as the admin's list shows them.
#[derive(Serialize, ToSchema)]
pub struct AdminPlayer {
    id: i64,
    /// Null until the player has chosen one.
    #[schema(required = true)]
    display_name: Option<String>,
    email: String,
    /// When the player first signed in, in RFC 3339, UTC.
    #[schema(format = DateTime)]
    joined_at: String,
}

impl TryFrom<ListedPlayer> for AdminPlayer {
    type Error = ApiError;

    fn try_from(player: ListedPlayer) -> Result<Self, ApiError> {
        Ok(Self {
            id: player.id.value(),
            display_name: player.display_name.map(|name| name.as_str().to_owned()),
            email: player.email,
            joined_at: rfc_3339(player.joined_at)?,
        })
    }
}

/// A Google account the admin has removed, as the blocked list shows it.
#[derive(Serialize, ToSchema)]
pub struct AdminBlockedAccount {
    email: String,
    /// When the admin removed the player, in RFC 3339, UTC.
    #[schema(format = DateTime)]
    removed_at: String,
}

impl TryFrom<BlockedAccount> for AdminBlockedAccount {
    type Error = ApiError;

    fn try_from(account: BlockedAccount) -> Result<Self, ApiError> {
        Ok(Self {
            email: account.email,
            removed_at: rfc_3339(account.removed_at)?,
        })
    }
}

/// An instant the store gave back, written as RFC 3339; one outside what RFC 3339 can write is the server's fault.
fn rfc_3339(instant: UtcInstant) -> Result<String, ApiError> {
    let nanos = i128::from(instant.millis_since_epoch()) * 1_000_000;
    let formatted = OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|instant| instant.format(&Rfc3339).ok());
    formatted.ok_or_else(|| {
        tracing::error!("a stored instant cannot be written as RFC 3339");
        ApiError::internal()
    })
}

/// List players
///
/// Every player, newest first, with name, email and when they joined; for the admin only
/// (spec rules 3.3.3, 3.5.3 and 4.8.8.1).
#[utoipa::path(
    get,
    path = "/admin/players",
    operation_id = "list_players",
    tag = "admin",
    responses(
        (status = OK, description = "Every player, newest first.", body = Vec<AdminPlayer>),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The player is not the admin (`admin_only`).", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn list_players(
    State(state): State<ApiState>,
    RequestActor(actor): RequestActor,
) -> Result<Json<Vec<AdminPlayer>>, ApiError> {
    let players = admin::list_players(&actor, &state.storage).await?;
    Ok(Json(
        players
            .into_iter()
            .map(AdminPlayer::try_from)
            .collect::<Result<_, _>>()?,
    ))
}

/// Remove a player
///
/// Deletes the player with their predictions and sessions, and blocks their Google account, so their next sign-in
/// ends on the refusal; for the admin only, who cannot remove themself (spec rules 1.6.7, 3.2.5 and 4.8.8.3).
#[utoipa::path(
    delete,
    path = "/admin/players/{player_id}",
    operation_id = "remove_player",
    tag = "admin",
    params(("player_id" = i64, Path, description = "The player to remove.")),
    request_body = EmptyObject,
    responses(
        (status = NO_CONTENT, description = "The player is removed, and their Google account blocked."),
        (status = BAD_REQUEST, description = "The body cannot be read as this operation's input.", body = ApiError),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The request did not come from the app, or the player is not the admin (`admin_only`).", body = ApiError),
        (status = NOT_FOUND, description = "No player has this ID (`player_not_found`).", body = ApiError),
        (status = CONFLICT, description = "The admin cannot remove themself (`cannot_remove_yourself`).", body = ApiError),
        (status = PAYLOAD_TOO_LARGE, description = "The body is too large.", body = ApiError),
        (status = TOO_MANY_REQUESTS, description = "The session went past its write limit (`too_many_requests`).", body = ApiError, headers(("Retry-After" = u64, description = "Whole seconds until a retry can pass."))),
        (status = UNSUPPORTED_MEDIA_TYPE, description = "The body is not declared as JSON.", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn remove_player(
    State(state): State<ApiState>,
    SignedInActor(actor): SignedInActor,
    Path(player_id): Path<String>,
    ApiJson(EmptyObject {}): ApiJson<EmptyObject>,
) -> Result<StatusCode, ApiError> {
    let Ok(player) = player_id.parse().map(PlayerId::new) else {
        // An ID that is not a number names no player, and gets the same answer as one that is gone;
        // only the admin may learn that, so who is asking is decided first (spec rule 3.3.3).
        actor.require_admin()?;
        return Err(admin::RemovePlayerError::NoSuchPlayer.into());
    };
    admin::remove_player(&actor, player, &state.storage, state.clock.as_ref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// List blocked accounts
///
/// Every Google account the admin has removed, the most recently removed first, with its email and when;
/// for the admin only (spec rules 3.3.3 and 4.8.8.4).
#[utoipa::path(
    get,
    path = "/admin/blocked-accounts",
    operation_id = "list_blocked_accounts",
    tag = "admin",
    responses(
        (status = OK, description = "Every blocked account, the most recently removed first.", body = Vec<AdminBlockedAccount>),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The player is not the admin (`admin_only`).", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn list_blocked_accounts(
    State(state): State<ApiState>,
    RequestActor(actor): RequestActor,
) -> Result<Json<Vec<AdminBlockedAccount>>, ApiError> {
    let blocked = admin::list_blocked_accounts(&actor, &state.storage).await?;
    Ok(Json(
        blocked
            .into_iter()
            .map(AdminBlockedAccount::try_from)
            .collect::<Result<_, _>>()?,
    ))
}
