---
paths:
  - "crates/**"
  - "Cargo.toml"
---

# Backend rules (design sections 11 and 13)

## Layers

- Three crates, and dependencies point inward only: `adapters` → `application` → `domain`.
- `domain` holds types and pure functions. It has no IO, async runtime or serialization dependency.
  `scripts/check-architecture.sh` enforces this with an allow-list; adding a dependency to `domain` means editing that list on purpose.
- `application` holds use cases and ports. It depends on no HTTP or SQL crate.
- A port exists only where a test needs a fake, a decision was deferred, or the dependency would otherwise point outward.
  The ports are clock, results source and storage. Clock and storage exist; the results source arrives with its first caller.
  Sign-in has no port (D20): the callback hands the Google adapter's claims to the sign-in use case, and its tests run
  the in-process issuer of `tests/integration/test_issuer.rs`.
- Authorization lives in the use cases, through an actor value. The use case of every operation that needs a session starts at
  `require_named_player` or `require_admin`, which refuse a player without a display name (plan decision D7); only who am I,
  set display name, sign out and delete my account start at `require_player`. The walk in `openapi_walk.rs` checks every operation.
  The HTTP adapter only turns the session cookie into an `Actor`; a request without a live session is `Actor::Anonymous`,
  and the use case refuses it.
  One exception (D23): a mutation takes `SignedInActor` before its body, so a missing session answers 401 before a malformed body answers 400.
  The use case still decides what the actor may do.
- A storage port is one trait per aggregate in `application/src/storage.rs`; `PostgresStorage` implements them all.
  A port method is named for what the store does, such as `add_or_refresh_player`, not for the event that calls it.
- A failure is logged once, where it happens and inside its span: the storage adapter logs a storage failure, so no `From` impl logs.
- The format of an environment variable is read in `config.rs`; `application` takes the values, such as a list of emails.
- A type that holds a secret or a configured list, such as `SessionToken` or `AdminEmails`, writes its own `Debug` that hides the value.
  A type with a player's data, such as `Player` or `Actor`, derives `Debug` for test output and is never passed to a `tracing` macro; a span records `player.id` and nothing else about a player.
- There is no unit-of-work abstraction. Where two aggregates must change together, as removal deletes a player and blocks the account,
  one storage method does both in one transaction, named for what it does: `delete_and_block_player`.
  A sign-in and a removal of the same Google account each take the account's lock first (`lock_account` in
  `postgres/identity.rs`), so a sign-in never adds back a player whose removal is under way.
- Wire types belong to `adapters`. The domain carries no serialization or OpenAPI annotations.
- A season file is read by `season_file.rs` into `Season::new`, which decides what a valid season is; the file's own types are private to that module.
  Every file in `seasons/` is parsed by a test. The fixture season, the real 98th, is `tests/fixtures/98.toml`; it is never put in `seasons/`.
- The season import is a command of the binary, `import_command.rs`, and the use case `application/src/season_import.rs`.
  No route reaches it (spec rule 3.3.5); `scripts/check-architecture.sh` fails if `http/` names it.
  It does not migrate, and refuses a database whose applied migrations are not exactly its build's (`postgres::unmatched_migrations`).
  `SeasonStore::import_season` hands the stored season to the use case's decision inside its transaction, so what is checked is what is written.
- The current season is read by `application/src/season.rs` through `SeasonStore::read_season_with_highest_ceremony`, in one snapshot.
  It shares `read_season` in `postgres/season.rs` with the import, which takes its locks first.
  The HTTP adapter composes a nominee's two lines (spec rule 4.1.12); the domain only knows what a category leads with.
- A player's picks are read and written through `BallotStore`, and only ever the caller's own: no operation takes a player's ID (spec rules 1.2.6 and 1.6.4).
  `write_pick` takes a share lock on the season's row and hands the season to the use case's check inside its transaction,
  so a pick never commits against a lock instant an import has moved (finding 2.4 of the P4.3 review).
- Scores are derived on every read and never stored.

## Errors

- An error type derives `thiserror::Error`, with one `#[error("...")]` message per variant; an error gets no hand-written `Display` or `Error` impl.
- Where an error only wraps another, the conversion is a `#[from]` variant; `map_err` is for adding context the source lacks, such as the variable's name.
- `thiserror` is declared once, under `[workspace.dependencies]`. It is the only run-time dependency of `domain`.
- Code that runs in production does not panic on a failure: clippy denies `unwrap` and `expect` outside tests.
  A failure becomes a typed error, or a value that is right at the limit, such as a saturated count.
  A call that cannot fail by construction keeps its `expect` under `#[expect(clippy::expect_used, reason = "...")]`,
  and the reason names what guarantees it. A test binary's root file, such as `tests/integration/main.rs`, allows both lints in its first lines.

## HTTP

- Handlers stay thin: extract, call a use case, map the result.
- An `/api` mutation must carry the canonical `Origin` and a JSON `Content-Type`; `http/mutation_guard.rs` refuses it otherwise (spec rule 3.2.6).
  It reads its body with `ApiJson<T>` after `SignedInActor`, and takes `EmptyObject` when it has no input.
  It declares 400, 401, 403, 413, 415 and 429; the walk in `tests/integration/openapi_walk.rs` fails if it gets a 401, 403 or 415 left undeclared.
- `http/rate_limit.rs` counts every mutation against its session and its client, and each sign-in against its client, in memory (spec rule 6.5.3).
  The client is the address Cloud Run appends last to `X-Forwarded-For`, an IPv6 address by its /64; an earlier entry is the client's to forge.
  A refused sign-in redirects to the sign-in page, as sign-in's other failures do; a refused mutation is 429.
- Every `/api` answer carries `Cache-Control: no-store`, set once in `http/mod.rs`; a handler sets no cache header.
- A cookie header is read as bytes: another cookie of the host may hold bytes that are not ASCII.
- Every API error is an `ApiError` from `crates/adapters/src/http/error.rs`, with a stable `ErrorCode`. A code is never renamed.
- Only a refusal for want of a session answers 401. `http/ended_session.rs` turns a 401 to a request that carried a session token
  into `session_ended` and clears the cookie (D28); an operation only ever refuses with `not_signed_in`.
- OpenAPI is code-first: each handler carries `#[utoipa::path]` and is registered once in `http/mod.rs`.
  After changing a handler or a wire type, run `just generate`; never edit `openapi.json` by hand.
- Use `/add-api-operation` for a new operation.
- User-facing text, such as an `ApiError` message a page may show, uses American spelling: "canceled", "favorite".
  The rule is about user-facing language only; comments may use British spelling.

## Postgres

- Migrations live in `crates/adapters/migrations`, run at startup, are forward-only, and expand before they contract.
  A migration on `main` is never edited; add a new one.
- The pool holds at most five connections.
- Postgres stores and compares; it decides nothing. The application writes every timestamp from the clock port,
  so no column defaults to `now()`, and it computes every derived value, such as a display name's uniqueness key.
- A constraint has an explicit name, and the test of a refused statement asserts that name.
- A pick and a winner reference their nominee through (category, nominee), so Postgres keeps each to its own category (spec rule 4.1.10).
  The results log is append-only by its use cases. Postgres nulls an entry's author when that player is deleted,
  and deletes a category's or nominee's results with it when a forced import removes one (spec rule 4.1.6).
  A category's result is its entry with the highest ID, not the latest `recorded_at`, which two entries may share.
- Builds are offline: `query!` reads the metadata in `.sqlx`. After changing a query or a migration, run
  `just prepare-sqlx`; `just check-rust` fails on stale metadata.
- Call the sqlx CLI only through `just`, or with `--no-dotenv`: it echoes a line of `.env` it cannot parse.

## Telemetry

- Only `crates/adapters/src/telemetry.rs` names OpenTelemetry types; everything else uses `tracing` macros and the `Telemetry` handle.
- The OpenTelemetry crates are pinned and upgraded together, in one pull request.
- Telemetry carries route templates and player IDs only: no email, name, pick, cookie, token or raw URL.
- A use case gets a span with `#[tracing::instrument(skip_all)]`; a storage function gets one with `otel.kind = "client"`.

## Tests

- A rule is closed only when a test proves its done-condition, read literally (plan decision D22).
  Only the rules D22 names may close on Tommy's observation on the deployed app instead.
  A proof that will come later leaves the rule open, owned by the plan item that brings it.
- A test that pins a spec rule carries its number in its name: `rule_2_4_5_readiness_fails_without_the_database`.
- Package 1 is stricter, because `scripts/check-rule-ledger.sh` counts its rules as tested by name:
  a test is named `rule_1_x_y_` only when it meets that rule's done-condition, and the rule's line leaves
  `scripts/rule-ledger-pending.txt` in the same change.
  A test of a package-1 rule's pure half, closed by a later plan item, gets a plain name and a comment naming the rule.
  Outside package 1, a test may carry the number of a rule it pins only in part;
  its comment then says which part, and names the plan item that closes the rule.
- Rules are tested in `domain` with unit and property tests, without IO.
- Use cases are tested against real Postgres with `#[sqlx::test]`, a fake clock and a fake identity. There is no in-memory storage fake.
- The ID token is checked in `crates/adapters/src/google/id_token.rs` on `ring`, with no OIDC crate (D26).
  A new check gets a callback test in `tests/integration/google_sign_in.rs` that a token failing only that check is refused.
- The fake identity adapter sits behind the compile-time feature `fake-identity`, which the release image is built without; CI probes the built image.
  The same feature brings the end-to-end clock (plan decision D8, `http/fake_clock.rs`): a request's `fake_now` cookie,
  an RFC 3339 instant, is its time. `just dev` and the test image have both.
  `just check-rust` lints and tests with every feature. A test that signs in through the fake route is gated on the feature: its whole module with `#[cfg(feature = "fake-identity")]` on the `mod` line,
  or the one test and its helpers with `#[cfg(feature = "fake-identity")]`. `just check-rust` also lints without the feature, which finds a helper left ungated.
- A use-case test passes its own fake clock; it never sleeps and never reads the machine's time.
- The adapters' integration tests are modules of one binary, `crates/adapters/tests/integration`, and share `support.rs`;
  the fake sign-in helpers are in `fake_sign_in.rs`, gated on the feature.
- The router is tested in-process with `tower::ServiceExt::oneshot`, as in `crates/adapters/tests/integration/http.rs`.
- An operation of spec rule 4.6.1 has an entry in the table of `tests/integration/openapi_walk.rs`, with who may call it.
- Check that a new test can fail: break the code it guards once, and see it go red.
