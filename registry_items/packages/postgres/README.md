# postgres

A Nerva package over libpq (`PostgresClient` contract, `LibPq` class through the C FFI, `FixedPostgresClient` double for pure tests, `PostgresRows` contract with the `ClientPostgresRows` implementation; consumers `bind PostgresRows to ClientPostgresRows`). It mirrors `registry_items/packages/mysql`.

## Use

`PQconnectdb(conninfo)` returns a connection handle (check `PQstatus(conn) == 0`), `PQexec(conn, sql)` a result handle, `PostgresRows.check(res)` turns it into `Ok(cell)` or `Err("<status>:<message>")` (SQLSTATE `NR###` raised by the database becomes `###`, class 22 becomes 400, anything else 500). Always `PQclear` each result and `PQfinish` the connection.

`PostgresRows.literal(text)` is the only safe way to put a value in a statement (see Limits).

## Limits

- Text results only; no parameterized queries (`PQexecParams` needs pointer arrays the FFI cannot marshal), no pooling, no binary results.
- Values reach SQL as literals. The interpreter's `sql_text` escapes MySQL-style (backslash doubled, quote as `\'`), which is NOT safe in a plain Postgres string literal; `PostgresRows.literal` prefixes `E` so Postgres reads those escapes the same way. Never use bare `sql_text` for Postgres. A NUL byte in a value fails the statement.
- `conninfo` values cannot contain spaces or quotes (the string is built by concatenation).
- NULL cells read as empty text.
- Tests cannot read the environment, so the real-database round trip (connect, `E'...'` literal, `NR` error mapping) was run by hand against Postgres 16; the committed unpure test only checks a refused connection.
