---
type: Process
title: Agent benchmark
description: Compares Nerva, Go and Python lanes on build, change and refactor phases run by coding-agent subagents.
tags: [benchmark, process]
status: stable
generated: { by: claude-code/sonnet-5-5, at: '2026-12-10T14:49:10Z' }
sources:
  - id: design
    resource: benchmark/DESIGN.md
    title: DESIGN.md
  - id: run
    resource: benchmark/RUN.md
    title: RUN.md
  - id: skill
    resource: .claude/skills/benchmark-analyse/SKILL.md
    title: benchmark-analyse skill
---

# Overview
Lanes: `go`, `python`, `nerva`. Phases: build, change, refactor (go and python have refactor too, with one baseline run). The default is **1 run per lane** (raise to 3 when more confident); at that size results show direction, not a ratio.[^design] The subagent model in the lane prompts is `claude-haiku-5-5` (earlier archived runs used Sonnet 5.5, so they are not comparable). All three lanes share one coverage gate: at least 90% (`go test -cover`, `coverage ... --fail-under=90`, `nerva test --coverage=90`). Results (`benchmark/results`, `benchmark/work`) are gitignored; earlier Nerva runs are kept in `benchmark/archive/`.

Run: `benchmark/prompts/<lane>.md` in an interactive session, then `benchmark/runner/summarise.sh`.[^run] Analyse with the `benchmark-analyse` skill: it compares phases on time, output tokens, cache read, turns and check/test cycles, and traces slow runs with `timeline.py`.[^skill]

Fixes found this way must go in the language, docs or diagnostics and help any program of that kind; never write a feature or docs around the benchmark or its tasks. Ambiguity in `benchmark/spec/*.md` is for the owner to settle.

Findings so far that changed the language: `json_kind`, `State`, an empty-list doc, the reserved-name diagnostic, the R0701 message, W0701 docs and `--coverage`, `MemHttp` and the 204/304 `Content-Type` fix.

[^design]: DESIGN.md
[^run]: RUN.md
[^skill]: benchmark-analyse skill
