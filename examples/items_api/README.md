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
The table is created on start. It listens on 127.0.0.1 only.

## Layout

| File | Role |
|---|---|
| `nerva.toml` | uses `packages/mysql` |
| `domain/item_store.nrv` | `ItemId` and the `ItemStore` contract |
| `application/api.nrv` | `Api.handle`: routing and status codes; knows only `ItemStore` |
| `infrastructure/mysql_item_store.nrv` | `ItemStore` over MySQL; one connection per call |
| `infrastructure/mysql_connection.nrv` | connect from env, run a statement, read one value |
| `infrastructure/fixed_item_store.nrv` | canned store for the pure tests |
| `composition/app.nrv` | binds the contracts and calls `http_serve` |
| `tests/application/api.nrv` | 8 pure tests of every route and status |

JSON is parsed and produced by MySQL (`JSON_EXTRACT`, `JSON_OBJECT`, `JSON_ARRAYAGG`); the body reaches SQL only through `sql_text`, which quotes and escapes it.

## Limits

- Requests are handled one at a time; no keep-alive, TLS or query strings. The only header passed on is `Authorization`, as an optional 4th `auth` handler parameter (empty text when absent; 3-parameter handlers such as `Api.handle` here are unchanged). Reason phrases cover 200, 201, 204, 400, 401, 403, 404, 405, 409 and 422.
- A new MySQL connection per request (classes have no fields, so no pool).
- `http_serve` takes the handler as text (`"Api.handle"`), so the compiler draws no edge from `Main` to `Api`; renaming the handler is not caught until a request arrives.
- No real-database test is committed; the CRUD flow was run by hand against MySQL 9.4 with `curl`.
- `sql_text` is correct for utf8/utf8mb4 connections only.
