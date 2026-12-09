#!/usr/bin/env python3
"""usage: record.py <lane> <run> <build|change|refactor> <transcript.jsonl> [--cost USD]
Scores benchmark/work/<lane>-<run> with the hidden suite, reads tokens/time from the transcript, and merges both into
results/<lane>-<run>.json (the file summarise.py reads). Prints the phase record."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("ASDF_GOLANG_VERSION", "1.27.3")
import run_lane, usage
lane, run, phase, transcript = sys.argv[1:5]
cost = float(sys.argv[sys.argv.index("--cost") + 1]) if "--cost" in sys.argv else None
rec = usage.read(transcript); rec.update(costUsd=cost, isError=False, timedOut=False)
work = os.path.join(run_lane.BENCH, "work", f"{lane}-{run}")
if phase == "refactor":  # behaviour must be unchanged (the change-phase HTTP suite) and the names must be renamed (static check)
    import subprocess
    http = run_lane.score("change", work)
    snap = os.path.join(run_lane.BENCH, "work", ".snapshots", f"{lane}-{run}")
    st = json.loads(subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "refactor_check.py"), lane, work, snap], capture_output=True, text=True).stdout)
    rec["acceptance"] = {"total": http.get("total", 0) + st["total"], "passed": http.get("passed", 0) + st["passed"], "failures": http.get("failures", []) + st["failures"], "error": http.get("error", "")}
    rec["staleComments"] = st.get("staleComments")
else:
    rec["acceptance"] = run_lane.score(phase, work)
path = os.path.join(run_lane.BENCH, "results", f"{lane}-{run}.json"); os.makedirs(os.path.dirname(path), exist_ok=True)
res = json.load(open(path)) if os.path.exists(path) else {"lane": lane, "run": int(run), "dryRun": False, "ok": True, "phases": {}}
res["phases"][phase] = rec; json.dump(res, open(path, "w"), indent=1)
print(json.dumps(rec))
