---
paths:
  - "justfile"
  - "Dockerfile"
  - "compose.yaml"
  - "scripts/**"
  - ".github/**"
  - "docs/deploy.md"
---

# Operations rules (spec package 2)

- Every CI check is a `just` recipe, and a workflow only calls recipes; `just ci` runs them all, so a local run and CI cannot drift apart.
  `just check` leaves out `smoke-image` and `e2e`, which build an image.
- The Cloud Run service's settings live in the `deploy` recipe. A deploy never changes who may call the service.
- `scripts/bootstrap-gcp.sh` is the record of everything created in Google Cloud. A new resource, role or secret goes into that script, which must stay safe to re-run; Tommy runs it.
- Runtime secrets live in Secret Manager and reach the service through `--set-secrets`. No secret value enters the repo, a workflow file or a log.
  Each is pinned to the version current at deploy, never `latest`, which Cloud Run would read again at each instance start; `just check-deploy` enforces it.
  A plain setting, such as `CANONICAL_ORIGIN`, reaches it through `--update-env-vars`.
- No workflow uses `pull_request_target`. Only the jobs of `deploy.yml` and `import.yml` that act in Google Cloud have `id-token: write`,
  and the identity pool lets only workflows on `main` act as `github-deploy`.
- A deploy takes an image by its digest alone, the one the release job's push produced; `just deploy` refuses anything else.
- A workflow pins every action GitHub does not own to a full commit SHA, with the version in a comment: `uses: owner/action@<sha> # v1.2.3`.
  SonarQube fails the pull request otherwise (`githubactions:S7637`). Dependabot moves the pins.
- The Dockerfile uses no BuildKit-only syntax, because Tommy's Docker has no `buildx`.
- Shell scripts are bash with `set -euo pipefail`, long flags, and a header comment that says what the script guarantees.
- A season reaches production only through the import workflow, `.github/workflows/import.yml`: a Cloud Run job, `gold-ballot-import`,
  runs the image built from `main` with its season files, a dry run first and the apply behind the environment `production-import`.
  It never deploys the service and ignores the freeze (spec rules 4.1.8 and 4.1.9); `just check-deploy` checks its recipe and workflow.
- `docs/deploy.md` describes how deploys work now. Update it in the same change as the recipe or script it describes.
