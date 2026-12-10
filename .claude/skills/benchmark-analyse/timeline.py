#!/usr/bin/env python3
"""Per-turn timeline of one subagent transcript: tool call, context size (cache read) and big results.
usage: timeline.py <agent-transcript.jsonl>   (find it: find ~/.claude/projects -name "agent-<id>*.jsonl")"""
import json, sys
for i, line in enumerate(open(sys.argv[1])):
    d = json.loads(line)
    m = d.get("message", {})
    c = m.get("content")
    if not isinstance(c, list):
        continue
    for b in c:
        if b.get("type") == "tool_use":
            inp = b["input"]
            s = (inp.get("command") or inp.get("file_path") or str(inp)).replace("\n", " ")
            print(f"{i:4} {b['name']:<10} ctx={m.get('usage', {}).get('cache_read_input_tokens')} {s[:120]}")
        elif b.get("type") == "tool_result":
            n = len(json.dumps(b.get("content")))
            if n > 8000:
                print(f"{i:4}   big result: {n} bytes")
