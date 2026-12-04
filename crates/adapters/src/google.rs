//! Sign-in with Google, as an OpenID Connect client: the authorization-code flow with PKCE, `state` and `nonce`
//! (spec rule 3.1.1), and the checks of the ID token (spec rule 3.1.2).

mod id_token;

use std::fmt;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use domain::player::IdentityClaims;
use domain::time::UtcInstant;
use reqwest::{StatusCode, Url};
use ring::rand::{SecureRandom, SystemRandom};
use serde::Deserialize;

use crate::config::{CanonicalOrigin, GoogleClientSecret, GoogleCredentials};
pub use id_token::IdTokenRefusal;
use id_token::{Expected, PublishedKeys};

/// Where Google's provider sends the browser back to, on this app's origin.
pub const CALLBACK_PATH: &str = "/api/session/sign-in/callback";

/// The scopes of spec rule 3.1.1: an ID token, with the email and the name.
const SCOPES: &str = "openid email profile";

/// A call to Google that takes longer than this has failed; the browser is still waiting on the callback.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// Where the provider's endpoints are. Tests point them at an issuer in the test process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleEndpoints {
    pub authorization: String,
    pub token: String,
    pub keys: String,
}

impl GoogleEndpoints {
    /// Google's endpoints, as its discovery document listed them on 2026-12-02.
    pub fn google() -> Self {
        Self {
            authorization: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            keys: "https://www.googleapis.com/oauth2/v3/certs".into(),
        }
    }
}

type UrlParseError = <Url as std::str::FromStr>::Err;

/// Why the client could not be set up. Startup fails on it.
#[derive(Debug, thiserror::Error)]
pub enum GoogleSetupError {
    #[error("the Google endpoint `{endpoint}` is not a URL")]
    Endpoint {
        endpoint: String,
        #[source]
        source: UrlParseError,
    },
    #[error("no HTTP client could be built for Google")]
    HttpClient(#[from] reqwest::Error),
}

/// The system's randomness failed, so no attempt could be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the system's randomness is unavailable")]
pub struct RandomnessUnavailable;

/// What one sign-in must find again on its callback: the `state` it sent, the `nonce` the ID token must carry,
/// and the PKCE verifier whose S256 challenge went to Google.
///
/// Invariant: each is 32 random bytes in unpadded base64url, 43 characters.
#[derive(Clone, PartialEq, Eq)]
pub struct SignInAttempt {
    state: String,
    nonce: String,
    code_verifier: String,
}

const RANDOM_BYTES: usize = 32;
const RANDOM_CHARACTERS: usize = 43;

impl SignInAttempt {
    pub fn generate() -> Result<Self, RandomnessUnavailable> {
        let random = SystemRandom::new();
        let draw = || {
            let mut bytes = [0; RANDOM_BYTES];
            random.fill(&mut bytes).map_err(|_| RandomnessUnavailable)?;
            Ok(URL_SAFE_NO_PAD.encode(bytes))
        };
        Ok(Self {
            state: draw()?,
            nonce: draw()?,
            code_verifier: draw()?,
        })
    }

    /// The attempt a cookie carried back, if each part has the form `generate` gives it.
    pub fn from_parts(state: &str, nonce: &str, code_verifier: &str) -> Option<Self> {
        let well_formed = |part: &str| {
            part.len() == RANDOM_CHARACTERS
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        };
        [state, nonce, code_verifier]
            .into_iter()
            .all(well_formed)
            .then(|| Self {
                state: state.into(),
                nonce: nonce.into(),
                code_verifier: code_verifier.into(),
            })
    }

    pub fn state(&self) -> &str {
        &self.state
    }

    pub fn nonce(&self) -> &str {
        &self.nonce
    }

    pub fn code_verifier(&self) -> &str {
        &self.code_verifier
    }

    /// The S256 challenge of RFC 7636: the verifier's SHA-256, in unpadded base64url.
    fn code_challenge(&self) -> String {
        URL_SAFE_NO_PAD.encode(ring::digest::digest(
            &ring::digest::SHA256,
            self.code_verifier.as_bytes(),
        ))
    }
}

impl fmt::Debug for SignInAttempt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SignInAttempt(<redacted>)")
    }
}

/// Why Google's answer could not sign anyone in. The browser is told only that Google failed.
#[derive(Debug, thiserror::Error)]
pub enum GoogleRefusal {
    #[error("the call to Google failed")]
    Call(#[source] reqwest::Error),
    /// `error` is the OAuth error code Google gave, such as `invalid_grant` or `invalid_client`.
    #[error("Google's token endpoint refused the code with {status} and the OAuth error {error:?}")]
    CodeRefused { status: StatusCode, error: Option<String> },
    #[error("Google's key endpoint answered {0}")]
    KeysUnavailable(StatusCode),
    #[error(transparent)]
    IdToken(#[from] IdTokenRefusal),
}

/// Telemetry carries no raw URL, and reqwest writes one into its error, so the conversion drops it.
impl From<reqwest::Error> for GoogleRefusal {
    fn from(error: reqwest::Error) -> Self {
        Self::Call(error.without_url())
    }
}

/// The client Google issued for this app, and where its provider is.
pub struct GoogleSignIn {
    client_id: String,
    client_secret: GoogleClientSecret,
    authorization: Url,
    token: Url,
    keys: Url,
    redirect_uri: String,
    http: reqwest::Client,
}

impl GoogleSignIn {
    pub fn new(
        credentials: GoogleCredentials,
        endpoints: GoogleEndpoints,
        canonical_origin: &CanonicalOrigin,
    ) -> Result<Self, GoogleSetupError> {
        let parse =
            |endpoint: String| Url::parse(&endpoint).map_err(|source| GoogleSetupError::Endpoint { endpoint, source });
        Ok(Self {
            client_id: credentials.client_id,
            client_secret: credentials.client_secret,
            authorization: parse(endpoints.authorization)?,
            token: parse(endpoints.token)?,
            keys: parse(endpoints.keys)?,
            redirect_uri: format!("{}{CALLBACK_PATH}", canonical_origin.as_str()),
            http: reqwest::Client::builder().timeout(CALL_TIMEOUT).build()?,
        })
    }

    /// Google's consent page for `attempt` (spec rule 3.1.1). With `choose_account`, Google first shows its account
    /// chooser, even when one account is signed in (spec rule 4.8.10.3).
    pub fn authorization_url(&self, attempt: &SignInAttempt, choose_account: bool) -> Url {
        let mut url = self.authorization.clone();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("scope", SCOPES)
            .append_pair("state", attempt.state())
            .append_pair("nonce", attempt.nonce())
            .append_pair("code_challenge", &attempt.code_challenge())
            .append_pair("code_challenge_method", "S256");
        if choose_account {
            url.query_pairs_mut().append_pair("prompt", "select_account");
        }
        url
    }

    /// Exchanges `code` for an ID token and checks it against `attempt` at `now` (spec rule 3.1.2).
    /// Google's keys are fetched on each call: sign-ins are rare, and a rotated key is then never missed.
    #[tracing::instrument(skip_all, fields(otel.kind = "client"))]
    pub async fn identify(
        &self,
        code: &str,
        attempt: &SignInAttempt,
        now: UtcInstant,
    ) -> Result<IdentityClaims, GoogleRefusal> {
        let identified = async {
            let id_token = self.exchange(code, attempt).await?;
            let keys = self.published_keys().await?;
            let expected = Expected {
                client_id: &self.client_id,
                nonce: attempt.nonce(),
                now,
            };
            Ok(id_token::verify(&id_token, &keys, &expected)?)
        };
        identified.await.inspect_err(|error: &GoogleRefusal| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "Google's answer signed nobody in"
            );
        })
    }

    async fn exchange(&self, code: &str, attempt: &SignInAttempt) -> Result<String, GoogleRefusal> {
        #[derive(Deserialize)]
        struct TokenResponse {
            id_token: String,
        }

        let response = self
            .http
            .post(self.token.clone())
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", attempt.code_verifier()),
                ("client_id", &self.client_id),
                ("client_secret", self.client_secret.expose()),
                ("redirect_uri", &self.redirect_uri),
            ])
            .send()
            .await?;
        if !response.status().is_success() {
            /// RFC 6749's error answer. Only the code is kept: the description is free text.
            #[derive(Deserialize)]
            struct OAuthError {
                error: String,
            }
            let status = response.status();
            let error = response.json::<OAuthError>().await.ok().map(|answer| answer.error);
            return Err(GoogleRefusal::CodeRefused { status, error });
        }
        Ok(response.json::<TokenResponse>().await?.id_token)
    }

    async fn published_keys(&self) -> Result<PublishedKeys, GoogleRefusal> {
        let response = self.http.get(self.keys.clone()).send().await?;
        if !response.status().is_success() {
            return Err(GoogleRefusal::KeysUnavailable(response.status()));
        }
        Ok(response.json().await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Telemetry carries no raw URL (backend rules): a failed call is logged without the address it went to.
    #[tokio::test]
    async fn a_failed_call_to_google_is_reported_without_its_url() {
        let unreachable = reqwest::Client::new()
            .get("http://127.0.0.1:1/token?leak=yes")
            .send()
            .await
            .unwrap_err();

        let refusal = GoogleRefusal::from(unreachable);

        let reported = format!(
            "{refusal:?} {}",
            std::error::Error::source(&refusal)
                .map(ToString::to_string)
                .unwrap_or_default()
        );
        assert!(!reported.contains("/token?leak=yes"), "{reported}");
    }
}
