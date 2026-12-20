# RFC-046: Accumulating loops: `let x: T`, `ListOps.try_fold`, `ListOps.map_with`

## Status
Built (owner direction, 2026-12-16). No new diagnostic code.

## Summary
A review of a realistic program (an expense ledger: CSV in, typed errors, totals per category, JSON out) found three gaps that all come from one fact: `let` is immutable, `for` runs only for effect, and a callback is a function name that cannot capture anything. Three small additions close them without adding mutation:
- `let name: Type = value`: the annotation types an empty list or `MapOps.new()` and is checked against the value.
- `ListOps.try_fold(items, init, Class.step)`: a left fold whose step returns a `Result`; the first `Err` is the result. It is the loop that stops at the first bad row.
- `ListOps.map_with(items, context, Class.f)`: `map` where `f(context, item)` also receives a value.

## Motivation
- The row loop that must stop at the first bad row, with the line number in the error, had to be a hand-written recursive function that carried the table, an index and an accumulator. Every program that validates a list writes that function.
- Rendering a `Map` as a list needed a second recursive helper only to pass the map to a callback.
- `let out = []` has no element type, so `fold(items, MapOps.new(), f)` worked only because `Any` unifies with anything; there was no way to say what the empty value holds.
- `MapOps.entries` was considered and not added: `ListOps.map_with(MapOps.keys(m), m, Class.line)` reads each value, and `keys` and `values` already share an order.

Customer impact: a validation loop is written once, with its error type visible on the step's signature, instead of as recursion an agent must read to trust.

## Design
- **Typed let.** `let name: Type = value` (any type the language writes in a signature). The checker resolves the type, checks the value against it (E0201 on a mismatch) and binds the name with the annotated type. `AST_VERSION` 19 to 20; the formatter prints the annotation; a type named only in an annotation counts as used for W0706.
- **`try_fold`.** `step(acc, item)` returns `Result<A, E>`; `A` must accept the accumulator. The call has the step's `Result` type. An empty list gives `Ok(init)`. A step that returns a plain value is E0201.
- **`map_with`.** `f(context, item) -> U`; the call is `List<U>`. The context must fit the first parameter.
- Both take a function name like `fold` (`Class.fn`, `Record.field` for `map_with`), so rename, `review` and the `needs` charge follow it unchanged.

## Alternatives considered
1. **Local mutation and `continue`** (later reversed by RFC-056). The usual fix; it brings assignment order, aliasing and loop-carried state into every function an agent must reason about. Rejected: a fold names its accumulator.
2. **Lambdas that capture.** Nerva has none on purpose (one way to name a function). `map_with` passes the one value that was needed.
3. **`MapOps.entries`.** Needs a generic pair type. Deferred until a program needs more than `map_with` gives.

## Agent impact
A loop is a call whose step has a typed signature; the early exit is the `Err` type of that signature. `nerva docs std` lists both ops, and the E0201 hint shows the call shape.

## Acceptance criteria
`nerva run` and a built binary agree on `try_fold` over success, failure and an empty list, on `map_with`, and on a typed empty `List` and `Map` (`std_batch26`); a wrong annotation, a non-`Result` step and a context of the wrong type are E0201.

## Unresolved
- `let` has no destructuring in Nerva, so there is no typed form of it; `let a, b = 1` and `let (a, b) = 1` are E0001 as before.
- `try_fold` takes a list; `range(n)` is already one, and a `Map` goes through `MapOps.keys(m)`.
- `rename` of a type also renames it inside a `let` annotation (checked).
