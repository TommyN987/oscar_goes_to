# Every recipe CI runs is here, and `just ci` runs them all, so a local run and CI cannot drift apart (spec rule 2.2.4).

# The local backend port. The Vite dev proxy in frontend/vite.config.ts points at it.
backend_port := "8080"

# Where the browser loads the app in development: the Vite dev server, which proxies /api to the backend.
dev_origin := "http://localhost:5173"

# The local Postgres that `just up` starts, unless the environment names another database.
export DATABASE_URL := env("DATABASE_URL", "postgres://gold_ballot:gold_ballot@localhost:5432/gold_ballot")

# Every build checks its SQL against the metadata in .sqlx and never against a database,
# as the image build must once the binary holds a query.
export SQLX_OFFLINE := "true"

# Where the local Grafana stack that `just up` starts receives OTLP over HTTP.
local_otlp_endpoint := "http://localhost:4318"
image := "gold-ballot"
# The image the end-to-end suite runs against: the release build plus fake identity. It is never pushed.
test_image := "gold-ballot-test"

# Cloud Run. The Google Cloud project is whichever one gcloud is configured for.
service := "gold-ballot"
region := "europe-west1"
runtime_account := "gold-ballot-run"
# The Cloud Run job that imports a season into the production database (spec rule 4.1.8).
import_job := "gold-ballot-import"
# The service's primary URL, which gcloud reports as `status.url`. Cloud Run also answers on a second URL,
# from which every mutation is refused (spec rule 3.2.6). Plan item P7.1 replaces it with the domain.
canonical_origin := "https://gold-ballot-fb6vzzp42a-ew.a.run.app"
database_url_secret := "database-url"
otlp_endpoint_secret := "otlp-endpoint"
otlp_headers_secret := "otlp-headers"
# The OAuth client Google issued for the deployed app. Its ID is public, since it travels in the browser's redirect
# to Google; its secret is in Secret Manager. Its one redirect URI is canonical_origin's sign-in callback.
google_client_id := "326594200563-bkh2purp31f7tg1eqme6u6u40vr6juf2.apps.googleusercontent.com"
google_client_secret_secret := "google-client-secret"
# The admins' emails, comma-separated (spec rule 1.6.3). A new version takes effect with the next deploy, which pins it.
admin_emails_secret := "admin-emails"

# List the recipes.
default:
    @just --list

# Start local Postgres and the local Grafana stack; Grafana is at http://localhost:3000.
up:
    docker compose up --detach --wait

# Start only local Postgres, which is all `just check` needs.
postgres:
    docker compose up --detach --wait postgres

# Start only the local Grafana, which receives the end-to-end run's telemetry.
grafana:
    docker compose up --detach --wait grafana

# Stop the local services and discard their data.
down:
    docker compose down

# Run backend and frontend with reload; open http://localhost:5173.
[parallel]
dev: dev-backend dev-frontend

# Run the API on its own, restarting on change. It exports telemetry to the local Grafana stack,
# and it is built with fake identity, so sign-in needs no Google (spec rule 2.2.3).
dev-backend: up
    PORT={{ backend_port }} CANONICAL_ORIGIN={{ dev_origin }} OTEL_EXPORTER_OTLP_ENDPOINT={{ local_otlp_endpoint }} cargo watch --watch crates --exec 'run --package adapters --features fake-identity --bin gold-ballot'

# Run the Vite dev server, which proxies /api to the backend.
dev-frontend:
    cd frontend && pnpm install && pnpm run dev

# Import a season file into the local database, migrated first: a dry run unless `--apply` is given,
# as in `just import crates/adapters/tests/fixtures/98.toml --apply` (spec rule 4.1.5).
import file *flags: migrate-local
    cargo run --quiet --package adapters --bin gold-ballot -- import {{ file }} {{ flags }}

# Run every check CI runs: the fast ones, the release image's probe and the end-to-end suite.
ci: check smoke-image e2e

# Run the checks that need no image: lint, types, unit, component and integration tests, contract, supply chain and deploy.
check: check-rust check-frontend check-contract check-supply-chain check-deploy

# Format, lints as errors, tests against local Postgres, the architecture rules, the rule ledger and the sqlx metadata.
# Tests run with every feature, so the fake identity adapter is covered; `smoke-image` probes the build without it.
# Lints run twice: with every feature, and as the release image is built, with none.
check-rust: postgres && check-sqlx
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo nextest run --workspace --all-features --locked
    scripts/check-architecture.sh
    scripts/check-rule-ledger.sh

# Fail if .sqlx differs from what the queries and the migrations produce (spec rule 2.3.1).
# The sqlx CLI only warns about a file that no query produces any more; the second line fails on one.
check-sqlx: migrate-local
    cargo sqlx prepare --no-dotenv --workspace --check -- --all-targets --all-features
    @[ "$(ls .sqlx)" = "$(ls "${CARGO_TARGET_DIR:-target}/sqlx-prepare-check")" ] || { echo ".sqlx holds metadata of a query that is gone; run \`just prepare-sqlx\`"; exit 1; }

# Regenerate .sqlx after changing a query or a migration.
prepare-sqlx: migrate-local
    cargo sqlx prepare --no-dotenv --workspace -- --all-targets --all-features

# Bring the local database to this checkout's schema, which the two recipes above read.
# `--no-dotenv` matters: without it the sqlx CLI reads .env and echoes a line it cannot parse.
[private]
migrate-local: postgres
    cargo sqlx migrate run --no-dotenv --source crates/adapters/migrations

# Lint, the one-theme rule, type-check, component tests and the static build.
check-frontend:
    cd frontend && pnpm install --frozen-lockfile
    cd frontend && pnpm run lint
    scripts/check-color-literals.sh
    cd frontend && pnpm run check
    cd frontend && pnpm run test
    cd frontend && pnpm run build

# Fail if openapi.json or the TypeScript client types differ from what the code generates.
check-contract:
    cargo run --quiet --locked --bin gold-ballot -- openapi | diff - openapi.json
    cd frontend && pnpm install --frozen-lockfile
    cd frontend && pnpm exec openapi-typescript ../openapi.json | diff - src/lib/api/schema.d.ts

# Fail on a Rust or npm dependency with a known advisory or a license off the allow-lists. Needs the network.
check-supply-chain:
    cargo deny --locked check advisories licenses
    cd frontend && pnpm install --frozen-lockfile
    cd frontend && pnpm audit
    scripts/check-npm-licenses.sh

# Run the deploy recipes against stand-in docker and gcloud: a digest only, and every secret pinned (spec rules 3.4.3, 3.3.4).
check-deploy:
    scripts/check-deploy.sh

# Regenerate openapi.json and the TypeScript client types after changing a handler.
generate:
    cargo run --quiet --bin gold-ballot -- openapi > openapi.json
    cd frontend && pnpm run generate:api

# Build the release image.
image:
    docker build --tag {{ image }} .

# Start the release image against local Postgres and probe what it serves.
smoke-image: image postgres
    scripts/smoke-image.sh {{ image }}

# Build the test image: the release image with fake identity (spec rule 2.3.4).
image-test:
    docker build --build-arg CARGO_FEATURES=fake-identity --tag {{ test_image }} .

# Run the end-to-end suite against the test image in three browsers, then check its telemetry. Arguments go to `playwright test`.
[positional-arguments]
e2e *args: image-test postgres grafana
    cd frontend && pnpm install --frozen-lockfile
    scripts/e2e.sh "$@"

# Push the image built by `just image` to a tagged registry reference, and print the reference by digest that the push
# produced, which is all `just deploy` takes (spec rule 3.4.3). Docker must already be logged in to that registry.
[positional-arguments]
push-image image_ref:
    #!/usr/bin/env bash
    set -euo pipefail
    docker tag {{ image }} "$1"
    docker push "$1" >&2
    docker inspect --format '{{{{range .RepoDigests}}{{{{println .}}{{{{end}}' "$1" | grep --max-count=1 "^${1%:*}@sha256:"

# Refuse an image reference that is not pinned by its digest alone, as `repository@sha256:<64 hex digits>`:
# a tag can be moved to another image, a digest cannot (spec rule 3.4.3).
[positional-arguments]
require-digest image_ref:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ ! "$1" =~ ^[^:@]+@sha256:[0-9a-f]{64}$ ]]; then
        echo "Deploy an image by its digest alone, as repository@sha256:<64 hex digits>; got: $1" >&2
        exit 1
    fi

# Deploy an image that is already in the registry, by its digest, and send it all traffic.
# It never changes who may call the service.
# Cloud Run reads a secret into an environment variable when an instance starts, so a mount of `latest` would take up
# a new version at the next cold start. Each secret is pinned to the version current now instead: a change takes
# effect with the deploy that carries it (spec rule 3.3.4), and a rollback brings back the values its revision had.
[positional-arguments]
deploy image_ref: (require-digest image_ref)
    #!/usr/bin/env bash
    set -euo pipefail
    # Each is `name:version`, or a failed recipe: an assignment fails under `set -e` where a substitution in an
    # argument would not.
    project=$(gcloud config get-value project)
    database_url=$(scripts/pinned-secret.sh {{ database_url_secret }})
    otlp_endpoint=$(scripts/pinned-secret.sh {{ otlp_endpoint_secret }})
    otlp_headers=$(scripts/pinned-secret.sh {{ otlp_headers_secret }})
    google_client_secret=$(scripts/pinned-secret.sh {{ google_client_secret_secret }})
    admin_emails=$(scripts/pinned-secret.sh {{ admin_emails_secret }})
    gcloud run deploy {{ service }} \
        --image="$1" \
        --region={{ region }} \
        --service-account={{ runtime_account }}@"$project".iam.gserviceaccount.com \
        --execution-environment=gen1 \
        --memory=256Mi \
        --max-instances=1 \
        --min-instances=0 \
        --cpu-throttling \
        --update-env-vars=CANONICAL_ORIGIN={{ canonical_origin }},GOOGLE_CLIENT_ID={{ google_client_id }} \
        --set-secrets=DATABASE_URL="$database_url",OTEL_EXPORTER_OTLP_ENDPOINT="$otlp_endpoint",OTEL_EXPORTER_OTLP_HEADERS="$otlp_headers",GOOGLE_CLIENT_SECRET="$google_client_secret",ADMIN_EMAILS="$admin_emails" \
        --quiet
    gcloud run services update-traffic {{ service }} --region={{ region }} --to-latest --quiet

# Import `seasons/<ceremony>.toml` into the production database, as the Cloud Run job `import_job` on an image already in
# the registry, by its digest, and print the job's report: a dry run, `--apply`, or `--apply --force` (spec rule 4.1.8).
# The job reads the database URL from Secret Manager, pinned as the service's is. It never touches the service, so it
# needs no deploy and runs in the ceremony-week freeze (spec rule 4.1.9).
[positional-arguments]
import-production image_ref ceremony *mode: (require-digest image_ref)
    IMPORT_JOB={{ import_job }} REGION={{ region }} RUNTIME_ACCOUNT={{ runtime_account }} \
        DATABASE_URL_SECRET={{ database_url_secret }} scripts/import-production.sh "$@"

# Send all traffic to the revision created before the one now serving.
rollback:
    scripts/rollback.sh {{ service }} {{ region }}
