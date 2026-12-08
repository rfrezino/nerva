# RFC-022: Philosophy, principles and rejected features

## Summary
Nerva removes decisions from software development: one canonical way per construct, explicit behavior, strong compiler enforcement. This RFC states the principles and lists what the language refuses to include.

## Motivation
Ambiguity is an engineering cost, and costlier with several agents editing one codebase. Every feature must reinforce a principle, or it is not added.

## Design
**Principles**
1. Agent-native: built for autonomous, parallel agents.
2. Strongly typed: errors before runtime where possible.
3. High performance: native execution, predictable resources.
4. Fast compilation: short feedback loops (hard requirement, RFC-013).
5. Deliberate simplicity: one canonical syntax, formatting, error model, module layout, DI model, test model and architecture model.
6. Architecture enforcement (RFC-005).
7. Native testing (RFC-007).
8. Traceability: changes map to affected tests and contracts (RFC-008).
9. Explicit dependencies, replaceable through contracts (RFC-006).
10. Interface-first: applications depend on contracts, not implementations (RFC-002).
11. Deterministic: no hidden behavior.
12. Compiler-guided: structured, actionable feedback (RFC-009).

**Stance.** Boring is a feature. Predictability beats expressiveness: the goal is more things done correctly and consistently, not more things expressible. A feature needs a stated reason tied to a principle.

**Rejected features**
1. Multiple syntaxes for the same operation (loops, conditionals, error propagation).
2. Unrestricted metaprogramming and procedural macros.
3. Implicit runtime dependency resolution as the default.
4. Uncontrolled dynamic typing.
5. Competing testing frameworks and mocking libraries.
6. Competing formatting styles.
7. Architectural rules that live only in documentation.
8. Hidden external side effects; ambient authority.
9. Unnecessary runtime reflection and dynamic loading.
10. Dependencies that cannot be replaced cleanly.
11. Implicit conversions between semantically different types.
12. Diagnostics that cannot be parsed programmatically.
13. A package ecosystem that confuses implementations with contracts.
14. Features added only because other languages have them.

## Examples
None; this RFC is a filter for the others.

## Alternatives considered
- A framework or linters on an existing language: cheaper, cannot guarantee enforcement (RFC-001); tested by the baseline experiment.
- A more expressive language with strong conventions: conventions are what agents vary.

## Agent impact
Fewer valid spellings means less variation between agents and less to learn from a small corpus (issue 1).

## Security and performance
Rejecting ambient authority and reflection is a security position as well as a simplicity one.

## Acceptance criteria
The consistency experiment (`docs/experiments/success-measures.md`) shows lower variation than the baseline arm.

## Unresolved
- A process for adding a feature: the RFC must cite a principle and a rejected-feature check.
- Whether the list is binding or advisory for the standard library.
