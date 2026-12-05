//! The app's own rate limits (spec rule 6.5.3): sign-in per client, writes per session.

use axum::Router;
use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, LOCATION, ORIGIN, RETRY_AFTER};
use axum::http::{Request, StatusCode};
use sqlx::PgPool;

use crate::support::{APP_ORIGIN, app, body_json, send};

/// The header Cloud Run's front end appends the client's address to.
const FORWARDED_FOR: &str = "x-forwarded-for";

/// A request to start sign-in, or to finish it, from `client`, after whatever a client may have written itself.
fn sign_in_request(attempt: usize, client: &str) -> Request<Body> {
    let path = if attempt.is_multiple_of(2) {
        "/api/session/sign-in"
    } else {
        "/api/session/sign-in/callback?code=c&state=s"
    };
    Request::get(path)
        .header(FORWARDED_FOR, format!("192.0.2.{}, {client}", attempt % 250))
        .body(Body::empty())
        .unwrap()
}

/// Sends `count` sign-in requests from `client` and returns their statuses.
async fn sign_in_burst(app: &Router, client: &str, count: usize) -> Vec<StatusCode> {
    let mut statuses = Vec::with_capacity(count);
    for attempt in 0..count {
        statuses.push(send(app, sign_in_request(attempt, client)).await.status());
    }
    statuses
}

/// Where a sign-in refused by the limit ends: the sign-in page, which says to wait.
const SIGN_IN_PAGE_TOO_MANY: &str = "/sign-in?failure=too_many_requests";

/// The header in which a browser says what a request fetches, such as a page (`document`) or an image.
const FETCH_DEST: &str = "sec-fetch-dest";

/// Rule 6.5.3's sign-in half: 60 requests at once from one client, so a watch party can sign in together,
/// then one more every 10 seconds. The address forwarded last is the client's; what it wrote before does not count.
/// The test app has no Google client, so a request the limit lets through reaches sign-in and answers 503.
/// Sign-in is a page the browser navigates to, so a refusal ends on the sign-in page, which says why.
#[sqlx::test]
async fn rule_6_5_3_a_burst_of_sign_ins_beyond_the_limit_ends_on_the_sign_in_page(database: PgPool) {
    let app = app(database);

    let within = sign_in_burst(&app, "203.0.113.7", 60).await;
    let beyond = send(&app, sign_in_request(60, "203.0.113.7")).await;
    let another_client = send(&app, sign_in_request(0, "203.0.113.8")).await;

    assert!(
        within.iter().all(|status| *status == StatusCode::SERVICE_UNAVAILABLE),
        "{within:?}"
    );
    assert_eq!(beyond.status(), StatusCode::SEE_OTHER);
    assert_eq!(beyond.headers()[LOCATION], SIGN_IN_PAGE_TOO_MANY);
    assert_eq!(another_client.status(), StatusCode::SERVICE_UNAVAILABLE);
}

/// A page of any site can make its visitors' browsers fetch sign-in, say as an image, and spend the budget of
/// everyone on their network. Only a navigation reaches sign-in and counts; anything else is refused uncounted.
#[sqlx::test]
async fn a_sign_in_fetched_as_anything_but_a_page_is_refused_and_not_counted(database: PgPool) {
    let app = app(database);

    let mut fetched = Vec::new();
    for attempt in 0..61 {
        let mut request = sign_in_request(attempt, "203.0.113.7");
        request.headers_mut().insert(FETCH_DEST, "image".parse().unwrap());
        fetched.push(send(&app, request).await);
    }
    let mut navigated = sign_in_request(0, "203.0.113.7");
    navigated.headers_mut().insert(FETCH_DEST, "document".parse().unwrap());
    let navigated = send(&app, navigated).await;

    assert!(
        fetched
            .iter()
            .all(|response| response.status() == StatusCode::FORBIDDEN)
    );
    assert_eq!(body_json(fetched.pop().unwrap()).await["code"], "navigation_required");
    assert_eq!(navigated.status(), StatusCode::SERVICE_UNAVAILABLE);
}

/// An IPv6 client usually holds a whole /64, so the /64 is the client: its other addresses share its budget.
#[sqlx::test]
async fn an_ipv6_client_is_its_64_bit_prefix(database: PgPool) {
    let app = app(database);

    sign_in_burst(&app, "2001:db8::1", 60).await;
    let same_prefix = send(&app, sign_in_request(0, "2001:db8::2")).await;
    let next_prefix = send(&app, sign_in_request(0, "2001:db8:0:1::1")).await;

    assert_eq!(same_prefix.status(), StatusCode::SEE_OTHER);
    assert_eq!(next_prefix.status(), StatusCode::SERVICE_UNAVAILABLE);
}

/// Every write counts against its client too, more loosely: a burst of 300, then 30 a second.
/// A client that sends a fresh made-up session on each write still meets that limit.
#[sqlx::test]
async fn rule_6_5_3_writes_with_made_up_sessions_are_limited_per_client(database: PgPool) {
    let app = app(database);
    let sign_out_with_made_up_session = |attempt: usize, client: &str| {
        Request::post("/api/session/sign-out")
            .header(ORIGIN, APP_ORIGIN)
            .header(CONTENT_TYPE, "application/json")
            .header(COOKIE, format!("__Host-session={attempt:064x}"))
            .header(FORWARDED_FOR, client.to_owned())
            .body(Body::from("{}"))
            .unwrap()
    };

    // The budget refills 30 times a second, so the writes go on until one is refused, however slow the machine.
    let mut statuses = Vec::new();
    for attempt in 0..3000 {
        let status = send(&app, sign_out_with_made_up_session(attempt, "203.0.113.7"))
            .await
            .status();
        statuses.push(status);
        if status == StatusCode::TOO_MANY_REQUESTS {
            break;
        }
    }
    let another_client = send(&app, sign_out_with_made_up_session(0, "203.0.113.8")).await;

    assert!(
        statuses[..300].iter().all(|status| *status == StatusCode::UNAUTHORIZED),
        "{statuses:?}"
    );
    assert_eq!(statuses.last(), Some(&StatusCode::TOO_MANY_REQUESTS));
    assert_eq!(another_client.status(), StatusCode::UNAUTHORIZED);
}

/// A write with no session counts against its client: it cannot pick a fresh budget by leaving the cookie out.
#[sqlx::test]
async fn rule_6_5_3_writes_without_a_session_are_limited_per_client(database: PgPool) {
    let app = app(database);
    let sign_out_from = |client: &str| {
        Request::post("/api/session/sign-out")
            .header(ORIGIN, APP_ORIGIN)
            .header(CONTENT_TYPE, "application/json")
            .header(FORWARDED_FOR, client.to_owned())
            .body(Body::from("{}"))
            .unwrap()
    };

    let mut statuses = Vec::new();
    for _ in 0..40 {
        statuses.push(send(&app, sign_out_from("203.0.113.7")).await.status());
    }
    let refused = send(&app, sign_out_from("203.0.113.7")).await;
    let another_client = send(&app, sign_out_from("203.0.113.8")).await.status();

    assert!(
        statuses[..30].iter().all(|status| *status == StatusCode::UNAUTHORIZED),
        "{statuses:?}"
    );
    assert!(statuses[30..].contains(&StatusCode::TOO_MANY_REQUESTS), "{statuses:?}");
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(refused.headers().contains_key(RETRY_AFTER));
    assert_eq!(body_json(refused).await["code"], "too_many_requests");
    assert_eq!(another_client, StatusCode::UNAUTHORIZED);
}

#[cfg(feature = "fake-identity")]
mod writes {
    use axum::Router;
    use axum::body::Body;
    use axum::http::header::{CONTENT_TYPE, COOKIE, ORIGIN};
    use axum::http::{Request, StatusCode};
    use sqlx::PgPool;

    use super::FORWARDED_FOR;
    use crate::fake_sign_in::signed_in_cookie_of;
    use crate::support::{APP_ORIGIN, app, send};

    async fn rename(app: &Router, cookie: &str, name: &str) -> StatusCode {
        let request = Request::put("/api/account/display-name")
            .header(ORIGIN, APP_ORIGIN)
            .header(CONTENT_TYPE, "application/json")
            .header(COOKIE, cookie)
            .header(FORWARDED_FOR, "203.0.113.7")
            .body(Body::from(serde_json::json!({ "display_name": name }).to_string()))
            .unwrap();
        send(app, request).await.status()
    }

    /// Rule 6.5.3's write half: 30 writes at once per session, then two a second. Players at one watch party share
    /// an address, so another session from it is not held back; signing in through the fake route is not limited.
    /// The limiter runs on the machine's clock: the ten writes past the burst would all pass only if each took
    /// half a second, which an in-process request never does.
    #[sqlx::test]
    async fn rule_6_5_3_a_burst_of_writes_beyond_the_limit_returns_429_for_that_session_only(database: PgPool) {
        let app = app(database);
        let pat = signed_in_cookie_of(&app, "pat", "Pat").await;
        let sam = signed_in_cookie_of(&app, "sam", "Sam").await;

        let mut statuses = Vec::new();
        for _ in 0..40 {
            statuses.push(rename(&app, &pat, "Pat").await);
        }
        let sams_write = rename(&app, &sam, "Sam").await;

        assert!(
            statuses[..30].iter().all(|status| *status == StatusCode::NO_CONTENT),
            "{statuses:?}"
        );
        assert!(statuses[30..].contains(&StatusCode::TOO_MANY_REQUESTS), "{statuses:?}");
        assert_eq!(sams_write, StatusCode::NO_CONTENT);
    }
}
