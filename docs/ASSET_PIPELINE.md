# Asset pipeline

Implemented so far: `tools/asset_pipeline/pack_ground.py` (see its docstring).

    python3 tools/asset_pipeline/pack_ground.py <folder with bo_khoi_dat.zip, bo_cat_nuoc.zip, bo_co_toi_uu.zip> .
    cargo fmt --all

It packs the ground kit into `engine/android/assets/ground_atlas.rgba` and writes `engine/android/src/assets.rs`.
Block models use the 12-triangle cube versions (only their face UVs matter); tufts use the 12-triangle far cards.
Stone and the grass top are generated placeholders. Replace them by adding real tiles in the script.

Still planned: VidForge -> GLB/glTF -> validation (scale, pivot, polygon count, texture size, UV, file size) -> runtime asset,
LOD swapping for the detailed models, mipmaps, animated water.
