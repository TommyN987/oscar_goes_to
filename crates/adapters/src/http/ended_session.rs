//! Tells a browser that presents a session the server no longer knows that its session has ended,
//! and makes it forget the cookie (finding 6.7 of the P3.2 review; spec rule 4.8.10.4).

use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use super::cookies::{CLEARED_SESSION_COOKIE, presented_token, set_cookies};
use super::error::ApiError;

/// Turns a 401 to a request that presented a session token into `session_ended`, with the cookie cleared.
///
/// Precondition: only a refusal for want of a session answers 401 (`ErrorCode::status`).
/// A request without a well-formed token keeps its `not_signed_in`, so a first visit reads as one.
///
/// Known gap, not fixed: the cleared cookie replaces whatever session cookie the browser holds when the answer arrives.
/// A request with an old token still in flight while the player signs in elsewhere signs the new session out.
pub async fn report_ended_session(request: Request, next: Next) -> Response {
    let presented_a_token = presented_token(request.headers()).is_some();
    let response = next.run(request).await;
    if presented_a_token && response.status() == StatusCode::UNAUTHORIZED {
        return (set_cookies([CLEARED_SESSION_COOKIE]), ApiError::session_ended()).into_response();
    }
    response
}
