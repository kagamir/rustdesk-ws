#!/usr/bin/env bash
set -euo pipefail
mkdir -p dist
out="dist/rustdesk-ws-$PLATFORM"

if [[ "${GITHUB_REF_TYPE:-}" == tag ]]; then
    export RUSTDESK_WS_TAG="$GITHUB_REF_NAME"
fi
if [[ -z "${RUSTDESK_WS_TAG:-}" && -z "${RUSTDESK_WS_COMMIT:-}" && -e .git ]]; then
    export RUSTDESK_WS_COMMIT
    RUSTDESK_WS_COMMIT=$(git rev-parse HEAD)
fi

case "$PLATFORM" in
    windows-x64)
        python build.py --portable --flutter --skip-portable-pack --hwcodec --vram
        mv flutter/build/windows/x64/runner/Release rustdesk
        test -s rustdesk/rustdesk.exe
        test -s rustdesk/librustdesk.dll
        sed -i '/dpiAware/d' res/manifest.xml
        python -m pip install --only-binary=:all: --require-hashes -r .github/requirements/portable-pack.txt
        (cd libs/portable && python generate.py -f ../../rustdesk/ -o . -e ../../rustdesk/rustdesk.exe)
        mv target/release/rustdesk-portable-packer.exe "$out.exe"
        ;;
    macos-arm64)
        # ScreenCaptureKit needs a consistent deployment target across Rust, pods and Xcode.
        export MACOSX_DEPLOYMENT_TARGET=12.3
        sed -i "s/platform :osx, '.*'/platform :osx, '12.3'/" flutter/macos/Podfile
        sed -i 's/osx_minimum_system_version = "[0-9.]\+"/osx_minimum_system_version = "12.3"/' Cargo.toml
        sed -i 's/MACOSX_DEPLOYMENT_TARGET = [0-9.]\+;/MACOSX_DEPLOYMENT_TARGET = 12.3;/' \
            flutter/macos/Runner.xcodeproj/project.pbxproj
        # hwcodec needs the target FFmpeg headers and static libraries, even on an Intel host.
        deps="$VCPKG_ROOT/installed/arm64-osx"
        test -s "$deps/include/libavutil/attributes.h"
        for lib in avcodec avformat avutil; do
            lipo "$deps/lib/lib$lib.a" -verify_arch arm64
        done
        # The host can be Intel. Keep the Rust library, service and Xcode target on arm64.
        features=$(python3 build.py --print-features --flutter --hwcodec --unix-file-copy-paste --screencapturekit)
        cargo build --locked --lib --bin service --target aarch64-apple-darwin --features "$features" --release
        rust=target/aarch64-apple-darwin/release
        # Runner.xcodeproj embeds the library from this fixed path.
        mkdir -p target/release
        cp "$rust/liblibrustdesk.dylib" target/release/
        (cd flutter && FLUTTER_XCODE_ARCHS=arm64 FLUTTER_XCODE_ONLY_ACTIVE_ARCH=NO flutter build macos --release \
            --dart-define="RUSTDESK_WS_TAG=${RUSTDESK_WS_TAG:-}" \
            --dart-define="RUSTDESK_WS_COMMIT=${RUSTDESK_WS_COMMIT:-}")
        app=flutter/build/macos/Build/Products/Release/RustDesk.app
        cp "$rust/service" "$app/Contents/MacOS/"
        for binary in MacOS/RustDesk MacOS/service Frameworks/liblibrustdesk.dylib; do
            test "$(lipo -archs "$app/Contents/$binary")" = arm64
        done
        bash .github/scripts/sign-macos-app.sh "$app" - flutter/macos/Runner/Release.entitlements
        bash .github/scripts/package-macos.sh "$app" "$out.dmg"
        ;;
    linux-x64)
        python3 build.py --flutter --hwcodec --unix-file-copy-paste
        mv rustdesk-*.deb "$out.deb"
        dpkg-deb --info "$out.deb"
        ;;
    android-arm64)
        ./flutter/ndk_arm64.sh
        jni=flutter/android/app/src/main/jniLibs/arm64-v8a
        mkdir -p "$jni"
        cp target/aarch64-linux-android/release/liblibrustdesk.so "$jni/librustdesk.so"
        cp "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" "$jni/"
        sed -i 's/org.gradle.jvmargs=-Xmx1024M/org.gradle.jvmargs=-Xmx2g/' flutter/android/gradle.properties
        # Gradle 8.11 retries HTTP 429 for only 3s by default. Allow 62s, including Flutter's Gradle build.
        export GRADLE_OPTS="${GRADLE_OPTS:-} -Dorg.gradle.workers.max=2 -Dorg.gradle.internal.repository.max.tentatives=6 -Dorg.gradle.internal.repository.initial.backoff=2000"
        (cd flutter && flutter build apk --release --target-platform android-arm64 --split-per-abi \
            --dart-define="RUSTDESK_WS_TAG=${RUSTDESK_WS_TAG:-}" \
            --dart-define="RUSTDESK_WS_COMMIT=${RUSTDESK_WS_COMMIT:-}" \
            --build-number="$((10000 + GITHUB_RUN_NUMBER))")
        mv flutter/build/app/outputs/flutter-apk/app-arm64-v8a-release.apk "$out.apk"
        unzip -tq "$out.apk" lib/arm64-v8a/librustdesk.so
        ;;
    *) echo "Unsupported client $PLATFORM" >&2; exit 1 ;;
esac
test -s "$out".*
