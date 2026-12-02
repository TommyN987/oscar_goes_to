//! A request body read as JSON, and refused in the shape every API error shares (spec rule 6.4.1).

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::http::StatusCode;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use utoipa::ToSchema;

use super::error::{ApiError, ErrorCode};

/// The body of a mutation, parsed as `T`. The router caps every body the API reads, so a body that declares
/// no length is refused once it grows past the cap (spec rule 6.5.2).
pub struct ApiJson<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(request, state).await {
            Ok(Json(body)) => Ok(Self(body)),
            Err(rejection) => Err(refusal(&rejection)),
        }
    }
}

fn refusal(rejection: &JsonRejection) -> ApiError {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::payload_too_large()
    } else {
        ApiError::new(
            ErrorCode::InvalidBody,
            "The request body is not what this operation takes.",
        )
    }
}

/// The body of a mutation that takes no input. Rule 3.2.6 asks every mutation for a JSON body:
/// a client sends `{}`, and a field it adds is ignored.
#[derive(Deserialize, ToSchema)]
pub struct EmptyObject {}
