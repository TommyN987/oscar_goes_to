//! The end-to-end clock (plan decision D8), only in a build with fake identity: a request's `fake_now` cookie,
//! an RFC 3339 instant, is that request's time, so a journey can cross the lock (spec rule 6.4.3).
//! Each browser carries its own, so the parallel suite runs on undisturbed. The release image is built without it.

use std::sync::Arc;

use application::clock::Clock;
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use domain::time::UtcInstant;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::cookies::cookie_values;

const FAKE_NOW_COOKIE: &str = "fake_now";

tokio::task_local! {
    /// The time the request being handled asked for.
    static FAKE_NOW: UtcInstant;
}

/// The request's `fake_now`, otherwise `otherwise`'s time.
pub struct FakeNowClock {
    otherwise: Arc<dyn Clock>,
}

impl FakeNowClock {
    pub fn over(otherwise: Arc<dyn Clock>) -> Self {
        Self { otherwise }
    }
}

impl Clock for FakeNowClock {
    fn now(&self) -> UtcInstant {
        FAKE_NOW.try_with(|now| *now).unwrap_or_else(|_| self.otherwise.now())
    }
}

/// Handles the request at the time its `fake_now` cookie names. A cookie that names no instant is the test's mistake:
/// it is logged, and the request keeps the server's time.
pub async fn handle_at_fake_now(request: Request, next: Next) -> Response {
    let Some(value) = cookie_values(request.headers(), FAKE_NOW_COOKIE).next() else {
        return next.run(request).await;
    };
    match instant(value) {
        Some(now) => FAKE_NOW.scope(now, next.run(request)).await,
        None => {
            tracing::warn!("a fake_now cookie names no RFC 3339 instant, so the request keeps the server's time");
            next.run(request).await
        }
    }
}

fn instant(value: &[u8]) -> Option<UtcInstant> {
    let parsed = OffsetDateTime::parse(std::str::from_utf8(value).ok()?, &Rfc3339).ok()?;
    let millis = i64::try_from(parsed.unix_timestamp_nanos() / 1_000_000).ok()?;
    Some(UtcInstant::from_millis_since_epoch(millis))
}
