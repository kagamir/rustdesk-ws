#!/usr/bin/env bash
# Apply the client-only adapter without changing the upstream submodule revision.
set -euo pipefail
cd "$(dirname "$0")/../libs/hbb_common"
for patch in ../../wss/{self-hosted,hbb_common}.patch; do
    if ! git apply --reverse --check "$patch" 2>/dev/null; then
        git apply "$patch"
    fi
done
