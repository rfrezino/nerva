# RFC-013: Compilation model and speed

## Summary
Compilation is a pipeline of phases that exchange versioned, serialized forms. Modules compile separately against their dependencies' signatures. Compile speed is a hard requirement.

## Motivation
Two goals meet here: fast feedback for agents (the Doc's hard requirement) and a bootstrap path where each phase can be reimplemented in Nerva and checked against the Rust compiler (ADR 0001).

## Design
- **Phases:** lex, parse, resolve, type and effect check, lower, execute (interpreter) or emit (backend, RFC-014).
- **Serialized boundaries:** each phase's output has a versioned format (AST, typed IR, diagnostics, effect and symbol graph). Formats are documented and carry a schema version; the first implementation is JSON for inspection, with a binary form added if size or speed demands it.
- **Separate compilation:** a module compiles against the public (non-`private`, RFC-028) signatures and contract text of its dependencies, never their bodies. No cross-module inference (RFC-004).
- **Small units and limited generics:** module size guidance is advisory (decision 8); generics are monomorphized with a cap-and-report diagnostic for bloat.
- **No procedural macros.**
- **Incremental:** results are keyed by semantic hash of normalized meaning (RFC-008). The first plan builds the symbol and effect graph and test selection only; the hash cache is later.
- **Deterministic:** the same inputs produce byte-identical outputs.
- **Diagnostics:** every phase reports in the structured format of RFC-009.

## Examples
Illustrative CLI.
```
nerva check --format=json      # diagnostics only
nerva graph --format=json      # symbol and effect graph
```

## Alternatives considered
- Single in-memory pipeline with no stable intermediate forms: faster to write, blocks incremental porting to Nerva.
- Whole-program inference: simpler language, defeats separate compilation.

## Agent impact
Intermediate forms are inspectable, so an agent or a test can examine any phase. The same forms are what the compiler conformance suite compares.

## Unresolved
- Binary format and its versioning policy.
- Semantic-hash definition (RFC-008).
- Monomorphization cap values.
