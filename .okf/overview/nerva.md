---
type: Product
title: Nerva
description: An agent-native, strongly typed language with a Rust seed toolchain.
tags: [overview]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
sources:
  - id: readme
    resource: README.md
    title: Repository README
  - id: claude
    resource: CLAUDE.md
    title: Project instructions
---

# Overview
Nerva is an agent-native, strongly typed language; the repository holds the language and everything around it.[^readme] The coding agent is treated as the primary customer, which is why the toolchain ships agent docs (`nerva docs`) and structured output ([nerva docs](/tools/nerva-docs.md)).

Programs run two ways and both must stay working: see [execution modes](/architecture/execution-modes.md). Layout and crates: [repository layout](/architecture/repository-layout.md) and [compiler crates](/architecture/compiler-crates.md).

A project is a folder of `.nrv` files (test files under `tests/` are `.nrvt`) named by layer: `usecase/`, `infra/`, `host/`, `composition/`, `tests/` (a file in the old `domain/`, `application/`, `infrastructure/` or `delivery/` is error E0614).[^readme] The project is not shipping yet: see [working rules](/process/working-rules.md).

[^readme]: Repository README
[^claude]: Project instructions
