import json, os, re, secrets
from datetime import date, timedelta
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs, urlsplit

D = os.environ.get("DATA_DIR", "./data")
os.makedirs(D, exist_ok=True)
LOG = os.path.join(D, "events.log")
SNAP = os.path.join(D, "snapshot.json")

# state lives in these, everything is hashed by token for safety
WS = {}
MEM = {}
TASKS = {}
NOTES = []
ACT = []
LAST = {"workspace": 0, "task": 0, "notification": 0, "activity": 0}
SEQ = 0
MV = ["todo>doing", "doing>todo", "doing>done", "done>todo", "doing>blocked", "blocked>doing", "blocked>todo"]
ST = ("todo", "doing", "done", "blocked")
DT = re.compile(r"^\d{4}-\d{2}-\d{2}$")


def ap(e):
    global SEQ
    t = e["type"]
    if t == "workspace.put":
        x = e["workspace"]
        WS[str(x["id"])] = x
        LAST["workspace"] = max(LAST["workspace"], x["id"])
    elif t == "member.put":
        MEM[e["member"]["token"]] = e["member"]
    elif t == "task.put":
        x = e["task"]
        TASKS[str(x["id"])] = x
        LAST["task"] = max(LAST["task"], x["id"])
    elif t == "task.delete":
        TASKS.pop(str(e["id"]), None)
    elif t == "notification.add":
        NOTES.append(e["notification"])
        LAST["notification"] = max(LAST["notification"], e["notification"]["id"])
    elif t == "activity.add":
        ACT.append(e["entry"])
        LAST["activity"] = max(LAST["activity"], e["entry"]["id"])
    else:
        raise ValueError("bad event " + t)
    SEQ = e["seq"]


def w(e):
    e = dict(e, seq=SEQ + 1)
    f = open(LOG, "a")
    f.write(json.dumps(e, separators=(",", ":")) + "\n")
    f.flush()
    os.fsync(f.fileno())
    f.close()
    ap(e)
    if e["seq"] % 50 == 0:
        try:
            # snapshot is written to a temp name first
            tmp = SNAP + ".tmp"
            f = open(tmp, "w")
            json.dump({"seq": SEQ, "last": LAST, "workspaces": WS, "members": MEM, "tasks": TASKS,
                       "notifications": NOTES, "activity": ACT}, f)
            f.close()
            os.replace(tmp, SNAP)
        except:
            pass


def boot():
    global SEQ, LAST, WS, MEM, TASKS, NOTES, ACT
    if os.path.exists(SNAP):
        data = json.load(open(SNAP))
        SEQ = data["seq"]
        LAST = data["last"]
        WS = data["workspaces"]
        MEM = data["members"]
        TASKS = data["tasks"]
        NOTES = data["notifications"]
        ACT = data["activity"]
    if os.path.exists(LOG):
        for line in open(LOG):
            if line.strip():
                e = json.loads(line)
                if e["seq"] > SEQ:
                    ap(e)


class H(BaseHTTPRequestHandler):
    def out(self, code, obj):
        b = b"" if code == 204 else json.dumps(obj).encode()
        self.send_response(code)
        if code != 204:
            self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def log_message(self, *a):
        pass

    def handle_stuff(self):
        raw = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        m = self.command
        u = urlsplit(self.path)
        q = {k: v[-1] for k, v in parse_qs(u.query, keep_blank_values=True).items()}
        p = u.path.rstrip("/") or "/"
        sp = p.split("/")
        n = len(sp)
        r = None
        # routes are matched by length, longest first
        if sp[:2] == ["", "workspaces"]:
            if n == 2:
                r = "root"
            elif n == 3 and sp[2]:
                r = "ws"
            elif n == 4 and sp[2] and sp[3] in ("archive", "unarchive", "members", "tasks", "import", "activity", "notifications"):
                r = sp[3]
            elif n == 5 and sp[2] and sp[4] and sp[3] == "tasks":
                r = "task"
            elif n == 5 and sp[2] and sp[3] == "reminders" and sp[4] == "run":
                r = "reminders"
            elif n == 6 and sp[2] and sp[4] and sp[3] == "tasks" and sp[5] == "status":
                r = "status"
        if r is None:
            return self.out(404, {"error": "unknown route"})
        ok = {"root": ["POST"], "ws": ["GET", "PATCH"], "archive": ["POST"], "unarchive": ["POST"],
              "members": ["GET", "POST"], "tasks": ["GET", "POST"], "task": ["GET", "PATCH", "DELETE"],
              "status": ["POST"], "reminders": ["POST"], "notifications": ["GET"], "import": ["POST"],
              "activity": ["GET"]}[r]
        if m not in ok:
            return self.out(405, {"error": m + " is not allowed here"})

        if r == "root":
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            if "name" not in body:
                return self.out(400, {"error": "`name` is required"})
            nm = body["name"]
            if not isinstance(nm, str) or not 1 <= len(nm) <= 60:
                return self.out(400, {"error": "`name` must be a string of 1 to 60 characters"})
            if "owner" not in body:
                return self.out(400, {"error": "`owner` is required"})
            ow = body["owner"]
            if not isinstance(ow, str) or not 1 <= len(ow) <= 40:
                return self.out(400, {"error": "`owner` must be a string of 1 to 40 characters"})
            x = {"id": LAST["workspace"] + 1, "name": nm, "wipLimit": 3, "archived": False}
            w({"type": "workspace.put", "workspace": x})
            tmp = {"token": secrets.token_hex(16), "ws": x["id"], "name": ow, "role": "owner"}
            w({"type": "member.put", "member": tmp})
            w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": x["id"], "actor": ow,
                                                  "action": "member.added", "taskId": None}})
            return self.out(201, {"workspace": {"id": x["id"], "name": nm, "wipLimit": 3, "archived": False},
                                  "member": {"name": ow, "role": "owner", "token": tmp["token"]}})

        a = self.headers.get("Authorization", "")
        tok = a[7:] if a.startswith("Bearer ") else ""
        who = MEM.get(tok) if tok else None
        if who is None:
            return self.out(401, {"error": "missing or unknown token"})
        wn = int(sp[2]) if sp[2].isdigit() else None
        ws = WS.get(str(wn))
        if ws is None:
            return self.out(404, {"error": "unknown workspace"})

        if r == "ws" and m == "GET":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            return self.out(200, {"id": ws["id"], "name": ws["name"], "wipLimit": ws["wipLimit"], "archived": ws["archived"]})

        elif r == "ws" and m == "PATCH":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner",):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            ch = dict(ws)
            if "name" in body:
                nm = body["name"]
                if not isinstance(nm, str) or not 1 <= len(nm) <= 60:
                    return self.out(400, {"error": "`name` must be a string of 1 to 60 characters"})
                ch["name"] = nm
            if "wipLimit" in body:
                v = body["wipLimit"]
                if isinstance(v, bool) or not isinstance(v, int) or not 1 <= v <= 20:
                    return self.out(400, {"error": "`wipLimit` must be an integer from 1 to 20"})
                ch["wipLimit"] = v
            w({"type": "workspace.put", "workspace": ch})
            return self.out(200, {"id": ch["id"], "name": ch["name"], "wipLimit": ch["wipLimit"], "archived": ch["archived"]})

        elif r == "archive":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner",):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"] == True:
                return self.out(409, {"error": "the workspace is already archived"})
            ch = dict(ws, archived=True)
            w({"type": "workspace.put", "workspace": ch})
            return self.out(200, {"id": ch["id"], "name": ch["name"], "wipLimit": ch["wipLimit"], "archived": ch["archived"]})

        elif r == "unarchive":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner",):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"] == False:
                return self.out(409, {"error": "the workspace is already active"})
            ch = dict(ws, archived=False)
            w({"type": "workspace.put", "workspace": ch})
            return self.out(200, {"id": ch["id"], "name": ch["name"], "wipLimit": ch["wipLimit"], "archived": ch["archived"]})

        elif r == "members" and m == "GET":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            return self.out(200, [{"name": x["name"], "role": x["role"]} for x in MEM.values() if x["ws"] == ws["id"]])

        elif r == "members" and m == "POST":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner",):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            if "name" not in body:
                return self.out(400, {"error": "`name` is required"})
            nm = body["name"]
            if not isinstance(nm, str) or not 1 <= len(nm) <= 40:
                return self.out(400, {"error": "`name` must be a string of 1 to 40 characters"})
            ro = body.get("role", None)
            if ro not in ("owner", "member", "viewer") or not isinstance(ro, str):
                return self.out(400, {"error": "`role` must be one of owner, member, viewer"})
            for x in MEM.values():
                if x["ws"] == ws["id"] and x["name"] == nm:
                    return self.out(409, {"error": "`" + nm + "` is already a member"})
            tmp = {"token": secrets.token_hex(16), "ws": ws["id"], "name": nm, "role": ro}
            w({"type": "member.put", "member": tmp})
            w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": ws["id"], "actor": who["name"],
                                                  "action": "member.added", "taskId": None}})
            return self.out(201, {"name": nm, "role": ro, "token": tmp["token"]})

        elif r == "tasks" and m == "GET":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            s = q.get("status")
            if s is not None and s not in ST:
                return self.out(400, {"error": "`status` must be one of todo, doing, done, blocked"})
            asg = q.get("assignee")
            pg, sz = q.get("page", "1"), q.get("size", "20")
            if not pg.isdigit() or int(pg) < 1 or not sz.isdigit() or not 1 <= int(sz) <= 100:
                return self.out(400, {"error": "`page` must be 1 or more and `size` 1 to 100"})
            pg, sz = int(pg), int(sz)
            data = sorted((t for t in TASKS.values() if t["ws"] == ws["id"]), key=lambda t: t["id"])
            data = [t for t in data if (s is None or t["status"] == s) and (asg is None or t["assignee"] == asg)]
            items = [{k: t[k] for k in ("id", "title", "status", "assignee", "priority", "due", "repeat", "createdBy", "blockedReason")}
                     for t in data[(pg - 1) * sz:pg * sz]]
            return self.out(200, {"items": items, "page": pg, "size": sz, "total": len(data)})

        elif r == "tasks" and m == "POST":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner", "member"):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            if "title" not in body:
                return self.out(400, {"error": "`title` is required"})
            ti = body["title"]
            if not isinstance(ti, str) or not 1 <= len(ti) <= 120:
                return self.out(400, {"error": "`title` must be a string of 1 to 120 characters"})
            asg = body.get("assignee")
            if asg is not None:
                if not isinstance(asg, str):
                    return self.out(400, {"error": "`assignee` must be a member name or null"})
                mm = None
                for x in MEM.values():
                    if x["ws"] == ws["id"] and x["name"] == asg:
                        mm = x
                        break
                if mm is None or mm["role"] not in ("owner", "member"):
                    return self.out(400, {"error": "`" + asg + "` cannot be assigned: not an owner or member of this workspace"})
            pr = body.get("priority", "normal")
            if pr not in ("low", "normal", "high") or not isinstance(pr, str):
                return self.out(400, {"error": "`priority` must be one of low, normal, high"})
            du = body.get("due")
            if du is not None:
                if not isinstance(du, str) or not DT.match(du):
                    return self.out(400, {"error": "`due` must be a date as YYYY-MM-DD"})
                try:
                    du = date.fromisoformat(du).isoformat()
                except ValueError:
                    return self.out(400, {"error": "`due` is not a real date"})
            rp = body.get("repeat", "none")
            if rp not in ("none", "daily", "weekly") or not isinstance(rp, str):
                return self.out(400, {"error": "`repeat` must be one of none, daily, weekly"})
            if rp != "none" and du is None:
                return self.out(400, {"error": "a repeating task needs a `due` date"})
            t = {"title": ti, "status": "todo", "assignee": asg, "priority": pr, "due": du, "repeat": rp,
                 "blockedReason": None, "id": LAST["task"] + 1, "ws": ws["id"], "createdBy": who["name"]}
            w({"type": "task.put", "task": t})
            w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": ws["id"], "actor": who["name"],
                                                  "action": "task.created", "taskId": t["id"]}})
            return self.out(201, {k: t[k] for k in ("id", "title", "status", "assignee", "priority", "due", "repeat", "createdBy", "blockedReason")})

        elif r == "task" and m == "GET":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if not sp[4].isdigit():
                return self.out(404, {"error": "unknown task"})
            t = TASKS.get(str(int(sp[4])))
            if t is None or t["ws"] != ws["id"]:
                return self.out(404, {"error": "unknown task"})
            return self.out(200, {k: t[k] for k in ("id", "title", "status", "assignee", "priority", "due", "repeat", "createdBy", "blockedReason")})

        elif r == "task" and m == "PATCH":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner", "member"):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            if not sp[4].isdigit():
                return self.out(404, {"error": "unknown task"})
            tid = int(sp[4])
            if "status" in body:
                return self.out(400, {"error": "change the status with POST .../status"})
            f = {}
            if "title" in body:
                ti = body["title"]
                if not isinstance(ti, str) or not 1 <= len(ti) <= 120:
                    return self.out(400, {"error": "`title` must be a string of 1 to 120 characters"})
                f["title"] = ti
            if "assignee" in body:
                asg = body["assignee"]
                if asg is not None:
                    if not isinstance(asg, str):
                        return self.out(400, {"error": "`assignee` must be a member name or null"})
                    mm = None
                    for x in MEM.values():
                        if x["ws"] == ws["id"] and x["name"] == asg:
                            mm = x
                            break
                    if mm is None or mm["role"] not in ("owner", "member"):
                        return self.out(400, {"error": "`" + asg + "` cannot be assigned: not an owner or member of this workspace"})
                f["assignee"] = asg
            if "priority" in body:
                pr = body["priority"]
                if pr not in ("low", "normal", "high") or not isinstance(pr, str):
                    return self.out(400, {"error": "`priority` must be one of low, normal, high"})
                f["priority"] = pr
            if "due" in body:
                du = body["due"]
                if du is not None:
                    if not isinstance(du, str) or not DT.match(du):
                        return self.out(400, {"error": "`due` must be a date as YYYY-MM-DD"})
                    try:
                        du = date.fromisoformat(du).isoformat()
                    except ValueError:
                        return self.out(400, {"error": "`due` is not a real date"})
                f["due"] = du
            if "repeat" in body:
                rp = body["repeat"]
                if rp not in ("none", "daily", "weekly") or not isinstance(rp, str):
                    return self.out(400, {"error": "`repeat` must be one of none, daily, weekly"})
                f["repeat"] = rp
            old = TASKS.get(str(tid))
            if old is None or old["ws"] != ws["id"]:
                return self.out(404, {"error": "unknown task"})
            new = dict(old, **f)
            if new["repeat"] != "none" and new["due"] is None:
                return self.out(400, {"error": "a repeating task needs a `due` date"})
            if old["status"] in ("doing", "blocked") and new["assignee"] is None:
                return self.out(409, {"error": "a task in " + old["status"] + " needs an assignee"})
            if old["status"] == "doing" and new["assignee"] != old["assignee"]:
                c = 0
                for t in TASKS.values():
                    if t["ws"] == ws["id"] and t["assignee"] == new["assignee"] and t["status"] == "doing" and t["id"] != tid:
                        c += 1
                if c >= ws["wipLimit"]:
                    return self.out(409, {"error": "%s already has %d tasks in doing (limit %d)" % (new["assignee"], c, ws["wipLimit"])})
            w({"type": "task.put", "task": new})
            w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": ws["id"], "actor": who["name"],
                                                  "action": "task.updated", "taskId": tid}})
            return self.out(200, {k: new[k] for k in ("id", "title", "status", "assignee", "priority", "due", "repeat", "createdBy", "blockedReason")})

        elif r == "task" and m == "DELETE":
            if not sp[4].isdigit():
                return self.out(404, {"error": "unknown task"})
            tid = int(sp[4])
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner",):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            t = TASKS.get(str(tid))
            if t is None or t["ws"] != ws["id"]:
                return self.out(404, {"error": "unknown task"})
            w({"type": "task.delete", "id": tid})
            w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": ws["id"], "actor": who["name"],
                                                  "action": "task.deleted", "taskId": tid}})
            return self.out(204, None)

        elif r == "status":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner", "member"):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            if not sp[4].isdigit():
                return self.out(404, {"error": "unknown task"})
            tid = int(sp[4])
            to = body.get("status", None)
            if to not in ST or not isinstance(to, str):
                return self.out(400, {"error": "`status` must be one of todo, doing, done, blocked"})
            why = None
            if to == "blocked":
                if "reason" not in body:
                    return self.out(400, {"error": "`reason` is required"})
                why = body["reason"]
                if not isinstance(why, str) or not 1 <= len(why) <= 200:
                    return self.out(400, {"error": "`reason` must be a string of 1 to 200 characters"})
            t = TASKS.get(str(tid))
            if t is None or t["ws"] != ws["id"]:
                return self.out(404, {"error": "unknown task"})
            if t["status"] + ">" + to not in MV:
                return self.out(409, {"error": "cannot move a task from " + t["status"] + " to " + to})
            if t["status"] == "done" and who["role"] != "owner":
                return self.out(403, {"error": "only an owner can reopen a task"})
            if to == "doing":
                if t["assignee"] is None:
                    return self.out(409, {"error": "a task needs an assignee before doing"})
                c = 0
                for z in TASKS.values():
                    if z["ws"] == ws["id"] and z["assignee"] == t["assignee"] and z["status"] == "doing" and z["id"] != tid:
                        c += 1
                if c >= ws["wipLimit"]:
                    return self.out(409, {"error": "%s already has %d tasks in doing (limit %d)" % (t["assignee"], c, ws["wipLimit"])})
            mv = dict(t, status=to, blockedReason=why)
            w({"type": "task.put", "task": mv})
            w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": ws["id"], "actor": who["name"],
                                                  "action": "task.status", "taskId": tid}})
            nx = None
            if to == "done" and t["repeat"] != "none":
                nd = (date.fromisoformat(t["due"]) + timedelta(days=1 if t["repeat"] == "daily" else 7)).isoformat()
                nx = {"title": t["title"], "status": "todo", "assignee": t["assignee"], "priority": t["priority"],
                      "due": nd, "repeat": t["repeat"], "blockedReason": None, "id": LAST["task"] + 1,
                      "ws": ws["id"], "createdBy": who["name"]}
                w({"type": "task.put", "task": nx})
                w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": ws["id"], "actor": who["name"],
                                                      "action": "task.created", "taskId": nx["id"]}})
                nx = {k: nx[k] for k in ("id", "title", "status", "assignee", "priority", "due", "repeat", "createdBy", "blockedReason")}
            return self.out(200, {"task": {k: mv[k] for k in ("id", "title", "status", "assignee", "priority", "due", "repeat", "createdBy", "blockedReason")}, "next": nx})

        elif r == "reminders":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner", "member"):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            nw = body.get("now")
            if nw is not None:
                if not isinstance(nw, str) or not DT.match(nw):
                    return self.out(400, {"error": "`now` must be a date as YYYY-MM-DD"})
                try:
                    nw = date.fromisoformat(nw).isoformat()
                except ValueError:
                    return self.out(400, {"error": "`now` is not a real date"})
            if nw is None:
                return self.out(400, {"error": "`now` is required"})
            hz = (date.fromisoformat(nw) + timedelta(days=1)).isoformat()
            c = 0
            for t in sorted((t for t in TASKS.values() if t["ws"] == ws["id"]), key=lambda t: t["id"]):
                if t["status"] != "done" and t["due"] and t["due"] <= hz:
                    seen = False
                    for x in NOTES:
                        if x["taskId"] == t["id"] and x["due"] == t["due"]:
                            seen = True
                    if not seen:
                        w({"type": "notification.add", "notification": {"id": LAST["notification"] + 1, "ws": ws["id"],
                                                                         "taskId": t["id"], "assignee": t["assignee"], "due": t["due"]}})
                        c += 1
            return self.out(200, {"created": c})

        elif r == "notifications":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            return self.out(200, [{k: x[k] for k in ("id", "taskId", "assignee", "due")} for x in NOTES if x["ws"] == ws["id"]])

        elif r == "import":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            if who["role"] not in ("owner", "member"):
                return self.out(403, {"error": "a " + who["role"] + " cannot do this"})
            if ws["archived"]:
                return self.out(409, {"error": "the workspace is archived"})
            try:
                body = json.loads(raw or b"")
            except ValueError:
                return self.out(400, {"error": "the body is not valid JSON"})
            if not isinstance(body, dict):
                return self.out(400, {"error": "the body must be a JSON object"})
            rows = body.get("tasks")
            if not isinstance(rows, list) or not 1 <= len(rows) <= 100:
                return self.out(400, {"error": "`tasks` must be a list of 1 to 100 tasks"})
            ok_ids, errs = [], []
            for i, row in enumerate(rows):
                err = None
                if not isinstance(row, dict):
                    err = "a task must be an object"
                elif "title" not in row:
                    err = "`title` is required"
                elif not isinstance(row["title"], str) or not 1 <= len(row["title"]) <= 120:
                    err = "`title` must be a string of 1 to 120 characters"
                ti = row["title"] if err is None else None
                asg = None
                if err is None:
                    asg = row.get("assignee")
                    if asg is not None:
                        if not isinstance(asg, str):
                            err = "`assignee` must be a member name or null"
                        else:
                            mm = None
                            for x in MEM.values():
                                if x["ws"] == ws["id"] and x["name"] == asg:
                                    mm = x
                                    break
                            if mm is None or mm["role"] not in ("owner", "member"):
                                err = "`" + asg + "` cannot be assigned: not an owner or member of this workspace"
                if err is None:
                    pr = row.get("priority", "normal")
                    if pr not in ("low", "normal", "high") or not isinstance(pr, str):
                        err = "`priority` must be one of low, normal, high"
                if err is None:
                    du = row.get("due")
                    if du is not None:
                        if not isinstance(du, str) or not DT.match(du):
                            err = "`due` must be a date as YYYY-MM-DD"
                        else:
                            try:
                                du = date.fromisoformat(du).isoformat()
                            except ValueError:
                                err = "`due` is not a real date"
                if err is None:
                    rp = row.get("repeat", "none")
                    if rp not in ("none", "daily", "weekly") or not isinstance(rp, str):
                        err = "`repeat` must be one of none, daily, weekly"
                if err is None and rp != "none" and du is None:
                    err = "a repeating task needs a `due` date"
                if err is not None:
                    errs.append({"index": i, "error": err})
                    continue
                t = {"title": ti, "status": "todo", "assignee": asg, "priority": pr, "due": du, "repeat": rp,
                     "blockedReason": None, "id": LAST["task"] + 1, "ws": ws["id"], "createdBy": who["name"]}
                w({"type": "task.put", "task": t})
                w({"type": "activity.add", "entry": {"id": LAST["activity"] + 1, "ws": ws["id"], "actor": who["name"],
                                                      "action": "task.created", "taskId": t["id"]}})
                ok_ids.append(t["id"])
            return self.out(200, {"created": ok_ids, "errors": errs})

        elif r == "activity":
            if who["ws"] != ws["id"]:
                return self.out(403, {"error": "not a member of this workspace"})
            pg, sz = q.get("page", "1"), q.get("size", "20")
            if not pg.isdigit() or int(pg) < 1 or not sz.isdigit() or not 1 <= int(sz) <= 100:
                return self.out(400, {"error": "`page` must be 1 or more and `size` 1 to 100"})
            pg, sz = int(pg), int(sz)
            data = [x for x in ACT if x["ws"] == ws["id"]]
            items = [{k: x[k] for k in ("id", "actor", "action", "taskId")} for x in data[(pg - 1) * sz:pg * sz]]
            return self.out(200, {"items": items, "page": pg, "size": sz, "total": len(data)})

    do_GET = do_POST = do_PATCH = do_DELETE = do_PUT = handle_stuff


boot()
HTTPServer(("127.0.0.1", int(os.environ.get("PORT", "8080"))), H).serve_forever()
