# api_shell

## Context

The HTTP shell of a JSON API: it routes requests, maps `"<status>:<message>"` failures to HTTP statuses and answers a health route. The app writes its routes and usecases; storage and sign-in come from other blueprints (`postgres_storage`, `google_identity`) or the app. It is not for services that need server-side rendering or websockets.

## Decisions

- The only place that knows about requests and statuses is the `host` (`Server`). Usecases hold the rules and never see HTTP (E0624). Refused: handlers that return `HttpResponse` from a usecase.
- Configuration is read once in the host (`PORT`, `LOCAL_MODE`, file `app.env` then the environment) and reaches the code through the `HttpConfig` contract. Refused: reading the environment inside a layer (E0606).
- Local mode (`LOCAL_MODE=true`) lifts limits and login for development. It starts only on a loopback `HTTP_BIND` and says so on every start. Refused: a header or a flag a request can set.

## Layers

`domain/` holds the contracts (`HttpConfig`, `LocalUser`) and `Failure`. `usecase/` holds the app's usecases, one functionality each with `run` as its only public function (the shell ships `Health`). `infra/` holds the implementations (`AppHttpConfig`, `AppLocalUser`). `host/` holds `Server` (configuration, the local-mode guard, `http_serve`) and the two pure helpers it uses: `Routes` (the table of routes) and `Replies` (a failure as an HTTP answer). `composition/` holds the `bind` lines and `start Server`. A server is started only from a `host` (E0623). Dependencies point inward: composition to infra to usecase to domain.

## Parts

- Blueprint: `HttpConfig` -> `AppHttpConfig`, `LocalUser` -> `AppLocalUser`.
- No packages: it uses the standard library and `http_serve`.

## You own / the blueprint owns

Everything the blueprint copies is yours afterwards (copy once). You write `domain/`, `usecase/`, their tests, `infra/app_local_user.nrv`, and the routes: the table in `host/routes.nrv`, one row per route naming a usecase's `run`. Add your own contracts to the `needs` of `Server` in `host/server.nrv` when the usecases the table names need them, and their `bind` lines to `composition/main.nrv`.

## Extension points

Life of a request: `Server.handle` gives the route table (`Routes.table`, built from `RouteOps` rows) and the request to `RouterOps.handle`. The path and the handler's parameters pick the route: 404 for no such path, 405 for a path with another method, 422 for a path value or body that does not fit the handler's parameters. The handler is a usecase's `run`; its Ok gets the route's status and `Replies.failure` turns its Err, a `Failure` (a kind and a message, `domain/failure.nrv`), into a status. `nerva routes .` lists the table.

To add a route, two edits: a row in `Routes.table` (`RouteOps.get(path: "/api/v1/greet/:name", handler: Greet.run, description: "Says hello", status: 200, raw: false)`; `post`, `put`, `patch`, `delete` too) and the usecase. A `:name` in the path is the parameter of that name on `run`, a `Token` parameter is the bearer token, and the one other parameter is the JSON body.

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

Settings: `PORT` (8080), `LOCAL_MODE`, `HTTP_BIND`. A bad value stops startup listing every problem. Local mode prints a warning on every start. Keys of other blueprints go into the host's `schema()`.

## Replacing a part

Change one `bind` line in `composition/main.nrv`, for example `bind LocalUser to <your class>`. The new class must satisfy the same contract and fail with a `Failure`; `Failures.from_text` reads the `"<code>:<message>"` reasons the packages report.
