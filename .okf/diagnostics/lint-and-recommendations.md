---
type: Reference
title: Structural limits, recommendations and reserved names
description: Lint thresholds, R0701, W0701 and the reserved built-in type names.
tags: [diagnostics, lint]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
sources:
  - id: lint
    resource: language/crates/nerva-check/src/lint.rs
    title: lint.rs
  - id: decls
    resource: language/crates/nerva-check/src/checker/decls.rs
    title: decls.rs
  - id: errors
    resource: docs/agent/errors.md
    title: "Agent docs: errors"
---

# Overview
Limits in `lint.rs`: nesting 3 (W0701), statements per function 40, parameters 5, cyclomatic 10.[^lint] Nesting counts a `match` inside a `match` arm as two levels, so routing is written as a flat `match` whose arms call helper functions.[^errors]

- **R0701** recommends a domain type for money-like and id-like primitives (`id`, `*_id`, `price`, `amount`, ...). The message shows how to use it: build with `CustomerId(x)`, unwrap with `raw(id)`. An alias is a distinct type, so a bare `7` where `CustomerId` is expected is E0201.[^decls]
- **E0103** with "is a built-in name" is reported when a user type reuses a reserved name such as `Task`, with a `fix:` that suggests a rename; the follow-on E0102 is suppressed. A capability name (`Http`, `Console`, ...) on a class, infra or host that satisfies a contract says "is a capability name" with the same rename fix (a host named `Http` without `satisfies` is fine: only implementations share the capability namespace). Real duplicates keep "is already defined". The same code covers an enum variant that clashes with another type, fn or built-in name. E0206 is a malformed enum (see [fieldless enums](../decisions/fieldless-enums.md)).
- An empty typed list has no literal: use `slice(xs, 0, 0)`, `range(0)` or `split_words("")`.
- **E0518** (usecases call each other in a cycle, one report per cycle at its first usecase) is a whole-program check in `lint.rs`, next to the module import cycle E0504. E0510 to E0513, E0516 (`infra` without a contract), E0517 (`host` without a public `run`, or with another public one), E0614 (old layer folder) and W0711 come from `structure`, E0505 and E0506 (direct call of an `infra`) from the call checker, E0514 and E0515 from the call checker, and E0513 also from `check_app` for a usecase named in `bind` (RFC-038).[^lint]
- **W0711** (a plain class with a field or a function with `needs` in `usecase/`, `infra/` or `host/`) comes from `structure.rs` (`plain_class_rule`); a pure helper is silent, old folder names are not covered.
- **E0713** (a `.nrv` file under `tests/`; test files use `.nrvt`) is raised in `structure.rs` next to E0614, beside E0703 (the mirror path, now `.nrvt`).
- **E0612** (no `start` and more than one `main`) is `ambiguous_entry` in `lint.rs`; it uses `entry_candidates` (nerva-parser, sorted by name), the same list `run_main` takes its default entry from, so the interpreter and a built binary share one choice (before, a `HashMap` key order picked it). **E0519** (a package declares a `usecase` or a `host`, RFC-038 D9) is `package_exports` in `structure.rs`, called from `analyse` in nerva-cli: the package model has no export list, so the surface is every file a package ships (external files, or the own files of a project whose `nerva.toml` has `[package]`, `tests/` excluded).

[^lint]: lint.rs
[^decls]: decls.rs
[^errors]: Agent docs: errors
- **E0613** (a `tcp_serve` or `http_serve` handler given as a text literal) is raised in the checker next to the handler check; write `Class.fn` without quotes. A host naming anything but a usecase's `run` as handler is E0515.
