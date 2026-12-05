#!/usr/bin/env bash
# Runs the end-to-end suite in frontend/e2e against the test image, in Chromium, Firefox and WebKit (spec rules 2.3.4 and 6.2.2),
# then reads the run's telemetry back from the local Grafana (spec rules 2.7.2, 2.7.6 and 6.5.6).
#
# Guarantees:
# - each run starts on a database of its own, `gold_ballot_e2e`, beside the developer's, holding only the 99th season,
#   which the image's own `import` writes from seasons/99.toml (spec rule 4.8.1.1);
# - the app reaches the browsers only through the HTTPS edge, so its cookies behave as in production;
# - the app exports its telemetry to the local Grafana, every span tagged with the run, `e2e.run`;
# - on exit, however the run ends, the app and the edge are removed and the database is dropped;
#   after a failure, their logs are printed first.
#
# One run at a time: a second run removes the first one's app and drops its database.
#
# Expects the test image `gold-ballot-test` and a running compose Postgres and Grafana; `just e2e` provides them.
# Arguments go to `playwright test`, such as `--project=webkit-360` or a file under frontend/e2e.
set -euo pipefail

cd "$(dirname "$0")/.."
compose=(docker compose --profile e2e)
database=gold_ballot_e2e
# The run's start, in seconds since the epoch, names it; one run at a time keeps it unique.
E2E_RUN=$(date +%s)
export E2E_RUN

remove_run() {
    "${compose[@]}" rm --stop --force app edge >/dev/null 2>&1 || true
    docker compose exec --no-TTY postgres dropdb --username=gold_ballot --if-exists "$database" || true
}

end_run() {
    local status=$?
    if ((status != 0)); then
        "${compose[@]}" logs --no-color app edge || true
    fi
    remove_run
}
trap end_run EXIT

remove_run
docker compose exec --no-TTY postgres createdb --username=gold_ballot "$database"
"${compose[@]}" up --detach app edge
# The app migrates the database as it starts, and the import needs every table: wait until each migration is recorded.
migrations=$(find crates/adapters/migrations -name '*.sql' | wc -l)
applied() {
    docker compose exec --no-TTY postgres psql --username=gold_ballot --dbname="$database" --tuples-only --no-align \
        --command='SELECT count(*) FROM _sqlx_migrations WHERE success' 2>/dev/null || echo 0
}
deadline=$((SECONDS + 60))
until (($(applied) == migrations)); do
    if ((SECONDS > deadline)); then
        echo "the app did not migrate $database within a minute" >&2
        exit 1
    fi
    sleep 0.5
done
"${compose[@]}" run --rm --no-deps --volume "$PWD/seasons:/seasons:ro" app import /seasons/99.toml --apply
# As the caller's user, so the reports it writes under frontend/ stay theirs.
"${compose[@]}" run --rm --user "$(id -u):$(id -g)" playwright "$@"
