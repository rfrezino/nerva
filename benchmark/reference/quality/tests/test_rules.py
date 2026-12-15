"""Business rules of the board, tested without HTTP. Run: python3 -m unittest (from reference/quality)."""
import tempfile, unittest

from board.rules import Board, Problem, next_due
from board.store import Store


class BoardTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.board = Board(Store(self.dir.name))
        self.ws, self.alice = self.board.create_workspace({"name": "Platform", "owner": "alice"})
        self.bob = self.board.add_member(self.alice, self.ws, {"name": "bob", "role": "member"})
        self.vic = self.board.add_member(self.alice, self.ws, {"name": "vic", "role": "viewer"})

    def status(self, err):
        with self.assertRaises(Problem) as c:
            err()
        return c.exception.status

    def doing(self, who, **body):
        t = self.board.create_task(who, self.ws, {"title": "t", "assignee": who["name"], **body})
        self.board.move(who, self.ws, t["id"], {"status": "doing"})
        return t

    def test_viewer_cannot_write(self):
        self.assertEqual(self.status(lambda: self.board.create_task(self.vic, self.ws, {"title": "x"})), 403)

    def test_doing_needs_an_assignee(self):
        t = self.board.create_task(self.bob, self.ws, {"title": "x"})
        self.assertEqual(self.status(lambda: self.board.move(self.bob, self.ws, t["id"], {"status": "doing"})), 409)

    def test_wip_limit_counts_doing_only(self):
        self.board.update_workspace(self.alice, self.ws, {"wipLimit": 1})
        self.ws = self.board.workspace(self.ws["id"])
        first = self.doing(self.bob)
        second = self.board.create_task(self.bob, self.ws, {"title": "t", "assignee": "bob"})
        self.assertEqual(self.status(lambda: self.board.move(self.bob, self.ws, second["id"], {"status": "doing"})), 409)
        self.board.move(self.bob, self.ws, first["id"], {"status": "blocked", "reason": "vendor"})
        self.board.move(self.bob, self.ws, second["id"], {"status": "doing"})

    def test_only_an_owner_reopens(self):
        t = self.doing(self.bob)
        self.board.move(self.bob, self.ws, t["id"], {"status": "done"})
        self.assertEqual(self.status(lambda: self.board.move(self.bob, self.ws, t["id"], {"status": "todo"})), 403)
        self.board.move(self.alice, self.ws, t["id"], {"status": "todo"})

    def test_repeat_creates_the_next_task(self):
        t = self.doing(self.bob, due="2028-02-26", repeat="weekly")
        _, follow = self.board.move(self.bob, self.ws, t["id"], {"status": "done"})
        self.assertEqual((follow["due"], follow["status"], follow["createdBy"]), ("2028-03-04", "todo", "bob"))

    def test_next_due_crosses_months_and_years(self):
        self.assertEqual(next_due("2027-12-31", "daily"), "2028-01-01")
        self.assertEqual(next_due("2027-02-26", "weekly"), "2027-03-05")

    def test_reminders_once_per_due_date(self):
        self.board.create_task(self.bob, self.ws, {"title": "t", "due": "2027-05-11"})
        self.board.create_task(self.bob, self.ws, {"title": "later", "due": "2027-05-12"})
        self.assertEqual(self.board.run_reminders(self.bob, self.ws, {"now": "2027-05-10"}), 1)
        self.assertEqual(self.board.run_reminders(self.bob, self.ws, {"now": "2027-05-10"}), 0)

    def test_archived_workspace_is_read_only(self):
        self.ws = self.board.set_archived(self.alice, self.ws, True)
        self.assertEqual(self.status(lambda: self.board.create_task(self.bob, self.ws, {"title": "x"})), 409)
        self.assertEqual(self.board.list_tasks(self.ws, None, None), [])

    def test_import_keeps_valid_rows(self):
        created, errors = self.board.import_tasks(self.bob, self.ws, {"tasks": [{"title": "a"}, {"title": ""}, {"title": "c"}]})
        self.assertEqual((len(created), [e["index"] for e in errors]), (2, [1]))

    def test_state_is_rebuilt_from_snapshot_and_log(self):
        for i in range(60):
            self.board.create_task(self.bob, self.ws, {"title": f"t{i}"})
        again = Board(Store(self.dir.name))
        self.assertEqual(again.list_tasks(self.ws, None, None), self.board.list_tasks(self.ws, None, None))
        self.assertEqual(again.caller(self.bob["token"])["name"], "bob")


if __name__ == "__main__":
    unittest.main()
