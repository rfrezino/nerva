# RFC-005: Architecture profiles

## Summary
The compiler enforces a declared architecture: an ordered set of layers and the dependency directions between them. A profile is declarative and publishable; Onion is the default. One profile per application, fully enforced.

## Motivation
Architectural boundaries kept as convention are broken by accident, and by agents most often. If the compiler knows the layers it can reject a domain module importing a database driver, and it can tell an agent which modules a task may touch.

## Design
- **Profile:** layer names, an order, the allowed dependency directions, which declaration kinds each layer may hold, and the composition root. Declared once at the application root (RFC-000 decision 5).
- **Onion default:** layers `domain`, `application`, `infrastructure`, `delivery`.
  - Inner layers never depend on outer ones.
  - Contracts live in `domain` and `application`; implementations live in `infrastructure` and `delivery`.
  - The **composition root** sits outside the layers. It is the only place that binds implementations to contracts (RFC-006).
- Small applications are not forced into empty layers; the rules are about direction, not about how many modules exist.
- Changing the profile of an application is an explicit migration, never an edit.
- A module's layer comes from where it sits under the profile's layer names. The graph (RFC-008) exposes layers so tools can scope work to a layer or module.
- Violations are errors in the E05xx range (RFC-009), with a suggested fix: declare a contract in the inner layer and bind the implementation in the composition root.

## Examples
Illustrative syntax only.
```
profile onion
module domain.invoice
import infrastructure.postgres      // E0501: domain cannot depend on infrastructure
```

## Alternatives considered
- Hard-coded Onion: simpler, but one architecture for every application.
- Generic visibility rules with no named layers: flexible, loses the ability to explain a violation in architectural terms. Member-level `private` (RFC-028) is separate and narrower: layers stay module-level.
- Linter or architecture-test library: not enforced across every code path.

## Agent impact
The layer and module graph tells an agent which modules a task can modify; a violation names the broken direction and the fix. Ownership of modules by teams or agents stays outside the language (RFC-000 decision 9).

## Security and performance
Layer checks run on the module graph, not on bodies, so they cost little. Keeping implementation imports out of inner layers also limits what a dependency can reach.

## Acceptance criteria
Conformance cases: a domain import of infrastructure is rejected (E0501) with the right location; the same code in infrastructure passes; a program with only one layer in use passes.

## Unresolved
- The published format of a profile and how a monorepo with several applications shares profiles.
- Which layer tests belong to.
- Where cross-cutting concerns such as logging sit.
