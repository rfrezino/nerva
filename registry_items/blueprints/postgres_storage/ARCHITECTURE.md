# postgres_storage

## Context

Storage in Postgres for a service whose data rules live in SQL functions next to the data. It is not for services that need an ORM, several databases or another engine.

## Decisions

- Postgres through libpq (the `postgres` and `pg_calls` packages). Refused: an in-process store, because the rules (roles, hashing, validation) belong next to the data and are tested there.
- Every operation is a call to `<schema>.<function>(...)` with arguments escaped as SQL literals by `PgConnection`. Refused: building SQL in the app, which makes injection a per-call risk.

## Layers

It adds no layer code: `composition/main.nrv` holds the `bind` lines (merged into the app's composition when adopted) and the packages hold the contracts and their implementations. Dependencies point inward: composition to infra to domain.

## Parts

- `postgres` (package): `PostgresClient` -> `LibPq`, `PostgresRows` -> `ClientPostgresRows`.
- `pg_calls` (package): `PgConnection` -> `LibPgConnection`, `PgConfig` -> `AppPgConfig`.

## You own / the blueprint owns

You own everything the app has, and your store or usecases that use these contracts. The blueprint owns no files: it adds bind lines to your composition and its packages' wiring. Configuration keys belong to your host's `schema()` (see GUIDANCE.md).

## Extension points

It has no slots: you write classes that use its contracts, for example a store over `PgConnection`.

## Operations

Settings: `PG_HOST`, `PG_PORT`, `PG_USER`, `PG_PASSWORD`, `PG_DBNAME`, `PG_SCHEMA`, `LOCAL_MODE`. A database that cannot be reached answers `500:database unavailable`.

## Replacing a part

Change one `bind` line in the app's composition, for example `bind PostgresClient to <your client>`. The new class must satisfy the same contract.
