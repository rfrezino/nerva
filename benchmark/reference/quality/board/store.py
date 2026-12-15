"""State of the board, kept as an append-only event log with a snapshot every 50 events.
The rules never see files: they read through the query methods and record changes with `emit`."""
import json
import os

SNAPSHOT_EVERY = 50
KINDS = ("workspace", "task", "notification", "activity")


def empty():
    return {"seq": 0, "last": {k: 0 for k in KINDS}, "workspaces": {}, "members": {}, "tasks": {},
            "notifications": [], "activity": []}


def apply(state, event):
    """Replays one event onto the state. Pure: the same events always give the same state."""
    t = event["type"]
    if t == "workspace.put":
        ws = event["workspace"]
        state["workspaces"][str(ws["id"])] = ws
        bump(state, "workspace", ws["id"])
    elif t == "member.put":
        state["members"][event["member"]["token"]] = event["member"]
    elif t == "task.put":
        task = event["task"]
        state["tasks"][str(task["id"])] = task
        bump(state, "task", task["id"])
    elif t == "task.delete":
        state["tasks"].pop(str(event["id"]), None)
    elif t == "notification.add":
        state["notifications"].append(event["notification"])
        bump(state, "notification", event["notification"]["id"])
    elif t == "activity.add":
        state["activity"].append(event["entry"])
        bump(state, "activity", event["entry"]["id"])
    else:
        raise ValueError(f"unknown event type {t}")
    state["seq"] = event["seq"]


def bump(state, kind, used_id):
    state["last"][kind] = max(state["last"][kind], used_id)


class Store:
    def __init__(self, data_dir):
        self.dir = data_dir
        os.makedirs(data_dir, exist_ok=True)
        self.log_path = os.path.join(data_dir, "events.log")
        self.snap_path = os.path.join(data_dir, "snapshot.json")
        self.state = self._load()

    def _load(self):
        state = empty()
        if os.path.exists(self.snap_path):
            with open(self.snap_path) as f:
                state = json.load(f)
        if os.path.exists(self.log_path):
            with open(self.log_path) as f:
                for line in f:
                    if line.strip():
                        event = json.loads(line)
                        if event["seq"] > state["seq"]:
                            apply(state, event)
        return state

    def emit(self, event):
        event = dict(event, seq=self.state["seq"] + 1)
        with open(self.log_path, "a") as f:
            f.write(json.dumps(event, separators=(",", ":")) + "\n")
            f.flush()
            os.fsync(f.fileno())
        apply(self.state, event)
        if event["seq"] % SNAPSHOT_EVERY == 0:
            tmp = self.snap_path + ".tmp"
            with open(tmp, "w") as f:
                json.dump(self.state, f)
            os.replace(tmp, self.snap_path)

    # ---- queries
    def next_id(self, kind):
        return self.state["last"][kind] + 1

    def workspace(self, ws_id):
        return self.state["workspaces"].get(str(ws_id))

    def member_by_token(self, token):
        return self.state["members"].get(token)

    def member(self, ws_id, name):
        return next((m for m in self.state["members"].values() if m["ws"] == ws_id and m["name"] == name), None)

    def members(self, ws_id):
        return [m for m in self.state["members"].values() if m["ws"] == ws_id]

    def task(self, task_id):
        return self.state["tasks"].get(str(task_id))

    def tasks(self, ws_id):
        return sorted((t for t in self.state["tasks"].values() if t["ws"] == ws_id), key=lambda t: t["id"])

    def notified(self, task_id, due):
        return any(n["taskId"] == task_id and n["due"] == due for n in self.state["notifications"])

    def notifications(self, ws_id):
        return [n for n in self.state["notifications"] if n["ws"] == ws_id]

    def activity(self, ws_id):
        return [a for a in self.state["activity"] if a["ws"] == ws_id]
