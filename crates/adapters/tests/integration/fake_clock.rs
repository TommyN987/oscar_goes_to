//! The end-to-end clock of plan decision D8: in a build with fake identity, a request's `fake_now` cookie is its time,
//! so a journey can cross the lock (spec rule 6.4.3). The release image is built without the feature, as the probe of
//! the fake sign-in route shows.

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
use axum::http::{Request, StatusCode};
use domain::season::Season;
use domain::time::UtcInstant;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::fake_sign_in::named_cookie_of;
use crate::support::{APP_ORIGIN, FakeClock, body_json, send, the_98th};

/// 2027-03-14 23:00 UTC, the lock of the season these tests store.
const LOCK: UtcInstant = UtcInstant::from_millis_since_epoch(1_805_065_200_000);
/// A minute after `LOCK`.
const AFTER_THE_LOCK: &str = "2027-03-14T23:01:00Z";

/// The API on a clock a day before `LOCK`, with the 98th's nominees stored, locking at `LOCK`.
async fn open_app(database: PgPool) -> Router {
    let the_98th = the_98th();
    let season = Season::new(98, LOCK, the_98th.films().to_vec(), the_98th.categories().to_vec()).unwrap();
    let storage = PostgresStorage::new(database);
    import_season(&season, ImportMode::Apply, &storage).await.unwrap();
    let state = ApiState::new(
        storage,
        Arc::new(FakeClock::at(LOCK.earlier_by_millis(24 * 60 * 60 * 1000))),
        AdminEmails::none(),
        CanonicalOrigin::parse(APP_ORIGIN).unwrap(),
    );
    router(None, state, Telemetry::disabled())
}

/// The current season's phase and `server_time`, read with `cookie`.
async fn phase_and_time(app: &Router, cookie: Option<&str>) -> (Value, Value) {
    let mut request = Request::get("/api/season");
    if let Some(cookie) = cookie {
        request = request.header(COOKIE, cookie);
    }
    let season = body_json(send(app, request.body(Body::empty()).unwrap()).await).await;
    (season["phase"].clone(), season["server_time"].clone())
}

#[sqlx::test]
async fn d8_a_fake_now_cookie_is_the_requests_time(database: PgPool) {
    let app = open_app(database).await;

    let crossed = phase_and_time(&app, Some(&format!("fake_now={AFTER_THE_LOCK}"))).await;
    let unmoved = phase_and_time(&app, None).await;

    assert_eq!(crossed, (json!("locked"), json!(AFTER_THE_LOCK)));
    assert_eq!(unmoved, (json!("open"), json!("2027-03-13T23:00:00Z")));
}

#[sqlx::test]
async fn d8_a_fake_now_that_is_no_instant_leaves_the_requests_time_alone(database: PgPool) {
    let app = open_app(database).await;

    let read = phase_and_time(&app, Some("fake_now=tomorrow")).await;

    assert_eq!(read, (json!("open"), json!("2027-03-13T23:00:00Z")));
}

/// The server's half of spec rule 6.4.3's journey: a pick written past the lock is refused as locked.
/// The page's half, read-only with a message, is the lock crossing in `frontend/e2e/picks.spec.ts`.
#[sqlx::test]
async fn d8_a_pick_written_at_a_fake_now_past_the_lock_is_refused_as_locked(database: PgPool) {
    let app = open_app(database).await;
    let pat = named_cookie_of(&app, "pat", "Pat").await;

    let request = Request::put("/api/ballot/directing/will_win")
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json")
        .header(COOKIE, format!("{pat}; fake_now={AFTER_THE_LOCK}"))
        .body(Body::from(r#"{"nominee":"ryan-coogler"}"#))
        .unwrap();
    let refused = send(&app, request).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(refused).await["code"], json!("locked"));
}
