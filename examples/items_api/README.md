# items_api

A complete HTTP + MySQL CRUD application in Nerva: `items` with `id` and `name`.

```
POST   /items        {"name": "apple"}   201 {"id": 1, "name": "apple"}
GET    /items                            200 [{"id": 1, "name": "apple"}]
GET    /items/1                          200 {"id": 1, "name": "apple"} | 404
PUT    /items/1      {"name": "pear"}    200 {"id": 1, "name": "pear"}  | 404
DELETE /items/1                          204 | 404
```
Bad JSON or a missing/too long name is `400`; a database failure is `500 {"error": "internal error"}` with no details.

## Run

```
mysql -e "create database items_api"
DB_HOST=127.0.0.1 DB_PORT=3306 DB_USER=root DB_PASSWORD= DB_NAME=items_api PORT=8080 nerva run examples/items_api
```
The table is created on start.

## Configuration

All settings are listed once, with defaults, in `AppConfig.schema()` (`composition/app_config.nrv`): `PORT`, `DB_HOST`, `DB_PORT`, `DB_USER`, `DB_PASSWORD` (a `secret`), `DB_NAME`. Sources are read in order and the last wins: an optional `items_api.env` file in the working directory (`KEY=value` lines, `#` comments), then the environment. A bad value stops startup before any request, with every problem listed, e.g. `DB_PORT=abc` prints `DB_PORT must be an integer, found `abc``; secrets are never printed. Code outside `composition/` reads settings through the `DbConfig` and `HttpConfig` contracts, never the environment (RFC-025). It listens on 127.0.0.1 only.

## Layout

Keywords are the layer (RFC-038): `usecase` in `usecase/`, `infra` in `infra/`, `host` in `host/`.

| File | Role |
|---|---|
| `nerva.toml` | uses `packages/mysql` |
| `usecase/item_store.nrv` | `ItemId` and the `ItemStore` contract |
| `usecase/create_item.nrv`, `list_items.nrv`, `get_item.nrv`, `update_item.nrv`, `delete_item.nrv`, `migrate_items.nrv` | one usecase per item action; each `run` calls `ItemStore` |
| `usecase/route_item_request.nrv` | `RouteItemRequest.run`: routing and status codes; calls the item usecases (GAPS.md 2) |
| `host/api.nrv` | `Api.run`: migrate, then `http_serve` with `RouteItemRequest.run` as the handler |
| `infra/mysql_item_store.nrv` | `ItemStore` over MySQL; one connection per call |
| `infrastructure/mysql_connection.nrv` | plain class: connect from env, run a statement, read one value (satisfies no contract, GAPS.md 4) |
| `infra/fixed_item_store.nrv` | canned store for the pure tests |
| `usecase/db_config.nrv`, `usecase/http_config.nrv` | the config contracts |
| `infra/app_db_config.nrv`, `infra/app_http_config.nrv` | config contracts over the loaded config |
| `composition/app_config.nrv` | the config schema, defaults and sources |
| `composition/app.nrv` | loads the config, binds the contracts and calls `Api.run` (GAPS.md 1) |
| `tests/usecase/route_item_request.nrv` | 8 pure tests of every route and status |
| `tests/infra/app_db_config.nrv`, `tests/composition/app_config.nrv` | config contract reads, precedence, defaults, all-problems report |

JSON is parsed and produced by MySQL (`JSON_EXTRACT`, `JSON_OBJECT`, `JSON_ARRAYAGG`); the body reaches SQL only through `sql_text`, which quotes and escapes it.

## Limits

- Requests are handled one at a time; no keep-alive, TLS or query strings. The only header passed on is `Authorization`, as an optional 4th `auth` handler parameter (empty text when absent; 3-parameter handlers such as `RouteItemRequest.run` here are unchanged). Reason phrases cover 200, 201, 204, 400, 401, 403, 404, 405, 409 and 422.
- A new MySQL connection per request (classes have no fields, so no pool).
- `http_serve` takes the handler as text (`"RouteItemRequest.run"`), so the compiler draws no edge from `Api` to `RouteItemRequest`; renaming the handler is not caught until a request arrives.
- No real-database test is committed; the CRUD flow was run by hand against MySQL 9.4 with `curl`.
- `sql_text` is correct for utf8/utf8mb4 connections only.
