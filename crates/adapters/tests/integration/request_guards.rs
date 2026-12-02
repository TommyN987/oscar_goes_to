//! What a mutation must carry before any operation sees it (spec rule 3.2.6), and the order of the refusals:
//! a foreign origin or a body that is not JSON first, then a missing session, then a malformed body.

use axum::body::Body;
#[cfg(feature = "fake-identity")]
use axum::http::header::COOKIE;
use axum::http::header::{CONTENT_LENGTH, CONTENT_TYPE, ORIGIN};
use axum::http::{Request, StatusCode};
use sqlx::PgPool;

use adapters::http::MAX_REQUEST_BODY_BYTES;

#[cfg(feature = "fake-identity")]
use crate::fake_sign_in::signed_in_cookie;
use crate::support::{APP_ORIGIN, app, body_json, send};

const SIGN_OUT: &str = "/api/session/sign-out";

/// A POST with the given `Origin` and `Content-Type`, each left out when `None`.
fn post(path: &str, origin: Option<&str>, content_type: Option<&str>, body: &'static str) -> Request<Body> {
    let mut request = Request::post(path);
    if let Some(origin) = origin {
        request = request.header(ORIGIN, origin);
    }
    if let Some(content_type) = content_type {
        request = request.header(CONTENT_TYPE, content_type);
    }
    request.body(Body::from(body)).unwrap()
}

#[sqlx::test]
async fn rule_3_2_6_a_post_from_a_foreign_origin_is_refused(database: PgPool) {
    let request = post(
        SIGN_OUT,
        Some("https://elsewhere.example"),
        Some("application/json"),
        "{}",
    );

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(response).await["code"], "origin_refused");
}

/// A request without `Origin` comes from no page of this app, so it is refused like a foreign one.
#[sqlx::test]
async fn rule_3_2_6_a_post_without_an_origin_is_refused(database: PgPool) {
    let request = post(SIGN_OUT, None, Some("application/json"), "{}");

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(response).await["code"], "origin_refused");
}

#[sqlx::test]
async fn rule_3_2_6_a_form_post_is_refused(database: PgPool) {
    let request = post(
        SIGN_OUT,
        Some(APP_ORIGIN),
        Some("application/x-www-form-urlencoded"),
        "a=b",
    );

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body_json(response).await["code"], "json_required");
}

#[sqlx::test]
async fn rule_3_2_6_a_post_without_a_content_type_is_refused(database: PgPool) {
    let request = post(SIGN_OUT, Some(APP_ORIGIN), None, "{}");

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body_json(response).await["code"], "json_required");
}

/// The origin is checked before the content type (plan decision D23).
#[sqlx::test]
async fn a_form_post_from_a_foreign_origin_is_refused_for_its_origin(database: PgPool) {
    let request = post(
        SIGN_OUT,
        Some("https://elsewhere.example"),
        Some("application/x-www-form-urlencoded"),
        "a=b",
    );

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

/// The declared length is checked before anything else, so an oversize body is never read (plan decision D23).
#[sqlx::test]
async fn an_oversize_post_from_a_foreign_origin_is_refused_for_its_size(database: PgPool) {
    let request = Request::post(SIGN_OUT)
        .header(ORIGIN, "https://elsewhere.example")
        .header(CONTENT_LENGTH, MAX_REQUEST_BODY_BYTES + 1)
        .body(Body::from(vec![b' '; MAX_REQUEST_BODY_BYTES + 1]))
        .unwrap();

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

/// The guards pass a JSON post from the app's own origin, so the operation itself answers: here, that nobody is signed in.
#[sqlx::test]
async fn a_json_post_from_the_canonical_origin_reaches_the_operation(database: PgPool) {
    let request = post(SIGN_OUT, Some(APP_ORIGIN), Some("application/json"), "{}");

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(response).await["code"], "not_signed_in");
}

/// A missing session outranks a malformed body, so the walk of rule 3.3.2 sees 401 whatever body it sends.
#[sqlx::test]
async fn without_a_session_a_malformed_body_is_refused_as_not_signed_in(database: PgPool) {
    let request = post(SIGN_OUT, Some(APP_ORIGIN), Some("application/json"), "{");

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(response).await["code"], "not_signed_in");
}

/// Rule 3.2.6 is about mutations; a read from another origin is answered as any read is.
#[sqlx::test]
async fn a_get_from_a_foreign_origin_is_not_refused_for_its_origin(database: PgPool) {
    let request = Request::get("/api/session")
        .header(ORIGIN, "https://elsewhere.example")
        .body(Body::empty())
        .unwrap();

    let response = send(&app(database), request).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

/// A signed-in player's sign-out from the app's origin, whose `body` declares no length: no `Content-Length`.
#[cfg(feature = "fake-identity")]
fn undeclared_sign_out(cookie: &str, body: String) -> Request<Body> {
    Request::post(SIGN_OUT)
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json")
        .header(COOKIE, cookie)
        .body(Body::from(body))
        .unwrap()
}

/// The declared length is checked before the body is read; a body that declares none is cut off while it is read.
#[cfg(feature = "fake-identity")]
#[sqlx::test]
async fn rule_6_5_2_a_body_that_declares_no_length_is_refused_with_413_once_it_passes_the_cap(database: PgPool) {
    let app = app(database);
    let cookie = signed_in_cookie(&app).await;
    // Valid JSON, padded past the cap: without the cap, the player would be signed out.
    let padded = format!("{}{{}}", " ".repeat(MAX_REQUEST_BODY_BYTES));

    let response = send(&app, undeclared_sign_out(&cookie, padded)).await;

    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body_json(response).await["code"], "payload_too_large");
}

#[cfg(feature = "fake-identity")]
#[sqlx::test]
async fn a_signed_in_players_malformed_body_is_refused_in_the_shared_shape(database: PgPool) {
    let app = app(database);
    let cookie = signed_in_cookie(&app).await;

    let response = send(&app, undeclared_sign_out(&cookie, "{".into())).await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(body_json(response).await["code"], "invalid_body");
}
