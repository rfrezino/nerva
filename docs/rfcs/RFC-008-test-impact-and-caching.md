# RFC-008: Test impact analysis and caching

## Summary
The compiler keeps a graph of symbols, contracts, implementations, bindings and tests, selects the tests a change can affect, and states how complete that analysis is. Result caching by semantic hash is a later phase.

## Motivation
Running every test after every change does not scale, and choosing tests by hand is unreliable. The graph also feeds agents the question "what did my change touch".

## Design
- **Graph:** nodes for functions, tests, contracts (`cap:`), implementations and (later) modules and layers; edges `calls`, `needs`, `binds`, `uses`. `nerva graph --format=json` prints it. The first version is built.
- **Scopes:** direct (tests of changed symbols), transitive (tests reaching them), contract (conformance suites of a changed contract or implementation), integration (tests marked multi-module), full.
- **Selection:** `nerva test --affected --changed=<symbols>`; the changed set is an input, so analysis does not depend on a version-control system.
- **Confidence:** each report says `complete`, `conservative` or `incomplete`. Reflection and dynamically loaded plugins make it incomplete; incomplete widens the scope, never narrows it. An unknown changed symbol selects everything (built).
- **Report:** counts per scope, the recommended number of tests, the full-suite size and the confidence, as JSON.
- **Caching (later):** records keyed by semantic hash of normalized meaning: test hash plus the hashes of its dependencies. No record means run. Hermetic actions, local cache by default, optional shared server primed by CI.
- Pants showed that import inference misses runtime string imports; reflection and dynamic loading are limited for that reason (RFC-001).

## Examples
```
nerva test --affected --changed=Invoice --format=json
{ "scope": {"direct": 4, "transitive": 12, "contract": 2, "integration": 1}, "recommended": 19, "full": 1240, "confidence": "complete" }
```

## Alternatives considered
- Version-control diff as the source of change: easy, fragile across rebases and generated code.
- Manual annotations only: drift from the code.
- Run everything: correct, slow.

## Agent impact
An agent can ask for the minimal safe set after a change and sees when the answer is not trustworthy.

## Security and performance
Cache records are keyed by content, so a poisoned record needs a hash collision; the shared cache server must authenticate writers.

## Acceptance criteria
Conformance cases (some built): selection by function, by implementation, by capability, widening on an unknown symbol. To add: contract and integration scopes, the confidence field, plugin-induced `incomplete`.

## Unresolved
- Definition and normalization of the semantic hash.
- How external services enter the graph.
- Test-level hashes when tests rebind contracts.
