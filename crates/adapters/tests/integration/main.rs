//! Every test of the adapters crate that needs more than one module: the router, the binary as a process,
//! the schema, the session and account use cases, and sign-in with Google against an issuer in the process.
//! One binary, so that its helpers are written once, in `support`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails by panicking, in its helper functions too"
)]

mod account;
#[cfg(feature = "fake-identity")]
mod account_api;
mod admin;
#[cfg(feature = "fake-identity")]
mod admin_api;
mod ballot;
#[cfg(feature = "fake-identity")]
mod ballot_api;
mod current_season;
#[cfg(feature = "fake-identity")]
mod fake_clock;
#[cfg(feature = "fake-identity")]
mod fake_sign_in;
mod game_schema;
mod google_sign_in;
mod http;
mod import_command;
mod openapi_walk;
mod process;
mod rate_limits;
mod request_guards;
mod schema;
mod season_file;
mod season_import;
#[cfg(feature = "fake-identity")]
mod session_api;
mod sessions;
mod support;
mod test_issuer;
