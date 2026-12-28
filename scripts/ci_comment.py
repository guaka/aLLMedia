"""Publish one summary per PR from GitHub Actions job metadata."""
import json
import os
from pathlib import Path
import re
import subprocess


MARKER = "<!-- allmedia-ci -->"
MAC = "macOS Apple Silicon and Intel"


def api(path, method="GET", body=None):
    endpoint = f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"
    cmd = ["gh", "api", endpoint, "--method", method]
    if body is not None:
        cmd += ["--input", "-"]
    result = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True,
                            input=json.dumps({"body": body}) if body is not None else None)
    return json.loads(result.stdout)


def summary(run, jobs):
    by_name = {job["name"]: job for job in jobs}
    steps = {step["name"]: step for step in by_name.get(MAC, {}).get("steps", [])}
    percent = "Unavailable"
    for name, job in by_name.items():
        match = re.fullmatch(r"Line coverage (\d{1,3}\.\d{2}%)", name)
        if match and job["conclusion"] == "success":
            percent = match[1]
    labels = {"success": "Passed", "failure": "Failed", "cancelled": "Cancelled",
              "skipped": "Skipped", "timed_out": "Timed out"}

    def status(check):
        return labels.get((check or {}).get("conclusion"), "Not run")

    url = run["html_url"]
    return "\n".join([
        MARKER, f"### CI: {status(run)} · `{run['head_sha'][:8]}`", "",
        "| Check | Result |", "| --- | --- |",
        f"| [Line coverage]({url}#summary) | **{percent}** |",
        f"| macOS end-to-end | {status(steps.get('macOS end-to-end'))} |",
        f"| Linux Rust tests | {status(by_name.get('Rust core'))} |",
        f"| macOS Rust and native tests | {status(steps.get('Rust and native tests'))} |",
        f"| Packaged app verification | {status(steps.get('Check the packaged app'))} |",
        "", f"[Run details and logs]({url})",
    ])


def publish(run):
    if run["event"] != "pull_request" or run["conclusion"] == "cancelled":
        return
    sha = run["head_sha"]
    # Fork runs can have an empty workflow_run.pull_requests list.
    pulls = api(f"commits/{sha}/pulls")
    for pr in pulls:
        if (pr["state"] != "open" or pr["head"]["sha"] != sha
                or pr["head"]["ref"] != run["head_branch"]
                or pr["head"]["repo"]["id"] != run["head_repository"]["id"]):
            continue
        number = pr["number"]
        jobs = api(f"actions/runs/{run['id']}/jobs?per_page=100")["jobs"]
        body = summary(run, jobs)
        page = 1
        while True:
            comments = api(f"issues/{number}/comments?per_page=100&page={page}")
            old = next((c for c in comments if c["user"]["login"] == "github-actions[bot]"
                        and c["body"].startswith(MARKER)), None)
            if old or len(comments) < 100:
                break
            page += 1
        if old:
            api(f"issues/comments/{old['id']}", "PATCH", body)
        else:
            api(f"issues/{number}/comments", "POST", body)


if __name__ == "__main__":
    publish(json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())["workflow_run"])
