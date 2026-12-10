# How to run the benchmark from a Claude session

Run this in an **interactive** `claude` session, not `claude -p` (unattended runs are not allowed to run Bash here). You act as the
**orchestrator**: one fresh subagent per lane and phase, with tokens and time read from its transcript afterwards.
Never read `acceptance/`, and never show it to a subagent.

Start from `benchmark/` with `claude`. Pick one:
- **Clean (recommended for fair numbers):** `claude --setting-sources project --disable-slash-commands`. Personal instructions and plugins do not leak into the agents, but you will approve more permission prompts, because your user allow rules are not loaded.
- **Normal `claude`:** fewer prompts, but your personal instructions (for example a "be lazy" mode) shape every agent's tokens. Same for every lane, yet it makes the numbers less general.

Your first message in that session chooses the lanes, runs and model (the lane decides the language, through its lane note below):

```
Follow benchmark/RUN.md.
Lanes: go, python, nerva        # or just: python
Runs per lane: 1                # raise to 3 when more confident
Model for the subagents: claude-sonnet-5-5
```

Then `ROOT=<repo>/benchmark`.

## For each lane in `go`, `python`, `nerva`, and each run `n` in 1..RUNS
Lanes are independent: run the three lanes in parallel, the runs of one lane one after another.

1. `mkdir -p $ROOT/work/<lane>-<n>`
2. **Build phase.** Launch one subagent (Agent tool, general-purpose, the chosen model) with exactly this prompt:
   > Work only inside `$ROOT/work/<lane>-<n>`. Read `$ROOT/spec/PROJECT.md` and do what it says. `<LANE NOTE>` Also create an executable `./run.sh` in that
   > directory that starts the server (building first if needed) on the port in $PORT and keeps running in the foreground.
   > Never open `$ROOT/acceptance`. Say "done" when finished.

   **Nerva lane:** start EVERY Nerva subagent prompt (build, change and refactor) with: `FIRST, before reading anything else or writing any code, run `nerva docs` and read all of its output: it is the language reference for the installed version (deeper pages: `nerva docs --list`, then `nerva docs <topic>`). Then`

   `<LANE NOTE>`: go: `Use Go (standard library only). Run: export ASDF_GOLANG_VERSION=1.27.3 before any go command.` ·
   python: `Use Python 3 (standard library only).` ·
   nerva: `Use Nerva, a new programming language you do not know. The `nerva` CLI is installed; use `nerva check` and `nerva test` as you work. Do not read the repository's docs/ folder.`
3. When it returns, note its agent id. Find its transcript: `find ~/.claude/projects -name "agent-<id>*.jsonl"`.
4. Score and record: `python3 $ROOT/runner/record.py <lane> <n> build <transcript>`
5. **Change phase.** Launch a second fresh subagent: `Work only inside $ROOT/work/<lane>-<n>. A project already exists there; read it first. Read $ROOT/spec/CHANGE.md and apply it. <LANE NOTE> Keep ./run.sh working. Never open $ROOT/acceptance. Say "done" when finished.`
6. `python3 $ROOT/runner/record.py <lane> <n> change <its transcript>`

If a subagent hits a permission prompt, approve it; do not edit the project yourself. Never fix the agent's code.

## Refactor phase (after the change phase)
7. Snapshot: `mkdir -p $ROOT/work/.snapshots && rm -rf $ROOT/work/.snapshots/<lane>-<n> && cp -r $ROOT/work/<lane>-<n> $ROOT/work/.snapshots/<lane>-<n>`
8. Launch a third fresh subagent: `Work only inside $ROOT/work/<lane>-<n>. A project already exists there; read it first. Read $ROOT/spec/REFACTOR.md and do what it says. <LANE NOTE> Keep ./run.sh working. Never open $ROOT/acceptance or $ROOT/work/.snapshots. Say "done" when finished.`
9. `python3 $ROOT/runner/record.py <lane> <n> refactor <its transcript>`. It re-runs the HTTP suite (behaviour unchanged) plus a static check that the old names are gone from code and the new ones exist. Stale mentions of the old names in comments and the README are counted separately and not scored.

The automatic `claude -p` runner (`run-lane.sh`) does not have this phase yet.

## When all runs are done
`$ROOT/runner/summarise.sh` prints the table (pass rate, time, tokens, turns, tool calls, check/test cycles; mean and range). Paste it back with the model name.
Cost: the transcript has no dollar figure. Pass `--cost <usd>` to `record.py` if you take it from `/cost`, otherwise cost shows as `-`.

## Known differences from the automatic runner
- The change phase is a fresh subagent that reads the existing code, not a resumed session.
- Subagents inherit this session's instructions (including the repo CLAUDE.md, which mentions Nerva briefly). Same for every lane.
- Wall time is the transcript's first-to-last timestamp, so it excludes your approval waits only if they happen outside the subagent.
