//! The current season: the public operation that reads it (spec rules 1.1.4, 4.1.12 and 4.6.2), its phase,
//! and the players it leaves untouched (spec rule 1.6.5).

use std::sync::Arc;

use adapters::config::CanonicalOrigin;
use adapters::http::{ApiState, router};
use adapters::postgres::PostgresStorage;
use adapters::telemetry::Telemetry;
use application::admin_emails::AdminEmails;
use application::season::current_season;
use application::season_import::{ImportMode, import_season};
use application::session::{authenticate, sign_in};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use domain::player::IdentityClaims;
use domain::season::{Phase, Season};
use domain::time::UtcInstant;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::support::{APP_ORIGIN, FakeClock, app, body_json, send, the_98th, the_99th};

/// 2026-03-15, the day of the 98th's lock at 23:00 UTC.
const LOCK_DAY_OF_THE_98TH: i64 = 20_527;

async fn apply(season: &Season, database: &PgPool) {
    import_season(season, ImportMode::Apply, &PostgresStorage::new(database.clone()))
        .await
        .unwrap();
}

async fn get_current_season(database: &PgPool) -> (StatusCode, Value) {
    let response = send(
        &app(database.clone()),
        Request::get("/api/season").body(Body::empty()).unwrap(),
    )
    .await;
    (response.status(), body_json(response).await)
}

/// Records a result entry of the 98th's `category` naming `winners`, as the admin's results page will (spec rule 1.3.5).
async fn record(category: &str, winners: &[&str], database: &PgPool) {
    sqlx::query(
        "WITH entry AS (
             INSERT INTO result_entries (category_id, recorded_at)
             SELECT id, TIMESTAMPTZ '2026-03-16 02:00:00+00' FROM categories WHERE ceremony = 98 AND key = $1
             RETURNING id, category_id
         )
         INSERT INTO result_entry_winners (entry_id, category_id, nominee_id)
         SELECT entry.id, entry.category_id, nominees.id
         FROM entry JOIN nominees ON nominees.category_id = entry.category_id
         WHERE nominees.key = ANY($2)",
    )
    .bind(category)
    .bind(winners)
    .execute(database)
    .await
    .unwrap();
}

#[sqlx::test]
async fn rule_1_1_4_the_current_season_is_the_one_with_the_highest_ceremony_number(database: PgPool) {
    apply(&the_98th(), &database).await;
    let (_, only_the_98th) = get_current_season(&database).await;

    apply(&the_99th(), &database).await;
    let (_, after_the_99th) = get_current_season(&database).await;
    // An edit of the 98th, imported last, leaves the 99th current.
    apply(&the_98th(), &database).await;
    let (status, after_the_98th_again) = get_current_season(&database).await;

    assert_eq!(only_the_98th["ceremony"], 98);
    assert_eq!(after_the_99th["ceremony"], 99);
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after_the_98th_again["ceremony"], 99);
    assert_eq!(after_the_98th_again["lock_at"], "2027-03-14T23:00:00Z");
    // Rule 4.1.11: the date the file carries, as a date alone; the 98th's file carries none.
    assert_eq!(after_the_98th_again["nominations_on"], "2027-01-21");
    assert_eq!(only_the_98th["nominations_on"], Value::Null);
    assert_eq!(after_the_98th_again["phase"], "upcoming");
    let categories = after_the_98th_again["categories"].as_array().unwrap();
    assert_eq!(categories.len(), 24);
    assert_eq!(
        categories[0],
        json!({ "key": "best-picture", "name": "Best Picture", "nominees": [] })
    );
}

/// The server's half of spec rule 4.2.8: the season carries the server's clock, so the page's countdown does not
/// trust the viewer's. P6.3 closes the rule with the countdown's own test.
#[sqlx::test]
async fn the_season_carries_the_servers_clock_for_the_lock_countdown(database: PgPool) {
    apply(&the_99th(), &database).await;
    let state = ApiState::new(
        PostgresStorage::new(database),
        Arc::new(FakeClock::at(UtcInstant::from_millis_since_epoch(1_796_609_045_123))),
        AdminEmails::none(),
        CanonicalOrigin::parse(APP_ORIGIN).unwrap(),
    );
    let response = send(
        &router(None, state, Telemetry::disabled()),
        Request::get("/api/season").body(Body::empty()).unwrap(),
    )
    .await;

    assert_eq!(body_json(response).await["server_time"], "2026-12-07T02:04:05.123Z");
}

#[sqlx::test]
async fn with_no_season_stored_the_operation_answers_no_season(database: PgPool) {
    let (status, body) = get_current_season(&database).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "no_season");
}

#[sqlx::test]
async fn rule_4_1_12_each_row_shows_a_headline_and_the_rest_film_first(database: PgPool) {
    apply(&the_98th(), &database).await;

    let (_, season) = get_current_season(&database).await;
    let row = |category: &str, nominee: &str| {
        let category = season["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|found| found["key"] == category)
            .unwrap();
        category["nominees"]
            .as_array()
            .unwrap()
            .iter()
            .find(|found| found["key"] == nominee)
            .unwrap()
            .clone()
    };

    assert_eq!(
        row("actor-leading", "michael-b-jordan"),
        json!({ "key": "michael-b-jordan", "headline": "Michael B. Jordan", "detail": "Sinners" })
    );
    assert_eq!(
        row("sound", "f1"),
        json!({ "key": "f1", "headline": "F1", "detail": null })
    );
    assert_eq!(
        row("international-feature", "sentimental-value"),
        json!({ "key": "sentimental-value", "headline": "Sentimental Value", "detail": "Norway" })
    );
    assert_eq!(
        row("original-song", "golden"),
        json!({
            "key": "golden",
            "headline": "Golden",
            "detail": "KPop Demon Hunters · Ejae, Mark Sonnenblick, Joong Gyu Kwak, Yu Han Lee, Hee Dong Nam, \
                       Jeong Hoon Seo and Teddy Park"
        })
    );
}

/// The phase is derived on each read from the clock and each category's latest result entry (spec rule 1.1.5).
#[sqlx::test]
async fn the_phase_follows_the_clock_and_the_latest_result_of_each_category(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    let clock = FakeClock::on_day(LOCK_DAY_OF_THE_98TH);
    let phase = async || current_season(&storage, &clock).await.unwrap().unwrap().phase;
    apply(&the_98th(), &database).await;
    let categories: Vec<String> = the_98th()
        .categories()
        .iter()
        .map(|category| category.key.as_str().to_owned())
        .collect();

    let before_the_lock = phase().await;
    clock.go_to_day(LOCK_DAY_OF_THE_98TH + 1);
    let after_the_lock = phase().await;
    for category in &categories {
        let first_nominee = the_98th()
            .categories()
            .iter()
            .find(|found| found.key.as_str() == category)
            .unwrap()
            .nominees[0]
            .key
            .as_str()
            .to_owned();
        record(category, &[&first_nominee], &database).await;
    }
    let with_every_result = phase().await;
    // A later entry naming no winner clears the category's result.
    record("sound", &[], &database).await;
    let with_one_cleared = phase().await;

    assert_eq!(before_the_lock, Phase::Open);
    assert_eq!(after_the_lock, Phase::Locked);
    assert_eq!(with_every_result, Phase::Complete);
    assert_eq!(with_one_cleared, Phase::Locked);
}

#[sqlx::test]
async fn rule_1_6_5_a_player_of_one_season_plays_the_next_with_the_same_account(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    let clock = FakeClock::on_day(LOCK_DAY_OF_THE_98TH);
    let pat = || IdentityClaims {
        subject: "pat".into(),
        email: "pat@example.com".into(),
        email_verified: true,
        name: Some("Pat".into()),
    };
    let player_of = async |session| {
        authenticate(Some(session), &storage, &clock, &AdminEmails::none())
            .await
            .unwrap()
            .require_player()
            .unwrap()
            .id
    };
    apply(&the_98th(), &database).await;
    let in_the_98th = sign_in(pat(), None, &storage, &clock).await.unwrap();
    let player_in_the_98th = player_of(&in_the_98th).await;

    apply(&the_99th(), &database).await;
    let in_the_99th = sign_in(pat(), None, &storage, &clock).await.unwrap();

    assert_eq!(
        current_season(&storage, &clock)
            .await
            .unwrap()
            .unwrap()
            .season
            .ceremony_number(),
        99
    );
    assert_eq!(player_of(&in_the_99th).await, player_in_the_98th);
    assert_eq!(player_of(&in_the_98th).await, player_in_the_98th);
}
