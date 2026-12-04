#!/usr/bin/env bash
# Runs `just push-image` and `just deploy` against stand-in `docker` and `gcloud` commands that only record their calls,
# and fails unless:
# - push-image prints the digest the push produced, and nothing else (spec rule 3.4.3);
# - deploy refuses any reference but a digest before it calls gcloud, and the workflow deploys only the release job's
#   digest (spec rule 3.4.3);
# - deploy pins every secret to the version current when it runs, so a new version takes effect with the next deploy
#   and not at an instance's start (spec rule 3.3.4);
# - deploy stops before creating a revision when a secret's version cannot be read.
set -euo pipefail

cd "$(dirname "$0")/.."

readonly REPOSITORY="europe-west1-docker.pkg.dev/project/gold-ballot/gold-ballot"
readonly DIGEST="sha256:$(printf '0%.0s' {1..63})1"
readonly WORKFLOW=".github/workflows/deploy.yml"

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
    CALLS="$calls" PATH="$stand_ins:$PATH" just "$@" 2>/dev/null
}
deploy_call() { grep '^gcloud run deploy ' "$calls" || true; }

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

if ((failures > 0)); then
    echo "$failures check(s) of the deploy recipes failed."
    exit 1
fi
echo "The deploy recipes pass every check."
