---
type: Decision
title: "RFC-035 phase 3: single inheritance and override"
description: "extends, mandatory override, nominal subtyping, dynamic dispatch by runtime class, E0704-E0706, rename families."
tags: [rfc, language, classes]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T21:00:00Z' }
sources:
  - id: adr
    resource: docs/adr/0009-classes-fields-and-inheritance.md
    title: ADR 0009
  - id: cls
    resource: language/crates/nerva-check/src/checker/class.rs
    title: class.rs
---

# Overview
`class Child extends Parent` (one parent, before `satisfies`) inherits fields (parent first in the constructor) and functions. `lower` does not clone inherited functions: the lowered record carries `extends`, the checker resolves `Class.fn` and `obj.fn` up the chain, and `ty.rs` keeps a thread-local parent map so `compat` and `join` accept a child where its parent is expected.[^cls]

Replacing an inherited public or protected instance function needs `override` (E0705 without, E0706 for nothing to override, a private parent function or another signature); a bad parent, a cycle, a second parent or a `satisfies` parent is E0704. `obj.f(x)` dispatches on the runtime class in the interpreter and the built binary; `Parent.f(self, x)` runs exactly that version. `protected` extends to descendants and their tests.

`nerva rename` of a root function renames its whole override family; renaming an override alone is E1105 naming the root. `nerva graph` has `class:` nodes with `extends` edges and `overrides` edges; calls through a child to an inherited function resolve to the defining class.[^adr]

[^cls]: class.rs
[^adr]: ADR 0009
