//! The HTTP driver: the JSON API under `/api`, and the built SPA everywhere else.

mod account;
mod admin;
mod ballot;
mod body_limit;
mod cookies;
mod ended_session;
mod error;
#[cfg(feature = "fake-identity")]
mod fake_clock;
#[cfg(feature = "fake-identity")]
mod fake_identity;
mod health;
mod instant;
mod json_body;
mod mutation_guard;
mod rate_limit;
mod request_telemetry;
mod season;
mod security_headers;
mod session;
mod sign_in;
mod spa;

use std::sync::Arc;

use application::admin_emails::AdminEmails;
use application::clock::Clock;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::HeaderValue;
use axum::http::header::CACHE_CONTROL;
use axum::middleware;
use tower_http::set_header::SetResponseHeaderLayer;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

pub use spa::Spa;

/// The largest request body the server accepts, in bytes (spec rule 6.5.2).
/// Every body the API takes is a few fields of JSON.
pub const MAX_REQUEST_BODY_BYTES: usize = 16 * 1024;

use crate::config::CanonicalOrigin;
use crate::google::GoogleSignIn;
use crate::postgres::PostgresStorage;
use crate::telemetry::Telemetry;

/// An API answer may depend on the session cookie, or set it, so no cache between server and browser keeps one.
const NEVER_STORE: HeaderValue = HeaderValue::from_static("no-store");

/// What the API operations work with: storage, the clock, who the configuration names an admin,
/// and the origin a mutation must come from.
#[derive(Clone)]
pub struct ApiState {
    storage: PostgresStorage,
    clock: Arc<dyn Clock>,
    admin_emails: Arc<AdminEmails>,
    canonical_origin: Arc<CanonicalOrigin>,
    /// Absent until the OAuth client is configured; sign-in with Google then answers 503.
    google_sign_in: Option<Arc<GoogleSignIn>>,
}

impl ApiState {
    pub fn new(
        storage: PostgresStorage,
        clock: Arc<dyn Clock>,
        admin_emails: AdminEmails,
        canonical_origin: CanonicalOrigin,
    ) -> Self {
        Self {
            storage,
            clock,
            admin_emails: Arc::new(admin_emails),
            canonical_origin: Arc::new(canonical_origin),
            google_sign_in: None,
        }
    }

    /// Lets players sign in with the Google client `google`.
    #[must_use]
    pub fn with_google_sign_in(self, google: GoogleSignIn) -> Self {
        Self {
            google_sign_in: Some(Arc::new(google)),
            ..self
        }
    }
}

#[derive(OpenApi)]
#[openapi(info(
    title = "The Gold Ballot API",
    description = "The JSON API of The Gold Ballot, an Oscar prediction game."
))]
struct ApiDoc;

/// The API operations, each registered once for both routing and the OpenAPI document.
fn api() -> OpenApiRouter<ApiState> {
    let operations = OpenApiRouter::new()
        .routes(routes!(health::liveness))
        .routes(routes!(health::readiness))
        .routes(routes!(session::who_am_i))
        .routes(routes!(session::sign_out))
        .routes(routes!(season::get_current_season))
        .routes(routes!(account::set_display_name))
        .routes(routes!(account::delete_my_account))
        .routes(routes!(admin::list_players))
        .routes(routes!(admin::remove_player))
        .routes(routes!(admin::list_blocked_accounts))
        .routes(routes!(ballot::get_my_ballot))
        .routes(routes!(ballot::set_or_clear_pick))
        .routes(routes!(sign_in::start_sign_in))
        .routes(routes!(sign_in::sign_in_callback))
        .fallback(error::unknown_operation);
    // A plain route, not an operation: it stays out of the OpenAPI document (spec rule 4.6.1).
    #[cfg(feature = "fake-identity")]
    let operations = operations.route(fake_identity::PATH, axum::routing::post(fake_identity::sign_in));
    OpenApiRouter::with_openapi(ApiDoc::openapi()).nest("/api", operations)
}

/// The OpenAPI document that `openapi.json` is generated from.
pub fn openapi() -> utoipa::openapi::OpenApi {
    api().into_openapi()
}

/// The application's router.
///
/// Unknown `/api/*` paths answer with a JSON 404, a method an operation does not take with a JSON 405,
/// and no cache may store any `/api` answer.
/// An `/api` mutation must come from the canonical origin with a JSON body (spec rule 3.2.6).
/// With a `spa`, every other path serves a file from it, or its shell (spec rule 2.4.2).
/// A request with an oversize body is refused (spec rule 6.5.2), every request is recorded through
/// `telemetry`, and every response carries the security headers (spec rule 6.5.1).
pub fn router(spa: Option<Spa>, state: ApiState, telemetry: Telemetry) -> Router {
    // A build with fake identity answers each request at its `fake_now`, if it carries one (plan decision D8).
    #[cfg(feature = "fake-identity")]
    let state = ApiState {
        clock: Arc::new(fake_clock::FakeNowClock::over(state.clock)),
        ..state
    };
    let (api, _) = api().split_for_parts();
    let api = api
        .method_not_allowed_fallback(error::unsupported_method)
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .layer(middleware::from_fn(ended_session::report_ended_session))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            mutation_guard::refuse_foreign_or_non_json_mutation,
        ))
        .layer(middleware::from_fn_with_state(
            rate_limit::RateLimits::new(),
            rate_limit::limit_sign_ins_and_writes,
        ))
        .with_state(state);
    #[cfg(feature = "fake-identity")]
    let api = api.layer(middleware::from_fn(fake_clock::handle_at_fake_now));
    let api = api.layer(SetResponseHeaderLayer::overriding(CACHE_CONTROL, NEVER_STORE));
    let routes = match spa {
        Some(spa) => api.merge(spa.into_router()),
        None => api,
    };
    // The last layer is the outermost: it sees the request first and the response last.
    routes
        .layer(middleware::from_fn(body_limit::refuse_oversize_body))
        .layer(middleware::from_fn_with_state(
            telemetry,
            request_telemetry::record_request,
        ))
        .layer(middleware::from_fn(security_headers::set_security_headers))
}
