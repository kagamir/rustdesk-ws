#!/usr/bin/env bash
set -euo pipefail
if [[ -z "$ANDROID_SIGNING_KEY$ANDROID_ALIAS$ANDROID_KEY_PASSWORD$ANDROID_KEY_STORE_PASSWORD" ]]; then
    echo '::warning::Using a temporary Android debug key. Future APKs will not be upgrade-compatible.'
    sed -i 's/signingConfig signingConfigs.release/signingConfig signingConfigs.debug/' flutter/android/app/build.gradle
    exit 0
fi

: "${ANDROID_SIGNING_KEY:?missing keystore}" "${ANDROID_ALIAS:?missing key alias}"
: "${ANDROID_KEY_PASSWORD:?missing key password}" "${ANDROID_KEY_STORE_PASSWORD:?missing store password}"
umask 077
export KEYSTORE="$RUNNER_TEMP/release.jks"
printf '%s' "$ANDROID_SIGNING_KEY" | base64 --decode > "$KEYSTORE"
# Gradle uses java.util.Properties, which treats backslashes and leading spaces specially.
python3 - <<'PY'
import os
with open("flutter/android/key.properties", "w", encoding="ascii") as props:
    for name, env in (("storeFile", "KEYSTORE"), ("keyAlias", "ANDROID_ALIAS"),
                      ("keyPassword", "ANDROID_KEY_PASSWORD"), ("storePassword", "ANDROID_KEY_STORE_PASSWORD")):
        data = os.environ[env].encode("utf-16-be")
        props.write(name + "=" + "".join("\\u" + data[i:i+2].hex() for i in range(0, len(data), 2)) + "\n")
PY
