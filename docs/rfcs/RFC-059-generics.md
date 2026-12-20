# RFC-059: Generic functions and record types

## Status
Built (owner direction, 2026-12-20). No new diagnostic code: E0201 (a type parameter used as something it is not, or arguments that disagree), E0102 (wrong number of type arguments, unknown type), E0001 and E0103 at parse time.

## Summary
A function may take type parameters, `fn first<T>(xs: List<T>) -> Option<T>`, and a record type too, `type Pair<A, B> { left: A, right: B }`. The type arguments are inferred at every call, construction and field read; nothing is written at the call site. Contract operations, enums, classes and aliases are not generic.

## Motivation
`List`, `Option`, `Result`, `Map` and `Set` were generic, but a program could not define its own container or helper. A `first`, a `swap` or a `Page<T>` had to be written once per element type, or typed `Any`, which switches the checker off for the value.

Customer impact: a service that returns `Page<Invoice>` and `Page<Customer>` from the same type, or shares a `pick_first` helper between lists of any element, keeps full type checking instead of duplicating code or giving up types.

## Design
- **Syntax.** `fn name<T, U>(...)` and `type Name<A, B> { ... }`. A function inside a class is the same. Parameters are plain names; a repeated one is E0103. `AST_VERSION` 23 to 24 (`FnDecl.type_params`, `RecordDecl.type_params`).
- **Inference.** At a call the checker binds each type parameter from the arguments, left to right, the first binding winning. Each argument is then checked against its parameter with the bindings applied, so `both<T>(a: T, b: T)` called with `(1, "x")` reports E0201 at `"x"`. The result type has the bindings applied. A parameter nothing binds (`None`, an empty list) is `Any`, as for `None` elsewhere.
- **Opaque parameters.** Inside the function a type parameter is equal only to itself: it can be passed, stored in a record or list and returned; arithmetic, comparison and field access on it are E0201. There are no bounds and no way to call an operation on a `T`.
- **Generic records.** `Pair<integer, text>` is its own type: `Pair<integer, text>` and `Pair<text, integer>` are not compatible. Construction infers the arguments from the fields, a field read substitutes them, and a record update `Pair(..p, left: 2)` keeps them. A generic record named without its arguments is E0102.
- **Not generic.** Contract operations (a type parameter there is E0001), enums, classes, newtype aliases.
- **Callbacks.** A generic function named as a callback (`map(xs, Main.ident)`) reads its type parameters as unknown.
- **Run and build.** Values carry no type arguments at run time, so the interpreter and a built binary run the same code; nothing in `nerva-interp` changes.

## Examples
```
type Pair<A, B> { left: A, right: B }

class Pairs {
  fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A> { Pair(left: p.right, right: p.left) }
}
```

## Alternatives considered
- **Bounds (`T: Ordered`).** Needed for generic sort or sum; there is no trait or contract-bound mechanism to hang them on. Not added: a generic function takes a function name for the operation (`sort_by(xs, Item.name)`), as the std does.
- **Explicit type arguments at calls (`first<integer>(xs)`).** Inference covers every case here; the only ones it cannot (an empty list) are fixed by annotating the `let`.
- **Generic contract operations.** Out of scope: an implementation would need the same bindings checked at every `bind`. Std keeps using `Any` for its type-directed operations.
- **Generic enums and classes.** Not needed yet; a generic enum needs the match checker to substitute payloads.

## Agent impact
The agent docs gain one short section (`nerva docs types`). The error for the common mistake, using a `T` as a number, says `expected integer, found T`, which names the parameter.

## Security and performance
No runtime cost: type arguments exist only in the checker.

## Acceptance criteria
- `tests/generics.rs`: `nerva run`, `nerva test` and a built binary agree for generic functions and a generic record; misuse is refused; the formatter keeps the parameter lists.
- Conformance: `types/generic_arguments_disagree` (E0201), `types/generic_parameter_is_opaque` (E0201), `types/generic_record_arity` (E0102).

## Unresolved
- Bounds, so a generic function can order or add its elements.
- Generic enums (`type Maybe<T> = ...`), which need payloads in the match checker.
- Whether a generic callback should be checked against its use site instead of reading its parameters as unknown.
