import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import ci_comment as ci


class Report(unittest.TestCase):
    run_data = dict(id=11, event="pull_request", conclusion="success", head_sha="abcdef123",
                    head_branch="feature", head_repository={"id": 42}, html_url="https://github.com/run")
    pr = dict(number=7, state="open", head=dict(sha="abcdef123", ref="feature", repo={"id": 42}))
    jobs = [{"name": "Line coverage 98.30%", "conclusion": "success"},
            {"name": ci.MAC, "steps": [{"name": "macOS end-to-end", "conclusion": "failure"}]}]

    @patch.object(ci, "api")
    def test_create(self, api):
        fake = {"user": {"login": "contributor"}, "body": ci.MARKER}
        api.side_effect = [[self.pr], {"jobs": self.jobs}, [fake], {}]
        ci.publish(dict(self.run_data, conclusion="failure"))
        path, method, body = api.call_args.args
        self.assertEqual((path, method), ("issues/7/comments", "POST"))
        self.assertIn("98.30%", body)
        self.assertIn("macOS end-to-end | Failed", body)
        self.assertIn("CI: Failed", body)

    @patch.object(ci, "api")
    def test_update(self, api):
        old = {"user": {"login": "github-actions[bot]"}, "id": 99, "body": ci.MARKER}
        api.side_effect = [[self.pr], {"jobs": []}, [old], {}]
        ci.publish(self.run_data)
        path, method, body = api.call_args.args
        self.assertEqual((path, method), ("issues/comments/99", "PATCH"))
        self.assertIn("Unavailable", body)
        self.assertIn("Not run", body)

    @patch.object(ci, "api")
    def test_skip(self, api):
        ci.publish(dict(self.run_data, event="push"))
        ci.publish(dict(self.run_data, conclusion="cancelled"))
        api.assert_not_called()
        api.return_value = [self.pr]
        ci.publish(dict(self.run_data, head_sha="old"))
        api.assert_called_once_with("commits/old/pulls")


if __name__ == "__main__":
    unittest.main()
