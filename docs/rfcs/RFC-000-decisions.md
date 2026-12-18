# RFC-000: Decisions record

## Status
Draft. Source: Nerva Design Overview and Open Issues (rev 29). Syntax in all RFCs is illustrative only.

## Resolved decisions
1. **Memory model: ownership, no tracing collector, inferred lifetimes / value semantics.**
   Rationale: performance goals (compare to Rust/Go, LLVM backend, compile-time memory safety) require it. Source: issue 4.
   The doc's "sharper thesis" sentence that calls the language garbage-collected is superseded by this decision and is read as: a capability-safe, effect-tracked language with native tests and structured diagnostics.
2. **CLI name is `nerva`.** Rationale: matches the product; the placeholder name `lang` is retired. Subcommands: `new|check|build|run|test|graph|inspect|package|docs` (`format` was removed, RFC-038 D8). Source: doc inconsistency (CLI section vs docs command).
3. **Syntax is illustrative** until a syntax RFC exists. Rationale: the doc says so; issue 8 says syntax may not drive agent variation. Source: issue 8.
4. **Vendor extensions and the migration RFC stay open**, listed in the Unresolved section of RFC-002 and RFC-003. Source: issues 9, 5.
5. **Architecture: Onion is the default profile**; profiles are declarative and publishable, one per application, fully enforced. Rationale: one canonical way, without hard-coding one architecture. Source: issue 6.
6. **C-interface FFI only inside implementation packages, behind a contract, marked unsafe.** Rationale: keeps unsafety out of application code. Source: issue 5.
7. **Concurrency: Go-style lightweight tasks, structured concurrency, built-in scheduler, no async/await.** Rationale: one model, no function coloring. Source: issue 5.
8. **Hard-fail only on hard-to-game rules** (e.g. dependency cycles); the rest is advisory. Rationale: metrics that can be gamed produce gaming. Source: issue 7.
9. **Agent coordination is out of language scope**; the language exposes the dependency graph. Rationale: keep the language small. Source: issue 10.
10. **Compiler is written in Rust first; the goal is a Nerva-written compiler.** The Rust compiler stays as a pinned seed. Rationale: see ADR 0001. Source: planning session.
11. **Prototype runs on an interpreter; native backends wait for RFC-011.** Source: ADR 0001.
12. **Compiler conformance suite is language-neutral data files**, compared by diagnostic code and location. Source: ADR 0001.
13. **One mechanism for capabilities and application contracts** (`needs` / `bind`). Source: ADR 0002.
14. **Rev 29 and RFC-000 are authoritative**; the original long proposal feeds missing content but does not override decisions. Source: planning session.
15. **RFC numbering follows the README, not the long proposal's Appendix B.** See COVERAGE.md. Source: planning session.
16. **Complexity limits are advisory; hard errors only for cycles, architecture violations, canonical formatting (enforced by `check --read-only`; plain `check` rewrites layout, RFC-030) and functions outside a class (decision 21) and tests outside a `test for` block (decision 22) or at the wrong path (decision 23).** Extends decision 8. Source: planning session, RFC-023.
17. **Module ownership stays outside the language** (project metadata). Extends decision 9. Source: planning session.
18. **Dependency resolution is compile-time by default; runtime only for declared plugin points.** Source: RFC-006.
19. **Money is a domain type, not a standard-library type**: the language has decimal and nominal types (`type Price = decimal`), and an application declares its own. Source: RFC-023.
20. **Onion profile has four layers plus a composition root outside them**, the only place that binds. Source: RFC-005.
21. **Every function lives in a class; one class per file (advisory); `class X satisfies C` replaces `implementation`; no inheritance (inheritance: superseded by RFC-035, single `extends`).** Source: user request, ADR 0003.
22. **Every test lives in a `test for Class|Application { test "Name" { ... } }` block, one block per file; other test placement is an error.** Source: user request, ADR 0004.
23. **Test files live in `tests/`, mirroring the path of the file they test; `nerva test` categorizes tests as pure or unpure from `needs`.** Source: user request, ADR 0005.
24. **Concurrency is built as `scope`, `spawn`, `join` and a scoped `Mutex` (`with`); channels come later.** Source: user request, decision 7, RFC-012.
25. **FFI is `unsafe extern "C" ["lib"] fn` inside a class that satisfies a contract, and it must declare `needs`.** Prototype marshals `integer`, `bool` and borrowed `text` in one register each. Source: user request, RFC-003.
26. **A project may use packages through `nerva.toml`, and serves HTTP with the built-in `http_serve(port, Class.fn, limit)` (earlier text form removed, RFC-039).** Package sources join the program as external files; the handler gets `(method, path, body)` and returns `HttpResponse`. Source: user request, `examples/items_api`.
27. **Nerva has two ways to run a program and both are permanent: the interpreter for development, a self-contained binary for delivery.** `nerva run` (interpreter, no build step) gives the fast edit-and-reload loop, which agents and watchers rely on; `nerva build` produces the single executable that is shipped and deployed. Both consume the same checked program and must behave identically. The first `nerva build` embeds the checked sources in a copy of the runtime (portable, not native-speed); native backends (RFC-014) replace the payload later without changing the command or the artifact. Source: user request, RFC-014.
28. **Libraries are distributed as source, like Rust crates; applications are delivered as binaries from `nerva build`.** Every published version carries a registry-computed `source_sha256`. Prebuilt artifacts may be added later next to the source, never instead of it. Source: user request, RFC-015.
29. **Registry dependencies are exact `owner.name@version` entries in `[dependencies]`, fetched into `.nerva/deps/` and pinned by `nerva.lock`; withdrawing hides a version without deleting it.** Requirements may be ranges (`^1.2`, `>=1,<2`, bare = exact); a `nerva.lock` that satisfies the manifest is authoritative. Prototype limit: a greedy resolver without backtracking (multiple versions: decision 31). Source: user request, RFC-015.
30. **The `nerva` command is a launcher that resolves the project's pinned toolchain by default.** `nerva.toml` pins an exact `nerva = "N.N.N"`; the launcher runs that version from a local cache and downloads it (checksum-pinned in `nerva.lock`) when missing, so developers never manage language versions by hand and projects with different versions coexist. No install/use/global commands. Source: user request, RFC-019.
31. **A project may hold several versions of one package: each is an instance with private dependencies, and the app picks versions in imports with `import <module> from <owner.name> version "<req>" as <alias>`.** Names are isolated by renaming the declared names of multi-instance packages at load (no checker or interpreter change), types of different versions are distinct, and there are no adapters; contracts of different versions are separate contracts (RFC-002 non-goal unchanged). Source: user request, RFC-015.
32. **Application configuration is one startup-loaded, read-only store behind the `Config` capability, filled from any source (env, file, service), read through narrow per-consumer contracts; raw `Env` access is only for the composition root.** Source: user request, RFC-025.
33. **The toolchain exposes stable test ids, assertion messages, error kinds, `nerva explain` and `check --watch`, and the interpreter and a built binary report errors identically.** Secrets are redacted by type. Source: user request, RFC-026.
34. **The coreutils example keeps an honest coverage table of all 108 reference utilities (done, missing with its blocker, or out of scope), pinned by a test; only text-only utilities with real semantics are added, and `printf fmt pr du truncate env ln -s` are deferred by choice.** Source: user request, RFC-027.
35. **One class may satisfy several contracts (`class X satisfies A, B`), with explicit binds and no auto-binding; an `application` may not bind a capability (E0607).** Source: user request, RFC-027.
36. **Process arguments are their own capability, `Args`: `args()` needs `Args` (not `Env`), the test double is `bind Args to FixedArgs("a b")`, and `args`/`needs Args` stay composition-only (E0606).** Supersedes the `Env` wording of decisions 24 and 32 for `args()`. Source: user request, RFC-027.
37. **`nerva explain` reports three test sets: `declared` (intent), `reaching` (static call graph) and `covering` (both); the `?` origin trail keeps its one-slot limit for equal payloads (pinned, documented); teardown stays deferred.** Source: user request, RFC-026, RFC-027.
38. **Member visibility: functions are public by default; `private fn` restricts a function to its own class and the tests of that class (`test for Class`); no `public` keyword (`protected` added by RFC-035), no `private` class or type.** Compile-time only (E0609, E0610). Source: user request, RFC-028.

## Deferred
- Concrete syntax.
- Vendor extensions to contracts (issue 9).
- Migration RFC (issue 5).
