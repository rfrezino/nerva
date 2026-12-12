---
type: Decision
title: "RFC-039: server handlers are function references"
description: "tcp_serve and http_serve take Class.fn, checked at compile time; a text literal is error E0613."
tags: [rfc, language, host]
status: accepted
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T23:30:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-039-server-handler-function-references.md
    title: RFC-039
  - id: serve
    resource: language/crates/nerva-check/src/checker/fn_arg.rs
    title: fn_arg.rs (serve_handler)
---

# Overview
- **Syntax**: no new AST node. A dotted name in argument 2 of a 3-argument `tcp_serve` or `http_serve` call is the reference (`handler_arg_index` in `visit.rs`). The interpreter still receives the name as text, so `nerva run` and a built binary behave the same.[^rfc]
- **Checked**: existence (E0101), visibility, layer rules, `needs` charged to the caller, and the signature (E0202 count, E0201 types: one `text` and `text` for `tcp_serve`; 3 to 5 `text` and `HttpResponse` for `http_serve`).
- **Host rule**: inside a host the handler must be a usecase's `run` (E0515). rosedb reads its log path through a `LogPath` contract so `ServeLine.run` can be the handler.
- **Graph, rename, review**: the reference is a `calls` edge and an `fn_ref` site, so `rename`, `graph` and `review` see it.
- **Text form**: `"Class.fn"` is error E0613 (message only, no autofix); the earlier warning stage was removed on 2026-12-11.

[^rfc]: RFC-039.
