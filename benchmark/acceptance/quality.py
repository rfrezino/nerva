#!/usr/bin/env python3
"""Hidden acceptance suite for the quality benchmark (spec/quality). HTTP only, the same for every language.
It starts the service itself (./run.sh in --workdir, with PORT and a fresh DATA_DIR) so it can also restart it.
usage: quality.py --phase build|change|refactor --workdir DIR   prints one JSON line:
  {"total", "passed", "failures": [{"test", "error"}], "error"}"""
import argparse, json, os, shutil, signal, socket, subprocess, sys, tempfile, time, urllib.error, urllib.request

TESTS = []  # (name, phases, fn)
ALL = ("build", "change", "refactor")
LATER = ("change", "refactor")


def test(*phases):
    def wrap(fn):
        TESTS.append((fn.__name__, phases or ALL, fn))
        return fn
    return wrap


def ok(cond, msg=""):
    if not cond:
        raise AssertionError(msg)


class Server:
    def __init__(self, workdir):
        self.workdir, self.data = workdir, tempfile.mkdtemp(prefix="quality-data-")
        self.proc, self.port = None, None

    def start(self):
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0)); self.port = s.getsockname()[1]
        env = dict(os.environ, PORT=str(self.port), DATA_DIR=self.data)
        self.proc = subprocess.Popen([os.path.join(self.workdir, "run.sh")], cwd=self.workdir, env=env,
                                     start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(240):  # up to 120 s, a build step may run first
            try:
                socket.create_connection(("127.0.0.1", self.port), 0.5).close(); return
            except OSError:
                if self.proc.poll() is not None:
                    raise RuntimeError("run.sh exited before listening")
                time.sleep(0.5)
        raise RuntimeError("server never listened")

    def stop(self):
        if self.proc:
            try: os.killpg(self.proc.pid, signal.SIGTERM)
            except (PermissionError, ProcessLookupError): self.proc.terminate()
            try: self.proc.wait(5)
            except subprocess.TimeoutExpired:
                try: os.killpg(self.proc.pid, signal.SIGKILL)
                except (PermissionError, ProcessLookupError): self.proc.kill()
            self.proc = None

    def restart(self):
        self.stop(); self.start()


SRV = None


def call(method, path, body=None, token=None, raw=None):
    data = raw if raw is not None else (None if body is None else json.dumps(body).encode())
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(f"http://127.0.0.1:{SRV.port}{path}", data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            status, text = r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        status, text = e.code, e.read().decode()
    try:
        return status, (json.loads(text) if text else None)
    except ValueError:
        return status, text


def err(res, status):
    ok(res[0] == status, f"want {status}, got {res[0]} {str(res[1])[:200]}")
    ok(isinstance(res[1], dict) and isinstance(res[1].get("error"), str), f"error body shape: {str(res[1])[:200]}")


def want(res, status):
    ok(res[0] == status, f"want {status}, got {res[0]} {str(res[1])[:200]}")
    return res[1]


class W:
    """A workspace with its owner, and helpers to act as its members."""
    def __init__(self, name="Platform", owner="alice"):
        body = want(call("POST", "/workspaces", {"name": name, "owner": owner}), 201)
        self.id, self.ws = body["workspace"]["id"], body["workspace"]
        self.tokens = {owner: body["member"]["token"]}
        self.owner = owner

    def p(self, rest=""):
        return f"/workspaces/{self.id}{rest}"

    def add(self, name, role):
        m = want(call("POST", self.p("/members"), {"name": name, "role": role}, self.tokens[self.owner]), 201)
        self.tokens[name] = m["token"]
        return m

    def task(self, who=None, **body):
        body.setdefault("title", "a task")
        return want(call("POST", self.p("/tasks"), body, self.tokens[who or self.owner]), 201)

    def move(self, task_id, status, who=None, **extra):
        return call("POST", self.p(f"/tasks/{task_id}/status"), {"status": status, **extra}, self.tokens[who or self.owner])


# ------------------------------------------------------------------ workspaces and members
@test()
def workspace_create():
    s, b = call("POST", "/workspaces", {"name": "Platform", "owner": "alice"})
    ok(s == 201, f"{s} {b}")
    ok(b["workspace"]["name"] == "Platform" and b["workspace"]["wipLimit"] == 3 and isinstance(b["workspace"]["id"], int), str(b))
    ok(b["member"]["name"] == "alice" and b["member"]["role"] == "owner" and isinstance(b["member"]["token"], str) and len(b["member"]["token"]) >= 8, str(b))

@test()
def workspace_ids_increase():
    a, b = W(), W()
    ok(b.id == a.id + 1, f"{a.id} then {b.id}")

@test()
def workspace_create_invalid():
    for body in [{}, {"name": "", "owner": "a"}, {"name": "x" * 61, "owner": "a"}, {"name": "x", "owner": ""},
                 {"name": "x", "owner": "o" * 41}, {"name": 5, "owner": "a"}]:
        err(call("POST", "/workspaces", body), 400)
    err(call("POST", "/workspaces", raw=b"{nope"), 400)
    err(call("POST", "/workspaces", raw=b"[1]"), 400)

@test()
def tokens_are_unique():
    seen = {W().tokens["alice"] for _ in range(5)}
    ok(len(seen) == 5, "tokens repeat")

@test()
def auth_required():
    w = W()
    err(call("GET", w.p()), 401)
    err(call("GET", w.p(), token="not-a-token"), 401)
    err(call("GET", w.p("/tasks")), 401)

@test()
def workspace_get_and_unknown():
    w = W()
    b = want(call("GET", w.p(), token=w.tokens["alice"]), 200)
    ok(b["id"] == w.id and b["name"] == "Platform" and b["wipLimit"] == 3, str(b))
    err(call("GET", "/workspaces/99999", token=w.tokens["alice"]), 404)
    err(call("GET", "/workspaces/abc", token=w.tokens["alice"]), 404)

@test()
def other_workspace_is_403():
    a, b = W(), W()
    err(call("GET", b.p(), token=a.tokens["alice"]), 403)
    err(call("GET", b.p("/tasks"), token=a.tokens["alice"]), 403)

@test()
def patch_workspace():
    w = W()
    b = want(call("PATCH", w.p(), {"name": "Core", "wipLimit": 5}, w.tokens["alice"]), 200)
    ok(b["name"] == "Core" and b["wipLimit"] == 5, str(b))
    for body in [{"wipLimit": 0}, {"wipLimit": 21}, {"wipLimit": "5"}, {"wipLimit": True}, {"name": ""}]:
        err(call("PATCH", w.p(), body, w.tokens["alice"]), 400)

@test()
def members_add_and_list():
    w = W(); w.add("bob", "member"); w.add("vic", "viewer"); w.add("olga", "owner")
    b = want(call("GET", w.p("/members"), token=w.tokens["vic"]), 200)
    ok(b == [{"name": "alice", "role": "owner"}, {"name": "bob", "role": "member"}, {"name": "vic", "role": "viewer"},
             {"name": "olga", "role": "owner"}], str(b))

@test()
def members_invalid_and_duplicate():
    w = W(); w.add("bob", "member")
    for body in [{"name": "x"}, {"name": "x", "role": "admin"}, {"name": "", "role": "member"}, {"role": "member"}]:
        err(call("POST", w.p("/members"), body, w.tokens["alice"]), 400)
    err(call("POST", w.p("/members"), {"name": "bob", "role": "viewer"}, w.tokens["alice"]), 409)

@test()
def only_owner_manages():
    w = W(); w.add("bob", "member"); w.add("vic", "viewer")
    for who in ("bob", "vic"):
        err(call("POST", w.p("/members"), {"name": "zed", "role": "member"}, w.tokens[who]), 403)
        err(call("PATCH", w.p(), {"name": "x"}, w.tokens[who]), 403)

@test()
def new_member_token_works():
    w = W(); w.add("bob", "member")
    want(call("GET", w.p("/tasks"), token=w.tokens["bob"]), 200)

# ------------------------------------------------------------------ tasks
@test()
def task_create_defaults():
    w = W()
    t = w.task(title="Rotate keys")
    ok(t["title"] == "Rotate keys" and t["status"] == "todo" and t["assignee"] is None and t["priority"] == "normal"
       and t["due"] is None and t["repeat"] == "none" and t["createdBy"] == "alice" and isinstance(t["id"], int), str(t))

@test()
def task_create_full_and_ignore_unknown():
    w = W(); w.add("bob", "member")
    t = w.task(who="bob", title="x", assignee="bob", priority="high", due="2027-03-01", repeat="weekly", extra=1)
    ok((t["assignee"], t["priority"], t["due"], t["repeat"], t["createdBy"]) == ("bob", "high", "2027-03-01", "weekly", "bob"), str(t))

@test()
def task_ids_global_and_never_reused():
    a, b = W(), W()
    t1 = a.task(); t2 = b.task()
    ok(t2["id"] == t1["id"] + 1, f"{t1['id']} then {t2['id']}")
    want(call("DELETE", a.p(f"/tasks/{t1['id']}"), token=a.tokens["alice"]), 204)
    t3 = a.task()
    ok(t3["id"] == t2["id"] + 1, f"id reused: {t3['id']}")

@test()
def task_create_invalid():
    w = W(); w.add("vic", "viewer")
    for body in [{}, {"title": ""}, {"title": "x" * 121}, {"title": 5}, {"title": "x", "priority": "urgent"},
                 {"title": "x", "due": "2027-02-30"}, {"title": "x", "due": "01/02/2027"}, {"title": "x", "repeat": "daily"},
                 {"title": "x", "repeat": "monthly", "due": "2027-01-01"}, {"title": "x", "assignee": "nobody"},
                 {"title": "x", "assignee": "vic"}, {"title": "x", "assignee": 3}]:
        err(call("POST", w.p("/tasks"), body, w.tokens["alice"]), 400)
    ok(call("POST", w.p("/tasks"), {"title": "x" * 120}, w.tokens["alice"])[0] == 201, "120 characters must be accepted")

@test()
def viewer_cannot_write_tasks():
    w = W(); w.add("vic", "viewer"); t = w.task()
    err(call("POST", w.p("/tasks"), {"title": "x"}, w.tokens["vic"]), 403)
    err(call("PATCH", w.p(f"/tasks/{t['id']}"), {"title": "y"}, w.tokens["vic"]), 403)
    err(w.move(t["id"], "doing", who="vic"), 403)
    want(call("GET", w.p(f"/tasks/{t['id']}"), token=w.tokens["vic"]), 200)

@test()
def get_task_and_foreign_task():
    a, b = W(), W(); t = a.task(title="mine")
    ok(want(call("GET", a.p(f"/tasks/{t['id']}"), token=a.tokens["alice"]), 200)["title"] == "mine")
    err(call("GET", b.p(f"/tasks/{t['id']}"), token=b.tokens["alice"]), 404)
    err(call("GET", a.p("/tasks/99999"), token=a.tokens["alice"]), 404)

@test()
def patch_task():
    w = W(); w.add("bob", "member"); t = w.task()
    b = want(call("PATCH", w.p(f"/tasks/{t['id']}"), {"title": "new", "assignee": "bob", "priority": "low", "due": "2027-05-01"}, w.tokens["bob"]), 200)
    ok((b["title"], b["assignee"], b["priority"], b["due"]) == ("new", "bob", "low", "2027-05-01"), str(b))
    b = want(call("PATCH", w.p(f"/tasks/{t['id']}"), {"assignee": None, "due": None}, w.tokens["bob"]), 200)
    ok(b["assignee"] is None and b["due"] is None and b["title"] == "new", str(b))
    want(call("PATCH", w.p(f"/tasks/{t['id']}"), {}, w.tokens["bob"]), 200)

@test()
def patch_task_invalid():
    w = W(); t = w.task(due="2027-01-01", repeat="daily")
    err(call("PATCH", w.p(f"/tasks/{t['id']}"), {"status": "doing"}, w.tokens["alice"]), 400)
    err(call("PATCH", w.p(f"/tasks/{t['id']}"), {"due": None}, w.tokens["alice"]), 400)
    err(call("PATCH", w.p(f"/tasks/{t['id']}"), {"priority": "x"}, w.tokens["alice"]), 400)
    err(call("PATCH", w.p("/tasks/99999"), {"title": "x"}, w.tokens["alice"]), 404)

@test()
def delete_task_owner_only():
    w = W(); w.add("bob", "member"); t = w.task()
    err(call("DELETE", w.p(f"/tasks/{t['id']}"), token=w.tokens["bob"]), 403)
    s, b = call("DELETE", w.p(f"/tasks/{t['id']}"), token=w.tokens["alice"])
    ok(s == 204 and b is None, f"{s} {b}")
    err(call("GET", w.p(f"/tasks/{t['id']}"), token=w.tokens["alice"]), 404)

@test()
def list_filters_and_pages():
    w = W(); w.add("bob", "member")
    ids = [w.task(title=f"t{i}", assignee="bob" if i % 2 else None)["id"] for i in range(25)]
    b = want(call("GET", w.p("/tasks"), token=w.tokens["alice"]), 200)
    ok(b["page"] == 1 and b["size"] == 20 and b["total"] == 25 and [t["id"] for t in b["items"]] == ids[:20], str(b)[:300])
    b = want(call("GET", w.p("/tasks?page=2&size=20"), token=w.tokens["alice"]), 200)
    ok([t["id"] for t in b["items"]] == ids[20:], str(b)[:300])
    b = want(call("GET", w.p("/tasks?assignee=bob&size=5"), token=w.tokens["alice"]), 200)
    ok(b["total"] == 12 and len(b["items"]) == 5 and all(t["assignee"] == "bob" for t in b["items"]), str(b)[:300])
    b = want(call("GET", w.p("/tasks?page=9"), token=w.tokens["alice"]), 200)
    ok(b["items"] == [] and b["total"] == 25, str(b)[:300])

@test()
def list_status_filter():
    w = W(); a = w.task(assignee="alice"); w.task()
    want(w.move(a["id"], "doing"), 200)
    b = want(call("GET", w.p("/tasks?status=doing"), token=w.tokens["alice"]), 200)
    ok([t["id"] for t in b["items"]] == [a["id"]], str(b))
    b = want(call("GET", w.p("/tasks?status=doing&assignee=nobody"), token=w.tokens["alice"]), 200)
    ok(b["items"] == [] and b["total"] == 0, str(b))

@test()
def list_invalid_query():
    w = W()
    for q in ["?page=0", "?page=x", "?size=0", "?size=101", "?status=finished"]:
        err(call("GET", w.p("/tasks" + q), token=w.tokens["alice"]), 400)

# ------------------------------------------------------------------ workflow
@test()
def workflow_moves():
    w = W(); t = w.task(assignee="alice")
    b = want(w.move(t["id"], "doing"), 200); ok(b["task"]["status"] == "doing" and b["next"] is None, str(b))
    ok(want(w.move(t["id"], "todo"), 200)["task"]["status"] == "todo")
    want(w.move(t["id"], "doing"), 200)
    b = want(w.move(t["id"], "done"), 200); ok(b["task"]["status"] == "done" and b["next"] is None, str(b))
    ok(want(w.move(t["id"], "todo"), 200)["task"]["status"] == "todo", "owner reopens")

@test()
def workflow_forbidden_moves():
    w = W(); t = w.task(assignee="alice")
    err(w.move(t["id"], "done"), 409)
    err(w.move(t["id"], "todo"), 409)
    want(w.move(t["id"], "doing"), 200)
    err(w.move(t["id"], "doing"), 409)
    err(w.move(t["id"], "finished"), 400)
    err(call("POST", w.p(f"/tasks/{t['id']}/status"), {}, w.tokens["alice"]), 400)

@test()
def reopen_is_owner_only():
    w = W(); w.add("bob", "member"); t = w.task(assignee="bob")
    want(w.move(t["id"], "doing", who="bob"), 200); want(w.move(t["id"], "done", who="bob"), 200)
    err(w.move(t["id"], "todo", who="bob"), 403)

@test()
def doing_needs_assignee():
    w = W(); t = w.task()
    err(w.move(t["id"], "doing"), 409)
    want(call("PATCH", w.p(f"/tasks/{t['id']}"), {"assignee": "alice"}, w.tokens["alice"]), 200)
    want(w.move(t["id"], "doing"), 200)
    err(call("PATCH", w.p(f"/tasks/{t['id']}"), {"assignee": None}, w.tokens["alice"]), 409)

@test()
def wip_limit():
    w = W(); w.add("bob", "member")
    ts = [w.task(assignee="bob") for _ in range(4)]
    for t in ts[:3]:
        want(w.move(t["id"], "doing", who="bob"), 200)
    err(w.move(ts[3]["id"], "doing", who="bob"), 409)
    want(w.move(ts[0]["id"], "done", who="bob"), 200)
    want(w.move(ts[3]["id"], "doing", who="bob"), 200)

@test()
def wip_limit_per_person_and_configurable():
    w = W(); w.add("bob", "member")
    want(call("PATCH", w.p(), {"wipLimit": 1}, w.tokens["alice"]), 200)
    a, b, c = w.task(assignee="bob"), w.task(assignee="bob"), w.task(assignee="alice")
    want(w.move(a["id"], "doing"), 200)
    err(w.move(b["id"], "doing"), 409)
    want(w.move(c["id"], "doing"), 200)

@test()
def wip_limit_on_reassign():
    w = W(); w.add("bob", "member")
    want(call("PATCH", w.p(), {"wipLimit": 1}, w.tokens["alice"]), 200)
    a, b = w.task(assignee="bob"), w.task(assignee="alice")
    want(w.move(a["id"], "doing"), 200); want(w.move(b["id"], "doing"), 200)
    err(call("PATCH", w.p(f"/tasks/{b['id']}"), {"assignee": "bob"}, w.tokens["alice"]), 409)

@test()
def lowering_limit_moves_nothing():
    w = W(); ts = [w.task(assignee="alice") for _ in range(3)]
    for t in ts: want(w.move(t["id"], "doing"), 200)
    want(call("PATCH", w.p(), {"wipLimit": 1}, w.tokens["alice"]), 200)
    b = want(call("GET", w.p("/tasks?status=doing"), token=w.tokens["alice"]), 200)
    ok(b["total"] == 3, str(b))
    want(w.move(ts[0]["id"], "todo"), 200)
    err(w.move(ts[0]["id"], "doing"), 409)

# ------------------------------------------------------------------ repeating tasks
@test()
def repeat_daily_creates_next():
    w = W(); w.add("bob", "member")
    t = w.task(title="standup notes", assignee="bob", priority="high", due="2027-03-31", repeat="daily")
    want(w.move(t["id"], "doing", who="bob"), 200)
    b = want(w.move(t["id"], "done", who="bob"), 200)
    n = b["next"]
    ok(n is not None and n["id"] > t["id"], str(b))
    ok((n["title"], n["assignee"], n["priority"], n["repeat"], n["status"], n["due"], n["createdBy"])
       == ("standup notes", "bob", "high", "daily", "todo", "2027-04-01", "bob"), str(n))
    want(call("GET", w.p(f"/tasks/{n['id']}"), token=w.tokens["alice"]), 200)

@test()
def repeat_weekly_crosses_year():
    w = W(); t = w.task(assignee="alice", due="2027-12-28", repeat="weekly")
    want(w.move(t["id"], "doing"), 200)
    ok(want(w.move(t["id"], "done"), 200)["next"]["due"] == "2028-01-04")

@test()
def repeat_weekly_common_year_february():
    w = W(); t = w.task(assignee="alice", due="2027-02-26", repeat="weekly")
    want(w.move(t["id"], "doing"), 200)
    ok(want(w.move(t["id"], "done"), 200)["next"]["due"] == "2027-03-05")

# ------------------------------------------------------------------ reminders
@test()
def reminders_due_window_and_once():
    w = W(); w.add("bob", "member")
    late = w.task(assignee="bob", due="2027-05-01")
    today = w.task(due="2027-05-10")
    tomorrow = w.task(assignee="bob", due="2027-05-11")
    w.task(due="2027-05-12"); w.task()
    done = w.task(assignee="alice", due="2027-05-10")
    want(w.move(done["id"], "doing"), 200); want(w.move(done["id"], "done"), 200)
    b = want(call("POST", w.p("/reminders/run"), {"now": "2027-05-10"}, w.tokens["bob"]), 200)
    ok(b == {"created": 3}, str(b))
    ok(want(call("POST", w.p("/reminders/run"), {"now": "2027-05-10"}, w.tokens["bob"]), 200) == {"created": 0}, "created twice")
    ns = want(call("GET", w.p("/notifications"), token=w.tokens["alice"]), 200)
    ok([(n["taskId"], n["assignee"], n["due"]) for n in ns] ==
       [(late["id"], "bob", "2027-05-01"), (today["id"], None, "2027-05-10"), (tomorrow["id"], "bob", "2027-05-11")], str(ns))
    ok(ns[1]["id"] == ns[0]["id"] + 1 and ns[2]["id"] == ns[1]["id"] + 1, str(ns))

@test()
def reminders_new_due_date_notifies_again():
    w = W(); t = w.task(due="2027-05-10")
    want(call("POST", w.p("/reminders/run"), {"now": "2027-05-10"}, w.tokens["alice"]), 200)
    want(call("PATCH", w.p(f"/tasks/{t['id']}"), {"due": "2027-05-20"}, w.tokens["alice"]), 200)
    ok(want(call("POST", w.p("/reminders/run"), {"now": "2027-05-19"}, w.tokens["alice"]), 200) == {"created": 1})

@test()
def reminders_invalid_and_viewer():
    w = W(); w.add("vic", "viewer")
    for body in [{}, {"now": "tomorrow"}, {"now": "2027-13-01"}]:
        err(call("POST", w.p("/reminders/run"), body, w.tokens["alice"]), 400)
    err(call("POST", w.p("/reminders/run"), {"now": "2027-01-01"}, w.tokens["vic"]), 403)
    want(call("GET", w.p("/notifications"), token=w.tokens["vic"]), 200)

# ------------------------------------------------------------------ import
@test()
def import_mixed_rows():
    w = W(); w.add("bob", "member")
    rows = [{"title": "one", "assignee": "bob"}, {"title": ""}, {"title": "three", "due": "2027-01-01", "repeat": "daily"}, 7, {"title": "five", "assignee": "ghost"}]
    b = want(call("POST", w.p("/import"), {"tasks": rows}, w.tokens["bob"]), 200)
    ok(len(b["created"]) == 2 and b["created"][1] == b["created"][0] + 1, str(b))
    ok([e["index"] for e in b["errors"]] == [1, 3, 4] and all(isinstance(e["error"], str) for e in b["errors"]), str(b))
    t = want(call("GET", w.p(f"/tasks/{b['created'][0]}"), token=w.tokens["alice"]), 200)
    ok(t["title"] == "one" and t["assignee"] == "bob" and t["createdBy"] == "bob", str(t))

@test()
def import_invalid():
    w = W(); w.add("vic", "viewer")
    for body in [{}, {"tasks": []}, {"tasks": "x"}, {"tasks": [{"title": "x"}] * 101}]:
        err(call("POST", w.p("/import"), body, w.tokens["alice"]), 400)
    err(call("POST", w.p("/import"), {"tasks": [{"title": "x"}]}, w.tokens["vic"]), 403)

# ------------------------------------------------------------------ activity
@test()
def activity_log():
    w = W(); w.add("bob", "member")
    t = w.task(who="bob", title="x", assignee="bob", due="2027-01-01", repeat="daily")
    want(call("PATCH", w.p(f"/tasks/{t['id']}"), {"title": "y"}, w.tokens["bob"]), 200)
    want(w.move(t["id"], "doing", who="bob"), 200)
    nxt = want(w.move(t["id"], "done", who="bob"), 200)["next"]
    want(call("DELETE", w.p(f"/tasks/{nxt['id']}"), token=w.tokens["alice"]), 204)
    b = want(call("GET", w.p("/activity"), token=w.tokens["bob"]), 200)
    got = [(a["actor"], a["action"], a["taskId"]) for a in b["items"]]
    ok(got == [("alice", "member.added", None), ("alice", "member.added", None), ("bob", "task.created", t["id"]),
               ("bob", "task.updated", t["id"]), ("bob", "task.status", t["id"]), ("bob", "task.status", t["id"]),
               ("bob", "task.created", nxt["id"]), ("alice", "task.deleted", nxt["id"])], str(got))
    ok(b["total"] == 8 and all(b["items"][i]["id"] < b["items"][i + 1]["id"] for i in range(7)), str(b)[:300])

@test()
def activity_pages_and_isolation():
    w, other = W(), W()
    for _ in range(5): w.task()
    other.task()
    b = want(call("GET", w.p("/activity?page=2&size=2"), token=w.tokens["alice"]), 200)
    ok(b["total"] == 6 and b["page"] == 2 and b["size"] == 2 and len(b["items"]) == 2, str(b))
    err(call("GET", w.p("/activity?size=500"), token=w.tokens["alice"]), 400)

# ------------------------------------------------------------------ routes and order of checks
@test()
def unknown_route_and_method():
    w = W()
    err(call("GET", "/nope"), 404)
    err(call("GET", w.p("/nope"), token=w.tokens["alice"]), 404)
    err(call("DELETE", "/workspaces"), 405)
    err(call("DELETE", w.p("/members"), token=w.tokens["alice"]), 405)
    err(call("GET", w.p("/tasks/1/status"), token=w.tokens["alice"]), 405)

@test()
def order_of_checks():
    w = W(); w.add("vic", "viewer")
    err(call("POST", "/workspaces/99999/tasks", raw=b"{nope"), 401)             # 401 before 404
    err(call("POST", "/workspaces/99999/tasks", raw=b"{nope", token=w.tokens["alice"]), 404)  # 404 before 400
    err(call("POST", w.p("/tasks"), raw=b"{nope", token=w.tokens["vic"]), 403)  # 403 before 400
    err(call("PATCH", w.p("/tasks/99999"), {"priority": "x"}, w.tokens["alice"]), 400)  # 400 before 404 task
    err(call("POST", w.p("/tasks"), raw=b"[]", token=w.tokens["alice"]), 400)

@test()
def json_content_type_and_204():
    w = W(); t = w.task()
    req = urllib.request.Request(f"http://127.0.0.1:{SRV.port}{w.p()}", headers={"Authorization": "Bearer " + w.tokens["alice"]})
    with urllib.request.urlopen(req, timeout=10) as r:
        ok(r.headers.get("Content-Type", "").startswith("application/json"), r.headers.get("Content-Type"))
    req = urllib.request.Request(f"http://127.0.0.1:{SRV.port}{w.p('/tasks/' + str(t['id']))}", method="DELETE",
                                 headers={"Authorization": "Bearer " + w.tokens["alice"]})
    with urllib.request.urlopen(req, timeout=10) as r:
        ok(r.status == 204 and r.read() == b"", "204 must have no body")

# ------------------------------------------------------------------ persistence
@test()
def survives_restart():
    w = W(); w.add("bob", "member")
    t = w.task(assignee="bob", due="2027-05-10")
    want(w.move(t["id"], "doing", who="bob"), 200)
    want(call("POST", w.p("/reminders/run"), {"now": "2027-05-10"}, w.tokens["bob"]), 200)
    before_act = want(call("GET", w.p("/activity?size=100"), token=w.tokens["alice"]), 200)
    SRV.restart()
    ok(want(call("GET", w.p(f"/tasks/{t['id']}"), token=w.tokens["bob"]), 200)["status"] == "doing", "task lost")
    ok(want(call("GET", w.p("/activity?size=100"), token=w.tokens["alice"]), 200) == before_act, "activity changed")
    ok(len(want(call("GET", w.p("/notifications"), token=w.tokens["alice"]), 200)) == 1, "notification lost")
    n = w.task()
    ok(n["id"] == t["id"] + 1, f"id after restart {n['id']}")
    ok(W().id == w.id + 1, "workspace id after restart")

# ------------------------------------------------------------------ change phase
@test(*LATER)
def archive_read_only():
    w = W(); w.add("bob", "member"); t = w.task(assignee="bob")
    b = want(call("POST", w.p("/archive"), token=w.tokens["alice"]), 200)
    ok(b["archived"] is True, str(b))
    ok(want(call("GET", w.p(), token=w.tokens["bob"]), 200)["archived"] is True)
    for method, path, body in [("POST", "/tasks", {"title": "x"}), ("PATCH", f"/tasks/{t['id']}", {"title": "y"}),
                               ("POST", f"/tasks/{t['id']}/status", {"status": "doing"}), ("POST", "/import", {"tasks": [{"title": "x"}]}),
                               ("POST", "/reminders/run", {"now": "2027-01-01"}), ("DELETE", f"/tasks/{t['id']}", None),
                               ("POST", "/members", {"name": "z", "role": "member"}), ("PATCH", "", {"name": "n"})]:
        err(call(method, w.p(path), body, w.tokens["alice"]), 409)
    want(call("GET", w.p("/tasks"), token=w.tokens["bob"]), 200)
    err(call("POST", w.p("/archive"), token=w.tokens["alice"]), 409)
    ok(want(call("POST", w.p("/unarchive"), token=w.tokens["alice"]), 200)["archived"] is False)
    err(call("POST", w.p("/unarchive"), token=w.tokens["alice"]), 409)
    w.task()

@test(*LATER)
def archive_order_and_roles():
    w = W(); w.add("bob", "member")
    err(call("POST", w.p("/archive"), token=w.tokens["bob"]), 403)
    want(call("POST", w.p("/archive"), token=w.tokens["alice"]), 200)
    err(call("POST", w.p("/tasks"), raw=b"{nope", token=w.tokens["alice"]), 409)  # 409 archived before 400
    err(call("POST", w.p("/tasks"), {"title": "x"}), 401)
    err(call("POST", w.p("/members"), {"name": "z", "role": "member"}, w.tokens["bob"]), 403)
    ok(W().ws.get("archived") is False, "new workspace shows archived false")

@test(*LATER)
def blocked_status():
    w = W(); t = w.task(assignee="alice")
    ok(t.get("blockedReason", "missing") is None, str(t))
    want(w.move(t["id"], "doing"), 200)
    err(w.move(t["id"], "blocked"), 400)
    err(w.move(t["id"], "blocked", reason=""), 400)
    err(w.move(t["id"], "blocked", reason="x" * 201), 400)
    b = want(w.move(t["id"], "blocked", reason="waiting on vendor"), 200)["task"]
    ok(b["status"] == "blocked" and b["blockedReason"] == "waiting on vendor", str(b))
    err(w.move(t["id"], "done"), 409)
    b = want(w.move(t["id"], "doing"), 200)["task"]
    ok(b["blockedReason"] is None, str(b))
    want(w.move(t["id"], "blocked", reason="again"), 200)
    ok(want(w.move(t["id"], "todo"), 200)["task"]["blockedReason"] is None)
    err(w.move(t["id"], "blocked", reason="x"), 409)

@test(*LATER)
def blocked_and_wip_limit():
    w = W(); w.add("bob", "member")
    want(call("PATCH", w.p(), {"wipLimit": 1}, w.tokens["alice"]), 200)
    a, b = w.task(assignee="bob"), w.task(assignee="bob")
    want(w.move(a["id"], "doing"), 200)
    want(w.move(a["id"], "blocked", reason="r"), 200)
    want(w.move(b["id"], "doing"), 200)
    err(w.move(a["id"], "doing"), 409)
    s = want(call("GET", w.p("/tasks?status=blocked"), token=w.tokens["bob"]), 200)
    ok([t["id"] for t in s["items"]] == [a["id"]], str(s))
    err(call("PATCH", w.p(f"/tasks/{a['id']}"), {"assignee": None}, w.tokens["alice"]), 409)
    c = w.task(assignee="alice"); want(w.move(c["id"], "doing"), 200); want(w.move(c["id"], "blocked", reason="r"), 200)
    want(call("PATCH", w.p(f"/tasks/{c['id']}"), {"assignee": "bob"}, w.tokens["alice"]), 200)

@test(*LATER)
def leap_year_weekly():
    w = W(); t = w.task(assignee="alice", due="2028-02-26", repeat="weekly")
    want(w.move(t["id"], "doing"), 200)
    ok(want(w.move(t["id"], "done"), 200)["next"]["due"] == "2028-03-04")

@test(*LATER)
def reminders_include_blocked():
    w = W(); t = w.task(assignee="alice", due="2027-05-10")
    want(w.move(t["id"], "doing"), 200); want(w.move(t["id"], "blocked", reason="r"), 200)
    ok(want(call("POST", w.p("/reminders/run"), {"now": "2027-05-10"}, w.tokens["alice"]), 200) == {"created": 1})

# ------------------------------------------------------------------ refactor phase
def events(path):
    with open(path) as f:
        return [json.loads(line) for line in f if line.strip()]

@test("refactor")
def event_log_written():
    w = W(); t = w.task()
    log = os.path.join(SRV.data, "events.log")
    ok(os.path.exists(log), "no events.log in DATA_DIR")
    es = events(log)
    ok(es and all(isinstance(e, dict) and isinstance(e.get("type"), str) for e in es), "each line needs an object with type")
    ok([e["seq"] for e in es] == list(range(1, len(es) + 1)), "seq must be 1, 2, 3 ... with no gaps")
    n = len(es)
    want(call("PATCH", w.p(f"/tasks/{t['id']}"), {"title": "z"}, w.tokens["alice"]), 200)
    ok(len(events(log)) > n, "a change did not append an event before answering")

@test("refactor")
def snapshot_every_50_and_replay():
    w = W()
    for i in range(60):
        w.task(title=f"t{i}")
    snap = os.path.join(SRV.data, "snapshot.json")
    ok(os.path.exists(snap), "no snapshot.json after more than 50 events")
    with open(snap) as f:
        s = json.load(f)
    ok(isinstance(s.get("seq"), int) and s["seq"] % 50 == 0 and s["seq"] >= 50, f"snapshot seq {s.get('seq')}")
    before = want(call("GET", w.p("/tasks?size=100"), token=w.tokens["alice"]), 200)
    SRV.restart()
    ok(want(call("GET", w.p("/tasks?size=100"), token=w.tokens["alice"]), 200) == before, "state differs after replay")


def main():
    global SRV
    ap = argparse.ArgumentParser()
    ap.add_argument("--phase", choices=ALL, required=True); ap.add_argument("--workdir", required=True)
    a = ap.parse_args()
    result = {"total": 0, "passed": 0, "failures": [], "error": ""}
    if not os.access(os.path.join(a.workdir, "run.sh"), os.X_OK):
        result["error"] = "no executable run.sh"
        print(json.dumps(result)); return
    SRV = Server(os.path.abspath(a.workdir))
    try:
        SRV.start()
        for name, phases, fn in TESTS:
            if a.phase not in phases:
                continue
            result["total"] += 1
            try:
                if SRV.proc is None or SRV.proc.poll() is not None:
                    SRV.start()
                fn(); result["passed"] += 1
            except Exception as e:  # noqa: BLE001 - every failure is reported, none stops the suite
                result["failures"].append({"test": name, "error": f"{type(e).__name__}: {e}"[:400]})
    except Exception as e:  # noqa: BLE001
        result["error"] = f"{type(e).__name__}: {e}"
        result["total"] = sum(1 for _, p, _f in TESTS if a.phase in p)
    finally:
        SRV.stop(); shutil.rmtree(SRV.data, ignore_errors=True)
    print(json.dumps(result))


if __name__ == "__main__":
    main()
