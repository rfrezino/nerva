# RFC-004: Type system and domain types

## Summary
Nerva is statically and nominally typed. Domain types are first-class and recommended, not forced. Every public signature is fully annotated; there is no cross-module inference. Annotations stay mandatory on `private` functions too (RFC-028).

## Motivation
Types are the main place an agent learns what a function may do. Explicit signatures at module boundaries also serve the compilation-speed requirement (RFC-013): a module compiles against its dependencies' signatures only.

## Design
- Nominal types: `type CustomerId = integer` is a new type, not an alias. The compiler recommends domain types (diagnostic level: recommendation) and never requires them.
- No null. Absence is `Option<T>`; failure is `Result<T, E>` (RFC-010).
- Immutable by default; mutation is explicit in the binding and the signature. (RFC-035 phase 2 amends this: the fields of a class instance are mutable unless `readonly`; locals, records and lists stay immutable.)
- Built-in generic types: `Option<T>`, `Result<T, E>`, `List<T>`.
- Prototype scalars: `integer` (64-bit), `decimal` (exact: 128-bit mantissa plus scale, normalised, never binary floating point), `text`, `boolean`, `unit`. Money is not built in: an application declares its own (`type Price = decimal`, or a record with an amount and a currency).
- Records: `type R { a: T }` with positional construction `R(x)` and field access `r.a`. A newtype `type X = integer` is unwrapped only with `raw()`.
- Exhaustive matching over sum types; a missing case is an error.
- No implicit numeric conversion; conversions are explicit calls.
- Constrained generics only (bounds are named contracts or traits); no specialization tricks, to limit generic bloat (RFC-013).
- Local inference inside a function body is allowed; public items must be annotated (and so must `private` functions, RFC-028).
- Effects appear in signatures (`needs Clock`, RFC-001) and are part of the type of a function.

## Examples
Illustrative syntax only; the prototype subset is fixed in RFC-021.
```
type CustomerId = integer
type Money { amount: decimal, currency: Currency }
fn find(id: CustomerId) -> Result<Option<Customer>, DbError> needs Database
```

## Alternatives considered
- Structural typing: less ceremony, hides domain mistakes (passing an `OrderId` as a `CustomerId`).
- Whole-module inference: shorter code, breaks separate compilation and agent readability.
- Forced domain types: noisy for small apps, against "deliberate simplicity".

## Agent impact
Annotated signatures are the contract an agent works against. Diagnostics for a type mismatch carry the expected and actual types and, where one exists, the explicit conversion to call.

## Unresolved
- Generic bounds: contracts as bounds, or a separate trait notion.
- How effects interact with generics (shared with RFC-001).
- Numeric tower: only 64-bit `integer` and the exact `decimal` exist; sized integers are undecided.
- Record literals with named fields, and generic records.
