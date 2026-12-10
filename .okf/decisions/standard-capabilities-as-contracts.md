---
type: Decision
title: "RFC-032: standard capabilities as contracts (draft)"
description: "Proposal to make standard capabilities real contracts with Nerva base implementations; not decided."
tags: [rfc, effects]
status: draft
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T14:49:10Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-032-standard-capabilities-as-contracts.md
    title: RFC-032
  - id: rfc6
    resource: docs/rfcs/RFC-006-dependency-injection-and-composition.md
    title: RFC-006
---

# Overview
RFC-001 and ADR 0002 decide only the principle: capabilities and application contracts share `needs`/`bind`. RFC-006 and RFC-027 forbid binding a capability in an `application` (E0607) and say no production provider mechanism exists, because it would break `nerva run` versus binary parity.[^rfc6] RFC-032 lays out three options (keep doubles in Rust; contracts in std with Nerva base implementations; user-written providers in tests only) and recommends the third first.[^rfc]

Status: **draft, needs the owner's decision**. Open questions: production selection without breaking parity, the fate of E0607, granularity, and the performance budget for `Console` and `State`. Current behaviour: [capabilities and doubles](/tools/capabilities-and-doubles.md).

[^rfc]: RFC-032
[^rfc6]: RFC-006
