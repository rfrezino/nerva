---
type: Decision
title: "RFC-038 phases 1 and 2: the `usecase` keyword and its placement"
description: "usecase Name \"description\" { }: ClassDecl kind and description, usecase/ layer at application rank, E0510 to E0515, E0518, W0713."
tags: [rfc, language, layers, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T18:00:00Z' }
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
`usecase` is a contextual word recognised at the start of a top-level item, not a reserved one. It parses with the class header (`usecase Name "description" {`), so `ClassDecl` gains `kind` (`DeclKind`, skipped when `class`) and `description` and `AST_VERSION` is 15. `lower` keeps the `Item::Class` of a usecase only, so the checker, graph and IR can read the kind; every other program lowers as before.[^rfc]

`usecase` joins `LAYERS` and ranks with `application`. `structure` reports a usecase outside `usecase/` (E0510; in `application/` only W0713), a blank description (E0511), a missing public `run` (E0512) and a field, `extends`, `satisfies` or `protected` function (E0513).[^structure] The call checker reports a plain layered class calling a usecase (E0514) and composition or `start` calling a function other than `run` (E0515); tests and usecases call freely.[^call] A cycle between usecases is E0518. Phase 2 (placement) is built: see [placement in check](/tools/placement-in-check.md); the E0510 and W0713 fixes say `run nerva check to move it to <target>`.

The formatter prints `run` first in a usecase and keeps the description form (`"` or `"""`). `explain`, `graph` (`kinds`, `descriptions`) and the IR report the kind and the normalised description.

[^rfc]: RFC-038
[^structure]: structure.rs
[^call]: call.rs

Phase 5 merged `domain/` into this layer: see [domain merge](/decisions/domain-merged-into-usecase.md).
