---
type: Reference
title: Repository layout
description: What each top-level folder of the Nerva repository holds.
tags: [layout]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
sources:
  - id: readme
    resource: README.md
    title: Repository README
---

# Overview
| Folder | Holds |
|---|---|
| `language/` | the implementation: `crates/` (Rust seed compiler) and `conformance/` (language-neutral suite and runner; any compiler must pass it) |
| `docs/` | RFCs (`docs/rfcs`), decisions (`docs/adr`), experiments, `GLOSSARY.md`, and `docs/agent/*.md` (the pages embedded by `nerva docs`) |
| `examples/` | runnable projects: `hello`, `words`, `billing`, `shared_log`, `native`, `items_api`, `coreutils` (33 Unix utilities as one multicall program) |
| `registry_items/` | `packages/` (reusable Nerva packages) and `blueprints/` (one capability each, adopted several per app), used through `nerva.toml` |
| `services/` | deployable services; `registry` is the package registry (Nerva API, Postgres, TypeScript web app) |
| `benchmark/` | the agent benchmark: see [benchmark](/process/benchmark.md) |

One Cargo workspace at the root builds the Rust code (`cargo build`, `cargo test --workspace`); Nerva code is independent of it.[^readme]

[^readme]: Repository README
