# Benchmark: is Nerva better for agents than Go and Python?

## Intent
Decide whether Nerva is actually better for coding agents. "Better" is split into measurable parts:
1. Builds a working program from a spec (correctness, cost, time).
2. Changes and fixes its own code safely (the part Nerva's tooling claims to help: `check`, `explain`, test ids, `private`).

## Goals
- Same spec, same hidden acceptance tests, three lanes: Go, Python, Nerva.
- Per run: wall time, tokens (input, output, cache read/write), cost, turns, tool calls, hidden-test pass rate, number of check/test cycles the agent ran.
- Repeatable: one command runs a lane; results land as JSON; one command summarises them.

## Non-goals
- Statistical proof. Runs per lane default to 1 (raise to 3 when more confident); even 3 shows a big gap or none, nothing finer.
- Judging runtime performance of the produced programs.
- Comparing models. One model, fixed, for every lane.

## Anti-goals (would make the result worthless)
- Spec or tests tuned to favour Nerva's features. The spec is frozen before any run.
- Agents seeing the hidden tests or each other's code.
- Different effort or model settings per lane.

## Approaches considered
- A. One project, one phase: measures only cold start, where Nerva is weakest. Rejected.
- **B. One project, two phases (chosen):** phase 1 builds from the spec; phase 2 applies a change request plus a seeded bug on the agent's own finished code. Separates "learning the language" from "working with it".
- C. Suite of small tasks: more coverage, much more work. Later, if B is inconclusive.

## Design
**Project:** a small HTTP JSON API with an in-memory store, about six endpoints with input validation (shape of `examples/items_api`). Exact spec: `spec/PROJECT.md` (written next, frozen before runs).

**Phases**
1. *Build.* Agent gets `spec/PROJECT.md`, an empty lane directory, and the lane's toolchain. Done when it says so or hits the turn/time cap.
2. *Change.* Same agent session continues with `spec/CHANGE.md`: one new endpoint, one changed validation rule, and one user bug report. The report is identical for every lane and may not be real in a given agent's code, so the agent has to reproduce it before fixing (a false claim must be reported, not "fixed").

**Scoring:** a hidden acceptance suite, language-neutral (HTTP requests against the running server, run by the harness). Scored after each phase: pass rate per phase.

3. *Refactor* (interactive flow only). Same project, `spec/REFACTOR.md`: the agent reports the current names of its task-holding type and its title-validation function in `refactor.json`, then renames them to `TaskRepository` and `check_title`. Scored by the same HTTP suite (behaviour unchanged) plus a static check (old names gone from code, new names present; comments ignored). Stale mentions of the old names in comments and the README are reported as a separate number, not scored. Tests how cheaply each lane can do a rename: grep and edit for Go and Python, and for Nerva whatever `nerva docs` tells the agent (`nerva rename`).

**Lanes**
- Go and Python: standard toolchain, no extra docs.
- Nerva: the `nerva` CLI plus read access to the repo's `docs/`. Stated variable, recorded in each result.

**Runner:** a script per run using `claude -p --output-format json` in a fresh empty directory, fixed model, same turn cap. It stores the raw JSON (duration, usage, cost), then runs the hidden suite and writes one result file. A summary script tabulates lanes x phases x metrics.

**Layout**
```
benchmark/
  DESIGN.md
  spec/        PROJECT.md, CHANGE.md
  acceptance/  hidden HTTP suite, never shown to agents
  runner/      run-lane script, summarise script
  results/     one JSON per run
```

## Constraints
- Agents never see `acceptance/`; each runs in its own temp directory outside this repo.
- Nerva lane needs the CLI on PATH (`~/.cargo/bin/nerva`, installed).
- Cost per run is real money: cap turns and time; 3 lanes x runs (default 1) x 2 phases.

## Left to the builder (my calls, correct me)
- Exact endpoints and validation rules.
- Model choice, turn and time caps (proposal: one fixed model, 60 turns, 30 min per phase).
- Acceptance suite written in Python (it only talks HTTP, so it is lane-neutral).

## Open risk
The Nerva agent has to learn an unfamiliar language, so phase 1 will probably favour Go and Python. That is a finding, not a flaw, but read phase 2 separately.
