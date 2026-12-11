# RFC-011: Memory model and ownership (outline)

## Summary
Ownership with no tracing collector, inferred lifetimes and value semantics (RFC-000 decision 1). Outline only: it is accepted before bootstrap and before any native backend.

## Motivation
Performance goals require compile-time memory safety without a garbage collector. A compiler written in Nerva (bootstrap) is the first large program that tests this model.

## Design (to be written)
- Value semantics with moves by default; borrows are explicit at call boundaries.
- Lifetimes are inferred inside a function; public signatures state ownership of parameters and results.
- Ownership diagnostics explain which binding owns a value and where it moved (issue 4).
- Foreign memory is wrapped in owning types (RFC-003).
- Interaction with tasks (RFC-012): values sent to a task are moved or immutably shared.

## Unresolved
- Inference algorithm, taken from Hylo-style value semantics or Rust-style borrowing.
- Whether reference-counted shared ownership exists as a library type.
- Interpreter representation of ownership before native codegen.

> Note (RFC-035): class instances are reference-counted handles (`Arc`), local to a task: they cannot be passed to `spawn` or returned from a task unless every field is `readonly` (E0712). Ownership and lifetimes remain open here.
