#!/usr/bin/env bash
# Prints `secret:version` for the version of the secret current now, for `--set-secrets`, or fails if no version
# can be read. Cloud Run reads a secret into an environment variable when an instance or a task starts, so `latest`
# would take up a new version at the next start; a pinned version takes effect with the deploy or the job update
# that carries it (spec rule 3.3.4).
set -euo pipefail

secret=$1
version=$(gcloud secrets versions describe latest --secret="$secret" --format='value(name.basename())')
if [[ ! "$version" =~ ^[0-9]+$ ]]; then
    echo "No readable version of the secret $secret." >&2
    exit 1
fi
printf '%s:%s' "$secret" "$version"
