# registry

The Nerva package registry. People and companies sign up, create organizations, and publish **contracts** (what the glossary calls interfaces) and **implementation packages** under their account's namespace. Anyone can browse and search. Published versions are immutable.

| Part | Where |
|---|---|
| API (Nerva, layers + composition root) | `usecase/`, `application/`, `infrastructure/`, `composition/`, `tests/` |
| Data rules (PL/pgSQL, Postgres 16) | `db/migrations`, tested by `db/tests/functions.sql` |
| Postgres client (libpq FFI) | `../../packages/postgres` |
| Web app (Vite, React, TypeScript) | `web/` |
| API description | `api/openapi.yaml` |

## Run

```
tilt up -f services/registry/Tiltfile      # Postgres in Docker (5433), migrations, API on 8080, web on http://localhost:5173
make -C services/registry smoke            # fresh database, API in the background, end-to-end script
make -C services/registry test-package     # postgres package tests + SQL tests (resets the database)
make -C services/registry test-api         # check + pure tests of the service
make -C services/registry/web install typecheck test build
```

Needs Docker, `psql`, libpq, Rust, Node 20+ and Tilt. Your own Postgres is not touched.

API configuration (schema in `composition/app_config.nrv`; sources: optional `registry.env` file, then the environment, last wins; a bad value stops startup listing every problem, RFC-025): `PG_HOST` (127.0.0.1), `PG_PORT` (5433), `PG_USER` (postgres), `PG_PASSWORD` (registry), `PG_DBNAME` (registry), `PORT` (8080). Routes are listed in `api/openapi.yaml`; the base path is `/api/v1`, auth is `Authorization: Bearer <token>`.

## Run with Docker Compose

```
docker compose -f services/registry/compose.yaml up --build
```
For development use Compose Watch instead (`up` once, then `watch`; or just `watch`, it starts the stack):

```
docker compose -f services/registry/compose.yaml watch
```
Editing a `.nrv` file (or `nerva.toml`, `packages/postgres`) syncs it into the API container and restarts it (about 2 s);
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

A package has a `[package]` table in its `nerva.toml` (name, version, kind, license, repository, keywords, ...) and optional `[dependencies]` entries like `mysql = "owner.mysql@0.1.0"` (a bare version is exact; `^0.1`, `>=1,<2` and so on are ranges, see RFC-015).

```
export NERVA_TOKEN=...                       # an API token from the dashboard; never pass it as an argument
nerva package packages/mysql                 # writes mysql-0.1.0.nrvpkg and prints its sha256
nerva publish packages/mysql --owner=acme    # uploads this version (versions are immutable)
nerva fetch my-app                           # installs the archives into .nerva/deps (verified), uses nerva.lock if it still fits
nerva fetch my-app --update                  # resolves the ranges again
nerva build my-app --out=my-app-bin          # one executable; the dependencies are inside it
```
`NERVA_REGISTRY` (or `--registry=`) picks the registry, default `http://127.0.0.1:8080`. Owners and publishers can yank a version on its page; `make -C services/registry cli-smoke` runs the whole cycle against a running stack, and `make -C services/registry tls-smoke` the HTTPS check.

HTTPS: the CLI trusts the public roots plus the PEM file in `NERVA_CA_BUNDLE`. Verified with a local nginx and a private CA (`tls-smoke`). Not verified: redirects, proxies, client certificates, TLS inside `http_serve` (terminate it in front).

Downloads: `GET .../versions/{v}/archive` counts once per signed-in user (the CLI sends `NERVA_TOKEN`); anonymous reads are not counted. Limit: signup is open, so many accounts can inflate a count until signup is rate limited.

Verified (2026-12-07, Chrome against the Compose stack): as the owner the Item page shows "Yank this version"; clicking it shows the yanked banner and "Undo yank", the version leaves `/recent`, "Undo yank" brings the button and the version back; no console errors. Not looked at in a browser: the signed-out view (covered by the web tests only) and the Home page list.

## How it is split

The interpreter has no JSON parser, hashing or randomness, so the data rules live in SQL functions (one per kind of call, `registry.*`): validation, password hashing (`crypt`), token hashing (sha256), role checks, and the immutability trigger. Nerva owns routing, the status mapping (`NR403` from the database becomes HTTP 403), layering, composition and the tests. Every value reaches SQL as one `E'...'` literal (`PostgresRows.literal` in `packages/postgres`).

## Known limits

- The interpreter serves one request at a time, on 127.0.0.1, without TLS or CORS: not deployable to the internet as is. The web dev server proxies `/api`.
- A package's `satisfies` list is a claim (`claimed`); nothing runs the conformance suite, so nothing is verified. `accounts.verified` can only be set in SQL.
- Request bodies are limited to 4 MiB; file paths are `.nrv`, `nerva.toml` or `README.md`.
- No password reset, email verification, signing (RFC-016), governance (RFC-018), a backtracking resolver, or `nerva add`.
- Path segments are not charset-checked in Nerva (no text-class built-in); the database re-validates and quotes them. Member emails travel in the path of `DELETE /accounts/{handle}/members/{email}`.
- The home page has a search box only: the API has no "recent" listing.
- The real-database test of the store (`tests/infrastructure`) uses the default connection and passes on "database unavailable" when the Tilt database is down.
