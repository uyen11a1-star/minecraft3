#!/usr/bin/env bash
# Builds the Rust engine for Android arm64 into app/src/main/jniLibs (used by CI and locally).
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_NDK_HOME:?ANDROID_NDK_HOME must point to the Android NDK}"
cargo ndk -t arm64-v8a --platform 26 -o app/src/main/jniLibs build --release
ls -l app/src/main/jniLibs/arm64-v8a/libminecraft3.so
