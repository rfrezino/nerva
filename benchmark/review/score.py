#!/usr/bin/env python3
"""Score the blind reviews: weighted confirmed findings, approval and cost per model x lane.
usage: score.py [reviews.json]   (default results/quality/reviews.json: [{id, lines, approve, reason, findings: [
  {file, line, category, severity, evidence, consequence, confirmed, verifiedSeverity}]}])
Only confirmed findings count, at the verifier's severity. Prints markdown; calibration labels get their own rows."""
import json, os, sys
from statistics import mean

BENCH = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
Q = os.path.join(BENCH, "results", "quality")
WEIGHT = {"critical": 10, "major": 4, "minor": 1, "nit": 0}


def weighted(review):
    return sum(WEIGHT.get(f.get("verifiedSeverity") or f["severity"], 0) for f in review["findings"] if f.get("confirmed"))


def count(review, sev):
    return sum(1 for f in review["findings"] if f.get("confirmed") and (f.get("verifiedSeverity") or f["severity"]) == sev)


def rng(vals, fmt):
    vals = [v for v in vals if v is not None]
    return "-" if not vals else f"{fmt(mean(vals))} ({fmt(min(vals))}-{fmt(max(vals))})"


def main():
    reviews = json.load(open(sys.argv[1] if len(sys.argv) > 1 else os.path.join(Q, "reviews.json")))
    blind = json.load(open(os.path.join(Q, "blind-map.json")))
    rows = {}
    for r in reviews:
        run_id = blind[r["id"]]["runId"]
        res_path = os.path.join(Q, run_id + ".json")
        res = json.load(open(res_path)) if os.path.exists(res_path) else {}
        key = (res.get("model", "calibration"), res.get("lane", run_id))
        ph = res.get("phases", {})
        later = [ph[p].get("outputTokens") for p in ("change", "refactor") if p in ph]
        rows.setdefault(key, []).append({
            "w": weighted(r), "kloc": weighted(r) * 1000 / r["lines"] if r.get("lines") else None,
            "card": sum(d["score"] for d in r["scorecard"].values()) if r.get("scorecard") else None,
            "crit": count(r, "critical"), "major": count(r, "major"), "approve": 1 if r.get("approve") else 0,
            "pass": res.get("refactorPassRate"), "laterOut": sum(later) if later else None,
            "laterCost": sum((ph[p].get("costUsd") or 0) for p in ("change", "refactor") if p in ph) if ph else None})
    print("| model | lane | runs | design score (0-12) | weighted findings | per 1k lines | critical | major | senior approves | final pass rate | change+refactor out tok | change+refactor cost ($) |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|")
    for (model, lane), xs in sorted(rows.items()):
        g = lambda k: [x[k] for x in xs]
        print(f"| {model} | {lane} | {len(xs)} | {rng(g('card'), lambda v: f'{v:.1f}')} | {rng(g('w'), lambda v: f'{v:.0f}')} | {rng(g('kloc'), lambda v: f'{v:.1f}')} "
              f"| {rng(g('crit'), lambda v: f'{v:.1f}')} | {rng(g('major'), lambda v: f'{v:.1f}')} | {sum(g('approve'))}/{len(xs)} "
              f"| {rng(g('pass'), lambda v: f'{v:.0%}')} | {rng(g('laterOut'), lambda v: f'{v:,.0f}')} | {rng(g('laterCost'), lambda v: f'{v:.2f}')} |")
    print("\nDesign score: the scorecard (separation, tests, duplication, errors; 0-3 each). Only findings confirmed by the verifier count, at its severity (critical 10, major 4, minor 1). Mean (min-max) over runs.")


if __name__ == "__main__":
    main()
