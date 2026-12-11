---
type: Component
title: Shared AST visitor
description: One traversal over Stmt and ExprKind in nerva-parser, used by coverage, lint and the call graph.
tags: [parser, refactor]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
sources:
  - id: visit
    resource: language/crates/nerva-parser/src/visit.rs
    title: visit.rs
---

# Overview
`nerva-parser/src/visit.rs` holds a visitor trait with default no-op hooks (function, statement, expression, `if` branch, `match` arm) plus `walk_fn`, `walk_block` and `walk_expr`.[^visit] Before it, the same match existed three times: in coverage, in `lint.rs` (`visit_*`) and in `graph.rs` (`calls_*`).

Rules it enforces:
- Leaf `ExprKind` variants are listed explicitly, with no `_` arm, so a new expression kind fails to compile in this one place instead of being ignored by a tool.
- Hooks fire pre-order in one fixed order. Coverage keys hits by node address, so the visitor passes the original references.
- `walk_fn` does not skip foreign functions; [coverage](/tools/test-coverage.md) filters them itself.
- `lint` and `graph` kept their function signatures as thin adapters; the checker still calls `calls_block`.

- `FN_ARG_BUILTINS` (`map`, `filter`, `all`, `any`, `fold`) names the builtins that take a function name (`fn_arg_index`: argument 1, or 2 for `fold`); the graph's `Calls` also records that name as a callee, and the checker and interpreter key on the same const.

Not shared (follow-ups): lint's `depth_*` is a fold that skips `Bind` arguments, and the function inventories differ (coverage counts impl functions by address; the graph's `fn:` nodes are top-level functions by name).

[^visit]: visit.rs

The visitor also has a `field` hook (`walk_field` walks a field initialiser) and `walk_block` visits `Stmt::Assign` target and value (RFC-035 phase 2).
