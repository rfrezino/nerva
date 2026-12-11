---
type: Decision
title: "RFC-035 phase 1: canonical class function order and `protected`"
description: "The formatter now reorders class functions (public, protected, private, by name, tests last); `protected` exists and equals `private` until inheritance."
tags: [rfc, formatter, visibility]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T18:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-035-classes-fields-inheritance-visibility.md
    title: RFC-035
  - id: order
    resource: language/crates/nerva-fmt/src/order.rs
    title: order.rs
---

# Overview
"The formatter never reorders" (RFC-030) is reversed for one case: the functions of a class are printed public, protected, private, alphabetical inside each group, then `test` members in source order.[^order] Comments travel with their function (a comment owns the lines up to the member's last line, a trailing comment stays on it). `nerva_fmt::shape` applies the same order, so format round trips ignore member order. Every writer (`format`, `check` and `build` autoformat, `rename`, `new`) goes through the formatter, so none has its own ordering.

`Visibility` (public, protected, private) replaces the boolean `private` in the AST, `Sig` and the graph (`nerva graph` gains an optional `protected` array). No keyword means public. `protected` behaves exactly like `private` (E0609 outside the class and its tests, E0610 in a satisfying class) until a class can extend another.[^rfc]

[^order]: order.rs
[^rfc]: RFC-035
