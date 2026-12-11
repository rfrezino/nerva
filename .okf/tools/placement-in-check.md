---
type: Feature
title: Placement in nerva check
description: "nerva check moves a file holding a layered keyword into its folder, fixes importers and the mirrored test, all or nothing."
tags: [cli, layers, refactoring]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T20:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-038-intent-keywords-for-declarations.md
    title: RFC-038
  - id: place
    resource: language/crates/nerva-cli/src/commands/place.rs
    title: place.rs
---

# Overview
`nerva check <dir>` is the one "make it ready to ship" command (RFC-038 D8): it formats, checks and places. A file that holds a `usecase` outside `usecase/` an `infra` outside `infra/` or a `host` outside `host/` (E0510, or W0713 for `application/`, `infrastructure/` and `delivery/`), or a file in `domain/` or `application/` that holds only types, enums and contracts (W0713; a plain class keeps it in place, see [domain merge](/decisions/domain-merged-into-usecase.md)), moves to that folder (`placement_target` in `nerva-check`: a layer folder is replaced, a root or unknown folder is prefixed). `nerva format` no longer exists.[^place]

The planner reads the `module:<path>` use sites of the reference table to rewrite every importer, moves the mirrored `tests/<path>` file too, re-checks the whole moved project in memory and writes through the same protocol as `rename` (`write_changes`: verify, temp files, rename, delete, restore on failure). Any error afterwards means nothing is written and the surviving diagnostic says `not moved: <reason>`. `--read-only` and `--watch` never move; `--dry-run` prints the plan; a single file is never moved. A second run writes nothing. `result.placement` holds `moves`, `edits` and `refused`.

[^place]: place.rs
