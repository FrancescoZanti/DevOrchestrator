# Review a change in 36 seconds

[Watch the video](demo.mp4) · [Open the GIF](demo.gif) · [Try Manual mode](../README.md#quickstart-on-linux)

**Demo with simulated provider responses**. Chromium captured the dashboard
using a disposable Python repository. The provider patch and review are
scripted. Git, the offline unit test and the approval are real.

| Time | What to look for |
| --- | --- |
| 0–8 s | Open Tasks. The test expects 2 while the sample returns 1. |
| 8–20 s | Expand the proposal and inspect the one-line diff in `sample.py`. |
| 20–25 s | Check the **Checks passed** result from rootless Podman. |
| 25–30 s | Choose **Approve local commit** and confirm the tested tree. |
| 30–36 s | Find the new branch name. The original checkout stays on main. |

The Manual preview does not run providers. For a separate automated check
of the assisted workflow, use the fixture below.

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
