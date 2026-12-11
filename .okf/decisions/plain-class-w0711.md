---
type: Decision
title: "W0711: a plain class is a pure helper in usecase, infra and host folders"
description: "A plain class with fields or a function with needs in usecase/, infra/ or host/ warns W0711; no needs and no fields is a pure helper, legal anywhere. Old folder names not covered."
tags: [rfc, language, layers, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T23:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-038-intent-keywords-for-declarations.md
    title: RFC-038
  - id: structure
    resource: language/crates/nerva-check/src/structure.rs
    title: structure.rs
---

# Overview
Owner decisions of 2026-12-11 on RFC-038 F1 to F4: `run` stays mandatory (F1), no inference of `needs` (F3), usecase description stays mandatory (F4), and shared pure code is a plain `class` with no fields and no function with `needs` (F2). W0711[^structure] enforces it: in `usecase/`, `infra/` and `host/` a plain class with a field or a function with `needs` warns; anything else is silent. The old folder names are transitional (W0712/W0713) and are not covered; their plain classes are recorded as leftovers in the RFC.

[^structure]: structure.rs
