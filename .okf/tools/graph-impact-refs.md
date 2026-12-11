---
type: Feature
title: Graph, impact and reference table
description: "Structure queries the checker answers without searching text: graph, impact, explain --refs, rename."
tags: [cli, refactoring]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
sources:
  - id: rfc29
    resource: docs/rfcs/RFC-029-reference-graph-refactoring.md
    title: RFC-029
  - id: graph
    resource: language/crates/nerva-check/src/graph.rs
    title: graph.rs
---

# Overview
- **Graph** (`nerva graph`): symbol and effect graph built by `graph::build`; `graph::affected`, `categories` and `scopes` select and label tests, which is what `nerva test --affected|--category|--scope` use.[^graph]
- **Impact** (`nerva impact`): what a changed function touches.
- **Reference table**: the checker records every resolved name with the position of its token. `nerva explain <path> <symbol> --refs` lists uses; `nerva rename <path> <symbol> <new>` edits exactly those positions, re-checks in memory and writes only if it passes (refusals E1101 to E1104).[^rfc29]

An `import` of an own module is a `module:<path>` use of kind `import` (RFC-038 phase 2); `check` placement edits exactly those positions, reusing the rename write protocol ([placement](placement-in-check.md)).

A function passed to `map`/`filter`/`all`/`any`/`fold` is a `fn_ref` site and a `calls` edge, so rename, impact and test selection follow it.

New tools should combine these (and the [shared visitor](/architecture/shared-ast-visitor.md)) rather than add their own traversal.

[^graph]: graph.rs
[^rfc29]: RFC-029

The graph also has `kinds` (`class:Name` to `usecase` or `host`, `impl:Name` to `infra`; a host's `starts` edge goes to `fn:Name.run`) and `descriptions` (the normalised usecase or infra text), omitted when empty (RFC-038); `explain` gains `decl_kind` and `description` for a usecase, the IR class entries too, and a reference declaration records `decl_kind`. The graph lists `private` and (since RFC-035) `protected` function nodes in separate arrays, omitted when empty. `rename` reformats the files it edits, so a renamed function can move to its alphabetical place; rename then rename back is byte-identical from a canonical file only.

Since RFC-035 phase 2 a reference of kind `assign` marks `obj.field = e` on `field:Class.f`; `explain` lists the fields a function assigns directly (`assigns`) and the fields of a class. A method call `obj.f(x)` records the method name as a `call` of `fn:Class.f` and the receiver as a `local`.
