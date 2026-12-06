//! A player's ballot: get my ballot, and set or clear one pick (spec rules 4.2.18, 1.2.1, 1.2.6 and 1.6.4).
//! Neither takes a player's ID: each acts for the session's player, the admin too.

use std::fmt;

use application::ballot;
use application::storage::{CurrentBallot, PickWrite};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use domain::ballot::PickKind as Kind;
use domain::season::{CategoryKey, NomineeKey};
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::ApiState;
use super::error::{ApiError, ErrorCode};
use super::json_body::ApiJson;
use super::session::{RequestActor, SignedInActor};

/// The asking player's picks in the current season.
#[derive(Serialize, ToSchema)]
pub struct Ballot {
    /// The season the picks are in: 99 for the 99th Academy Awards.
    ceremony: u32,
    /// Each category with a pick, in key order; a category without one is left out.
    picks: Vec<CategoryPicks>,
}

/// One category's picks, by the keys `get_current_season` gives.
#[derive(Serialize, ToSchema)]
pub struct CategoryPicks {
    category: String,
    /// The nominee picked to win, or null.
    #[schema(required = true)]
    will_win: Option<String>,
    /// The favorite, or null; it may name the same nominee as `will_win` (spec rule 1.2.3).
    #[schema(required = true)]
    should_win: Option<String>,
}

impl From<CurrentBallot> for Ballot {
    fn from(current: CurrentBallot) -> Self {
        Self {
            ceremony: current.ceremony,
            picks: current
                .ballot
                .categories()
                .map(|(category, picks)| CategoryPicks {
                    category: category.as_str().to_owned(),
                    will_win: picks.will_win.as_ref().map(|nominee| nominee.as_str().to_owned()),
                    should_win: picks.should_win.as_ref().map(|nominee| nominee.as_str().to_owned()),
                })
                .collect(),
        }
    }
}

// Only the document reads this type: the handler reads the path as text, so an unknown kind gets this API's own
// `invalid_pick`, not the framework's plain-text refusal.
/// The two questions a player answers per category: who will win, and who should.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "it describes the `kind` path parameter in the OpenAPI document only"
)]
pub enum PickKind {
    #[schema(rename = "will_win")]
    WillWin,
    #[schema(rename = "should_win")]
    ShouldWin,
}

/// The nominee to pick, or null to clear the pick.
#[derive(Deserialize, ToSchema)]
pub struct PickInput {
    /// A nominee's key in the category; null clears the pick. It must be present: `{}` is refused, so a client
    /// clears only by saying so.
    #[schema(value_type = Option<String>, required = true)]
    nominee: NomineeChoice,
}

/// A nominee's key, or null to clear the pick. Its own deserializer reads only what the body holds, so a missing
/// `nominee` is refused: serde reads a missing field of a type that deserializes as an `Option` as null.
struct NomineeChoice(Option<String>);

impl<'de> Deserialize<'de> for NomineeChoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ChoiceVisitor;

        impl Visitor<'_> for ChoiceVisitor {
            type Value = NomineeChoice;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a nominee's key, or null")
            }

            fn visit_unit<E: de::Error>(self) -> Result<NomineeChoice, E> {
                Ok(NomineeChoice(None))
            }

            fn visit_none<E: de::Error>(self) -> Result<NomineeChoice, E> {
                Ok(NomineeChoice(None))
            }

            fn visit_str<E: de::Error>(self, key: &str) -> Result<NomineeChoice, E> {
                Ok(NomineeChoice(Some(key.to_owned())))
            }
        }

        // `deserialize_any`, not `deserialize_option`: a missing field answers `deserialize_any` with an error.
        deserializer.deserialize_any(ChoiceVisitor)
    }
}

/// Get my ballot
///
/// The signed-in player's picks in the current season, in every phase; nobody reads another player's
/// (spec rules 1.2.6 and 1.6.4).
#[utoipa::path(
    get,
    path = "/ballot",
    operation_id = "get_my_ballot",
    tag = "ballot",
    responses(
        (status = OK, description = "The player's picks.", body = Ballot),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The player has not chosen a display name (`display_name_required`).", body = ApiError),
        (status = NOT_FOUND, description = "No season is stored yet (`no_season`).", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn get_my_ballot(
    State(state): State<ApiState>,
    RequestActor(actor): RequestActor,
) -> Result<Json<Ballot>, ApiError> {
    Ok(Json(ballot::read_my_ballot(&actor, &state.storage).await?.into()))
}

/// Set or clear one pick
///
/// Sets the signed-in player's will-win or should-win pick in one category of the current season, replacing the one
/// before it, or clears it; until the lock, by the server's time (spec rules 1.2.1, 1.2.4, 1.2.5 and 4.2.18).
#[utoipa::path(
    put,
    path = "/ballot/{category}/{kind}",
    operation_id = "set_or_clear_pick",
    tag = "ballot",
    params(
        ("category" = String, Path, description = "The category's key."),
        ("kind" = inline(PickKind), Path, description = "Which of the category's two picks."),
    ),
    request_body = PickInput,
    responses(
        (status = NO_CONTENT, description = "The pick is saved, or cleared."),
        (status = BAD_REQUEST, description = "The body cannot be read as this operation's input (`invalid_body`).", body = ApiError),
        (status = UNAUTHORIZED, description = "The request carries no live session.", body = ApiError),
        (status = FORBIDDEN, description = "The request did not come from the app, or the player has not chosen a display name (`display_name_required`).", body = ApiError),
        (status = NOT_FOUND, description = "No season is stored yet (`no_season`).", body = ApiError),
        (status = CONFLICT, description = "The picks are locked (`locked`), or the season has no nominees yet (`not_open`).", body = ApiError),
        (status = PAYLOAD_TOO_LARGE, description = "The body is too large.", body = ApiError),
        (status = UNSUPPORTED_MEDIA_TYPE, description = "The body is not declared as JSON.", body = ApiError),
        (status = UNPROCESSABLE_ENTITY, description = "No such category or kind, or the nominee is not one of the category's (`invalid_pick`). A malformed key or kind is refused before the season is read; a well-formed unknown one after the season's own refusals, such as `locked`.", body = ApiError),
        (status = TOO_MANY_REQUESTS, description = "The session went past its write limit (`too_many_requests`).", body = ApiError, headers(("Retry-After" = u64, description = "Whole seconds until a retry can pass."))),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn set_or_clear_pick(
    State(state): State<ApiState>,
    SignedInActor(actor): SignedInActor,
    Path((category, kind)): Path<(String, String)>,
    ApiJson(input): ApiJson<PickInput>,
) -> Result<StatusCode, ApiError> {
    let Some(write) = pick_write(&category, &kind, input.nominee.0.as_deref()) else {
        // A malformed key or an unknown kind names no pick. Who is asking is decided first, so a nameless player
        // learns D7's code whatever they sent.
        actor.require_named_player()?;
        return Err(ApiError::new(ErrorCode::InvalidPick, "There is no such pick to make."));
    };
    ballot::set_pick(&actor, write, &state.storage, state.clock.as_ref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The write the path and body name, or `None` when a key is malformed or the kind is neither of the two.
fn pick_write(category: &str, kind: &str, nominee: Option<&str>) -> Option<PickWrite> {
    let kind = match kind {
        "will_win" => Kind::WillWin,
        "should_win" => Kind::ShouldWin,
        _ => return None,
    };
    let nominee = match nominee {
        Some(key) => Some(NomineeKey::parse(key).ok()?),
        None => None,
    };
    Some(PickWrite {
        category: CategoryKey::parse(category).ok()?,
        kind,
        nominee,
    })
}
