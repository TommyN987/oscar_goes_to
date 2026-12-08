# Implementation plan

Status: approved by Tommy on 2026-11-20.
Input: [the specification](spec/README.md), as amended the same day.

The plan orders the work and gives every spec rule one owning item.
It adds no requirement: a rule's text and done-condition live in `docs/spec/`.

## How to read an item

- **Number:** items are cited as "P3.2". The prefix keeps them apart from spec rule numbers.
- **Level:** MUST, SHOULD, MAY or WONT, as in the spec. An item's level equals the level of the rules it owns.
- **Rules:** the spec rules the item owns. A rule has exactly one owner, even when other items touch it.
- **Needs:** items, decisions or actions by Tommy that must come first.
  A review finding that was deferred to the item is cited here by its number; the item settles it, and the review's State column then says so.
- **Done when:** the check that closes the item. Each owned rule's own done-condition still applies.
- **Closed:** a rule is closed only when a test proves its done-condition, read literally (D22).
  A rule an item can prove only in part belongs to the later item that proves the rest.
- **Operations:** the API operations from spec rule 4.6.1 that the item adds.

## What decides the order

1. **Dates outside the repo set the critical path, not code dependencies.**
   The OAuth client, the domain (7 January), nominations (21 January) and the deploy freeze (8 March) are fixed points.
   The plan front-loads everything that needs none of them.
2. **Every merge deploys and migrates production (rule 2.4.6).**
   A half-built slice is live when it merges, and a migration on `main` is permanent.
   The two schemas (P3.1, P4.1) are therefore separate items, and the game schema lands whole.
3. **Production stays Upcoming until 21 January (rule 1.1.5).**
   M1's ballot can only be proven on a fixture season in the test image.
   That puts the end-to-end harness (P3.6) on the M1 critical path.
4. **The test image is the attack surface.**
   Fake sign-in and a controllable clock are bypasses if they ship.
   The release probe (rule 2.3.5) covers every test-only route, not only sign-in.
5. **Package 6 cannot be a slice, but its instruments can.**
   The accessibility scan, viewport matrix, telemetry scan and OpenAPI walk are built once, and each page registers with them.

## Decisions taken with the plan

All were proposed by Claude and accepted by Tommy on 2026-11-20, except D5, D10 and D12, which are Tommy's rulings; D14 was accepted the same day, after P2's first commit, D16 to D18 before P3.1, and D19 to D21 before P3.2.
D22 is Tommy's ruling of 2026-11-21, after the review of P3.2. D23 to D25 were accepted on 2026-12-02, before P3.3, and D26, D27 and the amendment of D20 the same day, before P3.4. D28 was accepted on 2026-12-03, before P3.5.1. D22 was extended to rule 3.1.8 and P3.10's sign-in after a redeploy on 2026-12-04, after the review of P3.10, and to rules 4.1.8 and 4.1.9 on 2026-12-06, before P4.5.

| # | Decision | Recorded in |
|---|---|---|
| D1 | "Get the current season" is public, because the signed-out page shows the seed's numeral and date (4.8.1.1) | Spec rule 4.6.2, amended |
| D2 | A package-1 rule needs a test carrying its number at any layer, not a domain test. The pure rules are tested before M1 code; the rest close with their slices, by M2 | Spec package 1, amended |
| D3 | Rules 1.3.5, 4.3.7, 3.5.4 and 4.8.11.1 are MUST, because MUST rules 3.5.2, 4.5.6 and 4.8.1.3 depend on them | Spec, amended |
| D4 | Rule 5.1 is due on 20 January 2027, and rule 5.6 first runs in December 2026; the rest of package 5 stays at M2 | Spec package 5, amended |
| D5 | Render (rule 2.5.8) is MAY, pursued only if proven necessary | Spec rule 2.5.8, amended |
| D6 | The dress rehearsal (5.4) runs on the test image with a scratch database, because a fake season in production would hide the 99th or be invisible (1.1.4, 2.5.9) | This plan, P10.3 |
| D7 | A signed-in player without a display name may only read who-am-I, set a name, sign out or delete the account, besides the public operations of 4.6.2; any other operation returns its own error code (4.8.2.4) | This plan, P6.1 |
| D8 | The end-to-end clock (6.4.3) is a control under the same compile-time feature as fake identity, covered by the release probe | This plan, P6.5 |
| D9 | P2 holds every pure package-1 rule now, including those first used at M2 | This plan, P2 |
| D10 | A season has nominees in every category or in none; import refuses anything between (Tommy's ruling) | Spec rule 4.1.4, amended |
| D11 | The domain has its own instant type, `UtcInstant`, and no time crate: it only compares instants | This plan, P2 |
| D12 | Leaderboard ties list by display name ignoring case; statistics ties list in seed order | Spec rules 1.4.3 and 4.4.5, amended |
| D13 | `DisplayName` yields the lowercase key that decides uniqueness; Postgres stores and indexes that key and never computes it | This plan, P2.5 and P3.1 |
| D14 | A nominee is a film with an optional credit and an optional title of its own; films are shared by key, and a person is not modeled. The two lines of a row are derived from those parts in the HTTP adapter, because composing them is presentation; the domain only knows what a category leads with | Spec rules 4.1.1, 4.1.2, 4.1.4, 4.1.12 and 1.1.7 |
| D15 | A key is made of lowercase letters, digits and hyphens; the three kinds of key are separate types that refuse anything else | Spec rules 4.1.2 and 4.1.4 |
| D16 | A player's row keeps Google's name as `suggested_name` until a display name is chosen, to prefill the name step | Spec rule 3.5.1, amended |
| D17 | A player may hold one session per device: a sign-in ends only the session the browser presented, and sign-out, deletion and removal end them all | Spec rules 3.2.3 and 3.2.5, amended |
| D18 | Postgres stores and compares, and decides nothing: the application writes every timestamp from the clock port, as it computes the uniqueness key (D13) | This plan, P3.1 |
| D19 | Production configuration is Cloud Run's `K_SERVICE` being set; a fake-identity build refuses to start under it | Spec rule 3.4.2, amended |
| D20 | There is no `IdentityProvider` port. The callback calls the Google adapter and hands its claims to the sign-in use case, as the fake route hands chosen ones; no use case calls Google, and the tests run a real issuer in the process, not a fake. Amended at P3.4, which had been meant to bring the port | This plan, P3.2 and P3.4 |
| D21 | `ADMIN_EMAILS` is optional and unset means no admins; its production secret arrives with P3.10's bootstrap run, before which nobody can hold a session in production | This plan, P3.2 and P3.10 |
| D22 | A rule is closed only when a test proves its done-condition; a partial proof leaves it open at the item that completes it. For rules 1.6.3, 3.3.4 and 3.1.8 at P3.10, and for P3.10's sign-in that survives a redeploy, Tommy's observation on the deployed app counts as the proof; so it does for rule 4.1.8 at T6 and rule 4.1.9 at P10.2 | This plan, "How to read an item"; `.claude/rules/backend.md` |
| D23 | Every mutation takes a JSON body, `{}` when it has no input, and its refusals come in a fixed order: declared length (413), origin (403), content type (415), session (401), body (400 or 413). A session check before the body is an extractor, `SignedInActor`; the use case still decides | This plan, P3.3; `.claude/rules/backend.md` |
| D24 | `CANONICAL_ORIGIN` is a required variable. Production's is the service's primary URL until the domain (P7.1); Cloud Run's second URL can read but not mutate | `justfile`, `docs/deploy.md` |
| D25 | A storage failure answers 500 even when the pool timed out; of the storage failures, only readiness answers 503, because it asks whether this instance should get traffic (finding 6.6 of the P3.2 review) | `http/error.rs` |
| D26 | The adapter checks the ID token itself, on `ring`, and calls Google with `reqwest`; both were already in the binary. `openidconnect` was declined: it brings about 15 crates, among them `rsa` 0.9, whose advisory RUSTSEC-2023-0071 is fixed only in 0.10 | `crates/adapters/src/google.rs`, P3.4 |
| D27 | `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` are set together or not at all. Unset, both sign-in operations answer 503 `sign_in_unavailable`, so P3.4 deploys before the OAuth client exists; P3.10 sets them | `config.rs`, P3.4 |
| D28 | A request that presents a session token the server no longer knows is refused with 401 `session_ended`, and the response clears the cookie; a request without one gets `not_signed_in`. The sign-in page tells the two apart (4.8.10.4) | `http/ended_session.rs`, P3.5.1 |

## Open decisions

| # | Question | Decided in |
|---|---|---|
| O1 | How the production import runs without a deploy and without the database URL leaving the secret store (4.1.8, 4.1.9). Decided on 2026-12-06: a Cloud Run job (P4.5's note) | P4.5 |
| O2 | Which date the sign-in panel shows (4.7.4, 4.8.1.1): the lock instant is 15 March for a viewer on CET, and the ceremony is known as 14 March. Decided on 2026-12-05: the ceremony's date in Eastern time (P4.4's note) | P4.4 |

## Work breakdown

### P1 Foundation gaps

No dependency; parallel with P2.

| # | Level | Item | Rules | Needs | Done when |
|---|---|---|---|---|---|
| P1.1 | MUST | Settings and records sweep | 2.1.4, 2.1.5, 2.5.4, 2.5.6 | Tommy: GitHub and billing settings | A test fails when `config.rs` reads a variable `.env.example` omits; `docs/deploy.md` records a rejected direct push, a rejected token commit, Neon's region and the alert's test notification, each dated |
| P1.2 | MUST | Response hardening: content security policy, `frame-ancestors`, HSTS, `nosniff`, body cap | 6.5.2 | The policy for a static SPA checked against current documentation | A header test passes, and an oversize body returns 413 |
| P1.3 | MUST | Trace ID on exported logs | 2.7.3 | none | A log record at the fake collector carries its trace ID |
| P1.4 | MUST | Lint guards and the dialog scrim token | 4.7.1, 6.5.4 | none | A color literal outside `layout.css` fails `just check`, and so does an `{@html}` |
| P1.5 | SHOULD | Supply chain and `CLAUDE.md` wording | 2.3.7, 2.1.8 | none | A dependency with a known advisory fails CI, and the update bot opens a pull request |

P3.6.1 owns 6.5.1: P1.2 tests its headers, and P3.6.1's journeys prove the rest, that no page breaks the policy. The display-name half of 6.5.2 closes in P2.5.
P1.2 caps a body by its declared length only; P3.3 caps a body that declares none, with sign-out, the first operation that reads one (D23).

### P2 Domain core

Pure Rust in `crates/domain`; no dependency.

| # | Level | Item | Rules | Done when |
|---|---|---|---|---|
| P2.1 | MUST | Rule ledger script | 6.6.1 | An untested package-1 MUST rule fails `just check` unless it is on a pending list; a listed rule that has a test also fails; the list is empty at M2 |
| P2.2 | MUST | Season, film, category, nominee, phase | 1.1.2, 1.1.3, 1.1.5 | One test fixes the phase for every combination of inputs |
| P2.3 | MUST | Pick validity and editability at an instant | 1.2.2, 1.2.3, 1.2.4, 1.2.5 | 1 ms before lock is editable; at lock the outcome is "locked" |
| P2.4 | MUST | Winner sets, scoring, ranks, statistics | 1.3.2, 1.3.3, 1.4.1, 1.4.3, 1.4.4, 1.5.1, 6.6.2 | Property tests run in `just check`, and a tie yields 1, 1, 3 |
| P2.5 | MUST | Verified email and display-name shape | 1.6.1 | An unverified claim is refused; names of 0 or 41 characters, or with a control character, are refused |
| P2.6 | MUST | Seed diff as a pure function | none; supports P4.3 | Two fixture seasons yield the expected add, change and remove lists, with forced removals flagged |

- Instants are `UtcInstant`, the domain's own type (D11).
- Rule 1.1.1 moved from P2.2 to P4.2 while P2 was built, with Tommy's approval: its done-condition names the 99th seed, which P4.2 writes.
  The domain test of its pure half carries no rule number, so the ledger keeps the rule pending.

### P3 Identity

Needs P2.5 and P1.2.

| # | Level | Item | Rules | Needs | Done when |
|---|---|---|---|---|---|
| P3.1 | MUST | Identity schema, the first migration | 3.5.1, 2.4.6, 2.3.1 | none | The personal columns equal the rule's list; the migration applies exactly once; stale sqlx metadata fails CI |
| P3.2 | MUST | Sessions on the fake identity adapter. Operations: who am I, sign out | 3.2.1–3.2.4, 3.4.1, 3.4.2, 2.2.3, 2.3.5 | P3.1 | A session is valid on day 89 and refused on day 91; the release image returns 404 on the fake route; at a fake collector, one request's HTTP, use-case and SQL spans nest in one trace |
| P3.3 | MUST | Request guards and the OpenAPI walk | 3.2.6, 3.3.2, 4.6.2, 6.4.1 | P3.2; [review of P3.2](reviews/p3.2-sessions.md): 6.1, 6.2, 6.6, 6.8 | One test walks `openapi.json`: 401 without a cookie, every mutation refuses a form post and a foreign-origin post, every error references the shared shape, and no operation falls outside the 4.6.1 list |
| P3.4 | MUST | Google adapter. Operations: start sign-in, sign-in callback | 3.1.1, 3.1.2, 3.1.4, 3.1.7, 2.3.6 | P3.2; Google's discovery document (D26); [review of P3.2](reviews/p3.2-sessions.md): 2.4, 6.3, 6.4 | Five token tests, a wrong `state` and three failure paths are refused against an in-process issuer; the release image redirects to Google |
| P3.5.1 | MUST | Sign-in page, failure messages, self-hosted fonts | 3.1.6, 4.8.1.2–4.8.1.4, 4.8.10.2, 4.7.2 | P3.4; [review of P3.2](reviews/p3.2-sessions.md): 6.7, 7.1; [review of P3.4](reviews/p3.4-google-adapter.md): 2.7 | The form panel's contents, each sign-in message, the pressed button and the self-hosted fonts pass their component tests; a refused callback keeps the page to return to |
| P3.5.2 | MUST | Name step. Operation: set display name | 3.1.3, 1.6.2, 4.5.2, 4.8.2.3 | P3.5.1; [review of P3.2](reviews/p3.2-sessions.md): 7.1 | A duplicate differing only in case is refused with "That name is taken. Try another.", the field keeps the typed value, and a nameless player is sent to the name step |
| P3.6.1 | MUST | End-to-end harness, page registry and journeys | 6.2.1, 6.2.2, 4.7.5, 4.5.1, 6.4.4, 4.8.10.4, 4.8.2.5, 4.8.2.1, 6.5.1 | P3.5.1, P3.5.2; [review of P3.2](reviews/p3.2-sessions.md): 6.9; [review of P3.5.2](reviews/p3.5.2-name-step.md): 1.3 | In CI the journeys pass in Chromium, Firefox and WebKit at 360, 768 and 1280: sign-in returns to the page first visited; a first sign-in reads the name step, and a taken name shows beside the field; "Not you? Sign out" ends on sign-in; a session ended elsewhere shows "You've been signed out. Sign in to pick up where you left off." and ends where it began. Every registered page but sign-in and the privacy note sends a signed-out visit to sign-in, every page has no serious or critical scan issue, no contrast failure, no horizontal scroll and no policy violation |
| P3.6.2 | MUST | Telemetry of the end-to-end run | 2.7.6, 6.5.6, 2.7.2 | P3.6.1 | The spans the run exports hold no email, cookie name, session token or authorization code; one request's trace, read back from the local Grafana, nests HTTP, use-case and SQL spans |
| P3.7 | MUST | Settings and deletion. Operation: delete my account | 1.6.6, 4.5.7, 4.8.9.1–4.8.9.4 | P3.5.2 | After deletion no row references the player, and the old cookie is refused |
| P3.8 | MUST | Admin players. Operations: list players, remove a player | 4.8.8.1–4.8.8.3, 3.1.5, 4.8.10.3, 3.2.5, 3.3.3 | P3.3, P3.7; [review of P3.2](reviews/p3.2-sessions.md): 6.4 | A removed player's next sign-in ends on the refusal page and their old cookie is refused, the admin's own row has no Remove action, and the walk with a player's session gets 403 from every admin operation |
| P3.9 | SHOULD | Session purge, rate limits, blocked list, Google button branding. Operation: list blocked accounts | 3.2.7, 6.5.3, 4.8.8.4, 4.8.1.5 | P3.8; [review of P3.2](reviews/p3.2-sessions.md): 6.5 | Each rule's own done-condition |
| P3.10 | MUST | Google sign-in on the deployed app | 3.1.8, 3.4.3, 1.6.3, 3.3.4 | Tommy: OAuth client, consent screen, a bootstrap run that also stores `ADMIN_EMAILS` (D21); [review of P3.4](reviews/p3.4-google-adapter.md): 2.9; [review of P3.5.1](reviews/p3.5.1-sign-in-page.md): 1.3, 2.9; [review of P3.6.2](reviews/p3.6.2-end-to-end-telemetry.md): 1.1, 2.2, Q1 | An account on no test list signs in and stays signed in after a redeploy; Tommy observes that an address in `ADMIN_EMAILS` is an admin on the deployed app, and that a redeploy without it is not (D22); the workflow deploys the release job's digest, never a tag |
| P3.11 | MUST | Privacy note | 4.8.11.1 | none; P3.5.1 links to it: `/privacy` sits outside the `(player)` route group, so a signed-out visitor can read it, and the sign-in page's link then takes `resolve()` | Its three claims match rules 3.5.1, 1.2.6 and 4.8.9.4 |

- Rule 3.3.1 moved from P3.2 to P8.1 before P3.2 was built, with Tommy's approval: its done-condition names the record-result use case.
  P3.2 builds the actor type, and its sign-out refuses an anonymous actor with no HTTP involved.
  Sign-in and authenticate take no actor, because they establish it. The rule is package 3's, yet closes with P8.1 at M2.
- Four rules left P3.2 after its review, under D22; [the review](reviews/p3.2-sessions.md) has the findings.
  - **1.6.3 and 3.3.4** went to P3.10: their done-conditions name the deploy, and no deploy carries `ADMIN_EMAILS` before it (D21).
    Tommy made the observation on 2026-12-04, so P3.2's two-configuration test is named `rule_1_6_3_…` and the ledger line is gone.
  - **3.2.5** went to P3.8: P3.2 proves sign-out, P3.7 deletion and P3.8 removal, so P3.8 needs P3.7.
  - **2.7.2** went to P3.6, now P3.6.2: P3.2's test reads a fake collector, and the rule says "in Grafana".
- Two rules left P3.3 under D22 before it was built:
  - **3.3.3** went to P3.8, the first item with an admin operation, which P8.1 now needs; until then a 403 walk would pass on nothing.
    P3.3's walk fails on the first admin operation in `openapi.json`, so P3.8 cannot add one without the walk.
  - **4.6.1** went to P10.4: P3.3 proves "no others", and "exactly these" needs every listed operation: 17, plus list blocked accounts if 4.8.8.4 is built and unblock if 4.8.8.5 is.
- Two rules left P3.4 under D22 before it was built:
  - **3.1.5** went to P3.8: no account is blocked before removal exists, and P3.8's done-condition already ends a removed player's sign-in on the refusal page.
    Rule 4.8.10.3, the refusal page's screen, is "covered by 3.1.5", so it left P3.5.1 for P3.8 with it.
  - **3.1.6** went to P3.5.1, which renders the failure messages (4.8.10.2). P3.4 proves the three redirects that carry each reason in `failure`.
- Four rules left P3.5.1 under D22 before it was built:
  - **4.8.1.1** went to P4.4, with O2: "seeding the 99th" needs the seed and the current-season operation. Until then the dark panel has no season, numeral or date.
  - **4.5.1, 6.4.4 and 4.8.10.4** went to P3.6: each is proven by a visit, and pages are tested by Playwright against the real container, without API mocks (`.claude/rules/frontend.md`).
    P3.5.1 builds them; unit tests pin the sign-in page's address and query, and component tests its messages.
- Three rules and D7 left P3.5.2 under D22 before it was built, with Tommy's approval on 2026-12-03:
  - **4.8.2.2 and 4.8.2.4** went to P6.3: each is proven by the ballot. Until then a valid name goes to `/`, and the guard's redirect to the name step has a unit test.
  - **4.8.2.5** went to P3.6: its sign-out ends on sign-in, a journey. P3.5.2 builds the line, and a component test reports the press.
  - **D7** went to P6.1, the first operation it refuses: an error code no operation returns would enter the contract unused.
- **4.8.2.1** left P3.5.2 at its review, with Tommy's approval on 2026-12-03: "renders on first sign-in" is proven by a visit, so it went to P3.6.
  P3.5.2 has a component test of the text and a unit test of the guard; nothing in it tests that `/name` renders the screen.
- P3.6 was split before it was built, with Tommy's approval on 2026-12-03: P3.6.1 is the browser harness and its journeys, P3.6.2 the telemetry of its run.
  Three of its rules moved under D22:
  - **2.3.4** went to P6.3: its done-condition is a sign-in-and-pick journey, and picks arrive there. P3.6.1 builds the test image it names.
  - **6.3.1** went to P6.3: its subject is the category groups and their toggles. P3.6.1 builds the scan, which alone proves neither a toggle's pressed state nor its name.
  - **4.7.3** went to P7.3: screenshots matching the frames need Tommy's frames (T3) of every M1 page, and a visual comparison no test here makes.
- **3.5.2** left P3.7 for P8.1 under D22 before it was built, with Tommy's approval on 2026-12-04: "the log entries remain" needs the results log, which P8.1 writes.
  P3.7 builds the confirmation and the erasure. Its test of 1.6.6 counts the deleted player's rows under every foreign key to `players` that the catalog lists,
  so picks (P4.1) and the results log join it as they arrive. It also requires every such key to delete or null the row,
  so a new key that does neither fails it even where the test gives the player no row under it.
- Settings' Save says "Saved." in a polite status once the name is the player's, so the save is announced; Tommy chose this on 2026-12-04.
- P3.11 comes before P3.10, with Tommy's approval on 2026-12-04: the consent screen that P3.10 publishes links to `/privacy`.
- **1.6.7** and **3.5.3** left P3.8 for P9.1 under D22 before it was built, with Tommy's approval on 2026-12-04:
  both are done when a removed player vanishes from the leaderboard, which P9.1 builds. P3.8 proves the removal, the block and the refused sign-in.
- **4.8.8.2** closed at P3.8 on rule 1.6.7's requirement, removal and block, with Tommy's ruling on 2026-12-05 ([review of P3.8](reviews/p3.8-admin-players.md), Q1);
  its "applies rule 1.6.7" does not wait for the leaderboard half, which P9.1 proves.
- P3.9's choices, with Tommy's approval on 2026-12-05:
  - ended sessions are purged on each sign-in, so no scheduler is needed;
  - a request records its session's use only once the recorded one is an hour old (finding 6.5 of the [review of P3.2](reviews/p3.2-sessions.md)),
    so a session may end up to an hour before 90 days after its last request; 3.2.4's day-89 and day-91 test still holds;
  - sign-in allows a client a burst of 60 requests, start and callback each counting, so 30 sign-ins, then one request every 10 s;
    writes allow a session a burst of 30, then two a second, and a client a burst of 300, then 30 a second.
    The client is the last `X-Forwarded-For` entry, an IPv6 address counting as its /64. A refused write is 429 `too_many_requests`;
  - **6.5.3**'s done-condition was amended on 2026-12-05 ([review of P3.9](reviews/p3.9-identity-close.md), Q2):
    sign-in is a page the browser navigates to, so a refused sign-in ends on `/sign-in?failure=too_many_requests` instead of a bare 429.
    Sign-in fetched as anything but a page, such as another site's image, is refused uncounted (Q3);
  - **4.7.2** keeps two families for the app's own text: Google Sans, self-hosted under the OFL, sets only the Google button,
    whose guidelines (rule 4.8.1.5) name it;
  - the blocked page's "Use a different Google account" stays a plain button.
- **1.2.1** left P4.1 for P6.1 under D22 before it was built, with Tommy's approval on 2026-12-05:
  "a second write replaces the first" needs the set-pick operation P6.1 builds. P4.1 proves that Postgres rejects a second pick (4.1.10).
- P4.1's choices, with Tommy's approval on 2026-12-05:
  - results are a log of whole results: each entry holds a category's winners, none when cleared, and the latest entry is the result;
  - a pick is one row, with its kind; clearing a pick deletes its row;
  - `seasons.nominations_on` lands with the schema, for P5.3 (rule 4.1.11) to show.
- **4.1.4** and **4.1.7** left P4.2 for P4.3 under D22 before it was built, with Tommy's approval on 2026-12-05:
  "exits non-zero" and "that season imports" need the import command. P4.2 proves the named errors and the 99th reading as Upcoming.
- P4.2's choices, with Tommy's approval on 2026-12-05:
  - category names are the Academy's own, as the 98th's page on oscars.org writes them: "Actor in a Leading Role", "Music (Original Song)";
  - Directing and the four acting categories lead with who is credited; the other 19 lead with the film;
  - the fixture season is the real 98th, from its oscars.org page and the Wikipedia article (revision 1387984708), which agree.
    Titles and names keep their own spelling ("One Battle After Another", "Ludwig Göransson"), which the Academy's page flattens.
    It lives with the tests, not in `seasons/`, so it is never a production season.
    A nominee carries a credit in acting, directing, the screenplays, score, song (its writers) and international feature (its country);
    elsewhere the names are left out, as rule 4.1.1's notes say for the crafts.
- P4.2 adds a folder check to `scripts/check-architecture.sh`: `frontend/`, `seasons/` and `docs/` at the root, the folders rule 2.1.1 names.
- P6.5's choices, with Tommy's approval on 2026-12-07:
  - D8's clock is a `fake_now` cookie, an RFC 3339 instant, which a build with `fake-identity` reads for each request
    as that request's time; without it the request reads the system time. Each browser context carries its own,
    so the parallel suite is undisturbed. The release image is built without the feature, which the probe of the fake
    sign-in route shows; a direct probe of the clock would need a stored season, which the probe's database lacks
    (review of P6.5);
  - a save refused as locked takes the player to the sealed "Your ballot" at `/`, with the season read again,
    and a Notice there: "Picks locked at {lock time}. Your last change came after the lock, so it wasn't saved."
    It rides in SvelteKit's page state, so a reload drops it;
  - the sealed view, in Locked and, until P8.3, Complete: the prototype's sealed head and its "Picks locked" banner
    reading "READ ONLY"; the tabs "Saved picks" and "No prediction"; each row the category and "Your prediction",
    with "Should win: X" under it. "Winner" and "Result" arrive with rule 4.2.16 at P8.3;
  - its numeral keeps "N / 24 categories" and "N predictions saved · M favorites" until results bring points;
    with no prediction it reads "No predictions saved", not the open view's "No predictions yet" (review of P6.5);
  - the prototype's side panel, which links the Leaderboard, waits for P9.1;
  - its empty tabs read "You saved no predictions before picks locked." and "Every category has a prediction.";
  - the tabs are one component, which both views of "Your ballot" fill with their own rows.
- P6.4's choices, with Tommy's approval on 2026-12-07:
  - while Open, home is "Your ballot"; Locked and Complete keep the API status until P6.5 brings the sealed view,
    as "Your ballot" has Edit links, which rule 4.2.15 forbids from the lock on;
  - its two tabs are the WAI-ARIA tabs pattern, with arrow keys; the open tab is the page's state, not the URL's,
    and "Your picks" opens first;
  - on a phone each row stacks its cells, each with its column's label, as the prototype draws it,
    so the Edit link stays in view;
  - on a complete ballot the guidance panel loses "N categories to go" with its button (rule 4.2.12),
    and keeps its opening paragraph and "No final submission needed. Every pick saves automatically.";
  - "How it works" is one component beside home, on the empty ballot (rule 4.2.13) and on the Upcoming notice,
    as the prototype draws it there;
  - the summary reads "No predictions yet" whenever no category has a will-win pick; a ballot with favorites only
    shows the tabs, as only a ballot without any pick is empty (rule 4.2.13);
  - a tab without rows reads "No predictions yet. A category joins this tab once you pick who will win."
    or "Every category has a prediction." (review of P6.4);
  - the server's clock, which the lock notice counts down from, moves to `lib/ui` as the ballot's pages and home both use it;
    each new reading of the season sets it again (review of P6.4).
- P6.3's choices, with Tommy's approval on 2026-12-07:
  - the end-to-end run meets the 99th in three phases, each through the image's own import: Upcoming from `seasons/99.toml`,
    Open with the 98th fixture's nominees and a lock 30 days on, Locked with a lock a day back (`scripts/e2e.sh`).
    A test tagged `@upcoming` or `@locked` runs only in that phase, an untagged one while Open; telemetry runs after Locked.
    This settles how the ballot tests get an open season (Q2 of the P4.4 review);
  - `GET /api/season` answers `server_time`, the clock its phase was judged at; the page counts down to the lock from it,
    moved on by the browser's elapsed time (4.2.8);
  - `/picks` opens the first category, `/picks/{category}` shows one, and an unknown key is not found;
    every phase but Open sends the ballot's pages home until P6.5 brings the sealed view;
  - the picks layout holds the one `BallotEditor`, handed to each category page through Svelte context,
    so a save in flight outlives a move between categories;
  - a valid name opens `/picks` (4.8.2.2);
  - a toggle is named "Will win: {headline}", and adds ", {second line}" only where two nominees of its category share the headline;
  - the first category has no Previous; Next on the last opens "Your ballot";
  - moving from one category to another puts the focus on the new one's heading, so a keyboard user reaches its toggles
    at once; arriving from elsewhere keeps SvelteKit's reset to the top (asked when the keyboard journey crawled through
    the 24 links of the category list at desktop width);
  - the Dark banner moves to `lib/ui/DarkBanner.svelte`, as the Upcoming notice and the ballot both draw it;
    its figure restates the sentence, so a screen reader skips it, the countdown included;
  - a player who leaves the ballot's pages with a save in flight waits for it: all saved, the move goes on;
    a failure keeps them on the category, where it shows (6.4.2; finding M1 of the review);
  - the eyebrow gives the ceremony's day in Eastern time, "March 14, 2027", as the sign-in panel does (O2);
    the lock notice gives the lock in the viewer's zone (6.1.2).
  - the privacy scan of the run's telemetry (2.7.6, 6.5.6) reads every trace in full but the SPA's own file requests,
    tens of thousands of one shape with no handler, of which it reads 1,000 from across the run (Q10 of the P6.3 review).
- P6.2's choices, with Tommy's approval on 2026-12-07:
  - `BallotEditor` in `routes/(player)/(named)/picks/ballot-editor.svelte.ts` is the one rune module; P6.3's page owns it.
    It takes `choose(category, kind, nominee | null)`; when a press clears a pick is P6.3's (4.2.4);
  - the editor is handed `save`, `setPick` in the app, so its tests pass a stand-in that holds, reorders and fails writes;
    `.claude/rules/frontend.md` names it as the second stand-in beside the load-error test;
  - a failure outranks a save in flight in the one status; retry resends the latest press of every failed pick,
    and a new press of a failed pick replaces its failure;
  - until P6.5, a lock refusal is a failure like any other; signed-out reverts and goes to the page through `onSignedOut`;
  - the failure reads the prototype's "Couldn’t save your pick." with "Try again", not the server's message;
  - 4.2.5, 4.2.6, 1.2.8 and 6.4.2 close here: the revert is proven on `pickOf`, which P6.3's toggles render,
    and the server of 4.2.6 is the stand-in, as the container cannot be slowed on demand.
- P6.1's choices, with Tommy's approval on 2026-12-06:
  - `GET /api/ballot` answers the current season's ceremony and the caller's picks by key;
    `PUT /api/ballot/{category}/{kind}` sets a pick with `{"nominee": "<key>"}` or clears it with `null`, and refuses a body without `nominee`;
  - the five outcomes of 4.2.18 are 204, 409 `locked`, 409 `not_open`, 422 `invalid_pick` and 401 `not_signed_in`;
    both operations answer 404 `no_season` before any season is stored;
  - rules 1.2.6 and 1.6.4 are amended (`spec/README.md`): no ballot operation takes a player's ID, and each answers with the caller's own picks;
  - D7 holds in every operation that needs a session, except who am I, set display name, sign out and delete my account,
    the admin's included: 403 `display_name_required`; a player who is not the admin learns `admin_only` first;
  - a pick write takes a share lock on the season's row and decides inside its transaction, as the import does (finding 2.4 of the P4.3 review);
  - the frontend's `readMyBallot` and `setPick` come with the operations, as `/add-api-operation` adds them; P6.2 and P6.3 are their first callers;
  - the Upcoming notice's banner reads "Nominations: Thursday, January 21, 2027." (finding 2.6 of the P5.3 review).
- P5.3's choices, with Tommy's approval on 2026-12-06:
  - the nominations date is a calendar date, `nominations_on = 2027-01-21` in the season file, a `CalendarDate` in the domain,
    counted in days as `UtcInstant` counts milliseconds, so the domain still needs no calendar; it is only shown;
  - an import reports a new date with the old one, and a new season's report gives it beside the lock;
  - the 98th fixture carries none, as its date is not checked against a source;
  - the notice's banner gives the date before the lock line, and its figure becomes that day; the category list follows it;
  - rules 6.1.2 and 4.8.1.1 are amended (`spec/README.md`), settling findings 1.1 and 1.2 of the P5.2 review.
- P5.2's choices, with Tommy's approval on 2026-12-06:
  - an instant names its zone in full, in the viewer's zone: "Monday, March 15, 2027 at 12:00 AM Central European Standard Time";
    US English would abbreviate only American zones. The sign-in panel keeps the ceremony's Eastern time (O2);
  - the root layout reports a season it could not read as `seasonFailed`, and a page that needs the season, home first,
    shows the error page (finding 2.3 of the P5.1 review);
  - the season label stays hidden below 1024 px, as in the 390 frame (finding 1.1 of the P5.1 review);
  - while Upcoming, home is the notice; the Dark banner's figure is the lock's local day until P5.3 brings the nominations date.
    Outside Upcoming, home keeps the API status until P6.4.
- P5.1's choices, with Tommy's approval on 2026-12-06:
  - the navigation links only pages that exist: "Your ballot", at `/`, from Open on. Each later page adds its own link,
    "Make your picks" at P6.3, "Leaderboard" and "Statistics" at P9.1 and P9.2; **4.5.3** moves to P6.3 under D22,
    where its done-condition, a locked season without the "Make your picks" link, can fail;
  - rule 4.8.3.4's done-condition names the season label beside the wordmark and the name menu (`spec/README.md`);
    the label shows from 1024 px wide, as the 390 frame leaves it out (the prototype hides it below 900 px);
  - every page but the two-panel ones renders in the shell, from the root layout, the error page included;
    the two-panel pages keep their frame, whose closing line carries the independence notice and the privacy-note link,
    so sign-in's link moved there from under the button (rule 4.8.1.3 still finds all three under it);
  - the name menu is the pattern "Name menu", drawn on the prototype's design-system board since 2026-11-19;
  - the root layout reads the session and the season at each navigation and never throws, so a failure shows the error page
    inside the shell; a visitor signed out or without a name sees no game link and no name menu;
  - rule 4.8.10.5's test answers `/api/session` with 500 through `page.route`, the one stand-in for the API in the end-to-end suite.
- P4.5's choices, with Tommy's approval on 2026-12-06:
  - O1: the production import is the Cloud Run job `gold-ballot-import`, which reads the database URL from Secret Manager,
    on the release image built from `main` by the workflow `import.yml`, which carries `seasons/`;
  - one run: the dry run, then the apply behind the environment `production-import`, whose reviewer is Tommy;
  - the import refuses a database whose applied migrations are not exactly its build's: the job may run before a deploy has migrated
    the database, or after one did while the apply awaited approval;
  - rule 4.1.8 closes at T6, when the 99th nominees reach production on 21 January, and 4.1.9 at P10.2, with a freeze-week
    rehearsal: a lock moved one minute later is merged and imported, then moved back and imported; both on Tommy's observation (D22).
- P4.4's choices, with Tommy's approval on 2026-12-05:
  - O2: the sign-in panel shows the ceremony's date as the Academy announces it, in Eastern time ("Sunday, March 14, 2027 / 7 PM ET"),
    formatted from the lock instant in `America/New_York`; the lock warnings of P5.2 keep the viewer's local time;
  - the e2e run imports `seasons/99.toml` into its database, through the image's binary; P6.3 decides how its ballot tests get an open season;
  - the phase reads the results log now, so a season with every category's latest entry naming a winner is Complete before P8.1.
  - the sign-in page and the name step show their panel without a season when it cannot be read, so sign-in still shows its messages
    while the server fails.
- P4.3's choices, with Tommy's approval on 2026-12-05:
  - `gold-ballot import <file>` is a dry run; `--apply` writes, and `--force` (only with `--apply`) deletes what removals in use delete;
  - a removal is in use when any pick names the nominee, or any result entry, past or latest, names it a winner;
    a category is in use when it has any result entry. The report counts picks, wins and result entries;
  - the import refuses a file not named for its ceremony, as `98.toml` for the 98th.
- P4.3's import runs in one transaction that reads the stored season, decides, and writes or rolls back:
  a dry run reports exactly what an apply would write, a pick added meanwhile waits for the import's lock,
  and imports of one ceremony take turns. An apply that changes nothing writes nothing.
  The import neither migrates nor starts telemetry; `just import` migrates the local database first.
- P3.8's removal deletes the player and blocks the account in one storage method, in one transaction, with Tommy's approval on 2026-12-04.
- P3.8's "Use a different Google account" starts sign-in with Google's account chooser; a signed-in non-admin who opens the admin page goes home.
  Both with Tommy's approval on 2026-12-04.
- **3.1.8** closes at P3.10 on its done-condition, an account on no test list signing in, with Tommy's approval on 2026-12-04.
  The name "The Gold Ballot" is set in the consent screen's branding, but Google shows users the domain until brand verification,
  which needs a domain Tommy owns. With P7.1's domain, verifying the brand is Tommy's choice; no rule asks for it.
- **3.5.4** left P3.11 for P5.1 under D22, with Tommy's approval on 2026-12-04: its done-condition is the footer's link on every page, and P5.1 builds the footer.
  P3.11 builds the page, and its claims close 4.8.11.1. Where the footer comes from was settled with P5.1's choices.
- Rule 4.5.1's done-condition leaves out sign-in and the privacy note, an amendment Tommy accepted on 2026-12-04 (`spec/README.md`).
- The harness serves the app over HTTPS through a Caddy edge: WebKit keeps no `Secure` cookie from `http://localhost`, and both cookies are `__Host-` (finding 6.9 of the P3.2 review).
  Playwright runs in its own container, so no browser is installed on a developer's machine.
- `just check` leaves out the image checks, which take minutes; `just ci` runs `check`, `smoke-image` and `e2e`, every check CI runs (spec rule 2.2.4). Tommy chose this on 2026-12-03.
- No item builds an `IdentityProvider` trait (D20, amended at P3.4).
- The sign-in callback changes state on a GET, because Google's redirect is one (rule 3.1.1); rule 3.2.6's checks cover only methods that are not safe.
  Its own guard is the `state` it must match in the `__Host-sign-in` cookie, which no other site can set, so a forged callback signs nobody in.
- P3.4 does not need Tommy's OAuth client: its tests run against an in-process issuer, and without the client sign-in answers 503 (D27). Only P3.10 waits for the client.
- P3.1 stores `DisplayName::uniqueness_key` in its own column under a unique index; Postgres never lowercases a name itself (D13).
- Rule 1.6.5 moved from P3.1 to P4.4 while P3.1 was built, with Tommy's approval: its done-condition needs a sign-in and two seasons,
  and P4.4 is the first item that has both.
  P3.1's column test keeps every season out of the identity tables.
- The first checked query is in P3.1's schema test, so that stale sqlx metadata can fail; P3.2 brings the first one in the binary,
  and with it `.sqlx` enters the image build.
- Since P3.10, the release job hands the deploy job the digest its push produced, and `just deploy` refuses anything else; `just check-deploy` tests both.
  Rule 3.4.3's done-condition was amended to match on 2026-12-04 (review of P3.10, Q1), so it closes with P3.10's first pull request.

### P4 Season data

Needs P3.1, P2.2 and P2.6.

| # | Level | Item | Rules | Needs | Done when |
|---|---|---|---|---|---|
| P4.1 | MUST | Game schema: seasons, films, categories, nominees, picks, result entries | 4.1.10, 1.4.2 | P3.1 | Direct SQL inserts breaking 1.2.1 or 1.2.2 are rejected, and no column stores a score |
| P4.2 | MUST | Seed format, `seasons/99.toml` without nominees, a fixture season | 4.1.1, 2.1.1, 1.1.1 | P2.2 | The 99th parses with 24 categories, and a malformed file fails naming the line |
| P4.3 | MUST | Import command: dry run, apply, force | 4.1.2, 4.1.3, 4.1.5, 4.1.6, 1.1.6, 1.1.7, 1.1.8, 3.3.5, 4.1.4, 4.1.7 | P4.1, P4.2, P2.6; [review of P4.1](reviews/p4.1-game-schema.md): 2.3 | A failed import changes nothing; a corrected title or credit keeps its picks; a removal with picks fails without the force flag; each violation of 4.1.4 exits non-zero with a named error; the 99th, without nominees, imports and is Upcoming |
| P4.4 | MUST | Operation: get the current season | 1.1.4, 4.1.12, 1.6.5, 4.8.1.1 | P4.1, P3.2, P3.5.1, O2 | With two seasons seeded, the higher is returned with its derived phase, and a test fixes the two lines of each kind of row; seeding the 99th shows "99" and the 2027 date on the sign-in page |
| P4.5 | MUST | Production import workflow | none: it builds what 4.1.8 and 4.1.9 need, which close at T6 and P10.2 | P4.3, O1; Tommy runs the bootstrap script | The 99th reaches production by dry run then apply, with no new service revision |

### P5 App shell

Needs P3.5.2 and P4.4. P5.1 also needs [the review of P3.11](reviews/p3.11-privacy-note.md): 1.1, 2.3.
P5.2 also needs [the review of P5.1](reviews/p5.1-app-shell.md): 2.3, a season that cannot be read told apart from no season.
P5.3 also needs [the review of P4.2](reviews/p4.2-seed-format.md): 2.5, the season file's `nominations_on`, which the file refuses until P5.3 adds it.

| # | Level | Item | Rules | Done when |
|---|---|---|---|---|
| P5.1 | MUST | Shell: phase navigation, name menu, footer, not-found, load error | 4.5.4, 4.5.6, 4.5.8, 4.7.4, 4.8.10.1, 4.8.10.5, 4.8.3.4, 3.5.4 | `/nope` renders inside the shell; a player sees no Admin entry; seeding changes the nav label; every registered page's footer links to `/privacy` |
| P5.2 | MUST | Upcoming notice and instant formatting | 4.2.14, 4.8.3.1, 4.8.3.2, 6.1.2 | Two browser time zones show two local times for one lock |
| P5.3 | SHOULD | Category names and nominations date on the Upcoming notice | 4.8.3.3, 4.1.11 | 24 names render for the 99th |

### P6 Ballot

Needs P4 and P5. P6.2 is independent of P6.1.
The domain refuses a pick in an unknown category as its own case; P6.1 folds that into the five outcomes of rule 4.2.18.
P6.3 decides how a one-line place tells apart two nominees of one category that share a headline.

| # | Level | Item | Rules | Needs | Done when |
|---|---|---|---|---|---|
| P6.1 | MUST | Operations: get my ballot, set or clear one pick | 4.2.18, 1.2.6, 1.6.4, 1.2.1 | P4.1, P3.3, D7; [review of P4.3](reviews/p4.3-import-command.md): 2.4 | The five outcomes each have a use-case test, no ballot operation takes a player's ID, and a player without a display name is refused with a code of its own (D7) |
| P6.2 | MUST | Ballot editing rune module | 4.2.5, 4.2.6, 1.2.8, 6.4.2 | none | With reordered responses, page and server end on the last press; a failed save reverts |
| P6.3 | MUST | "Make your picks" page | 4.2.1–4.2.4, 4.2.7–4.2.9, 1.2.7, 1.2.9, 6.3.2, 4.8.2.2, 4.8.2.4, 2.3.4, 6.3.1, 4.5.3 | P6.1, P6.2, P5.1, P3.5.2, P3.6.1 | A keyboard-only journey completes a ballot, and the picks survive a reload; a sign-in-and-pick journey passes on the test image; the page is registered, and a test finds each category a labeled group whose toggles expose their pressed state and a name such as "Will win: Sean Penn"; a nameless player opening the ballot lands on the name step, and a valid name there opens the ballot; an open season links "Make your picks", and a locked one does not (4.5.3) |
| P6.4 | MUST | "Your ballot" review, the empty state, "How it works" | 4.2.10–4.2.13, 4.5.5 | P6.3 | The fixture reads "8 predictions saved · 3 favorites" |
| P6.5 | MUST | Sealed view and lock crossing | 4.2.15, 4.2.17, 6.4.3 | P6.4, D8 | A journey crossing the lock ends read-only with a message |

### P7 M1 exit

Due 14 January 2027.

| # | Level | Item | Rules | Needs | Done when |
|---|---|---|---|---|---|
| P7.1 | MUST | Domain, canonical host, OAuth redirect registered again | 2.6.1–2.6.4 | Tommy buys the domain by 7 January; Tommy moves the consent screen's home page, privacy link and authorized domain to it (`docs/deploy.md`, Google sign-in) | `https://<domain>/api/health` returns 200, and the other host redirects |
| P7.2 | SHOULD | CI duration and the cold-start decision | 2.3.9, 6.4.6 | P3.6.1, P3.6.2 | The median of ten runs and the comparison with 5 s are recorded |
| P7.3 | MUST | M1 gate | done-conditions of packages 3, 4.1, 4.2 and 4.5, 4.7.3 | P3–P6, P7.1, T3 | The player journey passes at phone size in the test image, and a new Google user signs in at the domain; screenshots of each M1 page at 390, 768 and 1440 match the structure of its frames (4.7.3) |

### P8 Results

For M2. Needs P4 and P3; independent of P6.

| # | Level | Item | Rules | Needs | Done when |
|---|---|---|---|---|---|
| P8.1 | MUST | Operations: get results, set or clear a category's winners; the results log | 1.3.1, 1.3.4–1.3.7, 4.3.3, 4.3.5, 4.3.7, 3.3.1, 3.5.2 | P4.1, P3.3, P3.7, P3.8; [review of P4.1](reviews/p4.1-game-schema.md): 1.6, 2.5 | A player actor is refused with no HTTP involved, a correction leaves two log entries, and deleting an admin who wrote a log entry leaves the entry, with no actor |
| P8.2 | MUST | Admin results page, and the admin area's two tabs | 4.3.1, 4.3.2, 4.3.4, 4.3.6, 4.3.8, 4.8.7.1–4.8.7.6, 4.8.8.6 | P8.1, P3.8 | The admin records and corrects a result at 360 px |
| P8.3 | MUST | Results view of "Your ballot" | 4.2.16, 1.2.10, 4.8.4.1–4.8.4.6 | P8.1, P6.5 | A two-winner fixture marks both pickers Correct |

### P9 Standings

Needs P6.1 and P8.1.

| # | Level | Item | Rules | Done when |
|---|---|---|---|---|
| P9.1 | MUST | Leaderboard operation and page | 1.4.5, 4.4.1–4.4.4, 4.8.5.1–4.8.5.3, 4.8.5.6, 6.5.5, 1.6.7, 3.5.3 | The page equals a hand-computed fixture with a tie, its schema has no pick and no email, and a player removed by the admin is absent from it |
| P9.2 | MUST | Statistics operation and page | 1.5.2, 4.4.5, 4.8.6.1–4.8.6.3, 4.8.6.6 | Counts match the fixture, zeros included |
| P9.3 | MUST | Both journeys in CI | 6.6.3 | The player and admin journeys pass in three browsers |
| P9.4 | SHOULD | Winner marks, Refresh button, rank-one headline, the 300 ms bar | 1.5.3, 4.4.6, 4.8.5.4, 4.8.5.5, 4.8.6.4, 6.8.1 | Each rule's own done-condition |

### P10 Operations and M2 exit

Due 7 March 2027, except where an item says otherwise.

| # | Level | Item | Rules | Needs | Done when |
|---|---|---|---|---|---|
| P10.1 | MUST | Encrypted daily dump, due 20 January (D4) | 5.1, 5.1.1 | Tommy: the key in his password manager, a bootstrap run | Yesterday's dump is in the bucket |
| P10.2 | MUST | Restore rehearsal, ceremony-night runbook, pre-season checklist; and in freeze week, 8–14 March, a lock change imported | 5.2, 5.3, 5.6, 4.1.9 | P10.1 | A restored dump has matching row counts, and the checklist has a first run dated December 2026 (D4); in freeze week, Tommy observes a merged lock change imported (4.1.9, D22) |
| P10.3 | SHOULD | Dress rehearsal, uptime monitor, counters, dashboard | 5.4, 5.5, 6.7.1, 6.7.2 | P9, D6 | A fake season reaches Complete with a correct leaderboard |
| P10.4 | MUST | M2 gate, and the February decision on automated ingestion (1.3.8) | 4.6.1; done-conditions of packages 4.3, 4.4 and 5 | P8, P9, P10.2 but its freeze-week import | The ledger's pending list is empty, and `openapi.json` equals the 4.6.1 list |

### P11 Optional

| # | Level | Item | Rules | Done when |
|---|---|---|---|---|
| P11.1 | MAY | Reload hint, Render, "Your favorite" tag, category filter, unblock, error alert | 2.4.8, 2.5.8, 4.8.6.5, 4.8.7.7, 4.8.8.5, 5.7 | Decided one by one at P10.4; none is planned |

### P12 Standing constraints

| # | Level | Item | Rules | Done when |
|---|---|---|---|---|
| P12.1 | WONT | The 20 WONT rules stay absent | 1.1.9, 1.3.8, 1.4.6, 1.4.7, 1.5.4, 1.6.8, 2.1.9, 2.5.9, 2.7.9, 3.1.9, 4.2.19, 4.3.9, 4.3.10, 4.4.7, 4.4.8, 4.5.9, 4.6.3, 4.7.6, 6.1.3, 6.6.4 | The `/finish-slice` review reports none introduced |
| P12.2 | MUST | Bars each page slice cites | 6.1.1, 6.3.3, 6.4.5, 4.8.0.2 | Each page has loading, empty and error component tests, and its tally cites the bars |

## Couplings

- **Players table, picks and import rules.**
  Picks reference players, and import must count picks.
  That forces P3.1, then P4.1, then P4.3.
- **The harness and every page slice.**
  From P3.7 on, a page slice is not done until its page is in the registry of P3.6.1, `frontend/e2e/pages.ts`.
- **Canonical origin, Origin check, OAuth redirect and the host-only cookie.**
  Moving to the domain (P7.1) probably signs everyone out.
  That is harmless before 21 January.
- **Three browsers at three widths against the 10-minute CI bar (2.3.9).**
  On 2026-11-18 a run took between 2 min 36 s and 6 min 31 s (`docs/deploy.md`).
  P7.2 measures again once P3.6 has landed.

## Tommy's actions

| # | Level | Action | By | Unblocks |
|---|---|---|---|---|
| T1 | MUST | Confirm branch protection, push protection and the €1 billing alert | P1.1 | P1.1 |
| T2 | MUST | Create the Google OAuth client and consent screen | about 13 December | P3.10 |
| T3 | SHOULD | Draw 768 frames for the remaining screens | before each page slice | Rule 4.7.3 at 768 |
| T4 | MUST | Buy the domain | 7 January | P7.1 |
| T5 | MUST | Put the backup key in the password manager | 20 January | P10.1 |
| T6 | MUST | Type the 99th nominees and run the import; the import closes rule 4.1.8 on Tommy's observation (D22) | 21 January | The Open phase |

## Checkpoints

| Date | Reached when |
|---|---|
| 29 November 2026 | P1 and P2 are merged |
| 20 December 2026 | P3 is merged, and P3.10 passes on the deployed app |
| 3 January 2027 | P4 and P5 are merged |
| 10 January 2027 | P6 is merged |
| 14 January 2027 | P7.3: M1 |
| 20–21 January 2027 | P10.1 is running, and the nominees are imported |
| 21 February 2027 | P8 and P9 are merged |
| 7 March 2027 | P10.4: M2 |

If P3.6.1 is not green by 20 December, P1.5, P3.9 and P5.3 leave M1 first.

## Coverage on 2026-11-20

A script compared the items above with the rule tables in `docs/spec/`: 288 rules, each owned once, each at its item's level.
Rule 2.1.9, a WONT, and rule 4.1.12, a MUST, were added later that day and are counted below, which makes 290.
The script was not kept.

| Disposition | Rules |
|---|---|
| Already met | 32 |
| MUST, owned by an open item | 212 |
| SHOULD, owned by an open item | 20 |
| MAY, unplanned (P11.1) | 6 |
| WONT, standing (P12.1) | 20 |

**Already met:** 2.1.2, 2.1.3, 2.1.6, 2.1.7, 2.2.1, 2.2.2, 2.2.4, 2.3.2, 2.3.3, 2.3.8, 2.4.1–2.4.5, 2.4.7, 2.5.1–2.5.3, 2.5.5, 2.5.7, 2.7.1, 2.7.4, 2.7.5, 2.7.7, 2.7.8, 2.8.1–2.8.4, 4.8.0.1, 4.8.0.3.

- The package-2 statuses come from a read-only audit of the repo on 2026-11-20; no check was re-run for it.
- Rule 2.1.6 was judged from the README's text, not from a clean checkout.
- Rules 2.5.1 and 2.5.2 were judged from the workflow and the `deploy` recipe, not from the live service.
