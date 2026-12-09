# Benchmark lane: nerva

You are the orchestrator for ONE lane of the benchmark in `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark`. Language: **Nerva**.
Run in an interactive session. Never open `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/acceptance`, never show it to a subagent, and never fix a subagent's code yourself.
Model for the subagents: `claude-sonnet-5-5` (use it for every subagent unless I name another). Runs: 3 (unless I give a number), one after another.

For each run `n` (1, 2, 3):

1. `mkdir -p /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/nerva-<n>`
2. **Build phase.** Launch ONE fresh subagent (Agent tool, general-purpose, the model above) with exactly this prompt:
   > Work only inside `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/nerva-<n>`. Read `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/spec/PROJECT.md` and do what it says. Use Nerva, a new programming language you do not know. The `nerva` CLI is installed. Before writing any code, run `nerva docs` and read it (deeper pages: `nerva docs --list`, then `nerva docs <topic>`); use `nerva check` and `nerva test` as you work. Do not read the repository's docs/ folder. Also create an executable `./run.sh` in that directory that starts the server (building first if needed) on the port in $PORT and keeps running in the foreground. Never open `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/acceptance`. Say "done" when finished.
3. Note its agent id and find the transcript: `find ~/.claude/projects -name "agent-<id>*.jsonl"`.
4. `python3 /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/runner/record.py nerva <n> build <transcript>`
5. **Change phase.** Launch a SECOND fresh subagent with exactly this prompt:
   > Work only inside `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/nerva-<n>`. A project already exists there; read it first. Read `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/spec/CHANGE.md` and apply it. Use Nerva, a new programming language you do not know. The `nerva` CLI is installed. Before writing any code, run `nerva docs` and read it (deeper pages: `nerva docs --list`, then `nerva docs <topic>`); use `nerva check` and `nerva test` as you work. Do not read the repository's docs/ folder. Keep `./run.sh` working. Never open `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/acceptance`. Say "done" when finished.
6. Find its transcript the same way, then `python3 /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/runner/record.py nerva <n> change <transcript>`

If a subagent hits a permission prompt, approve it. When all runs are done, run `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/runner/summarise.sh` and show me the table plus the model name.
(Cost shows as `-` unless I give you a figure from `/cost`; then pass `--cost <usd>` to `record.py`.)
