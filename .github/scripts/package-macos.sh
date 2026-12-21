#!/usr/bin/env bash
set -euo pipefail

work=$(mktemp -d "$RUNNER_TEMP/rustdesk-dmg.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/stage"
ditto "$1" "$work/stage/RustDesk.app"
ln -s /Applications "$work/stage/Applications"

# macOS can keep the image busy while hdiutil finishes copying files.
# Use a fresh path each time so a partial image can never be published.
export LC_ALL=C
for attempt in 1 2 3 4 5; do
    image="$work/attempt-$attempt.dmg"
    sync
    if { hdiutil create -volname RustDesk -srcfolder "$work/stage" -format UDZO "$image" &&
         hdiutil verify "$image"; } >"$work/hdiutil.log" 2>&1; then
        cat "$work/hdiutil.log"
        mv "$image" "$2"
        exit 0
    fi
    cat "$work/hdiutil.log" >&2
    if [[ $attempt == 5 ]] || ! grep -qi 'Resource busy' "$work/hdiutil.log"; then
        exit 1
    fi
    delay=$((1 << attempt))
    echo "::warning::DMG attempt $attempt was busy. Retrying in ${delay}s."
    sleep "$delay"
done
