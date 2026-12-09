#!/usr/bin/env python3
"""usage: record.py <lane> <run> <build|change> <transcript.jsonl> [--cost USD]
Scores benchmark/work/<lane>-<run> with the hidden suite, reads tokens/time from the transcript, and merges both into
results/<lane>-<run>.json (the file summarise.py reads). Prints the phase record."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("ASDF_GOLANG_VERSION", "1.27.3")
import run_lane, usage
lane, run, phase, transcript = sys.argv[1:5]
cost = float(sys.argv[sys.argv.index("--cost") + 1]) if "--cost" in sys.argv else None
rec = usage.read(transcript); rec.update(costUsd=cost, isError=False, timedOut=False)
rec["acceptance"] = run_lane.score(phase, os.path.join(run_lane.BENCH, "work", f"{lane}-{run}"))
path = os.path.join(run_lane.BENCH, "results", f"{lane}-{run}.json"); os.makedirs(os.path.dirname(path), exist_ok=True)
res = json.load(open(path)) if os.path.exists(path) else {"lane": lane, "run": int(run), "dryRun": False, "ok": True, "phases": {}}
res["phases"][phase] = rec; json.dump(res, open(path, "w"), indent=1)
print(json.dumps(rec))
