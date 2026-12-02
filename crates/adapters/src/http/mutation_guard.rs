//! Refuses a mutation that a page of another origin could have sent (spec rule 3.2.6).
//!
//! A cross-site page can make a browser send a form post, with the session cookie if `SameSite` allows it.
//! It cannot send a JSON body without the browser asking this server first, and it cannot forge `Origin`.

use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::header::{CONTENT_TYPE, ORIGIN};
use axum::middleware::Next;
use axum::response::Response;

use super::ApiState;
use super::error::{ApiError, ErrorCode};

/// Passes a read untouched. Passes a mutation only if its `Origin` is the canonical origin, byte for byte,
/// and its `Content-Type` is JSON; otherwise answers 403 or 415, before any operation runs.
pub async fn refuse_foreign_or_non_json_mutation(
    State(state): State<ApiState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if request.method().is_safe() {
        return Ok(next.run(request).await);
    }
    let headers = request.headers();
    let from_the_app = headers
        .get(ORIGIN)
        .is_some_and(|origin| origin.as_bytes() == state.canonical_origin.as_str().as_bytes());
    if !from_the_app {
        return Err(ApiError::new(
            ErrorCode::OriginRefused,
            "This request did not come from the app.",
        ));
    }
    if !declares_json(headers) {
        return Err(ApiError::new(ErrorCode::JsonRequired, "The request body must be JSON."));
    }
    Ok(next.run(request).await)
}

/// Whether `Content-Type` is `application/json`, with or without parameters such as a charset.
fn declares_json(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"))
}
