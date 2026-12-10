# RFC-032: Standard capabilities as contracts with Nerva base implementations

Status: Draft (proposal; needs the owner's decision before any implementation)

## Summary
RFC-001 and ADR 0002 decide that capabilities and application contracts share one mechanism (`needs`, `bind`) and that capabilities are "interfaces with default implementations". Today that is only true in principle: a standard capability is a set of built-in functions, and its test doubles are provider names hard-coded in a Rust `match` (`nerva-interp`, `Stmt::Bind`). This RFC proposes making each standard capability a real contract in the standard environment, with a base implementation written in Nerva over a small host primitive, so a program or a test binds the implementation it wants.

## Motivation
- `Http` has no double, so `fn main() needs Http { http_serve(...) }` could not run in a test (a `MemHttp` stop-gap now exists in the old style, RFC-031 amendment).
- A user cannot write their own provider for `Console`, `Filesystem` or `Clock`; only the fixed doubles exist.
- Each new capability needs Rust changes in the checker (`CAPS`, `provider()`) and the interpreter (`Bind` match), which is the opposite of one mechanism.

## Constraints already decided (do not reopen without a reason)
- RFC-006 / RFC-027 decision 3: `bind Console to X` in an `application` is E0607, because "capabilities come from the host" and a production provider mechanism "would break run/binary parity". Any design here must keep `nerva run` and a built binary behaving identically (CLAUDE.md).
- Capabilities are never ambient: code reaches the outside world only through a capability it needs (RFC-001).

## Design options
1. **Status quo plus doubles in Rust** (what exists). Cheapest; keeps adding special cases per capability; users cannot provide implementations.
2. **Contracts in std, host primitives underneath.** Each capability is a contract in the standard environment (for example `Http` with `serve(handler)`); the base implementation is a Nerva class (`HostHttp`) calling a small set of host primitives; test doubles are ordinary Nerva classes (`MemHttp`), and a user can write their own. Parity holds because the base implementation is Nerva source compiled into both modes and the primitives are the same in the interpreter and the binary. Needs: how the standard environment is loaded, how `bind` resolves a capability by default (no explicit bind in production), and what E0607 becomes.
3. **Option 2 for new or test-only providers only.** Allow user-written providers in tests while production keeps the host default. Smaller than 2, keeps E0607 and parity trivially, still unifies doubles. Does not let production code choose an implementation.

## Recommendation
Option 3 first, as a migration path to 2: move the existing doubles from the Rust `match` into std Nerva classes one capability at a time, keep E0607 for applications, and decide the production question separately. This is a recommendation for the owner, not a decision.

## Agent impact
Fewer special names to learn: a double is a class an agent can read with `nerva explain`. Risk: more surface (contract per capability) in `nerva docs`, which has size limits.

## Security and performance
No new ambient authority. A Nerva base implementation adds a call layer over the host primitive; measure before moving hot capabilities (`Console`, `State`).

## Acceptance criteria
- A test can bind a user-written provider for a standard capability and the existing doubles keep working unchanged.
- `nerva run` and a built binary agree on every conformance case touching a capability.
- `docs/agent/effects.md` lists each capability, its contract and its doubles.
- No program that passes `nerva check` today stops passing.

## Unresolved
- Production selection: how a program picks a non-default implementation without breaking parity (RFC-006 says no mechanism exists).
- Whether E0607 stays, is relaxed, or is replaced.
- Granularity: one contract per capability, or per function group (RFC-001 leaves it per contract).
- Migration order and the performance budget for `Console` and `State`.
