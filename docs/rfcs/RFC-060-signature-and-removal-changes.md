# RFC-060: Signature, record and dead-code changes

## Summary
Five commands beside `rename` (RFC-029), for changes that touch many places and are easy to leave half done: `add-param`, `remove-param`, `add-field`, `remove-field` and `remove`. The agent gives the intent; the compiler finds the sites, re-checks the whole project in memory and writes everything or nothing.

## Motivation
An agent that adds a parameter today edits the declaration, runs `check`, reads one error per caller and repeats. The customer is the agent and whoever pays its tokens: one command instead of a find-and-fix loop, and no half-changed project.

## Design
- Sites come from the reference table. How far an argument list or a block reaches comes from the tokens at those sites. Nothing searches text for names.
- **`add-param <fn> "name: Type" [--value=<expr>]`** appends the parameter and passes `--value` at every call, naming the arguments when there are two or more. A contract operation changes with its implementations; an override family changes from its root.
- **`remove-param <fn> <name>`** refuses while a body reads it, or when a dropped argument contains a call, `?` or `spawn`.
- **`add-field <Record> "name: Type" [--value=<expr>]`** adds the field and passes `--value` at every construction. A record update `T(..r, ...)` copies it from `r` and is left alone.
- **`remove-field <Record> <name>`** refuses while the field is read.
- **`remove <symbol>`** deletes a function with its `test fn <name>` blocks (and a test file left empty), or a type. It refuses while the symbol is used anywhere else.
- Missing imports that the new text needs are added, as `check` does (RFC-048). Edited files are reformatted. `--dry-run` writes nothing. Refusals reuse E1101 to E1105.
- A function passed by name (`map(xs, A.f)`, a server handler) cannot change its signature: there is no argument list to edit.

## Alternatives considered
- `reorder-params` (left out: calls name their arguments, so order matters little).
- Adding `needs` automatically (rejected: it grants a capability that `review` asks a human to look at).
- Filling new `match` arms (rejected: what an arm does is a decision).

## Security and performance
Writes only the project's own files, only after a clean re-check.

## Acceptance criteria
`crates/nerva-cli/tests/change.rs`: each command keeps the project passing its tests; refusals write nothing. The commands only edit source, so `nerva run` and a built binary are unaffected.

## Unresolved
`move`, `extract-contract`, `dedupe` and `introduce-type`. A record decoded from text starts requiring an added field; `add-field` does not report this.
