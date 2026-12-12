#!/bin/sh
set -eu
umask 077
cd "$(dirname "$0")/.."
base="$HOME/.local/lib/devorchestrator"
unit="$HOME/.config/systemd/user"
test -x target/release/devorchestrator
test -r web/dist/index.html
test -x "$HOME/.local/bin/codex"
test -x "$HOME/.local/bin/copilot"
mkdir -p "$base/web/assets" "$unit" "$HOME/.local/share/devorchestrator" "$HOME/.config/devorchestrator" "$HOME/projects"
install -m 700 target/release/devorchestrator "$base/devorchestrator.new"
mv "$base/devorchestrator.new" "$base/devorchestrator"
install -m 600 web/dist/assets/*.js web/dist/assets/*.css "$base/web/assets/"
install -m 600 web/dist/index.html "$base/web/"
install -m 600 deploy/backup.py "$base/"
install -m 600 deploy/devorchestrator-backup.* deploy/devorchestrator.service "$unit/"
if [ -x "$HOME/.local/bin/tailscaled" ]; then
    install -m 600 deploy/devorchestrator-net.service "$unit/"
fi
# Keep the verifier's private socket separate from the live user manager.
set -- "$unit/devorchestrator.service" "$unit/devorchestrator-backup.service" "$unit/devorchestrator-backup.timer"
if [ -x "$HOME/.local/bin/tailscaled" ]; then
    set -- "$@" "$unit/devorchestrator-net.service"
fi
python3 - "$@" <<'PY'
import os
import subprocess
import sys
import tempfile

with tempfile.TemporaryDirectory() as runtime:
    subprocess.run(
        ["systemd-analyze", "--user", "verify", *sys.argv[1:]],
        env={**os.environ, "XDG_RUNTIME_DIR": runtime},
        check=True,
    )
PY
systemctl --user daemon-reload
if [ -x "$HOME/.local/bin/tailscaled" ]; then
    systemctl --user enable --now devorchestrator-net.service
fi
systemctl --user enable devorchestrator.service
systemctl --user enable --now devorchestrator-backup.timer
systemctl --user restart devorchestrator.service
