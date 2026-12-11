---
status: accepted
---

# Classes have mutable fields and instance functions (inheritance follows)

A class may declare fields (`field name: T`, optional `= init`, optional `protected`/`private`, optional `readonly`). Fields are mutable unless `readonly`. Instances are shared references: `let b = a` aliases, `obj.field = e` is visible through every alias, and `obj.f(x)` calls the instance function `Class.f(obj, x)` whose first parameter is `self`. Records, lists and scalars stay values. Design and rejected alternatives: RFC-035.

## Considered Options

- Keep classes stateless and `State` the only memory (ADR 0003): typed data cannot live with its behaviour and every agent re-invents keyed text.
- Immutable fields with copy-with: no aliasing, but heavy for stateful objects and a bigger syntax. Rejected by the owner (RFC-035 Q7).
- Mutable fields as shared references (taken): familiar to Java, C# and TypeScript users; aliasing is made explicit in the docs and the checker.

## Consequences

- Reverses ADR 0003's consequence "no fields, no state in classes". Single inheritance with mandatory `override` (RFC-035 phase 3) is the only reuse mechanism between classes; contracts stay the answer for behaviour boundaries and `needs`.
- Interaction with ADR 0002: `bind` still selects classes (implementations), not instances; instances carry no capabilities and a `satisfies` class has no fields (E0707). Test doubles are unchanged.
- No `==` on instances (E0201); no cycle collector, so a cycle of instances leaks.
- An instance with a non-`readonly` field cannot cross a task boundary (E0712); `State` remains the cross-task memory.
- Test purity (ADR 0005) holds because there are no module-level values that could hold an instance.
