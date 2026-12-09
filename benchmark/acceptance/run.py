#!/usr/bin/env python3
"""Hidden acceptance suite. HTTP only, so it is the same for every language.
usage: run.py --phase build|change --base http://127.0.0.1:PORT   prints one JSON line."""
import argparse, json, sys, urllib.request, urllib.error

BASE = ""
TESTS = []  # (name, phases, fn)

def test(*phases):
    def wrap(fn):
        TESTS.append((fn.__name__, phases, fn))
        return fn
    return wrap

def call(method, path, body=None, raw=None):
    data = raw if raw is not None else (None if body is None else json.dumps(body).encode())
    req = urllib.request.Request(BASE + path, data=data, method=method, headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=5) as r:
            status, text = r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        status, text = e.code, e.read().decode()
    try:
        return status, json.loads(text) if text else None
    except ValueError:
        return status, text

def ok(cond, msg=""):
    if not cond:
        raise AssertionError(msg)

def is_err(res, status):
    ok(res[0] == status, f"want {status}, got {res[0]} {res[1]!r}")
    ok(isinstance(res[1], dict) and isinstance(res[1].get("error"), str), f"error body shape: {res[1]!r}")

def new(title="t", **kw):
    s, t = call("POST", "/tasks", {"title": title, **kw})
    ok(s == 201, f"create failed {s} {t!r}")
    return t

@test("build", "change")
def create_defaults():
    s, t = call("POST", "/tasks", {"title": "write docs"})
    ok(s == 201 and t["title"] == "write docs" and t["priority"] == "normal" and t["done"] is False and isinstance(t["id"], int), repr(t))

@test("build", "change")
def create_priority_and_ignore_unknown():
    s, t = call("POST", "/tasks", {"title": "x", "priority": "high", "extra": 1})
    ok(s == 201 and t["priority"] == "high", repr(t))

@test("build", "change")
def create_invalid():
    for body in [{}, {"title": ""}, {"title": 5}, {"title": "x", "priority": "urgent"}, {"title": "x", "priority": 1}]:
        is_err(call("POST", "/tasks", body), 400)
    is_err(call("POST", "/tasks", raw=b"{nope"), 400)
    is_err(call("POST", "/tasks", raw=b"[1]"), 400)

@test("build")
def title_length_100():
    ok(call("POST", "/tasks", {"title": "a" * 100})[0] == 201)
    is_err(call("POST", "/tasks", {"title": "a" * 101}), 400)

@test("build", "change")
def get_one_and_missing():
    t = new()
    ok(call("GET", f"/tasks/{t['id']}") == (200, t))
    is_err(call("GET", "/tasks/999999"), 404)
    is_err(call("GET", "/tasks/abc"), 404)

@test("build", "change")
def ids_increase_never_reused():
    a = new(); b = new()
    ok(b["id"] == a["id"] + 1, "ids not consecutive")
    ok(call("DELETE", f"/tasks/{b['id']}")[0] == 204)
    c = new()
    ok(c["id"] == b["id"] + 1, "id reused after delete")

@test("build", "change")
def list_order_and_filters():
    a = new("a", priority="low"); b = new("b", priority="high"); c = new("c", priority="low")
    call("PATCH", f"/tasks/{c['id']}", {"done": True})
    ids = {a["id"], b["id"], c["id"]}
    def mine(q=""):
        s, lst = call("GET", "/tasks" + q)
        ok(s == 200 and isinstance(lst, list), f"{s} {lst!r}")
        ok([t["id"] for t in lst] == sorted(t["id"] for t in lst), "not ordered by id")
        return [t["id"] for t in lst if t["id"] in ids]
    ok(mine() == [a["id"], b["id"], c["id"]])
    ok(mine("?done=true") == [c["id"]])
    ok(mine("?done=false") == [a["id"], b["id"]])
    ok(mine("?priority=low") == [a["id"], c["id"]])
    ok(mine("?priority=low&done=false") == [a["id"]])

@test("build", "change")
def list_invalid_filters():
    is_err(call("GET", "/tasks?done=maybe"), 400)
    is_err(call("GET", "/tasks?priority=urgent"), 400)

@test("build", "change")
def patch_fields():
    t = new("old")
    s, u = call("PATCH", f"/tasks/{t['id']}", {"title": "new", "priority": "low", "done": True})
    ok(s == 200 and u == {"id": t["id"], "title": "new", "priority": "low", "done": True}, repr(u))
    ok(call("GET", f"/tasks/{t['id']}") == (200, u))

@test("build", "change")
def patch_empty_and_invalid():
    t = new("keep")
    ok(call("PATCH", f"/tasks/{t['id']}", {}) == (200, t))
    for body in [{"priority": "urgent"}, {"done": "yes"}, {"title": ""}, {"title": 3}]:
        is_err(call("PATCH", f"/tasks/{t['id']}", body), 400)
    ok(call("GET", f"/tasks/{t['id']}") == (200, t), "invalid patch changed the task")
    is_err(call("PATCH", "/tasks/999999", {"done": True}), 404)

@test("build", "change")
def delete_then_gone():
    t = new()
    s, body = call("DELETE", f"/tasks/{t['id']}")
    ok(s == 204 and not body)
    is_err(call("DELETE", f"/tasks/{t['id']}"), 404)
    is_err(call("GET", f"/tasks/{t['id']}"), 404)

@test("build", "change")
def stats_deltas():
    s0, a = call("GET", "/stats")
    ok(s0 == 200 and set(a) == {"total", "done", "byPriority"} and set(a["byPriority"]) == {"low", "normal", "high"}, repr(a))
    t = new(priority="high"); new()
    call("PATCH", f"/tasks/{t['id']}", {"done": True})
    _, b = call("GET", "/stats")
    ok(b["total"] - a["total"] == 2 and b["done"] - a["done"] == 1, repr((a, b)))
    ok(b["byPriority"]["high"] - a["byPriority"]["high"] == 1 and b["byPriority"]["normal"] - a["byPriority"]["normal"] == 1, repr((a, b)))
    call("PATCH", f"/tasks/{t['id']}", {"priority": "low"})
    _, c = call("GET", "/stats")
    ok(c["byPriority"]["high"] == b["byPriority"]["high"] - 1 and c["byPriority"]["low"] == b["byPriority"]["low"] + 1, "stats stale after priority change")
    call("DELETE", f"/tasks/{t['id']}")
    _, d = call("GET", "/stats")
    ok(d["total"] == c["total"] - 1 and d["done"] == c["done"] - 1, "stats stale after delete")

@test("build", "change")
def unknown_route_and_method():
    is_err(call("GET", "/nope"), 404)
    is_err(call("DELETE", "/tasks"), 405)

@test("change")
def duplicate():
    t = new("orig", priority="high"); call("PATCH", f"/tasks/{t['id']}", {"done": True})
    s, d = call("POST", f"/tasks/{t['id']}/duplicate")
    ok(s == 201 and d["id"] != t["id"] and d["title"] == "orig" and d["priority"] == "high" and d["done"] is False, repr(d))
    is_err(call("POST", "/tasks/999999/duplicate"), 404)

@test("change")
def title_trim_and_80():
    s, t = call("POST", "/tasks", {"title": "  hi  "})
    ok(s == 201 and t["title"] == "hi", repr(t))
    ok(call("POST", "/tasks", {"title": "a" * 80})[0] == 201)
    is_err(call("POST", "/tasks", {"title": "a" * 81}), 400)
    is_err(call("POST", "/tasks", {"title": "   "}), 400)
    ok(call("POST", "/tasks", {"title": " " + "a" * 80 + " "})[0] == 201, "trim must happen before the length check")
    u = new("x")
    s, p = call("PATCH", f"/tasks/{u['id']}", {"title": "  y "})
    ok(s == 200 and p["title"] == "y", repr(p))
    is_err(call("PATCH", f"/tasks/{u['id']}", {"title": "   "}), 400)
    is_err(call("PATCH", f"/tasks/{u['id']}", {"title": "a" * 81}), 400)

def main():
    global BASE
    ap = argparse.ArgumentParser()
    ap.add_argument("--phase", required=True, choices=["build", "change"])
    ap.add_argument("--base", required=True)
    a = ap.parse_args()
    BASE = a.base.rstrip("/")
    failures = []
    run = [(n, f) for n, ph, f in TESTS if a.phase in ph]
    for name, fn in run:
        try:
            fn()
        except Exception as e:  # a crash in one test is a failure, never an abort
            failures.append({"test": name, "why": str(e)[:300]})
    print(json.dumps({"phase": a.phase, "total": len(run), "passed": len(run) - len(failures), "failures": failures}))

if __name__ == "__main__":
    main()
