# registry

The Nerva package registry. People and companies sign in with Google, create organizations, and publish **contracts** (what the glossary calls interfaces) and **implementation packages** under their account's namespace. Anyone can browse and search. Published versions are immutable.

| Part | Where |
|---|---|
| API (Nerva, layers + composition root) | `usecase/`, `infra/`, `composition/`, `tests/` |
| Data rules (PL/pgSQL, Postgres 16) | `db/migrations`, tested by `db/tests/functions.sql` |
| Generic plumbing | three solutions adopted together (`[solutions]` in `nerva.toml`): `../../registry_items/solutions/api_shell` (the HTTP host, routes, failures), `postgres_storage` and `google_identity`; each one's `ARCHITECTURE.md` explains it and this app owns the files they copied; packages `../../registry_items/packages/postgres` (libpq FFI), `pg_calls` (SQL function calls), `google_sign_in` (ID token verification) |
| Web app (Vite, React, TypeScript) | `web/` |
| API description | `api/openapi.yaml` |

## Run

```
make -C services/registry start             # the same Tilt stack as below; `make -C services/registry stop` ends it
tilt up -f services/registry/Tiltfile      # Postgres in Docker (5433), migrations, API on 8080, registry-web on http://localhost:5173, the Nerva website on http://localhost:8765
make -C services/registry smoke            # fresh database, API in the background, end-to-end script
make -C services/registry test-package     # postgres package tests + SQL tests (resets the database)
make -C services/registry test-api         # check + pure tests of the service
make -C services/registry/web install typecheck test build
```

Needs Docker, `psql`, libpq, Rust, Node 20+ and Tilt. Your own Postgres is not touched.

API configuration (schema in `host/server.nrv`; sources: optional `app.env` file, then the environment, last wins; a bad value stops startup listing every problem, RFC-025): `PG_HOST` (127.0.0.1), `PG_PORT` (5433), `PG_USER` (postgres), `PG_PASSWORD` (registry), `PG_DBNAME` (registry), `PORT` (8080), `GOOGLE_CLIENT_ID` (required, no default: the API refuses to start without it), `GOOGLE_ALLOWED_DOMAIN` (empty: any verified Google account; a Workspace domain such as `example.com` restricts sign-in to it). Routes are listed in `api/openapi.yaml`; the base path is `/api/v1`, auth is `Authorization: Bearer <token>`.

## Run with Docker Compose

```
docker compose -f services/registry/compose.yaml up --build
```
For development use Compose Watch instead (`up` once, then `watch`; or just `watch`, it starts the stack):

```
docker compose -f services/registry/compose.yaml watch
```
Editing a `.nrv` file (or `nerva.toml`, `registry_items/packages/postgres`) syncs it into the API container and restarts it (about 2 s);
editing `web/src` rebuilds the web image; editing `language/` rebuilds the API image. The one-shot `migrate` service is not
watched: after adding a migration run `docker compose -f services/registry/compose.yaml run --rm migrate`.

Starts Postgres 16, applies the migrations, runs the Nerva API and serves the web app. Web: http://localhost:5173,
API: http://localhost:8080/api/v1/healthz. The web container (nginx) forwards `/api` to the API, so the browser uses one origin.

| Variable | Default | Meaning |
|---|---|---|
| `REGISTRY_DB_PASSWORD` | `registry` | Postgres password; change it before exposing anything |
| `REGISTRY_API_PORT` | `8080` | host port of the API |
| `REGISTRY_WEB_PORT` | `5173` | host port of the web app |

Ports are published on the host's loopback only and the database is not published at all. Data lives in the
`pgdata` volume; `docker compose -f services/registry/compose.yaml down -v` deletes it. The API binds `0.0.0.0` inside its
container (`HTTP_BIND`); outside a container it still binds `127.0.0.1`. Smoke test against the stack:
`REGISTRY_URL=http://127.0.0.1:8080 sh services/registry/scripts/smoke.sh`.

## Publishing and using packages from the CLI

A package has `[project] type = "package"` (or `contract`) and a `[package]` table in its `nerva.toml` (name, version, license, repository, keywords, ...) and optional `[dependencies]` entries like `mysql = "owner.mysql@0.1.0"` (a bare version is exact; `^0.1`, `>=1,<2` and so on are ranges, see RFC-015).

```
nerva registry add local http://127.0.0.1:8080   # registries have names: global in ~/.nerva/config.toml, or [registries] in nerva.toml
nerva registry default local
echo "$KEY" | nerva login                    # an API key from Settings, read from stdin and stored in ~/.nerva/credentials.toml (0600)
nerva package registry_items/packages/mysql                 # writes mysql-0.1.0.nrvpkg and prints its sha256
nerva publish registry_items/packages/mysql --owner=acme    # uploads this version (versions are immutable)
nerva fetch my-app                           # installs the archives into .nerva/deps (verified), uses nerva.lock if it still fits
nerva fetch my-app --update                  # resolves the ranges again
nerva build my-app --out=my-app-bin          # one executable; the dependencies are inside it
```
Publishing is only from the CLI (the web app has no Publish page). `--registry=<name|url>`, then `NERVA_REGISTRY`, then `default-registry`, then `http://127.0.0.1:8080` picks the registry; `NERVA_TOKEN` overrides the stored key (the smoke scripts use it). A dependency may name its registry: `redis = { ref = "owner.redis@^2", registry = "other" }` (RFC-052). Owners and publishers can withdraw a version on its page; `make -C services/registry cli-smoke` runs the whole cycle against a running stack, and `make -C services/registry tls-smoke` the HTTPS check.

HTTPS: the CLI trusts the public roots plus the PEM file in `NERVA_CA_BUNDLE`. Verified with a local nginx and a private CA (`tls-smoke`). Not verified: redirects, proxies, client certificates, TLS inside `http_serve` (terminate it in front).

Downloads: `GET .../versions/{v}/archive` counts once per signed-in user (the CLI sends `NERVA_TOKEN`); anonymous reads are not counted. Limit: any verified Google account can sign in, so many accounts can inflate a count until sign-in is rate limited; set `GOOGLE_ALLOWED_DOMAIN` to close that.

Verified (2026-12-07, Chrome against the Compose stack): as the owner the Item page shows "Withdraw this version"; clicking it shows the withdrawn banner and "Undo withdraw", the version leaves `/recent`, "Undo withdraw" brings the button and the version back; no console errors. Not looked at in a browser: the signed-out view (covered by the web tests only) and the Home page list.

## Solutions

A solution is its own kind of item, beside contracts and packages: `nerva publish` sends `[project] type = "solution"` to `/accounts/<owner>/solutions/<name>/versions` (tables `solutions` and `solution_versions`, migrations `0014_blueprint_kind.sql` and `0015_solution_kind.sql` (the rename)). Its files may include `ARCHITECTURE.md` (required, 422 without) and `SOLUTION.json`; contracts and packages refuse both. The registry keeps no dependency graph for a solution (its `[dependencies]` stay in its `nerva.toml`), and `nerva fetch` never resolves one: `nerva new my-app --from owner.name` (or `--from http://localhost:5173/<owner>/solutions/<name>`) reads solutions only.

The account page lists Solutions in their own section, and the page of a solution (`/<owner>/solutions/<name>`) shows the **Architecture** tab first (`ARCHITECTURE.md`), then **Parts and Slots** (read from `SOLUTION.json`: parts with versions, slots with operation signatures, settings, features, plugin points, read-first list; a malformed file is shown as text), and the install card shows `nerva new my-app --from owner.name`. Search lists solutions in their own group.

## Sign in with Google

The only way in. The web app shows Google's button, Google hands the browser a signed ID token, and the browser posts it to `POST /api/v1/auth/google`. The API (`google_sign_in`'s `infra/google_id_tokens.nrv`, rules in `domain/google_claims.nrv`) accepts it only when all of these hold:

- it is an `RS256` token (`none` and every other algorithm are refused before anything is read) whose signature verifies against Google's published keys, picked by `kid` (`HttpClientOps.get` and `HashOps.rsa_verify_sha256`, RFC-050);
- `iss` is Google, `aud` is this registry's `GOOGLE_CLIENT_ID`, `exp` is in the future, and `email_verified` is true;
- when `GOOGLE_ALLOWED_DOMAIN` is set, the `hd` claim equals it (the `hd` claim, not the email suffix, because Google sets it only for real Workspace domains).

The user is identified by Google's `sub`, never by email, so a changed or recycled address cannot take over an account (`registry.identities`); a new `sub` whose email already belongs to another user is refused with 409 instead of being linked. The account handle is derived from the email on first sign-in. A session token lasts 7 days (`tokens.expires_at`); tokens made in Settings for the CLI do not expire and can be revoked. The web page sends a strict Content-Security-Policy that allows only Google's sign-in script, frame and stylesheet.

Set up: in Google Cloud Console create an OAuth client of type "Web application", add `http://localhost:5173` (Tilt) or your origin under "Authorized JavaScript origins", and use its client id as `GOOGLE_CLIENT_ID` (it is public; there is no client secret in this flow). Tilt: `GOOGLE_CLIENT_ID=... tilt up`; Compose: `GOOGLE_CLIENT_ID=... docker compose up --build`. The smoke scripts have no Google token, so `scripts/session.sh SUBJECT EMAIL` calls `registry.sign_in` in the database, as the API does after verifying a token.

Not done: Google's keys are fetched on every sign-in (cache them for the `Cache-Control` max-age), sign-in is not rate limited, the token's `nonce` is not checked (a stolen unexpired ID token could be replayed within its hour; HTTPS and the 1-hour life limit it), and only Google exists (the `identities.provider` column and `registry.sign_in(provider, ...)` are where a second provider goes). Not tried against the real Google sign-in: the code is tested with tokens signed by a throwaway key, and one real fetch of Google's keys.

## Limits

This is an experimental registry, so every write and read is bounded, and the server says so. `GET /api/v1/limits` lists them (the web app shows the same list at `/limits`); they live in `registry.limit_rules`, so changing one is a SQL update. A call over a rate is answered **429** with how long to wait in the message, over a size **413**, over a count **403**.

| Kind | Limits (defaults) |
|---|---|
| Writes, per user | 20 publishes, 30 withdrawals, 60 member changes, 10 new API tokens, 30 sign-ins per hour |
| Reads | 120 archive downloads per hour per signed-in user; 1200 per hour for everyone not signed in, together; 6000 page reads and 600 searches per hour, together |
| Sizes and counts | 2 MiB per version, 50 MiB stored per account, 100 items per account, 20 active API tokens and 5 organizations per user, 20 new users per hour |
| Raw requests | 10 per second per address, burst 30 (`web/nginx.conf`) |

The API sees no client address, so a read with no token shares one counter with every other such read. A call that fails for another reason (404, 403, 401) is rolled back with its count: the limits bound the work that succeeds, and the per-address limit bounds raw volume. The limited functions are `registry.api_<name>`, which the API calls; the unprefixed ones are unlimited and are what the SQL tests call.

**Local mode** (`LOCAL_MODE=true`, on by default under `make start` and Tilt) lifts every limit and lets a request without a token act as the user `local`, so scripts and acceptance tests can publish at once (`scripts/local-smoke.sh` checks it against a running API; `scripts/smoke.sh` needs it off). A request with a wrong token is still refused. It is a setting of the database connection (`-c registry.local_mode=on`), never of a request; the API refuses to start in local mode on a non-loopback `HTTP_BIND` (so not under Compose), and prints a warning on every start. Never turn it on for a shared host.

## How it is split

The interpreter has no JSON parser, hashing or randomness, so the data rules live in SQL functions (one per kind of call, `registry.*`): validation, token hashing (sha256), role checks, and the immutability trigger. Nerva owns routing, the status mapping (`NR403` from the database becomes HTTP 403), layering, composition and the tests. Every value reaches SQL as one `E'...'` literal (`PostgresRows.literal` in `registry_items/packages/postgres`).

## Known limits

- The interpreter serves one request at a time, on 127.0.0.1, without TLS or CORS: not deployable to the internet as is. The web dev server proxies `/api`.
- A package's `satisfies` list is a claim (`claimed`); nothing runs the conformance suite, so nothing is verified. `accounts.verified` can only be set in SQL.
- Request bodies are limited to 4 MiB; file paths are `.nrv`, `nerva.toml` or `README.md`.
- No passwords: sign-in is Google only (`POST /api/v1/auth/google`). No signing (RFC-016), governance (RFC-018), a backtracking resolver, or `nerva add`.
- Path segments are not charset-checked in Nerva (no text-class built-in); the database re-validates and quotes them. Member emails travel in the path of `DELETE /accounts/{handle}/members/{email}`.
- The home page has a search box only: the API has no "recent" listing.
- The real-database test of the store (`tests/infrastructure`) uses the default connection and passes on "database unavailable" when the Tilt database is down.
