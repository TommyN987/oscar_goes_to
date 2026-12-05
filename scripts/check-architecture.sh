#!/usr/bin/env bash
# Asserts the architecture rules a script can check: the workspace layout, the dependency rules of the
# hexagonal crates, the import's absence from HTTP, and the isolation of OpenTelemetry
# (spec rules 2.1.1, 2.1.2, 3.3.5 and 2.7.1).
set -euo pipefail

failed=0

# Every crate a workspace member depends on at run time, directly or transitively.
dependencies_of() {
    cargo tree --locked --package "$1" --edges normal --prefix none --format '{p}' |
        awk '{ print $1 }' | sort -u | grep -vx "$1" || true
}

workspace_members=$(cargo tree --locked --workspace --depth 0 --prefix none --format '{p}' | awk 'NF { print $1 }' | sort -u | xargs)
if [[ "$workspace_members" != "adapters application domain" ]]; then
    echo "The workspace must hold exactly the crates domain, application and adapters; found: $workspace_members"
    failed=1
fi

# The folders beside the workspace: the SPA, the season files and the documentation.
for folder in frontend seasons docs; do
    if [[ ! -d "$folder" ]]; then
        echo "The repository must have the folder $folder/ at its root (spec rule 2.1.1)."
        failed=1
    fi
done

# The season import is a command of the binary only: no route may reach it (spec rule 3.3.5).
if grep --recursive --quiet --extended-regexp 'season_import|import_command|import_season|SeasonStore' crates/adapters/src/http; then
    echo "crates/adapters/src/http names the season import, which only the command line may run (spec rule 3.3.5)."
    failed=1
fi

# domain: no IO, async runtime or serialization. It is an allow-list, so a new dependency is a decision.
# thiserror derives Display and Error for error types; the other five are what its derive macro is built from.
domain_allowed="thiserror
thiserror-impl
proc-macro2
quote
syn
unicode-ident"
for dependency in $(dependencies_of domain); do
    if ! grep -qx "$dependency" <<<"$domain_allowed"; then
        echo "domain must not depend on '$dependency'. Allow it in $0 only if it does no IO, async or serialization."
        failed=1
    fi
done

# application: no HTTP and no SQL.
application_forbidden="axum axum-core hyper http tower tower-http reqwest sqlx sqlx-core tokio-postgres postgres diesel"
application_dependencies=$(dependencies_of application)
for dependency in $application_forbidden; do
    if grep -qx "$dependency" <<<"$application_dependencies"; then
        echo "application must not depend on the HTTP or SQL crate '$dependency'."
        failed=1
    fi
done

# OpenTelemetry types stay in one module, so an upgrade of those crates touches one file.
readonly TELEMETRY_MODULE="crates/adapters/src/telemetry.rs"
otel_outside_its_module=$(grep --recursive --line-number --include='*.rs' 'opentelemetry' crates | grep --invert-match "^$TELEMETRY_MODULE:" || true)
if [[ -n "$otel_outside_its_module" ]]; then
    echo "Only $TELEMETRY_MODULE may name OpenTelemetry; found:"
    echo "$otel_outside_its_module"
    failed=1
fi

exit "$failed"
