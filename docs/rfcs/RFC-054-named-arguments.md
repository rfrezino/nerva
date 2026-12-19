# RFC-054: Named arguments

Status: Built, with the limits listed under "Limits".

## Summary
A call with two or more arguments writes the name of each parameter: `Price.total(net: 100, tax: 13)`. The names are written by `nerva check` (it rewrites positional calls the way it rewrites `self.f`), so nobody types them by hand unless they want to.

## Motivation
A positional call breaks silently when the parameters of the function change order or a parameter is inserted: two `integer` arguments still type-check and the program now does the wrong thing. A name is the part of the call that survives a refactor. It also lets a reader, human or agent, see what `f(1, 0, 5)` means without opening `f`.

## Design
- **The rule.** A call with two or more arguments names every argument (`f(x: a, y: b)`); a call with one or no argument may omit the name, and keeps it if written. Names are all written or none (**E0634**, at parse time).
- **Canonical order is parameter order.** `nerva check` reorders named arguments into parameter order and rewrites positional calls to named ones. `nerva check --read-only` reports a file that is not in that form as **E0901**, the same as any other formatting difference. `nerva fmt <path>` applies the layout and the argument names without checking the rest.
- **What it covers.** User functions (`Class.f`, free functions), instance calls (`obj.f(...)`, `self.f(...)`), contract operations (`Contract.op`), record and class constructors (the names are the fields without an initialiser, ancestors first) and the built-ins (`write_file(path: p, text: t)`, a table in the toolchain).
- **Diagnostics.** **E0635** a name that is not a parameter (the fix lists the parameters), **E0636** a name written twice, **E0637** a parameter with no argument.
- **Resolution is syntactic.** The toolchain resolves the callee by name over the whole program (functions, contract operations, records, built-ins; an instance call by its unique method name). A callee it cannot resolve keeps its arguments as written; it is never guessed.
- **Rename follows.** Renaming a parameter or a record field edits the argument names at every call, so a rename still round-trips.

## Example
```nrv
import price

class Quote {
  fn make() -> integer { Price.total(net: 100, tax: 13) }
}
```
`Price.total(tax: 13, net: 100, extra: 1)` is E0635: `Price.total` takes (net, tax).

## Limits
- An instance call whose method name exists on several classes is not resolved, so it keeps what is written.
- The names of std host primitives (`std_*`) are not named; they are called through contracts.
- `f(name:)` is accepted as input for `f(name: name)`; `check` and `fmt` write it out in full, so the canonical form stays one (the shorthand is typing sugar, like a positional call).
