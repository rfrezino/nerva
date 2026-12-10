---
type: Decision
title: Interpreter and binary must behave identically
description: Nerva runs as an interpreter in development and as a self-contained binary for delivery; both must keep working and agree.
tags: [decision, runtime]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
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
- **Binary** (`nerva build <path> --out=<file>`): the delivery mode. One self-contained executable. Today it is the runtime plus the checked sources; native backends replace the payload later.[^claude]

Any language or builtin change is verified with `nerva run` and with a built binary. Test-only tooling such as [coverage](/tools/test-coverage.md) exists only in `nerva test`, never in either runtime. Backend roadmap: interpreter, then a fast dev backend, then an optimizing release backend.[^rfc014]

[^claude]: Project instructions
[^rfc014]: RFC-014 Backends
