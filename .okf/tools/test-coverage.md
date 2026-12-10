---
type: Feature
title: nerva test --coverage
description: Reports functions, branches and statements reached by the tests that ran; fails under a threshold.
tags: [cli, testing, rfc-031]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T14:49:10Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-031-test-coverage.md
    title: RFC-031
  - id: impl
    resource: language/crates/nerva-interp/src/coverage.rs
    title: coverage.rs
  - id: docs
    resource: docs/agent/tests.md
    title: "Agent docs: tests"
---

# Overview
`nerva test <path> --coverage[=N]` prints functions, branches and statements as `hit/total (pct%)`, one line per file, and an `uncovered:` list (`file:line:col`).[^docs] With `=N` (0 to 100) it exits 1 and names each metric under N; a bad N exits 2.

- Counts your own files only, not packages or the standard modules, and only the tests that ran, so it composes with `--test`, `--affected`, `--category` and `--scope`.
- Branches are each `match` arm and each side of an `if` (an `if` without `else` counts its implicit side; recorded as unresolved in the RFC). Statements are `let`, expression, `for`, `assert` and `bind`, not tail expressions.
- An uncovered function that needs a standard capability with no test double is labelled `(needs X, no test double)`, so untestable wiring reads differently from untested logic. The count is unchanged and there is deliberately no exclusion flag, which would let a gate be bypassed.
- With `--format=json`, `result` becomes `{ tests, coverage }`.
- Exists only in `nerva test`; hooks are no-ops when the flag is off, so [`nerva run` and binaries](/architecture/execution-modes.md) are unaffected.
- Traversal comes from the [shared visitor](/architecture/shared-ast-visitor.md).[^impl]

Design and rationale: RFC-031.[^rfc]

[^docs]: Agent docs: tests
[^impl]: coverage.rs
[^rfc]: RFC-031
