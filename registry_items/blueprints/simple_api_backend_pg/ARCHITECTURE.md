# simple_api_backend_pg

## Context

A small HTTP JSON API whose data rules live in Postgres functions and whose callers sign in with a Google ID token. The service itself only routes requests, maps `"<status>:<message>"` errors to HTTP statuses and calls one SQL function per operation. It is not for services that need an ORM, several databases, or sign-in providers other than Google.

## Decisions

- Postgres through libpq (the `postgres` and `pg_calls` packages). Refused: an in-process store, because the rules (roles, hashing, validation) belong next to the data and are tested there.
- Every database operation is a call to `<schema>.<function>(...)` with arguments already escaped as SQL literals by `PgConnection`. Refused: building SQL in the app, which makes injection a per-call risk.
- Sign-in is a Google ID token verified in `google_sign_in` (RS256 against Google's published keys, then the claims). Refused: sessions issued by the blueprint, because the app owns its accounts.
- Configuration is read once in the `host` (`Server`, `PORT`, `PG_*`, `GOOGLE_*`, `LOCAL_MODE`, file `app.env` then the environment) and reaches the code through config contracts. Refused: reading the environment inside a layer (E0606).
- Local mode (`LOCAL_MODE=true`) lifts limits and login for development. It starts only on a loopback `HTTP_BIND` and is a setting of the database connection, never of a request. Refused: a header or a flag a request can set.

## Layers

`domain/` holds the contracts (`HttpConfig`, `LocalUser`, plus the ones in the packages). `usecase/` holds the app's usecases, one functionality each with `run` as its only public function. `infra/` holds the implementations (`AppHttpConfig`, `AppLocalUser`). `host/` holds `Server`, the entry point to the outside world (configuration, the local-mode guard, `http_serve`), and the two pure helpers it uses: `Routes` (the table of routes) and `Replies` (a store failure as an HTTP answer). `composition/` holds the `bind` lines. A server is started only from a `host` (E0623); `infra` may still call other servers with `needs Http`. Dependencies point inward: composition to infra to usecase to domain.

## Parts

- `postgres` (package): `PostgresClient` -> `LibPq`, `PostgresRows` -> `ClientPostgresRows`.
- `pg_calls` (package): `PgConnection` -> `LibPgConnection`, `PgConfig` -> `AppPgConfig`.
- `google_sign_in` (package): `GoogleConfig` -> `AppGoogleConfig`, `IdentityVerifier` -> `GoogleIdTokens`.
- Blueprint: `HttpConfig` -> `AppHttpConfig`, `LocalUser` -> `AppLocalUser`.

## You own / the blueprint owns

You own `domain/`, `usecase/`, their tests, `infra/app_local_user.nrv`, and the routes: the table in `host/routes.nrv`, one row per route naming a usecase's `run`. You also add your own store: a contract in `domain/`, its infra class, and one `bind` line in `composition/main.nrv` (and the contract in the `needs` of `Server` in `host/server.nrv`, because the usecases the table names need it). The blueprint owns the rest of `composition/`, the rest of `host/server.nrv`, `infra/app_http_config.nrv` and the packages' wiring; change the configuration defaults in `host/server.nrv` only to fit your database.

## Extension points

Life of a request: `Server.handle` gives the route table (`Routes.table`, built from `RouteOps` rows) and the request to `RouterOps.handle`. The path and the handler's parameters pick the route: 404 for no such path, 405 for a path with another method, 422 for a path value or body that does not fit the handler's parameters. The handler is a usecase's `run`; its Ok gets the route's status and `Replies.failure` turns its Err, a `Failure` (a kind and a message, `domain/failure.nrv`), into a status. Nothing else in the host knows about HTTP, and a usecase never returns `HttpResponse` (E0624) and has one public function, `run` (E0625). `nerva routes .` lists the table.

To add a route, two edits: a row in `Routes.table` (`RouteOps.get(path: "/api/v1/greet/:name", handler: Greet.run, description: "Says hello", status: 200, raw: false)`; `post`, `put`, `patch`, `delete` too; `status: 201` or `204` for those answers) and the usecase. A `:name` in the path is the parameter of that name on `run` (`text` or `integer`, or a domain type over them), a `Token` parameter is the bearer token, and the one other parameter is the JSON body (a `text` body is the raw request text); `raw: true` on the row writes a `run`'s text as is, for text that already is JSON.

```nrv
usecase Greet "Says hello" {
  fn run(name: text) -> Result<text, text> { Ok("hello " + name) }
}
```

Slot `LocalUser` (contract, class `AppLocalUser` in `infra/app_local_user.nrv`): `ensure() -> Result<unit, text>` makes the user a tokenless request acts as in local mode.

```nrv
infra AppLocalUser satisfies LocalUser {
  fn ensure() -> Result<unit, text> { Ok(()) }
}
```

## Operations

Settings: `PORT` (8080), `PG_HOST`, `PG_PORT`, `PG_USER`, `PG_PASSWORD`, `PG_DBNAME`, `PG_SCHEMA`, `GOOGLE_CLIENT_ID` (required), `GOOGLE_ALLOWED_DOMAIN`, `LOCAL_MODE`, `HTTP_BIND`. A bad value stops startup listing every problem. Local mode prints a warning on every start. A database that cannot be reached answers `500:database unavailable`.

## Replacing a part

Change one `bind` line in `composition/main.nrv`, for example `bind IdentityVerifier to FixedIdentityVerifier` for an offline run. The new class must satisfy the same contract and fail with a `Failure`; `Failures.from_text` reads the `"<code>:<message>"` reasons the packages report.
