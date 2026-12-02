//! The session operations, and the cookie that carries a session (spec rules 3.2.1 and 3.2.2).

use application::actor::Actor;
use application::session::{self, SignedIn};
use application::session_token::SessionToken;
use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use domain::player::PlayerName;
use serde::Serialize;
use utoipa::ToSchema;

use super::ApiState;
use super::error::ApiError;
use super::json_body::{ApiJson, EmptyObject};

// The cookie's name and its fixed attributes are macros, not constants, so that `concat!` can put them
// into the cookie that clears a session, which is then checked when the server is compiled.

/// The prefix makes the browser itself refuse the cookie unless it is Secure, host-only and for every path.
macro_rules! session_cookie_name {
    () => {
        "__Host-session"
    };
}

/// Script cannot read the cookie, it travels over HTTPS only, and no cross-site request carries it
/// except a top-level GET navigation. No `Domain` attribute, so it is host-only.
macro_rules! cookie_attributes {
    () => {
        "Path=/; HttpOnly; Secure; SameSite=Lax"
    };
}

const SESSION_COOKIE: &str = session_cookie_name!();

/// The longest a browser keeps a cookie. The server ends a session 90 days after its last use (spec rule 3.2.4);
/// the cookie only has to outlive that.
const COOKIE_MAX_AGE_SECONDS: u32 = 400 * 24 * 60 * 60;

/// Makes the browser forget its session.
const CLEARED_SESSION_COOKIE: HeaderValue =
    HeaderValue::from_static(concat!(session_cookie_name!(), "=; Max-Age=0; ", cookie_attributes!()));

/// One response header, as a handler returns it.
pub type SetCookie = [(HeaderName, HeaderValue); 1];

/// Gives the browser the token of the session it now holds.
#[cfg_attr(
    not(feature = "fake-identity"),
    expect(
        dead_code,
        reason = "until the sign-in callback of plan item P3.4, only the fake sign-in issues a session"
    )
)]
#[expect(
    clippy::expect_used,
    reason = "64 hexadecimal digits, a number and fixed ASCII text are always a header value"
)]
pub fn session_cookie(token: &SessionToken) -> SetCookie {
    let in_hex: String = token.expose_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
    let cookie = format!(
        concat!(session_cookie_name!(), "={}; Max-Age={}; ", cookie_attributes!()),
        in_hex, COOKIE_MAX_AGE_SECONDS
    );
    let cookie = HeaderValue::from_str(&cookie).expect("a session cookie is visible ASCII");
    [(SET_COOKIE, cookie)]
}

/// The session token a request carries, if it carries one this server could have issued.
///
/// The header is read as bytes, because another cookie of this host may hold bytes that are not ASCII.
/// A cookie of the right name that is no token is skipped, so it cannot hide a valid one.
pub fn presented_token(headers: &HeaderMap) -> Option<SessionToken> {
    headers
        .get_all(COOKIE)
        .iter()
        .flat_map(|header| header.as_bytes().split(|byte| *byte == b';'))
        .filter_map(|cookie| {
            cookie
                .trim_ascii()
                .strip_prefix(SESSION_COOKIE.as_bytes())?
                .strip_prefix(b"=")
        })
        .find_map(token_from_hex)
}

/// Reads a token's bytes as lowercase hexadecimal digits, two to a byte: the only form `session_cookie` writes.
fn token_from_hex(digits: &[u8]) -> Option<SessionToken> {
    let (pairs, []) = digits.as_chunks::<2>() else {
        return None;
    };
    let mut bytes = [0; SessionToken::BYTES];
    if pairs.len() != bytes.len() {
        return None;
    }
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = (hex_digit(*high)? << 4) | hex_digit(*low)?;
    }
    Some(SessionToken::from_bytes(bytes))
}

fn hex_digit(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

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
    /// Absent until the player has chosen one.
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
        (status = UNSUPPORTED_MEDIA_TYPE, description = "The body is not declared as JSON.", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn sign_out(
    State(state): State<ApiState>,
    SignedInActor(actor): SignedInActor,
    ApiJson(EmptyObject {}): ApiJson<EmptyObject>,
) -> Result<(StatusCode, SetCookie), ApiError> {
    session::sign_out(&actor, &state.storage).await?;
    Ok((StatusCode::NO_CONTENT, [(SET_COOKIE, CLEARED_SESSION_COOKIE)]))
}
