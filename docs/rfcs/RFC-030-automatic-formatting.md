# RFC-030: Automatic formatting: `check` canonicalises, `--read-only` for CI

## Summary
`nerva check` rewrites every own file that parses into canonical form (RFC-021 formatter), by default, before analysing it. `nerva check --read-only` is the CI mode: nothing is written and E0901 stays an error, as before.

## Motivation
E0901 forced a check, format, check round trip on every edit an agent made in a non-canonical layout. Layout carries no meaning, so the toolchain fixes it instead of reporting it. The benchmark's Nerva lane stops counting E0901 retries as check cycles.

## Design
- `nerva check <path>` (no `--read-only`, no `--watch`): for each own file that lexes and parses and whose formatted output differs, write the canonical text atomically (temp file beside the target, same permissions, rename), then load and analyse the on-disk text. No E0901. Files that do not parse are untouched and report their syntax error. External package files and `.nerva/` are never touched. Idempotent: the second run writes nothing.
- Canonical layout rules the formatter applies (2026-12-21): a record type is always one field per line, each followed by a comma; a class, `usecase`, `infra` or `host` with members has a blank line after the opening `{`, between members and before the closing `}`; an `if`/`else` is never written on one line, each branch gets its own lines. A single-expression function body may stay on its signature's line. Because `--read-only` reports E0901 for anything else, these are rules the compiler guides every file to, and `check` applies them without asking.
- `--read-only`: no writes; E0901 as before (same message, fix text, position 1:1).
- `--watch` is always read-only.
- Reporting: with `--format=json`, `result` is `{"formatted": ["a.nrv", ...]}` (module names relative to `<path>`) when files were rewritten and there is no `--dump`; with `--dump=ast|ir` the dump object gains an additive `formatted` key only when non-empty. `schema_version` stays 1. Text mode prints one stderr line `formatted: a.nrv, b.nrv`; nothing when nothing changed.
- A write failure is an `E0005` diagnostic (`cannot write <file>: <err>`).
- `format`, `rename`, `run`, `test`, `build`, `explain` are unchanged and never write layout from `check`'s path. Layout only is changed, so interpreter and binary behave identically (RFC-000 decision 27).

## Examples
```text
$ nerva check .
formatted: main.nrv
$ nerva check . --read-only   # CI
```

## Alternatives considered
| Option | Why not |
|---|---|
| Format on `run`/`test`/`build` too | Only `check` ever reported layout; no round trip is removed |
| Downgrade E0901 to a warning, add `--fix` | Still a round trip for the agent |
| Format-on-save watcher | A second long-running process; `check` already runs after every edit |
| Implicit read-only when `CI` is set | Hidden behaviour; CI scripts pass `--read-only` |

## Agent impact
Agents write any layout and never run a formatter. `nerva docs` says so. (The `nerva format` command was removed by RFC-038 D8; `check` formats.)

## Security and performance
Atomic per-file replace, permissions preserved, unparseable and external files never touched. Cost is one extra format pass per own file. A concurrent edit in the window between read and rename is lost; accepted, since the rewrite is idempotent and per-file.

## Acceptance criteria
The tests in `nerva-cli/tests/format.rs` (default rewrite and idempotence, `--read-only` E0901, unparseable and package files untouched, `--dump` payload, built-binary parity) and `tests/watch.rs` (`--watch` read-only).

## Unresolved
None.

> Note (RFC-035): "layout only" is reversed for one case: the functions of a class are put in the RFC-035 order (public, protected, private, by name, tests last). Run and build stay identical because order has no meaning.
