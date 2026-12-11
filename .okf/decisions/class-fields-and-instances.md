---
type: Decision
title: "RFC-035 phase 2: classes with mutable fields and instance functions"
description: "Fields (mutable unless readonly), shared-reference instances, obj.f = e, obj.f(x), E0707-E0712."
tags: [rfc, language, classes]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T19:00:00Z' }
sources:
  - id: adr
    resource: docs/adr/0009-classes-fields-and-inheritance.md
    title: ADR 0009
  - id: rfc
    resource: docs/rfcs/RFC-035-classes-fields-inheritance-visibility.md
    title: RFC-035
  - id: obj
    resource: language/crates/nerva-interp/src/value.rs
    title: value.rs
  - id: cls
    resource: language/crates/nerva-check/src/checker/class.rs
    title: class.rs
---

# Overview
A class with `field`s lowers to a `RecordDecl` carrying `class: Some(fields)` next to the flattened `Class.fn` items, so it is a type and a constructor. Instances are `Value::Obj(ObjRef(Arc<ObjData>))`: slots in declaration order behind a mutex, pointer equality, `show` copies slots before recursing and stops at depth 4 (a cycle prints).[^obj] `self` is typed as the class by `lower`.

The checker keeps `class_fields` (type, visibility, `readonly`, initialiser per field) and applies E0707 (field errors), E0708 (constructor arguments), E0709 (private constructor), E0710 (`readonly`), E0711 (bad assignment target) and E0712 (mutable instance across `spawn`).[^cls] `obj.f(x)` is resolved from the callee string (a local first), so the reference table records the receiver and the method name; assignments are reference kind `assign` on `field:Class.f`, which `explain` shows as `assigns`. The call graph over-approximates `obj.f(x)` as an edge to every instance function named `f`.[^adr]

[^obj]: value.rs
[^cls]: class.rs
[^adr]: ADR 0009
