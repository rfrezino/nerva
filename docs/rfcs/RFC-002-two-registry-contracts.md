# RFC-002: Two-registry contract model

## Summary
Interfaces ("contracts") and implementations live in separate packages and separate registries. An implementation declares which contract versions it satisfies, and the registry verifies the claim by compiling and running the contract's conformance suite.

## Motivation
Applications depend on behavior, not on a vendor. Separating contracts from implementations lets agents swap Postgres for an in-memory fake with confidence, and lets contract authors and implementers evolve independently.

## Design
- **Contract registry:** holds contracts only (no implementation code). A contract carries typed operations, documented behavioral rules, and an executable conformance suite.
- **Implementation registry:** each package must pass the conformance suite of every contract version it declares.
- **Versioning on both sides:** `database.contracts@1`; `implementation database.postgres@3.4 satisfies database.contracts@1`.
- **Matching:** explicit `satisfies` declarations, verified by compile-and-run. Structural matching is used for discovery only, never for trust.
- **Immutability:** a released contract version never changes; applications pin versions.
- **Governance (issue 9):** open publishing, namespaces per account or organization, verified publishers, a reserved official namespace, adoption signals shown to users.
- **Agent access:** a registry MCP server exposes search, contract text, conformance results.
- **Documentation:** public items without docs are rejected by compiler and registry. A public item is a non-`private` function, a type or a class; `private` functions are exempt once doc syntax exists (RFC-028).

## Examples
Illustrative syntax only.
```
contract database@1 { fn query(sql: Sql) -> Result<Rows, DbError> }
implementation database.postgres@3.4 satisfies database@1
```

## Alternatives considered
- Structural matching for everything: cheap, but passes the type check and fails the behavior.
- Single registry with tags: mixes trust levels and lets implementation code leak into contract resolution.
- Mutable contracts with deprecation: breaks pinning and reproducibility.

## Agent impact
Agents choose implementations by querying conformance results rather than reading prose, and can generate a new implementation against the suite as an objective acceptance test.

## Unresolved
- Two-audience semver (contract authors vs implementers).
- Adapters between contract versions. (Several versions of a package can coexist in one project as separate contracts, RFC-015, decision 31; an implementation still satisfies exactly the version it imports.)
- Vendor extensions to contracts (issue 9).
