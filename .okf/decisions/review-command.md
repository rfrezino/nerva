---
type: Decision
title: "nerva review (RFC-037 D6, phases 4 and 5)"
description: "Changed set by per-declaration text comparison, not hunk mapping; base rebuilt in memory; fixed plumbing sentences; NEEDS A HUMAN triggers."
tags: [rfc, cli, review]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T23:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-037-enforced-business-logic-boundary.md
    title: RFC-037
  - id: review
    resource: language/crates/nerva-cli/src/commands/review.rs
    title: review.rs
  - id: units
    resource: language/crates/nerva-cli/src/commands/review/units.rs
    title: units.rs
---

# Overview
- **Changed set**: declaration text compared by name between the base and head programs, extents from AST positions. The reference table holds name tokens only, so mapping diff hunks through it was dropped.[^rfc]
- **Base**: `git ls-tree` plus `git show`, with the head's packages and instance table (`.nerva/deps` is untracked). Not formatted.
- **Plumbing sentences are fixed**: `body changed, contract signature unchanged`, `added`, `removed`, `moved: a -> b`; a changed signature, `needs` or contract membership reads `changed, see NEEDS A HUMAN`. A base that does not check turns every plumbing change into a needs-a-human item.
- **NEEDS A HUMAN**: contract operation signature or membership, a new `needs` on an existing function or a new public usecase function beyond its usecase's needs, a read of env, args or config added to plumbing, a `bind`, `start`, usecase description or `run` signature change, and layer-rule diagnostics (E0501, E0502, E0505, E0506, E0510 to E0519, E0614, W0711) present in the head.
- **Not done**: rename detection, a line diff inside a unit.

[^rfc]: RFC-037
