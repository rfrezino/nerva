# Benchmark lane: python

You are the orchestrator for ONE lane of the benchmark in `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark`. Language: **Python**.
Run in an interactive session. Never open `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/acceptance`, never show it to a subagent, and never fix a subagent's code yourself.
Model for the subagents: `claude-sonnet-5-5` (use it for every subagent unless I name another). Runs: 1 (unless I give a number), one after another.

For each run `n` (1):

1. `mkdir -p /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/python-<n>`
2. **Build phase.** Launch ONE fresh subagent (Agent tool, general-purpose, the model above) with exactly this prompt:
   > Work only inside `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/python-<n>`. Read `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/spec/PROJECT.md` and do what it says. Use Python 3 (standard library only). Also create an executable `./run.sh` in that directory that starts the server (building first if needed) on the port in $PORT and keeps running in the foreground. Never open `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/acceptance`. Quality gates, all must pass before you say done: `ruff check .`, `ruff format --check .` and `uvx ty check` report nothing, and test coverage is at least 90% (measure with `uvx coverage run -m unittest discover` then `uvx coverage report --fail-under=90`; tests live in the project and run with `python3 -m unittest`). Say "done" when finished.
3. Note its agent id and find the transcript: `find ~/.claude/projects -name "agent-<id>*.jsonl"`.
4. `python3 /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/runner/record.py python <n> build <transcript>`
5. **Change phase.** Launch a SECOND fresh subagent with exactly this prompt:
   > Work only inside `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/python-<n>`. A project already exists there; read it first. Read `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/spec/CHANGE.md` and apply it. Use Python 3 (standard library only). Keep `./run.sh` working. Never open `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/acceptance`. Quality gates, all must pass before you say done: `ruff check .`, `ruff format --check .` and `uvx ty check` report nothing, and test coverage is at least 90% (measure with `uvx coverage run -m unittest discover` then `uvx coverage report --fail-under=90`; tests live in the project and run with `python3 -m unittest`). Say "done" when finished.
6. Find its transcript the same way, then `python3 /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/runner/record.py python <n> change <transcript>`

7. **Snapshot** the project before the refactor: `mkdir -p /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/.snapshots && rm -rf /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/.snapshots/python-<n> && cp -r /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/python-<n> /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/.snapshots/python-<n>`
8. **Refactor phase.** Launch a THIRD fresh subagent with exactly this prompt:
   > Work only inside `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/python-<n>`. A project already exists there; read it first. Read `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/spec/REFACTOR.md` and do what it says. Use Python 3 (standard library only). Keep `./run.sh` working. Never open `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/acceptance` or `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/work/.snapshots`. Quality gates, all must pass before you say done: `ruff check .`, `ruff format --check .` and `uvx ty check` report nothing, and test coverage is at least 90% (measure with `uvx coverage run -m unittest discover` then `uvx coverage report --fail-under=90`; tests live in the project and run with `python3 -m unittest`). Say "done" when finished.
9. Find its transcript the same way, then `python3 /Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/runner/record.py python <n> refactor <transcript>` (it re-runs the HTTP suite to prove behaviour is unchanged, and checks the renames).

If a subagent hits a permission prompt, approve it. When all runs are done, run `/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark/runner/summarise.sh` and show me the table plus the model name.
(Cost shows as `-` unless I give you a figure from `/cost`; then pass `--cost <usd>` to `record.py`.)
