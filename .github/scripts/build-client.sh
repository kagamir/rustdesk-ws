#!/usr/bin/env bash
set -euo pipefail
mkdir -p dist
out="dist/rustdesk-ws-$PLATFORM"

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
    macos-arm64|macos-x64)
        args=(--flutter --hwcodec --unix-file-copy-paste)
        if [[ "$PLATFORM" == macos-arm64 ]]; then
            # ScreenCaptureKit needs a consistent deployment target across Rust, pods and Xcode.
            export MACOSX_DEPLOYMENT_TARGET=12.3
            sed -i 's/MACOSX_DEPLOYMENT_TARGET=[0-9.]\+/MACOSX_DEPLOYMENT_TARGET=12.3/' build.py
            sed -i "s/platform :osx, '.*'/platform :osx, '12.3'/" flutter/macos/Podfile
            sed -i 's/osx_minimum_system_version = "[0-9.]\+"/osx_minimum_system_version = "12.3"/' Cargo.toml
            sed -i 's/MACOSX_DEPLOYMENT_TARGET = [0-9.]\+;/MACOSX_DEPLOYMENT_TARGET = 12.3;/' \
                flutter/macos/Runner.xcodeproj/project.pbxproj
            args+=(--screencapturekit)
        fi
        python3 build.py "${args[@]}"
        app=flutter/build/macos/Build/Products/Release/RustDesk.app
        bash .github/scripts/sign-macos-app.sh "$app" - flutter/macos/Runner/Release.entitlements
        mkdir -p "$RUNNER_TEMP/dmg"
        ditto "$app" "$RUNNER_TEMP/dmg/RustDesk.app"
        ln -s /Applications "$RUNNER_TEMP/dmg/Applications"
        hdiutil create -volname RustDesk -srcfolder "$RUNNER_TEMP/dmg" -format UDZO "$out.dmg"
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
        (cd flutter && flutter build apk --release --target-platform android-arm64 --split-per-abi \
            --build-number="$((10000 + GITHUB_RUN_NUMBER))")
        mv flutter/build/app/outputs/flutter-apk/app-arm64-v8a-release.apk "$out.apk"
        unzip -tq "$out.apk" lib/arm64-v8a/librustdesk.so
        ;;
    *) echo "Unsupported client $PLATFORM" >&2; exit 1 ;;
esac
test -s "$out".*
