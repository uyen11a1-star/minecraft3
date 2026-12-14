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

## Milestone 02 additions
- `world/` (pure Rust, unit-tested on the host): `block`, `noise` (hash + value noise), `chunk` (16x64x16), `terrain`
  (deterministic from seed, trees reach across chunk borders via a 2-column margin), `mesher` (culling + AO),
  `mod` (streaming: nearest-first generate/mesh within a per-frame time budget, unload with hysteresis, frustum culling).
- The world talks to the GPU only through `world::MeshSink`; `Renderer` implements it (single buffer per chunk,
  vertices then u32 indices; retired meshes are freed 3 frames later so in-flight frames never read freed memory).
- Chunk vertices are chunk-local; the renderer pushes `view_proj * translate(chunk origin)` per draw.
- Blocks are plain cubes for now. Custom block models (distorted logs, leaves) are meant to replace the cube faces later.

## Textures (M02b)
- One RGBA8 atlas (`engine/android/assets/ground_atlas.rgba`, embedded with `include_bytes!`), generated together with
  `src/assets.rs` (per-face UVs of each block variant, grass tuft cards) by `tools/asset_pipeline/pack_ground.py`.
- Vertex = position, colour tint, atlas UV. The fragment shader multiplies atlas colour by the tint and discards alpha < 0.5.
- Sampler: NEAREST magnification (pixel art), LINEAR minification, no mipmaps yet.
- Per-block variants are picked by hash (dirt) or low-frequency noise (sand clumps). Grass blocks carry a tuft card on top
  with 30% chance. Logs and leaves are tinted white-tile blocks until their models are converted.

