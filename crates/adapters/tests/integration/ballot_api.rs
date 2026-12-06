//! The ballot operations through the router, signed in through the fake identity route: each of the five outcomes
//! of spec rule 4.2.18 as its status and code, and plan decision D7.

use std::sync::Arc;

use adapters::config::CanonicalOrigin;
use adapters::http::{ApiState, router};
use adapters::postgres::PostgresStorage;
use adapters::telemetry::Telemetry;
use application::admin_emails::AdminEmails;
use application::season_import::{ImportMode, import_season};
use axum::Router;
use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, ORIGIN};
use axum::http::{Request, Response, StatusCode};
use domain::season::Season;
use domain::time::UtcInstant;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::fake_sign_in::{named_cookie_of, signed_in_cookie_of};
use crate::support::{APP_ORIGIN, FakeClock, body_json, send, the_98th, the_99th};

/// 2027-03-14 23:00 UTC, the lock of the 98th as these tests store it.
const LOCK: UtcInstant = UtcInstant::from_millis_since_epoch(1_805_065_200_000);

/// The API on a clock at `now`, with `season` stored.
async fn app_at(database: PgPool, season: &Season, now: UtcInstant) -> Router {
    let storage = PostgresStorage::new(database);
    import_season(season, ImportMode::Apply, &storage).await.unwrap();
    let state = ApiState::new(
        storage,
        Arc::new(FakeClock::at(now)),
        AdminEmails::none(),
        CanonicalOrigin::parse(APP_ORIGIN).unwrap(),
    );
    router(None, state, Telemetry::disabled())
}

/// The 98th with its nominees, locking at `LOCK`.
fn open_season() -> Season {
    let the_98th = the_98th();
    Season::new(98, LOCK, the_98th.films().to_vec(), the_98th.categories().to_vec()).unwrap()
}

async fn read(app: &Router, cookie: &str) -> Response<Body> {
    let request = Request::get("/api/ballot")
        .header(COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    send(app, request).await
}

async fn write(app: &Router, cookie: &str, path: &str, body: &str) -> Response<Body> {
    let request = Request::put(format!("/api/ballot/{path}"))
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json")
        .header(COOKIE, cookie)
        .body(Body::from(body.to_owned()))
        .unwrap();
    send(app, request).await
}

async fn refusal(response: Response<Body>) -> (StatusCode, Value) {
    let status = response.status();
    (status, body_json(response).await["code"].clone())
}

#[sqlx::test]
async fn rule_4_2_18_a_saved_pick_answers_204_and_reads_back(database: PgPool) {
    let app = app_at(database, &open_season(), LOCK.earlier_by_millis(1)).await;
    let pat = named_cookie_of(&app, "pat", "Pat").await;

    let saved = write(&app, &pat, "directing/will_win", r#"{"nominee":"ryan-coogler"}"#).await;
    write(&app, &pat, "directing/should_win", r#"{"nominee":"josh-safdie"}"#).await;
    write(&app, &pat, "casting/will_win", r#"{"nominee":"hamnet"}"#).await;
    let cleared = write(&app, &pat, "casting/will_win", r#"{"nominee":null}"#).await;
    let ballot = read(&app, &pat).await;

    assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    assert_eq!(cleared.status(), StatusCode::NO_CONTENT);
    assert_eq!(ballot.status(), StatusCode::OK);
    assert_eq!(
        body_json(ballot).await,
        json!({
            "ceremony": 98,
            "picks": [{ "category": "directing", "will_win": "ryan-coogler", "should_win": "josh-safdie" }]
        })
    );
}

#[sqlx::test]
async fn rule_4_2_18_locked_not_open_and_invalid_each_have_their_code(database: PgPool) {
    let locked_app = app_at(database.clone(), &open_season(), LOCK).await;
    let pat = named_cookie_of(&locked_app, "pat", "Pat").await;
    let locked = write(&locked_app, &pat, "directing/will_win", r#"{"nominee":"ryan-coogler"}"#).await;
    let elsewhere = {
        let open_app = app_at(database.clone(), &open_season(), LOCK.earlier_by_millis(1)).await;
        write(&open_app, &pat, "directing/will_win", r#"{"nominee":"sinners"}"#).await
    };
    let unknown_kind = write(&locked_app, &pat, "directing/maybe_win", r#"{"nominee":null}"#).await;

    assert_eq!(refusal(locked).await, (StatusCode::CONFLICT, json!("locked")));
    assert_eq!(
        refusal(elsewhere).await,
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_pick"))
    );
    assert_eq!(unknown_kind.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body_json(unknown_kind).await,
        json!({ "code": "invalid_pick", "message": "There is no such pick to make." })
    );
}

#[sqlx::test]
async fn rule_4_2_18_a_season_without_nominees_is_not_open(database: PgPool) {
    let app = app_at(database, &the_99th(), LOCK.earlier_by_millis(1)).await;
    let pat = named_cookie_of(&app, "pat", "Pat").await;

    let refused = write(&app, &pat, "best-picture/will_win", r#"{"nominee":"anything"}"#).await;

    assert_eq!(refusal(refused).await, (StatusCode::CONFLICT, json!("not_open")));
}

/// A body without `nominee` is not a clearing: it is refused, so a client must say `null` to clear.
#[sqlx::test]
async fn a_body_without_a_nominee_is_refused(database: PgPool) {
    let app = app_at(database, &open_season(), LOCK.earlier_by_millis(1)).await;
    let pat = named_cookie_of(&app, "pat", "Pat").await;

    let refused = write(&app, &pat, "directing/will_win", "{}").await;

    assert_eq!(refusal(refused).await, (StatusCode::BAD_REQUEST, json!("invalid_body")));
}

#[sqlx::test]
async fn decision_d7_a_player_without_a_display_name_is_refused_with_its_own_code(database: PgPool) {
    let app = app_at(database, &open_season(), LOCK.earlier_by_millis(1)).await;
    let nameless = signed_in_cookie_of(&app, "pat", "Pat on Google").await;

    let read_refused = read(&app, &nameless).await;
    let write_refused = write(&app, &nameless, "directing/will_win", r#"{"nominee":"ryan-coogler"}"#).await;

    assert_eq!(
        refusal(read_refused).await,
        (StatusCode::FORBIDDEN, json!("display_name_required"))
    );
    assert_eq!(
        refusal(write_refused).await,
        (StatusCode::FORBIDDEN, json!("display_name_required"))
    );
}

#[sqlx::test]
async fn without_a_season_both_operations_answer_no_season(database: PgPool) {
    let state = ApiState::new(
        PostgresStorage::new(database),
        Arc::new(FakeClock::at(LOCK)),
        AdminEmails::none(),
        CanonicalOrigin::parse(APP_ORIGIN).unwrap(),
    );
    let app = router(None, state, Telemetry::disabled());
    let pat = named_cookie_of(&app, "pat", "Pat").await;

    let read_refused = read(&app, &pat).await;
    let write_refused = write(&app, &pat, "directing/will_win", r#"{"nominee":null}"#).await;

    assert_eq!(refusal(read_refused).await, (StatusCode::NOT_FOUND, json!("no_season")));
    assert_eq!(
        refusal(write_refused).await,
        (StatusCode::NOT_FOUND, json!("no_season"))
    );
}
