"""HTTP edge: routes, authentication header, JSON in and out, pages. All decisions are in rules.Board."""
import json
import os
import re
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs, urlsplit

from .rules import Board, Problem, bad
from .store import Store

ROUTES = [  # (pattern, {method: handler name})
    (r"/workspaces", {"POST": "create_workspace"}),
    (r"/workspaces/([^/]+)", {"GET": "get_workspace", "PATCH": "patch_workspace"}),
    (r"/workspaces/([^/]+)/archive", {"POST": "archive"}),
    (r"/workspaces/([^/]+)/unarchive", {"POST": "unarchive"}),
    (r"/workspaces/([^/]+)/members", {"GET": "list_members", "POST": "add_member"}),
    (r"/workspaces/([^/]+)/tasks", {"GET": "list_tasks", "POST": "create_task"}),
    (r"/workspaces/([^/]+)/tasks/([^/]+)", {"GET": "get_task", "PATCH": "patch_task", "DELETE": "delete_task"}),
    (r"/workspaces/([^/]+)/tasks/([^/]+)/status", {"POST": "move_task"}),
    (r"/workspaces/([^/]+)/reminders/run", {"POST": "reminders"}),
    (r"/workspaces/([^/]+)/notifications", {"GET": "notifications"}),
    (r"/workspaces/([^/]+)/import", {"POST": "import_tasks"}),
    (r"/workspaces/([^/]+)/activity", {"GET": "activity"}),
]
PUBLIC_TASK = ("id", "title", "status", "assignee", "priority", "due", "repeat", "createdBy", "blockedReason")


def task_out(t):
    return None if t is None else {k: t[k] for k in PUBLIC_TASK}


def workspace_out(ws):
    return {k: ws[k] for k in ("id", "name", "wipLimit", "archived")}


def number(text):
    return int(text) if text.isdigit() else None


def page(items, query, shape):
    p, s = query.get("page", "1"), query.get("size", "20")
    if not p.isdigit() or int(p) < 1 or not s.isdigit() or not 1 <= int(s) <= 100:
        raise bad("`page` must be 1 or more and `size` 1 to 100")
    p, s = int(p), int(s)
    return {"items": [shape(i) for i in items[(p - 1) * s:p * s]], "page": p, "size": s, "total": len(items)}


class Api:
    def __init__(self, board):
        self.board = board

    def handle(self, method, target, auth, raw):
        """Returns (status, body or None)."""
        url = urlsplit(target)
        query = {k: v[-1] for k, v in parse_qs(url.query, keep_blank_values=True).items()}
        for pattern, methods in ROUTES:
            m = re.fullmatch(pattern, url.path.rstrip("/") or "/")
            if m:
                break
        else:
            return 404, {"error": "unknown route"}
        if method not in methods:
            return 405, {"error": f"{method} is not allowed here"}
        try:
            return getattr(self, methods[method])(*m.groups(), auth=auth, raw=raw, query=query)
        except Problem as p:
            return p.status, {"error": p.message}

    # ---- helpers that keep the documented order of checks
    def _who_where(self, ws_id, auth):
        who = self.board.caller(auth[7:] if auth.startswith("Bearer ") else "")
        ws = self.board.workspace(number(ws_id))
        return who, ws

    def _read(self, who, ws, roles=None):
        self.board.allow(who, ws, roles or ("owner", "member", "viewer"))

    @staticmethod
    def _body(raw):
        try:
            body = json.loads(raw or b"")
        except ValueError:
            raise bad("the body is not valid JSON") from None
        if not isinstance(body, dict):
            raise bad("the body must be a JSON object")
        return body

    def _task_id(self, task_id):
        n = number(task_id)
        if n is None:
            raise Problem(404, "unknown task")
        return n

    # ---- handlers
    def create_workspace(self, auth, raw, query):
        ws, member = self.board.create_workspace(self._body(raw))
        return 201, {"workspace": workspace_out(ws), "member": {k: member[k] for k in ("name", "role", "token")}}

    def get_workspace(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self._read(who, ws)
        return 200, workspace_out(ws)

    def patch_workspace(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.allow(who, ws, ("owner",), writes=True)
        return 200, workspace_out(self.board.update_workspace(who, ws, self._body(raw)))

    def archive(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        return 200, workspace_out(self.board.set_archived(who, ws, True))

    def unarchive(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        return 200, workspace_out(self.board.set_archived(who, ws, False))

    def list_members(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self._read(who, ws)
        return 200, [{"name": m["name"], "role": m["role"]} for m in self.board.store.members(ws["id"])]

    def add_member(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.allow(who, ws, ("owner",), writes=True)
        m = self.board.add_member(who, ws, self._body(raw))
        return 201, {k: m[k] for k in ("name", "role", "token")}

    def list_tasks(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self._read(who, ws)
        tasks = self.board.list_tasks(ws, query.get("status"), query.get("assignee"))
        return 200, page(tasks, query, task_out)

    def create_task(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.allow(who, ws, ("owner", "member"), writes=True)
        return 201, task_out(self.board.create_task(who, ws, self._body(raw)))

    def get_task(self, ws_id, task_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self._read(who, ws)
        return 200, task_out(self.board.task(ws, self._task_id(task_id)))

    def patch_task(self, ws_id, task_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.allow(who, ws, ("owner", "member"), writes=True)
        body = self._body(raw)
        return 200, task_out(self.board.update_task(who, ws, self._task_id(task_id), body))

    def move_task(self, ws_id, task_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.allow(who, ws, ("owner", "member"), writes=True)
        body = self._body(raw)
        task, follow = self.board.move(who, ws, self._task_id(task_id), body)
        return 200, {"task": task_out(task), "next": task_out(follow)}

    def delete_task(self, ws_id, task_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.delete_task(who, ws, self._task_id(task_id))
        return 204, None

    def reminders(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.allow(who, ws, ("owner", "member"), writes=True)
        return 200, {"created": self.board.run_reminders(who, ws, self._body(raw))}

    def notifications(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self._read(who, ws)
        return 200, [{k: n[k] for k in ("id", "taskId", "assignee", "due")} for n in self.board.store.notifications(ws["id"])]

    def import_tasks(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self.board.allow(who, ws, ("owner", "member"), writes=True)
        created, errors = self.board.import_tasks(who, ws, self._body(raw))
        return 200, {"created": created, "errors": errors}

    def activity(self, ws_id, auth, raw, query):
        who, ws = self._who_where(ws_id, auth)
        self._read(who, ws)
        shape = lambda a: {k: a[k] for k in ("id", "actor", "action", "taskId")}
        return 200, page(self.board.store.activity(ws["id"]), query, shape)


def serve():
    api = Api(Board(Store(os.environ.get("DATA_DIR", "./data"))))

    class Handler(BaseHTTPRequestHandler):
        def _go(self):
            raw = self.rfile.read(int(self.headers.get("Content-Length") or 0))
            status, body = api.handle(self.command, self.path, self.headers.get("Authorization", ""), raw)
            data = b"" if status == 204 else json.dumps(body).encode()
            self.send_response(status)
            if status != 204:
                self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        do_GET = do_POST = do_PATCH = do_DELETE = do_PUT = _go

        def log_message(self, *args):
            pass

    HTTPServer(("127.0.0.1", int(os.environ.get("PORT", "8080"))), Handler).serve_forever()
