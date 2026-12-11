# Coverage of the original proposal

Maps "Designing a Programming Language for the AI Era" (the long proposal) to these RFCs. Rev 29 and RFC-000 are authoritative where they differ (RFC-000 decisions 14 and 15). `Draft` = written; `Reserved` = title only; `Built` = in the prototype's conformance suite.

| Proposal section | RFC | Status |
|------------------|-----|--------|
| 2, 3, 25 Philosophy, principles, what to avoid | RFC-022 | Draft |
| 4 Domain types | RFC-004; recommendation in RFC-023 | Draft |
| 5 Architecture enforcement | RFC-005 | Draft |
| 6 Dependency injection, containers | RFC-006 (no container construct) | Draft |
| 7, 16 Replaceable effects, pure vs effectful | RFC-001 | Draft; Built for Clock, Console, Filesystem |
| 8 Native testing | RFC-007 | Draft; Built (tests, bind, assert) |
| 8.4 to 8.9 Test graph, impact, caching | RFC-008 | Draft; selection and `nerva impact` Built, caching later |
| 9, 14 Contracts, implementations, packages, versioning | RFC-002; RFC-015, RFC-016 | Draft; Reserved. RFC-002's two registries are prototyped by `services/registry` (contracts and packages per account; a package's `satisfies` list is a claim, nothing runs the conformance suite yet); RFC-015, RFC-016 and RFC-018 remain reserved |
| 10 Compiler as central authority, limits, formatting | RFC-023; formatter in RFC-021; RFC-030 | Draft; Built (`check` auto-formats; the `nerva format` command was removed, RFC-038 D8, E0901 under `--read-only`, limits as W07xx warnings) |
| 11 Agent diagnostics | RFC-009 | Draft; Built (`check`, `--format=json`); `--changed` Built |
| 12 Parallel development, agent coordination | RFC-005 (layers); ownership out of scope (decision 17) | Draft |
| 13 Memory, concurrency, native compilation | RFC-011 (outline), RFC-012, RFC-014 | Outline; Reserved; Draft |
| 15 Errors | RFC-010 | Draft |
| 17 Toolchain CLI | RFC-019 | Drafted, prototype with a local-directory toolchain source (pin, launcher, `toolchain list`, `toolchain fetch`, lock); partly Built (`check`, `test`, `run`, `graph`, `impact`, `inspect`, `format`, `new`); `build`, `package` stubs |
| 18 End-to-end example | `example-billing.md` | Draft |
| 19, 22 Objections, success measures | `../experiments/success-measures.md`, `baseline-go-typescript.md` | Design only |
| 20 Technical foundation (LLVM) | RFC-013, RFC-014 | Draft |
| 21 Roadmap | `.claude/thoughts/plans/` | Phases 0 to 5 and the RFC base implementation (A to H) built |
| 7, 16 (extension) Process I/O, standard built-ins | RFC-024 | Draft; Built (`args`, `read_stdin`, `out`, `err`, exit status, text/list/filesystem built-ins; `examples/coreutils`) |
| 11, 17 (extension) Reference graph, `explain --refs`, `rename` | RFC-029 | Draft; Built (checker-recorded reference table, `nerva explain --refs`, `nerva rename`, E1101 to E1104, `related` diagnostics) |
| 24 Open questions | the Unresolved section of each RFC | Spread out |
| Appendix A Vocabulary | `../GLOSSARY.md` | Done |

## Appendix B numbering

| Proposal | Topic | Here |
|----------|-------|------|
| RFC-001 | Philosophy | RFC-022 |
| RFC-002 | Syntax and formatting | RFC-021 |
| RFC-003 | Type system | RFC-004 |
| RFC-004 | Memory safety | RFC-011 |
| RFC-005 | Modules and packages | RFC-015 (packages); module layout in RFC-005 |
| RFC-006 | Architecture | RFC-005 |
| RFC-007 | Interfaces and contracts | RFC-002 |
| RFC-008 | DI and composition | RFC-006 |
| RFC-009 | Replaceable capabilities | RFC-001 |
| RFC-010 | Native testing | RFC-007 |
| RFC-011 | Test graph and impact | RFC-008 |
| RFC-012 | Diagnostics and agent interface | RFC-009 |
| RFC-013 | Structural complexity | RFC-023 |
| RFC-014 | Interface and implementation ecosystem | RFC-002, RFC-018 |
| RFC-015 | Effects and errors | RFC-001, RFC-010 |
| RFC-016 | Concurrency | RFC-012 |
| RFC-017 | Incremental compilation | RFC-013 |
| RFC-018 | Code generation and runtime | RFC-014 |
| RFC-019 | Package security, reproducible builds | RFC-016 |
| RFC-020 | Agent coordination | out of language scope (decision 9); RFC-020 here is the agent workflow and conformance pipeline |

## Still open
Reserved with no draft: RFC-012 concurrency, RFC-015 package format, RFC-016 signing, RFC-018 registry governance, RFC-019 toolchain CLI, RFC-020 agent workflow. Not built: formatter, `check --changed`, `new`, `build`, `format`, `inspect`, `package`; layers, composition and complexity checks (RFC-005, RFC-006, RFC-023).

RFC-017 (embedded documentation, `nerva docs`) is drafted.
