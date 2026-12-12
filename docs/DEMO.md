# From task to local branch in 45 seconds

For a first visit, follow the [Manual quickstart](../README.md#quickstart-on-linux).
The following recording plan covers the separate assisted workflow.
Keep **Simulated Codex and Copilot output** visible throughout the recording.

## Preparation

The [delivery fixture](../tests/delivery.py) creates a temporary Git repository
with `sample.py` containing `value = 1` and a unittest expecting `2`.
It uses scripted provider responses, real Git and rootless Podman.
It drives the API on loopback port 34191 and cleans up its temporary project.
It does not record a browser session.

From a development checkout with port 34191 free, rootless Podman and a trusted local Python image already present, run the following in Bash. No service configuration is needed.

```bash
(
  set -e
  cargo build --locked
  image=$(podman image inspect --format "{{.Id}}" docker.io/library/python:3.13-alpine)
  DEVORCH_CHECK_IMAGE="$image" python3 -B tests/delivery.py
)
```

The fixture requires the full local image ID. Use a separate disposable project for recording. Never show the token.

## Shot list

1. **0–6 seconds** — Show the failing test and the task **Change the value**.
2. **6–15 seconds** — Show the approved request, proposed diff and simulated review.
3. **15–24 seconds** — Show the successful offline Python checks.
4. **24–34 seconds** — Inspect the diff and confirm **Approve local commit**.
5. **34–45 seconds** — Show `value = 2` on the local branch and `value = 1` on the unchanged original branch.
