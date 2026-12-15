"""Business rules of the task board: roles, the workflow, the work in progress limit, repeating tasks,
reminders and import. No HTTP and no storage here: the board reads state through a Store and records
every change as an event."""
import re
import secrets
from datetime import date, timedelta

ROLES = ("owner", "member", "viewer")
PRIORITIES = ("low", "normal", "high")
REPEATS = ("none", "daily", "weekly")
STATUSES = ("todo", "doing", "done", "blocked")
MOVES = {("todo", "doing"), ("doing", "todo"), ("doing", "done"), ("done", "todo"),
         ("doing", "blocked"), ("blocked", "doing"), ("blocked", "todo")}
ACTIVE = ("doing", "blocked")  # a task in these statuses must keep its assignee
WRITERS = ("owner", "member")
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")


class Problem(Exception):
    """A request the rules refuse. `status` is the HTTP status the API answers with."""

    def __init__(self, status, message):
        super().__init__(message)
        self.status, self.message = status, message


def bad(message):
    return Problem(400, message)


def text(body, key, lo, hi, required=True):
    if key not in body:
        if required:
            raise bad(f"`{key}` is required")
        return None
    v = body[key]
    if not isinstance(v, str) or not lo <= len(v) <= hi:
        raise bad(f"`{key}` must be a string of {lo} to {hi} characters")
    return v


def choice(body, key, options, default):
    v = body.get(key, default)
    if v not in options or not isinstance(v, str):
        raise bad(f"`{key}` must be one of {', '.join(options)}")
    return v


def day(value, key):
    if value is None:
        return None
    if not isinstance(value, str) or not DATE.match(value):
        raise bad(f"`{key}` must be a date as YYYY-MM-DD")
    try:
        return date.fromisoformat(value).isoformat()
    except ValueError:
        raise bad(f"`{key}` is not a real date") from None


def integer(value, key, lo, hi):
    if isinstance(value, bool) or not isinstance(value, int) or not lo <= value <= hi:
        raise bad(f"`{key}` must be an integer from {lo} to {hi}")
    return value


def next_due(due, repeat):
    return (date.fromisoformat(due) + timedelta(days=1 if repeat == "daily" else 7)).isoformat()


class Board:
    """The business rules. Methods that change state take `read_body`, a function returning the request body, and call it
    only after the permission checks: the spec answers 401/403/409-archived before a 400 for a bad body."""
    def __init__(self, store):
        self.store = store

    # ---- who is calling
    def caller(self, token):
        m = self.store.member_by_token(token) if token else None
        if m is None:
            raise Problem(401, "missing or unknown token")
        return m

    def workspace(self, ws_id):
        ws = self.store.workspace(ws_id)
        if ws is None:
            raise Problem(404, "unknown workspace")
        return ws

    def allow(self, who, ws, roles, writes=False):
        if who["ws"] != ws["id"]:
            raise Problem(403, "not a member of this workspace")
        if who["role"] not in roles:
            raise Problem(403, f"a {who['role']} cannot do this")
        if writes and ws["archived"]:
            raise Problem(409, "the workspace is archived")

    # ---- workspaces and members
    def create_workspace(self, body):
        name, owner = text(body, "name", 1, 60), text(body, "owner", 1, 40)
        ws = {"id": self.store.next_id("workspace"), "name": name, "wipLimit": 3, "archived": False}
        self.store.emit({"type": "workspace.put", "workspace": ws})
        member = self._add_member(ws, owner, "owner", actor=owner)
        return ws, member

    def update_workspace(self, who, ws, read_body):
        self.allow(who, ws, ("owner",), writes=True)
        body = read_body()
        changed = dict(ws)
        if "name" in body:
            changed["name"] = text(body, "name", 1, 60)
        if "wipLimit" in body:
            changed["wipLimit"] = integer(body["wipLimit"], "wipLimit", 1, 20)
        self.store.emit({"type": "workspace.put", "workspace": changed})
        return changed

    def set_archived(self, who, ws, archived):
        self.allow(who, ws, ("owner",))
        if ws["archived"] == archived:
            raise Problem(409, "the workspace is already " + ("archived" if archived else "active"))
        changed = dict(ws, archived=archived)
        self.store.emit({"type": "workspace.put", "workspace": changed})
        return changed

    def add_member(self, who, ws, read_body):
        self.allow(who, ws, ("owner",), writes=True)
        body = read_body()
        name, role = text(body, "name", 1, 40), choice(body, "role", ROLES, None)
        return self._add_member(ws, name, role, actor=who["name"])

    def _add_member(self, ws, name, role, actor):
        if self.store.member(ws["id"], name):
            raise Problem(409, f"`{name}` is already a member")
        member = {"token": secrets.token_hex(16), "ws": ws["id"], "name": name, "role": role}
        self.store.emit({"type": "member.put", "member": member})
        self._log(ws, actor, "member.added", None)
        return member

    # ---- tasks
    def _assignee(self, ws, value):
        if value is None:
            return None
        if not isinstance(value, str):
            raise bad("`assignee` must be a member name or null")
        m = self.store.member(ws["id"], value)
        if m is None or m["role"] not in WRITERS:
            raise bad(f"`{value}` cannot be assigned: not an owner or member of this workspace")
        return value

    def _new_task(self, ws, body):
        if not isinstance(body, dict):
            raise bad("a task must be an object")
        task = {"title": text(body, "title", 1, 120), "status": "todo",
                "assignee": self._assignee(ws, body.get("assignee")),
                "priority": choice(body, "priority", PRIORITIES, "normal"),
                "due": day(body.get("due"), "due"), "repeat": choice(body, "repeat", REPEATS, "none"),
                "blockedReason": None}
        if task["repeat"] != "none" and task["due"] is None:
            raise bad("a repeating task needs a `due` date")
        return task

    def _create(self, ws, task, actor):
        task = dict(task, id=self.store.next_id("task"), ws=ws["id"], createdBy=actor)
        self.store.emit({"type": "task.put", "task": task})
        self._log(ws, actor, "task.created", task["id"])
        return task

    def create_task(self, who, ws, read_body):
        self.allow(who, ws, WRITERS, writes=True)
        return self._create(ws, self._new_task(ws, read_body()), who["name"])

    def task(self, ws, task_id):
        t = self.store.task(task_id)
        if t is None or t["ws"] != ws["id"]:
            raise Problem(404, "unknown task")
        return t

    def update_task(self, who, ws, task_id, read_body):
        self.allow(who, ws, WRITERS, writes=True)
        body = read_body()
        if "status" in body:
            raise bad("change the status with POST .../status")
        fields = {}
        if "title" in body:
            fields["title"] = text(body, "title", 1, 120)
        if "assignee" in body:
            fields["assignee"] = self._assignee(ws, body["assignee"])
        if "priority" in body:
            fields["priority"] = choice(body, "priority", PRIORITIES, None)
        if "due" in body:
            fields["due"] = day(body["due"], "due")
        if "repeat" in body:
            fields["repeat"] = choice(body, "repeat", REPEATS, None)
        old = self.task(ws, task_id)
        new = dict(old, **fields)
        if new["repeat"] != "none" and new["due"] is None:
            raise bad("a repeating task needs a `due` date")
        if old["status"] in ACTIVE and new["assignee"] is None:
            raise Problem(409, f"a task in {old['status']} needs an assignee")
        if old["status"] == "doing" and new["assignee"] != old["assignee"]:
            self._check_limit(ws, new["assignee"], task_id)
        self.store.emit({"type": "task.put", "task": new})
        self._log(ws, who["name"], "task.updated", task_id)
        return new

    def _check_limit(self, ws, assignee, task_id):
        doing = [t for t in self.store.tasks(ws["id"]) if t["assignee"] == assignee and t["status"] == "doing" and t["id"] != task_id]
        if len(doing) >= ws["wipLimit"]:
            raise Problem(409, f"{assignee} already has {len(doing)} tasks in doing (limit {ws['wipLimit']})")

    def move(self, who, ws, task_id, read_body):
        self.allow(who, ws, WRITERS, writes=True)
        body = read_body()
        to = choice(body, "status", STATUSES, None)
        reason = text(body, "reason", 1, 200) if to == "blocked" else None
        task = self.task(ws, task_id)
        if (task["status"], to) not in MOVES:
            raise Problem(409, f"cannot move a task from {task['status']} to {to}")
        if task["status"] == "done" and who["role"] != "owner":
            raise Problem(403, "only an owner can reopen a task")
        if to == "doing":
            if task["assignee"] is None:
                raise Problem(409, "a task needs an assignee before doing")
            self._check_limit(ws, task["assignee"], task_id)
        moved = dict(task, status=to, blockedReason=reason)
        self.store.emit({"type": "task.put", "task": moved})
        self._log(ws, who["name"], "task.status", task_id)
        follow = None
        if to == "done" and task["repeat"] != "none":
            follow = self._create(ws, {k: task[k] for k in ("title", "assignee", "priority", "repeat")} | {
                "status": "todo", "due": next_due(task["due"], task["repeat"]), "blockedReason": None}, who["name"])
        return moved, follow

    def delete_task(self, who, ws, task_id):
        self.allow(who, ws, ("owner",), writes=True)
        self.task(ws, task_id)
        self.store.emit({"type": "task.delete", "id": task_id})
        self._log(ws, who["name"], "task.deleted", task_id)

    def list_tasks(self, ws, status, assignee):
        if status is not None and status not in STATUSES:
            raise bad("`status` must be one of " + ", ".join(STATUSES))
        return [t for t in self.store.tasks(ws["id"])
                if (status is None or t["status"] == status) and (assignee is None or t["assignee"] == assignee)]

    # ---- reminders, import, activity
    def run_reminders(self, who, ws, read_body):
        self.allow(who, ws, WRITERS, writes=True)
        body = read_body()
        now = day(body.get("now"), "now")
        if now is None:
            raise bad("`now` is required")
        horizon = (date.fromisoformat(now) + timedelta(days=1)).isoformat()
        created = 0
        for t in self.store.tasks(ws["id"]):
            if t["status"] != "done" and t["due"] and t["due"] <= horizon and not self.store.notified(t["id"], t["due"]):
                note = {"id": self.store.next_id("notification"), "ws": ws["id"], "taskId": t["id"],
                        "assignee": t["assignee"], "due": t["due"]}
                self.store.emit({"type": "notification.add", "notification": note})
                created += 1
        return created

    def import_tasks(self, who, ws, read_body):
        self.allow(who, ws, WRITERS, writes=True)
        body = read_body()
        rows = body.get("tasks")
        if not isinstance(rows, list) or not 1 <= len(rows) <= 100:
            raise bad("`tasks` must be a list of 1 to 100 tasks")
        created, errors = [], []
        for i, row in enumerate(rows):
            try:
                created.append(self._create(ws, self._new_task(ws, row), who["name"])["id"])
            except Problem as p:
                errors.append({"index": i, "error": p.message})
        return created, errors

    def _log(self, ws, actor, action, task_id):
        entry = {"id": self.store.next_id("activity"), "ws": ws["id"], "actor": actor, "action": action, "taskId": task_id}
        self.store.emit({"type": "activity.add", "entry": entry})
