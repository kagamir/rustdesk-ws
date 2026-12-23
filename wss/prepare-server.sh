#!/usr/bin/env bash
# Materialize the patched OSS server outside the RustDesk client workspace members.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dest=${1:-"$here/../target/wss-server"}
rev=691a45e851f68fd7144d5936990a7f7eab9278b4
mkdir -p "$(dirname "$dest")"
if [[ -e "$dest" ]]; then
    echo "Choose an empty destination path. $dest already exists." >&2
    exit 1
fi
work=$(mktemp -d "$(dirname "$dest")/.wss-server.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
git init -q "$work"
git -C "$work" remote add origin https://github.com/rustdesk/rustdesk-server.git
git -C "$work" fetch --depth=1 origin "$rev"
git -C "$work" checkout -q --detach "$rev"
git -C "$work" submodule update --init --depth=1 libs/hbb_common
git -C "$work/libs/hbb_common" apply "$here/self-hosted.patch"
git -C "$work" apply --check "$here/hbbs.patch"
git -C "$work" apply "$here/hbbs.patch"
cp "$here/../src/cli_version.rs" "$work/src/"
mkdir -p "$work/src/rendezvous_server"
cp "$here/ws_registration.rs" "$work/src/rendezvous_server/"
mv "$work" "$dest"
trap - EXIT
echo "Prepared rustdesk-server $rev in $dest"
