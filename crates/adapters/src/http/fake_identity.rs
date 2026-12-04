//! The fake identity adapter: sign-in as a player of the caller's choice, without Google (spec rule 2.2.3).
//!
//! This module is compiled only with the `fake-identity` feature, which the release image is built without
//! (spec rule 3.4.1). It is no API operation, so `openapi.json` never lists it (spec rule 4.6.1).

use application::session::{self, SignInError};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use domain::player::IdentityClaims;
use serde::Deserialize;

use super::ApiState;
use super::cookies::{SetCookies, presented_token, session_cookie, set_cookies};
use super::error::ApiError;
use super::json_body::ApiJson;
use super::sign_in::{ReturnPath, SignInFailure};

/// Where the route sits under `/api`. `scripts/smoke-image.sh` probes the same path on the release image.
pub const PATH: &str = "/fake-identity/sign-in";

/// The account the caller wants to be. The fake provider asserts its email as verified.
/// `return_to` is where to end once signed in, as the start of a Google sign-in takes it (spec rule 3.1.7).
#[derive(Deserialize)]
pub struct ChosenIdentity {
    subject: String,
    email: String,
    name: Option<String>,
    return_to: Option<String>,
}

pub async fn sign_in(
    State(state): State<ApiState>,
    headers: HeaderMap,
    ApiJson(chosen): ApiJson<ChosenIdentity>,
) -> Result<Response, ApiError> {
    // Checked as the Google callback checks it: a path off this origin ends at home.
    let return_path = chosen
        .return_to
        .map(|candidate| ReturnPath::parse(&candidate).unwrap_or_else(ReturnPath::home));
    let claims = IdentityClaims {
        subject: chosen.subject,
        email: chosen.email,
        email_verified: true,
        name: chosen.name,
    };

    let signed_in = session::sign_in(
        claims,
        presented_token(&headers).as_ref(),
        &state.storage,
        state.clock.as_ref(),
    )
    .await;
    // A removed account ends on its refusal, as the callback's does (spec rule 3.1.5).
    if matches!(signed_in, Err(SignInError::Blocked)) {
        return Ok(SignInFailure::Blocked.back_to_sign_in(None));
    }
    let token = signed_in?;
    let cookies: SetCookies<1> = set_cookies([session_cookie(&token)]);
    // Given a return path, the answer ends there like the callback's; without one, it only sets the cookie.
    Ok(match return_path {
        Some(path) => (cookies, Redirect::to(path.as_str())).into_response(),
        None => (StatusCode::NO_CONTENT, cookies).into_response(),
    })
}
