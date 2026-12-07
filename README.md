# The Gold Ballot

Guess the Oscars with Tommy: a prediction game for the Academy Awards.

A Rust backend (axum) serves a JSON API and a SvelteKit single-page app from one container.
The [frame](docs/frame.md), [design](docs/design.md) and [specification](docs/spec/README.md) explain why it is built this way.

## Run it locally

You need:

- [rustup](https://rustup.rs); the Rust version in `rust-toolchain.toml` installs itself
- Node.js at the version in `.node-version`, and pnpm at the version in `frontend/package.json`
- [just](https://just.systems), [cargo-watch](https://crates.io/crates/cargo-watch) and [cargo-nextest](https://nexte.st), which runs the Rust tests
- [cargo-deny](https://embarkstudios.github.io/cargo-deny/), which checks the Rust dependencies for advisories and licenses
- [sqlx-cli](https://crates.io/crates/sqlx-cli) at the version of the `sqlx` crate, which migrates the local database and checks the SQL metadata
- Docker with Compose, for the local Postgres and Grafana and for `just image`
- `gcloud`, only for `just deploy` and `just rollback`

Then:

```sh
just dev
```

Open <http://localhost:5173>.
The Vite dev server reloads the frontend and proxies `/api` to the backend on port 8080, which restarts when Rust code changes.
`just dev` first starts Postgres and a local Grafana stack in Docker (`just up`); `just down` stops them and discards their data.
The backend's traces, logs and metrics appear in Grafana at <http://localhost:3000>.

`just import <season file>` shows what importing a season would change in the local database; add `--apply` to write it.
`crates/adapters/tests/fixtures/98.toml` holds the real 98th with every nominee, for a season to try the app on.

Every page but sign-in needs a signed-in player, and the sign-in page's button needs Google's credentials.
`just dev` builds the backend with fake identity instead, so you sign in as anyone you make up, without Google.
In the browser's console on <http://localhost:5173>, run this, then reload:

```js
await fetch('/api/fake-identity/sign-in', {
	method: 'POST',
	headers: { 'Content-Type': 'application/json' },
	body: JSON.stringify({ subject: 'pat', email: 'pat@example.com', name: 'Pat Player' })
});
```

The answer sets the session cookie. From a terminal, `curl` must send the dev origin, which every mutation needs:

```sh
curl --include --request POST --header 'Content-Type: application/json' --header 'Origin: http://localhost:5173' \
    --data '{"subject":"pat","email":"pat@example.com","name":"Pat Player"}' \
    http://localhost:8080/api/fake-identity/sign-in
```

The release image has no such route, and a build that has it refuses to start on Cloud Run.

## Check your work

```sh
just check
```

This runs every check CI runs that needs no image. The Rust tests use the local Postgres, each in a database of its own.
The dependency checks (`just check-supply-chain`) fetch the advisory databases, so they need the network.
The component tests need a browser once: `cd frontend && pnpm exec playwright install chromium`.

The checks that build an image take minutes, so they have recipes of their own:

```sh
just smoke-image   # the release image: what it serves, and that it has no fake sign-in
just e2e           # the end-to-end journeys in Chromium, Firefox and WebKit, on the test image, then its telemetry
just ci            # check, smoke-image and e2e: everything CI runs
```

`just e2e` runs Playwright in its own container, against the test image behind an HTTPS edge, so it installs no browser.
Its database holds only the 99th season, which the image's own `import` writes in three phases, running each phase's tests:
Upcoming from `seasons/99.toml`, then Open and Locked, with the 98th fixture's nominees and a lock 30 days ahead or a day back.
A test tagged `@upcoming` or `@locked` runs only in that phase; an untagged one runs while Open.
The app exports its telemetry to the local Grafana; after the Locked phase, the `telemetry` project reads one trace back
and scans the run's spans and log lines for personal data and secrets: every trace in full, but for the SPA's own file
requests, tens of thousands of one shape, of which it reads a sample of 1,000 from across the run.
Arguments go to `playwright test`: `just e2e --project=webkit-360 e2e/journeys.spec.ts`.

After changing an API handler, regenerate the contract and commit the result:

```sh
just generate
```

After changing a SQL query or a migration, regenerate the metadata in `.sqlx` and commit the result:

```sh
just prepare-sqlx
```

`just` alone lists every recipe.

## Deploy

A merge to `main` deploys to Cloud Run. [docs/deploy.md](docs/deploy.md) covers the setup, the deploy freeze and rollback.

## Layout

| Path | Holds |
|---|---|
| `crates/domain` | The game's rules as types and pure functions |
| `crates/application` | Use cases and their ports |
| `crates/adapters` | HTTP, Postgres and its migrations, the season file reader, telemetry, configuration, and the `gold-ballot` binary |
| `frontend` | The SvelteKit single-page app |
| `seasons` | One TOML file per ceremony, named for its number, which the adapters read as a season |
| `openapi.json` | The API contract, generated from the handlers |
| `docs` | Frame, research, design and specification |
| `design` | The static prototype the Figma frames were captured from, and the scripts that set up the Figma file |

## Licence

[MIT](LICENSE)
