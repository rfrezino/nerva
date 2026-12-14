# RFC-040: Concrete classes are reached through contracts

## Status
Built (owner direction, 2026-12-14). Not committed. Error code E0616; the `std` contracts and their default bindings.

## Summary
Code in `usecase/`, `infra/` and `host/` never calls a plain class of a package, of the standard library (`std`) or of an unlayered module: it declares `needs Contract` and calls `Contract.op(...)`. Every `std` class is now a contract plus a default `infra`. The default is bound by the toolchain; a `bind` in the composition or in a test replaces it.

## Motivation
RFC-037 and RFC-038 made an `infra` reachable only through its contract (E0505), but a usecase could still import and call `MoneyOps.add`, `HttpReply.bytes`, `ConfigSources.from_file`, a package class or a root-level class. Those are hard dependencies on code the user does not own and cannot swap in a test. The owner wants every dependency of the business logic to be an interface, the standard library included.

## Design
1. **The rule (E0616).** In a function of a layered file (`usecase`, `infra`, `host`) that is not itself in a package, a call `Class.fn` is an error when `Class` is a plain class (not a usecase, infra or host, which keep E0505, E0514, E0515) that lives in a package, in `std` or in an unlayered module, and is neither the caller's own class nor in the caller's own module. A plain helper class in a layer folder (legal under W0711) stays callable. Composition, `start` functions and tests are not layered and are unaffected. Builtin functions and capabilities (`needs Filesystem`) are not classes: ADR 0002 already treats a capability as a contract.
2. **`std` as contracts.** `std.money`, `std.http` and `std.config` declare `contract MoneyOps`, `HttpReply`, `ConfigSources` and an `infra` that satisfies each (`StdMoneyOps`, `StdHttpReply`, `StdConfigSources`). The `std/` files are exempt from the infra-folder rule (E0510). Types and records (`Money`, `HttpResponse`) are still used by name.
3. **Default binding.** The interpreter seeds its bindings with every `std` infra for each contract it satisfies. A `bind` in the composition, or in a test, overwrites the entry; it is not E0602, which stays for two user binds of one contract. The checker does not report E0601 for a `std` contract and does not require a `bind` (E0401) in a test. `needs MoneyOps` is still required on the caller (E0301), so effects stay visible. `nerva run` and a built binary behave the same.
4. **Direct calls.** `StdMoneyOps.add(...)` is E0505 from anywhere, like any infra.
5. **One file each (E0617).** A contract and a class that satisfies it never share a file, so importing the contract does not import the implementation's imports. The `std` infra lives in `std/infra/<name>.nrv` (module `std.infra.<name>`), the contract and types in `std/<name>.nrv`. Existing fixtures that put both in one file were split (`contracts.nrv`).
6. **Effects on contract operations (E0618, E0619).** `fn from_file(path: text) -> List<text> needs Filesystem` in a contract: the operation's capabilities are a ceiling for implementations, not an obligation for callers (a first version made callers inherit them; it forced unit tests with pure fakes to bind `Database` and `Native`, against ADR 0005, and was removed). Only capabilities may be named (E0619). An implementation of a `std` contract may use fewer capabilities than declared, never more (E0618). Purity of a test follows what it binds (ADR 0005). `needs MoneyOps` itself is a dependency, not an effect: it does not make a test unpure.
7. **Class-level `needs`.** `usecase Copy "..." needs Reader, Writer { ... }`: contracts are collaborators of the whole class, so every function (private helpers included, foreign functions excluded) gets them in `lower`; the formatter prints them back. Capabilities stay per function, because purity is a per-function question; naming one at class level is E0620.
8. **Integration means a real boundary (ADR 0007 changed).** A test is `integration` when it binds a real provider (`RealNative`, `RealDatabase`), `acceptance` when its target is a composition, `unit` otherwise, so a flow that uses stubs is a unit test and each class that reaches outside needs one thin integration test. A test that calls a std contract it does not bind counts the default implementation's capabilities for its `pure`/`unpure` category.
9. **Domain types in contracts (W0712).** A bare `integer`, `decimal` or `text` parameter or result of a contract operation, or of a public usecase or host function, is warning W0712 (R0701 keeps guessing from names such as `id` and `price`). Aliases are already distinct types, and type names are unique program-wide, so one app declares each domain type once; across packages share a types-only package, or convert in an `infra`. No mapper syntax: equivalence cannot be inferred from a name, and a conversion function can check. Warning first; it becomes an error once the repo is migrated. Refined types (`Age` between 0 and 150, a fallible constructor) are a separate RFC.
10. **Std is like a package, but part of the toolchain.** It ships inside the `nerva` binary and is versioned with it; what the user may do is replace the binding, which matters most for testing.

## Examples
```text
import std.money

usecase Total "Adds two amounts" {
  fn run(a: Money, b: Money) -> Result<Money, text> needs MoneyOps { MoneyOps.add(a, b) }
}
```
```text
composition App { bind MoneyOps to RefusingMoney  start Main.main }
```

## Alternatives considered
- Exempt pure `std` classes: rejected by the owner; the rule is strict and uniform.
- Enforce only in `usecase/`: rejected; the owner chose all layers.
- Make `needs` optional for `std` contracts: it would hide the effects of an overriding implementation.

## Agent impact
`docs/agent/layers.md` (rule row and a "Standard library" section) and `docs/agent/errors.md` (E0616). The registry service and four conformance cases gained `needs ConfigSources` or `needs HttpReply` and the matching `import std.*`.

## Security and performance
No new capability. One map lookup per call for the new check.

## Acceptance criteria
Conformance: `architecture/usecase_calls_unlayered_class_e0616`, `architecture/usecase_calls_std_infra_e0505`, `testing/std_default_and_override`, `composition/std_default_override_ok`. The registry tests pass with the default `std` bindings.

## Unresolved
- A report of which classes reach outside and have no integration test yet (the list of required integration tests) is not built; the scope label is its first step.
- E0618 holds `std` contracts only. Applying it to every contract was tried and rejected for now: an FFI contract such as `PostgresClient` (`Database`, `Native`) would push those capabilities up through the store contract into every usecase, and a usecase unit test with a pure fake store would have to bind them. Needs an answer for effect-polymorphic tests (a bound pure double satisfying the contract) first.
- A package class called from a layered file is E0616 too; packages that want to be called must export a contract and an `infra` (E0519 already forbids exporting a usecase or host).
- The default binding is a fixed table of the `std/` infra; a package cannot declare a default binding yet.
- `examples/items_api/host/api.nrv` still carries its own copy of `ConfigSources.from_file` under a comment that predates this change.
