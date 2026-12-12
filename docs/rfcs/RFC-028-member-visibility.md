# RFC-028: Member visibility: `private` functions

## Summary
Functions are public by default. `private fn` (and `private unsafe extern "C" fn`) restricts a class function to its own class and to the tests of that class (`test for Class`). The change is compile-time only: parse, check, format and tooling. `nerva run` and a built binary behave identically.

## Motivation
Before this, every function of a class was callable from any importing module, so a class's public surface was its whole body and nothing could be refactored safely. Authors need to hide helpers; agents reading `nerva explain` need the surface without reading source.

## Design
- **Syntax.** `private` goes immediately before `fn` or `unsafe` in a class member position. It is recognised contextually (not added to `KEYWORDS`), so `private` stays a valid identifier elsewhere. `private` anywhere else (contract bodies, top level) is a plain E0001.
- **No `public` keyword.** Public is the default. `public fn` is E0001 ("functions are public by default", fix "remove `public`"), so there is one way to write each thing.
- **Scope is the class.** Calls are always qualified `Class.fn`, so the caller's class is known exactly. Class names are unique in a program (E0103). Layer rules (RFC-005) decide which modules may import each other; `private` is orthogonal and narrower.
- **Tests.** A test in `test for C` may call the private functions of `C` only. Tests of an `application` get no access.
- **`start Class.fn`.** An application starting a private function is E0609.
- **Satisfying classes.** Every function of a class that satisfies a contract is a contract operation (E0603), and operations are public, so `private` there is E0610. Contract bodies take no modifier.
- **Handlers.** `http_serve(port, Api.handle, ...)` names its handler by function reference, so the E0609 check covers it (earlier text form removed, RFC-039).
- **Diagnostics** (RFC-009): E0609 private function used outside its class or its tests; E0610 `private` in a class that satisfies a contract.
- **JSON.** AST version 10 adds `private` to a function only when true. `explain`, `inspect` and the IR always emit `"visibility": "public" | "private"` per function (additive, so `IR_VERSION` stays 1). `nerva graph` lists private function nodes under an optional `private` array, omitted when empty.
- **Both modes.** Nothing changes at run time; verify with `nerva run` and a binary from `nerva build`.
- **Interaction with other RFCs.** RFC-002: "public item" means a non-private function, a type or a class; private functions are exempt from the docs requirement once doc syntax exists. RFC-004 and RFC-013: annotations stay mandatory on private functions (the checker requires them everywhere); separate compilation needs only non-private signatures.

## Examples
```
class Calc {
  private fn double(a: integer) -> integer { a * 2 }

  fn quad(a: integer) -> integer { Calc.double(Calc.double(a)) }
}
```

## Alternatives considered
- `protected`: means visible to subclasses; Nerva has no inheritance (RFC-000 decision 21) and classes have no fields. Would change with inheritance, which is rejected.
- A `public` keyword: two spellings for one thing and a formatter choice.
- `private class` / `private type`: a private class is "all functions private"; a private type in a public signature is a leak that needs its own rule. No example needs it. Follow-up.
- `internal` (package level): needs a package boundary inside one program, which only exists for external packages and has no user.
- File or module scope: weaker than the class, and one class per file is only advisory (W0707).
- An unused-private lint: W0705 covers locals only; a possible W07xx follow-up.

## Agent impact
`nerva explain` and `nerva inspect` show `visibility`, so an agent sees a class's public surface directly; E0609 carries the symbol and a fix.

## Security and performance
No run-time effect. Not a security boundary: it is a compile-time encapsulation check.

## Acceptance criteria
Conformance: `syntax/private_member`, `syntax/public_keyword_rejected`, `formatting/private_roundtrip`, `structure/private_in_satisfying_class`, `architecture/private_*`, `testing/private_*`, `structure/explain_private`. Same output under `nerva run` and a built binary for a program using private and public.

## Unresolved
`private` classes and types; an unused-private lint; `http_serve` handler strings are not checked.

> Note (RFC-035): the rejection of `protected` is reversed; `protected` exists since RFC-035 phase 1 and equals `private` until a class has a child.
