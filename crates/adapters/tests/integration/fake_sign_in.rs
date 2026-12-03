//! Signing in through the fake identity route, which only a build with the `fake-identity` feature has.

use axum::Router;
use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, ORIGIN, SET_COOKIE};
use axum::http::{Request, Response};
use serde_json::json;

use crate::support::{APP_ORIGIN, send};

pub const FAKE_SIGN_IN: &str = "/api/fake-identity/sign-in";

/// Signs in as Pat through the fake identity route, presenting `cookie` if there is one.
pub async fn sign_in_as_pat(app: &Router, cookie: Option<&str>) -> Response<Body> {
    let mut request = Request::post(FAKE_SIGN_IN)
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json");
    if let Some(cookie) = cookie {
        request = request.header(COOKIE, cookie);
    }
    let body = json!({ "subject": "subject-pat", "email": "pat@example.com", "name": "Pat Player" });
    send(app, request.body(Body::from(body.to_string())).unwrap()).await
}

pub fn set_cookie(response: &Response<Body>) -> &str {
    response
        .headers()
        .get(SET_COOKIE)
        .expect("the response sets a cookie")
        .to_str()
        .unwrap()
}

/// The `name=value` a browser would send back after `response`.
pub fn cookie_of(response: &Response<Body>) -> String {
    set_cookie(response).split(';').next().unwrap().to_owned()
}

pub async fn signed_in_cookie(app: &Router) -> String {
    cookie_of(&sign_in_as_pat(app, None).await)
}

/// The cookie of a fresh session for another player, whose Google name is `google_name`.
pub async fn signed_in_cookie_of(app: &Router, subject: &str, google_name: &str) -> String {
    let request = Request::post(FAKE_SIGN_IN)
        .header(ORIGIN, APP_ORIGIN)
        .header(CONTENT_TYPE, "application/json");
    let body = json!({ "subject": subject, "email": format!("{subject}@example.com"), "name": google_name });
    cookie_of(&send(app, request.body(Body::from(body.to_string())).unwrap()).await)
}
