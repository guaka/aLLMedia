"""Retry a GitHub-hosted runner allocation failure once, never a test failure."""
import json
import os
from pathlib import Path
import subprocess


def api(path, method="GET"):
    endpoint = f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"
    data = subprocess.check_output(["gh", "api", endpoint, "--method", method])
    return json.loads(data) if data else None


def retry(run):
    if (run["run_attempt"] != 1 or run["conclusion"] != "failure"
            or run["path"] not in (".github/workflows/ci.yml", ".github/workflows/codeql.yml")):
        return
    path = f"actions/runs/{run['id']}"
    page = api(f"{path}/attempts/1/jobs?per_page=100")
    if len(page["jobs"]) != page["total_count"]:
        return
    failed = [job for job in page["jobs"] if job["conclusion"] not in ("success", "skipped")]
    if len(failed) != 1:
        return
    job = failed[0]
    if job["conclusion"] != "cancelled" or job["runner_id"] != 0 or job["steps"]:
        return
    annotations = api(f"check-runs/{job['id']}/annotations")
    if not any(a["annotation_level"] == "failure" and
               a["message"].startswith("The job was not acquired by Runner of type hosted")
               for a in annotations):
        return
    if run["event"] == "pull_request":
        if len(run["pull_requests"]) != 1:
            return
        pr = api(f"pulls/{run['pull_requests'][0]['number']}")
        if pr["state"] != "open" or pr["head"]["sha"] != run["head_sha"]:
            return
    elif run["event"] != "push" or api("commits/main")["sha"] != run["head_sha"]:
        return
    # A maintainer may already have retried this run.
    current = api(path)
    if current["run_attempt"] == 1 and current["conclusion"] == "failure":
        print(f"Retrying unassigned job {job['id']} in run {run['id']}")
        api(f"actions/jobs/{job['id']}/rerun", "POST")


if __name__ == "__main__":
    retry(json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())["workflow_run"])
