//! The account operations through the router, signed in through the fake identity route.

use axum::Router;
use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, ORIGIN};
use axum::http::{Request, Response, StatusCode};
use serde_json::json;
use sqlx::PgPool;

use crate::fake_sign_in::{set_cookie, signed_in_cookie, signed_in_cookie_of};
use crate::support::{APP_ORIGIN, app, body_json, send};

const DISPLAY_NAME: &str = "/api/account/display-name";
const ACCOUNT: &str = "/api/account";

async fn set_display_name(app: &Router, cookie: &str, name: &str) -> Response<Body> {
    let request = Request::put(DISPLAY_NAME)
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json")
        .header(COOKIE, cookie)
        .body(Body::from(json!({ "display_name": name }).to_string()))
        .unwrap();
    send(app, request).await
}

async fn delete_my_account(app: &Router, cookie: Option<&str>) -> Response<Body> {
    let mut request = Request::delete(ACCOUNT)
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json");
    if let Some(cookie) = cookie {
        request = request.header(COOKIE, cookie);
    }
    send(app, request.body(Body::from("{}")).unwrap()).await
}

async fn who_am_i_answer(app: &Router, cookie: &str) -> Response<Body> {
    let request = Request::get("/api/session")
        .header(COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    send(app, request).await
}

async fn who_am_i(app: &Router, cookie: &str) -> serde_json::Value {
    body_json(who_am_i_answer(app, cookie).await).await
}

#[sqlx::test]
async fn a_chosen_name_replaces_the_suggestion(database: PgPool) {
    let app = app(database);
    let pat = signed_in_cookie(&app).await;

    let response = set_display_name(&app, &pat, "Pat").await;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let me = who_am_i(&app, &pat).await;
    assert_eq!(me["display_name"], "Pat");
    assert_eq!(me["suggested_name"], serde_json::Value::Null);
}

/// Rule 4.8.2.3's message comes from here; the name step shows it beside the field.
#[sqlx::test]
async fn rule_1_6_2_a_name_taken_in_another_case_answers_409_with_the_name_steps_message(database: PgPool) {
    let app = app(database);
    let pat = signed_in_cookie(&app).await;
    let sam = signed_in_cookie_of(&app, "subject-sam", "Sam").await;
    set_display_name(&app, &pat, "Pat").await;

    let response = set_display_name(&app, &sam, "PAT").await;

    assert_eq!(response.status(), StatusCode::CONFLICT);
    let body = body_json(response).await;
    assert_eq!(body["code"], "display_name_taken");
    assert_eq!(body["message"], "That name is taken. Try another.");
    assert_eq!(who_am_i(&app, &sam).await["display_name"], serde_json::Value::Null);
}

#[sqlx::test]
async fn a_name_out_of_bounds_answers_400_with_the_bounds(database: PgPool) {
    let app = app(database);
    let pat = signed_in_cookie(&app).await;

    for name in ["", "   ", &"x".repeat(41), "Pat\nPlayer"] {
        let response = set_display_name(&app, &pat, name).await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{name:?}");
        let body = body_json(response).await;
        assert_eq!(body["code"], "display_name_invalid", "{name:?}");
        assert_eq!(body["message"], "Use 1–40 characters.", "{name:?}");
    }
}

/// The server's own failure reads as the pages' `SERVER_FAILED` (`frontend/src/lib/api/failure.ts`), so a page
/// shows one wording whether the server failed or the way to it did.
#[sqlx::test]
async fn a_server_failure_answers_500_with_the_pages_message(database: PgPool) {
    let app = app(database.clone());
    let pat = signed_in_cookie(&app).await;
    database.close().await;

    let response = set_display_name(&app, &pat, "Pat").await;

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body = body_json(response).await;
    assert_eq!(body["code"], "internal");
    assert_eq!(body["message"], "Something went wrong on our side. Try again.");
}

/// Deletion's part of spec rule 3.2.5; plan item P3.8 closes the rule with removal's.
#[sqlx::test]
async fn rule_3_2_5_after_deletion_the_old_cookie_is_refused(database: PgPool) {
    let app = app(database);
    let pat = signed_in_cookie(&app).await;

    let deleted = delete_my_account(&app, Some(&pat)).await;

    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert!(set_cookie(&deleted).starts_with("__Host-session=;"));
    assert!(set_cookie(&deleted).contains("Max-Age=0"));
    let refused = who_am_i_answer(&app, &pat).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(refused).await["code"], "session_ended");
}

#[sqlx::test]
async fn deletion_without_a_session_is_401(database: PgPool) {
    let refused = delete_my_account(&app(database), None).await;

    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(refused).await["code"], "not_signed_in");
}
