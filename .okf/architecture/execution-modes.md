---
type: Decision
title: Interpreter and binary must behave identically
description: Nerva runs as an interpreter in development and as a self-contained binary for delivery; both must keep working and agree.
tags: [decision, runtime]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-21T12:00:00Z' }
sources:
  - id: claude
    resource: CLAUDE.md
    title: Project instructions
  - id: rfc014
    resource: docs/rfcs/RFC-014-backends.md
    title: RFC-014 Backends
---

# Decision
- **Interpreter** (`nerva run <path>`): the development mode. No build step, so edits reload instantly (Compose Watch, agents). Development must never depend on producing a binary.
- **Binary** (`nerva build <path> --out=<file>`): the delivery mode. One self-contained executable. Plain `nerva build` is the runtime plus the checked sources (an interpreter inside).[^claude]
- **Native** (`nerva build <path> --out=<file> --transpile`): generates a Cargo project (`nerva-codegen`) calling `nerva-runtime`, builds it with cargo (found, or installed after asking) and ships that binary. Nerva has no machine-code backend of its own and rides on Rust's (decision 2026-12-20). Experimental: an unsupported construct exits 2 naming it and its position. The conformance runner (`nerva-conformance --transpile`) is the parity oracle: every `run` case must print what `nerva run` prints. `nerva test` still runs on the interpreter (native test doubles need a dynamic binding table).[^rfc014]

Any language or builtin change is verified with `nerva run` and with a built binary. Test-only tooling such as [coverage](/tools/test-coverage.md) exists only in `nerva test`, never in either runtime. The interpreter stays as the development and live-reload engine.

[^claude]: Project instructions
[^rfc014]: RFC-014 Backends
