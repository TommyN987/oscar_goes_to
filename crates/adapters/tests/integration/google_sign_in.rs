//! Sign-in with Google, end to end against the in-process issuer: the redirect, the callback,
//! the checks of the ID token, the failures, and the return path.

use std::sync::Arc;

use adapters::config::{CanonicalOrigin, GoogleClientSecret, GoogleCredentials};
use adapters::google::{GoogleRefusal, GoogleSignIn, SignInAttempt};
use adapters::http::{ApiState, router};
use adapters::postgres::PostgresStorage;
use adapters::telemetry::Telemetry;
use application::admin_emails::AdminEmails;
use axum::Router;
use axum::body::Body;
use axum::http::header::{COOKIE, LOCATION, SET_COOKIE};
use axum::http::{Request, Response, StatusCode};
use reqwest::Url;
use serde_json::{Value, json};
use sqlx::PgPool;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use domain::time::UtcInstant;

use crate::support::{APP_ORIGIN, FakeClock, app, body_json, send};
use crate::test_issuer::{CALLBACK, CLIENT_ID, CLIENT_SECRET, ISSUER, KEY_ID, TestIssuer, rs256_header};

const START: &str = "/api/session/sign-in";
const TODAY: i64 = 20_000;
const NOW_SECONDS: i64 = TODAY * 24 * 60 * 60;
const CODE: &str = "code-from-the-issuer";

fn google_client(issuer: &TestIssuer) -> GoogleSignIn {
    let credentials = GoogleCredentials {
        client_id: CLIENT_ID.into(),
        client_secret: GoogleClientSecret::new(CLIENT_SECRET),
    };
    GoogleSignIn::new(
        credentials,
        issuer.endpoints(),
        &CanonicalOrigin::parse(APP_ORIGIN).unwrap(),
    )
    .unwrap()
}

fn google_app(database: PgPool, issuer: &TestIssuer) -> Router {
    let canonical_origin = CanonicalOrigin::parse(APP_ORIGIN).unwrap();
    let google = google_client(issuer);
    let state = ApiState::new(
        PostgresStorage::new(database),
        Arc::new(FakeClock::on_day(TODAY)),
        AdminEmails::none(),
        canonical_origin,
    )
    .with_google_sign_in(google);
    router(None, state, Telemetry::disabled())
}

/// A sign-in the app has sent to the issuer: where it sent the browser, and the cookie it set for the attempt.
struct Started {
    authorization: Url,
    attempt_cookie: String,
}

impl Started {
    fn param(&self, name: &str) -> String {
        self.authorization
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
            .unwrap_or_else(|| panic!("the redirect carries no `{name}`"))
    }

    /// What the issuer asserts about Pat when every check should pass.
    fn claims_of_pat(&self) -> Value {
        json!({
            "iss": ISSUER,
            "aud": CLIENT_ID,
            "sub": "subject-pat",
            "email": "pat@example.com",
            "email_verified": true,
            "name": "Pat Player",
            "iat": NOW_SECONDS,
            "exp": NOW_SECONDS + 3600,
            "nonce": self.param("nonce"),
        })
    }

    /// The callback the issuer sends the browser to, with the attempt cookie the browser holds.
    fn callback(&self, query: &str) -> Request<Body> {
        Request::get(format!("{CALLBACK}?{query}"))
            .header(COOKIE, &self.attempt_cookie)
            .body(Body::empty())
            .unwrap()
    }
}

async fn start(app: &Router, return_to: Option<&str>) -> Started {
    let uri = match return_to {
        Some(path) => format!("{START}?return_to={}", urlencode(path)),
        None => START.to_owned(),
    };
    let response = send(app, Request::get(uri).body(Body::empty()).unwrap()).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let attempt_cookie = set_cookies(&response)
        .into_iter()
        .find(|cookie| cookie.starts_with("__Host-sign-in="))
        .unwrap();
    Started {
        authorization: Url::parse(location(&response)).unwrap(),
        attempt_cookie: attempt_cookie.split(';').next().unwrap().to_owned(),
    }
}

fn urlencode(value: &str) -> String {
    Url::parse_with_params("http://x/", [("v", value)])
        .unwrap()
        .query()
        .unwrap()[2..]
        .to_owned()
}

/// The issuer grants `id_token` for the attempt, and the browser comes back with the code.
async fn complete(app: &Router, issuer: &TestIssuer, started: &Started, id_token: String) -> Response<Body> {
    issuer.grant(CODE, &started.param("code_challenge"), id_token);
    let query = format!("code={CODE}&state={}", started.param("state"));
    send(app, started.callback(&query)).await
}

/// Signs in as Pat with `claims`, from a fresh attempt.
async fn sign_in_with(app: &Router, issuer: &TestIssuer, claims: impl FnOnce(&mut Value)) -> Response<Body> {
    let started = start(app, None).await;
    let mut pat = started.claims_of_pat();
    claims(&mut pat);
    complete(app, issuer, &started, issuer.sign(&rs256_header(), &pat)).await
}

fn location(response: &Response<Body>) -> &str {
    response.headers()[LOCATION].to_str().unwrap()
}

fn set_cookies(response: &Response<Body>) -> Vec<String> {
    response
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .map(|cookie| cookie.to_str().unwrap().to_owned())
        .collect()
}

fn session_cookie(response: &Response<Body>) -> Option<String> {
    set_cookies(response)
        .into_iter()
        .find(|cookie| cookie.starts_with("__Host-session=") && !cookie.contains("Max-Age=0"))
        .map(|cookie| cookie.split(';').next().unwrap().to_owned())
}

/// The callback sent the browser to the sign-in page with `failure`, signed nobody in, and ended the attempt.
fn assert_refused_with(response: &Response<Body>, failure: &str) {
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(response), format!("/sign-in?failure={failure}"));
    assert_eq!(session_cookie(response), None);
    assert!(
        set_cookies(response)
            .iter()
            .any(|cookie| cookie.starts_with("__Host-sign-in=; Max-Age=0")),
        "the attempt cookie is not cleared: {:?}",
        set_cookies(response)
    );
}

async fn email_and_name_of_the_only_player(database: &PgPool) -> (String, Option<String>) {
    sqlx::query_as("SELECT email, display_name FROM players")
        .fetch_one(database)
        .await
        .unwrap()
}

#[sqlx::test]
async fn rule_3_1_1_start_sends_the_browser_to_google_with_pkce_state_and_nonce(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let response = send(&app, Request::get(START).body(Body::empty()).unwrap()).await;

    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let started = Started {
        authorization: Url::parse(location(&response)).unwrap(),
        attempt_cookie: String::new(),
    };
    assert!(location(&response).starts_with(&issuer.endpoints().authorization));
    assert_eq!(started.param("response_type"), "code");
    assert_eq!(started.param("client_id"), CLIENT_ID);
    assert_eq!(started.param("redirect_uri"), format!("{APP_ORIGIN}{CALLBACK}"));
    assert_eq!(started.param("scope"), "openid email profile");
    assert_eq!(started.param("code_challenge_method"), "S256");
    for random in ["state", "nonce", "code_challenge"] {
        assert_eq!(started.param(random).len(), 43, "`{random}` holds 32 random bytes");
    }
    let attempt = set_cookies(&response)
        .into_iter()
        .find(|cookie| cookie.starts_with("__Host-sign-in="))
        .unwrap();
    assert!(
        attempt.ends_with("; Max-Age=600; Path=/; HttpOnly; Secure; SameSite=Lax"),
        "{attempt}"
    );
}

#[sqlx::test]
async fn two_starts_draw_different_state_nonce_and_verifier(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let first = start(&app, None).await;
    let second = start(&app, None).await;

    for random in ["state", "nonce", "code_challenge"] {
        assert_ne!(first.param(random), second.param(random), "`{random}`");
    }
}

#[sqlx::test]
async fn a_callback_with_the_right_state_signs_the_player_in(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database.clone(), &issuer);

    let response = sign_in_with(&app, &issuer, |_| {}).await;

    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/");
    assert!(
        set_cookies(&response)
            .iter()
            .any(|cookie| cookie.starts_with("__Host-sign-in=; Max-Age=0"))
    );
    let who = Request::get("/api/session")
        .header(COOKIE, session_cookie(&response).unwrap())
        .body(Body::empty())
        .unwrap();
    let who = send(&app, who).await;
    assert_eq!(who.status(), StatusCode::OK);
    assert_eq!(
        email_and_name_of_the_only_player(&database).await,
        ("pat@example.com".into(), None)
    );
}

#[sqlx::test]
async fn rule_3_1_1_a_callback_with_a_wrong_state_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;
    let id_token = issuer.sign(&rs256_header(), &started.claims_of_pat());
    issuer.grant(CODE, &started.param("code_challenge"), id_token);

    let response = send(&app, started.callback(&format!("code={CODE}&state=not-the-state"))).await;

    assert_refused_with(&response, "google_error");
}

/// A callback the browser did not start here, such as one an attacker sends to a victim, carries no attempt.
#[sqlx::test]
async fn a_callback_without_the_attempt_cookie_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;
    let id_token = issuer.sign(&rs256_header(), &started.claims_of_pat());
    issuer.grant(CODE, &started.param("code_challenge"), id_token);
    let query = format!("code={CODE}&state={}", started.param("state"));

    let response = send(
        &app,
        Request::get(format!("{CALLBACK}?{query}")).body(Body::empty()).unwrap(),
    )
    .await;

    assert_refused_with(&response, "google_error");
}

#[sqlx::test]
async fn rule_3_1_2_an_id_token_with_a_bad_signature_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;
    let signed = issuer.sign(&rs256_header(), &started.claims_of_pat());
    let mut sam = started.claims_of_pat();
    sam["sub"] = "subject-sam".into();
    let [header, _, signature] = signed.split('.').collect::<Vec<_>>()[..] else {
        panic!("a JWS has three parts")
    };
    let payload_of_sam = issuer.sign(&rs256_header(), &sam).split('.').nth(1).unwrap().to_owned();

    let response = complete(
        &app,
        &issuer,
        &started,
        format!("{header}.{payload_of_sam}.{signature}"),
    )
    .await;

    assert_refused_with(&response, "google_error");
}

#[sqlx::test]
async fn rule_3_1_2_an_id_token_from_another_issuer_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let response = sign_in_with(&app, &issuer, |claims| {
        claims["iss"] = "https://elsewhere.example".into()
    })
    .await;

    assert_refused_with(&response, "google_error");
}

#[sqlx::test]
async fn rule_3_1_2_an_id_token_for_another_client_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let response = sign_in_with(&app, &issuer, |claims| {
        claims["aud"] = "another-client.apps.googleusercontent.com".into();
    })
    .await;

    assert_refused_with(&response, "google_error");
}

#[sqlx::test]
async fn rule_3_1_2_an_expired_id_token_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let response = sign_in_with(&app, &issuer, |claims| claims["exp"] = NOW_SECONDS.into()).await;

    assert_refused_with(&response, "google_error");
}

#[sqlx::test]
async fn rule_3_1_2_an_id_token_with_another_nonce_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let response = sign_in_with(&app, &issuer, |claims| claims["nonce"] = "another-nonce".into()).await;

    assert_refused_with(&response, "google_error");
}

/// Google signs with RS256 only; a token that names another algorithm is not trusted to mean it.
#[sqlx::test]
async fn an_id_token_that_names_another_algorithm_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;
    let header = json!({ "alg": "HS256", "kid": KEY_ID, "typ": "JWT" });

    let response = complete(&app, &issuer, &started, issuer.sign(&header, &started.claims_of_pat())).await;

    assert_refused_with(&response, "google_error");
}

#[sqlx::test]
async fn an_id_token_signed_with_an_unpublished_key_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;
    let header = json!({ "alg": "RS256", "kid": "unpublished-key", "typ": "JWT" });

    let response = complete(&app, &issuer, &started, issuer.sign(&header, &started.claims_of_pat())).await;

    assert_refused_with(&response, "google_error");
}

/// Rule 3.1.6's redirect for canceled consent; plan item P3.5.1 renders its message and retry.
#[sqlx::test]
async fn rule_3_1_6_canceled_consent_returns_to_sign_in_as_canceled(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;

    let query = format!("error=access_denied&state={}", started.param("state"));
    let response = send(&app, started.callback(&query)).await;

    assert_refused_with(&response, "canceled");
}

/// Rule 3.1.6's redirect for a Google error; plan item P3.5.1 renders its message and retry.
#[sqlx::test]
async fn rule_3_1_6_a_google_error_returns_to_sign_in_as_a_google_error(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;

    let query = format!("error=server_error&state={}", started.param("state"));
    let response = send(&app, started.callback(&query)).await;

    assert_refused_with(&response, "google_error");
}

/// A code the issuer will not exchange, such as one already used, is a Google error too.
#[sqlx::test]
async fn a_code_the_issuer_refuses_returns_to_sign_in_as_a_google_error(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;

    let query = format!("code=never-granted&state={}", started.param("state"));
    let response = send(&app, started.callback(&query)).await;

    assert_refused_with(&response, "google_error");
}

/// Rule 3.1.6's redirect for an unverified email; plan item P3.5.1 renders its message and retry.
#[sqlx::test]
async fn rule_3_1_6_an_unverified_email_returns_to_sign_in_as_unverified(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database.clone(), &issuer);

    let response = sign_in_with(&app, &issuer, |claims| claims["email_verified"] = false.into()).await;

    assert_refused_with(&response, "unverified_email");
    let players: i64 = sqlx::query_scalar("SELECT count(*) FROM players")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(players, 0);
}

/// The refusal's "Use a different Google account" (spec rule 4.8.10.3) asks Google for its account chooser,
/// so the removed account is not signed in again without a choice. Every other start lets Google decide.
#[sqlx::test]
async fn rule_4_8_10_3_a_start_that_chooses_an_account_asks_google_for_its_chooser(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let choosing = send(
        &app,
        Request::get(format!("{START}?choose_account=true"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let plain = start(&app, None).await;

    let choosing = Url::parse(location(&choosing)).unwrap();
    let prompt = |url: &Url| {
        url.query_pairs()
            .find(|(key, _)| key == "prompt")
            .map(|(_, value)| value.into_owned())
    };
    assert_eq!(prompt(&choosing).as_deref(), Some("select_account"));
    assert_eq!(prompt(&plain.authorization), None);
}

/// Rule 3.1.5's redirect for an account the admin removed; the sign-in page shows the refusal.
#[sqlx::test]
async fn rule_3_1_5_a_blocked_account_returns_to_sign_in_as_blocked(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database.clone(), &issuer);
    sqlx::query("INSERT INTO blocked_accounts (google_subject, email, removed_at) VALUES ('subject-pat', 'pat@example.com', now())")
        .execute(&database)
        .await
        .unwrap();

    let response = sign_in_with(&app, &issuer, |_| {}).await;

    assert_refused_with(&response, "blocked");
    let players: i64 = sqlx::query_scalar("SELECT count(*) FROM players")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(players, 0);
}

#[sqlx::test]
async fn rule_3_1_4_a_changed_google_email_updates_the_player_and_keeps_the_name(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database.clone(), &issuer);
    sign_in_with(&app, &issuer, |_| {}).await;
    sqlx::query("UPDATE players SET display_name = 'Pat', display_name_key = 'pat', suggested_name = NULL")
        .execute(&database)
        .await
        .unwrap();

    let response = sign_in_with(&app, &issuer, |claims| claims["email"] = "pat@example.org".into()).await;

    assert!(session_cookie(&response).is_some());
    assert_eq!(
        email_and_name_of_the_only_player(&database).await,
        ("pat@example.org".into(), Some("Pat".into()))
    );
}

#[sqlx::test]
async fn rule_3_1_7_a_return_path_outside_the_origin_is_ignored(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    for elsewhere in [
        "https://elsewhere.example/ballot",
        "//elsewhere.example/ballot",
        "/\\elsewhere.example/ballot",
        "/\t/elsewhere.example/ballot",
        "ballot",
    ] {
        let started = start(&app, Some(elsewhere)).await;
        let id_token = issuer.sign(&rs256_header(), &started.claims_of_pat());

        let response = complete(&app, &issuer, &started, id_token).await;

        assert_eq!(location(&response), "/", "return path {elsewhere:?}");
    }
}

#[sqlx::test]
async fn a_same_origin_return_path_is_where_the_sign_in_ends(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, Some("/ballot?category=best-picture")).await;
    let id_token = issuer.sign(&rs256_header(), &started.claims_of_pat());

    let response = complete(&app, &issuer, &started, id_token).await;

    assert_eq!(location(&response), "/ballot?category=best-picture");
}

/// Plan decision D27: without a Google client, both sign-in operations answer 503.
#[sqlx::test]
async fn without_google_credentials_both_sign_in_operations_are_unavailable(database: PgPool) {
    let app = app(database);

    for path in [START.to_owned(), format!("{CALLBACK}?code={CODE}&state=any")] {
        let response = send(&app, Request::get(&path).body(Body::empty()).unwrap()).await;

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(body_json(response).await["code"], "sign_in_unavailable", "{path}");
    }
}

/// Spec rule 3.2.3 through the callback: a Google sign-in ends the session the browser presented, as any sign-in does.
#[sqlx::test]
async fn a_google_sign_in_ends_the_session_the_browser_presented(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let before = session_cookie(&sign_in_with(&app, &issuer, |_| {}).await).unwrap();
    let started = start(&app, None).await;
    issuer.grant(
        CODE,
        &started.param("code_challenge"),
        issuer.sign(&rs256_header(), &started.claims_of_pat()),
    );

    let callback = Request::get(format!("{CALLBACK}?code={CODE}&state={}", started.param("state")))
        .header(COOKIE, format!("{}; {before}", started.attempt_cookie))
        .body(Body::empty())
        .unwrap();
    let after = session_cookie(&send(&app, callback).await).unwrap();

    let status_with = |cookie: String| {
        let app = app.clone();
        async move {
            let request = Request::get("/api/session")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .unwrap();
            send(&app, request).await.status()
        }
    };
    assert_eq!(status_with(before).await, StatusCode::UNAUTHORIZED);
    assert_eq!(status_with(after).await, StatusCode::OK);
}

/// Google's documentation allows its issuer without the scheme too.
#[sqlx::test]
async fn an_id_token_from_googles_issuer_without_the_scheme_is_accepted(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);

    let response = sign_in_with(&app, &issuer, |claims| claims["iss"] = "accounts.google.com".into()).await;

    assert!(session_cookie(&response).is_some());
}

/// The `state` is checked before Google's `error`, so a link from another site cannot cancel a sign-in in progress.
#[sqlx::test]
async fn a_canceled_consent_with_a_wrong_state_is_refused_as_a_google_error(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, None).await;

    let response = send(&app, started.callback("error=access_denied&state=not-the-state")).await;

    assert_refused_with(&response, "google_error");
}

/// The return path is checked again when the cookie comes back, so a cookie written elsewhere cannot redirect.
#[sqlx::test]
async fn an_attempt_cookie_with_a_return_path_outside_the_origin_is_refused(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let mut started = start(&app, None).await;
    let (attempt, _) = started.attempt_cookie.rsplit_once('.').unwrap();
    started.attempt_cookie = format!("{attempt}.{}", URL_SAFE_NO_PAD.encode("//elsewhere.example"));
    issuer.grant(
        CODE,
        &started.param("code_challenge"),
        issuer.sign(&rs256_header(), &started.claims_of_pat()),
    );

    let response = send(
        &app,
        started.callback(&format!("code={CODE}&state={}", started.param("state"))),
    )
    .await;

    assert_refused_with(&response, "google_error");
}

/// A browser drops a cookie of more than about 4 KB, which would fail the sign-in; a long return path ends home instead.
#[sqlx::test]
async fn a_return_path_too_long_for_the_attempt_cookie_ends_home(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, Some(&format!("/{}", "a".repeat(600)))).await;
    let id_token = issuer.sign(&rs256_header(), &started.claims_of_pat());

    let response = complete(&app, &issuer, &started, id_token).await;

    assert!(started.attempt_cookie.len() < 300, "{}", started.attempt_cookie.len());
    assert_eq!(location(&response), "/");
}

/// The token endpoint's OAuth error, such as `invalid_client`, is what tells a misconfigured client apart.
#[tokio::test]
async fn a_refused_code_reports_googles_error_code() {
    let issuer = TestIssuer::start().await;
    let now = UtcInstant::from_millis_since_epoch(NOW_SECONDS * 1000);

    let refused = google_client(&issuer)
        .identify("never-granted", &SignInAttempt::generate().unwrap(), now)
        .await
        .unwrap_err();

    assert!(
        matches!(&refused, GoogleRefusal::CodeRefused { error: Some(error), .. } if error == "invalid_grant"),
        "{refused:?}"
    );
}

/// The sign-in page passes the return path back to the button, so a retry still ends where the visit began.
#[sqlx::test]
async fn a_failed_sign_in_returns_to_sign_in_with_its_return_path(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database, &issuer);
    let started = start(&app, Some("/ballot?category=best-picture")).await;

    let query = format!("error=access_denied&state={}", started.param("state"));
    let response = send(&app, started.callback(&query)).await;

    assert_eq!(
        location(&response),
        "/sign-in?failure=canceled&return_to=%2Fballot%3Fcategory%3Dbest-picture"
    );
}

/// Finding 2.7 of the P3.4 review: the callback is a page the browser navigates to, so the server's own failure
/// returns to the sign-in page too, instead of showing the JSON error.
#[sqlx::test]
async fn a_server_failure_returns_to_sign_in_as_a_server_error(database: PgPool) {
    let issuer = TestIssuer::start().await;
    let app = google_app(database.clone(), &issuer);
    let started = start(&app, None).await;
    issuer.grant(
        CODE,
        &started.param("code_challenge"),
        issuer.sign(&rs256_header(), &started.claims_of_pat()),
    );
    database.close().await;

    let response = send(
        &app,
        started.callback(&format!("code={CODE}&state={}", started.param("state"))),
    )
    .await;

    assert_refused_with(&response, "server_error");
}
