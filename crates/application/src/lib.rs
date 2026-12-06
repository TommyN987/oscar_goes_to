//! Use cases and the ports they need: clock and storage so far; the results source arrives with the plan item
//! that first calls it. Sign-in has no port: the HTTP adapter hands the provider's claims to it (plan decision D20).
//!
//! This crate depends on no HTTP or SQL crate (spec rule 2.1.2).

pub mod account;
pub mod actor;
pub mod admin;
pub mod admin_emails;
pub mod ballot;
pub mod clock;
pub mod season;
pub mod season_import;
pub mod session;
pub mod session_token;
pub mod storage;
