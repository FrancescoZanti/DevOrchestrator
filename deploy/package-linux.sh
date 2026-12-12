#!/bin/sh
# Run from the repository root on Linux x86-64.
set -eu
test "$(uname -sm)" = 'Linux x86_64'
(cd web && npm ci && npm run build)
cargo build --release --locked
name=devorchestrator-linux-x86_64
mkdir -p dist
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir "$stage/$name"
install -m 755 target/release/devorchestrator deploy/start "$stage/$name/"
cp -R web/dist "$stage/$name/web"
cp LICENSE "$stage/$name/"
tar -C "$stage" -czf "dist/$name.tar.gz" "$name"
