# RFC-036: Structured errors: fieldless enum types as error kinds

## Status
Accepted (owner, 2026-12-11), without phase 3. Phase 1 (fieldless enums) and phase 2 (rosedb `CodecError`) are built; phase 3 (`map_err`) is dropped (see Dropped). Evidence: `examples/rosedb/GAPS.md` rows 12 and 20.

## Summary
Add one language feature: a **fieldless enum**, `type CorruptKind = Truncated | BadHeader | BadTerminator | ChecksumMismatch`. An error is then a record that carries an enum kind, `type CodecError { kind: CorruptKind, at: integer }`, returned as `Result<T, CodecError>`. Code matches on the kind (`match e.kind { Truncated => ... }`) and the checker proves the match exhaustive. `?`, `Result<T, E>` and `==` need no change: `E` is already any type. This realises the "sum types" and "named, documented error type" that RFC-004 and RFC-010 already promise.

## Motivation
`LogTail.is_torn` decides between "torn tail, keep the log" and "damage, fail recovery" by substring search in the error text:

```text
contains_text(e, ": truncated") || contains_text(e, ": bad header") && LogTail.no_newline(...)
```

(`examples/rosedb/application/log_tail.nrv:23-25`, producer `record_codec.nrv:31`, `GAPS.md` rows 12 and 20). Rewording one message silently flips a data-safety decision: a damaged log is taken for a torn tail, or the reverse, and nothing in `nerva check` or `nerva test` flags it unless a test happens to pin the exact words. For a FreshBooks-style customer this is the difference between recovering a ledger and losing or hiding records.

What the language gives today (`docs/agent/errors.md`, `types.md`):
- `Result<T, E>` with any `E`; `?` needs the enclosing fn's error type to be compatible (`compat` in `nerva-check/src/ty.rs:72-80`, checked at `checker/expr.rs:111-125`). A record error type already works: `type CodecError { kind: text, at: integer }`.
- There is no way to say "one of these named cases". A kind is therefore `text` (typos compile) or `integer` behind constant functions (`RecordKind.batch_finished()` in rosedb), and a `match` on either ends in `_ =>` because literal patterns cover nothing for exhaustiveness (`checker/pattern.rs:67-107`). A new kind added later is not reported at the sites that should handle it.
- `Pat::Ctor` only knows `Some`, `None`, `Ok`, `Err` (`checker/pattern.rs:23-35`, `interp/pattern.rs`).

## Design

### D1. Enum declaration
`type Name = A | B | C`: at least two variants separated by `|`, each an uppercase identifier, no payload. The form is distinguished from an alias (`type CustomerId = integer`) by the `|`; a single-variant enum is not allowed (use a record). Variant names are program-wide unique and share the namespace of types, classes and built-in constructors (E0103 on a clash, including with `Some`, `None`, `Ok`, `Err`), the same rule as record and type names (`checker/decls.rs:5`).

### D2. Values and patterns
- A variant is written bare, `Truncated`, exactly like `None` is today (`ExprKind::Var`, `checker/expr.rs:17`): no new expression node, no call syntax.
- In `match`, a variant is a `Pat::Ctor` with no binding: `Truncated => ...` (parser unchanged, `parse/pat.rs`). The checker accepts it when the scrutinee type is that enum (else E0201), and `missing_patterns` lists the uncovered variants for `Ty::Named(enum)`, so E0203 names them (`missing: BadHeader, BadTerminator`).
- `==` and `!=` work (value equality, as for records). There is no ordering and no conversion to text; `to_text` stays integer-only.

### D3. An error is a record with a kind
```text
type CorruptKind = Truncated | BadHeader | BadTerminator | ChecksumMismatch

type CodecError { kind: CorruptKind, at: integer }

class RecordCodec {
  fn decode_at(t: text, pos: integer) -> Result<Option<Decoded>, CodecError> { ... Err(CodecError(Truncated, pos)) ... }
}

class LogTail {
  private fn is_torn(t: text, e: CodecError) -> bool {
    match e.kind {
      Truncated => true,
      BadHeader => LogTail.no_newline(substring(t, e.at, length(t))),
      BadTerminator => false,
      ChecksumMismatch => false,
    }
  }
}
```
The human message is built where it is printed (`"corrupt record at " + to_text(e.at) + ...`), from the kind, in one place. No payload-carrying variants and no record patterns are added: position and other context live in the record, the kind in the enum. This keeps D2 to "constructor without a payload".

### D4. `?` and `Result<T, E>`
No change to `?`: it already requires `compat(err, enclosing_err)`, and `Ty::Named` compares by name or subclass. Consequences, stated so nobody is surprised:
- `?` does not convert. A function returning `Result<_, CodecError>` cannot `?` a `Result<_, text>` (every builtin that fails: `read_file`, `div`, `read_stdin`, `crc32`'s callers) nor a `Result<_, StoreError>`. E0205 fires as today. The message gains a hint (see Diagnostics).
- A conversion is written with `match` and a constructor: `match r { Ok(v) => Ok(v), Err(t) => Err(CodecError(Truncated, 0)) }`. `?` itself stays conversion-free (RFC-010's "declared From-like conversion" stays unbuilt).
- Builtin errors remain `text` (RFC-024). They are wrapped at the boundary into a kind such as `Io`, with the OS text as a record field.

### D5. Runtime shape
`Value::Rec(variant_name, vec![])` (`nerva-interp/src/value.rs:11`): no new `Value` case, equality and `==` on `Err(...)` work unchanged, the origin trail (RFC-026 item 8) is unaffected because it is out of band. `main` returning an `Err` prints `main returned an error: {e:?}` (`run.rs:179`); with a record it prints the debug form of the record. Acceptable in phase 1; a nicer print is an unresolved item.

### D6. Docs examples stay valid
`docs/agent` blocks are ` ```nrv <path> ` fences that `docs.rs` runs through `nerva check --read-only` and `nerva test` (`nerva-cli/tests/docs.rs:117-160`). The new text goes in `errors.md` (topic budget 24 000 bytes) and `types.md`, not in the core page (budget 16 000). Rules: the existing `Err("text")` examples are kept because `Result<T, text>` remains valid and is still the right choice for a one-off failure; one new example pair (enum, record error, a test with an exhaustive `match`) is added; no example is changed to depend on phase 2 or 3 before it is built. Both new blocks are covered by the existing test automatically.

### D7. When to use which
`Result<T, text>` for failures nobody branches on. A kind enum plus a record when a caller must decide something from the failure (retry, tolerate, report differently). `errors.md` states this in two lines; no lint forces it.

## Examples
Match on the kind with exhaustiveness (a missing variant is E0203):

```text
match e.kind {
  Truncated => "torn",
  BadHeader => "header",
  _ => "damage",
}
```
A caller that needs only "is it torn" may use `_`; one that must treat every case writes them all and is told when a case is added.

## Alternatives considered
1. **Do nothing; convention only.** Today's `type CodecError { kind: integer, at: integer }` plus constant functions works with no toolchain change and zero risk. Rejected as the end state, kept as the fallback: it gives no exhaustiveness and no typo detection, which is exactly what rows 12 and 20 hurt on. If the owner rejects D1, the minimum is a docs paragraph recommending this pattern and a rosedb change to use it.
2. **A built-in structured error type** (`Failure(kind: text, message: text)`): fixed shape, still text kinds, no exhaustiveness, and every package argues over which kinds exist. Rejected.
3. **Payload variants and record patterns** (`type E = Truncated(integer) | BadHeader(integer)`, `Err(Truncated(at))`): the usual full sum type. Larger: constructor call syntax for variants, multi-field payloads, nested record patterns in parser, checker, evaluator and `missing_patterns`. Built later, in part (2026-12-20): a variant carries values, built like a call (`Truncated(7)`, `Range(1, 5)`) and matched with one binding per value (`Truncated(n)`, `Range(low, high)`); exhaustiveness recurses into a single value, and for several values a pattern covers the variant only when no part is a literal or a nested constructor; a value-carrying enum has no JSON form. Still not built: record patterns. At run time a variant is a record with no fields, one unnamed field, or fields named `0`, `1`, ...; `run` and the native build agree.
4. **Qualified variants** (`CorruptKind.Truncated`): matches "calls are always qualified" but needs dotted patterns and a type-name head in expressions. Unqualified follows `None`/`Some` and costs less. Open (see Unresolved).
5. **Implicit `?` conversion (`From`)**: hides control flow the agent must reason about, and RFC-010 left it unresolved. Replaced by an explicit `match` plus a constructor.
6. **Error codes as integers on `Result`** (a second channel): two ways to fail, against RFC-010 and RFC-022.

## Agent impact
An agent reading a signature sees the kinds a function can fail with, and `nerva check` tells it every `match` that is missing a new kind (E0203 lists the variants, with the existing `fix:` line). Messages stay unstable text while kinds are stable names, matching the diagnostics rule "only the code, file, line and column are stable". `nerva docs errors` gains one section. `nerva explain` and `explain --refs` list variants as references to the enum (graph and refs work).

## Diagnostics
No new code range is needed for the core; four existing codes are extended and one is added.
| Code | Change |
|---|---|
| E0103 | duplicate or reserved name now also covers variant names and an enum named like a variant |
| E0101 | unknown variant (`unknown name`); fix names the enum's variants when the enum is known from context |
| E0201 | a variant pattern or value of a different enum, or `Truncated` where text is expected |
| E0203 | exhaustiveness for enums: `missing: BadHeader, BadTerminator` |
| E0205 | when the enclosing fn and operand have different named error types, or the operand is `text`, the message adds `fix: match the Err and wrap it in the enclosing function's error type` |
| E0206 (new, types range) | malformed enum: fewer than two variants, a lowercase or duplicate variant, or a payload; one fix line |
No warning or recommendation is added. `docs/agent/errors.md` table gets the E0206 row and the extended meanings.

## Cost
- **Parser / AST**: new `type` form (`parse/decls.rs`), `TypeDecl.inner` becomes alias or variant list, so `AST_VERSION` 13 to 14 (`ast.rs:3`). Patterns and expressions unchanged. `visit`, `render`, `nerva-fmt/printer/items.rs`, `ir.rs` and `lower.rs` each learn the declaration (same site list as RFC-033/034 and GAPS rows 7 and 13).
- **Checker**: register an enum and its variants (`checker/decls.rs`, `record.rs` area), resolve a bare variant in `ExprKind::Var` next to `None`, `bind_pat` and `missing_patterns` for `Ty::Named(enum)`, `compat` unchanged. Refs, `rename`, `graph`, `explain` and lint learn the declaration so `rename` can rename a variant (E11xx rules extended; a variant behaves like a record name).
- **Interpreter**: variant value as `Rec(name, [])`; `interp/pattern.rs` matches a nullary `Ctor` against it. About two small match arms; no new `Value`.
- **Binary**: a built binary is the runtime plus the checked sources (CLAUDE.md), so there is no separate work; both modes run the same evaluator, verified by running each conformance case with `nerva run` and a built binary (run `build_replace.rs`-style test). A future native backend must lower an enum as a small integer tag; nothing in D1 to D5 prevents it.
- **Performance**: none on programs that do not use enums; an enum compare is a string compare of the variant name in the interpreter (acceptable; an integer tag is a later optimisation).

## Migration of existing packages and examples
Nothing is forced: `Result<T, text>` stays valid, so existing programs and `docs/agent` blocks keep passing. Counts of `Err(` sites today: `examples/rosedb` 72 (9 test files), `examples/items_api` 16, `services/registry` 17, `registry_items/packages/postgres` 6, `registry_items/packages/mysql` 1, `examples/billing` 1, `examples/coreutils` 41 source files that pass OS text through. Only rosedb has a caller that parses error text. Migration is limited to:
- `examples/rosedb`: `RecordCodec` (`CodecError`, ten assertions in `tests/application/record_codec.nrv` and `log_tail.nrv`), `LogTail.is_torn` (drops `contains_text` and the message parse), and the two callers of the message (`Recovery`, `App`). `Hint` and `Store` errors (`hint mismatch`, `key not found`) have no branching caller and stay `text`. GAPS rows 12 and 20 are marked closed in that change. The README line that describes torn-tail detection is updated.
- `services/registry`, `registry_items/packages/postgres`, `registry_items/packages/mysql`, `items_api`, `coreutils`: no change; revisit only when a caller branches on error text.
- `docs/agent`, `.okf` (the OKF bundle is edited in the same change per project convention, as in RFC-033/034), and the formatter tests.

## Security and performance
No new authority and no new effect; enums are plain values. The security gain is indirect: a decision on data integrity (torn tail versus damage) stops depending on message wording. A kind never contains a `Secret` unless the record field type is `Secret`, which already prints as `<secret>`. Performance: see Cost.

## Phased build plan
Each phase ships alone, passes `nerva run` and a built binary, and updates `docs/agent` and `.okf` in the same change (RFC-017).
1. **Phase 1, enum declaration and match.** D1, D2, D5; diagnostics E0206 and the E0101/E0103/E0201/E0203 extensions; AST_VERSION 14; `fmt`, `render`, `visit`, graph, refs, `rename`. Conformance cases under `language/conformance/cases/types/enum_*` (valid, E0203 missing variant, E0201 wrong enum, E0206 malformed, E0103 clash, `==`, record field of enum type, `Result<T, Record>` with `?`), a `nerva-cli/tests/enum_types.rs` that compares `nerva run` with a built binary, a `docs.rs` example pair in `errors.md`. Done when `cargo test` is green and `nerva check --read-only` passes on every example.
2. **Phase 2, migrate rosedb.** `CodecError` and `LogTail.is_torn` as in D3, tests updated, GAPS rows 12 and 20 closed, README torn-tail paragraph updated. Done when `nerva test --coverage=90` stays green on rosedb under both modes and no `contains_text` on error text remains.
3. **Later, not planned here**: payload variants and record patterns (Alternative 3); qualified variants; a readable print for `main` returning a record.

## Acceptance criteria
- Conformance cases above, each producing the same result under `nerva run` and a built binary.
- Every `docs/agent` `nrv` block, including the new pair, passes `check --read-only` and `test`; core and topic byte budgets hold.
- In rosedb, changing the wording of a message cannot change `is_torn`; adding a variant to `CorruptKind` makes `nerva check` report E0203 at every exhaustive `match`.
- No existing example, package or conformance case changes behaviour.

## Dropped
Phase 3, `map_err(r, Class.fn)` (owner, 2026-12-11). The one conversion it offers is already expressible with `match` plus a constructor; it would add a second function-name callback builtin that `rename` and `review` must track; and widening `?` stays open in RFC-010.

## Unresolved
- Qualified (`CorruptKind.Truncated`) versus bare variants; bare is proposed, with a program-wide unique namespace that may be tight in large programs.
- Whether a single-variant enum should be allowed (proposed: no).
- A text rendering of a record error when `main` returns it (debug form today).
- Whether `?` should widen through a declared conversion (RFC-010 open item).
- Whether to also accept payload variants in phase 1 if the owner wants `Truncated(at)`; this RFC chose the record to keep the AST change to one declaration form.
