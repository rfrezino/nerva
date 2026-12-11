# RFC-029: Reference graph and refactoring: `explain --refs` and `rename`

## Summary
The checker records every name it resolves, with the exact position of the name token, into a **reference table**. Two commands read that table and never search or lex text to find references:

- `nerva explain <path> <symbol> --refs` lists every use of a symbol (who references it, and where). `explain` also accepts records, contracts, newtypes and implementations now.
- `nerva rename <path> <symbol> <new>` edits exactly those positions, re-checks the whole project in memory and writes only if it still passes `nerva check`.

Both only read source, so they behave the same under `nerva run` and in a built binary. Language semantics, diagnostics, `--dump=ast`, `AST_VERSION`, the default `explain` output and `impact` do not change.

## Motivation
An agent that renames a symbol today greps, edits each file and re-checks, and can miss a use or leave a half-renamed project. The compiler already resolves every name, so it is the only authority that can say exactly where a symbol is used. The customer here is the agent (and whoever pays its tokens): no grep, no per-file edit, no missed reference, and a refusal that says what to do next.

## Design
- **Reference table** (`nerva-check/src/refs.rs`). `Refs` holds declarations (`key`, kind, name, declaration sites, `external`, `foreign`) and uses (`key` to sites `{file, line, col, len, kind, in}`). A key is `<kind>:<canonical name>`: `class:`, `impl:`, `contract:`, `record:`, `type:` (newtype), `app:`, `fn:Class.fn`, `op:Contract.op`, `field:Record.f`, `local:Class.fn#name`. Recording is a side effect of the lookups the checker already makes (`check_refs` returns it next to the diagnostics; `check` is unchanged), so diagnostics and types do not change. Lowering clones test bodies, so sites are deduplicated by `(file, line, col, len)`. Prelude and package files are tagged `external`.
- **Positions.** The parse tree gains positions the parser already knew (`for` variable, pattern variable, field name, `spawn` callee, test `bind` provider, `test fn` name, `test for` target after lowering, class name of a lowered function). They are `serde(skip)`, so `--dump=ast` and `AST_VERSION` do not change. A dotted token (`Class.fn`, `x.field`) is recorded per segment: the head is as long as its name, the next segment starts after the dot. Columns are characters.
- **Kinds of use**: `declaration`, `type`, `needs`, `satisfies`, `bind`, `start`, `test_target`, `test_fn`, `call`, `spawn`, `field`, `local`, `handler_string`, `fn_ref` (a function named as the argument of `map`/`filter`/`all`/`any`, RFC-033; typed, unlike `handler_string`).
- **`http_serve` handler.** The one reference the type system does not see is the handler name in `http_serve(port, "Class.fn", limit)`. A plain string literal that names a known function is recorded as `handler_string`; `rename` edits it only when the source text is exactly the quoted name. A handler that is not a string literal makes `rename` of any function refuse (E1104), because the function it names cannot be known.
- **`explain --refs`**. Opt-in flag. Without it the output is what `explain` printed before. With it, text adds one `file:line:col: kind  context` line per site; JSON `result` gains `declared` and `references: [{file, line, col, len, kind, in}]`.
- **`rename`**. `nerva rename <path> <symbol> <new> [--dry-run] [--format=json]`, or `--symbol=` `--to=` with the path last. Steps: check usage (exit 2); the project must check clean; resolve the symbol through the table; refuse external, foreign or ambiguous symbols and collisions; build one edit per site (head-only for a `Class.fn` token, segment-only for `x.field`); apply in memory, re-parse, lower, check and structure (a verification of the result, never the way references are found); format only the edited files; re-read every file and refuse if it changed on disk; write `<file>.tmp-<pid>` beside each target and rename all, restoring from memory if one fails. Exit 0 applied or dry-run ok, 1 refused (nothing written), 2 bad usage.
- **Symbols**: `Name` (class, contract, record, newtype, implementation, application), `Class.fn`, `Contract.op`, `Record.field`, `Class.fn#name` (a parameter or local, resolved by the checker's scope; the name bound twice in one function is refused with the positions). Not renameable: foreign `unsafe extern` functions (the name is the C symbol), package and prelude symbols, modules and files, test names, comments (a count of comments that mention the old name is reported as `not_edited`), import aliases and locals of tests (follow-ups).
- **Diagnostics.** `Diagnostic.related: [{file, line, col, message}]`, skipped in JSON when empty (`schema_version` stays 1), printed as `also: file:line:col: message` lines before `fix:`. New codes E1101 symbol not found or ambiguous, E1102 invalid or colliding new name, E1103 package, prelude or foreign symbol, E1104 the rename cannot be applied safely (project failing, handler string, file changed, result fails check).

## Examples
```
nerva explain . Invoice.total --refs
nerva rename . Invoice.total grand_total --dry-run --format=json
nerva rename . Invoice.total#tax vat
```

## Alternatives considered
- Token rewrite plus re-check (rejected: text-based, no field or local rename, wrong on shadowing).
- A separate resolver pass over the AST (rejected: a second copy of the checker's rules drifts, and field renames need types).
- `--force` writing a result that fails check, or auto-suffixing colliding names (rejected: refusals are the contract).
- `nerva move` for modules and files (a different command: it changes import paths, mirrored test paths and layer rules). Superseded by RFC-038 D8: `nerva check` moves misplaced files.

## Agent impact
One command per question. A rename refusal is a normal diagnostic (stable code, location, `related`, `fix:`), so an agent branches on it like on any other.

## Security and performance
Writes only inside the project directory it was given, only after a clean re-check, and never package files. The table is built on every check; the cost is one string key and a small site per name.

## Acceptance criteria
Round trip: rename then rename back is byte-identical for every renameable symbol of every example project. `explain --refs` equals the sites `rename --dry-run` reports. Refusals write nothing. `nerva check`, `test` and `run` and a built binary behave the same before and after a rename. The existing workspace suite, docs tests and conformance stay green.

## Unresolved
Renaming import aliases, locals inside tests, and the parameter names of contract operations; `nerva move` (superseded by RFC-038 D8).

> Note (RFC-035): rename reformats the files it edits, so a renamed function can move to its alphabetical place. "Rename, then rename back, is byte-identical" holds from a canonical starting file only.
