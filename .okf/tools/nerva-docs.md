---
type: Feature
title: nerva docs
description: Agent-facing language docs compiled into the toolchain binary from docs/agent/*.md.
tags: [cli, docs, agents]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T13:13:07Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-017-embedded-documentation.md
    title: RFC-017
  - id: claude
    resource: CLAUDE.md
    title: Project instructions
---

# Overview
`nerva docs` prints a short description of the language for a coding agent; `nerva docs <topic>`, `--list` and `all` give more. The sources are `docs/agent/*.md`, embedded in the binary and versioned with it.[^rfc]

Rules for changing them:[^claude]
- Any new or changed language feature, builtin, diagnostic code, CLI command or flag, or behaviour change updates these files in the same change.
- Keep the core page small; size limits are enforced by `language/crates/nerva-cli/tests/docs.rs` (core 16000, topic 24000 bytes).
- Every code example must be valid: the tests run `nerva check` and `nerva test` on them.
- Derive docs from the language, never from a benchmark or task spec.
- After editing, reinstall the CLI to see them: `cargo install --path language/crates/nerva-cli --force --locked`.

[^rfc]: RFC-017
[^claude]: Project instructions
