# RFC-031: Test coverage

Status: Draft

## Summary
`nerva test <path> --coverage[=<N>]` reports how much of the program's own code the tests reached: functions, branches and statements. With `=<N>` it fails when any of the three is under N percent.

## Motivation
Nerva had no coverage tool, so an agent or a person could only estimate what the tests left untested. A measured number with a list of the missed places gives a concrete next test to write, and a threshold lets CI hold the line. A flag nobody knows to pass does not help the author who never asked: an agent built a service whose reviewed code had a spec rule with no test, while coverage listed that very branch, because it never ran `--coverage`. The note is therefore on by default.

## Design
- Scope: functions of user files (`user_files`); packages and the standard prelude are excluded.
- Metrics, each `hit/total (pct%)`, an empty total counting as 100%: **functions** (every function and implementation function entered at least once), **branches** (each `match` arm and each side of every `if`), **statements** (every `let`, expression, `for`, `assert` and `bind` statement in function bodies, nested blocks included; tail expressions are not counted).
- Mechanism: the interpreter records the address of each node it runs in a set shared by the test's tasks and served requests. The set exists when `--coverage` is given and for any text-mode run (measuring costs nothing measurable); `--format=json` without the flag records nothing and every hook is a no-op. The static universe is walked from the same `Arc<Program>` the tests ran against, so addresses match.
- Default note: a plain `nerva test <path>` (text, no filter) also writes the `coverage:` summary and the first 20 `uncovered:` items to **stderr**, so stdout still ends with the `N passed, M failed` line and nobody has to know the flag to learn what no test reached. Filtered runs and `--format=json` print none.
- Output: a `coverage:` summary line, one line per file, an `uncovered:` list (first 50, then `... and N more`). `--format=json` turns `result` into `{ "tests": [...], "coverage": {...} }`; without the flag `result` is unchanged.
- Threshold: `--coverage=N` (0 to 100) exits 1 with `coverage: <metric> <pct>% is under <N>%` per metric under N; a non-numeric or out-of-range N exits 2.
- Filters (`--test`, `--affected`, `--category`, `--scope`) apply first: coverage reflects only the tests that ran.

## Examples
```text
$ nerva test examples/coreutils --coverage
12 passed, 0 failed
coverage: functions 41/44 (93.2%), branches 80/96 (83.3%), statements 310/330 (93.9%)
```

## Alternatives considered
Line coverage and lcov/HTML output: more output surface for a tree-walking interpreter with no line model. Per-test attribution: not needed to choose the next test.

## Agent impact
`nerva docs tests` documents the flag and the JSON shape; the `uncovered:` list names the file, line and kind of each missed place.

## Security and performance
Coverage reads no new input. The shared set is behind a mutex whose cost is paid only when `--coverage` is on. `nerva run` and built binaries never carry coverage, so both modes behave identically (CLAUDE.md).

## Acceptance criteria
- `language/crates/nerva-cli/tests/coverage.rs`: exact hit/total and `uncovered:` entries on a project with an unreached branch, arm and function; exit 0 without a threshold, 1 with `--coverage=100`, 2 for `abc` and `101`; JSON shape; `--test` subsets coverage; a function reached through `spawn` counts.
- Output of `nerva test` without the flag is unchanged.

## Unresolved
Whether `else`-less `if` should count its implicit empty side. Today it is counted as a branch.

## Amendment (2026-12-10): double-less capabilities
`nerva test --coverage` labels an uncovered function whose `needs` include a capability with no test double: `file:line fn Class.fn (needs Network, no test double)`; JSON misses gain an additive `needs`. Counts and exit codes are unchanged. `Http` gained the double `MemHttp()` (RFC-024 style): `http_serve` validates the handler and returns without opening a port. `http_serve` also omits `Content-Type` on 204 and 304.
