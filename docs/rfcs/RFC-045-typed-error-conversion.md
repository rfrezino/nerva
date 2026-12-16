# RFC-045: Typed errors, Rust style: `map_err` at the `?` site

## Status
Phase 1 built (2026-12-16): `ResultOps.map_err` and the E0205 hint. Phase 2 (the cause chain) is not built. Owner direction: "choose the rust behavior" for the typed error model.

## Summary
RFC-036 already gives Nerva typed errors: a fieldless enum for the kind, a record for the context, `Result<T, CodecError>`, and an exhaustive `match` on the kind. What Rust has on top is the conversion at `?` (`From`), the `source()` chain and payload variants. This RFC adopts the first as an **explicit** call, `ResultOps.map_err(result, Class.convert)`, so a program writes `ResultOps.map_err(read_file(p), AppError.from_io)?`. It keeps `?` itself conversion-free and defers payload variants.

## Motivation
Every builtin and every std contract fails with `text` (RFC-024), and a function with a typed error has to wrap each of them by hand, four lines per call:

```text
match read_file(path) {
  Ok(t) => Ok(t),
  Err(m) => Err(AppError(Io, m)),
}
```

A function that reads a file, parses it and writes a result has three of these, so the typed error costs more than the work. The usual outcome is that programs stay on `Result<T, text>` and branch on message text, which is the failure RFC-036 set out to remove. `ErrorOps` (`wrap`, `chain`, `root`) has the same limit: it works on text only, so a typed error cannot carry the layer that caused it.

Customer impact: a FreshBooks-style program that decides "retry, tolerate or fail" from an error kind stays correct when a message is reworded, but only if writing the kind is cheap enough that people do it.

## Design

### D1. `ResultOps.map_err(result, convert)`
`ResultOps` (RFC-043) gains `map_err`. `convert` is a function name taking the error and returning the new error type: `Class.fn`, a module function, or `Record.field` (the same callback form `ListOps.find_by` and `sort_by` use). The result is `Result<T, F>` where `F` is the return type of `convert`; an `Ok` passes through untouched.

```text
type IoKind = NotFound | Denied | Other
type AppError { kind: IoKind, detail: text }

class AppErrors {
  fn from_io(m: text) -> AppError { AppError(Other, m) }
}

fn load(path: text) -> Result<text, AppError> needs Filesystem {
  let body = ResultOps.map_err(read_file(path), AppErrors.from_io)?
  Ok(body)
}
```

The checker types `map_err` from its arguments, the same way `ResultOps.unwrap_or` is typed (`wrapper_op` in `checker/call.rs`): the callback's parameter must accept the error type (E0201 otherwise), and the result carries the callback's return type, so the `?` that follows is checked by the existing E0205 rule. `rename` and `review` already track function names passed as arguments (`fn_arg.rs`), so a rename of `from_io` follows.

### D2. `?` does not convert
Rust's `?` calls `From::from` implicitly. Nerva keeps `?` as is, for the reason RFC-036 gave (alternative 5): an implicit conversion is control flow an agent must infer from a trait impl elsewhere, and an explicit one is visible on the line. The E0205 hint gains the new route: `fix: ResultOps.map_err(<expr>, <converter>) before ?`.

### D3. The cause chain
A typed error keeps its cause as a record field. For a text cause, `cause: text` and the existing `ErrorOps.wrap` give the `context: cause` rendering. For a typed cause, `cause: Option<AppError>` works only if a record may refer to itself; checking that is the first task of phase 2 and, if it is refused, the phase adds recursion for `Option` fields only. `ErrorOps` is not changed.

### D4. What stays out
- **Implicit `From` and `Box<dyn Error>`.** Both rely on traits and dynamic dispatch the language does not have.
- **Payload variants** (`Truncated(at)`), the Rust enum. RFC-036 deferred them (alternative 3) and nothing here needs them: the record carries the context. They get their own RFC if a program is found that needs them.
- **Changing std contracts' errors.** `Result<T, text>` stays the type for failures nobody branches on (RFC-036 D7).

## Examples
`ResultOps.map_err(Json.decode(t), AppErrors.from_json)?` inside a function returning `Result<Order, AppError>`: the text error of the decoder becomes `AppError(BadInput, message)` on the line that calls it.

## Alternatives considered
1. **Implicit `From` at `?`.** Closest to Rust; rejected (D2).
2. **A `?` with a converter, `read_file(p) ? AppErrors.from_io`.** One token shorter; a new syntax form in the parser, `lower`, `fmt` and `visit`, for something a std op does with no grammar change. Revisit if `map_err` shows up on most lines of real programs.
3. **Do nothing.** The four-line `match` stays; programs keep text errors.

## Agent impact
An agent reading one line sees where the error type changes and which function does it. The signature of `load` already lists the typed error, so callers know what to match on. `nerva docs errors` gains one example (checked by `docs.rs`).

## Security and performance
No new authority. `map_err` is one callback call on the `Err` path and nothing on `Ok`.

## Acceptance criteria
- `ResultOps.map_err` in `std/result.nrv` and its infra, typed in `checker/call.rs`, run by `nerva run` and a built binary with the same result.
- Conformance: `Ok` untouched; `Err` converted; a callback with the wrong parameter type is E0201; `?` after `map_err` into a typed error passes, and without it E0205 shows the new hint.
- A realistic program with three fallible calls (read, decode, write) written with `map_err`, compared with the `match` version.
- `docs/agent/errors.md` and `std.md` updated, and a self-referencing `cause` field checked or the limit documented.

## Phased build plan
1. **`map_err`** plus the E0205 hint, tests and docs.
2. **Cause chain**: the self-reference check, one `errors.md` example.
3. **Later, not planned here**: payload variants, a readable print for a record returned from `main`.

## Unresolved
- Whether a recursive `Option<AppError>` field is accepted today.
- Whether `map_err` is enough in practice, or whether alternative 2 is worth a grammar change after a real program uses it.
