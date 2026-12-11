# RFC-039: Function references for server handlers

## Status
Draft, to be built by `.claude/thoughts/plans/planned/2026-12-11-rfc-039-server-handler-function-references.md`. Owner approved option A of RFC-038 F6 in its narrow form (2026-12-11). Not Accepted until built.

## Summary
`tcp_serve(port, Server.handle, 0)` and `http_serve(HttpConfig.port(), RouteItemRequest.run, 0)`: the handler is `Class.fn` without parentheses. It is legal only as the second argument of `tcp_serve` and `http_serve`. It is not a function type: no variable holds it, no closure, no passing it around. The text form (`"Server.handle"`) keeps working and gets warning W0714.

## Motivation
A handler named by text is invisible: a rename does not reach it, the checker draws no edge from the host to the handler, `nerva review` and `nerva impact` cannot see the route, the import is flagged W0706, and a wrong name fails only when the server starts (RFC-038 F6; items_api GAPS 2, rosedb GAPS 26). The `Class.fn` form already exists for `map|filter|all|any|fold` (RFC-033) and parses as a dotted `Var`, so there is no new syntax.

## Design
1. **Where.** Argument 2 of `tcp_serve` and `http_serve` (3 arguments). A dotted `Var` there that is not a local is a handler reference; no AST change, no `AST_VERSION` bump. The interpreter passes it to the existing run-time path as the same text value, so `nerva run` and a built binary behave identically.
2. **Checks (same pass as `fn_arg`).** The function exists (E0101); it is visible and callable from here (the existing E0609 and E0514/E0515 checks); its `needs` are charged to the caller; the signature fits: `tcp_serve` takes 1 `text` parameter and returns `text`; `http_serve` takes 3 to 5 `text` parameters and returns `HttpResponse` (E0202 for the count, E0201 for a type).
3. **In a host** the target must be a usecase `run`; any other target, a plain class function included, is E0515 like a direct call. Outside a host (composition, plain class, test) any callable function is accepted.
4. **Edge.** The reference is a `fn_ref` site (rename, `explain`, `refs`) and a `calls` edge in the graph, so `nerva review` and `nerva impact` see host to usecase, and W0706 no longer fires for the handler's import.
5. **Old form.** A string literal handler raises W0714 "server handler named by text", with the fix "write `Class.fn` without quotes". No autofix: the rewrite can turn a legal composition handler into an E0515 inside a host, so a person decides. The form is not removed in this RFC; remove it (make it an error) in a later RFC once examples and `services/registry` are migrated and no conformance case needs it. Any other non-literal expression keeps today's behaviour (an `unresolved_handler`, which blocks rename, E1104).
6. **Not done.** No function type, no `fn` values in variables, lists or records, no closures, no other builtin taking a reference.

## Examples
```
host Api "Serves the items API" {
  fn run() -> Result<unit, text> needs ItemStore, HttpConfig, Http {
    http_serve(HttpConfig.port(), RouteItemRequest.run, 0)
    Ok(())
  }
}
```
rosedb: the handler needs the log path, which only a host or composition may read (`Env`, E0606), so `usecase ServeLine` has `run(line: text) -> text needs Keydir, Wal, Clock, LogPath`, where `LogPath` is a usecase contract bound in the composition to an infra that reads it through `Config`, and the host loads the config before serving (the items_api pattern).

## Alternatives considered
- RFC-038 F6 option B (a second public host function): loosens E0517 and still names the handler by text.
- A general function type: closures, capture, effect polymorphism; far beyond the need.

## Agent impact
Renames and `nerva review` cover servers. One more warning, W0714, in `docs/agent/errors.md`; `effects.md` shows the new form.

## Security and performance
No change: the same run-time call. Handler `needs` are now declared by the caller and checked, so a host cannot hide a capability behind a text name.

## Acceptance criteria
Conformance cases: positive for both builtins, wrong signature, non-usecase target in a host (E0515), missing function (E0101), old text form (W0714). tcp_serve parity test uses the reference form in `nerva run` and in a built binary. rosedb (88 tests, coverage 90 or more) and items_api (12 tests) pass on the new form; `nerva check --read-only` is clean on every example project.

## Unresolved
None. Whether and when to make the text form an error is deferred on purpose (design point 5).
