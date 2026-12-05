//! Sign-in with Google: start sends the browser to Google's consent page, and the callback signs the player in
//! (spec rules 3.1.1, 3.1.2, 3.1.4 and 3.1.7). A failed callback sends the browser to the sign-in page,
//! which shows why (spec rule 3.1.6).

use application::session::{self, SignInError};
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use utoipa::IntoParams;

use super::ApiState;
use super::cookies::{
    CLEARED_SIGN_IN_COOKIE, presented_sign_in, presented_token, session_cookie, set_cookies, sign_in_cookie,
};
use super::error::ApiError;
use crate::google::{GoogleSignIn, SignInAttempt};

/// A path on this origin for a sign-in to end on (spec rule 3.1.7).
///
/// Invariant: it starts with a `/` that no `/` or `\` follows, so no browser reads it as another host;
/// it holds visible ASCII only, so it fits a header unchanged and no browser strips a character from it;
/// and it is at most `MAX_BYTES` long, so the attempt cookie stays well under a browser's 4 KB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnPath(String);

impl ReturnPath {
    const MAX_BYTES: usize = 512;

    pub fn parse(candidate: &str) -> Option<Self> {
        if candidate.len() > Self::MAX_BYTES {
            return None;
        }
        let rest = candidate.strip_prefix('/')?;
        let leaves_the_origin = rest.starts_with('/') || rest.starts_with('\\');
        let visible_ascii = candidate.bytes().all(|byte| byte.is_ascii_graphic());
        (!leaves_the_origin && visible_ascii).then(|| Self(candidate.into()))
    }

    /// Where a sign-in ends when it was given no return path, or one outside the origin.
    pub fn home() -> Self {
        Self("/".into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A sign-in the browser has started: the attempt sent to Google, and where to end once it succeeds.
pub struct PendingSignIn {
    pub attempt: SignInAttempt,
    pub return_path: ReturnPath,
}

/// Why a callback signed nobody in, as the sign-in page reads it from `failure` (spec rules 3.1.6 and 4.8.10.2).
/// The callback is a page the browser navigates to, so the server's own failure is one too (finding 2.7 of the
/// P3.4 review).
#[derive(Debug, Clone, Copy)]
pub(super) enum SignInFailure {
    Canceled,
    GoogleError,
    UnverifiedEmail,
    /// The admin removed the account, so the sign-in page shows the refusal instead of the button (spec rule 3.1.5).
    Blocked,
    ServerError,
    /// The client went past its sign-in limit (spec rule 6.5.3), before the attempt reached sign-in.
    TooManyRequests,
}

impl SignInFailure {
    fn code(self) -> &'static str {
        match self {
            Self::Canceled => "canceled",
            Self::GoogleError => "google_error",
            Self::UnverifiedEmail => "unverified_email",
            Self::Blocked => "blocked",
            Self::ServerError => "server_error",
            Self::TooManyRequests => "too_many_requests",
        }
    }

    /// Ends the attempt on the sign-in page, which says why. The attempt's return path, when it has one
    /// other than home, rides along, so a retry still ends where the visit began.
    pub(super) fn back_to_sign_in(self, return_path: Option<&ReturnPath>) -> Response {
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.append_pair("failure", self.code());
        if let Some(path) = return_path.filter(|path| **path != ReturnPath::home()) {
            query.append_pair("return_to", path.as_str());
        }
        let sign_in_page = format!("/sign-in?{}", query.finish());
        (set_cookies([CLEARED_SIGN_IN_COOKIE]), Redirect::to(&sign_in_page)).into_response()
    }
}

impl ApiState {
    fn google_sign_in(&self) -> Result<&GoogleSignIn, ApiError> {
        self.google_sign_in.as_deref().ok_or_else(ApiError::sign_in_unavailable)
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StartSignInQuery {
    /// A path on this origin to end on once signed in, such as `/ballot`. Anything else ends on `/`.
    return_to: Option<String>,
    /// `true` asks Google to show its account chooser first, as the refusal of a removed account does
    /// (spec rule 4.8.10.3).
    choose_account: Option<bool>,
}

/// Start sign-in
///
/// Sends the browser to Google's consent page, and keeps the attempt's `state`, `nonce` and PKCE verifier
/// in a cookie until the callback (spec rule 3.1.1).
#[utoipa::path(
    get,
    path = "/session/sign-in",
    operation_id = "start_sign_in",
    tag = "session",
    params(StartSignInQuery),
    responses(
        (status = SEE_OTHER, description = "Google's consent page; or `/sign-in?failure=too_many_requests` once this client has gone past its sign-in limit (spec rule 6.5.3).", headers(("Location" = String))),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
        (status = SERVICE_UNAVAILABLE, description = "Sign-in with Google is not set up on this server.", body = ApiError),
        (status = FORBIDDEN, description = "The browser fetched it as something other than a page (`navigation_required`); only a navigation signs in.", body = ApiError),
    )
)]
pub async fn start_sign_in(
    State(state): State<ApiState>,
    query: Result<Query<StartSignInQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, ApiError> {
    let google = state.google_sign_in()?;
    let query = query.ok().map(|Query(query)| query);
    let choose_account = query.as_ref().and_then(|query| query.choose_account).unwrap_or(false);
    let return_path = query
        .and_then(|query| query.return_to)
        .and_then(|candidate| ReturnPath::parse(&candidate))
        .unwrap_or_else(ReturnPath::home);
    let attempt = SignInAttempt::generate().map_err(|error| {
        tracing::error!(
            error = &error as &dyn std::error::Error,
            "no sign-in attempt could be drawn"
        );
        ApiError::internal()
    })?;

    let consent_page = google.authorization_url(&attempt, choose_account);
    let pending = PendingSignIn { attempt, return_path };
    Ok((
        set_cookies([sign_in_cookie(&pending)]),
        Redirect::to(consent_page.as_str()),
    )
        .into_response())
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SignInCallbackQuery {
    /// The code to exchange for an ID token; absent when Google reports an error.
    code: Option<String>,
    /// The `state` the attempt sent to Google.
    state: Option<String>,
    /// Google's error code, such as `access_denied` when the player cancels consent.
    error: Option<String>,
}

/// Sign-in callback
///
/// Where Google sends the browser back. Signs the player in if the `state` is the attempt's and the ID token
/// passes every check, then ends on the attempt's return path (spec rules 3.1.1, 3.1.2 and 3.1.7).
/// Otherwise it ends on the sign-in page, whose `failure` says why (spec rule 3.1.6);
/// a Google account the admin removed ends there as `blocked` (spec rule 3.1.5).
#[utoipa::path(
    get,
    path = "/session/sign-in/callback",
    operation_id = "sign_in_callback",
    tag = "session",
    params(SignInCallbackQuery),
    responses(
        (status = SEE_OTHER, description = "The return path once signed in, or `/sign-in?failure=` `canceled`, `google_error`, `unverified_email` or `server_error`, with the attempt's `return_to`; or `/sign-in?failure=blocked` for an account the admin removed; or `/sign-in?failure=too_many_requests` once this client has gone past its sign-in limit (spec rule 6.5.3).", headers(("Location" = String))),
        (status = SERVICE_UNAVAILABLE, description = "Sign-in with Google is not set up on this server.", body = ApiError),
        (status = FORBIDDEN, description = "The browser fetched it as something other than a page (`navigation_required`); only a navigation signs in.", body = ApiError),
    )
)]
pub async fn sign_in_callback(
    State(state): State<ApiState>,
    headers: HeaderMap,
    query: Result<Query<SignInCallbackQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, ApiError> {
    let google = state.google_sign_in()?;
    let Some(pending) = presented_sign_in(&headers) else {
        tracing::warn!("a sign-in callback carried no attempt");
        return Ok(SignInFailure::GoogleError.back_to_sign_in(None));
    };
    let refuse = |failure: SignInFailure| Ok(failure.back_to_sign_in(Some(&pending.return_path)));
    let Ok(Query(query)) = query else {
        tracing::warn!("a sign-in callback's query could not be read");
        return refuse(SignInFailure::GoogleError);
    };
    if query.state.as_deref() != Some(pending.attempt.state()) {
        tracing::warn!("a sign-in callback's state is not its attempt's");
        return refuse(SignInFailure::GoogleError);
    }
    if let Some(error) = query.error {
        return refuse(if error == "access_denied" {
            tracing::info!("the player canceled consent at Google");
            SignInFailure::Canceled
        } else {
            tracing::warn!("Google answered the sign-in with an error");
            SignInFailure::GoogleError
        });
    }
    let Some(code) = query.code else {
        tracing::warn!("a sign-in callback carried neither a code nor an error");
        return refuse(SignInFailure::GoogleError);
    };

    // The adapter has logged why.
    let Ok(claims) = google.identify(&code, &pending.attempt, state.clock.now()).await else {
        return refuse(SignInFailure::GoogleError);
    };
    let signed_in = session::sign_in(
        claims,
        presented_token(&headers).as_ref(),
        &state.storage,
        state.clock.as_ref(),
    )
    .await;
    match signed_in {
        Ok(token) => Ok((
            set_cookies([session_cookie(&token), CLEARED_SIGN_IN_COOKIE]),
            Redirect::to(pending.return_path.as_str()),
        )
            .into_response()),
        Err(SignInError::UnverifiedEmail(_)) => refuse(SignInFailure::UnverifiedEmail),
        // A retry cannot succeed with this account, so the return path is dropped.
        Err(SignInError::Blocked) => Ok(SignInFailure::Blocked.back_to_sign_in(None)),
        // The use case or the storage adapter has logged the cause.
        Err(SignInError::NoToken(_) | SignInError::Storage(_)) => refuse(SignInFailure::ServerError),
    }
}
