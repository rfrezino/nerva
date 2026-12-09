# How to run the benchmark from a Claude session

Use when `claude -p` (the automatic runner) is not allowed to run Bash. You act as the **orchestrator**: one fresh subagent per lane and phase,
timing and tokens read from its transcript. Never read `acceptance/`, and never show it to a subagent.

Start the session from `benchmark/` (ideally `claude --setting-sources project --disable-slash-commands`, so personal instructions do not leak in).
Set `ROOT=<repo>/benchmark`, a model (the same for every lane; say which), and `RUNS=3`.

## For each lane in `go`, `python`, `nerva`, and each run `n` in 1..RUNS
Lanes are independent: run the three lanes in parallel, the runs of one lane one after another.

1. `mkdir -p $ROOT/work/<lane>-<n>`
2. **Build phase.** Launch one subagent (Agent tool, general-purpose, the chosen model) with exactly this prompt:
   > Work only inside `$ROOT/work/<lane>-<n>`. Read `$ROOT/spec/PROJECT.md` and do what it says. `<LANE NOTE>` Also create an executable `./run.sh` in that
   > directory that starts the server (building first if needed) on the port in $PORT and keeps running in the foreground.
   > Never open `$ROOT/acceptance`. Say "done" when finished.

   `<LANE NOTE>`: go: `Use Go (standard library only). Run: export ASDF_GOLANG_VERSION=1.27.3 before any go command.` ·
   python: `Use Python 3 (standard library only).` ·
   nerva: `Use Nerva, a new language. The nerva CLI is installed (run nerva for usage). Its documentation is in <repo>/docs; read GLOSSARY.md and the RFCs you need.`
3. When it returns, note its agent id. Find its transcript: `find ~/.claude/projects -name "agent-<id>*.jsonl"`.
4. Score and record: `python3 $ROOT/runner/record.py <lane> <n> build <transcript>`
5. **Change phase.** Launch a second fresh subagent: `Work only inside $ROOT/work/<lane>-<n>. A project already exists there; read it first. Read $ROOT/spec/CHANGE.md and apply it. <LANE NOTE> Keep ./run.sh working. Never open $ROOT/acceptance. Say "done" when finished.`
6. `python3 $ROOT/runner/record.py <lane> <n> change <its transcript>`

If a subagent hits a permission prompt, approve it; do not edit the project yourself. Never fix the agent's code.

## When all runs are done
`$ROOT/runner/summarise.sh` prints the table (pass rate, time, tokens, turns, tool calls, check/test cycles; mean and range). Paste it back with the model name.
Cost: the transcript has no dollar figure. Pass `--cost <usd>` to `record.py` if you take it from `/cost`, otherwise cost shows as `-`.

## Known differences from the automatic runner
- The change phase is a fresh subagent that reads the existing code, not a resumed session.
- Subagents inherit this session's instructions (including the repo CLAUDE.md, which mentions Nerva briefly). Same for every lane.
- Wall time is the transcript's first-to-last timestamp, so it excludes your approval waits only if they happen outside the subagent.
