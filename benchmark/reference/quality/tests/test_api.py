"""The order of checks the spec documents (route, method, token, workspace, role/archived, body, task, rules), through Api.handle."""
import json, tempfile, unittest

from board.api import Api
from board.rules import Board
from board.store import Store


class ApiTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.api = Api(Board(Store(self.dir.name)))
        _, body = self.call("POST", "/workspaces", None, {"name": "P", "owner": "alice"})
        self.ws, self.owner = body["workspace"]["id"], "Bearer " + body["member"]["token"]
        _, viewer = self.call("POST", f"/workspaces/{self.ws}/members", self.owner, {"name": "vic", "role": "viewer"})
        self.viewer = "Bearer " + viewer["token"]

    def call(self, method, target, auth, body=None, raw=None):
        return self.api.handle(method, target, auth or "", raw if raw is not None else json.dumps(body).encode())

    def test_route_then_method_then_token(self):
        self.assertEqual(self.call("GET", "/nope", None)[0], 404)
        self.assertEqual(self.call("DELETE", "/workspaces", None)[0], 405)
        self.assertEqual(self.call("GET", f"/workspaces/{self.ws}", None)[0], 401)

    def test_unknown_workspace_before_bad_body(self):
        self.assertEqual(self.call("POST", "/workspaces/999/tasks", self.owner, raw=b"{nope")[0], 404)

    def test_role_before_bad_body(self):
        self.assertEqual(self.call("POST", f"/workspaces/{self.ws}/tasks", self.viewer, raw=b"{nope")[0], 403)

    def test_archived_before_bad_body(self):
        self.call("POST", f"/workspaces/{self.ws}/archive", self.owner, raw=b"")
        self.assertEqual(self.call("POST", f"/workspaces/{self.ws}/tasks", self.owner, raw=b"{nope")[0], 409)

    def test_bad_body_before_unknown_task(self):
        self.assertEqual(self.call("PATCH", f"/workspaces/{self.ws}/tasks/999", self.owner, {"priority": "x"})[0], 400)


if __name__ == "__main__":
    unittest.main()
