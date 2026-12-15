#!/usr/bin/env python3
"""Copy the final snapshot of each quality run to review/blind/<random-id>/, hiding which model wrote it.
usage: anonymise.py [--extra label=path ...] [--no-runs]   (extra: calibration code such as reference=reference/quality)
The id -> run map goes to results/quality/blind-map.json, outside the folders reviewers read. Prints the map."""
import argparse, glob, json, os, re, secrets, shutil, sys

BENCH = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BLIND = os.path.join(BENCH, "review", "blind")
MAP = os.path.join(BENCH, "results", "quality", "blind-map.json")
DROP = shutil.ignore_patterns(".git", ".claude", "CLAUDE.md", "AGENTS.md", "data", "__pycache__", ".venv", "node_modules",
                              "target", "*.log", "snapshot.json", "*.jsonl")
MODEL = re.compile(r"claude[-\w.]*|\b(haiku|sonnet|opus|fable)\b", re.I)


def scrub(root):
    """Drop binaries, and replace model names in text so the reviewer cannot tell which model wrote it."""
    for d, _, files in os.walk(root):
        for f in files:
            p = os.path.join(d, f)
            raw = open(p, "rb").read()
            if b"\0" in raw[:8000] or len(raw) > 1_000_000:
                os.remove(p); continue
            text = raw.decode("utf-8", "replace")
            if MODEL.search(text):
                open(p, "w").write(MODEL.sub("the model", text))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--extra", action="append", default=[], help="label=path, reviewed like a run (calibration)")
    ap.add_argument("--no-runs", action="store_true", help="only the --extra folders (calibration)")
    a = ap.parse_args()
    shutil.rmtree(BLIND, ignore_errors=True); os.makedirs(BLIND)
    sources = {}
    for run in [] if a.no_runs else sorted(glob.glob(os.path.join(BENCH, "runs", "*"))):
        last = next((os.path.join(run, p) for p in ("refactor", "change", "build") if os.path.isdir(os.path.join(run, p))), None)
        if last and any(files for _, _, files in os.walk(last)):
            sources[os.path.basename(run)] = last
        elif last:
            print(f"skipped {os.path.basename(run)}: empty snapshot", file=sys.stderr)
    for item in a.extra:
        label, path = item.split("=", 1)
        sources[label] = os.path.join(BENCH, path) if not os.path.isabs(path) else path
    extra = {i.split("=", 1)[0] for i in a.extra}
    ids = {}
    for run_id, src in sources.items():  # shuffled ids: the order of the map says nothing about the run
        bid = secrets.token_hex(4)
        shutil.copytree(src, os.path.join(BLIND, bid), ignore=DROP)
        scrub(os.path.join(BLIND, bid))
        ids[bid] = {"runId": run_id, "phase": "calibration" if run_id in extra else os.path.basename(src)}
    os.makedirs(os.path.dirname(MAP), exist_ok=True)
    json.dump(ids, open(MAP, "w"), indent=1)
    print(json.dumps(sorted(ids)))


if __name__ == "__main__":
    main()
