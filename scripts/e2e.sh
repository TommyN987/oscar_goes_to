#!/usr/bin/env bash
# Runs the end-to-end suite in frontend/e2e against the test image, in Chromium, Firefox and WebKit (spec rules 2.3.4 and 6.2.2),
# then reads the run's telemetry back from the local Grafana (spec rules 2.7.2, 2.7.6 and 6.5.6).
#
# Guarantees:
# - each run starts on a database of its own, `gold_ballot_e2e`, beside the developer's, holding only the 99th season,
#   which the image's own `import` writes, as production's import does (spec rule 4.8.1.1);
# - the suite meets the 99th in three phases, in order, and runs only each phase's tests (`frontend/e2e/support.ts`):
#   Upcoming, from seasons/99.toml; Open, with the 98th fixture's nominees and a lock 30 days after the run starts,
#   as the nominations will add them; Locked, the same with a lock a day before the run. The 98th and the 99th share
#   their 24 category keys, and each lock is set from the run's own day, so the suite never ages;
# - the app reaches the browsers only through the HTTPS edge, so its cookies behave as in production;
# - the app exports its telemetry to the local Grafana, every span tagged with the run, `e2e.run`;
# - on exit, however the run ends, the app and the edge are removed, the database is dropped and the written seasons
#   are deleted; after a failure, the app's and the edge's logs are printed first.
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
seasons=$(mktemp --directory)
chmod 755 "$seasons"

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
    rm --recursive --force "$seasons"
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

# Applies `from`/99.toml through the image's own import; a season file is named for its ceremony.
import_the_99th() {
    local from=$1
    "${compose[@]}" run --rm --no-deps --volume "$from:/seasons:ro" app import /seasons/99.toml --apply
}

# Writes the 99th with the 98th fixture's nominees, locking at `lock`, as 99.toml in the run's folder `phase`,
# and prints that folder.
write_99th_with_nominees() {
    local lock=$1 phase=$2
    local folder="$seasons/$phase"
    mkdir --mode=755 "$folder"
    sed --expression='s/^ceremony = 98$/ceremony = 99/' --expression="s/^lock = .*/lock = $lock/" \
        crates/adapters/tests/fixtures/98.toml >"$folder/99.toml"
    chmod 644 "$folder/99.toml"
    if ! grep --quiet --line-regexp 'ceremony = 99' "$folder/99.toml" ||
        ! grep --quiet --line-regexp "lock = $lock" "$folder/99.toml"; then
        echo "the 98th fixture no longer has the lines the run rewrites into the 99th" >&2
        exit 1
    fi
    echo "$folder"
}

# Runs the tests of `phase` (`frontend/e2e/support.ts`) with the run's arguments,
# as the caller's user, so the reports it writes under frontend/ stay theirs.
# A run that chooses its own tests may hold none of a phase, which is no failure; a whole run must find some in each.
run_phase() {
    local phase=$1
    shift
    local chosen=()
    if (($# > 0)); then
        chosen=(--pass-with-no-tests)
    fi
    E2E_PHASE=$phase "${compose[@]}" run --rm --user "$(id -u):$(id -g)" playwright "${chosen[@]}" "$@"
}

import_the_99th "$PWD/seasons"
run_phase upcoming "$@"

# Each folder is assigned before its import, so a failed rewrite stops the run here (`set -e`).
open_99th=$(write_99th_with_nominees "$(date --utc --date='+30 days' +%Y-%m-%dT%H:%M:%SZ)" open)
import_the_99th "$open_99th"
run_phase open "$@"

locked_99th=$(write_99th_with_nominees "$(date --utc --date='-1 day' +%Y-%m-%dT%H:%M:%SZ)" locked)
import_the_99th "$locked_99th"
run_phase locked "$@"
