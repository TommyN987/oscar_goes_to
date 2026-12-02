//! An OpenID provider in the test process, standing in for Google. It serves a token endpoint that checks
//! the client and the PKCE verifier, and a key endpoint; it signs ID tokens with a test-only RSA key.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use adapters::google::GoogleEndpoints;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair, RsaPublicKeyComponents};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::support::APP_ORIGIN;

pub const CLIENT_ID: &str = "test-client.apps.googleusercontent.com";
pub const CLIENT_SECRET: &str = "test-client-secret";
pub const KEY_ID: &str = "test-key";
/// Google's issuer, which the adapter checks for whoever serves the endpoints.
pub const ISSUER: &str = "https://accounts.google.com";
pub const CALLBACK: &str = "/api/session/sign-in/callback";

/// A 2048-bit RSA key made for these tests with `openssl genpkey`; it signs nothing else.
const TEST_ONLY_PRIVATE_KEY: &[u8] = include_bytes!("fixtures/test-issuer-rsa-2048.pk8");

/// A code the issuer will exchange once, for the PKCE challenge the browser carried to the issuer.
struct Grant {
    code_challenge: String,
    id_token: String,
}

#[derive(Clone)]
struct Issuer {
    grants: Arc<Mutex<HashMap<String, Grant>>>,
    key: Arc<RsaKeyPair>,
}

pub struct TestIssuer {
    origin: String,
    issuer: Issuer,
}

impl TestIssuer {
    /// Serves the issuer on a free port of 127.0.0.1 for the rest of the test.
    pub async fn start() -> Self {
        let issuer = Issuer {
            grants: Arc::default(),
            key: Arc::new(RsaKeyPair::from_pkcs8(TEST_ONLY_PRIVATE_KEY).unwrap()),
        };
        let routes = Router::new()
            .route("/token", post(exchange_code))
            .route("/certs", get(published_keys))
            .with_state(issuer.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        Self { origin, issuer }
    }

    pub fn endpoints(&self) -> GoogleEndpoints {
        GoogleEndpoints {
            authorization: format!("{}/authorize", self.origin),
            token: format!("{}/token", self.origin),
            keys: format!("{}/certs", self.origin),
        }
    }

    /// Lets `code` be exchanged once, for `id_token`, by whoever holds the verifier of `code_challenge`.
    pub fn grant(&self, code: &str, code_challenge: &str, id_token: String) {
        self.issuer.grants.lock().unwrap().insert(
            code.into(),
            Grant {
                code_challenge: code_challenge.into(),
                id_token,
            },
        );
    }

    /// A compact JWS of `claims` under `header`, signed RS256 with the test key whatever the header says.
    pub fn sign(&self, header: &Value, claims: &Value) -> String {
        let signing_input = format!("{}.{}", encode_json(header), encode_json(claims));
        let mut signature = vec![0; self.issuer.key.public().modulus_len()];
        self.issuer
            .key
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                signing_input.as_bytes(),
                &mut signature,
            )
            .unwrap();
        format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(signature))
    }
}

/// The header Google puts on an ID token.
pub fn rs256_header() -> Value {
    json!({ "alg": "RS256", "kid": KEY_ID, "typ": "JWT" })
}

fn encode_json(value: &Value) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).unwrap())
}

async fn exchange_code(
    State(issuer): State<Issuer>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let refused = || (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid_grant" })));
    let field = |name: &str| form.get(name).map(String::as_str);
    let redirect_uri = format!("{APP_ORIGIN}{CALLBACK}");
    if field("grant_type") != Some("authorization_code")
        || field("client_id") != Some(CLIENT_ID)
        || field("client_secret") != Some(CLIENT_SECRET)
        || field("redirect_uri") != Some(redirect_uri.as_str())
    {
        return Err(refused());
    }
    let grant = field("code")
        .and_then(|code| issuer.grants.lock().unwrap().remove(code))
        .ok_or_else(refused)?;
    let verifier = field("code_verifier").ok_or_else(refused)?;
    let challenge = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()));
    if challenge != grant.code_challenge {
        return Err(refused());
    }
    Ok(Json(json!({
        "access_token": "unused",
        "expires_in": 3599,
        "token_type": "Bearer",
        "scope": "openid email profile",
        "id_token": grant.id_token,
    })))
}

async fn published_keys(State(issuer): State<Issuer>) -> Json<Value> {
    let public = RsaPublicKeyComponents::<Vec<u8>>::from(issuer.key.public());
    Json(json!({
        "keys": [{
            // A key of another type, as a key set may hold beside the RSA keys; the adapter skips it.
            "kty": "EC",
            "alg": "ES256",
            "use": "sig",
            "kid": "elliptic-key",
            "crv": "P-256",
            "x": "f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU",
            "y": "x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0",
        }, {
            "kty": "RSA",
            "alg": "RS256",
            "use": "sig",
            "kid": KEY_ID,
            "n": URL_SAFE_NO_PAD.encode(public.n),
            "e": URL_SAFE_NO_PAD.encode(public.e),
        }]
    }))
}
