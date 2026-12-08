---
paths:
  - "frontend/**"
---

# Frontend rules (design section 14)

## Before writing

- SvelteKit 3 and Svelte 5 runes postdate most training data. Check the Svelte MCP server's documentation before using an API you have not used in this repo, and run a component through its autofixer before finishing it.
- Load the daisyUI skill before writing markup.
- Imports use `#lib/...` with the file extension; configuration lives in `vite.config.ts`.
- TypeScript stays on 6.x until `svelte-check` supports 7.

## Structure

- The client holds no domain rules. The server says what is editable, what the scores are, and what a player may see.
- Server state comes through SvelteKit load functions. The app is a static SPA: `ssr = false`, no server files.
- A page that needs a signed-in player sits in the `(player)` route group, whose layout sends a signed-out visit to sign-in (spec rule 4.5.1).
  A page a signed-out visitor may read, such as sign-in or the privacy note, sits outside it.
  Inside it, a page that needs a display name sits in the `(named)` group, which sends a nameless player to the name step (spec rule 4.8.2.4).
  The root layout reads the session and the current season at each navigation, and never throws; the signed-in layout takes the session from it.
  A change to the player reruns it: through `invalidate(SESSION_DEPENDENCY)` on a page that stays,
  or `goto(..., { invalidate: [SESSION_DEPENDENCY] })` when it moves on.
- Every page renders inside `routes/Shell.svelte`, which the root layout draws, the error page included; only the two-panel pages,
  sign-in and the name step, do not, and their closing line is their footer. A page brings its own `<main>`.
- The navigation links a game page through `routes/navigation.ts`; a page slice adds its link there with its page.
- A page that needs the season throws a 500 when the root layout's `seasonFailed` is set; a page that only decorates with it renders without it.
- An instant with its time of day is shown through `lib/ui/instant.ts`, in the viewer's zone, named in full (spec rule 6.1.2);
  the sign-in panel's ceremony date is in Eastern time, through `ceremonyStart` there (spec rule 4.8.1.1).
  A date without a time of day names no zone: a calendar date, such as the nominations date, through `lib/ui/calendar-date.ts`,
  is the same day everywhere.
- Components live beside their route. `src/lib` holds only `api`, `session` and `ui`; a component moves to `lib/ui` when a second route needs it.
- Only `src/lib/api` holds the API client instance; everything else imports its operation functions. ESLint enforces this.
  Generated types may be imported anywhere.
- Pages fetch and own state. Leaf components take props and emit events.
  The ballot's pages share one `BallotEditor`, the rune module: `picks/+layout.svelte` holds it and hands it to each
  category page through the context of `picks/ballot-editing.ts`, so a save in flight outlives a move between categories.

## Styling

- Tailwind and daisyUI only; a scoped `<style>` block needs a stated reason.
- Native elements come first.
- Every colour lives in the one theme in `src/routes/layout.css`; no colour literal anywhere else.
  `scripts/check-color-literals.sh` enforces this, and Tailwind's own palette is switched off, so `bg-red-500` paints nothing.
- The content security policy in `vite.config.ts` allows no inline `<script>`, no `<style>` element in the page, and no third-party host.
  A component's scoped `<style>` block is unaffected: the build compiles it into the stylesheet.
  A new kind of resource, such as a font from another origin, needs a directive there first.

## Copy

- User-facing text uses American spelling: "favorite", "color", "canceled". This covers labels, messages, page titles and alt text, on signed-out pages too, and UI copy quoted in `docs/spec/` or drafted in `design/prototype/`.
- The rule is about user-facing language only. Comments and research notes may use British spelling.

## Tests

- Leaf components are tested in Vitest browser mode with props only, in a `*.svelte.spec.ts` file beside the component.
- Pure functions, such as those in `src/lib/session`, are tested without a browser, in a `*.spec.ts` file beside them (the `unit` project).
- The functions in `src/lib/api` are tested in the browser project, where the client's relative paths resolve, with the stand-in `fetch` of `src/lib/api/stub-fetch.ts`.
  Beside them, two tests stand in for the API: the load-error test below, and the ballot editor's,
  which hand it a `save` that holds, reorders and fails writes, as rules 1.2.8, 4.2.6 and 6.4.2 ask (P6.2).
- Pages are tested by Playwright against the real container. There are no API mocks, but one:
  the load-error test of `e2e/shell.spec.ts` answers `/api/session` with 500, as the container cannot fail on demand.
  A new page joins the registry in `frontend/e2e/pages.ts` in its own slice, which runs the shared checks on it; `just e2e` runs the suite.
  A state the registry's visit cannot reach, such as "Your ballot" with picks, gets the same checks in its journey,
  through `expectFitsAndScansClean` in `e2e/support.ts`.
- The suite meets the 99th in three phases, Upcoming, Open, then Locked, each imported by `scripts/e2e.sh`.
  A test that needs Upcoming or Locked carries `UPCOMING` or `LOCKED` from `e2e/support.ts`; an untagged test runs while Open.
  A registry entry whose page shows Upcoming's or Locked's own content says `phase: 'upcoming'` or `phase: 'locked'`.
  A journey moves its own browser's server clock with a `fake_now` cookie on the origin's root (plan decision D8), as the lock crossing in `e2e/picks.spec.ts` does.
- Every page defines its loading, empty and error states, each with a component test (spec rule 6.4.5).
- A `<section>` or `<aside>` takes no `aria-labelledby`: under the accessibility scan, Firefox's content process crashed
  on such a page about one time in nine (review of P3.11). The shared page check refuses one; a `<dialog>` keeps its name.
- Right, wrong and pending are never shown by colour alone (spec rule 6.3.3).
