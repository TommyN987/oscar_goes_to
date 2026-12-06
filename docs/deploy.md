# Deploy

How The Gold Ballot reaches Cloud Run, how to roll it back, and what was measured at M0.
The rules are in [package 2 of the specification](spec/2-foundation.md), sections 2.5 and 2.8.

## How a deploy happens

A merge to `main` runs `.github/workflows/deploy.yml`, in two jobs.

1. The `release` job builds the release image and smoke-tests that image (`just smoke-image`).
2. It authenticates to Google Cloud without a stored key, through workload identity federation.
3. It pushes the image to Artifact Registry, tagged with the commit, and hands on the digest the push produced (`just push-image`).
4. The `deploy` job deploys that digest and sends it all traffic (`just deploy`).
   `just deploy` refuses a reference that is not pinned by its digest alone, so no tag is ever deployed (spec rule 3.4.3).

The runner's Docker pushes an OCI image index, which lists the linux/amd64 image and a build attestation.
The workflow deploys the index's digest; Cloud Run resolves it to the image and records that image's digest on the revision.
So `gcloud run revisions describe` shows a digest other than the one in the deploy log, and both name the same image:
the index's digest covers the digests it lists.

The service's settings live in the `deploy` recipe of the `justfile`:
region `europe-west1`, at most one instance, scale to zero, request-based billing, 256 MiB, first-generation environment.
The single instance also holds the app's rate limits in its memory (spec rule 6.5.3); a second one would let each client and session twice as far.
They take the client's address from the last `X-Forwarded-For` entry, which Cloud Run's own front end appends; a load balancer in front would append its own, and every client would share one budget.
The recipe also mounts five secrets as environment variables, so the service definition holds no secret value:

- `database-url` as `DATABASE_URL`;
- `otlp-endpoint` and `otlp-headers` as `OTEL_EXPORTER_OTLP_ENDPOINT` and `OTEL_EXPORTER_OTLP_HEADERS`;
- `google-client-secret` as `GOOGLE_CLIENT_SECRET`;
- `admin-emails` as `ADMIN_EMAILS`.

It sets two plain variables with `--update-env-vars`, which keeps a variable set by hand:
`CANONICAL_ORIGIN`, the service's primary URL, and `GOOGLE_CLIENT_ID`, the OAuth client's public ID.
Cloud Run also answers on a second URL; the app refuses every mutation from it (spec rule 3.2.6).
A sign-in started there fails too: Google returns to the primary URL, where the attempt's cookie is missing. Plan item P7.1 redirects that host.

Cloud Run reads a secret into an environment variable each time an instance starts, not once per revision.
So `just deploy` pins each mount to the secret's newest version number when it runs, never to `latest`.
A new version therefore takes effect with the next deploy and not before, even after a cold start (spec rules 1.6.3 and 3.3.4),
and `just rollback` brings back the values its revision had.
`just check-deploy` runs the recipe against a stand-in `gcloud` and fails if a mount is not pinned.

To change the admins, add a version, typing the addresses separated by commas and ending with Ctrl-D:

```sh
gcloud secrets versions add admin-emails --data-file=-
```

The app trims each entry, so the line's newline does no harm, and the addresses stay out of the shell's history.
Then run the deploy workflow by hand, from the Actions tab or with `gh workflow run deploy.yml --ref main`.

Each new revision connects to Neon and applies pending migrations before it serves.
If that fails, the revision never becomes ready and the previous one keeps serving.

A deploy never changes who may call the service.

## Telemetry

The service exports traces, logs and metrics to Grafana Cloud over OTLP, in batches from background threads.
Cloud Run pauses background work between requests, so a lone request's trace appears with the next request,
or when the instance stops, which is at most 15 minutes later.
On SIGTERM the server finishes the requests in flight and exports what is still in memory.

To see telemetry at once while debugging, make the service export before each response, at the price of one export per request:

```sh
gcloud run services update gold-ballot --region=europe-west1 --update-env-vars=TELEMETRY_FLUSH_EACH_REQUEST=true
```

The setting survives deploys; remove it with `--remove-env-vars=TELEMETRY_FLUSH_EACH_REQUEST`.

A failed export never fails a request. It prints an error with the target `opentelemetry_sdk` in the service's logs in Google Cloud.

## Deploy freeze

From 8 to 15 March 2027 a merge does not deploy (`scripts/deploy-freeze.sh`, in Central European Time).
During the freeze, start the Deploy workflow by hand from the Actions tab; a manual run always deploys.

## Import a season

A season reaches production through the **Import a season** workflow, started by hand from the Actions tab
with the ceremony number; it imports `seasons/<number>.toml` (spec rule 4.1.8).

1. It builds the release image from `main`, with the season files of that commit, and pushes it as the package `gold-ballot-import`,
   whose newest five images are kept apart from the service's.
2. It points the Cloud Run job `gold-ballot-import` at that image and runs a dry run, whose report the step's log shows.
3. The apply waits for approval of the environment `production-import`, whose reviewer is Tommy. Read the dry run, then approve.
   Tick `force` when starting the workflow only to let the apply delete the picks and results that removals in use name.

The job reads `DATABASE_URL` from Secret Manager, pinned to the version current at the run, as the service does; the URL never reaches GitHub.
The workflow never deploys the service and ignores the freeze, so a lock-instant change can be imported in ceremony week (spec rule 4.1.9).
An import refuses a database whose applied migrations are not exactly its build's.
If the build has one the database lacks, deploy first, and the service applies it as it starts.
If a deploy migrated the database while the apply awaited approval, start the workflow again.

The dry run's report describes the database when it ran. A pick made before the apply is approved is in no report,
and a forced apply deletes it all the same if a removal names it; re-running only the apply job reuses the old dry run.
A third run started while one runs and one waits replaces the waiting one: GitHub keeps one waiting run per group.

`just import-production <image by digest> <ceremony> [--apply [--force]]` does steps 2 and 3 by hand.
It needs `gcloud` logged in with the rights of `github-deploy`.

## Roll back

```sh
just rollback
```

This sends all traffic to the revision created before the one now serving.
It moves code, not schema: migrations are forward-only, so the older code must tolerate the newer schema.
The next deploy sends traffic to the newest revision again.

It needs `gcloud` logged in as a project owner, with the project as gcloud's configured project.

## One-time setup

`scripts/bootstrap-gcp.sh` creates everything on the Google Cloud side and can be re-run safely:

- the APIs: Cloud Run, Artifact Registry, IAM, IAM Credentials, Security Token Service, Secret Manager
- an image repository that keeps the newest five images of each package, the service's and the import's, to stay inside the free 0.5 GB
- `gold-ballot-run`, the account the app runs as; its only permission is to read the secrets below
- the secret `database-url`, stored in `europe-west1`: Neon's direct connection string, read from `NEON_DATABASE_URL` in the environment or in `.env`.
  The app uses the direct string, not the pooled one: its pool holds at most five connections, and migrations need a direct connection.
- the secrets `otlp-endpoint` and `otlp-headers`, read from `GRAFANA_OTLP_ENDPOINT` and `GRAFANA_OTLP_HEADERS`.
  Grafana Cloud shows both values for a stack under Connections, OpenTelemetry (OTLP):
  the endpoint looks like `https://otlp-gateway-<region>.grafana.net/otlp`, and the header like `Authorization=Basic <token>`.
- the secret `google-client-secret`, read from `GOOGLE_OAUTH_CLIENT_SECRET`: the secret of the OAuth client in [Google sign-in](#google-sign-in).
- the secret `admin-emails`, read from `PRODUCTION_ADMIN_EMAILS`: the admins' emails, separated by commas.
- `github-deploy`, the account GitHub deploys as: it may push images, deploy revisions and the import job, run them as
  `gold-ballot-run`, read the secrets' version numbers but not their values, and read the project's logs, where the import job's report is
- an identity pool that lets only workflows on `main` of this repository act as `github-deploy`

The settings' names are not the app's, so a value in `.env` never reaches `just dev`, which signs in through fake identity.
A secret that already exists is left alone. To change one, add a version: `gcloud secrets versions add <name> --data-file=-`.

It prints three values, stored as GitHub Actions variables:
`GCP_PROJECT_ID`, `GCP_WORKLOAD_IDENTITY_PROVIDER` and `GCP_DEPLOY_SERVICE_ACCOUNT`.

On the GitHub side, the environment `production-import` has Tommy as its required reviewer, so the import's apply waits for him.
Without it GitHub would create the environment on the first run, with no reviewer, and the apply would not wait; Tommy created it on 2026-12-06.

The first revision was deployed by hand on 2026-11-18, with `just smoke-image`, `just push-image` and `just deploy`.

### Google sign-in

The OAuth client lives in Google Auth Platform, in the same project, and was set up by Tommy on 2026-12-04:

- **Audience:** External, published to production, so any Google account can sign in (spec rule 3.1.8).
- **Branding:** the app name "The Gold Ballot", the service's primary URL as home page and authorized domain, and `/privacy` as privacy policy.
  Without brand verification Google shows users the domain, not the name. Verification needs a domain Tommy owns,
  so it becomes possible with P7.1, where it is Tommy's choice: no rule asks for it.
  A logo would require verification, so there is none.
- **Data Access:** `openid`, `email` and `profile`, all three non-sensitive, so publishing needs no verification.
- **Clients:** one Web application client, whose only redirect URI is `https://gold-ballot-fb6vzzp42a-ew.a.run.app/api/session/sign-in/callback`.
  Its ID is in the `justfile`, and its secret in Secret Manager.

### Public access

A new Cloud Run service is private: it answers only callers that Google has authenticated and that hold the invoker role.
The project's organization forbids granting that role to everyone, so the owner opens the service by turning the invoker check off, once:

```sh
gcloud run services update gold-ballot --region=europe-west1 --no-invoker-iam-check
```

Done on 2026-11-18; the service has answered the public since.

## Repository and account settings (rules 2.1.4, 2.1.5, 2.5.4 and 2.5.6)

Read from the GitHub API on 2026-11-20:

- `main` takes changes only through pull requests, with no approval required.
  The checks `rust`, `frontend`, `contract` and `image` must pass on an up-to-date branch.
  The rule binds administrators too, and force pushes and deletion are off.
- Secret scanning and push protection are on.
  Push protection stops a token only when it has the format of a provider GitHub knows.
  A made-up value committed to `.env.example` on 2026-11-20 was pushed and merged without a block or an alert.

Reported by Tommy on 2026-11-20:

- A push straight to `main` was rejected.
- The Neon project is in AWS Europe Central 1 (Frankfurt).
- The €1 billing alert exists.

The `supply-chain` check joined the required checks later that day.

## M0 measurements (rule 2.8.3)

| What | Value | Measured |
|---|---|---|
| CI duration, cold caches | 53 s wall clock; the slowest job, `frontend`, took 48 s | 2026-11-18, the first run on pull request 1 |
| Rollback | 15 s for `just rollback` | 2026-11-18, rehearsed from revision 2 to revision 1 |
| Cold start, no database | 0.77 s for the first request after 17 idle minutes, of which Cloud Run logged 0.17 s in the service; warm requests took 0.17–0.27 s | 2026-11-18, from Tommy's machine, with an authenticated request |
| Cold start, waking Neon | 1.26 s for the first readiness request after 17 idle minutes: the container starts, connects to a suspended Neon, checks migrations and runs a query; warm requests took 0.15–0.22 s | 2026-11-18 23:06 UTC, from Tommy's machine, revision 5, before telemetry was added |
| Cold start, with telemetry | 1.88 s for the same request on revision 6, which also starts the telemetry exporters; warm requests took 0.09–0.20 s | 2026-11-19 00:25 UTC, from Tommy's machine |
| CI duration, full M0 | 2 min 36 s on the telemetry pull request; 6 min 31 s on the first `main` run after it, with a cold dependency cache | 2026-11-18 |

Each cold start is one sample, so the differences between them include the variation in Neon's wake-up time.
Rule 6.4.6 allows 5 s, so no keep-warm ping is adopted.
