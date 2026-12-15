# Asset pipeline

Implemented: `tools/asset_pipeline/pack_ground.py`.

    python3 tools/asset_pipeline/pack_ground.py <folder with the kit zips> .
    cargo fmt --all

Kit zips read: `bo_khoi_dat`, `bo_cat_nuoc`, `bo_co_toi_uu`, `bo_la_go_toi_uu`, `bo_khoi_game`.
It writes `engine/android/assets/ground_atlas.rgba` (1024x1472 RGBA) and `engine/android/src/assets.rs` (face UVs per block
variant, 12 grass tuft cards, water frame size). Only the 12-triangle cube models are used; their UVs decide which atlas tile each
face shows. The detailed models (dirt/sand/stone/ore/leaf/log LODs) are not used yet.

Still planned: VidForge -> GLB/glTF -> validation (scale, pivot, polygon count, texture size, UV, file size) -> runtime asset,
LOD swapping for the detailed models, mipmaps, animated lava, glow maps.
