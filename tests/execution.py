"""Loopback integration test using a disposable database and a stand-in CLI."""
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile
import time
from urllib.request import Request, urlopen
from urllib.error import HTTPError

SERVER = Path("target/debug/devorchestrator").resolve()
TOKEN = secrets.token_hex(32)


def api(path, body=None, expected=200, method=None):
    request = Request("http://127.0.0.1:34191/api/" + path,
                      data=None if body is None else json.dumps(body).encode(),
                      headers={"Authorization": "Bearer " + TOKEN,
                               "Content-Type": "application/json"}, method=method)
    try:
        response = urlopen(request, timeout=8)
    except HTTPError as error:
        response = error
    with response:
        payload = response.read()
        assert response.status == expected, (path, response.status, payload)
        if response.headers.get_content_type() == "application/json":
            return json.loads(payload)
        return payload


def wait_for(run, state):
    for _ in range(100):
        current = next(r for r in api("runs") if r["id"] == run)
        if current["state"] == state:
            return current
        time.sleep(0.08)
    raise AssertionError((state, current))


def create(project, title):
    task = api(f"projects/{project}/tasks", dict(title=title, description="test", status="todo"), 201)
    return task["id"]


def submit(task):
    return api("runs", {"task_id": task}, 201)["id"]


def decide(run, action="approve", expected=204):
    api(f"runs/{run}/{action}", {"confirm": True}, expected)


def start(root):
    process = subprocess.Popen([SERVER], cwd=root, env={
        **os.environ, "DEVORCH_PORT":"34191", "DEVORCH_TOKEN": TOKEN, "DEVORCH_ROOT": str(root),
        "DEVORCH_CODEX": str(root / "fixture"), "DEVORCH_TIMEOUT": "3",
        "DEVORCH_WORKERS": "2", "DEVORCH_AUTONOMOUS":"1",
        "DEVORCH_COPILOT":str(root / "fixture")})
    time.sleep(0.6)
    assert process.poll() is None
    return process


def verify(root):
    for name in ("a", "b"):
        (root / name).mkdir()
        api("projects", dict(name=name, path=str(root / name)), 201)
    api("projects", dict(name="outside", path="/"), 201)
    api("runs", {"task_id": create(3, "outside")}, 400)
    assert api("metrics")["providers"] == ["codex", "copilot"]
    api("projects/3/git",expected=403)
    assert not api("projects/1/git")["repository"]
    subprocess.run(["git","init","-q","-b","smoke",str(root/"a")],check=True)
    (root/"a"/"sample").write_text("unchanged")
    status=api("projects/1/git")
    assert status["branch"]=="smoke" and status["changed"]==1
    task=create(2,"automated")
    payload=dict(task_id=task,mode="autonomous",provider="copilot",approved_path=str(root/"b"))
    api("runs",payload,403)
    payload["approved_prompt"]="automated\n\ntest"
    approved=api("runs",payload,201)
    assert approved["state"]=="queued"
    completed=wait_for(approved["id"],"succeeded")
    assert json.loads(completed["usage_json"])["premiumRequests"]==1
    activity=api("activity")
    assert activity["version"]==1 and "prompt" not in activity["runs"][0]
    api("runs",dict(task_id=task,provider="unknown"),400)
    first = create(1, "original")
    stale = submit(first)
    api("runs", {"task_id": first}, 409)
    api(f"projects/1/tasks/{first}", dict(title="changed", description="", status="todo"), method="PUT")
    decide(stale, expected=409)
    decide(stale, "reject")
    wait_for(stale, "rejected")
    assert not (root / "a" / "started").exists()
    slow = submit(create(1, "slow"))
    second = submit(create(1, "literal ; echo $HOME"))
    parallel = submit(create(2, "slow"))
    decide(slow)
    wait_for(slow, "running")
    decide(second)
    decide(parallel)
    wait_for(parallel, "running")
    wait_for(second, "queued")
    api("projects/1", dict(confirm=True, delete_tasks=True, name="a", path=str(root/"a")), 409, "DELETE")
    decide(slow, "cancel")
    wait_for(slow, "cancelled")
    wait_for(second, "succeeded")
    log = api(f"runs/{second}/events")
    assert b"literal ; echo $HOME" in log and b"stderr" in log and b"complete" in log
    wait_for(parallel, "timed_out")
    failed = submit(create(2, "fail"))
    decide(failed)
    assert wait_for(failed, "failed")["exit_code"] == 7
    return submit(first)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        fixture = root / "fixture"
        fixture.write_text("""#!/usr/bin/python3
import sys, os, time
assert 'DEVORCH_TOKEN' not in os.environ
if '--available-tools=view' in sys.argv:
    assert '--deny-tool=shell' in sys.argv and '--deny-tool=write' in sys.argv and '-p' not in sys.argv
    assert sys.stdin.read() == 'automated\\n\\ntest'
    print('{"type":"result","usage":{"premiumRequests":1}}')
    sys.exit(0)
assert sys.argv[1:] == ['exec','--sandbox','read-only','--ephemeral','--ignore-user-config','--color','never','--json','-']
prompt = sys.stdin.read()
open('started','a').close()
print(prompt, flush=True)
print('fixture stderr', file=sys.stderr)
if prompt.startswith('slow'): time.sleep(15)
if prompt.startswith('fail'): sys.exit(7)
""")
        fixture.chmod(0o700)
        database = root / "devorchestrator.sqlite"
        database.touch()
        database.chmod(0o644)
        proc = start(root)
        try:
            assert database.stat().st_mode & 0o777 == 0o600
            pending = verify(root)
        finally:
            proc.terminate()
            proc.wait(timeout=10)
        database = root / "devorchestrator.sqlite"
        database.touch()
        database.chmod(0o644)
        proc = start(root)
        try:
            wait_for(pending, "interrupted")
        finally:
            proc.terminate()
            proc.wait(timeout=10)
        print("Execution integration checks passed")
