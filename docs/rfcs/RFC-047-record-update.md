# RFC-047: Record update: `Type(..base, field: value)`

## Status
Built (owner direction, 2026-12-17). Uses the existing codes E0101, E0201 and E0202.

## Summary
`Order(..o, paid: true, note: "paid")` is a copy of the record `o` with the named fields replaced. The type name, `..`, the record to copy, then `field: value` for each change. An update with no field is a plain copy.

## Motivation
A blind review of the Haiku quality run (Nerva against Go on the same spec) found one major finding that pointed at the language: eight hand-written, 10-argument positional rebuilds of the same record in one file, each differing in one or two fields. Nerva records are immutable and built positionally, so the only way to change a field was to write all of them again. Go and Python change one field in place.

- Cost for the next change: adding an eleventh field means touching all eight sites, in the right position, and a type that matches by accident compiles.
- Cost for the reader: the one field that changed is lost among nine that did not.

Customer impact: a refactor that adds a field stays one edit instead of one per rebuild, and a reviewer sees exactly which fields a function changes.

## Design
- **Syntax.** `Type(..base, f1: v1, f2: v2)`. After `(`, a `..` means update. `base` is any expression of type `Type`; each `field: value` names a field of `Type` once. A trailing comma is allowed. Values are evaluated in order, then the copy is built, so `base` is never modified.
- **Checking.** `Type` must be a record (not an alias, enum or class): otherwise E0201, or E0101 when the name is unknown. `base` must be a `Type` (E0201). A field that does not exist is E0101 and the fix line lists the record's fields; a value of the wrong type is E0201; a field named twice is E0202. The result has type `Type`. Updated fields count as uses of the field, so `rename Type.field` and `explain --refs` follow them.
- **Running.** `nerva run` and a built binary share the interpreter: copy the record value, replace each named field. `AST_VERSION` 20 to 21 (`Update` expression, `UpdateField`); the formatter prints `Type(..base, f: v)` on one line; the lexer gains the `..` symbol.
- **No diagnostic code is new**: an update is a constructor with a base, so the constructor's codes apply.

## Alternatives considered
1. **`base.with(field: value)`.** A method-like call reads well but identifiers with dots (`o.with`) already lex as one name, `with` is a keyword for locks, and a record has no methods. Rejected: it would be a call that is not a call.
2. **`Type { ..base, field: value }` (Rust).** A `{` after an expression is ambiguous with `if x == Type {`. Rejected.
3. **Named constructor arguments for everything.** Larger change, two ways to build a record. Rejected until a program needs it; the update is the case that hurts.
4. **Mutable fields on records.** Breaks the immutability that `==`, map keys and the cause chain rely on.

## Agent impact
`nerva docs types` shows the form next to the constructor. The E0101 hint lists the fields, so a misspelt name is fixed in one turn.

## Acceptance criteria
`nerva run`, `nerva test` and a built binary agree on updates, chains and the empty update (`tests/record_update.rs`); a missing or repeated field, a wrong type and a non-record are refused with the codes above; `rename` of the type and of an updated field rewrites the update.

## Unresolved
- Nested update (`Order(..o, address: Address(..o.address, city: c))`) works because each level is an update, but there is no path form.
- Classes with fields keep their constructor; an update of an instance is not offered.
- The quality benchmark should be rerun to see whether the refactor-phase cost gap on Haiku closes.
