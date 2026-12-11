---
type: Decision
title: "RFC-038 phase 3: the `infra` keyword"
description: "infra Name [\"description\"] satisfies Contract { }: third DeclKind, infra/ folder at infrastructure rank, E0505, E0506, E0510, E0513, E0516, W0713."
tags: [rfc, language, layers, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T20:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-038-intent-keywords-for-declarations.md
    title: RFC-038
  - id: structure
    resource: language/crates/nerva-check/src/structure.rs
    title: structure.rs
  - id: call
    resource: language/crates/nerva-check/src/checker/call.rs
    title: call.rs
---

# Overview
`infra` is a contextual word like `usecase`: it parses with the class header and the description is optional, so `DeclKind` gains `Infra` and `AST_VERSION` is 16. A class that satisfies a contract lowers to an implementation, so `lower` also keeps the `Item::Class` of an infra, and sends its private helpers to plain `Item::Fn`s (public functions stay the contract operations).[^rfc]

`infra` joins `LAYERS` and ranks with `infrastructure`. `structure` reports an infra outside `infra/` (E0510; in `infrastructure/` only W0713), no `satisfies` (E0516) and a field, `extends` or `protected` function (E0513; E0707, E0610 and E0502 are not added on top).[^structure] A direct `Name.op()` call of an infra, which was already E0101, is now E0505 (E0506 from another infra); tests keep E0101.[^call] A plain `class ... satisfies` is unchanged. The decl kind is recorded on `impl:Name` (and `class:Name` when the infra has helpers), and the graph keys an infra by `impl:Name`. Placement moves `infrastructure/x.nrv` to `infra/x.nrv` like a usecase, see [placement in check](/tools/placement-in-check.md).

[^rfc]: RFC-038
[^structure]: structure.rs
[^call]: call.rs
