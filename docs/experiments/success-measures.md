# Success measures (design only; not run)

The hypothesis: Nerva makes large applications easier and safer to build with many agents. Each area compares against the baseline arm of `baseline-go-typescript.md`.

| Area | Measure | Hypothesis |
|------|---------|------------|
| Agent consistency | Distinct implementation patterns, formatting differences, architecture violations across N independent runs of one task | Lower variation than baseline |
| Parallel development | Integration conflicts, contract mismatches, compile failures, time resolving dependencies when agents work on separate modules | Contracts and layers reduce coordination cost |
| Test efficiency | Tests selected, affected tests missed, run time, full-suite time, analysis accuracy after controlled changes | Fewer tests with zero missed |
| Code quality | Function size, nesting, complexity, coupling, coverage, violations, maintenance effort | Better or equal to equivalent apps in established languages |
| Runtime and build | Compile time, incremental time, startup, memory, throughput, binary size vs Rust and Go | Competitive after native backends (RFC-014) |
| Agent feedback loop | Time from change to diagnostic to understanding to fix to green tests | Shorter than baseline |

Rules: correctness outranks test reduction (a missed affected test fails the area); tasks fixed before any arm runs; strictest linter config for the baseline. The same data decides whether advisory limits become errors (RFC-023).
