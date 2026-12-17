# RFC-048: The toolchain writes the imports it already names

## Status
Built (owner direction, 2026-12-17). No new diagnostic code; E0101 (not imported) and W0706 (unused import) keep their meaning.

## Summary
`nerva check` and `nerva build` add `import M` for a name that is defined in one other module, and remove an import that is never used, in the project's own files, then format and look again. The run prints `imports: <file>: +module -module`. `--read-only` and `--dry-run` write nothing and report the same diagnostics as before.

## Motivation
A review of the Haiku quality run's Nerva build transcript (21 `check`/`test` calls, 54 turns, against 18 turns for Go) found imports as the largest single cluster of diagnostics: an unused-import warning in 7 of 21 calls, and "defined in module X, which is not imported" in 6 build calls and again in the change and refactor phases. Each one cost a turn to read, an edit to apply and another check to confirm, and the compiler already printed the exact line to add or remove.

Customer impact: an agent (or a person) spends the turns on the program instead of on an import list the compiler can write. The same fix is made by the same rule every time.

## Design
- **When.** `check` and `build`, not `--read-only`, not `--dry-run`. `run` and `test` still only report.
- **Add.** For each E0101 that says a name's module "is not imported", add `import <module>` to that file. Names are unique program-wide (E0103), so the module is never a guess. Added imports are sorted and written at the top; the formatter does the rest.
- **Remove.** For each W0706, delete the import line it points at.
- **Layers.** A file in `usecase/` is never given an import of `infra.`, `host.` or `composition.`: that import would be a layer violation, so the error stays for the person or agent to resolve with a contract.
- **Loop.** Fix, format, analyse again, at most three passes, because a fix can expose the next (a removed import that was hiding another).
- **Report.** One stderr line per run, `imports: file: +a -b; file2: ...`. Files are listed under `formatted` as well, since they were rewritten.

## Alternatives considered
1. **Only suggest it (status quo).** The fix line already exists and still costs a round trip each time. Rejected.
2. **Sort the whole import block in the formatter.** Changes every file and every expected output for no behaviour change. Deferred.
3. **Guess among several modules.** Not needed: a name has one defining module.
4. **Do it in `run` and `test` too.** Those commands do not write own files today, so an edit there would surprise. Rejected.

## Agent impact
`nerva docs` says to leave imports to the toolchain. The E0101 and W0706 rows in `errors.md` note that `check` and `build` fix them.

## Acceptance criteria
`tests/fix_imports.rs`: a missing import is added and an unused one removed by `check`, a second run has nothing to do, `build` does the same, `--read-only` and `--dry-run` leave the file as it was and still fail, and a usecase is not given an `infra` import. Conformance cases that assert E0101 or W0706 run with `--read-only`.

## Unresolved
- Imports are not sorted by the formatter; added ones are sorted among themselves only.
- `nerva test` and `nerva run` report an unimported name without fixing it; a person runs `check`.
- Comment-at-top-of-file (E0621) is the next largest repeat in the same transcripts and is not covered here.
