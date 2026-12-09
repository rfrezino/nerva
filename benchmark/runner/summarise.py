#!/usr/bin/env python3
"""Tabulate results/*.json: per lane and phase, mean (min-max) over real runs."""
import glob, json, os
from statistics import mean
R = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "results")
runs = [json.load(open(f)) for f in sorted(glob.glob(R + "/*.json"))]
runs = [r for r in runs if not r.get("dryRun") and r.get("phases")]
def cell(vals, fmt):
    vals = [v for v in vals if v is not None]
    return "-" if not vals else f"{fmt(mean(vals))} ({fmt(min(vals))}-{fmt(max(vals))})"
print("| lane | phase | runs | pass rate | time (s) | cost ($) | in tok | out tok | cache read | turns | tool calls | check/test cycles | stale comment mentions |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
for lane in ["go", "python", "nerva"]:
    for ph in ["build", "change", "refactor"]:
        ps = [r["phases"][ph] for r in runs if r["lane"] == lane and ph in r["phases"]]
        if not ps: continue
        g = lambda k: [p.get(k) for p in ps]
        rate = [p["acceptance"]["passed"] / p["acceptance"]["total"] if p["acceptance"].get("total") else 0 for p in ps]
        print(f"| {lane} | {ph} | {len(ps)} | {cell(rate, lambda x: f'{x:.0%}')} | {cell([(d or 0)/1000 for d in g('durationMs')], lambda x: f'{x:.0f}')} "
              f"| {cell(g('costUsd'), lambda x: f'{x:.2f}')} | {cell(g('inputTokens'), lambda x: f'{x:,.0f}')} | {cell(g('outputTokens'), lambda x: f'{x:,.0f}')} "
              f"| {cell(g('cacheReadTokens'), lambda x: f'{x:,.0f}')} | {cell(g('turns'), lambda x: f'{x:.0f}')} | {cell(g('toolCalls'), lambda x: f'{x:.0f}')} "
              f"| {cell(g('checkTestCycles'), lambda x: f'{x:.0f}')} | {cell(g('staleComments'), lambda x: f'{x:.0f}') if ph == 'refactor' else '-'} |")
print(f"\n{len(runs)} real runs. Phases are scored by the hidden suite; time, tokens and cost come from the claude CLI.")
