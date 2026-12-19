# RFC-055: Composable blueprints

Status: Built. Not run against a hosted registry; `services/registry/scripts/local-smoke.sh` (needs Postgres) was not run.

## Summary
A blueprint is one capability, not a system. An app adopts several: `nerva new my-api --from local.api_shell --from local.postgres_storage --from local.google_identity`. Each brings its files, its `import`/`bind`/`start` lines of the composition and a `GUIDANCE.md`, and leaves slots for the app's classes.

## Motivation
A whole-system blueprint (RFC-053) fits one shape of system. A storage layer (Postgres, search, cache, documents), a front end, or the way a host calls APIs differs between systems, so one blueprint per system is rarely reusable. Smaller blueprints that an app combines are.

## Design
- **Record.** `[blueprints] name = "owner.name@ver"` in `nerva.toml` (key = package name = slot prefix); `nerva.lock` has one `[[blueprint]]` per adoption (`name`, `id`, `sha256`, `source` for a folder); the kept `BLUEPRINT.json` (schema 2) is `.nerva/blueprints/<name>/`. E0628 names the blueprint.
- **Slot ids** are `<blueprint>.<snake class>`; a bare id is E0626.
- **Composition.** A blueprint's `composition/main.nrv` contributes only `import`, `bind` and `start`, merged textually. A contract bound twice is a conflict (E0638) until `[bind] Contract = "<name>"` or `--bind=`; a second `start` is refused.
- **Ownership.** `owns.paths` is the exact copied list; two blueprints owning one path is E0639. Adoption is copy-once and atomic (a journal undoes it). `README.md` is never copied.
- **Relations.** `requires` (a contract another blueprint provides, E0629) and `includes` (adopted first, flattened; a missing one is E0640; cycles refused). A thin blueprint is only `includes`.
- **Guidance.** `GUIDANCE.md` is required and merged into the app's `ARCHITECTURE.md` between `nerva:blueprint NAME` markers; `detach` removes it.
- **CLI.** `new --from` repeats, flags bind to the preceding `--from`; `blueprint add <ref>`, `fill <name.slot>`, `detach <name>`, `plugin add <name.point> <Class>`; `[features] <name>` and `[plugins.<name>]` replace the `[project]` keys.
- **Shipped.** `api_shell`, `postgres_storage`, `google_identity`, and `simple_api_backend_pg` as their composition. The registry service is built from the three.

## Decisions
- A composition with binds and no `start` passes `nerva check`.
- Includes resolve as a sibling folder `../<name>` first, then through the registry.
- No back-compat: the old keys and single-blueprint locks are gone.

## Limits
- Settings of `postgres_storage` and `google_identity` live in their guidance, not `settings`.
- The registry web UI reads BLUEPRINT.json v2 tolerantly and was not redesigned.

## Agent impact
`nerva docs blueprints` explains adoption, slots, picks and the diagnostics E0622, E0626 to E0629 and E0638 to E0640.
