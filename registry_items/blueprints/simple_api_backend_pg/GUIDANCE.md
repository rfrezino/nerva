# Guidance: simple_api_backend_pg

A whole system made of three capability blueprints, adopted as separate entries: `api_shell` (the HTTP host, routes and failure mapping), `postgres_storage` (libpq and SQL function calls) and `google_identity` (Google ID token verification). Adopt it when you want all three; adopt the parts one by one when you want only some.

How an agent uses it:

- Fill the shell's slots (`api_shell.app_local_user`, `api_shell.routes`) and write your store over `PgConnection` and your usecases; see each blueprint's block in this app's ARCHITECTURE.md.
- Add the keys of `postgres_storage` (`PG_*`) and `google_identity` (`GOOGLE_*`) to the host's `schema()` in `host/server.nrv`.
