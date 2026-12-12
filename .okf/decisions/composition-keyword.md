---
type: Decision
title: "RFC-038 phase 4: the `composition` keyword"
description: "composition Name { bind .. start .. } is the composition root keyword; the old spelling `application` is a parse error (E0001)."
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
`composition` is a contextual word matched at the start of a top-level item. `application Name {` is a parse error (E0001, whose message names `composition`); `application` is no longer reserved. The transitional stage (both spellings parsed, W0712, rewrite by `nerva check`) was removed on 2026-12-11.[^structure] The reference key `app:Name`, the graph node and the IR `"kind": "application"` are unchanged; `explain` reports the kind `composition`. E0605 and E0607 say `composition`.[^rfc]

[^rfc]: RFC-038
[^structure]: structure.rs
