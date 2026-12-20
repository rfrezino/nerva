# RFC-056: Local variables (`var`) and loop control (`continue`, `break`)

## Status
Built (owner direction, 2026-12-20). Amends RFC-046, which rejected local mutation and `continue`. Diagnostics: E0715 (new), E0711 (widened), W0716 (also after `continue`/`break`).

## Summary
`let` stays fixed. `var name = value` declares a local that a later `name = value` replaces. Inside a `for` body, `continue` skips to the next item and `break` leaves the loop. Nothing else changes: no `while`, no compound assignment (`+=`), no lambdas, and a `var` is never visible to another function.

## Motivation
RFC-046 closed the accumulating-loop gap with `let x: T`, `ListOps.try_fold` and `ListOps.map_with` and rejected local mutation. In use the fold forms are right for a pure accumulation and awkward for the common loop: count the matches, remember the first hit, stop when a condition holds, skip the rows that do not apply. Each of those became a recursive helper that carries the table, an index and the accumulator, so the reader must follow a signature instead of reading a loop.

Customer impact: the loop a developer or an agent reads is the loop that runs. A reviewer sees `var total` and `total = total + n` instead of a helper with five parameters, so a service's validation and reporting code is shorter and easier to check.

## Design
- **`var`.** `var x = e` and `var x: T = e` declare a mutable local. `x = e` replaces it; the value must fit the declared type (E0201). Assigning a `let`, a parameter, a record field or a list element is E0711, and the fix names `var`. A `var` never written after its declaration is W0705 like an unused `let`.
- **Why this is safe.** There are no closures or lambdas, so no function can capture a `var`; a `var` lives in one function body. Lists, records and scalars stay values, so assigning a `var` never changes another name. A class instance is still a shared reference, as before (RFC-035).
- **`continue` and `break`.** Statements, legal only directly inside a `for` body, including inside an `if` or a `match` arm block of that body. In a function, a test, or a `scope` or `with` block that sits inside a loop they are E0715: a task scope joins its tasks on the way out and a lock must be released, so no jump crosses them. Code after one in the same block is W0716, as for `return`. In nested loops they act on the innermost `for`.
- **Reserved words.** `var`, `continue` and `break` join the list (E0001 as a name). `AST_VERSION` 21 to 22: `Stmt::Let` has `mutable`, and `Stmt::Continue` and `Stmt::Break` are new.
- **Run and build.** The interpreter and a built binary run the same code, so both behave identically.

## Examples
```
fn sum_odd_until(xs: List<integer>, stop: integer) -> integer {
  var total = 0
  for n in xs {
    if n == stop {
      break
    }
    if bit_and(a: n, b: 1) == 0 {
      continue
    }
    total = total + n
  }
  total
}
```

## Alternatives considered
- **Keep `fold` only (RFC-046).** Right for a pure accumulation, but loops that count, find the first match or skip rows needed a helper function each. Rejected for that case; `fold` and `ListOps.try_fold` stay.
- **`let mut`.** Two words for one idea; `var` is one token and cannot be confused with `let`.
- **`+=`.** A second way to write `x = x + n`. Not added.
- **`while`.** Not asked for; `for` over a list or recursion covers it.
- **`break` with a value, labelled loops.** Not added: a `var` holds the result, and nested loops are rare.

## Agent impact
An agent writes the loop the way most programs do, with one new rule to remember: a `let` is fixed and a `var` is not. The checker's fix for assigning a `let` names `var`, so the first mistake is corrected in one step.

## Security and performance
No new capability and no effect change. A `var` update replaces the stored value in its frame; the loop cost is unchanged.

## Acceptance criteria
- `language/conformance/cases/testing/loop_control_and_var`: break, continue and var results (all pass).
- `types/assign_let_local` (E0711), `types/assign_var_wrong_type` (E0201), `syntax/continue_outside_for` (E0715).
- `nerva run` and a binary from `nerva build` print the same result for a `var` loop with `continue` and `break`.

## Unresolved
- Whether `break` and `continue` should cross a `with` lock block (released on the way out) once a need appears.
