---
type: Decision
title: "RFC-038 phase 6: the `host` keyword"
description: "host Name [\"description\"] { fn run() }: fourth DeclKind, host/ folder, outermost layer, start <Host> runs Host.run, E0510, E0513, E0514, E0515, E0517."
tags: [rfc, language, layers, errors]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T22:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-038-intent-keywords-for-declarations.md
    title: RFC-038
  - id: structure
    resource: language/crates/nerva-check/src/structure.rs
    title: structure.rs
  - id: call
    resource: language/crates/nerva-check/src/checker/call.rs
    title: call.rs
  - id: app
    resource: language/crates/nerva-check/src/checker/app.rs
    title: app.rs
---

# Overview
`host` is a contextual word like `usecase`: it parses with the class header (optional description), `DeclKind` gains `Host` and `AST_VERSION` is 18. A host has no `satisfies`, so it lowers like a usecase and `Host.run` is a plain function.[^rfc]

`host` is in `LAYERS`, the outermost rank. `structure` reports a host outside `host/` (E0510), no public `run` or another public function (E0517), and a field, `extends`, `satisfies` or `protected` function (E0513; E0502 is skipped).[^structure] `kind_check` rewrites the caller rules: a host is called only by `start`, composition and tests (E0514, a host calling a host included), and a host calls only a usecase's `run` and no plain class function that declares `needs` (E0515; transitive because a helper that reaches `needs` must declare them, E0301); an infra call from a host is E0505.[^call]

`start Http` is parsed bare or dotted; `AppDecl::start_fn` appends `.run` to a bare name and every consumer (checker, graph, lint, interpreter) uses it, so `nerva run` and a built binary share the entry. A bare name that is not a host is E0515.[^app] A second `start` in one composition is E0611 (`AppDecl::extra_starts`, serialised only when non-empty, so AST and IR stay unchanged). A host may `need Env` and `Args`: `raw_env` skips code whose enclosing class is a host, so E0606 still fires in usecase, infra and plain layered classes.

[^rfc]: RFC-038
[^structure]: structure.rs
[^call]: call.rs
[^app]: app.rs
