//! The cookies the server sets: the session cookie (spec rules 3.2.1 and 3.2.2),
//! and the cookie that keeps a sign-in attempt until Google sends the browser back (spec rule 3.1.1).

use application::session_token::SessionToken;
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use axum::response::AppendHeaders;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use super::sign_in::{PendingSignIn, ReturnPath};
use crate::google::SignInAttempt;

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

macro_rules! sign_in_cookie_name {
    () => {
        "__Host-sign-in"
    };
}

const SIGN_IN_COOKIE: &str = sign_in_cookie_name!();

/// Long enough to choose an account and consent at Google; an attempt older than that is refused.
const SIGN_IN_MAX_AGE_SECONDS: u32 = 10 * 60;

/// The longest a browser keeps a cookie. The server ends a session 90 days after its last use (spec rule 3.2.4);
/// the cookie only has to outlive that.
const COOKIE_MAX_AGE_SECONDS: u32 = 400 * 24 * 60 * 60;

/// Makes the browser forget its session.
pub const CLEARED_SESSION_COOKIE: HeaderValue =
    HeaderValue::from_static(concat!(session_cookie_name!(), "=; Max-Age=0; ", cookie_attributes!()));

/// Makes the browser forget its sign-in attempt, which the callback uses once whatever its outcome.
pub const CLEARED_SIGN_IN_COOKIE: HeaderValue =
    HeaderValue::from_static(concat!(sign_in_cookie_name!(), "=; Max-Age=0; ", cookie_attributes!()));

/// `Set-Cookie` headers as a handler returns them. They are appended, so one response can set several cookies.
pub type SetCookies<const N: usize> = AppendHeaders<[(HeaderName, HeaderValue); N]>;

pub fn set_cookies<const N: usize>(cookies: [HeaderValue; N]) -> SetCookies<N> {
    AppendHeaders(cookies.map(|cookie| (SET_COOKIE, cookie)))
}

/// Gives the browser the token of the session it now holds.
#[expect(
    clippy::expect_used,
    reason = "64 hexadecimal digits, a number and fixed ASCII text are always a header value"
)]
pub fn session_cookie(token: &SessionToken) -> HeaderValue {
    let in_hex: String = token.expose_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
    let cookie = format!(
        concat!(session_cookie_name!(), "={}; Max-Age={}; ", cookie_attributes!()),
        in_hex, COOKIE_MAX_AGE_SECONDS
    );
    HeaderValue::from_str(&cookie).expect("a session cookie is visible ASCII")
}

/// The session token a request carries, if it carries one this server could have issued.
///
/// A cookie of the right name that is no token is skipped, so it cannot hide a valid one.
pub fn presented_token(headers: &HeaderMap) -> Option<SessionToken> {
    cookie_values(headers, SESSION_COOKIE).find_map(token_from_hex)
}

/// Keeps `pending` in the browser until the callback, as its state, nonce, verifier and return path,
/// each in unpadded base64url and joined by dots.
#[expect(
    clippy::expect_used,
    reason = "base64url, dots, a number and fixed ASCII text are always a header value"
)]
pub fn sign_in_cookie(pending: &PendingSignIn) -> HeaderValue {
    let attempt = &pending.attempt;
    let cookie = format!(
        concat!(
            sign_in_cookie_name!(),
            "={}.{}.{}.{}; Max-Age={}; ",
            cookie_attributes!()
        ),
        attempt.state(),
        attempt.nonce(),
        attempt.code_verifier(),
        URL_SAFE_NO_PAD.encode(pending.return_path.as_str()),
        SIGN_IN_MAX_AGE_SECONDS
    );
    HeaderValue::from_str(&cookie).expect("a sign-in cookie is visible ASCII")
}

/// The sign-in attempt a request carries back, if it carries one in the form `sign_in_cookie` writes.
pub fn presented_sign_in(headers: &HeaderMap) -> Option<PendingSignIn> {
    cookie_values(headers, SIGN_IN_COOKIE).find_map(|value| {
        let value = str::from_utf8(value).ok()?;
        let mut parts = value.split('.');
        let (Some(state), Some(nonce), Some(verifier), Some(return_path), None) =
            (parts.next(), parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return None;
        };
        let return_path = String::from_utf8(URL_SAFE_NO_PAD.decode(return_path).ok()?).ok()?;
        Some(PendingSignIn {
            attempt: SignInAttempt::from_parts(state, nonce, verifier)?,
            return_path: ReturnPath::parse(&return_path)?,
        })
    })
}

/// The values of every cookie named `name` that the request carries.
///
/// The header is read as bytes, because another cookie of this host may hold bytes that are not ASCII.
pub(super) fn cookie_values<'a>(headers: &'a HeaderMap, name: &'a str) -> impl Iterator<Item = &'a [u8]> {
    headers
        .get_all(COOKIE)
        .iter()
        .flat_map(|header| header.as_bytes().split(|byte| *byte == b';'))
        .filter_map(move |cookie| cookie.trim_ascii().strip_prefix(name.as_bytes())?.strip_prefix(b"="))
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
