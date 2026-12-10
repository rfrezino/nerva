---
type: Component
title: Compiler crates
description: The Rust crates of the seed toolchain and what each owns.
tags: [rust, architecture]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
sources:
  - id: crates
    resource: language/crates
    title: Crate directory
  - id: visit
    resource: language/crates/nerva-parser/src/visit.rs
    title: Shared visitor
---

# Overview
The toolchain is a Rust workspace under `language/crates/`:

| Crate | Role |
|---|---|
| `nerva-lexer` | tokens and comments |
| `nerva-parser` | AST, lowering, rendering, and the [shared AST visitor](/architecture/shared-ast-visitor.md) |
| `nerva-check` | type and effect checking, layers, lint, structure, reference table, symbol/effect graph, impact |
| `nerva-diagnostics` | diagnostic schema and builder (codes, positions, `fix:` lines) |
| `nerva-interp` | the interpreter, `State` and other capabilities, test runner and [coverage](/tools/test-coverage.md) |
| `nerva-fmt` | the canonical formatter |
| `nerva-cli` | the `nerva` binary: `check`, `run`, `test`, `build`, `format`, `graph`, `impact`, `inspect`, `explain`, `rename`, `docs`, `new`, `fetch`, `package`, `publish` |

`nerva-interp` does not depend on `nerva-check`, which limits what the two can share directly.[^crates]

[^crates]: Crate directory
