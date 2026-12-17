# RFC-023: Structural limits, diagnostics levels and recommendations

## Summary
The compiler reports at three levels: error, warning, recommendation. Only objective, hard-to-game rules are errors. Complexity measures start as advisory with configurable thresholds. Domain-type suggestions are recommendations.

## Motivation
The compiler should own the fundamentals that linters usually carry, without turning gameable metrics into errors that produce gaming (RFC-000 decision 8).

## Design
- **Levels:** `error` stops the build; `warning` is valid but suspect; `recommendation` is an opportunity. All are machine readable (RFC-009).
- **Policy table**

| Rule | Level |
|------|-------|
| Canonical formatting (`nerva check` rewrites it; `nerva check --read-only` fails with E0901) | error |
| Module dependency cycles | error |
| Architecture violations (RFC-005) | error |
| Nesting depth, function length, cyclomatic complexity, parameter count | warning, thresholds configurable within compiler-defined bounds |
| Unused declarations | warning |
| Primitive obsession (`DOMAIN_TYPE_RECOMMENDED`) | recommendation |
| Large public API surface, extractable responsibilities | recommendation |

- **Complexity budgets:** each metric has a threshold; exceeding it produces a diagnostic with the metric, the actual value, the limit and a suggested extraction. Promotion of a metric to error requires experiment evidence (issue 3, success measures).
- **Domain-type recommendation:** a parameter or field of a primitive type whose name matches a known concept (price, amount, id) is flagged. There is no `Money` in the standard library: decimal and nominal types are language features, and an application declares its own (`type Price = decimal`).
- Codes use the E07xx/W07xx range (RFC-009).

## Examples
```
RECOMMENDATION DOMAIN_TYPE_RECOMMENDED  payment.calculate_total
parameter `amount` is float; consider a domain type such as `type Price = decimal`
```

## Alternatives considered
- Mandatory limits on every metric: predictable, but invites trivial function splitting.
- No limits: leaves quality to external linters.

## Agent impact
Agents get a ranked, structured list of improvements without being blocked by gameable rules.

## Security and performance
Metric computation is linear in the source. No security impact.

## Acceptance criteria
Conformance cases per rule and level; an experiment compares code-quality measures with and without the advisory limits.

## Unresolved
- Initial thresholds.
- Whether a project may raise warnings to errors.
- Detection list for the domain-type recommendation.

> Note (RFC-035): see RFC-035 D9 for the class function order the formatter applies.
