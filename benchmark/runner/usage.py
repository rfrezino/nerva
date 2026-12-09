#!/usr/bin/env python3
"""usage: usage.py <transcript.jsonl> [--after ISO] -> JSON of tokens, turns, tool calls, check/test cycles and wall time, read from a Claude Code transcript."""
import json, re, sys
from datetime import datetime
CYCLE = re.compile(r"\b(go (test|vet|build)|pytest|python3? -m (pytest|unittest)|nerva (check|test|run|build))\b")
def ts(s): return datetime.fromisoformat(s.replace("Z", "+00:00"))
def read(path, after=None):
    msgs, stamps, tools, cycles = {}, [], 0, 0
    for line in open(path):
        try: d = json.loads(line)
        except ValueError: continue
        if after and d.get("timestamp") and ts(d["timestamp"]) <= ts(after): continue
        if d.get("timestamp"): stamps.append(ts(d["timestamp"]))
        m = d.get("message") or {}
        if d.get("type") == "assistant" and m.get("usage"):
            msgs[m.get("id") or d.get("uuid")] = m["usage"]  # streamed duplicates share an id; the last one is complete
            for b in m.get("content") or []:
                if isinstance(b, dict) and b.get("type") == "tool_use":
                    tools += 1
                    if b.get("name") == "Bash" and CYCLE.search((b.get("input") or {}).get("command", "")): cycles += 1
    S = lambda k: sum(u.get(k) or 0 for u in msgs.values())
    return {"inputTokens": S("input_tokens"), "outputTokens": S("output_tokens"), "cacheReadTokens": S("cache_read_input_tokens"),
            "cacheWriteTokens": S("cache_creation_input_tokens"), "turns": len(msgs), "toolCalls": tools, "checkTestCycles": cycles,
            "durationMs": int((max(stamps) - min(stamps)).total_seconds() * 1000) if stamps else 0}
if __name__ == "__main__":
    a = sys.argv[1:]; print(json.dumps(read(a[0], a[a.index("--after") + 1] if "--after" in a else None)))
