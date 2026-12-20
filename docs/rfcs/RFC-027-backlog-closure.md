# RFC-027: Backlog closure: coreutils coverage, multi-contract satisfies, capability binds, Args

## Summary
Closes seven backlog items with the smallest complete version of each and records what is deferred and why. Shipped: an honest coverage table for the 108 reference coreutils plus the text-only utilities that carry real semantics (`fold expand unexpand comm tsort factor pathchk`, then `join expr split ln shuf mktemp`); the built-in `random_int`; `class X satisfies A, B`; error E0607 for an application binding a capability; `Args` as its own capability; a pinned limit of the `?` origin trail; `covering` in `nerva explain`. Deferred: teardown (`defer`).

## Motivation
"Continue with the things we are missing" was an unbounded list. Seventy-five of 108 reference utilities were missing and most are blocked by bytes, hashing, processes or metadata; implementing them all would hide the language gaps the project exists to find. The honest answer is a table that says why each is missing.

## Design

### Scope of the seven items
| # | Item | Decision | Reason |
|---|---|---|---|
| 1 | Missing coreutils | Table for all 108; ship text-only utilities with real semantics | Most of the rest is blocked by language gaps, listed per row. Deferred by choice: `printf`, `fmt`, `pr` (large format or layout engines, low value as a language probe), `du` (apparent size only would mislead), `truncate` (ASCII only would mislead), `env` (without a command it duplicates `printenv`), `ln -s` (`MemFs` has no symlink model, so `make_symlink` could not be tested) |
| 2 | One class for several contracts | `class X satisfies A, B` | Removes boilerplate; binds stay explicit (`bind A to X`, `bind B to X`), no auto-binding |
| 3 | Binding a capability in an application | Forbidden, E0607 | Capabilities come from the host; doubles are test-only; allowing it would need a production provider mechanism and break run/binary parity |
| 4 | `Args` | Own capability, split from `Env` | A test that only passes arguments should not need `Env` |
| 5 | Origin trail with equal payloads | Pinned and documented, not fixed | The trail has one global slot matched by `==`; telling equal payloads apart means tagging values, which would change equality or the `Value` shape for a debugging aid |
| 6 | `declared` vs `reaching` in `explain` | Document both, add `covering` | Neither set contains the other; forcing one would hide information. `covering` is their intersection |
| 7 | Teardown | Deferred | Every test gets a fresh `Interp` with in-memory doubles, so nothing needs cleaning; only the three tests that bind `RealNative` and `RealDatabase` touch the outside world, and running a teardown after a failure needs a test-runner change. `defer` (RFC-007) stays the candidate |

### Coreutils
- The README table is hand-written (the blockers are prose) and pinned by a test: the rows marked done must equal `Registry.all()` plus `[`, and the counts line must match.
- Utilities are grouped in dispatch files because the cyclomatic cap of 10 forbids one big `match`: group `text` (`fold expand unexpand comm tsort factor pathchk`) and group `tools` (`join expr split ln shuf mktemp`). Each is one `match` arm per utility, listed in `Registry` (`group` and `members`) and in `Main.dispatch`.
- Shipped limits: columns are characters in `fold`; `unexpand` leaves a single space before a stop alone, as GNU; `comm` reports unsorted input on stderr and still exits 0; `factor` is trial division on 64-bit integers; `pathchk` cannot receive an empty operand (the shared option parser drops it).

- Group `tools` ships `join expr split ln shuf mktemp`. Gaps recorded in the README: `expr` has no `:` regular expression operator, `split` has no `-b`/`-C` (bytes), `ln` is hard links only, `join` has no `-i`, `mktemp` cannot set the mode.

### The built-in `random_int`
`random_int(lo: integer, hi: integer) -> integer needs Random`, both ends included (documented in RFC-024 with its double `FixedRandom`). It is the only new built-in: it unlocks `shuf` and `mktemp`, runs through the same code in `nerva run` and in a built binary, and is replaced in tests by `FixedRandom("...")`. The double takes text of integers rather than a list because the language has no list literal.

### Multi-contract `satisfies`
`class X satisfies A, B [from "lib"]`. AST: `ClassDecl.satisfies` and `ImplDecl.contracts` are lists of `ContractRef { name, pos }`, `AST_VERSION` 9. `nerva ir` and `nerva inspect` always print `"satisfies": [..]` (an array also for one contract, none for a plain class, so the shape never changes). The graph has one `satisfies` edge per contract; the interpreter is unchanged (dispatch is `bindings[contract] -> impl`, then the function by operation name). Checks: E0102, E0502 (once), E0603 (per contract, naming it), E0402 (the message lists the contracts of the class), new E0608 (listed twice). The binding-cycle check (E0604) now follows only the operations of the bound contract; before, a class bound under two contracts that used one contract from the other reported a false cycle. No auto-binding: the user writes each `bind`.

### Capability binds
`bind Console to X` in an `application` is E0607 with a fix ("remove the bind, or bind a contract of your own that needs Console"), checked before the E0102 lookup. Probe result: every name in `CAPS` is rejected the same way; a user contract named like a capability keeps its own duplicate-name behaviour (the check applies only when no such contract exists). `nerva run` and `nerva build` stop at the check, so no binary exists for such a program.

### `Args`
`Args` joins the capability list; `args()` needs `Args`; `FixedArgs("a b")` is the double of `Args` (before: of `Env`). `FixedEnv` stays the double of `Env`. E0606 is unchanged in spirit: `args` stays a raw call and `needs Args` is flagged wherever `needs Env` is. The migration list was closed and mechanical (type tables, the two interpreter files kept as they were because nothing mapped the double through `Env`, the coreutils `main.nrv` and its three test files, two conformance cases, two Rust test projects, the RFCs); `Main.main` of coreutils now declares `needs Args, Env, Console, Filesystem, Clock, Random`. Verified through `nerva run examples/coreutils -- echo hi` and the built binary in `coreutils.rs`.

### Origin trail, `explain` and teardown
- The trail limit is pinned by two CLI tests and stated in RFC-026 (known limit, not a bug to fix here).
- `explain` gains `covering` (declared and reaching); RFC-026 defines all three sets.
- Teardown: the deferral and its reason are in RFC-007; revisit when a test creates a real resource.

### Outcome
| # | Item | Result |
|---|---|---|
| 1 | Missing coreutils | Done (reduced): coverage table of 108 (46 done, 46 missing, 16 out of scope), `fold expand unexpand comm tsort factor pathchk join expr split ln shuf mktemp` |
| 2 | Multi-contract `satisfies` | Done |
| 3 | Capability bind in an application | Done: E0607 |
| 4 | `Args` capability | Done |
| 5 | Trail with equal payloads | Pinned and documented, not fixed |
| 6 | `declared` vs `reaching` | Documented, `covering` added |
| 7 | Teardown | Built later as `teardown { }` (RFC-057) |

## Examples
`nerva run examples/coreutils -- factor 360` prints `360: 2 2 2 3 3 5`.

## Alternatives considered
Generated coverage table: rejected, the reasons are prose. Implementing every utility with partial semantics: rejected, a partial `du` or `truncate` would mislead readers about what the language can do.

## Agent impact
An agent asking "can Nerva express X?" reads one table instead of probing. Each missing row names the blocker, so the next language item is easy to rank.

## Security and performance
No new capability in the coreutils work: every utility declares `Filesystem` and `Console` only. `factor` of a large prime is slow by design (trial division); documented.

## Acceptance criteria
- The README lists 108 utilities and its counts equal `Registry.all()` (test `readme_coverage_table_matches_the_registry`).
- Every new utility has tests under `examples/coreutils/tests/utils` and a row in the CLI table that runs through `nerva run` and a built binary with identical output.

## Unresolved
Bytes, hashing, processes, metadata and a symlink double are the blockers for most remaining rows; they are separate RFCs.

## Follow-ups
Language server and incremental analysis, an HTTP config source, auto-binding of contracts, an `Args`-free alternative, `ln -s` with a symlink double, `printf`, `fmt`, `pr`, `du`, `truncate`, `env`, teardown.
