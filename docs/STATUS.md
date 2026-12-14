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

## Milestone 02 — chunks and terrain (first pass)
| Item | State |
|---|---|
| Chunk storage 16x64x16, noise terrain (hills, mountains, sea, beaches), oak trees | written |
| Mesher: hidden-face culling, directional shading, per-vertex AO, grass side gradient | written |
| Chunk streaming around the camera (radius 6, 4 ms/frame budget), unload with hysteresis | written |
| Renderer: one GPU buffer per chunk, u32 indices, delayed destruction, D32 depth with D16 fallback, frustum culling | written |
| Host checks (Rust 1.82): fmt, clippy -D warnings, 20 unit tests | passed |
| Host timing (x86, release): generate ~63 us/chunk, mesh ~225 us/chunk, ~2.8k vertices/chunk | measured |
| Vulkan code and the whole milestone on a real phone | NOT yet |
| Gradle/Android build on GitHub Actions | NOT yet |

Known limits: no physics (the eye glides over the surface), no block interaction, no fog, view radius is a constant
(the Settings slider is not wired yet), AO ignores diagonal chunks (4 chunk corners), back-face culling still off.

