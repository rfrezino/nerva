---
type: Decision
title: "RFC-038 phase 4: the `composition` keyword"
description: "composition Name { bind .. start .. } replaces application: both parse, the printer writes composition, the old spelling is W0712 and nerva check rewrites it."
tags: [rfc, language, composition, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T22:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-038-intent-keywords-for-declarations.md
    title: RFC-038
  - id: structure
    resource: language/crates/nerva-check/src/structure.rs
    title: structure.rs
---

# Overview
`composition` is a contextual word matched at the start of a top-level item; `application` stays reserved and still parses. `AppDecl` records `deprecated_spelling` (so `AST_VERSION` is 17); the printer always writes `composition`, so `nerva check` in writing mode rewrites the old spelling before analysis and W0712 shows only under `--read-only` (together with E0901).[^structure] The reference key `app:Name`, the graph node and the IR `"kind": "application"` are unchanged; `explain` reports the kind `composition`. E0605 and E0607 say `composition`.[^rfc]

[^rfc]: RFC-038
[^structure]: structure.rs
