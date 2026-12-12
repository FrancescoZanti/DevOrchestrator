# User service operations

Build as the account that will run the dashboard. The supplied installer expects both CLI executables in ~/.local/bin, Python 3, a running user manager, SSH access and the repository's development prerequisites. Review the unit before installation. It enables the service, replaces its installed executable and static assets and restarts it. Wait for any active jobs to finish first.

```sh
cargo build --release --locked
(cd web && npm ci && npm run build)
./deploy/install-user.sh
```

The unit uses ~/.local/share/devorchestrator for the database, ~/.local/lib/devorchestrator for the release and assets, and ~/projects for trusted project directories. Existing development data is separate. Never run two instances against one database. The unit runs in the user session with a memory high threshold of 2 GiB, maximum of 3 GiB and 192 tasks. Availability after logout depends on the host's user session policy. Installation does not enable lingering.

The installer runs unit verification with a temporary XDG_RUNTIME_DIR to keep the live manager socket separate. Check the service with standard user commands.

```sh
systemctl --user status devorchestrator.service
systemctl --user is-enabled devorchestrator.service
```

If the private socket refuses connections while the user session bus still works, use the session bus for a single manager re-execution. This affects the user manager and preserves the running units. Leave the normal shell environment unchanged.

```sh
env -u XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus" systemctl --user daemon-reexec
systemctl --user is-system-running
systemctl --user is-active devorchestrator.service
```

Optional non-secret settings belong in ~/.config/devorchestrator/service.env. Use one NAME=value per line. Restart with `systemctl --user restart devorchestrator.service` after changes. Autonomous mode is disabled in the installed unit. Leave it disabled unless the operator explicitly wants immediate scheduling of a confirmed task.

To rotate access, stop the service, move the private token file to a secure location, start the unit and retrieve the newly generated token. Retire the old token safely. Do not share token values or export them to Vite. Restart marks unfinished runs interrupted. Locking a browser does not revoke the server token.

For a consistent backup, stop the service first and copy the private data directory to protected storage. The database holds plaintext prompts, usage and logs. Preserve owner-only permissions. Restore only with the service stopped and retain a backup before applying migrations.

To deactivate the service without deleting user data, run `systemctl --user disable --now devorchestrator.service`.

## Boot and snapshots

To run the enabled user service before interactive login on a host where this is permitted, run `loginctl enable-linger "$USER"` and check `loginctl show-user "$USER" -p Linger`. This applies to the whole user manager.

The installer enables devorchestrator-backup.timer. It creates a private verified SQLite snapshot daily and keeps the latest 14 in ~/.local/share/devorchestrator/backups. Test it with `systemctl --user start devorchestrator-backup.service`. Keep separate encrypted off-host copies of the repositories and database. A database restore cannot recover missing Git objects.

To restore, select a trusted snapshot, stop the service and verify it is inactive. The restore command checks integrity and foreign keys and saves the current healthy database before replacing it. Replace SNAPSHOT with the chosen file.

```sh
systemctl --user stop devorchestrator.service
python3 ~/.local/lib/devorchestrator/backup.py --restore SNAPSHOT --confirm-offline
systemctl --user start devorchestrator.service
```

## Offline checks

Enable changes only with both authenticated CLIs, rootless Podman and a trusted local image. Review the image before use. To prepare the Python profile, run the following and put the printed DEVORCH_CHECK_IMAGE line in ~/.config/devorchestrator/service.env. Restart the user service.

```sh
podman pull docker.io/library/python:3.13-alpine
podman image inspect --format 'DEVORCH_CHECK_IMAGE={{.Id}}' docker.io/library/python:3.13-alpine
```

The check process runs Python inside a disposable container with a read-only source mount, a writable temporary build directory, no network, one CPU, 768 MiB RAM and 96 processes. It selects Cargo, npm or Python by root manifest. Supply an image containing Python and the relevant toolchain and offline dependencies for Cargo or npm. Missing tools, missing dependencies and empty Python suites fail the workflow. The Python profile compiles and runs unittest discovery.

Run `DEVORCH_CHECK_IMAGE=IMAGE_ID python3 -B tests/delivery.py` from the repository after a debug build to test with a temporary Python project. Use the full image ID. No live providers are invoked.

## Optional private phone access on Linux

Install verified Tailscale binaries in ~/.local/bin for the service user and create ~/.local/share/devorchestrator-net with mode 0700 before running the installer. It enables the userspace daemon when tailscaled is present. Use a generic machine name because certificate records are public.

```sh
socket="$HOME/.local/share/devorchestrator-net/tailscaled.sock"
tailscale --socket="$socket" up --hostname=devorchestrator
tailscale --socket="$socket" status
```

Complete login privately. Set DEVORCH_TS_HOST to the exact machine DNS name ending in .ts.net without a trailing dot and DEVORCH_TS_LOGIN to the owner login in ~/.config/devorchestrator/service.env (mode 0600). Keep existing settings. Restart the app when idle and enable private HTTPS using [Tailscale Serve](https://tailscale.com/kb/1312/serve).

```sh
systemctl --user restart devorchestrator
tailscale --socket="$socket" serve --bg --https=443 http://127.0.0.1:38271
tailscale --socket="$socket" serve status
```

Use the same account on the phone and open the HTTPS address. Every device using that identity with network access has operator privileges. Protect the account and revoke lost devices. The dedicated loopback listener checks the daemon connection using Linux procfs and the control socket, then checks the host and owner headers. Never enable Funnel. To disable mobile access, remove this Serve mapping with the same socket and `serve --https=443 off`, remove both environment settings and restart the app. Token rotation alone does not revoke mobile access.
