---
type: Decision
title: "RFC-036 phase 1: fieldless enums"
description: "type K = A | B | C: bare variants, exhaustive match, own checker table, variant refs, E0206."
tags: [rfc, language, enums, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-21T12:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-036-structured-errors.md
    title: RFC-036
  - id: decls
    resource: language/crates/nerva-check/src/checker/decls.rs
    title: decls.rs
  - id: pat
    resource: language/crates/nerva-check/src/checker/pattern.rs
    title: pattern.rs
---

# Overview
`type K = A | B | C` is a `TypeDecl` whose body is `TypeBody::Enum` (an alias is `TypeBody::Alias`); `AST_VERSION` is 14 and `Pat::Ctor` carries a position so a variant pattern is a rename site. A single name after `=` stays an alias (E0102); an enum list left with fewer than two variants, or with a lowercase or repeated variant, is E0206 (variants may carry values since RFC-036 D3: `Range(integer, integer)`, built by calling, matched with `Range(a, b)`, no JSON form).[^decls]

The checker keeps `enums` (enum to variants in declaration order) and `variants` (variant to enum) apart from `types`, because `types` is the newtype table that `raw` and `Name(x)` index. An enum resolves to `Ty::Named`, so `compat`, `==` and `Result<T, E>` need no change. Variant names share the program-wide namespace (E0103, `None`/`Some`/`Ok`/`Err` included). `match` over an enum lists the uncovered variants in E0203 and a variant of another enum is E0201.[^pat]

Each variant is declared and used under the reference kind `variant:Name`, so `nerva rename` and `explain --refs` reach every value and pattern use. The interpreter (and so the built binary) represents a variant as `Value::Rec(name, [])`. The E0205 fix says to match the `Err` and wrap it by hand, since there is no `map_err`.[^rfc]

[^decls]: decls.rs
[^pat]: pattern.rs
[^rfc]: RFC-036
