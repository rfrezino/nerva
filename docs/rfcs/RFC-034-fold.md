# RFC-034: fold

## Summary
`fold(xs, init, Class.fn)` reduces a `List<T>` to one value with a function name, extending RFC-033.

## Motivation
Summing, joining or scanning a list still needed a recursive helper with an index (`Checksum.step`, `LogScan.from` in `examples/rosedb`). `fold` says what is accumulated, not how to walk the list. It builds a value, so it is not a second spelling of `for` (RFC-022).

## Design
- `fold(xs, init, Class.fn)`: the callback is a bare `Class.fn` path in third position, resolved like the RFC-033 callbacks (`fn_arg_index` in `nerva-parser` gives the position: 2 for `fold`, 1 for the others).
- The callback takes exactly two parameters `(acc, elem)` (E0202 otherwise). `init` must fit `acc` and `elem` the list element type; the callback's return type must fit `acc` (E0201). The result type is the callback's return type.
- Left fold: `f(f(f(init, x0), x1), x2)`; an empty list gives `init`. No early exit: errors stay values, as in `map`.
- Effects, visibility, reference table (`fn_ref`), `rename` and the graph `calls` edge work as in RFC-033.

## Examples
```text
fold(range(5), 0, Sum.add)
```

## Alternatives considered
- Lambdas or a function type: rejected in RFC-033.
- `fold` with early exit over `Result`: adds control flow semantics; a recursive helper remains for that case.

## Agent impact
One more row in `nerva docs syntax`; the E0202 hint states the expected parameter count.

## Security and performance
No new authority: effects are charged to the caller. One call per element.

## Acceptance criteria
Conformance cases `types/fold_*` and `crates/nerva-cli/tests/list_hof.rs` (`nerva run` equals the built binary).

## Unresolved
Early exit.
