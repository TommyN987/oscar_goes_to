//! The admin's player operations through the router, signed in through the fake identity route.

use adapters::http::router;
use adapters::telemetry::Telemetry;
use application::admin_emails::AdminEmails;
use axum::Router;
use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, LOCATION, ORIGIN};
use axum::http::{Request, Response, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::fake_sign_in::{FAKE_SIGN_IN, named_cookie_of, signed_in_cookie_of};
use crate::support::{APP_ORIGIN, body_json, send, state_with_admins};

const PLAYERS: &str = "/api/admin/players";

/// The API with `admin@example.com` configured as the admin.
fn app_with_an_admin(database: PgPool) -> Router {
    router(
        None,
        state_with_admins(database, AdminEmails::new(["admin@example.com"])),
        Telemetry::disabled(),
    )
}

async fn list(app: &Router, cookie: &str) -> Response<Body> {
    let request = Request::get(PLAYERS)
        .header(COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    send(app, request).await
}

async fn remove(app: &Router, cookie: &str, player: &Value) -> Response<Body> {
    let request = Request::delete(format!("{PLAYERS}/{player}"))
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json")
        .header(COOKIE, cookie)
        .body(Body::from("{}"))
        .unwrap();
    send(app, request).await
}

/// The listed player whose email is `email`.
async fn listed(app: &Router, admin: &str, email: &str) -> Option<Value> {
    let players = body_json(list(app, admin).await).await;
    players
        .as_array()
        .unwrap()
        .iter()
        .find(|player| player["email"] == email)
        .cloned()
}

#[sqlx::test]
async fn the_admin_lists_every_player_with_name_email_and_join_instant(database: PgPool) {
    let app = app_with_an_admin(database);
    let admin = named_cookie_of(&app, "admin", "The Admin").await;
    signed_in_cookie_of(&app, "pat", "Pat on Google").await;

    let response = list(&app, &admin).await;

    assert_eq!(response.status(), StatusCode::OK);
    let players = body_json(response).await;
    let players = players.as_array().unwrap();
    assert_eq!(players.len(), 2);
    let pat = &players[0];
    assert_eq!(pat["email"], "pat@example.com");
    assert_eq!(pat["display_name"], Value::Null);
    assert!(pat["id"].is_i64());
    let joined = pat["joined_at"].as_str().unwrap();
    assert!(
        joined.ends_with('Z') && joined.contains('T'),
        "RFC 3339 in UTC: {joined}"
    );
    // The Google name kept as a suggestion is not the admin's to see (spec rule 3.5.1).
    assert_eq!(pat.as_object().unwrap().len(), 4, "{pat}");
}

#[sqlx::test]
async fn the_admin_removes_a_player_whose_session_then_ends_and_whose_sign_in_is_refused(database: PgPool) {
    let app = app_with_an_admin(database);
    let admin = named_cookie_of(&app, "admin", "The Admin").await;
    let pat = signed_in_cookie_of(&app, "pat", "Pat").await;
    let pat_id = listed(&app, &admin, "pat@example.com").await.unwrap()["id"].clone();

    let response = remove(&app, &admin, &pat_id).await;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(listed(&app, &admin, "pat@example.com").await, None);
    let old_session = send(
        &app,
        Request::get("/api/session")
            .header(COOKIE, &pat)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(old_session.status(), StatusCode::UNAUTHORIZED);
    let again = send(
        &app,
        Request::post(FAKE_SIGN_IN)
            .header(ORIGIN, APP_ORIGIN)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({ "subject": "pat", "email": "pat@example.com", "return_to": "/" }).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(again.status(), StatusCode::SEE_OTHER);
    assert_eq!(again.headers()[LOCATION], "/sign-in?failure=blocked");
}

#[sqlx::test]
async fn the_admin_removing_themself_is_refused(database: PgPool) {
    let app = app_with_an_admin(database);
    let admin = named_cookie_of(&app, "admin", "The Admin").await;
    let own_id = listed(&app, &admin, "admin@example.com").await.unwrap()["id"].clone();

    let response = remove(&app, &admin, &own_id).await;

    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(response).await["code"], "cannot_remove_yourself");
}

#[sqlx::test]
async fn removing_a_player_who_is_gone_answers_not_found(database: PgPool) {
    let app = app_with_an_admin(database);
    let admin = named_cookie_of(&app, "admin", "The Admin").await;

    let gone = remove(&app, &admin, &json!(999_999)).await;
    let not_a_number = remove(&app, &admin, &json!("pat")).await;

    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    assert_eq!(body_json(gone).await["code"], "player_not_found");
    assert_eq!(not_a_number.status(), StatusCode::NOT_FOUND);
    assert_eq!(body_json(not_a_number).await["code"], "player_not_found");
}

#[sqlx::test]
async fn a_player_is_refused_both_operations_as_not_the_admin(database: PgPool) {
    let app = app_with_an_admin(database);
    let admin = named_cookie_of(&app, "admin", "The Admin").await;
    let pat = signed_in_cookie_of(&app, "pat", "Pat").await;
    let admin_id = listed(&app, &admin, "admin@example.com").await.unwrap()["id"].clone();

    let listed_by_pat = list(&app, &pat).await;
    let removed_by_pat = remove(&app, &pat, &admin_id).await;
    // An ID that is not a number tells a player nothing either: who may ask is decided first.
    let not_a_number_by_pat = remove(&app, &pat, &json!("pat")).await;

    assert_eq!(listed_by_pat.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(listed_by_pat).await["code"], "admin_only");
    assert_eq!(removed_by_pat.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(removed_by_pat).await["code"], "admin_only");
    assert_eq!(not_a_number_by_pat.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(not_a_number_by_pat).await["code"], "admin_only");
}

#[sqlx::test]
async fn the_admin_lists_each_blocked_account_with_its_email_and_removal_instant(database: PgPool) {
    let app = app_with_an_admin(database);
    let admin = named_cookie_of(&app, "admin", "The Admin").await;
    signed_in_cookie_of(&app, "pat", "Pat").await;
    let pat_id = listed(&app, &admin, "pat@example.com").await.unwrap()["id"].clone();
    remove(&app, &admin, &pat_id).await;

    let response = send(
        &app,
        Request::get("/api/admin/blocked-accounts")
            .header(COOKIE, &admin)
            .body(Body::empty())
            .unwrap(),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    let blocked = body_json(response).await;
    let blocked = blocked.as_array().unwrap();
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0]["email"], "pat@example.com");
    let removed = blocked[0]["removed_at"].as_str().unwrap();
    assert!(
        removed.ends_with('Z') && removed.contains('T'),
        "RFC 3339 in UTC: {removed}"
    );
    // The Google subject the block is keyed on is not the admin's to see.
    assert_eq!(blocked[0].as_object().unwrap().len(), 2, "{}", blocked[0]);
}
