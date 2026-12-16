# RFC-042: Hygiene warnings and the small gaps a review found

## Status
Built (owner direction, 2026-12-15). Warning codes W0713, W0714, W0715.

## Summary
A blind review of a service an agent wrote found problems the compiler could have said at once: every file at the top level of an HTTP service, the same function written twice, functions nobody calls except their tests. The checker now warns about each, so the author learns while writing and not from a reviewer. Three smaller gaps close with them: `[a, b]` list literals, an atomic `write_file`, and the append-log idiom for a torn last line.

## Motivation
The fixes live in the toolchain so the mistakes do not repeat for any author, whatever the model. Each warning is cheap to act on and names the fix.

## Design
- **W0713**: a project that calls `http_serve` and has no file under `usecase/`, `infra/`, `host/` or `composition/` (`tests/` does not count). Reported once, at the first `http_serve`.
- **W0714**: two functions of user classes (outside `tests/`) with the same parameters and body, the body having 3 or more statements. Reported on the later one, naming the first. Overrides and foreign functions are skipped.
- **W0715**: a function nobody calls, or only tests call (a call from its own body does not count). Only in a program with an entry (`main` or an application `start`). Skipped: packages' own code, overrides and their roots, contract implementations, and everything when a handler is chosen at run time (`unresolved_handlers`).
- Warnings run only when the program has no errors, after the checker (`nerva_check::hygiene`, called from `analyse`).
- **List literals**: `[]`, `[a]`, `[a, b]`; `[]` is `List<Any>` and joins any list type; a mixed literal is E0201. A `[` after an expression is E0001. Map and Set literals are not part of this change.
- **`write_file`** writes a synced temp file beside the target and renames it over, keeping permissions and following a symlink: a crash leaves the old content or the new. `append_file` stays non-atomic; the docs say a reader of an append-only log skips a final line that does not parse.

## Alternatives considered
- Error instead of warning: dead code and flat layout are judgement calls, and an error would block a work in progress.
- Detect near-duplicates: noisy; only identical bodies are reported.

## Agent impact
`docs/agent/errors.md` lists the codes, `types.md` and `syntax.md` describe list literals, `effects.md` states the `write_file` guarantee.

## Security and performance
`write_file` costs one extra rename and fsync. The lints walk the program once.

## Acceptance criteria
Conformance cases updated for the new warnings; `nerva-cli` tests `fs_builtins` (atomic write) and `list_literals`; coreutils stays warning-free.

## Unresolved
Generic Map and Set literals; whether W0715 should become an error in `--strict` runs.
