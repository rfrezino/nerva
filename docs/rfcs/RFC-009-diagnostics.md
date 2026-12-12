# RFC-009: Diagnostics format

## Summary
The compiler reports problems as structured, versioned JSON. Codes are stable identifiers; message text is not part of the contract. Nerva uses its own schema; SARIF export is later work.

## Motivation
Agents act on diagnostics, and the compiler conformance suite compares them. Both need fields that SARIF has no slot for (a machine-applicable suggested fix tied to a capability) and codes that survive message rewording.

## Design
Output of `nerva <command> --format=json`:
```
{ "schema_version": 1, "diagnostics": [ ... ], "result": <command payload, optional> }
```
Each diagnostic: `code`, `severity` (`error` for now; `warning` and `recommendation` reserved), `file`, `line`, `col` (1-based), `message`, optional `symbol`, optional `suggested_fix`, optional `related` (a list of `{file, line, col, message}` for further locations, omitted when empty; RFC-029). Diagnostics are sorted by file, line, column, code. The compiler conformance suite compares `code`, `file`, `line` and `col` only.

Code ranges: E00xx lexing and parsing, E01xx names and declarations, E02xx types, E03xx effects, E04xx tests. E05xx architecture (RFC-005), E06xx composition and member visibility (RFC-006, RFC-028), E0701 free function (ADR 0003), E0702 loose test (ADR 0004), E0703 misplaced test file (ADR 0005), E0801 spawn outside a scope and E0802 write under a read lock (RFC-012), W07xx structural warnings and R07xx recommendations (RFC-023), E09xx formatting, E10xx foreign declarations (RFC-003), E11xx reference graph and rename (RFC-029). Only errors fail a build; warnings and recommendations do not.

| Code | Meaning |
|------|---------|
| E0001 | Unexpected token (syntax error); also an `each` row with the wrong number of values (`row has 1 value, 2 expected`) |
| E0002 | Unterminated string literal |
| E0003 | Unexpected character |
| E0004 | Integer literal too large |
| E0005 | File cannot be read |
| E0101 | Unknown name or function |
| E0102 | Unknown type, or wrong number of type arguments |
| E0103 | Duplicate definition |
| E0201 | Type mismatch |
| E0202 | Wrong number of arguments |
| E0203 | Non-exhaustive match |
| E0204 | A `Result` is ignored |
| E0205 | Misuse of `?` |
| E0301 | Call needs a capability the function does not declare |
| E0302 | Ambient authority (direct access to the outside world) |
| E0303 | Unknown capability |
| E0401 | Call needs a capability the test has not bound |
| E0402 | `bind` target is not a provider of that capability |
| E0404 | `bind` outside a test |
| E0405 | `test fn` names a function the `test for` target does not have |
| E0501 | Import crosses layers in a forbidden direction |
| E0502 | Declaration in the wrong layer (contracts: usecase; implementations: infra or host) |
| E0504 | Module dependency cycle |
| E0601 | Contract is needed but has no binding |
| E0602 | Contract is bound twice |
| E0603 | Implementation or binding does not match its contract (unknown op, signature mismatch, missing op, bad target); with `satisfies A, B` the message names the contract it concerns |
| E0604 | Binding cycle |
| E0605 | `composition` outside the composition root |
| E0606 | Raw environment access (`env_or`, `env_get`, `env_list`, `args`, `config_load`, `needs Env` or `needs Args`) inside a usecase or infra file; a `host` and the composition root may (RFC-038 D5) |
| E0607 | A `composition` binds a capability (`bind Console to X`); capabilities come from the host, so the bind is removed or a contract of the program's own is bound instead (E0102 was reported before) |
| E0608 | A contract is listed twice in one `satisfies` list |
| E0609 | A `private` function is used outside its class or the tests of that class (RFC-028) |
| E0610 | `private` on a function of a class that satisfies a contract: contract operations are public (RFC-028) |
| E0611 | A composition has more than one `start` line; the first is kept (RFC-038 D5) |
| E0613 | A `tcp_serve` or `http_serve` handler is a text literal instead of a function reference `Class.fn` (RFC-039) |
| E0614 | A file in `domain/`, `application/`, `infrastructure/` or `delivery/`: these are not layer folders; the fix names `usecase/`, `infra/` or `host/` (RFC-038) |
| E0701 | Function outside a class |
| E0702 | Test outside a `test for` block (top level or inside a class) |
| E0703 | Test file is not at `tests/<source path>` |
| E0801 | `spawn` outside a `scope` |
| E0802 | Direct `write_file` inside a `with read` block |
| E1001 | `unsafe extern` in a class that does not satisfy a contract |
| E1002 | Foreign fn declares no `needs` |
| E1003 | Foreign fn uses a type that cannot cross the C boundary |
| E1101 | `rename`: the symbol is not found, or the name matches several declarations (RFC-029) |
| E1102 | `rename`: the new name is not valid, or is already declared where it would be used (RFC-029) |
| E1103 | `rename`: the symbol is defined in a package, the prelude or foreign code (RFC-029) |
| E1104 | `rename`: it cannot be applied safely: the project already fails, an `http_serve` handler cannot be edited, a file changed, or the result fails check (RFC-029) |
| E0901 | File is not in canonical format (`check --read-only`; RFC-030) |
| W0701 | Nesting too deep |
| W0702 | Function too long |
| W0703 | Too many parameters |
| W0704 | Cyclomatic complexity too high |
| W0705 | Unused `let` |
| W0706 | Unused import |
| W0707 | More than one class in a file |
| W0709 | Test file holds more than one `test for` block, or other declarations |
| W0710 | Direct dependency (`[dependencies]`) that no application file imports |
| R0701 | Recommendation (advisory) |

## Examples
```
{ "code": "E0301", "severity": "error", "file": "main.nrv", "line": 3, "col": 3,
  "message": "`stamp` needs Clock, but fn `total` does not declare it",
  "symbol": "stamp", "suggested_fix": "add `needs Clock` to fn total" }
```

## Alternatives considered
- SARIF as the native format: tool support, but no place for a typed fix.
- Free-text messages as the contract: breaks every time a message is reworded.

## Agent impact
An agent can branch on `code` and apply `suggested_fix` without parsing prose.

## Unresolved
- `warning` and `recommendation` severities and their codes.
- Multi-location diagnostics: closed by `related` (RFC-029); only the refusals of `rename` fill it so far.
- Syntax errors stop at the first one per file; whether to recover.
