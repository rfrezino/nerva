# Guidance: postgres_storage

Uses the `postgres` package (libpq bindings: `PostgresClient`, `PostgresRows`) and the `pg_calls` package (`PgConnection`, `PgConfig`), the versions in `nerva.toml`. It needs the libpq system library at run time.

How an agent uses it:

- Write your store as a contract in `domain/` and an infra class over `PgConnection` that calls `<schema>.<function>(...)`; every argument is escaped as a SQL literal by `PgConnection`, so never build SQL text yourself. Bind the store in `composition/main.nrv`.
- Add these keys to the host's `schema()` (the shell's `host/server.nrv`): `PG_HOST`, `PG_PORT`, `PG_USER`, `PG_PASSWORD` (a secret), `PG_DBNAME`, `PG_SCHEMA`, and `LOCAL_MODE` (it is also a setting of the connection).
- A database that cannot be reached answers `500:database unavailable`; `Failures.from_text` in the shell turns the `"<code>:<message>"` reasons into HTTP statuses.
