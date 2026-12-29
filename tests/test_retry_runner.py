import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import retry_runner as runner


class Retry(unittest.TestCase):
    run_data = dict(id=11, event="pull_request", conclusion="failure", run_attempt=1,
                    head_sha="current", pull_requests=[{"number": 43}], path=".github/workflows/ci.yml")
    job = dict(id=12, conclusion="cancelled", steps=[], runner_id=0)
    annotations = [dict(annotation_level="failure",
                        message="The job was not acquired by Runner of type hosted even after multiple attempts")]

    def exercise(self, jobs=None, annotations=None, sha="current", state="open", attempt=1, **overrides):
        jobs = jobs or [self.job]
        responses = {
            "actions/runs/11/attempts/1/jobs?per_page=100": dict(jobs=jobs, total_count=len(jobs)),
            "check-runs/12/annotations": self.annotations if annotations is None else annotations,
            "pulls/43": dict(state=state, head=dict(sha=sha)),
            "commits/main": dict(sha=sha),
            "actions/runs/11": dict(self.run_data, run_attempt=attempt),
        }
        with patch.object(runner, "api", side_effect=lambda path, method="GET": responses.get(path)) as api:
            runner.retry(dict(self.run_data, **overrides))
            return [call.args for call in api.call_args_list if len(call.args) > 1]

    def test_capacity_only(self):
        for event in ("push", "pull_request"):
            self.assertEqual(self.exercise(event=event), [("actions/jobs/12/rerun", "POST")])

    def test_do_not_retry(self):
        for change in (dict(annotations=[]), dict(sha="old"), dict(state="closed"),
                       dict(run_attempt=2), dict(attempt=2), dict(conclusion="cancelled"),
                       dict(event="workflow_dispatch"), dict(path="other.yml"),
                       dict(jobs=[dict(self.job, runner_id=5)]), dict(jobs=[dict(self.job, steps=[{}])]),
                       dict(jobs=[self.job, dict(conclusion="failure")])):
            with self.subTest(change=change):
                self.assertEqual(self.exercise(**change), [])


if __name__ == "__main__":
    unittest.main()
