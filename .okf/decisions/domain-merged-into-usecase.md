---
type: Decision
title: "RFC-038 phase 5: `domain` merged into `usecase/`"
description: "domain, application and usecase share one rank; a types-only file in domain/ or application/ is W0713 and nerva check moves it to usecase/."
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
`rank` gives `domain`, `application` and `usecase` one business rank, `infra` and `infrastructure` the next, then `delivery`, composition and unknown folders, and `tests` last. The old names stay in `LAYERS` (package namespacing, E0514 and E0606 still see them). `types_only_folder` names a file in `domain/` or `application/` that holds types, enums and contracts and no class of any kind: `structure` warns W0713 and placement moves it to `usecase/` with its importers (see [placement in check](/tools/placement-in-check.md)). A file with a plain class is not moved. E0502 now says contracts belong in `usecase`. `nerva new` creates `usecase infra delivery composition tests`.[^layers]

Placement records `module:` sites only for own modules, so consumers of a package module (`import domain.mysql_client`) were rewritten by a scoped `sed` during the migration of examples and services.[^rfc]

[^rfc]: RFC-038
[^layers]: layers.rs
