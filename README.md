# MINECRAFT 3

Original voxel sandbox for Android. Rust + Vulkan (ash) engine, Kotlin host, built entirely on GitHub Actions.
(Independent project; not affiliated with Mojang/Microsoft; no third-party assets.)

## Status: Milestone 01 (engine foundation) — see docs/STATUS.md

## Get the APK (no PC needed)
1. GitHub repo → **Actions** → *Android Build (debug APK)* → latest green run.
2. Scroll to **Artifacts** → download `minecraft3-debug-apk` (a zip).
3. Unzip, open `app-debug.apk`, allow "install unknown apps" for your file manager, install.
4. Left half of the screen = move stick, right half = look around.

Requires Android 8.0+ (API 26) arm64 with Vulkan 1.0.

## Layout
- `engine/android` — Rust engine (cdylib `libminecraft3.so`): Vulkan renderer, camera, input, JNI.
- `app/` — Kotlin Android host (SurfaceView + render thread).
- `scripts/` — native build script, Android config check.
- `.github/workflows/` — `android-build`, `android-release` (draft releases only), `quality-checks`.
- `docs/` — architecture, asset pipeline, status.

## Local commands (optional, CI does all of this)
`cargo test` · `./scripts/build-native.sh` (needs NDK + cargo-ndk) · `gradle assembleDebug`
