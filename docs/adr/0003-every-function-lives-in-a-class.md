---
status: accepted
---

# Every function lives in a class, one class per file

All functions belong to a `class`, and a source file holds one class. A class is a named group of functions. `class X satisfies C` replaces the earlier `implementation` form, so there is one construct for both grouping and satisfying a contract. There are no free functions (E0701, a hard error). Calls are always qualified, `Class.fn(x)`, including calls inside the same class.

The goal is that an agent can own a unit of work (one class, its tests) without editing the same file as another agent, and that `nerva impact` and diagnostics name a unit an agent can claim.

## Considered Options

- Free functions plus an advisory "one declaration per file" warning: weaker for agents, and functions have no stable owner to claim.
- Class = record plus methods with `self`: functions with no data (services, helpers) would need a second construct.
- Keep `implementation` beside `class`: two overlapping constructs, against one way per construct (RFC-021).
- Inheritance: rejected; reuse goes through contracts (ADR 0002).

## Consequences

- Supersedes the "hard errors are only import cycles, architecture violations and non-canonical formatting" decision in RFC-000: E0701 is a fourth hard error. One class per file stays advisory (W0707).
- Prototype scope: classes have no fields yet (stateless). State and instances wait for the memory model (RFC-011). Data stays in records.
- Tests do not live in classes: they live in `test for` blocks in their own files (ADR 0004).
- No inheritance, no methods with `self`, no unqualified sibling calls. Each is a possible later RFC.
- A class name stands for all its functions in `nerva impact --changed=Class`.
- Languages agents already know (Java, TypeScript, Python) use classes, which narrows the training-data gap (issue 1).
