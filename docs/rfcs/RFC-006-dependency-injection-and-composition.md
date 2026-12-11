# RFC-006: Dependency injection and composition

> Renamed by RFC-038 D6: the keyword was `application`, now `composition` (the old spelling still parses and is W0712).

## Summary
There is no separate DI system. A function declares what it `needs`; a `composition` declaration in the composition root binds an implementation to each contract. The compiler checks the whole assembly. Resolution is compile-time by default.

## Motivation
DI frameworks are chosen per project and hide the dependency graph from the compiler. One built-in mechanism makes composition explicit, checkable and replaceable in tests (ADR 0002).

## Design
- **One mechanism:** capabilities and application contracts are both contracts, both used with `needs`, both satisfied by bindings (ADR 0002).
- **Composition:** `composition Name { bind Contract to Implementation; start Class.fn }`, legal only in the composition root (RFC-005). There is no `container` construct and no registration language.
- **One class, several contracts:** `class X satisfies A, B { ... }` implements every operation of both. It is checked against each contract (E0603 names the one at fault, E0502 once per class, E0608 for a contract listed twice). Binds stay explicit: `bind A to X` and `bind B to X`; there is no auto-binding. The same operation name in two contracts needs the same signature in both. A binding cycle follows only the operations of the bound contract, so a class may use one of its contracts from the other.
- **Capabilities are not bound in a `composition`:** `bind Console to X` is E0607. Capabilities come from the host; doubles exist only in tests (E0404 elsewhere), and a production provider mechanism does not exist (`nerva run` and a built binary would otherwise differ). Bind a contract of your own that needs the capability instead.
- **Lifetimes:** each binding is `application`-lived (default, one instance) or `call`-lived (a new instance per top-level entry such as a request). A binding may not depend on a shorter-lived one. Provisional: two lifetimes only. Not implemented in the prototype: every binding behaves as `application`-lived, and the lifetime-mismatch check does not exist yet.
- **Checks (E06xx):** missing binding, duplicate binding, dependency cycle, lifetime mismatch, implementation that does not satisfy the pinned contract version, and use of an implementation's details outside the root.
- **Resolution:** static when the root is known; release builds devirtualize. Only contracts declared as plugin points resolve at runtime (RFC-013, RFC-014).
- **Tests** rebind contracts with `bind` inside the test and do not touch the composition declaration (RFC-007).

## Examples
Illustrative syntax only.
```
fn create(c: CustomerId, t: Money) -> Result<InvoiceId, InvoiceError> needs InvoiceRepository
composition Billing {
  bind InvoiceRepository to PostgresInvoiceRepository
  start HttpServer.run
}
```

## Alternatives considered
- A container language with scopes and providers: another thing to learn and to vary between projects.
- DI libraries: invisible to the compiler.
- Service locator: hides needs, defeats impact analysis.

## Agent impact
Missing or duplicate bindings are compile errors with the contract named; an agent can implement a contract without knowing which application uses it.

## Security and performance
Static resolution removes dispatch cost in release builds. Plugin points are the only runtime-resolved dependencies and are listed in package metadata.

## Acceptance criteria
Conformance cases for each E06xx check; a binding swapped in a test leaves the production composition declaration unchanged.

## Unresolved
- Whether `call` lifetime is enough, or per-task lifetimes (RFC-012) are needed.
- Configuration values: resolved by RFC-025 (one startup-loaded `Config` store read through config contracts bound like any other).
- Syntax for plugin points.
