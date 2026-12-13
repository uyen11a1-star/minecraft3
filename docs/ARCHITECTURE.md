# Architecture (Milestone 01)

Kotlin `MainActivity` → `GameView` (SurfaceView, render thread) → JNI (`NativeBridge`) → Rust `engine/android`.

Rust modules (single crate for now; split into the directive's crates when a second consumer appears):
- `renderer/vulkan.rs` — instance, Android surface, device selection, swapchain (recreated on resize/out-of-date),
  D16 depth, render pass, one pipeline, 2 frames in flight, push-constant MVP + tint.
- `renderer/mesh.rs` — unit cube mesh.
- `camera.rs`, `input.rs` — first-person camera; touch: left half stick, right half look.
- `build.rs` — compiles GLSL to SPIR-V with naga (no external shader tools).

Decisions: swapchain pre-transform = IDENTITY (Android compositor rotates), FIFO present, no validation layers
in release, cull mode off until real meshes exist. Planned: chunk meshing (M02), lighting/shadows (M03).
