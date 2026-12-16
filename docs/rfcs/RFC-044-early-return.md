# RFC-044: Early `return`, `if` without `else`, blocks in match arms and field accessors

## Status
Built (owner direction, 2026-12-16). Diagnostic E0714.

## Summary
A function can stop early with a guard: `if cond { return value }`. An `if` with no `else` is a statement run for its effect. Both are written as statements and rewritten by `lower` into the ordinary `if ... else ...` expression, so the checker, the interpreter and a built binary see no new construct.

Two smaller gaps found by the same review close with it: a `match` arm body may be a block, and `Record.field` is a function name.

## Motivation
Every error path used to push the rest of the function one `else` deeper, so a function with four checks was nested four levels (W0701 warns at 4). A review of a program an agent wrote showed the same shape every time: the happy path buried at the bottom of a pyramid. A `match` arm or an `if` also could not run a statement for its effect without a helper function.

## Design
- `return e` and `return` are statements. They are legal only as the **last statement** of a function body, or of the block of an `if` that has no `else` and sits in such a block (so guards can nest). Anywhere else, or with an `else`, is E0714.
- An `if cond { ... }` statement with no `else` whose block ends in `return` is a *guard*: the rest of the enclosing block becomes its `else`. `if cond { return a }` followed by `b` is `if cond { a } else { b }`. The types are checked as that expression, so a wrong return type is the usual E0201.
- An `if cond { ... }` with no `return` gets an empty `else`; its block must be `unit` (an effect, such as `LogOps.warn(...)`).
- `return` alone ends a `unit` function.
- `return` is a reserved word.
- The formatter keeps the source as written (it prints the statements, not the rewrite). `lower` runs before the checker and the interpreter. A guard adds no nesting level for W0701.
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
- A real `return` in any position (inside `for`, `match` arms): needs a control-flow exit in the interpreter and a future native backend; the guard form covers the error-path case with no new runtime behaviour.
- `guard cond else { ... }` (Swift): a new keyword pair for the same thing.
- `?` on `Option` for early exit: a separate decision.

## Agent impact
`docs/agent/syntax.md` lists both forms; `errors.md` lists E0714.

## Security and performance
None: the result is the same AST as the nested form.

## Acceptance criteria
`nerva-cli` test `early_return`: guards, nested guards, a unit `if`, `return` alone, a 50000-deep self call after a guard, `nerva run` equal to a built binary, and E0714 for `return` in a `for`, with an `else`, or not last.

## Unresolved
The `get(xs, i)` returning `Option` stays: `OptionOps.unwrap_or(get(xs, i), d)` is the idiom.

`return` inside a `for` body (exit the function from a loop) and inside `match` arms.
