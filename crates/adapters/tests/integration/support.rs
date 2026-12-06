//! What more than one test module needs: the router, its answers, a clock the test sets, the migration files,
//! and the seasons.

use std::fmt::Debug;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use adapters::clock::SystemClock;
use adapters::config::CanonicalOrigin;
use adapters::http::{ApiState, router};
use adapters::postgres::PostgresStorage;
use adapters::season_file::parse_season_file;
use adapters::telemetry::Telemetry;
use application::admin_emails::AdminEmails;
use application::clock::Clock;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, Response};
use domain::season::Season;
use domain::time::UtcInstant;
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

fn parsed(path: &Path) -> Season {
    parse_season_file(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The fixture season: the real 98th, with every nominee.
pub fn the_98th() -> Season {
    parsed(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/98.toml"))
}

/// The 99th as `seasons/` holds it.
pub fn the_99th() -> Season {
    parsed(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../seasons/99.toml"))
}

/// The origin the tests' app is served from. A mutation must carry it in `Origin` (spec rule 3.2.6).
pub const APP_ORIGIN: &str = "https://gold-ballot.test";

/// What the router needs besides a database, with nobody configured as an admin.
pub fn state(database: PgPool) -> ApiState {
    state_with_admins(database, AdminEmails::none())
}

pub fn state_with_admins(database: PgPool, admin_emails: AdminEmails) -> ApiState {
    ApiState::new(
        PostgresStorage::new(database),
        Arc::new(SystemClock),
        admin_emails,
        CanonicalOrigin::parse(APP_ORIGIN).unwrap(),
    )
}

/// The API without a SPA, with nobody configured as an admin.
pub fn app(database: PgPool) -> Router {
    router(None, state(database), Telemetry::disabled())
}

pub async fn send(app: &Router, request: Request<Body>) -> Response<Body> {
    app.clone().oneshot(request).await.unwrap()
}

pub async fn body_text(response: Response<Body>) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

pub async fn body_json(response: Response<Body>) -> serde_json::Value {
    serde_json::from_str(&body_text(response).await).unwrap()
}

const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// A clock that shows the day the test last set.
pub struct FakeClock(Mutex<UtcInstant>);

impl FakeClock {
    pub fn on_day(day: i64) -> Self {
        Self(Mutex::new(UtcInstant::from_millis_since_epoch(day * DAY_MILLIS)))
    }

    pub fn go_to_day(&self, day: i64) {
        *self.0.lock().unwrap() = UtcInstant::from_millis_since_epoch(day * DAY_MILLIS);
    }

    pub fn go_to_minute(&self, day: i64, minute: i64) {
        *self.0.lock().unwrap() = UtcInstant::from_millis_since_epoch(day * DAY_MILLIS + minute * 60 * 1000);
    }

    /// A clock that shows `instant`, to the millisecond.
    pub fn at(instant: UtcInstant) -> Self {
        Self(Mutex::new(instant))
    }

    pub fn set(&self, instant: UtcInstant) {
        *self.0.lock().unwrap() = instant;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> UtcInstant {
        *self.0.lock().unwrap()
    }
}

/// The versions of the migration files, which are named `<version>_<description>.sql`, in order.
pub fn migration_file_versions() -> Vec<i64> {
    let mut versions: Vec<i64> = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|file_name| file_name.ends_with(".sql"))
        .map(|file_name| file_name.split_once('_').unwrap().0.parse().unwrap())
        .collect();
    versions.sort_unstable();
    versions
}

/// The name of the constraint that refused a statement.
pub fn violated_constraint<T: Debug>(outcome: Result<T, sqlx::Error>) -> String {
    let error = outcome.expect_err("the statement must be refused");
    let Some(constraint) = error.as_database_error().and_then(|error| error.constraint()) else {
        panic!("the statement must be refused by a constraint, not with: {error}");
    };
    constraint.to_owned()
}
