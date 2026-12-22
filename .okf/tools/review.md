---
type: Feature
title: "nerva review"
description: "Diff since a git commit: product (one line per usecase), needs review by cause, business and plumbing one line each, counts."
tags: [cli, review, layers]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-11T23:00:00Z' }
sources:
  - id: rfc
    resource: docs/rfcs/RFC-037-enforced-business-logic-boundary.md
    title: RFC-037
  - id: review
    resource: language/crates/nerva-cli/src/commands/review.rs
    title: review.rs
  - id: units
    resource: language/crates/nerva-cli/src/commands/review/units.rs
    title: units.rs
---

# Overview
`nerva review <path> <base-commit> [--format=json]` (RFC-037 D6) rebuilds the base program in memory from `git ls-tree` and `git show` (read-only `git`, run inside the project folder), parses and checks it with the same code as `check` (`analyse_parsed`), and compares it with the working tree by declaration.[^review]

Every declaration is a unit keyed by name (`Class.fn`, `Class` header, `type`, `record`, contract, composition). Its extent is its line, with the `//` lines above, up to the next sibling; texts are compared per line with trailing whitespace trimmed. Equal text in another file is `moved`.[^units] Units route to BUSINESS (usecases, and types, records, contracts and plain classes of `usecase/` or an unknown folder) or PLUMBING (`infra`, `host`, composition and their folders). Tests per unit come from `graph::impact`; the confidence is `incomplete` when any changed name is not in the graph (types and records always are not).

PRODUCT prints first: one line per usecase that is new, removed, or whose description or behaviour changed; then NEEDS REVIEW grouped by cause (`review/group.rs`), then BUSINESS and PLUMBING one line per unit. Text shows no source; JSON keeps `before`/`after`.

NEEDS REVIEW also lists a plumbing function that gained a read of `env_or`, `env_get`, `env_list`, `args` or `config_load` (counted per builtin and literal key), and a new `needs` only on an existing function or a new public usecase function beyond its usecase's needs.

Exit 0 head and base check, 1 either does not, 2 usage. It never formats, places or writes. Limits: base text is not formatted, a rename inside a file is removed plus added, a base file that does not parse contributes no units. See [decision](/decisions/review-command.md).

[^review]: review.rs
[^units]: units.rs
