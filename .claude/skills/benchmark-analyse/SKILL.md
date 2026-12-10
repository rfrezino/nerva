---
name: benchmark-analyse
description: Analyse the Nerva benchmark results (benchmark/results, summarise.sh) against go and python, find why Nerva costs more, and propose language, docs and prompt improvements. Use after a benchmark run, or when asked why a Nerva phase is slow, token-heavy or failed a check.
---

# Analyse the Nerva benchmark

Goal: explain where Nerva loses against the other lanes and propose fixes in the language, never in the benchmark. Report facts first, label every inference.

## 1. Collect

- `benchmark/runner/summarise.sh` for the table. Compare each Nerva phase with go and python on time, output tokens, cache read, turns and check/test cycles. Only build and change exist for go and python; refactor has no baseline.
- Cache read is the sum of the context size over all turns, so it tracks turns times context. Cost is `-` unless the user gives a `/cost` figure.
- Read `benchmark/results/nerva-<n>.json` for failures (`acceptance.failures`, `staleComments`). Compare with `benchmark/archive/*` when an earlier run exists.
- Default is 1 run per cell (raised later), so it is direction only, not a ratio. Say so. A single failed check (for example `old_names_gone`) is usually the subagent's pick among ambiguous names, not a regression.

## 2. Find the cause per run

For the slowest or failing runs, run `python3 .claude/skills/benchmark-analyse/timeline.py <transcript>` (transcript: `find ~/.claude/projects -name "agent-<id>*.jsonl"`). Never read the raw transcript; it overflows the context. Look for:

- **Docs pulls:** many `nerva docs <topic>` calls before the first code. The fix is in the docs or `nerva docs all`, not the prompt.
- **Probing:** scratch programs testing a builtin. Each one marks a behaviour the docs do not state.
- **Workarounds:** helper files the agent writes only to get around a missing builtin or behaviour (a scanner, a temp-file store). Count their lines and turns. Read the final report of each subagent for "cannot", "no way", "runtime adds", "not checked".
- **Rename or fix loops:** repeated `sed`/`perl` or check cycles on the same error. Usually a diagnostic or docs gap.
- **Sandbox denials:** a denied command means the agent skipped a live check. Note it; it weakens the evidence.

## 3. Classify and rank

For each finding give: evidence (turns, tokens, files), who pays (every agent on any task, or only this spec), and the smallest fix. Rank by tokens saved times how general the cause is. Known gaps so far: `json_get` erased types (fixed by `json_kind`), no mutable state (state in a temp file), runtime adds `Content-Type` on 204, no percent-decoding of query values, ambiguous "title validator" in REFACTOR.md.

## 4. Propose, within the repo rules

- Fixes go in the language, docs or diagnostics, and must help any program of that kind. Never write a feature or docs around the benchmark or its tasks (CLAUDE.md). If a fix only helps this spec, say so and recommend against it.
- A builtin or behaviour change updates `docs/agent/*.md` in the same change, keeps the size limits in `language/crates/nerva-cli/tests/docs.rs`, and is checked with `nerva run` and a built binary.
- Prefer, in order: a docs line, a diagnostic that names the fix, a builtin, a language change.
- Ambiguity in `benchmark/spec/*.md` is the user's to settle: report it, do not edit the spec.

## 5. Re-run protocol (only when asked)

1. Archive: move `benchmark/results/nerva-*.json` and `benchmark/work/nerva-*` into `benchmark/archive/<label>/`, and delete `benchmark/work/.snapshots/nerva-*`.
2. Reinstall the CLI so subagents get the change: `cargo install --path language/crates/nerva-cli --force --locked` (`--locked` is needed; without it dependencies need a newer rustc).
3. Run `benchmark/prompts/nerva.md` unchanged, then compare against the archived run.

## Output

A short report: table with deltas against the previous run and against go and python; the top three causes with evidence; proposed fixes ranked, each with what it saves and the files it touches; and what you did not check. Do not commit; this project is not shipping yet.
