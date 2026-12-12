# DevOrchestrator

Track coding tasks, review tested changes and approve a local Git branch from one self-hosted dashboard.

[![Watch the 36-second demo with simulated provider responses](docs/demo.gif)](docs/demo.mp4)

[Watch the full MP4](docs/demo.mp4) · [How the demo works](docs/DEMO.md)

Manual mode needs no API keys or subscriptions. Optional assisted workflows use your local Codex and GitHub Copilot CLIs. You decide which changes become local branches.

## Quickstart on Linux

This local preview is for Linux x86-64. It includes the dashboard and server. It was tested on RHEL 10 with no Rust or Node tools on the runtime path. Use a private directory on the browser host and leave loopback port 34192 free.

1. **Download** the supplied `devorchestrator-linux-x86_64.tar.gz` attachment. This preview has no public download. In this workspace the archive is in `dist/`.
2. **Extract** it in a fresh directory with `tar -xzf devorchestrator-linux-x86_64.tar.gz`.
3. **Start** it with `./devorchestrator-linux-x86_64/start`. Wait for the listening message and a successful `curl -fsS http://127.0.0.1:34192/api/health` in another terminal. Open [the dashboard](http://127.0.0.1:34192/).

Open the printed token file privately. Paste its contents into **Chiave di accesso locale** and select **Accedi**. Choose **Avanzate →** for the English dashboard. Under Projects, register a trusted local folder using its absolute path. Select **Tasks**, enter a title, then choose **Add task** and **Refresh tasks**.

The launcher starts in Manual mode with provider and private network settings cleared. It keeps the database and token under `~/.local/share/devorchestrator-demo/` across restarts. Stop it with Ctrl+C. The installed service normally uses port 3000 and separate data. The recorded assisted workflow requires additional tools.

## Build from source

To rebuild the local package from this checkout, run `sh deploy/package-linux.sh` from the repository root on Linux x86-64. It uses the prerequisites below and writes the archive to `dist/`.

### Reproduce the v1.0.0 source demo

This quickstart builds a temporary copy from the published `v1.0.0` source for a Manual mode demo on the browser host. Leave any installed service running. The demo uses a separate database, token and loopback port 34192. The installed dashboard normally uses port 3000.

Use Bash, Git, curl, a browser, stable Rust with Cargo, a C toolchain for bundled SQLite, Node.js 22.13 or later on the 22.x line and npm. Start with port 34192 free and no Cargo target-directory override.

```bash
(
  set -euo pipefail
  umask 077
  demo=$(mktemp -d)
  git clone --depth 1 --branch v1.0.0 https://github.com/FrancescoZanti/DevOrchestrator.git "$demo/app"
  cd "$demo/app"
  (cd web && npm ci && npm run build)
  cargo build --locked
  git init -q "$demo/sample"
  printf '# Sample\n' > "$demo/sample/README.md"
  git -C "$demo/sample" add README.md
  git -C "$demo/sample" -c user.name=Demo -c user.email=demo@example.org commit -qm Initial
  printf 'Demo directory: %s\nProject path: %s/sample\nToken file: %s/.config/devorchestrator/token\n' "$demo" "$demo" "$demo"
  unset DEVORCH_TOKEN DEVORCH_CODEX DEVORCH_COPILOT DEVORCH_ROOT
  HOME="$demo" XDG_CONFIG_HOME="$demo/xdg" \
    DEVORCH_WEB="$PWD/web/dist" DEVORCH_PORT=34192 \
    ./target/debug/devorchestrator
)
```

Wait until the first terminal prints the project path and starts the server. Keep that terminal open. In a second Bash terminal, wait for the health check. If it fails or the server exits, stop here and inspect the server terminal.

```bash
(
  for attempt in {1..30}; do
    code=$(curl --noproxy '*' -s --max-time 1 -o /dev/null -w '%{http_code}' http://127.0.0.1:34192/api/health)
    if [ "$code" = 200 ]; then
      echo 'Dashboard ready (HTTP 200)'
      exit 0
    fi
    sleep 1
  done
  exit 1
)
```

1. After HTTP 200, open [the demo dashboard](http://127.0.0.1:34192/). Open the printed token file in a private local editor. Paste its contents into the dashboard and select **Unlock dashboard**.
2. Leave **Mode** on **Manual**. Under Projects, enter `Sample` and the printed absolute project path. Select **Register project**.
3. Open **Tasks** on Sample. In **Title**, enter `Add a welcome line`, leave **To do** selected and select **Add task**.
4. Select **Refresh tasks** and confirm that `Add a welcome line` remains visible as **To do**.

Lock the dashboard, clear the clipboard and press Ctrl+C in the server terminal. After the process exits, remove only the printed demo directory. Keep tokens out of logs, URLs, screenshots and issues.

The server loads dashboard assets from `DEVORCH_WEB` and binds to `127.0.0.1` on `DEVORCH_PORT`. It creates `devorchestrator.sqlite` in the working directory with mode `0600`. Without `DEVORCH_TOKEN`, it creates `$HOME/.config/devorchestrator/token` with mode `0600` subject to the umask. It ignores `XDG_CONFIG_HOME` for this path and rejects existing token files with group or other permissions.

See [Manual tasks](#manual-tasks), the [recorded demo](docs/DEMO.md) and [verification status](docs/STATUS.md). [Report first-run feedback in Issues](https://github.com/FrancescoZanti/DevOrchestrator/issues) with the last successful step and any redacted error message.

## From task to branch

1. Register a trusted local Git repository and add a task. Choose Manual to track work without a provider, or Assisted to select a workflow.
2. **Plan ordered tasks** asks the selected provider for 2–10 steps. Approve the request, then refresh Tasks. A planned step waits for the previous task to be marked Done. Use After run to add a separate execution prerequisite within the same project.
3. **Review** requests read-only feedback. **Codex patch + Copilot review** sends the approved task to Codex for a text diff, applies it to a detached worktree at HEAD, sends the patch to Copilot and runs checks in rootless Podman without network access. The project needs an existing commit. Uncommitted edits are excluded.
4. Open the change card to read the review and diff. Approving a tested tree creates a local `devorchestrator/run-ID` branch. Rejecting leaves the original working files unchanged. A moved HEAD or existing branch prevents acceptance. Merge and push separately after inspection.

On a phone, use the optional private Tailscale link or SSH forwarding. The Italian simple view lets you select a project, describe a goal and prepare a request for approval. Choose Avanzate for the full English dashboard. Enable alerts for in-page counts and browser notifications where supported. The tab must remain open. No external push service is used. Expand Last 30 days for daily run totals, outcomes and durations.

For setup, see [service installation and backups](deploy/README.md) or [local development](#local-development). See [security](SECURITY.md) before enabling real providers and [release status](docs/STATUS.md) for tested scope.

## Installed dashboard

Open http://127.0.0.1:3000/ on the server or use an SSH tunnel from another computer. The dashboard and API share one loopback port. In a private terminal on the client, replace USER with your account and HOST with the server name or address.

```sh
ssh -N -o ExitOnForwardFailure=yes -L 127.0.0.1:8300:127.0.0.1:3000 USER@HOST
```

Open http://127.0.0.1:8300/ on the client. Retrieve the local access token from the server in a separate private terminal. Do not copy it into chat, screenshots or URLs.

```sh
ssh USER@HOST 'cat ~/.config/devorchestrator/token'
```

The backend generates the token on first launch with owner-only permissions. On port 3000 all data endpoints require a bearer token. Only the dashboard assets, health and application metadata are public. Lock clears the in-memory token in this tab. The bearer token grants full operator access. This is a single-user application. Never publish port 3000 or Vite on the network.

See [deployment and operations](deploy/README.md) for installation, service management, backups and token rotation.

## Local development

Use stable Rust with Cargo, rustfmt and Clippy, a C toolchain for bundled SQLite, and Node.js 22.13 or later on the 22.x line with npm. Run commands from the development checkout root. The frontend manifest has no Node engine declaration. The locked dependencies require at least 22.13 on Node 22.

These development commands require port 3000 to be free because Vite proxies API requests there. If an installed service occupies that port, leave it running and use the isolated quickstart instead. Otherwise, start the Axum server in one terminal.

```sh
cargo run --locked
```

The server creates `devorchestrator.sqlite` in the working directory and applies embedded SQLx migrations before listening on 127.0.0.1:3000. The first migration records the installation time.

Start Vite in another terminal.

```sh
cd web
npm ci
npm run dev
```

Open [the dashboard](http://127.0.0.1:5173). Vite proxies /api to Axum. The connection indicator checks immediately and every ten seconds with a four-second timeout. Stop the backend to see Disconnected, then restart it to see Connected. Use Ctrl+C to stop each server.

Both services are loopback-only. Keep them private. Use the same local access token in development. A separate database is created in the working directory.

## API

```sh
curl -i http://127.0.0.1:3000/api/health
curl -i http://127.0.0.1:3000/api/system
```

Health returns HTTP 200 and `{"status":"ok"}` for a live server. It does not probe SQLite on each request. System returns the application name, Cargo package version and execution_enabled flag.

## Local projects

Enter a name and an existing absolute directory path on the server. Registration stores metadata only. It never creates or modifies the directory. Use Refresh to see changes from another tab.

- `GET /api/projects` lists projects newest first.
- `POST /api/projects` accepts JSON such as `{"name":"Demo","path":"/home/user/demo"}` and returns the saved id, name and canonical path with HTTP 201.
- Blank names, relative paths and inaccessible or missing directories return 400. Duplicate canonical paths return 409, including symbolic links to registered directories.
- Restart from the same working directory to reuse the database. The dashboard checks directory availability on load, after changes and on Refresh. A missing directory or a path redirected by a symbolic link is flagged without removing its record.

## Development checks

```sh
cargo fmt --all --check
cargo build --workspace --locked
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd web
npm run format
npm run lint
npm run build
```

The frontend format command rewrites source files. Vite writes production assets to `web/dist`. Axum serves the built dashboard when DEVORCH_WEB points at web/dist.

See [project status](docs/STATUS.md) and [contributor constraints](AGENTS.md). Licensed under [MIT](LICENSE).

## Maintaining projects

Use Edit to rename a project or point it to an existing directory after a move. Unregister asks for confirmation. Neither operation changes files on disk. A successful update is visible to other tabs after Refresh. Refresh discards unsaved edits.

- GET /api/projects includes an available boolean per project. This is a snapshot of directory existence and canonical path identity. It does not test write access or repository contents.
- PATCH /api/projects/{id} accepts a JSON object with name, path or both. It returns the updated record, 400 for invalid values, 404 for a missing ID or 409 for a duplicate path.
- DELETE /api/projects/{id} requires a JSON body containing the current name and path and a boolean confirm set to true. Success returns 204. Stale details return 409. Confirmation provides no authentication. Keep both services private.

Migration 0003 preserves existing project IDs and prevents future ID reuse. It runs automatically at startup.

## Manual tasks

Open Tasks under a project to create or edit an activity. The status tracks manual progress only. Refresh tasks reloads saved changes and discards drafts. Tasks remain associated with the project ID when its name or path changes.

- GET /api/projects/{id}/tasks lists tasks newest first.
- POST /api/projects/{id}/tasks creates a task and returns 201.
- PUT /api/projects/{id}/tasks/{task_id} replaces its editable fields and returns 200.

Both writes require JSON such as `{"title":"Review","description":"","status":"todo"}`. Use a nonblank title and one of `todo`, `in_progress` or `done`. Missing projects and tasks outside the specified project return 404.

Unregistering a project permanently deletes all associated tasks. Active runs must be cancelled first. Completed run snapshots and logs remain in the database. The dashboard warns before confirmation. API clients must also send `"delete_tasks":true` in the DELETE body when tasks exist, otherwise the server returns 409. Project files remain untouched.

## Task progress and filters

Each project shows completed tasks divided by all tasks. Projects without tasks show an empty state. Open Tasks to filter by All, To do, In progress or Done. Filters apply independently to each project and leave progress unchanged. Editing a status can move a task out of the selected filter. Adding a task outside the selected filter switches to All so the new task is visible.

GET /api/projects returns a task_counts object per project with todo, in_progress and done counts. The dashboard updates counts after saving or refreshing tasks. Use Refresh to pick up changes from other tabs.

## Search and review modes

Search matches task titles and descriptions together with the selected status. Counts include all tasks. Check Git inspects a registered repository root and returns its branch, commit and changed entry count. It does not stage, commit, fetch or push. Only register trusted repositories. A project outside the configured root can be tracked manually but cannot launch Git inspection or reviews.

- Manual keeps task editing available and hides new review actions. Existing requests keep their state.
- Assisted creates a pending snapshot of the saved task and path. Choose Approve or Reject in the queue.
- Autonomous requires explicit server opt-in. Confirm a specific task, provider and path once to authorize immediate queuing. This is bounded to one review. There is no open-ended delegation or automatic approval of sensitive operations.

Changing the mode applies to new requests. A pending request cannot run after its prompt or directory changes. Cancel stale requests before resubmitting. Cancellation, timeout and restart handling apply to both providers. Review results do not change manual task status.

### Provider configuration

When running the API directly, omit both binary paths for manual-only use. Set DEVORCH_ROOT to a dedicated trusted parent directory and one or both absolute provider paths for reviews. Prepare each account separately using its CLI. The service does not handle provider passwords. Provider calls can send prompts and project context off the machine and incur charges. Never include secrets.

| Variable | Meaning |
| --- | --- |
| DEVORCH_CODEX | Absolute standalone Codex executable, optional |
| DEVORCH_COPILOT | Absolute GitHub Copilot executable, optional |
| DEVORCH_ROOT | Absolute allowed project directory, required for providers |
| DEVORCH_WORKERS | Global concurrency 1–4, default 1 |
| DEVORCH_TIMEOUT | Time limit 1–3600 seconds, default 300 |
| DEVORCH_AUTONOMOUS | Set to 1 to offer single-task immediate queuing, default off |
| DEVORCH_TOKEN | Optional private random token override for development, minimum 32 ASCII characters |
| DEVORCH_PORT | Loopback port, default 3000 |
| DEVORCH_CHECK_IMAGE | Full local image ID, required for change workflows |
| DEVORCH_WEB | Built frontend directory, optional for development |

The adapters pass tasks on stdin and use fixed arguments without a shell. Codex uses ephemeral read-only execution with its Git check enabled. Copilot restricts tools to view, denies shell and writes and disables built-in MCP servers and custom instructions. These are CLI policies. The project root restricts launch directories and does not provide OS-level isolation. Use trusted code, binaries and account settings. The process environment is limited to HOME, a fixed PATH and local session bus variables when present. Process group cancellation does not guarantee termination of detached descendants.

The authenticated dashboard shows queue counts, server resident memory, available host memory, load average, database size and reported provider usage when present. No estimated costs are substituted for missing billing data. Raw SSE events and final answers may contain sensitive content. Logs are bounded to 128 KiB or 512 chunks per channel per run. Truncation can omit final events. History has no automatic expiry.

### Run and monitoring API

Send Authorization with a Bearer token and Content-Type application/json for writes.

- POST /api/runs accepts `{"task_id":1,"provider":"copilot","mode":"assisted"}`. Providers are codex and copilot when enabled. Optional kind values are review, plan and change. Optional depends_on refers to a previous run in the same project. Plans and changes require assisted mode. Autonomous requests also require approved_prompt and approved_path matching the exact saved title, two newlines and description, and the canonical directory. Limit 16 KiB per prompt, 64 active requests and one active request per task.
- GET /api/runs returns all active runs and the 20 most recent finished requests.
- POST /api/runs/{id}/approve, /reject or /cancel requires `{"confirm":true}`. Eligible projects run in approval order with one process per project.
- GET /api/runs/{id}/events replays and streams SSE output. Reopening starts from the beginning.
- GET /api/projects/{id}/git reads local Git status. GET /api/metrics reports resource use and server capabilities.
- GET /api/activity exposes a version 1 snapshot of the latest 100 requests without paths, prompts or logs.

Run `python3 tests/execution.py` after the Rust build with port 34191 free. Tests use an isolated SQLite database and local provider fixtures. No provider calls are required.


## Change workflow API

- GET /api/changes returns pending proposals and recent decisions. POST /api/changes/{id} requires the exact tree hash, confirm set to true and an accept boolean. Only accepted proposals create local branches.
- GET /api/history groups runs by UTC day, provider and outcome over the last 30 days.
- Timeout applies to each provider and container process. A failed stage prevents approval. Review text is advisory. Only the operator can accept a proposal.
- Git patches are limited to 64 KiB. Binary patches, symlink changes and submodules are outside the supported workflow. Keep pending reviews short because unreferenced Git objects can be pruned.
