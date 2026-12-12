# RFC-021: Prototype syntax (provisional)

## Summary
A concrete, minimal syntax for the prototype subset: modules, types, functions with effects, `Result` matching, and `test` blocks. Provisional: the issue 8 experiment may change it.

## Motivation
A parser and the conformance suite need real syntax. `RFC-000` keeps syntax illustrative until a syntax RFC exists; this is that RFC, scoped to what phases 0 to 5 need.

## Design
- Rust/Go-flavored, to narrow the training-data gap (issue 1): `fn`, `type`, `let`, `match`, braces, `->` for return types.
- Effects after the return type: `needs Clock, Filesystem`. Pure functions omit `needs`.
- Declarations: `import`, `type`, `class`, `test`, `contract`, `application { bind C to I; start Class.f }` (now `composition`, RFC-038). Every `fn` lives in a `class` (E0701 otherwise), and a file holds one class (W0707). `class X satisfies C { ... }` replaces the old `implementation` form (ADR 0003). Classes have no fields yet. Calls are always qualified: `Class.fn(x)`. Tests are written in `test for Class { test "Name" { ... } }` blocks, one per file, in `tests/<source path>`, and nowhere else (E0702, E0703, ADR 0004, ADR 0005). `bind` is also a statement inside tests. There is no `module` keyword: a module is a file, named by its path relative to the project root, and its layer is its top-level directory (RFC-005).
- Concurrency (RFC-012): `scope { ... }`, `spawn Class.fn(x)` (inside a scope), `join(task)`, `mutex()` and `with lock { ... }`, `rwlock()` with `with read lock { ... }` and `with write lock { ... }`. Types `Task<T>`, `Mutex` and `RwLock`. Extra built-ins: `range`, `split_lines`, `contains`, `pause`, `split_text(text, separator)` (list of pieces; used by the registry service to route paths).
- `import a.b from owner.name version "<req>" as alias` picks a version of a registry package (RFC-015); use sites are `alias.Name` and `alias.Name.fn`. `import a.b` is required to use a name from another module (E0101 otherwise). Contract operations are called qualified: `Contract.op(x)`.
- Comments are `//` to end of line and are preserved by the formatter. Width 100, 2-space indent.
- One canonical format; the formatter is part of the compiler and the conformance suite checks it.
- Source files use the `.nrv` extension, UTF-8, no tabs.
- One way per construct: one loop form (`for x in xs { ... }` over a `List<T>`), one conditional form (`if ... { } else { }`, chained as `else if`), one propagation operator (`?`). The unit value is `()`. The formatter writes an `else` block holding only an `if` as `else if`, so both spellings are the same program.
- Expressions: `a && b` and `a || b` short-circuit and need `bool` operands; `!a` negates a `bool`. Precedence, loosest first: `||`, `&&`, comparisons (not chainable), `+ -`, `*`, unary `- !`, postfix `?` and `.field`. A field can be read from any expression: `make().x`.
- Patterns nest: `Ok(Some(n))`, `Ok(true)`, `Err(_)`. A lowercase name inside a constructor binds the value. Exhaustiveness is checked through the nesting: `Ok(Some(n))` and `Err(_)` alone is missing `Ok(None)` (E0203). The AST shape for patterns changed, so `ast_version` is 2. RFC-024 adds `text` and `integer` literal patterns, so `ast_version` is 3.
- The prototype's built-in functions are `now`, `print`, `read_file`, `write_file`, `temp_path`, `to_text`, `to_decimal`, `decimal_to_text`, `split_words`, `count`; those touching the outside world need a capability (`Clock`, `Console`, `Filesystem`). They are placeholders for the standard environment (RFC-001).

## Examples
```
class Orders {
  fn total(items: List<Item>) -> Money
  fn stamp(order: Order) -> Order needs Clock
}

// tests/orders.nrv (mirrors orders.nrv)
import orders

test for Orders {
  test "Stamps order" {
    bind Clock to FixedClock(t0)
    assert Orders.stamp(order).at == t0
  }
}
```

## Alternatives considered
- Keep syntax illustrative: leaves the parser nothing to implement.
- Novel syntax: bigger gap with training data.
- Indentation-sensitive blocks: fragile for agents editing code.

## Agent impact
Familiar surface and a single canonical form give agents fewer valid spellings.

## Unresolved
- Keyword set and reserved words.
- Generic syntax and effect polymorphism (RFC-001, RFC-004).
- Whether `.nrv` is final.

> Note (RFC-035): the formatter now also orders the functions of a class: public, protected, private, alphabetical, tests last.
