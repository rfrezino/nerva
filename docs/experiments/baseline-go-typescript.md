# Experiment design: linter-only baseline (issues 2, 3)

Status: design only; not run.

## Question
How much of Nerva's claimed benefit (testability without mocks, no ambient authority, reliable impact analysis, agent consistency) does a Go or TypeScript project recover with the same rules enforced by linters and CI?

## Setup
- Same task set for both arms: small services using clock, filesystem and database, plus a change-and-test cycle.
- **Baseline arm:** Go or TypeScript with enforced rules: no direct `os`/`fs`/`time` imports outside adapter packages (import-linter or ArchUnit-style), architecture layering checks, a canonical formatter, dependency-injected capabilities by convention.
- **Nerva arm:** the prototype compiler once phase 3 passes.
- Same agent, same prompts, same budget; agents may not see the other arm.

## Measures
- Rule violations that reach review (reflection, dynamic import, transitive access).
- Variation across N independent agent runs for the same task (consistency).
- Tests selected versus tests needed after a change (impact analysis precision and recall).
- Time to green for a change.

## Confounds to control
- Language familiarity of the agent (training data): compare against Nerva with docs supplied in context.
- Rule strictness: the baseline gets the strictest linter config we can write, not a weak one.
- Task difficulty: tasks are fixed before either arm runs.

## Decision rule
If the baseline recovers most of the safety and consistency benefit, issue 2's case for a new language is weak and RFC-001 should be revisited before phase 3 investment grows.
