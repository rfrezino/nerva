# RFC-044: Early `return`, `if` without `else`, blocks in match arms and field accessors

## Status
Built (owner direction, 2026-12-16). Diagnostic E0714 (`return` in a test).

## Summary
A function can stop early with a guard: `if cond { return value }`. An `if` with no `else` is a statement run for its effect. Both are written as statements and rewritten by `lower` into the ordinary `if ... else ...` expression, so the checker, the interpreter and a built binary see no new construct.

Two smaller gaps found by the same review close with it: a `match` arm body may be a block, and `Record.field` is a function name.

## Motivation
Every error path used to push the rest of the function one `else` deeper, so a function with four checks was nested four levels (W0701 warns at 4). A review of a program an agent wrote showed the same shape every time: the happy path buried at the bottom of a pyramid. A `match` arm or an `if` also could not run a statement for its effect without a helper function.

## Design
- `return e` and `return` are statements, legal anywhere inside a function body: at the top, in a `for` body, in a `match` arm block, in an `if` branch. In a test it is E0714. The value is typed against the function's return type (E0201 when it differs, and `return` alone needs `unit`). A block that ends in `return` fits any branch type.
- At the top of a function (the body, and the branches of an `if` that ends it) `lower` rewrites it: `return e` as the last statement is the block's value, and a *guard* `if cond { ...; return e }` makes the rest of the enclosing block its `else`, so `if cond { return a }` followed by `b` is `if cond { a } else { b }`. A self call after a guard is therefore still a tail call, and a guard adds no level to W0701.
- Anywhere else the `return` stays a statement and leaves the function at run time, through the same early exit as `?`. A function that ends in a `for` still needs its own final value.
- An `if cond { ... }` with no `else` gets an empty `else`; its block must be `unit` (an effect, such as `LogOps.warn(...)`).
- `return` is a reserved word. The formatter keeps the source as written.
- **Block arms**: a `match` arm body may be `{ stmt; ...; value }` (a new `ExprKind::Block`, checked and run like any block). A `return` inside an arm is still E0714.
- **Field accessors**: `Record.field` for a `type` record (not a class) is a function name that reads the field, so `sort_by(xs, Item.name)`, `group_by`, `map` and the other function-name built-ins need no one-line wrapper. An unknown field is `unknown function`.
- Tail calls still work: a self call after a guard is in tail position of the `else`.

## Examples
```
fn grade(n: integer) -> text {
  if n < 0 {
    return "negative"
  }
  if n == 0 {
    return "zero"
  }
  "positive"
}
```

## Alternatives considered
- Only the guard rewrite: it cannot leave a `for` loop, so a search loop needed a recursive helper. The runtime exit is added for the non-tail positions; the rewrite stays for the top of a function because it keeps tail calls.
- `guard cond else { ... }` (Swift): a new keyword pair for the same thing.
- `?` on `Option` for early exit: a separate decision.

## Agent impact
`docs/agent/syntax.md` lists both forms; `errors.md` lists E0714.

## Security and performance
None: the result is the same AST as the nested form.

## Acceptance criteria
`nerva-cli` test `early_return`: guards, nested guards, a unit `if`, `return` alone, `return` in a `for` body and in `match` arm blocks, a 50000-deep self call after a guard, `nerva run` equal to a built binary, E0714 in a test and E0201 for a wrong return type.

## Unresolved
None. Code after a `return` is W0716 (the `return` then stays a run-time statement). A function body that ends in a statement where a value is due gets E0201 with a hint to write the result on the last line. `get(xs, i)` keeps its `Option`; `ListOps.get_or(xs, i, d)` is the shorter form when a default is enough.

