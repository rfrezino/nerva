# RFC-001: Effects and capabilities

## Summary
Functions are pure or effectful. An effectful function declares the capabilities it needs. There is no ambient authority: code can only touch the outside world through a capability value it was given.

## Motivation
Capability-safe effects is the strongest idea in the design. One mechanism gives testability without mocks, supply-chain safety (a dependency cannot read files it was not granted), reliable test impact analysis, and a clear unit of work for agents.

### Why this needs language semantics
A linter or CI rule on an existing language (Go, TypeScript) can approximate this, but cannot guarantee it: ambient imports (`os`, `fs`), reflection and dynamic loading bypass import checks. Pants showed that import inference misses runtime string imports. Closing the gap requires effects in the type system, no ambient authority, and limited reflection. The baseline experiment (issue 3) measures how much of the benefit a linter-only setup recovers.

## Design
- Pure functions cannot call effectful ones. Effectfulness is visible in the signature.
- Capabilities are interfaces with default implementations: console, filesystem, clock, randomness, network, HTTP, env, process, logging, config, database, crypto.
- Capabilities are contracts from the standard environment; application contracts use the same `needs` and `bind` (ADR 0002). They are bound at application composition (RFC-006); no global access.
- Reflection and dynamic loading are limited so static analysis stays complete. Where analysis is incomplete, impact analysis widens the test scope.
- Tests substitute capabilities by binding alternative implementations; no mocking framework.
- **Purity is derived, not written:** a function with no `needs` is pure; one with `needs` is unpure and the list names what it depends on and does not control (disk, network, clock, a database contract). There is no separate `unpure` keyword (ADR 0002). `nerva inspect --symbol=<name>` and `check --dump=ir` report `pure` per function and, per class, the union of its external dependencies.
- Impact analysis uses the effect graph: a change to a capability implementation selects the tests that bind it.

## Examples
Illustrative syntax only.
```
fn total(items: List<Item>) -> Money            // pure
fn stamp(order: Order) -> Order needs Clock     // effectful
test "Stamps order" { bind Clock to FixedClock(t0); assert stamp(o).at == t0 }
```

## Alternatives considered
- Linter plus CI on an existing language: cheaper, not enforceable against reflection or transitive dependencies.
- Algebraic effect handlers (Koka): more general; more complex for agents to produce consistently.
- Ambient access with test-time mocking: the status quo; defeats supply-chain and impact-analysis goals.

## Agent impact
Signatures state what code may do, so an agent can scope a task to a function and its declared capabilities. Diagnostics for missing capabilities carry a suggested fix (add `needs X`).

## Unresolved
- Capability granularity is contract granularity (ADR 0002): decided per standard contract, not by a separate list. The prototype uses one contract per name in the list above.
- Capability attenuation (a read-only view of a directory).
- How effects interact with generics.
