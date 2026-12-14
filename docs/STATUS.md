# Status

## Milestone 01 — engine foundation
| Item | State |
|---|---|
| Rust: Vulkan init, swapchain, render loop, cube scene, camera, touch, JNI | done |
| GitHub Actions (build, quality, release-draft) | green on the last commit checked by the owner |
| Debug APK installed and run on a real phone | yes: scene renders, move/look work, no crash on resume (reported by the owner) |
| Touch stutter | fixed (touch state got its own lock); owner confirmed |
| Measured performance | none yet (HUD can now show a real FPS counter: Settings -> Hien FPS) |

## UI pass 1 (see docs/UI.md)
| Item | State |
|---|---|
| Kotlin UI code written | done |
| Kotlin type-checked/compiled in sandbox (kotlinc 2.0 vs android.jar API 33) | yes |
| Rust sensitivity JNI: host build + 5 tests | passed |
| Gradle build of the UI on GitHub Actions | NOT yet |
| UI installed / viewed on a real phone | NOT yet |
