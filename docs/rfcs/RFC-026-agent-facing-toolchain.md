# RFC-026: Agent-facing toolchain: test ids, error kinds, explain, watch

## Summary
The toolchain gives an agent (or a person in a terminal) stable handles and structured answers: every test has a unique **id** used by selection and results, assertions can carry a **message**, every runtime error and failure has a **kind**, `nerva explain` answers "what is this, who uses it, what covers it, what do I run", secrets are redacted by their type, and `nerva check --watch` streams one report per change. The interpreter and a built binary report errors identically.

## Motivation
Test names repeat across files in practice (rows, copied descriptions), so selecting "that one test" was ambiguous and `--scope` mislabelled every `each` row as `unit`. A failure said what was compared but not why it mattered, a runtime error was one unclassified string, finding the tests for a function meant reading several files, a secret could leak through a `{:?}` anywhere in the interpreter, and an agent re-ran `check` by hand after every edit.

## Design
1. **Test id.** `<file>::<name>` of the lowered test, e.g. `tests/utils/cat.nrv::Missing file is reported`; a row is `<name> [row N]`; newlines in a description become `\n`. `nerva test` results carry `id`, `file`, `line` (before `name`). `--affected`, `--category`, `--scope` and the new `--test=<id,...>` work on ids and intersect; an unknown id is `unknown test id `X`` on stderr, exit 2. `--affected` that selects nothing prints `no tests affected` on stderr and exits 0. Text mode prints `PASS|FAIL <id>`, the failure message indented, and `N passed, M failed`. `impact` and the graph name tests by id. E0103 (unique names) is kept; ids sit beside it. The lowered `TestDecl` has a `target` (the `test for` subject, rows included), which fixes row scopes.
2. **Assertion message.** `assert <expr> "why"`: a plain string literal on the expression's last line. It appears as `failure.message` and in `assertion failed: file:l:c: why`. No interpolation.
3. **Error kind.** Every failure has `failure.kind`: `assertion`, or the kind of the runtime error that stopped the test.

| Kind | Meaning |
|---|---|
| `overflow` | integer or decimal overflow |
| `no_match` | no `match` arm matched |
| `stack_overflow` | recursion depth cap |
| `config` | config key or schema problem, missing environment variable |
| `capability` | no binding, or a capability not available here |
| `io` | foreign call or listen failure |
| `task` | a task panicked or returned an error nobody handled |
| `internal` | defensive checks that the checker should make unreachable |

`nerva run` and a built binary print `runtime error[<kind>]: <message>` on stderr and exit 1; a test stopped by an error reads `test stopped on error[<kind>]: <message>`. `main` returning an `Err` keeps `runtime error: main returned an error: ...`.
4. **`each` rows.** A row with the wrong number of values is E0001 at the row's first token: `row has 1 value, 2 expected`.
5. **`nerva explain <path> <Symbol>`** (or `--symbol=`): for `Class.fn` or a class.
```json
{"symbol":"Cat.run","kind":"function","file":"utils/cat.nrv","line":15,"col":6,
 "layer":null,"module":"utils.cat",
 "signature":{"params":[{"name":"args","type":"List<text>"}],"returns":"integer","needs":["Filesystem","Console"],"pure":false},
 "callers":["Readers.run"],"callees":["Cat.options"],
 "tests":{"declared":[{"id":"...","file":"...","line":4}],"reaching":[{"id":"...","file":"...","line":4}],"covering":[{"id":"...","file":"...","line":4}]},
 "run":"nerva test <path> --affected --changed=Cat.run"}
```
Three sets of tests, each a different question:
   - `declared`: the author's intent, the tests of the class that name this function with `test fn` or name no function (a class-level test is declared for every function of the class, even when it only exercises a helper).
   - `reaching`: a static over-approximation, what `impact` selects, every test whose call graph reaches the symbol, including tests of callers and of other classes.
   - `covering`: the intersection, tests that name the symbol (or its class) **and** reach it. This is the shortest honest answer to "which tests exercise this function".
   Neither `declared` nor `reaching` contains the other (a declared test may never call the function; a reaching test may belong to a caller), which is why `covering` is a third set and neither of the two is replaced. `explain` prints all three in text (`tests declared (N)`, `tests reaching (N)`, `tests covering (N)`) and JSON. A class has `functions` instead of `signature`. Every signature carries `visibility` (`public` or `private`, RFC-028); text mode prints `private` before a private function. Callers of an implementation function appear as `impl:Class`; contract-op calls are not callees. `test fn f` naming a function the target lacks is E0405. Unknown symbol: `no function or class named X (use nerva inspect for records and contracts)`, exit 1. Text mode prints the same facts as lines; `<path>` in `run` is a literal placeholder, since the answer must not depend on where the project sits.
6. **Redaction by type.** `Secret` is its own runtime type whose `Debug` prints `<secret>` and that has no `Display`; `reveal` is the only accessor. No print site needs to remember to mask it. Diagnostics and `explain` are static and carry no runtime values. Text produced by `reveal` is ordinary text and is not redacted.
7. **`nerva check --watch`.** Polls `.nrv` files and `nerva.toml` every 500 ms and re-runs the whole check on change; each run prints one compact JSON `Report` line (`schema_version` 1) in `--format=json`, or the diagnostics plus `checked: N error(s), M warning(s)` on stderr. A load failure is that run's diagnostics. Any other command with `--watch` exits 2. `--watch` never writes: it implies `--read-only` (RFC-030). Binary mode has no CLI subcommands, so it is not affected.
8. **`?` origin trail.** The interpreter records where an `Err` was created (file:line:col and function) and each function it passed through with `?`. It lives out of band (`Interp.trail`, not in `Value`), so `==`, `show` and `match` on `Err` do not change, and the AST does not change. A failing assertion whose compared side is that `Err` gets `failure.origin` and `failure.propagated` (JSON) and the lines `  created at <file>:<l>:<c> in <fn>` / `  propagated by ? in <fn> (<file>:<l>:<c>)` in `message`, after the snippet and before `left`/`right`; `main` returning that `Err` prints the same lines after `main returned an error: ...`, identically for `nerva run` and a built binary. Only names and positions are printed, never the payload, so a `Secret` stays `<secret>`. Limits: the trail describes the most recently created `Err` and is shown only when payloads are equal, so two live Errs with equal payloads share the latest trail (**known limit, pinned by `error_origin.rs`**: for `first()` and `second()` both returning `Err("bad")`, the failing value of `first()` is reported with the origin of `second()`; a different payload after it gets no trail at all; fixing this would mean tagging values, which would change equality or the `Value` shape for a debugging aid, so it is documented and not fixed, RFC-027); re-wrapping (`Err(e) => Err(e)`) starts a new trail; no trail across `spawn`/`join`/`scope` or in `serve` handlers; at most 64 hops are kept and 12 shown; a hop's column is the start of the `?` operand.

## Examples
```
$ nerva test examples/coreutils --test='tests/utils/cat.nrv::Missing file is reported'
PASS tests/utils/cat.nrv::Missing file is reported
1 passed, 0 failed
$ nerva check . --watch --format=json
{"schema_version":1,"diagnostics":[]}
```

## Alternatives considered
- `nerva test --for <Symbol>`: `explain` already lists the tests and the command to run; a second way to the same selection is not worth a flag.
- Ids replacing E0103: names unique program-wide still read best in output; ids are for tools. Relaxing E0103 is a follow-up.
- New error kinds through a division operator and `ZeroDivision`: there is no division yet.

## Agent impact
An agent selects, re-runs and reads tests by one stable string, gets a reason and a class for every failure, finds covering tests and the command to run from one call, and can leave `check --watch` running.

## Security and performance
Redaction is structural (see 6). Watch polling walks the source tree twice a second; a full check is about 0.1 s. Ids are computed from the lowered program, with no cache.

## Acceptance criteria
Conformance: `testing/test_ids`, `row_scope`, `select_by_id`, `assert_message`, `error_kind_overflow`, `secret_in_*`, `testing/test_fn_unknown`, `structure/explain_*`, `syntax/each_row_*`, `testing/error_origin_trail`, `testing/error_origin_secret`. CLI tests: `test_ids`, `error_kinds` (run and built binary), `explain`, `secrets`, `watch`, `error_origin` (run and built binary).

## Unresolved
## Follow-ups
a language server; relaxing E0103; test result caching; division and `ZeroDivision`; redacting `reveal` output; a bare string statement as an assertion message; contract-op callees in `explain`.
