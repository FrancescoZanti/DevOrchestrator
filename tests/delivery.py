"""End-to-end checks with simulated model output, real Git and rootless Podman."""
import json
import os
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path
from execution import api, create, decide, wait_for, TOKEN, SERVER


def verify(root):
    repo = root/"sample"
    repo.mkdir()
    def git(*args):
        return subprocess.check_output(["git", "-c", "user.name=Tests", "-c",
            "user.email=tests@localhost", *args], cwd=repo, text=True).strip()
    git("init", "-q", "-b", "main")
    (repo/"sample.py").write_text("value = 1\n")
    (repo/"test_sample.py").write_text("import unittest, sample\nclass Check(unittest.TestCase):\n def test_value(self): self.assertEqual(sample.value,2)\n")
    git("add", "sample.py", "test_sample.py")
    git("commit", "-qm", "Base")
    api("projects",dict(name="Example",path=str(repo)),201)
    task=create(1,"Change the value")
    def submit(kind):
        run=api("runs",dict(task_id=task,kind=kind,provider="codex"),201)
        decide(run["id"])
        for _ in range(120):
            result=api("runs")[0]
            if result["finished_at"]:
                assert result["state"]=="succeeded",(result,api(f"runs/{run['id']}/events")[-1200:])
                return run["id"]
            time.sleep(.2)
        raise TimeoutError()
    submit("plan")
    steps=api("projects/1/tasks")
    assert len(steps)==3 and steps[0]["prerequisite"]==steps[1]["id"]
    blocked=api("runs",dict(task_id=steps[0]["id"]),201)["id"]
    decide(blocked)
    time.sleep(.7)
    wait_for(blocked,"queued")
    decide(blocked,"cancel")
    run=submit("change")
    change=api("changes")[0]
    assert "+value = 2" in change["patch"] and change["review"]=="Checked"
    api(f"changes/{run}",dict(confirm=True,tree="stale",accept=True),409)
    api(f"changes/{run}",dict(confirm=True,tree=change["tree"],accept=True),204)
    assert git("show",f"devorchestrator/run-{run}:sample.py")=="value = 2"
    assert git("branch","--show-current")=="main" and git("status","--porcelain")==""
    assert (repo/"sample.py").read_text()=="value = 1\n"
    assert git("worktree","list","--porcelain").count("worktree ")==1
    assert api("history")
    backup = Path("deploy/backup.py").resolve()
    db=root/"devorchestrator.sqlite"
    saved=subprocess.check_output(["python3",backup,"--db",db],text=True).strip()
    target=root/"restored.sqlite"
    subprocess.run(["python3",backup,"--db",target,"--restore",saved,"--confirm-offline"],check=True)
    with sqlite3.connect(target) as copy:
        assert copy.execute("select decision from changes").fetchone()==("accepted",)


if __name__=="__main__":
    with tempfile.TemporaryDirectory() as tmp:
        folder=Path(tmp)
        fixture=folder/"fixture"
        fixture.write_text(r'''#!/usr/bin/python3
import sys,json
text=sys.stdin.read()
if "exec" in sys.argv:
    if text.startswith("Break"):
        value='["First","Second"]'
    else:
        value="diff --git a/sample.py b/sample.py\n--- a/sample.py\n+++ b/sample.py\n@@ -1 +1 @@\n-value = 1\n+value = 2\n"
    print(json.dumps({"type":"item.completed","item":{"type":"agent_message","text":value}}))
else:
    assert "+value = 2" in text
    print(json.dumps({"type":"assistant.message","data":{"content":"Checked"}}))
''')
        fixture.chmod(0o700)
        proc=subprocess.Popen([SERVER],cwd=folder,env={**os.environ,
          "DEVORCH_PORT":"34191","DEVORCH_TOKEN":TOKEN,"DEVORCH_ROOT":str(folder),
          "DEVORCH_CODEX":str(fixture),"DEVORCH_COPILOT":str(fixture),
          "DEVORCH_CHECK_IMAGE":os.environ["DEVORCH_CHECK_IMAGE"],"DEVORCH_TIMEOUT":"20"})
        try:
            time.sleep(.5)
            assert proc.poll() is None
            verify(folder)
        finally:
            proc.terminate()
            proc.wait(timeout=10)
        print("Plan, dependencies, isolated patch, review, checks, approval, branch and restore passed")
