# RFC-033: List higher-order functions

## Summary
`map(xs, Class.fn)`, `filter`, `all` and `any` over `List<T>`. The second argument is a function name, not a value. No lambdas, no function type, no new AST node.

## Motivation
The RFC-024 builtins stood in for a declarative "apply to every element" and left agents writing a recursive helper plus an index for each. This is not a second spelling of `for` (RFC-022 rejected-features check): `for` runs side effects, these build a value and say what, not how.

## Design
- The callback is a bare `Class.fn` path. It parses as a `Var`; only these four builtins give it meaning (`FN_ARG_BUILTINS` in `nerva-parser`).
- Types: `map: (List<T>, fn(T) -> U) -> List<U>`; `filter: (List<T>, fn(T) -> bool) -> List<T>`; `all`/`any: (List<T>, fn(T) -> bool) -> bool`. The checker types them as a special case, like `append`.
- Effects: the callee's `needs` are charged to the caller at the reference site (E0301). Visibility is the same as a call (E0609, E0101).
- The callee takes exactly one parameter (E0202). A non-name, a local or a wrong type is E0201. `all` and `any` short-circuit. A `Result`-returning callback gives a list of `Result`s; errors stay values.
- Reference table: new site kind `fn_ref` (RFC-029); `rename` edits it. The graph draws a `calls` edge, so `impact` and test selection follow it.
- Contract operations (`Contract.op`) are not accepted in v1.

## Examples
```text
filter(split_words(text), Words.is_long)
```

## Alternatives considered
- Lambdas: need a new AST node, a closure value, capture and effect rules and formatter syntax.
- A function type: a new `Ty` and `Value` for one use.
- A string name as in `http_serve`: untyped and absent from the reference table.

## Agent impact
Shorter programs, one hop in `nerva docs syntax`. The fix hint on E0201 says "pass a function name".

## Security and performance
No new authority: effects are charged to the caller. One normal call per element.

## Acceptance criteria
Conformance cases `types/hof_*` and `crates/nerva-cli/tests/list_hof.rs` (including `nerva run` equals the built binary).

## Unresolved
Contract operations as callbacks; extra context argument. `fold` is closed by [RFC-034](RFC-034-fold.md).
