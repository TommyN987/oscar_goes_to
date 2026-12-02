//! The checks of an ID token (spec rule 3.1.2): an RS256 signature by a key Google publishes,
//! then issuer, audience, expiry and nonce.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use domain::player::IdentityClaims;
use domain::time::UtcInstant;
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde::Deserialize;
use serde::de::DeserializeOwned;

/// The issuer Google writes into its ID tokens, in both forms its documentation allows.
const GOOGLE_ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];

/// Google's key set, as its key endpoint publishes it.
#[derive(Deserialize)]
pub(super) struct PublishedKeys {
    keys: Vec<PublishedKey>,
}

/// One key of the set. Only an RSA key has `n` and `e`; a key of another type is read, and never matches.
#[derive(Deserialize)]
struct PublishedKey {
    kid: String,
    kty: String,
    /// The modulus and the exponent, big-endian, in unpadded base64url.
    n: Option<String>,
    e: Option<String>,
}

/// What the token must say to sign in for this attempt.
pub(super) struct Expected<'a> {
    pub client_id: &'a str,
    pub nonce: &'a str,
    pub now: UtcInstant,
}

/// The check an ID token failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IdTokenRefusal {
    #[error("the ID token is not a well-formed signed token")]
    Malformed,
    #[error("the ID token names an algorithm other than RS256")]
    Algorithm,
    #[error("the ID token names a key Google does not publish")]
    UnknownKey,
    #[error("the ID token's signature does not verify")]
    Signature,
    #[error("the ID token is from another issuer")]
    Issuer,
    #[error("the ID token is for another client")]
    Audience,
    #[error("the ID token has expired")]
    Expired,
    #[error("the ID token carries another nonce")]
    Nonce,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: Option<String>,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: String,
    /// Seconds since the epoch.
    exp: i64,
    nonce: Option<String>,
    sub: String,
    email: String,
    #[serde(default)]
    email_verified: bool,
    name: Option<String>,
}

/// The claims of `id_token`, if it passes every check. The signature is checked before any claim is read.
pub(super) fn verify(
    id_token: &str,
    keys: &PublishedKeys,
    expected: &Expected<'_>,
) -> Result<IdentityClaims, IdTokenRefusal> {
    // A dot inside the header or the payload is no base64url, so decoding refuses it.
    let Some((signing_input, signature)) = id_token.rsplit_once('.') else {
        return Err(IdTokenRefusal::Malformed);
    };
    let Some((header, payload)) = signing_input.split_once('.') else {
        return Err(IdTokenRefusal::Malformed);
    };

    let header: Header = decode_json(header)?;
    if header.alg != "RS256" {
        return Err(IdTokenRefusal::Algorithm);
    }
    let (n, e) = keys
        .keys
        .iter()
        .filter(|key| key.kty == "RSA" && header.kid.as_deref() == Some(key.kid.as_str()))
        .find_map(|key| key.n.as_deref().zip(key.e.as_deref()))
        .ok_or(IdTokenRefusal::UnknownKey)?;
    let public_key = RsaPublicKeyComponents {
        n: decode(n)?,
        e: decode(e)?,
    };
    public_key
        .verify(
            &RSA_PKCS1_2048_8192_SHA256,
            signing_input.as_bytes(),
            &decode(signature)?,
        )
        .map_err(|_| IdTokenRefusal::Signature)?;

    let claims: Claims = decode_json(payload)?;
    if !GOOGLE_ISSUERS.contains(&claims.iss.as_str()) {
        return Err(IdTokenRefusal::Issuer);
    }
    if claims.aud != expected.client_id {
        return Err(IdTokenRefusal::Audience);
    }
    if claims.exp.saturating_mul(1000) <= expected.now.millis_since_epoch() {
        return Err(IdTokenRefusal::Expired);
    }
    if claims.nonce.as_deref() != Some(expected.nonce) {
        return Err(IdTokenRefusal::Nonce);
    }
    Ok(IdentityClaims {
        subject: claims.sub,
        email: claims.email,
        email_verified: claims.email_verified,
        name: claims.name,
    })
}

fn decode(part: &str) -> Result<Vec<u8>, IdTokenRefusal> {
    URL_SAFE_NO_PAD.decode(part).map_err(|_| IdTokenRefusal::Malformed)
}

fn decode_json<T: DeserializeOwned>(part: &str) -> Result<T, IdTokenRefusal> {
    serde_json::from_slice(&decode(part)?).map_err(|_| IdTokenRefusal::Malformed)
}
