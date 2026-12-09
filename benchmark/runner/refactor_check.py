#!/usr/bin/env python3
"""usage: refactor_check.py <lane> <workdir> <snapshot_dir> -> JSON {total, passed, failures}.
Static check of the refactor phase. Names come from the agent's refactor.json; the snapshot (copied before the phase) must contain them
as whole words, the project must no longer contain them in code (comments are ignored), and the new names must be present."""
import json, os, re, sys
EXT = {"go": ".go", "python": ".py", "nerva": ".nrv"}
NEW = {"go": ("TaskRepository", "checkTitle"), "python": ("TaskRepository", "check_title"), "nerva": ("TaskRepository", "check_title")}

def strip_comments(lane, text):
    if lane == "python":
        return re.sub(r"#[^\n]*", "", text)
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S) if lane == "go" else text
    return re.sub(r"//[^\n]*", "", text)

def code(lane, root):
    out = []
    for d, dirs, files in os.walk(root):
        dirs[:] = [x for x in dirs if x not in (".git", "vendor", "node_modules", "__pycache__", ".nerva")]
        out += [strip_comments(lane, open(os.path.join(d, f), errors="replace").read()) for f in files if f.endswith(EXT[lane])]
    return "\n".join(out)

def comments(lane, root):
    pat = r"#[^\n]*" if lane == "python" else r"//[^\n]*|/\*.*?\*/"
    out = []
    for d, dirs, files in os.walk(root):
        dirs[:] = [x for x in dirs if x not in (".git", "vendor", "node_modules", "__pycache__", ".nerva")]
        for f in files:
            t = open(os.path.join(d, f), errors="replace").read()
            if f.endswith(EXT[lane]): out += re.findall(pat, t, flags=re.S)
            elif f.lower() == "readme.md": out.append(t)
    return "\n".join(out)

def has(word, text):
    return re.search(rf"(?<![A-Za-z0-9_]){re.escape(word)}(?![A-Za-z0-9_])", text) is not None

lane, work, snap = sys.argv[1:4]
fails = []
try:
    names = json.load(open(os.path.join(work, "refactor.json")))
    old = [names["type"], names["function"]]
except Exception as e:
    print(json.dumps({"total": 3, "passed": 0, "failures": [{"test": "refactor_json", "why": f"refactor.json missing or invalid: {e}"}]})); sys.exit(0)
now, before = code(lane, work), code(lane, snap)
if not all(has(o, before) for o in old): fails.append({"test": "old_names_existed", "why": f"refactor.json names {old} not found in the code before the phase"})
stale = [o for o in old if o not in NEW[lane] and has(o, now)]
if stale: fails.append({"test": "old_names_gone", "why": f"still in code: {stale}"})
missing = [n for n in NEW[lane] if not has(n, now)]
if missing: fails.append({"test": "new_names_present", "why": f"missing: {missing}"})
text = comments(lane, work)
stale_comments = sum(len(re.findall(rf"(?<![A-Za-z0-9_]){re.escape(o)}(?![A-Za-z0-9_])", text)) for o in old if o not in NEW[lane])
print(json.dumps({"total": 3, "passed": 3 - len(fails), "failures": fails, "staleComments": stale_comments}))
