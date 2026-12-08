# RFC-010: Error model (Result)

## Summary
There is one error mechanism: `Result<T, E>`, handled by exhaustive matching. No exceptions, no panics in library code.

## Motivation
One canonical way to fail keeps agent output consistent and keeps failure visible in signatures, where the compiler and impact analysis can see it.

## Design
- Fallible functions return `Result<T, E>`; `E` is a named, documented type.
- Matching on a `Result` must be exhaustive; ignoring a `Result` is an error.
- A single propagation operator (`?`-style) forwards the error and converts only through a declared `From`-like conversion.
- Capability failures (RFC-001) are ordinary `Result` errors defined by the capability's contract.
- Unrecoverable bugs (violated invariants) abort the task, not the process; the structured-concurrency scope (RFC-012) reports it.
- Every error type has a stable code and docs (RFC-017); the compiler's own diagnostics use the same convention (RFC-009).

## Examples
Illustrative syntax only.
```
fn load(p: Path) -> Result<Config, ConfigError> needs Filesystem {
  let text = read(p)?
  parse(text)
}
```

## Alternatives considered
- Exceptions: invisible control flow, defeats effect and impact analysis.
- Both `Result` and exceptions (as in many mainstream languages): two ways to fail.
- Error codes only: no types, no exhaustiveness.

## Agent impact
The set of failures a function can produce is in its signature; diagnostics for an unhandled case list the missing variants with a suggested match arm.

## Unresolved
- Error-conversion rules for `?` across contract boundaries.
- Whether the abort-the-task rule is enough for embedded targets.
- Backtrace and context attachment.
