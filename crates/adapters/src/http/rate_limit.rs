//! The app's own rate limits (spec rule 6.5.3): sign-in per client, and every write per session and per client.
//!
//! The counts live in this instance's memory. The service runs one instance (`--max-instances=1` in the deploy),
//! so they cover the whole app; a second instance would let each client twice as far.

use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::header::RETRY_AFTER;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use governor::clock::{Clock, DefaultClock};
use governor::{DefaultKeyedRateLimiter, NotUntil, Quota};

use super::cookies::presented_token;
use super::error::ApiError;
use super::sign_in::SignInFailure;
use crate::google::CALLBACK_PATH;

/// The start of sign-in, which `sign_in::start_sign_in` serves.
const START_PATH: &str = "/api/session/sign-in";

/// A client may send 60 sign-in requests at once, then one every 10 seconds. Start and callback each count,
/// so 30 people of a watch party on one network can sign in together.
const SIGN_IN_BURST: NonZeroU32 = NonZeroU32::MIN.saturating_add(59);
const SIGN_INS_PER_MINUTE: NonZeroU32 = NonZeroU32::MIN.saturating_add(5);

/// A session may write 30 times at once, and twice a second.
const SESSION_WRITE_BURST: NonZeroU32 = NonZeroU32::MIN.saturating_add(29);
const SESSION_WRITES_PER_SECOND: NonZeroU32 = NonZeroU32::MIN.saturating_add(1);

/// A client may write 300 times at once, and 30 times a second, whatever sessions its writes present:
/// well above what a watch party on one network sends, so only a flood meets it, such as one that makes up
/// a new session for each write to get a fresh session budget.
const CLIENT_WRITE_BURST: NonZeroU32 = NonZeroU32::MIN.saturating_add(299);
const CLIENT_WRITES_PER_SECOND: NonZeroU32 = NonZeroU32::MIN.saturating_add(29);

/// Once in this many counted requests, the keys whose budget has refilled are forgotten:
/// the sweep reads every key, so it runs on a count, not on each request while many keys are kept.
const REQUESTS_PER_SWEEP: usize = 4096;

/// Who a request comes from, as the forwarded address tells: an IPv4 address, or an IPv6 address's /64,
/// which one client usually holds whole. `None` when the request carries none, as on a local run.
type Client = Option<IpAddr>;

/// Who a write comes from: the session it presents, or else its client.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Writer {
    Session([u8; 32]),
    Client(Client),
}

/// The budgets of every client and session, for one router.
pub struct RateLimits {
    sign_in: DefaultKeyedRateLimiter<Client>,
    writer_writes: DefaultKeyedRateLimiter<Writer>,
    client_writes: DefaultKeyedRateLimiter<Client>,
    counted: AtomicUsize,
}

impl RateLimits {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            sign_in: DefaultKeyedRateLimiter::keyed(Quota::per_minute(SIGN_INS_PER_MINUTE).allow_burst(SIGN_IN_BURST)),
            writer_writes: DefaultKeyedRateLimiter::keyed(
                Quota::per_second(SESSION_WRITES_PER_SECOND).allow_burst(SESSION_WRITE_BURST),
            ),
            client_writes: DefaultKeyedRateLimiter::keyed(
                Quota::per_second(CLIENT_WRITES_PER_SECOND).allow_burst(CLIENT_WRITE_BURST),
            ),
            counted: AtomicUsize::new(0),
        })
    }

    fn sweep_now_and_then(&self) {
        if self
            .counted
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(REQUESTS_PER_SWEEP)
        {
            self.sign_in.retain_recent();
            self.writer_writes.retain_recent();
            self.client_writes.retain_recent();
        }
    }
}

/// Counts each sign-in against its client, and each write against its session (or its client, without one)
/// and against its client, before anything else runs.
///
/// - Sign-in is a page the browser navigates to: fetched as anything else, it is refused uncounted, and past its
///   budget it ends on the sign-in page, which says to wait.
/// - A write past either budget is refused with 429 and `Retry-After`.
/// - Reads other than sign-in pass uncounted, and so does the fake sign-in of the test image, which the
///   end-to-end suite calls hundreds of times from one address.
pub async fn limit_sign_ins_and_writes(
    State(limits): State<Arc<RateLimits>>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    let headers = request.headers();
    if path == START_PATH || path == CALLBACK_PATH {
        if !is_navigation(headers) {
            return ApiError::navigation_required().into_response();
        }
        limits.sweep_now_and_then();
        if limits.sign_in.check_key(&forwarded_client(headers)).is_err() {
            tracing::info!("a client went past its sign-in limit, so its sign-in ends on the sign-in page");
            return SignInFailure::TooManyRequests.back_to_sign_in(None);
        }
    } else if !request.method().is_safe() && !is_fake_sign_in(path) {
        let client = forwarded_client(headers);
        let writer = presented_token(headers).map_or(Writer::Client(client), |token| {
            Writer::Session(*token.hash().as_bytes())
        });
        limits.sweep_now_and_then();
        // The writer's own budget first, so a write it refuses spends nothing of the client's.
        let verdict = limits
            .writer_writes
            .check_key(&writer)
            .and_then(|()| limits.client_writes.check_key(&client));
        if let Err(not_until) = verdict {
            tracing::info!("a client went past its write limit, so the write is refused");
            return (retry_after(&not_until), ApiError::too_many_requests()).into_response();
        }
    }
    next.run(request).await
}

/// Whether the browser fetches the request as a page. A browser too old to say so is taken at its word.
fn is_navigation(headers: &HeaderMap) -> bool {
    headers
        .get("sec-fetch-dest")
        .is_none_or(|destination| destination == "document")
}

/// The client whose address Cloud Run's front end appended last to `X-Forwarded-For`. Entries before it are the
/// client's own to write, so a client could pick any of them; the last is the address the front end saw.
fn forwarded_client(headers: &HeaderMap) -> Client {
    let last_line = headers.get_all("x-forwarded-for").iter().next_back()?;
    let address: IpAddr = last_line.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()?;
    Some(match address.to_canonical() {
        IpAddr::V6(address) => IpAddr::V6(Ipv6Addr::from_bits(address.to_bits() & !u128::from(u64::MAX))),
        ipv4 => ipv4,
    })
}

/// The whole seconds until the budget allows one more, at least one.
fn retry_after(not_until: &NotUntil<<DefaultClock as Clock>::Instant>) -> [(axum::http::HeaderName, String); 1] {
    let wait = not_until.wait_time_from(DefaultClock::default().now());
    let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    [(RETRY_AFTER, seconds.max(1).to_string())]
}

#[cfg(feature = "fake-identity")]
fn is_fake_sign_in(path: &str) -> bool {
    path.strip_prefix("/api") == Some(super::fake_identity::PATH)
}

#[cfg(not(feature = "fake-identity"))]
const fn is_fake_sign_in(_: &str) -> bool {
    false
}
