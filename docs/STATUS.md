# Release status

## Unreleased

Private Tailscale access and an Italian simple dashboard are available. Two real Codex and Copilot workflows produced the compact header and phone guide on isolated branches. Both passed offline checks. The operator verified HTTPS health from an iPhone. Chromium covered responsive layouts, view switching and simulated submission.

Next, validate the full approval flow on physical iOS and Android devices and simplify the advanced diff review.
## 1.0.0

The Linux release includes project and task management, status filters, optional coding CLI providers, a persistent queue, approvals, cancellation, timeouts, SSE, resource metrics, SSH access and a systemd user unit.

The delivery workflow plans ordered steps, applies generated text patches in a separate Git worktree, collects a second provider review and runs offline checks. The operator can inspect the diff and approve creation of a local branch. The original checkout stays on its current branch. There is no automatic merge or push.

## Validation

- Local release builds on RHEL 10 x86-64. Rust tests, frontend checks and fixture-backed API tests cover the main workflow.
- Live CLI checks used isolated directories with synthetic prompts. The full change workflow used simulated model output, real Git, rootless Podman and a Python project. It also checked a restored SQLite snapshot.
- Chromium checks use a local server. Remote access uses SSH forwarding. No third-party relay is required.

## Limits and next steps

The default check image supports Python. Rust and Node projects require suitable preloaded toolchains and offline dependencies. Alerts work while the dashboard is open. Backups protect the database, not Git objects or repository contents. Review and archive changes before Git garbage collection. Authentication is designed for a single operator.

Next validation should exercise large repositories, additional offline check images and recovery after an unattended reboot.
