# simple_api_backend_pg

## Context

A small HTTP JSON API whose data rules live in Postgres functions and whose callers sign in with a Google ID token. It is not for services that need an ORM, several databases or other sign-in providers. It is a thin blueprint: it only includes three others.

## Decisions

- Three blueprints instead of one system: `api_shell`, `postgres_storage` and `google_identity` each cover one capability, so a team can take the Postgres part without the HTTP stack. Refused: one blueprint for the whole system, because no two systems are alike.

## Layers

It has no code and no layers. Each included blueprint documents its own: the shell owns `host/` and the route table, the other two add bind lines to the composition.

## Parts

- `local.api_shell@0.1.0`, `local.postgres_storage@0.1.0`, `local.google_identity@0.1.0` (included blueprints, each adopted as its own entry).

## You own / the blueprint owns

You own everything the included blueprints copied, plus your store and usecases. This blueprint owns nothing.

## Extension points

The slots belong to the included blueprints: `api_shell.app_local_user` and `api_shell.routes`.

## Operations

See the included blueprints: the shell reads `PORT` and `LOCAL_MODE`, `postgres_storage` the `PG_*` keys, `google_identity` the `GOOGLE_*` keys.

## Replacing a part

Detach an included blueprint (`nerva blueprint detach <name>`) and adopt another that provides the same contracts, or change one `bind` line in the composition.
