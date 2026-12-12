---
type: Decision
title: "RFC-038 phase 5: `domain` merged into `usecase/`"
description: "the business layer is usecase/; the old domain/ and application/ folders are error E0614."
tags: [rfc, layers, placement, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T22:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-038-intent-keywords-for-declarations.md
    title: RFC-038
  - id: layers
    resource: language/crates/nerva-check/src/layers.rs
    title: layers.rs
---

# Overview
`LAYERS` is `usecase`, `infra`, `host`; `rank` orders them, then composition and unknown folders, and `tests` last. A file whose top folder is `domain/`, `application/`, `infrastructure/` or `delivery/` is E0614 (`old_folder` names the replacement), and placement never moves it (end state, 2026-12-11; the transitional W0713 and types-only move were removed, and every project was migrated with `git mv`). E0502 says contracts belong in `usecase`. `nerva new` creates `usecase infra host composition tests`.[^layers]

Placement records `module:` sites only for own modules, so consumers of a package module (`import usecase.mysql_client`) were rewritten by a scoped `sed` during the migration of examples and services.[^rfc]

[^rfc]: RFC-038
[^layers]: layers.rs
