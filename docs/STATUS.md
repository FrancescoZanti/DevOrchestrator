# Release status

## Unreleased

### Local Linux preview and recording

- Built from `07c12a7` on RHEL 10 x86-64 with `sh deploy/package-linux.sh`. The archive is local only.
- Extracted into a fresh directory and started with an empty environment except for a temporary HOME and system PATH. Rust, Cargo, Node and npm were unavailable on that path. Health passed on 127.0.0.1:34192. Projects returned 401 before sign-in. Chromium unlocked the bundled dashboard in Manual mode. Token and database modes were 0600.
- Recorded the [36-second demo](demo.mp4) with simulated providers and an actual Podman test. Verified the new sample branch contained `value = 2` and the clean checkout remained on main. FFmpeg decoded the complete MP4 and GIF.
- README development checks passed, including 13 Rust tests, Clippy, formatting, lint and the frontend build. Both execution and delivery integration fixtures passed.

Next, test the archive on a second Linux distribution before considering public distribution.

### Private mobile access

Private Tailscale access and an Italian simple dashboard are available. Two real Codex and Copilot workflows produced the compact header and phone guide on isolated branches. Both passed offline checks. The operator verified HTTPS health from an iPhone. Chromium covered responsive layouts, view switching and simulated submission.

Next, validate the full approval flow on physical iOS and Android devices and simplify the advanced diff review.
## 1.0.0

The Linux release includes project and task management, status filters, optional coding CLI providers, a persistent queue, approvals, cancellation, timeouts, SSE, resource metrics, SSH access and a systemd user unit.

The delivery workflow plans ordered steps, applies generated text patches in a separate Git worktree, collects a second provider review and runs offline checks. The operator can inspect the diff and approve creation of a local branch. The original checkout stays on its current branch. There is no automatic merge or push.

## Validation

- Local release builds on RHEL 10 x86-64. Rust tests, frontend checks and fixture-backed API tests cover the main workflow.
- Live CLI checks used isolated directories with synthetic prompts. The full change workflow used simulated model output, real Git, rootless Podman and a Python project. It also checked a restored SQLite snapshot.
- Chromium checks use a local server. Remote access uses SSH forwarding. No third-party relay is required.

## First-run verification — 2026-12-12

RHEL 10.0 x86-64, Node 22.24.0, Cargo 1.100.1, headless Chromium.
The public path builds the v1.0.0 source tag. The separate development
check used a local clone of main plus the recovered run-6 documentation
and local corrections. Both bases resolved to
`8c57c7b4d1f7950b7fb9e69698e414a736ea35e1`. The candidate came from
`05cefa9446eeb53b70e4a130b5979fca2734e395`. Run-5's report was excluded.
The status results were written after testing.

Both temporary builds ran `target/debug/devorchestrator` from their own
checkout with `web/dist` served on loopback. Paths under
`/tmp/devverify.dKPVjONZ/` were `tmp.2mpVXCkPji/app` for the release
and `dev/app` for development.

| Step | Release | Candidate |
| --- | --- | --- |
| Build frontend and locked Rust binary | PASS | PASS |
| Start on 34192 and wait for health HTTP 200 | PASS | PASS |
| Dashboard HTTP 200 and HTML matches web/dist | PASS | PASS |
| HOME token and working-directory SQLite both 0600, XDG override ignored | PASS | PASS |
| Unlock in Chromium and confirm Manual mode | PASS | PASS |
| Register Sample Git repository and open Tasks | PASS | PASS |
| Add a welcome line, refresh and confirm To do | PASS | PASS |
| Lock, stop and confirm persisted task in disposable database | PASS | PASS |

The first release browser selector timed out. Scoping the selector to
the run queue confirmed Manual mode and the full flow passed.
Playwright read the disposable token directly into the password field.
No clipboard or external provider was used.

### Commands and checks

- PASS — `git status -sb`, `git worktree list`, `git stash list`, `git branch -avv`, `git diff HEAD 05cefa9 -- README.md docs`, `git apply --check` and `git apply` on the recovered patch.
- PASS — Release used both Bash blocks in the [quickstart](../README.md#reproduce-the-v100-source-demo), including the public shallow tag clone. Verified with `git rev-parse HEAD`.
- PASS — Candidate used `git clone --no-local . "$T/dev/app"` and `git apply "$T/final.patch"` including the new DEMO file. Ran the same build, sample initialization, launch and health commands with the separate demo root. Compared README and DEMO with `cmp`.
- PASS — `bash "$T/health"` and `node "$T/ui.mjs" "$demo"` ran the health loop and temporary Playwright checks for each install. Python sqlite3 verified the saved project path, title and status after shutdown.
- PASS — [Development checks](../README.md#development-checks) in the disposable candidate, including 11 Rust tests, and `python3 -B tests/execution.py`.
- PASS — [Delivery commands](DEMO.md#preparation) with the full local Python 3.13 Alpine image ID, simulated providers, rootless Podman, branch and restore checks.
- NOT RUN — Installed service, live providers and recording the assisted demo were outside this first-run check.

## Limits and next steps

The default check image supports Python. Rust and Node projects require suitable preloaded toolchains and offline dependencies. Alerts work while the dashboard is open. Backups protect the database, not Git objects or repository contents. Review and archive changes before Git garbage collection. Authentication is designed for a single operator.

Next, test recovery after an unattended reboot on an isolated installation.
