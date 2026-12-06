#!/usr/bin/env bash
# Runs `just push-image` and `just deploy` against stand-in `docker` and `gcloud` commands that only record their calls,
# and fails unless:
# - push-image prints the digest the push produced, and nothing else (spec rule 3.4.3);
# - deploy refuses any reference but a digest before it calls gcloud, and the workflow deploys only the release job's
#   digest (spec rule 3.4.3);
# - deploy pins every secret to the version current when it runs, so a new version takes effect with the next deploy
#   and not at an instance's start (spec rule 3.3.4);
# - deploy stops before creating a revision when a secret's version cannot be read;
# - import-production runs the season import as a Cloud Run job, on a digest, with the database URL pinned like the
#   service's, never touching the service (spec rules 4.1.8 and 4.1.9); it refuses anything but a dry run, an apply
#   or a forced apply of a numbered season, prints the report of the execution it started to its last line, and fails
#   when that execution fails or its report does not arrive;
# - the import workflow dry-runs first, and applies only in the environment that waits for Tommy's approval.
set -euo pipefail

cd "$(dirname "$0")/.."

readonly REPOSITORY="europe-west1-docker.pkg.dev/project/gold-ballot/gold-ballot"
readonly DIGEST="sha256:$(printf '0%.0s' {1..63})1"
readonly WORKFLOW=".github/workflows/deploy.yml"
readonly IMPORT_WORKFLOW=".github/workflows/import.yml"

stand_ins=$(mktemp --directory)
trap 'rm -rf "$stand_ins"' EXIT
calls="$stand_ins/calls"

# The stand-in gcloud gives each secret its own version number, so a secret mounted at another's version shows.
# A secret named in GCLOUD_UNREADABLE_SECRET has no readable version.
cat >"$stand_ins/gcloud" <<'STAND_IN'
#!/usr/bin/env bash
echo "gcloud $*" >>"$CALLS"
case "$*" in
config\ get-value\ project) echo project ;;
secrets\ versions\ describe\ latest\ *)
    secret=$(sed --quiet 's/.*--secret=\([^ ]*\).*/\1/p' <<<"$*")
    [[ "$secret" == "${GCLOUD_UNREADABLE_SECRET:-}" ]] && exit 1
    case "$secret" in
    database-url) echo 11 ;;
    otlp-endpoint) echo 12 ;;
    otlp-headers) echo 13 ;;
    google-client-secret) echo 14 ;;
    admin-emails) echo 15 ;;
    *) exit 1 ;;
    esac
    ;;
# The job's execution `gold-ballot-import-x7k2p` ends at once; an older one, `gold-ballot-import-old`, logged a dry run.
run\ jobs\ execute\ *--async*--format=value\(metadata.name\)*) echo gold-ballot-import-x7k2p ;;
run\ jobs\ executions\ describe\ gold-ballot-import-x7k2p\ *status.completionTime*) echo 2026-12-06T01:00:00Z ;;
run\ jobs\ executions\ describe\ gold-ballot-import-x7k2p\ *status.succeededCount*)
    [[ -n "${GCLOUD_FAILED_EXECUTION:-}" ]] || echo 1
    ;;
logging\ read\ *)
    [[ -z "${GCLOUD_NO_LOGS:-}" ]] || exit 0
    [[ "$*" == *'labels."run.googleapis.com/execution_name"="gold-ballot-import-x7k2p"'* &&
        "$*" == *'logName:"run.googleapis.com%2Fstdout"'* && "$*" == *'logName:"run.googleapis.com%2Fstderr"'* ]] ||
        exit 0
    echo 'Season 99 is new. It locks at 2027-03-14T23:00:00Z.'
    if [[ -n "${GCLOUD_FAILED_EXECUTION:-}" ]]; then
        printf '%s\n' 'Nothing was written: the removals above delete picks or results.' 'gold-ballot: refused: the removals above delete picks or results'
    else
        echo 'Written.'
    fi
    ;;
esac
STAND_IN
# The stand-in docker lists a sibling repository's digest first, as a runner that built the test image would.
cat >"$stand_ins/docker" <<STAND_IN
#!/usr/bin/env bash
echo "docker \$*" >>"\$CALLS"
if [[ "\$1" == inspect ]]; then
    printf '%s\n' "$REPOSITORY-test@sha256:$(printf 'f%.0s' {1..64})" "$REPOSITORY@$DIGEST"
fi
STAND_IN
chmod +x "$stand_ins/gcloud" "$stand_ins/docker"

failures=0
fail() {
    echo "FAILED: $1"
    failures=$((failures + 1))
}
run() {
    : >"$calls"
    CALLS="$calls" PATH="$stand_ins:$PATH" IMPORT_POLL_SECONDS=0 just "$@" 2>/dev/null
}
deploy_call() { grep '^gcloud run deploy ' "$calls" || true; }
job_call() { grep '^gcloud run jobs deploy ' "$calls" || true; }

# Rule 3.4.3: push-image prints the reference by digest of the repository it pushed to, and nothing else.
pushed=$(run push-image "$REPOSITORY:commit") || fail "rule 3.4.3: push-image failed"
[[ "$pushed" == "$REPOSITORY@$DIGEST" ]] || fail "rule 3.4.3: push-image printed '$pushed', not the pushed digest"

# Rule 3.4.3: deploy refuses every reference but a digest, before it calls gcloud.
for refused in "$REPOSITORY:commit" "$REPOSITORY:commit@$DIGEST" "$REPOSITORY@sha256:abc" "$REPOSITORY@$DIGEST; true" ""; do
    if run deploy "$refused" >/dev/null || [[ -s "$calls" ]]; then
        fail "rule 3.4.3: deploy accepted '$refused', or called gcloud for it"
    fi
done

# Rule 3.4.3: the workflow's one deploy takes the digest the release job's push printed.
grep --quiet --fixed-strings 'image: ${{ steps.push.outputs.image }}' "$WORKFLOW" &&
    grep --quiet --fixed-strings 'image=$(just push-image "$IMAGE_REF")' "$WORKFLOW" &&
    grep --quiet --fixed-strings 'IMAGE: ${{ needs.release.outputs.image }}' "$WORKFLOW" &&
    [[ $(grep --count 'just deploy' "$WORKFLOW") == 1 ]] &&
    grep --quiet --fixed-strings 'run: just deploy "$IMAGE"' "$WORKFLOW" ||
    fail "rule 3.4.3: the workflow does not deploy only the digest the release job pushed"

# Rules 3.4.3 and 3.3.4: a digest is deployed, with each secret at the version current now.
run deploy "$REPOSITORY@$DIGEST" >/dev/null || fail "rule 3.4.3: deploy refused a digest"
deployed=$(deploy_call)
[[ "$deployed" == *" --image=$REPOSITORY@$DIGEST "* ]] || fail "rule 3.4.3: deploy did not pass the digest: $deployed"
expected_secrets="DATABASE_URL=database-url:11,OTEL_EXPORTER_OTLP_ENDPOINT=otlp-endpoint:12,OTEL_EXPORTER_OTLP_HEADERS=otlp-headers:13,GOOGLE_CLIENT_SECRET=google-client-secret:14,ADMIN_EMAILS=admin-emails:15"
[[ "$deployed" == *" --set-secrets=$expected_secrets "* ]] ||
    fail "rule 3.3.4: deploy did not pin each secret to its current version: $deployed"
grep --quiet '^gcloud run services update-traffic ' "$calls" || fail "deploy did not move traffic to the new revision"

# A secret whose version cannot be read stops the deploy before a revision is created.
for secret in database-url admin-emails; do
    if GCLOUD_UNREADABLE_SECRET=$secret run deploy "$REPOSITORY@$DIGEST" >/dev/null || [[ -n "$(deploy_call)" ]]; then
        fail "deploy created a revision without a readable version of $secret"
    fi
done

# Rules 4.1.8 and 4.1.9: the import refuses anything but a digest, a ceremony number and a known mode, before gcloud.
for refused in "$REPOSITORY:commit 99" "$REPOSITORY@$DIGEST 99th" "$REPOSITORY@$DIGEST ../99" "$REPOSITORY@$DIGEST 99 --force" \
    "$REPOSITORY@$DIGEST 99 --apply --force --apply" "$REPOSITORY@$DIGEST 99 --apply,--force" "$REPOSITORY@$DIGEST"; do
    # shellcheck disable=SC2086 # Each case is a list of arguments.
    if run import-production $refused >/dev/null || [[ -s "$calls" ]]; then
        fail "rule 4.1.8: import-production accepted '$refused', or called gcloud for it"
    fi
done

# Rules 4.1.8 and 4.1.9: each mode runs the job on the digest, with the database URL pinned, and prints its report.
for mode in "" "--apply" "--apply --force"; do
    # shellcheck disable=SC2086 # An empty mode is no argument.
    report=$(run import-production "$REPOSITORY@$DIGEST" 99 $mode) || fail "rule 4.1.8: import-production '$mode' failed"
    job=$(job_call)
    expected_args="import,/app/seasons/99.toml${mode:+,${mode// /,}}"
    [[ "$job" == *" --image=$REPOSITORY@$DIGEST "* && "$job" == *" --args=$expected_args "* ]] ||
        fail "rule 4.1.8: import-production '$mode' did not set the job's image and arguments: $job"
    [[ "$job" == *" --set-secrets=DATABASE_URL=database-url:11 "* ]] ||
        fail "rule 4.1.8: import-production '$mode' did not pin the database URL: $job"
    grep --quiet '^gcloud run jobs executions describe gold-ballot-import-x7k2p .*status.succeededCount' "$calls" ||
        fail "rule 4.1.8: import-production '$mode' did not read how the execution it started ended"
    if grep --quiet -e '^gcloud run deploy ' -e '^gcloud run services ' "$calls"; then
        fail "rule 4.1.9: import-production '$mode' touched the service"
    fi
    [[ "$report" == *"Season 99 is new."*"Written."* ]] ||
        fail "rule 4.1.8: import-production '$mode' did not print the execution's report: $report"
done

# A job that fails fails the recipe, after its report.
if report=$(GCLOUD_FAILED_EXECUTION=1 run import-production "$REPOSITORY@$DIGEST" 99 --apply); then
    fail "rule 4.1.8: import-production succeeded where the job failed"
fi
[[ "$report" == *"Season 99 is new."*"gold-ballot: refused"* ]] || fail "rule 4.1.8: a failed job's report was not printed: $report"

# A report that never reaches Cloud Logging fails the recipe, though the job succeeded.
if GCLOUD_NO_LOGS=1 run import-production "$REPOSITORY@$DIGEST" 99 >/dev/null; then
    fail "rule 4.1.8: import-production succeeded without printing the job's report"
fi

# Rule 4.1.8: without a readable database URL, no job runs.
if GCLOUD_UNREADABLE_SECRET=database-url run import-production "$REPOSITORY@$DIGEST" 99 >/dev/null || [[ -n "$(job_call)" ]]; then
    fail "rule 4.1.8: import-production ran the job without a readable version of database-url"
fi

# Rules 4.1.8 and 4.1.9: the workflow dry-runs, then applies behind the approval, and never deploys or waits on the freeze.
grep --quiet --fixed-strings 'run: just import-production "$IMAGE" "$CEREMONY"' "$IMPORT_WORKFLOW" &&
    grep --quiet --fixed-strings 'environment: production-import' "$IMPORT_WORKFLOW" &&
    [[ $(grep --count 'environment:' "$IMPORT_WORKFLOW") == 1 ]] &&
    grep --quiet --fixed-strings 'needs: [release, dry-run]' "$IMPORT_WORKFLOW" &&
    ! grep --quiet -e 'just deploy' -e 'deploy-freeze' "$IMPORT_WORKFLOW" ||
    fail "rules 4.1.8 and 4.1.9: the import workflow does not dry-run, then apply behind the approval, without deploying"

if ((failures > 0)); then
    echo "$failures check(s) of the deploy recipes failed."
    exit 1
fi
echo "The deploy recipes pass every check."
