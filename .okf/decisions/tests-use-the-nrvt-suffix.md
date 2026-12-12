---
type: Decision
title: "Test files use the .nrvt suffix"
description: "Test files are tests/<source path>.nrvt; a .nrv file under tests/ is E0713; E0703 pins the .nrvt mirror path. Imports and module names are unchanged."
tags: [language, tests, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T23:30:00Z' }
sources:
  - id: adr
    resource: docs/adr/0010-tests-use-the-nrvt-suffix.md
    title: ADR 0010
  - id: structure
    resource: language/crates/nerva-check/src/structure.rs
    title: structure.rs
---

# Overview
Test files are `tests/<source path>.nrvt` (ADR 0010)[^adr]. The toolchain loads `.nrv` and `.nrvt`; `strip_ext` and `test_path_of` in `layers.rs` give the module name and the mirror path. A `.nrv` under `tests/` is E0713 and a test file at the wrong path is E0703[^structure]. No compatibility shim: every project was renamed in the same change.

[^adr]: adr
[^structure]: structure
