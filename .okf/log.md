# Update Log

## 2026-12-21
* **Update**: native build by transpiling to Rust (`--transpile`) and enum variants carrying values (RFC-036 D3) - see [execution modes](architecture/execution-modes.md) and [enums](decisions/fieldless-enums.md).

## 2026-12-11
* **Update**: test files use the `.nrvt` suffix, `.nrv` under `tests/` is E0713 - see [decision](decisions/tests-use-the-nrvt-suffix.md).
* **Update**: end state, transitional forms removed: a text server handler is E0613 (W0714 removed), `application Name {` is a parse error (W0712 removed), old layer folders are E0614 (W0713 removed, every project migrated), host purity is transitive through E0301, descriptions print by value, RFC-036 to RFC-039 Accepted (RFC-036 phase 3 dropped) - see [decision](decisions/domain-merged-into-usecase.md).
* **Update**: W0711 (plain class with needs or fields in `usecase/`, `infra/`, `host/`), RFC-038 F1 to F4 decided - see [decision](decisions/plain-class-w0711.md).
* **Update**: RFC-039 (server handler function references) - see [decision](decisions/server-handler-references.md).
* **Update**: E0519 (a package exports a `usecase` or `host`) and E0612 (several `main`, no `start`; the built binary no longer picks by hash order) - see [diagnostics](diagnostics/lint-and-recommendations.md).
* **Update**: a `host` may need `Env` and `Args` (E0606 relaxed for hosts) and a composition has one `start` (E0611) - see [decision](decisions/host-keyword.md).
* **Update**: nerva review built (RFC-037 D6 phases 4 and 5) - see [decision](decisions/review-command.md).
* **Update**: RFC-038 phase 6 (`host` keyword, `start <Host>`, E0514 to E0517 for hosts) - see [decision](decisions/host-keyword.md).
* **Update**: RFC-038 phase 3 (`infra` keyword, E0505, E0506, E0516) - see [decision](decisions/infra-keyword.md).
* **Update**: RFC-038 phase 2 (placement in `nerva check`, `nerva format` removed) - see [placement](tools/placement-in-check.md).
* **Update**: RFC-038 phase 1 (`usecase` keyword, E0510 to E0515, E0518, W0713) - see [decision](decisions/usecase-keyword.md).

## 2026-12-10
* **Creation**: Scaffolded the Nerva bundle with `okf_init.py` — see [getting started](getting-started.md).
* **Update**: RFC-035 phase 1 (canonical class function order, `protected`) - see [decision](decisions/class-function-order-and-protected.md).
* **Update**: RFC-035 phase 2 (fields, instances, assignment) - see [decision](decisions/class-fields-and-instances.md).
* **Update**: RFC-035 phase 3 (extends, override, dispatch) - see [decision](decisions/class-inheritance.md).
* **Update**: RFC-036 phases 1 and 2 (fieldless enums, rosedb `CodecError`) - see [decision](decisions/fieldless-enums.md).
* **Update**: RFC-038 phases 4 and 5 (`composition`, `domain` merged into `usecase/`) - see [composition](decisions/composition-keyword.md) and [domain merge](decisions/domain-merged-into-usecase.md).
