# Quality benchmark: pilot report (2026-12-17)

**Status: pilot. The newest and largest result is the Haiku rerun (3 runs per lane, Go, Python and Nerva), first section below the status. Even so it cannot settle H1, H2 or H3. Nothing here goes on the website.**

The Haiku results are in the section after the DeepSeek ones; the hypotheses section covers both.

The claim under test: with the design in the compiler instead of in the prompt, any model, even a smaller one, can write code a senior would accept (`QUALITY-PLAN.md`).

## Haiku 5.5 rerun: 3 runs per lane, Go, Python and Nerva (current toolchain, with record update RFC-047 and import fixing RFC-048)
Same spec, opencode on the laptop. Hidden suite: every clean run passed 46/46, 52/52 and 53-54/54. Each lane's final snapshot was blind-reviewed; the four reported majors were each sent to a verifier.

| | Go | Python | Nerva |
|---|---|---|---|
| Build output tokens (min-max) | 108k-136k (+1 failed run) | 93k-99k | 170k-189k |
| Build cost | $0.24-0.43 | $0.18-0.32 | $1.09-1.32 |
| Change + refactor output tokens | 117.7k (84k-175k) | 71.9k (64k-79k) | 101.5k (73k-132k) |
| Change + refactor cost | $0.63 (0.50-0.71) | $0.58 (0.40-0.82) | $0.98 (0.90-1.09) |
| Design score (0-12) | 10.3 (10-11) | 10.0 (9-11) | 9.7 (9-10) |
| Weighted confirmed findings (per 1,000 lines) | 4 (1.3) | 6 (2.3) | 6 (2.9) |
| Confirmed major or critical | 0 | 0 | 0 |
| Reviewer would approve | 3/3 | 3/3 | 2/3 |

- Go #3 is not a clean run: its build phase errored after 272 output tokens, and the change phase then rebuilt the service from scratch (125k tokens). It inflates Go's change tokens; Go's build mean in the hidden-suite table (67%) comes from the same run.
- All four reported majors (three in Nerva #3, one in Python #2) were downgraded to minor, and one of the Nerva ones was refuted outright. The only Nerva run the reviewer would not approve rests on those findings (event replay through the router, snapshot failure after a durable append, a torn last log line). After verification no lane has a major.
- All three Nerva runs use record update, and none of the reviews raised the hand-rebuilt record finding that the first pilot did. RFC-047 did what it was for.
- Against the first pilot, Nerva moved little: build 189k to a mean of 179k tokens, change + refactor $1.08 to $0.98. The toolchain changes since then are not what drives the cost.

What stands out:
- **Quality is level across the three languages on Haiku.** Design 9.7 / 10.0 / 10.3 with ranges that overlap; no confirmed major anywhere. Nerva's findings per 1,000 lines are about twice Go's (2.9 against 1.3), all minor, mostly storage error paths and repeated plumbing.
- **Nerva's cost is the open problem, mostly in the build.** It takes 1.8 to 2 times the output tokens of Go and Python and costs 4 to 5 times as much; it needs about 70 turns where Go and Python need 15 to 34. Change + refactor is closer: about 1.6 times Go's cost and 1.7 times Python's, with output tokens in the same range.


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

## Haiku 5.5, first pilot (1 run per lane, before record update and the import fixer)
All phases passed the hidden suite (46/46, 52/52, 54/54) in both lanes.

| | Go | Nerva |
|---|---|---|
| Build output tokens (turns, cost) | 123,562 (18, $0.29) | 189,291 (54, $1.12) |
| Change | 34,478 (20, $0.28) | 37,463 (32, $0.65) |
| Refactor | 49,585 (20, $0.38) | 86,840 (33, $0.43) |
| Change + refactor tokens / cost | 84,063 / $0.67 | 124,303 / $1.08 |
| Design score (0-12) | 10 | 10 |
| Weighted confirmed findings (per 1,000 lines) | 2 (0.6) | 4 (1.8) |
| Confirmed major | 0 | 0 |
| Senior would approve | yes | yes |

The one major the reviewer raised on Nerva (eight 10-argument positional `Store` rebuilds in `usecase/board.nrv`; the language has no record-update syntax) was downgraded to minor by the verifier: repeated plumbing, not a duplicated business rule.

What stands out:
- **Haiku's code is better than DeepSeek's, in both languages**: both snapshots would be approved, where none of the DeepSeek ones were. The model moved the review result more than the language did.
- **On Haiku, Nerva is level with Go on design and a little behind on findings**, and about 1.5 times Go on change + refactor tokens and cost. Nerva's refactor phase, which was cheaper than Go on DeepSeek, is about 1.75 times Go on Haiku.
- A language gap worth chasing: record updates. Haiku's Nerva code rebuilds a 10-field record by hand in eight places. That is a language feature (a `with`-style update), not an agent mistake.

## Hypotheses (all runs)
- **H1 (quality floor): holds on Haiku.** Small-model Nerva matches small-model Go and Python on design and has no confirmed major. The plan compares against Go on a mid model, which has not run, so the formal test stays open.
- **H2 (smaller-model gap): not testable.** Only one Claude model ran (Haiku is the focus for now).
- **H3 (cheaper to change): fails on Haiku.** Nerva's change + refactor costs about 1.6 times Go's and 1.7 times Python's. Output tokens are not the cause; turns and cached context are, and the build phase is the largest gap.

## Caveats
- Three runs per cell (two for Go's clean build): ranges, not decimals. The reviewers and verifiers are Claude Sonnet 5.5 (the only use of Sonnet in this track; the agents that write the code are Haiku) and know the languages differently; the verifiers cut most findings (of 4 reported majors in this rerun, 0 stayed major).
- One review per snapshot and only the final snapshot (after the refactor) is reviewed.
- Models know Go and Python from training and Nerva only from `nerva docs`; that disadvantage is part of what is measured.
- Not done: Sonnet (out of scope for now), a human spot check. The cells ran through opencode on the laptop, not in the container.

## Next
- Find out why a Nerva build takes about 70 turns and 180k output tokens (the transcripts; the check-and-fix loop and the import friction are the candidates).
- Keep this report's DeepSeek and first-pilot sections for history; do not quote them next to the rerun without the toolchain difference.
