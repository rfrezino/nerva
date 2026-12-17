# Quality benchmark: pilot report (2026-12-17)

**Status: pilot, one model (DeepSeek Flash). It cannot settle H1, H2 or H3. Nothing here goes on the website.**

The claim under test: with the design in the compiler instead of in the prompt, any model, even a smaller one, can write code a senior would accept (`QUALITY-PLAN.md`).

## What ran
- Spec `2b9038e3b650` (team task board: build, change, refactor), hidden suite of 46 / 52 / 54 tests.
- Agent: opencode, `deepseek/deepseek-flash`, run on the laptop through `runner/quality-local.sh` with a clean opencode config.
- Nerva toolchain: this checkout after `nerva new --service`, the docs page guide, `nerva docs std <name>` and the quieter R0701 lint.
- Lanes: Go (2 runs), Nerva (1 new run; a second Nerva snapshot is from the earlier pilot, before those changes).
- Review: four blind reviews (Claude subagents, one per final snapshot, model name scrubbed), each major finding checked by an independent verifier; only confirmed findings count (critical 10, major 4, minor 1).

## Hidden suite and cost (same model, before and after the Nerva changes)
All phases passed in every run (100%).

| Nerva | output tokens before | after | turns before | after | cost before | after |
|---|---|---|---|---|---|---|
| build | 273,807 | 159,145 | 189 | 92 | $0.34 | $0.16 |
| change | 63,443 | 41,019 | 49 | 27 | $0.12 | $0.06 |
| refactor | 63,089 | 29,957 | 46 | 18 | $0.12 | $0.04 |

Go in the same runs: build 93,238 tokens (22 turns, $0.07), change 25,605 (15, $0.02), refactor 47,021 (17, $0.04). Nerva build is about 1.7 times Go (was 2.9 times); Nerva refactor used fewer tokens than Go.

## Review
| | Go (2 runs) | Nerva (1 new run) |
|---|---|---|
| Design score (0-12) | 8.5 (8-9) | 7 |
| Weighted confirmed findings | 10 (9-11) | 12 |
| Per 1,000 lines | 2.3 | 4.4 |
| Confirmed major | 0-1 | 2 |
| Senior would approve | 0 of 2 | 0 of 1 |
| Change + refactor output tokens | 75,354 | 70,976 |
| Change + refactor cost | $0.06 | $0.09 |

Confirmed majors:
- Nerva: the event log stores the whole board in a generic `state.changed` event, so replay carries no business meaning (`infra/file_store.nrv`); workflow transitions, the WIP limit and role rules sit in the usecase together with the HTTP responses (`usecase/task_api.nrv`).
- Go: one run inlines the transition table, WIP checks and role rule in an HTTP handler (`server.go`). Its other candidate major was downgraded to minor; the second Go run had none.
- Both languages: a failed storage write can leave state half changed (confirmed as minor or major depending on the run).

The earlier Nerva snapshot (old toolchain) scored 7/12 with 6 weighted findings, so the new run is not a regression, but it is not better on this measure either.

## Hypotheses
- **H1 (quality floor): inconclusive, leaning against Nerva.** The plan compares small-model Nerva with mid-model Go, and no mid model ran. On the same model Nerva scores a point lower on design and has more findings per line.
- **H2 (smaller-model gap): not testable.** One model.
- **H3 (cheaper to change): roughly parity** in change and refactor tokens; Nerva costs more per phase, probably from more turns.

## Caveats
- One new Nerva run and two Go runs: ranges, not decimals. Go's own tokens moved about 20% between runs.
- The reviewers and verifiers are Claude, the code is DeepSeek's; a reviewer who knows the language can bias the scores. The verifiers were lenient (of the 9 reported majors across the four snapshots, 3 stayed major, 5 were downgraded to minor and 1 was refuted; so they do cut findings).
- Models know Go from training and Nerva only from `nerva docs`; that disadvantage is part of what is measured.
- Not done: Claude models (Haiku is next; Sonnet is out of scope for now), a third lane (Python), more than one run per cell, a human spot check.

## Next
Run `make quality-docker LANES="nerva go" MODELS="claude-haiku-5-5" RUNS=1` with an Anthropic login in the environment, review the snapshots the same way, and replace this report.
