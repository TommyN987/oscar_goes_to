# Specification

Status: complete on 2026-11-18, after six rounds of dialogue; amended on 2026-11-20 with the implementation plan.
Inputs: [the frame](../frame.md), [the research record](../research/README.md) and [the design](../design.md).
Next phase: Code, in the order of [the implementation plan](../plan.md). The Figma frames for the screens in section 4.8 were added on 2026-11-19.

Product name: **The Gold Ballot**. Tagline: "Guess the Oscars with Tommy".

## How to read a rule

Every rule has a number, a level, a requirement, a done-condition and a source.
The files hold the final state of each rule, with all amendments applied.

**Levels**

- **MUST:** non-negotiable.
- **SHOULD:** expected, negotiable.
- **MAY:** optional.
- **WONT:** explicitly out of scope for v1.

**Sources**

- **F** frame. **D** design. **R** research. **U** Tommy's ruling.
- **G** seen in the original drafts of Tommy's Figma file ("Guess the Oscars with Tommy"), as read on 2026-11-17.
  Those drafts now sit on the file's Archive page.
- **O** observed on Tommy's machine.
- **C** proposed by Claude and accepted by Tommy.
- **T** Claude's training knowledge, unverified against current sources.

## Work breakdown

| # | Package | Level | Depends on | Milestone | Done when | File |
|---|---|---|---|---|---|---|
| 1 | Product rules | MUST | nothing | pure rules before M1 code, the rest by M2 | Every MUST rule has a test carrying its number | [1-product-rules.md](1-product-rules.md) |
| 2 | Foundation | MUST | nothing | M0 | A merge to main reaches the public URL through CI, and its trace shows in Grafana | [2-foundation.md](2-foundation.md) |
| 3 | Identity and session | MUST | 2 | M1 | A new Google user signs in on the deployed app and stays signed in after a redeploy | [3-identity.md](3-identity.md) |
| 4 | Game features | MUST | 1, 3 | see children | All children are done | [4-game-features.md](4-game-features.md) |
| 4.1 | Season data and seed | MUST | 1.1 | M1 | The 99th seed imports, then re-imports with a corrected title, leaving picks intact | same |
| 4.2 | Ballot | MUST | 4.1, 1.2, 3 | M1 | A player completes a ballot on a phone, and a write at the lock instant is refused | same |
| 4.3 | Results entry | MUST | 4.1, 1.3, 3 | M2 | The admin records and corrects results on a phone | same |
| 4.4 | Leaderboard and statistics | MUST | 4.2, 4.3, 1.4, 1.5 | M2 | The leaderboard equals a hand-computed fixture, including a tie | same |
| 4.5 | App shell | MUST | 3 | M1 | A signed-out visit ends on the sign-in page, and navigation follows the phase | same |
| 4.6 | API surface | MUST | 4.1–4.5 | grows with each | `openapi.json` lists exactly the specified operations | same |
| 4.7 | Visual system | MUST | nothing | M0 onward | One theme holds the palette, and no color literal sits outside it | same |
| 4.8 | Screen specifications | MUST | 4.2–4.5, 3 | per screen | Each screen has Figma frames before its slice is coded | [4.8-screens.md](4.8-screens.md) |
| 5 | Operations | SHOULD | 2 | M2; rule 5.1 by 20 January | One restore from backup has been rehearsed | [5-operations.md](5-operations.md) |
| 6 | Quality bars | MUST | cuts across 3 and 4 | each milestone | Each feature slice cites the bars it meets | [6-quality-bars.md](6-quality-bars.md) |

## Milestones

| Milestone | Date | Content |
|---|---|---|
| M0 | Day three of implementation | The walking skeleton (rules 2.8) |
| M1 | 14 January 2027 | Packages 2, 3, 4.1, 4.2, 4.5; a week before nominations on 21 January |
| M2 | 7 March 2027 | Packages 4.3, 4.4, 5; before the deploy freeze of 8–15 March |

The ceremony is on 14 March 2027 at 7 p.m. ET; picks lock then, expected 2027-03-15 00:00 CET.
Two rules of package 5 are due before M2: rule 5.1 on 20 January 2027, and the first run of rule 5.6 in December 2026.

## Dependencies

- **Independent pairs:** packages 1 and 2 can be built in parallel, and so can 4.2 and 4.3 once 4.1 exists.
- **Named coupling:** package 6 constrains 3 and 4 and cannot be scheduled as its own slice.
- **Build order:** 2, 3, 4.1, 4.5, 4.2 for M1; then 4.3, 4.4, 5 for M2.

## Coverage of the frame

| Frame constraint | Owned by |
|---|---|
| Rust backend, TypeScript frontend | 2.1.1, 2.8.2 |
| Responsive, one language | 6.2.1, 6.1.1 |
| Open registration, verified email | 3.1, 1.6.1 |
| Tests, CI, clean architecture | 2.3, 6.6, 2.1.2 |
| `tracing` and OTel, free backend | 2.7 |
| Near-zero cost | 2.5.2, 2.5.6, 5.5 |
| Lock at ceremony start | 1.2.5, 4.1.9 |
| Results entered during the ceremony | 4.3 |

## Reconciliations made while recording

Four rules were aligned so the recorded spec does not contradict itself.

- **4.3.8** was SHOULD in round 4; round 6 accepted the same behavior as MUST in 4.8.7.1. It is recorded as MUST.
- **4.6.1** listed the API operations before the blocked list existed. "List blocked accounts" and "unblock" were added, tied to 4.8.8.4 and 4.8.8.5.
- **3.1.8** named the consent screen "Guess the Oscars with Tommy" in round 3. It is recorded as "The Gold Ballot", the later product name.
- **1.2.4 and 6.3.1** assumed radio inputs and a clear control. They are recorded in their round-5 form: toggles, pressed again to clear.

## Amendments made with the implementation plan

Tommy accepted these on 2026-11-20. [The plan](../plan.md) lists them as decisions D1 to D5.

- **4.6.2** now lists the current season as public. Rule 4.8.1.1 puts the seed's numeral and date on the signed-out page, which had no way to read them.
- **Package 1** is done when each MUST rule has a test carrying its number, at any layer.
  It had asked for a domain test before M1 code, which rules such as 1.2.8, 1.4.2 and 1.6.6 cannot have.
- **1.3.5, 4.3.7, 3.5.4 and 4.8.11.1** rose from SHOULD to MUST.
  Rule 3.5.2 depends on the results log, and rules 4.5.6 and 4.8.1.3 link to the privacy note.
- **Package 5** keeps M2, but rule 5.1 is due on 20 January 2027 and rule 5.6 first runs in December 2026.
  Rule 5.1 asks for dumps from 21 January, and rule 5.6 for a run each December.
- **2.5.8** fell from SHOULD to MAY: Render is pursued only if proven necessary.

Tommy accepted or ruled three more on the same day, while plan package P1 was built:

- **2.1.8** names the rule files in `.claude/rules/`, which load with the files they govern.
  It had asked `CLAUDE.md` itself to list the architecture rules, which would state them twice.
- **2.1.4** is done when the `.env.example` test exists and GitHub reports push protection as on.
  Its old condition, a rejected token commit, became the WONT rule **2.1.9**: a made-up token is not rejected, and a real one is not worth the test.
- **2.5.6** is done when the €1 budget exists and emails an address Tommy reads.
  It had asked for a test notification, which a budget sends only when spend crosses a threshold.

Tommy ruled on three more on the same day, before plan package P2 was built:

- **4.1.4** refuses a season with nominees in only some categories: a season is imported as a batch.
- **1.4.3** lists tied players by display name, ignoring case.
- **4.4.5** lists nominees with equal counts in seed order.

Tommy accepted one more on the same day, after reviewing the domain code of plan package P2:

- **4.1.1, 4.1.2, 4.1.4 and 1.1.7** give a nominee a film, an optional credit and an optional title, in place of two labels; films are listed once and shared by key.
- **4.1.12**, new, derives the two lines a nominee shows as from those parts and from what its category leads with.
  The HTTP adapter composes them, because that is presentation.
- **4.1.2 and 4.1.4** require a key to be made of lowercase letters, digits and hyphens.

Tommy accepted three more on the same day, before plan package P3 was built:

- **3.5.1** lets a player's row keep Google's name until a display name is chosen.
  Rules 3.1.3 and 4.8.2.2 prefill the name step from it, and it must outlive the redirect and a closed tab.
- **3.2.3** ends only the session the browser presented, so a player may be signed in on several devices.
- **3.2.5** says "all of that player's sessions": signing out on one device signs out every device.

Tommy accepted one more on the same day, before plan item P3.2 was built:

- **3.4.2** defines production configuration as Cloud Run's `K_SERVICE` variable being set.
  The platform sets it on every revision, so no deploy can leave it out.

Tommy accepted one more on 2026-12-02, before plan item P3.4 was built:

- **6.4.1** is done when every 4xx and 5xx response references the error shape; it had said every non-2xx one.
  Both sign-in operations answer 303, which is a redirect, not an error.

Tommy accepted one more on 2026-12-04, after the review of plan item P3.11:

- **4.5.1** is done when a signed-out visit to any page but sign-in and the privacy note ends on sign-in.
  It had said any page, but rule 4.8.1.3 links the signed-out reader to the privacy note, and Google's consent screen links to it too.

Tommy accepted one more the same day, after the review of plan item P3.10:

- **3.4.3** is done when the workflow deploys the digest the release job's push produced, and never a tag.
  It had said the workflow uses no mutable tag, but a push needs a tag. Immutable tags would keep it from moving,
  but Artifact Registry then deletes no tagged image, so the cleanup policy that keeps the image repository in the free tier would stop.

## Open, outside the spec

- **Domain:** Tommy buys it by 7 January 2027 (rule 2.6.4). Name and registrar are undecided.
- **Accounts:** Google Cloud with billing, Neon, Grafana Cloud, the Google OAuth client, and `gcloud` on Tommy's machine (O: missing on 2026-11-16).
- **Figma:** the frames for the screens in 4.8 exist since 2026-11-19 (rule 4.8.0.1).
  They are plain layers bound to variables and text styles; turning them into components is still open.
- **Slices:** [the plan](../plan.md) orders them; who writes which is still open.
- **Unexamined since research:** GDPR obligations and trademark exposure.

## Still unverified (T)

- Free custom-domain mapping on Cloud Run (2.6.2).
- Whether Google's sign-in branding rules apply to the button (4.8.1.5).
- Grafana Cloud alerting on the free tier (5.7).
- Every item on the design's unverified list (2.8.4).

Tommy accepted one more on 2026-12-06, before plan item P5.1 was built:

- **4.8.3.4** is done when no game link appears, and the wordmark, the season label and the name menu do.
  It had said only the wordmark and the name menu appear, but rule 4.7.4 and the frame put the season's label in the navigation too.

Tommy accepted two more on 2026-12-06, before plan item P5.3 was built, after the review of P5.2:

- **6.1.2** lets a date shown without a time of day name no zone: a zone name explains a time, not a day.
  The admin page's join dates show the day in the viewer's zone, and the nominations date is a day as announced, the same everywhere.
- **4.8.1.1** says the sign-in panel's date is the ceremony's, in Eastern time, as the Academy announces it (open question O2).
  The rule had not said which zone, and rule 6.1.2 would have asked for the viewer's.

Tommy accepted two more on 2026-12-06, before plan item P6.1 was built:

- **1.2.6** is done when no ballot operation takes a player's ID, and each answers with the caller's own picks.
- **1.6.4** is done when no ballot operation takes a player's ID, and the admin's answers with the admin's own picks.
  Both had said a request for another player's ballot is refused, but no operation can name another player, so no such request can be made.
