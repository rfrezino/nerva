---
type: Reference
title: Capabilities and test doubles
description: "Standard capabilities, the doubles a test binds, and how they are implemented today."
tags: [effects, testing]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T14:49:10Z' }
sources:
  - id: effects
    resource: docs/agent/effects.md
    title: "Agent docs: effects"
  - id: interp
    resource: language/crates/nerva-interp/src/interp.rs
    title: interp.rs
---

# Overview
A function declares what it uses with `needs`; a test binds a double for it. Doubles today: `Console` (`MemConsole`, `FixedStdin`), `Filesystem` (`MemFs`), `Clock` (`FixedClock`), `Env` (`FixedEnv`), `Args` (`FixedArgs`), `Random` (`FixedRandom`), `Config` (`FixedConfig`, `MemConfig`), `State` (`MemState`), `Http` (`MemHttp`), `Net` (`MemNet`).[^effects] Each test starts with nothing bound.

- **`MemHttp`** (no arguments): `http_serve` checks the handler's arity and returns at once, binding no port. There is no fake-request path; call the handler directly to test responses. This lets a one-line `Main.main` run in a test and be covered.
- **`MemNet`** (no arguments): `tcp_serve` checks that the handler takes one parameter and returns at once, binding no port. The handler is written `tcp_serve(port, Class.fn, 0)`; the text form `"Class.fn"` is error E0613 (RFC-039).
- **204 and 304** responses from `http_serve` carry no `Content-Type`; `Content-Length` stays.
- **How it is built:** capabilities are built-in functions, and the doubles are provider names matched in a Rust `match` in `nerva-interp` (the `Bind` arm), plus a provider table in `nerva-check`. A user cannot write a provider for a standard capability, and `bind Console to X` in an `application` is E0607 because it would break run/binary parity.[^interp]
- **Direction:** [RFC-032](/decisions/standard-capabilities-as-contracts.md) (draft) proposes making them contracts with Nerva base implementations.

Coverage labels uncovered functions that need a capability with no double: [coverage](/tools/test-coverage.md).

[^effects]: Agent docs: effects
[^interp]: interp.rs
