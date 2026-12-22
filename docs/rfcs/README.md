# Nerva RFC index

| RFC | Title | Status | Owner |
|-----|-------|--------|-------|
| [RFC-000](RFC-000-decisions.md) | Decisions record | Draft | |
| [RFC-001](RFC-001-effects-and-capabilities.md) | Effects and capabilities | Draft | |
| [RFC-002](RFC-002-two-registry-contracts.md) | Two-registry contract model | Draft | |
| [RFC-003](RFC-003-interop-ffi.md) | Interop and FFI | Draft | Prototype: C calls by name |
| [RFC-004](RFC-004-type-system.md) | Type system and domain types | Draft | |
| [RFC-005](RFC-005-architecture-profiles.md) | Architecture profiles | Draft | |
| [RFC-006](RFC-006-dependency-injection-and-composition.md) | Dependency injection and composition | Draft | |
| [RFC-007](RFC-007-native-testing.md) | Native testing | Draft | |
| [RFC-008](RFC-008-test-impact-and-caching.md) | Test impact analysis and caching | Draft | |
| [RFC-009](RFC-009-diagnostics.md) | Diagnostics format | Draft | |
| [RFC-010](RFC-010-error-model.md) | Error model (Result) | Draft | |
| [RFC-011](RFC-011-memory-model.md) | Memory model and ownership | Outline | |
| RFC-012 | Concurrency and structured tasks | Draft (prototype subset built) | |
| [RFC-013](RFC-013-compilation-model.md) | Compilation model and speed | Draft | |
| [RFC-014](RFC-014-backends.md) | Backends (interpreter, dev, release) | Draft | |
| [RFC-015](RFC-015-packaging-and-distribution.md) | Packaging and distribution (source, checksum, binaries) | Draft | |
| RFC-016 | Package signing and supply-chain (title provisional) | Reserved | |
| [RFC-017](RFC-017-embedded-documentation.md) | Embedded documentation: per-version agent docs (`nerva docs`) | Draft | |
| RFC-018 | Registry governance (title provisional) | Reserved | |
| [RFC-019](RFC-019-toolchain-resolution.md) | Toolchain resolution (the `nerva` launcher; CLI surface still reserved) | Draft | |
| RFC-020 | Agent workflow and conformance pipeline (title provisional) | Reserved | |
| [RFC-021](RFC-021-prototype-syntax.md) | Prototype syntax (provisional) | Draft | |
| [RFC-022](RFC-022-philosophy-and-rejected-features.md) | Philosophy, principles and rejected features | Draft | |
| [RFC-023](RFC-023-structural-limits-and-recommendations.md) | Structural limits, diagnostics levels and recommendations | Draft | |
| [RFC-024](RFC-024-process-io-and-stdlib-builtins.md) | Process I/O and standard built-ins | Draft | |
| [RFC-025](RFC-025-application-configuration.md) | Application configuration: one startup-loaded config behind the `Config` capability | Draft | |
| [RFC-026](RFC-026-agent-facing-toolchain.md) | Agent-facing toolchain: test ids, error kinds, explain, watch | Draft | |
| [RFC-027](RFC-027-backlog-closure.md) | Backlog closure: coreutils coverage, multi-contract satisfies, capability binds, Args | Draft | |
| [RFC-028](RFC-028-member-visibility.md) | Member visibility: `private` functions | Draft | |
| [RFC-029](RFC-029-reference-graph-refactoring.md) | Reference graph and refactoring: `explain --refs`, `rename` | Draft | |
| [RFC-030](RFC-030-automatic-formatting.md) | Automatic formatting: `check` canonicalises, `--read-only` for CI | Draft | |
| [RFC-031](RFC-031-test-coverage.md) | Test coverage: `nerva test --coverage[=N]` | Draft | |
| [RFC-032](RFC-032-standard-capabilities-as-contracts.md) | Standard capabilities as contracts with Nerva base implementations | Draft | |
| [RFC-033](RFC-033-list-higher-order-functions.md) | List higher-order functions: `map`, `filter`, `all`, `any` over a function name | Draft | |
| [RFC-034](RFC-034-fold.md) | `fold(xs, init, Class.fn)`: a left fold over a function name | Draft | |
| [RFC-035](RFC-035-classes-fields-inheritance-visibility.md) | Classes with fields, single inheritance, `protected`, and canonical function order | Accepted | Design only; supersedes parts of decisions 21 and 38 |
| [RFC-036](RFC-036-structured-errors.md) | Structured errors: fieldless enum types as error kinds | Accepted | Phases 1 and 2 built; phase 3 (`map_err`) dropped; evidence `examples/rosedb/GAPS.md` rows 12 and 20 |
| [RFC-037](RFC-037-enforced-business-logic-boundary.md) | Enforced separation of business logic from plumbing, and `nerva review` | Accepted | D6 (`nerva review`) is built; D3 to D5 are built through RFC-038; raw capabilities in a usecase stay open |
| [RFC-038](RFC-038-intent-keywords-for-declarations.md) | Intent keywords for declarations: `usecase`, `infra`, `host`; `domain` merged into the business layer | Accepted | Phases 1 to 6 are built and the transitional forms removed (old folders E0614, `application` a parse error); amends RFC-037 D1 and D5; `nerva review` (RFC-037 D6) uses the kinds; renames the `application` root keyword to `composition` |
| [RFC-039](RFC-039-server-handler-function-references.md) | Function references for server handlers | Accepted | Built; a text handler is E0613 |
| [RFC-060](RFC-060-signature-and-removal-changes.md) | `add-param`, `remove-param`, `add-field`, `remove-field`, `remove` | Draft | Built |

New RFCs follow [TEMPLATE.md](TEMPLATE.md) (adds Security and performance, Acceptance criteria). RFC-001 to RFC-004, RFC-009 to RFC-011, RFC-013, RFC-014 and RFC-021 predate it and lack those two sections. See [COVERAGE.md](COVERAGE.md) for how the original proposal maps to these RFCs.
