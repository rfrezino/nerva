---
status: accepted
---

# Capabilities and application contracts share one mechanism (`needs`)

A function declares everything it uses with `needs X`, whether X is a standard capability (Clock, Filesystem) or an application contract (InvoiceRepository). Both are contracts, both are satisfied by bindings, and tests rebind both the same way. A capability is just a contract from the standard environment that reaches outside the program.

## Considered Options

- Separate mechanisms (effects for the standard environment, dependency injection for application contracts, as the long proposal's `requires` vs capability interfaces suggest): two ways to substitute a dependency, against the one-canonical-way principle.
- Algebraic effect handlers (Koka): more general, harder for agents to produce consistently (RFC-001).

## Consequences

- The effect system carries every application dependency, so its interaction with generics (RFC-001, RFC-004) matters more.
- Capability granularity (RFC-001) is contract granularity: decided per contract, not by a separate list.
- RFC-040 keeps the one mechanism and adds a class-level `needs` for contracts only (capabilities stay per function, so purity stays per function) and an optional `needs` on a contract operation, which caps what its implementations may use (enforced for `std` contracts) without obliging callers to declare it.
