#!/usr/bin/env python3
"""Where does an agent struggle with Nerva? Reads opencode transcripts and prints the diagnostics it hit, with an example each.
usage: friction.py [run-id ...]   (default: every nerva run in results/quality; phases build, change, refactor)
Only real `nerva` output counts (the `nerva docs` text lists every code, so those commands are skipped)."""
import collections, glob, json, os, re, sys

Q = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "results", "quality")
DIAG = re.compile(r"\[([EW]\d{4})\]: ([^\n]{0,120})\n(?:\s*\d+ \| ([^\n]*))?")


def main():
    ids = sys.argv[1:] or sorted({os.path.basename(f).split(".")[0] for f in glob.glob(os.path.join(Q, "nerva-*.build.jsonl"))})
    seen = collections.defaultdict(lambda: [0, set(), "", ""])
    cmds = writes = ncheck = failed = 0
    streaks = []  # file writes in a row before the next `nerva check`
    for rid in ids:
        for f in sorted(glob.glob(os.path.join(Q, rid + ".*.jsonl"))):
            run = 0
            for line in open(f):
                try: d = json.loads(line)
                except ValueError: continue
                if d.get("type") != "tool_use": continue
                p = d["part"]; st = p.get("state", {}); inp = st.get("input") or {}
                if p.get("tool") in ("write", "edit"): writes += 1; run += 1
                if p.get("tool") != "shell": continue
                cmd = str(inp.get("command", "")); out = str(st.get("output", ""))
                if "nerva docs" in cmd or not re.search(r"\bnerva (check|test|run|build)\b", cmd): continue
                cmds += 1
                if re.search(r"\bnerva check\b", cmd) and run: streaks.append(run); run = 0
                hits = DIAG.findall(out)
                ncheck += 1; failed += bool(hits)
                for code, msg, src in hits:
                    s = seen[code]; s[0] += 1; s[1].add(rid); s[2] = s[2] or msg; s[3] = s[3] or src.strip()
    print(f"{len(ids)} run(s): {writes} file writes/edits, {cmds} nerva commands, {failed} of them returned diagnostics")
    if streaks:
        print(f"writes in a row before the next `nerva check`: longest {max(streaks)}, typical {sorted(streaks)[len(streaks) // 2]} ({len(streaks)} checks after writing)")
    print()
    print("| code | times | runs | first message | the code that caused it |\n|---|---|---|---|---|")
    for code, (n, runs, msg, src) in sorted(seen.items(), key=lambda kv: -kv[1][0])[:15]:
        print(f"| {code} | {n} | {len(runs)} | {msg[:80]} | `{src[:70]}` |")


if __name__ == "__main__":
    main()
