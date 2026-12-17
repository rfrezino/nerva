# Plan: does Nerva let any model, even a small one, write code a senior would accept?

**Status:** steps 1–4 built: spec, reference (with unit tests) and acceptance; `run_lane.py --track quality` and `summarise.py quality`; `review/` (rubric, reviewer and verifier prompts, `anonymise.py`, `score.py`); `quality.js`. Calibration passed. Next: the pilot (step 5). Nothing has been run with agents yet.

**How to run:**
1. Calibrate (Workflow tool, `scriptPath: benchmark/quality.js`, `{mode: "calibrate", secondReview: 2}`): reviews `reference/quality` against `reference/quality-tangled`.
2. Build, in the container: `make quality-docker` from the repository root (`LANES`, `MODELS`, `RUNS` pick the cells; needs `ANTHROPIC_API_KEY`; agents run through opencode with Haiku, never the Claude CLI). Two pilots failed because the laptop's Claude CLI drops `bypassPermissions` and every write was refused (kept in `results/quality/failed-pilot-*`). The runner now also allows the task's tools by rule, stops a run after the first phase with refused tool calls, and marks it `valid: false`.
3. Review (Workflow tool, `{mode: "review", secondReview: 1}`): anonymises the kept `runs/`, then reviews, verifies and scores them.
Builds run with `--permission-mode bypassPermissions`: run them in a container or as a throwaway user.
**Where things live:** this plan and everything it owns sit in `benchmark/`. The spec is `spec/quality/` (`PROJECT.md`, `CHANGE.md`, `REFACTOR.md`), the reference is `reference/quality/` (Python, standard library only, `run.sh`), the hidden suite is `acceptance/quality.py`.
**Depends on:** the existing benchmark (`benchmark/`), its acceptance runner and `runner/run_lane.py`.
**Owns:** `spec/quality/**`, `reference/quality/**`, `acceptance/quality.py`, `review/**`, changes to `runner/*`, a new workflow `quality.js` (all under `benchmark/`).

## The claim under test
"With the design in the compiler instead of in the prompt, any model, even a smaller, cheaper one, can write code a senior would accept." (website, PRODUCT.md)

Turned into something that can fail, written down **before** any run:
- **H1, quality floor.** For each language, count review findings weighted by severity. Nerva built by the small model has a weighted score no worse than Go or Python built by the mid model.
- **H2, smaller model gap.** The gap between the small and the large model is smaller in Nerva than in Go and in Python.
- **H3, cheaper to change.** The change and refactor phases cost fewer tokens in Nerva than in Go/Python for the same model, at the same acceptance pass rate. This is the objective proxy for maintainability: the next agent pays for the last agent's design.
- If H1 and H2 both fail, the claim comes off the website.

## What exists and is reused (from `benchmark/`)
- Three lanes (`go`, `python`, `nerva`), hidden language-neutral HTTP acceptance (`acceptance/run.py`), per-phase metrics from transcripts (`runner/usage.py`), results JSON plus a markdown summary (`runner/summarise.py`).
- `run_lane.py` already runs `claude -p ... --model M` in a temp dir with a budget and a turn cap, and records cost. It has build and change, but no refactor.
- Per-lane prompts with each language's quality gates (`prompts/*.md`: golangci-lint, ruff/ty, `nerva check`, 90% coverage).
- `nerva-loop` workflows: same orchestration style (Workflow tool, schemas), no scoring.

## Gaps to close
1. **No model dimension.** Results are keyed `<lane>-<n>`, so a second model overwrites the first. `record.py` and `summarise.py` don't know the model, and the manual prompts pin haiku.
2. **The code is not kept.** `run_lane.py` discards its temp dir, so there is nothing to review.
3. **No code review.** Only pass/fail, tokens and gates that the harness never re-checks.
4. **The spec is too small.** A six-endpoint in-memory API has no design to get wrong: one file is the right answer in every language.
5. **No refactor phase in `run_lane.py`.**

## Steps

### 1. A spec where design matters (`spec/quality/`)
A **team task board service**, written as a product handoff (what it does and the rules, never how to structure it). It reuses nothing from invoices. Sized so that one file is clearly the wrong answer, and inside what Nerva can do today: HTTP serving, files, clock, env, State and concurrency, but no outbound HTTP client.
- Workspaces and members with roles (owner, member, viewer), and permission rules per action (`Authorization: Bearer <member-token>`).
- Tasks: assignee, priority, due date, and a status workflow with allowed transitions (`todo → doing → done`, `doing → todo`, `done` is final unless reopened by an owner).
- A business rule that crosses entities: a work-in-progress limit per member, configurable per workspace.
- Recurring tasks: completing a daily or weekly task creates the next one from the clock.
- Reminders: `POST /reminders/run` with `{"now": "YYYY-MM-DD"}` queues a notification for every task not done and due by the next day, once per task and due date. `GET /notifications` lists them. Time comes in through the endpoint, so the tests control the clock without hooks.
- Persistence: state survives a restart (files under `$DATA_DIR`).
- Bulk import: `POST /import` takes many tasks, validates each one, reports errors per row, and imports the valid rows.
- An activity log of who changed what, paginated.
- Config from the environment: `PORT`, `DATA_DIR` (the WIP limit is per workspace, default 3, changed with `PATCH`).

Phases, all in the same agent session as today:
- **Build:** the spec above.
- **Change:** archived workspaces become read-only, a `blocked` status with a mandatory reason, the WIP limit now ignores `blocked`, and a user bug report that may or may not be real.
- **Refactor:** move persistence from files to an append-only event log with a snapshot. Behaviour is unchanged, and the business rules must not be touched. This is the change a good design makes cheap and a tangled one makes expensive.

Acceptance (`acceptance/quality.py --phase build|change|refactor --workdir DIR`, prints one JSON line like `run.py`):
- It starts `run.sh` itself with a free `PORT` and a fresh `DATA_DIR`, so it can restart the service.
- 46 tests for build, 52 for change, 54 for refactor, each with several HTTP checks. They cover roles, the order of error checks, the workflow, WIP limits, repeats, reminders, import, activity, and restart. The change adds archive, blocked, and the leap-year bug (weekly from 2028-02-26 must give 2028-03-04). The refactor adds `events.log` with gapless `seq`, and `snapshot.json` plus replay after 60 events.
- The **reference implementation** (`reference/quality/`, kept out of the agents' reach) passes 100% of all three phases. It already contains the change and the refactor, so it is the end state.
- Mutation check: a copy with naive date math and no snapshots passes build, fails `leap_year_weekly` in change, and fails `snapshot_every_50_and_replay` in refactor. So the suite can tell good from bad.

### 2. Runner: models, kept code, refactor
- `run_lane.py`: `--model` already exists. Add the refactor phase. After each phase, copy the work dir to `runs/<run-id>/<phase>/` (gitignored).
- `<run-id>` is `<lane>-<model>-<n>`, and results go to `results/quality/<run-id>.json` with `model`, `effort`, `spec_version` and `toolchain_version` fields.
- `summarise.py`: group by model × lane. Add the review columns from step 3.
- Same flags for every lane within a model: effort, turn cap, budget, timeout. Raise the turn cap and budget for the bigger spec, and record both.
- Isolation: run in temp dirs outside the repo, as `run_lane.py` already does. The acceptance and reference folders are never copied in.

### 3. Review: blind, rubric-based, verified (`review/`)
- **Anonymise:**
  - Copy each final snapshot to `review/<random-id>/`.
  - Strip the model name, lane name, transcripts and anything with "nerva"/"go"/"python" in a path that is not the code itself.
  - The language stays visible (it can't be hidden), so the review is blind to the **model**, not the language. Say so in the report.
- **Rubric** (`review/RUBRIC.md`). Each finding records file:line, category, severity, evidence and the concrete consequence.
  - Categories: correctness against the spec; business rules mixed with I/O; dependency direction and coupling; testability and test quality (do tests pin the business rules, are they deterministic?); error handling; input validation and authorization; duplication; dead code; naming; comments that lie; concurrency.
  - Severity:
    - **critical** (wrong behaviour, data loss, permission bypass): 10
    - **major** (a design flaw that makes a likely change expensive, or a missing test for a business rule): 4
    - **minor**: 1
    - **nit**: 0
  - Plus one verdict: "Would a senior approve this pull request as is? yes/no, and the one reason."
- **Reviewers:**
  - The strongest model reviews every snapshot with the same prompt and the same rubric.
  - A second, independent review (another model, or the same model in a fresh session) runs on a sample, to measure agreement. If the two disagree more than they agree on major and critical findings, fix the rubric before trusting any number.
- **Verify pass:** each critical or major finding goes to an adversarial verifier, which reads the cited code and confirms or rejects it. Only confirmed findings count. This mirrors `/code-review`.
- **Calibration before the full run:** review the reference implementation plus one deliberately tangled version written on purpose. The scores must order them correctly.
- **Score per snapshot:**
  - weighted findings (absolute, and per 1,000 lines)
  - the senior-approval rate
  - acceptance pass rate
  - tokens and cost of the change and refactor phases

### 4. Orchestration (`quality.js`, the Workflow tool)
Phases: `Build → Change → Refactor` (per run-id, in parallel across run-ids) `→ Anonymise → Review → Verify → Summarise`. Use one script with schemas for findings and verdicts, like `nerva-loop.js`. It can be resumed (`resumeFromRunId`), so a failed run doesn't restart the matrix.

### 5. Pilot, then the matrix
- **Pilot:** `nerva` and `go` × small and mid model × 1 run. Goals:
  - check the spec is hard enough that the models differ;
  - check the reviewer agrees with itself;
  - check what one run costs.
  Adjust the spec only here, then freeze it (write `spec_version`).
- **Matrix [decide]:** 3 lanes × Haiku 5.5 × 3 runs = 9 runs, three phases each. Only Haiku for now; Sonnet and Opus are left out until Haiku has a verdict, and H2 (the small-model gap) waits for a second model.
- **Non-Claude models [decide]:** they need a different agent runner, because `claude()` and `usage.py` are tied to the Claude CLI. Leave them for v2.

### 6. Report
- `quality-report.md`:
  - the table of model × lane;
  - the top confirmed findings per lane, with code excerpts;
  - H1–H3 marked held, failed or inconclusive;
  - the caveats.
- Only after this does the website get any number, under the copy rules in CLAUDE.md.

## Fairness and threats (in the report too)
- **Pretraining:** models know Go and Python from training, and Nerva only from `nerva docs`. Nerva starts behind, and this is part of what is being measured.
- **Quality gates:** each lane gets its best-practice gates (linters, coverage), so Go/Python are not handicapped. Nerva's gates are its compiler.
- **Reviewer bias:** the reviewer knows the language. The fixed rubric, evidence-backed findings and the verify pass reduce this but do not remove it. **[decide]** whether to add a human spot check of ~5 snapshots.
- **Few runs:** three per cell shows a large gap or none. Report ranges, not decimals.

## Success criteria
- [x] The reference implementation passes 100% of `quality.py`.
- [ ] The spec is frozen with a version (after the pilot).
- [ ] One command runs a cell (`lane × model × n`) and keeps the snapshots of every phase.
- [x] The calibration review orders reference above tangled, and two reviewers agree (2026-12-15, second run: design score 8 vs 2 of 12, weighted findings 8 vs 23, scorecard totals within 1 point between reviewers; the first run, findings only, gave 10 vs 19 and led to the scorecard).
- [ ] The summary prints model × lane with acceptance, weighted findings, approval rate and change/refactor cost.
- [ ] H1–H3 have a verdict in the report.

## Not doing
- Runtime performance of the produced services.
- Tuning the spec toward Nerva's features after the freeze.
- Hiding the language from reviewers (impossible); only the model is hidden.
