#!/usr/bin/env bash
# Imports seasons/<ceremony>.toml into the production database as the Cloud Run job IMPORT_JOB, on an image already in
# the registry, and prints the job's report (spec rules 4.1.8 and 4.1.9). Run it through `just import-production`.
#
# Guarantees:
# - only a dry run, `--apply` or `--apply --force` of a numbered season runs; anything else stops before gcloud;
# - the job reads the database URL from Secret Manager, pinned to the version current now; the URL never passes here;
# - the service is never touched: no revision, no traffic, so neither a deploy nor the freeze stands in the way;
# - the report printed is that of the execution this run started, read to its last line: the import's closing line,
#   or the binary's error on stderr; the script fails when the execution fails or its report does not arrive.
set -euo pipefail

: "${IMPORT_JOB:?}" "${REGION:?}" "${RUNTIME_ACCOUNT:?}" "${DATABASE_URL_SECRET:?}"
image=$1 ceremony=$2
shift 2
if [[ ! "$ceremony" =~ ^[0-9]+$ ]] || [[ ! "$*" =~ ^(|--apply|--apply\ --force)$ ]]; then
    echo "usage: just import-production <image by digest> <ceremony number> [--apply [--force]]" >&2
    exit 1
fi
poll_seconds=${IMPORT_POLL_SECONDS:-5}

arguments="import,/app/seasons/$ceremony.toml"
for flag in "$@"; do arguments+=",$flag"; done
project=$(gcloud config get-value project)
database_url=$(scripts/pinned-secret.sh "$DATABASE_URL_SECRET")
gcloud run jobs deploy "$IMPORT_JOB" \
    --image="$image" \
    --region="$REGION" \
    --service-account="$RUNTIME_ACCOUNT@$project.iam.gserviceaccount.com" \
    --tasks=1 \
    --max-retries=0 \
    --task-timeout=10m \
    --args="$arguments" \
    --set-secrets=DATABASE_URL="$database_url" \
    --quiet

execution=$(gcloud run jobs execute "$IMPORT_JOB" --region="$REGION" --async --format='value(metadata.name)')
if [[ -z "$execution" ]]; then
    echo "The job $IMPORT_JOB started no execution." >&2
    exit 1
fi
described() {
    gcloud run jobs executions describe "$execution" --region="$REGION" --format="value($1)"
}
completed=""
for _ in {1..240}; do
    completed=$(described status.completionTime)
    [[ -n "$completed" ]] && break
    sleep "$poll_seconds"
done
if [[ -z "$completed" ]]; then
    echo "The execution $execution did not end in time." >&2
    exit 1
fi
succeeded=$(described status.succeededCount)

# The import's closing lines are those of `report_text` in crates/adapters/src/import_command.rs;
# every failure of the binary ends with its error on stderr, prefixed `gold-ballot: `.
if [[ "$succeeded" == 1 ]]; then
    last_line='^(Written\.|Nothing to write\.|Dry run: nothing was written\.)'
else
    last_line='^gold-ballot: '
fi
# The report reaches Cloud Logging some seconds after the execution ends: read it until its last line is in.
filter="resource.type=\"cloud_run_job\" AND resource.labels.job_name=\"$IMPORT_JOB\""
filter+=" AND labels.\"run.googleapis.com/execution_name\"=\"$execution\""
filter+=' AND (logName:"run.googleapis.com%2Fstdout" OR logName:"run.googleapis.com%2Fstderr")'
report=""
for _ in {1..24}; do
    report=$(gcloud logging read "$filter" --order=asc --freshness=1d --format='value(textPayload)')
    grep --quiet --extended-regexp "$last_line" <<<"$report" && break
    sleep "$poll_seconds"
done
printf '%s\n' "$report"
if ! grep --quiet --extended-regexp "$last_line" <<<"$report"; then
    echo "The report of $execution did not reach Cloud Logging in full; read it in the console." >&2
    exit 1
fi
if [[ "$succeeded" != 1 ]]; then
    echo "The execution $execution failed." >&2
    exit 1
fi
