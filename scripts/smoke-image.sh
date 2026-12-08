#!/usr/bin/env bash
# Starts an image against the Postgres of compose.yaml, which must be running, and checks that it serves
# the SPA shell with its content security policy, liveness, readiness and a JSON 404,
# that it has the session operations but no fake sign-in, and so no end-to-end clock (plan decision D8),
# and that sign-in sends the browser to Google
# (spec rules 2.3.5, 2.3.6, 2.4.1, 2.4.2, 2.4.5, 2.7.7, 3.4.1, 6.5.1); and that it carries the season files, which its
# import reads as the production job will, writing nothing (spec rule 4.1.8).
set -euo pipefail

image=$1
port=18080

# The caller names the compose database as the host sees it. The container joins the compose network,
# where the same Postgres answers under its service name instead of localhost.
: "${DATABASE_URL:?is not set; run this script through \`just smoke-image\`}"
database_url_in_compose_network=${DATABASE_URL/@localhost:/@postgres:}

# Nothing listens here, so every probe below also shows that a dead telemetry backend
# neither fails nor slows a request (spec rule 2.7.7).
unreachable_otlp_endpoint=http://localhost:1

# The probes below come from the app's own origin, unless one tests a foreign origin (spec rule 3.2.6).
app_origin="http://localhost:$port"

# A client ID Google does not know: the redirect is built from it all the same, and no probe follows it to Google.
probe_client_id=smoke-probe.apps.googleusercontent.com

container=$(docker run --detach --rm --publish "$port:8080" \
    --network gold-ballot_default \
    --env DATABASE_URL="$database_url_in_compose_network" \
    --env CANONICAL_ORIGIN="$app_origin" \
    --env OTEL_EXPORTER_OTLP_ENDPOINT="$unreachable_otlp_endpoint" \
    --env GOOGLE_CLIENT_ID="$probe_client_id" \
    --env GOOGLE_CLIENT_SECRET=smoke-probe-not-a-secret \
    "$image")
trap 'docker stop "$container" >/dev/null' EXIT

for _ in $(seq 1 50); do
    curl --silent --fail --output /dev/null "http://localhost:$port/api/health" && break
    sleep 0.1
done

expect() {
    local description=$1 actual=$2 expected=$3
    if [[ "$actual" != *"$expected"* ]]; then
        echo "FAILED: $description: expected '$expected' in '$actual'"
        exit 1
    fi
    echo "ok: $description"
}

expect "liveness answers ok" "$(curl --silent "http://localhost:$port/api/health")" '"status":"ok"'
expect "readiness answers once the database is reachable" \
    "$(curl --silent --output /dev/null --write-out '%{http_code}' "http://localhost:$port/api/health/ready")" "204"
expect "a page path serves the shell" "$(curl --silent --include "http://localhost:$port/ballot")" "text/html"
expect "the shell boots the app" "$(curl --silent "http://localhost:$port/")" "_app/immutable"
expect "the shell names the app before it boots" "$(curl --silent "http://localhost:$port/")" \
    "<title>The Gold Ballot</title>"
# The whole policy, with the hash of SvelteKit's inline script replaced, since it changes with every build.
# The brackets make the comparison exact: a directive added, loosened or dropped in vite.config.ts fails here.
# With no `font-src`, a font falls back to `default-src 'self'`, so no page of this one shell can ask a font host (spec rule 4.7.2).
shell_policy=$(curl --silent "http://localhost:$port/" |
    grep --only-matching --perl-regexp '(?<=http-equiv="content-security-policy" content=")[^"]*' |
    sed --regexp-extended "s|'sha256-[A-Za-z0-9+/=]+'|'sha256-HASH'|" || true)
expect "the shell restricts what it may load" "[$shell_policy]" \
    "[default-src 'self'; img-src 'self' data:; object-src 'none'; script-src 'self' 'sha256-HASH'; style-src 'self'; style-src-attr 'unsafe-inline'; base-uri 'self'; form-action 'self']"
expect "no page may frame the app" "$(curl --silent --include "http://localhost:$port/")" \
    "content-security-policy: frame-ancestors 'none'"
expect "an unknown API path is a JSON 404" "$(curl --silent "http://localhost:$port/api/nope")" '"code":"not_found"'
# The first probe shows the session routes are in this image, so the 404 of the second one means
# the fake identity route was compiled out, not that the API is missing. The end-to-end clock, which reads a
# `fake_now` cookie, sits under the same feature (plan decision D8), so it was compiled out with the route.
expect "who am I asks a request without a session to sign in" \
    "$(curl --silent "http://localhost:$port/api/session")" '"code":"not_signed_in"'
expect "the release image has no fake sign-in" \
    "$(curl --silent --request POST --header "Origin: $app_origin" \
        --header 'Content-Type: application/json' --data '{"subject":"probe","email":"probe@example.com"}' \
        "http://localhost:$port/api/fake-identity/sign-in")" '"code":"not_found"'
expect "the fake sign-in route answers 404" \
    "$(curl --silent --output /dev/null --write-out '%{http_code}' --request POST \
        --header "Origin: $app_origin" --header 'Content-Type: application/json' --data '{"subject":"probe","email":"probe@example.com"}' \
        "http://localhost:$port/api/fake-identity/sign-in")" "404"
expect "a post from another origin is refused" \
    "$(curl --silent --request POST --header 'Origin: https://elsewhere.example' \
        --header 'Content-Type: application/json' --data '{}' \
        "http://localhost:$port/api/session/sign-out")" '"code":"origin_refused"'
expect "start sign-in redirects to Google" \
    "$(curl --silent --output /dev/null --write-out '%{http_code} %{redirect_url}' "http://localhost:$port/api/session/sign-in")" \
    "303 https://accounts.google.com/o/oauth2/v2/auth?response_type=code&client_id=$probe_client_id&"
expect "the container runs as non-root" "$(docker inspect --format '{{.Config.User}}' "$container")" "nonroot"
# The service has migrated the database by now, so the import's own check lets the dry run through.
# The developer's database may already hold the 99th, so the probe expects only what every dry run of it reports.
expect "the image dry-runs the import of the 99th from its own season files" \
    "$(docker run --rm --network gold-ballot_default --env DATABASE_URL="$database_url_in_compose_network" \
        "$image" import /app/seasons/99.toml 2>&1)" "Season 99 is"
