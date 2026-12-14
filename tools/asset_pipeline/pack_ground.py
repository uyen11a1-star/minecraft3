#!/usr/bin/env python3
"""Packs the ground asset kit (dirt, sand, water, grass tufts) into one texture atlas plus Rust data.

Usage: python3 tools/asset_pipeline/pack_ground.py <folder holding bo_khoi_dat.zip, bo_cat_nuoc.zip, bo_co_toi_uu.zip> [repo_root]
Writes engine/android/assets/ground_atlas.rgba and engine/android/src/assets.rs (run `cargo fmt` afterwards if you edit).
Block models use the 12-triangle cube versions (face UVs only), tufts use the 12-triangle "xa" (far) cards.
Stone and the grass top are NOT part of the kit: they are generated placeholders (see make_stone / make_grass_top).
"""
import io
import os
import sys
import zipfile

import numpy as np
from PIL import Image

# (normal, u axis, v axis) per face, identical to FACES in engine/android/src/world/mesher.rs
FACES = [
    ((1, 0, 0), (0, 0, -1), (0, 1, 0)),
    ((-1, 0, 0), (0, 0, 1), (0, 1, 0)),
    ((0, 1, 0), (1, 0, 0), (0, 0, -1)),
    ((0, -1, 0), (1, 0, 0), (0, 0, 1)),
    ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
    ((0, 0, -1), (-1, 0, 0), (0, 1, 0)),
]
CORNERS = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
ATLAS_W = 1024
GRASS_SIZE = 1024
ROW1_Y = GRASS_SIZE          # 128x64 block sheets
ROW2_Y = ROW1_Y + 64         # small generated tiles
WATER_X = 768                # 8x2 grid of 32x32 water frames next to the six 128x64 block sheets
ATLAS_H = ROW2_Y + 32


def parse_obj(text):
    v, vt, faces = [], [], []
    for line in text.splitlines():
        t = line.split()
        if not t:
            continue
        if t[0] == "v":
            v.append([float(x) for x in t[1:4]])
        elif t[0] == "vt":
            vt.append([float(x) for x in t[1:3]])
        elif t[0] == "f":
            idx = []
            for tok in t[1:]:
                p = tok.split("/")
                idx.append((int(p[0]) - 1, int(p[1]) - 1 if len(p) > 1 and p[1] else 0))
            for k in range(1, len(idx) - 1):
                faces.append((idx[0], idx[k], idx[k + 1]))
    return np.array(v, float), np.array(vt, float), faces


def block_face_uvs(obj_text, rect, img_size):
    """UV of each face corner for a unit-cube model whose texture sits at `rect` = (x, y) in the atlas."""
    v, vt, faces = parse_obj(obj_text)
    rx, ry = rect
    iw, ih = img_size
    per_face = {i: {} for i in range(6)}
    for tri in faces:
        p = [v[a] + np.array([0.5, 0.0, 0.5]) for a, _ in tri]  # model: x,z centred, y from 0 -> block-local 0..1
        n = np.cross(p[1] - p[0], p[2] - p[0])
        axis = int(np.argmax(np.abs(n)))
        sign = 1 if n[axis] > 0 else -1
        want = [0, 0, 0]
        want[axis] = sign
        fi = next(i for i, f in enumerate(FACES) if f[0] == tuple(want))
        for (vi, ti), pos in zip(tri, p):
            per_face[fi][tuple(np.round(pos, 4))] = vt[ti]
    out = []
    for fi, (n, u, w) in enumerate(FACES):
        verts = per_face[fi]
        assert len(verts) >= 4, f"face {fi} has {len(verts)} vertices"
        corners = []
        for su, sv in CORNERS:
            want = np.array([0.5 + 0.5 * (n[k] + u[k] * su + w[k] * sv) for k in range(3)])
            key = min(verts, key=lambda q: float(np.sum((np.array(q) - want) ** 2)))
            uu, vv = verts[key]
            corners.append([(rx + uu * iw) / ATLAS_W, (ry + (1 - vv) * ih) / ATLAS_H])
        out.append(corners)
    return out


def flat_face_uvs(x, y, w, h, inset=1):
    """Same tile on every face (generated textures)."""
    u0, u1 = (x + inset) / ATLAS_W, (x + w - inset) / ATLAS_W
    v0, v1 = (y + inset) / ATLAS_H, (y + h - inset) / ATLAS_H
    corner = {(-1, -1): [u0, v1], (1, -1): [u1, v1], (1, 1): [u1, v0], (-1, 1): [u0, v0]}
    return [[corner[c] for c in CORNERS] for _ in range(6)]


def smooth_noise(rng, size, scale):
    small = rng.random((size // scale + 2, size // scale + 2))
    big = np.asarray(Image.fromarray((small * 255).astype("uint8")).resize((size, size), Image.BICUBIC), float) / 255
    return big


def make_stone(size=32):
    rng = np.random.default_rng(11)
    g = 0.55 + 0.25 * (smooth_noise(rng, size, 8) - 0.5) + 0.15 * (smooth_noise(rng, size, 3) - 0.5)
    g += 0.06 * rng.standard_normal((size, size))
    for _ in range(5):  # a few dark cracks
        x, y = rng.integers(0, size, 2)
        for _ in range(rng.integers(4, 9)):
            g[y % size, x % size] -= 0.25
            x += rng.integers(-1, 2)
            y += rng.integers(0, 2)
    g = np.clip(g, 0.15, 0.9)
    rgb = np.stack([g * 0.96, g * 0.97, g * 1.0], -1) * 255
    return Image.fromarray(rgb.astype("uint8"), "RGB").convert("RGBA")


def make_grass_top(size=32):
    rng = np.random.default_rng(23)
    base = np.array([0.30, 0.62, 0.20])
    n = 0.8 + 0.3 * smooth_noise(rng, size, 4) + 0.12 * rng.standard_normal((size, size))
    rgb = np.clip(base[None, None, :] * n[..., None], 0, 1) * 255
    return Image.fromarray(rgb.astype("uint8"), "RGB").convert("RGBA")


def opaque(im):
    im = im.convert("RGBA")
    a = np.asarray(im).copy()
    a[..., 3] = 255
    return Image.fromarray(a, "RGBA")


def fmt_uv(face_uvs):
    return "[" + ", ".join("[" + ", ".join("[%.5f, %.5f]" % tuple(c) for c in face) + "]" for face in face_uvs) + "]"


def main():
    src = sys.argv[1]
    root = sys.argv[2] if len(sys.argv) > 2 else "."
    zf = {n: zipfile.ZipFile(os.path.join(src, n + ".zip")) for n in ("bo_khoi_dat", "bo_cat_nuoc", "bo_co_toi_uu")}
    atlas = Image.new("RGBA", (ATLAS_W, ATLAS_H), (255, 0, 255, 255))

    def text(z, name):
        return zf[z].read(name).decode()

    def image(z, name):
        return Image.open(io.BytesIO(zf[z].read(name)))

    # grass tuft atlas (2048 -> 1024, resize premultiplies alpha internally)
    grass = image("bo_co_toi_uu", "xa/co_xa.png").convert("RGBA").resize((GRASS_SIZE, GRASS_SIZE), Image.LANCZOS)
    atlas.paste(grass, (0, 0))

    x = 0
    blocks = {}
    for key, (z, obj, png) in {
        "dirt_1": ("bo_khoi_dat", "dat_1/dat_1_12tris.obj", "dat_1/dat_1.png"),
        "dirt_2": ("bo_khoi_dat", "dat_2/dat_2_12tris.obj", "dat_2/dat_2.png"),
        "dirt_3": ("bo_khoi_dat", "dat_3/dat_3_12tris.obj", "dat_3/dat_3.png"),
        "sand_white": ("bo_cat_nuoc", "cat_trang.obj", "cat_trang.png"),
        "sand_yellow": ("bo_cat_nuoc", "cat_vang.obj", "cat_vang.png"),
        "sand_shell": ("bo_cat_nuoc", "cat_vo_so.obj", "cat_vo_so.png"),
    }.items():
        im = opaque(image(z, png))
        assert im.size == (128, 64), (key, im.size)
        atlas.paste(im, (x, ROW1_Y))
        blocks[key] = block_face_uvs(text(z, obj), (x, ROW1_Y), im.size)
        x += 128

    # water: 16 animation frames (32x512 strip) laid out as an 8x2 grid; frame 0 is the static texture the model UVs point at
    strip = image("bo_cat_nuoc", "nuoc_16frame.png").convert("RGBA")
    assert strip.size == (32, 512), strip.size
    for k in range(16):
        atlas.paste(strip.crop((0, 32 * k, 32, 32 * k + 32)), (WATER_X + (k % 8) * 32, ROW1_Y + (k // 8) * 32))
    blocks["water"] = block_face_uvs(text("bo_cat_nuoc", "nuoc_day.obj"), (WATER_X, ROW1_Y), (32, 32))
    atlas.paste(make_stone(), (32, ROW2_Y))
    blocks["stone"] = flat_face_uvs(32, ROW2_Y, 32, 32)
    atlas.paste(make_grass_top(), (64, ROW2_Y))
    blocks["grass_top"] = flat_face_uvs(64, ROW2_Y, 32, 32)
    atlas.paste(Image.new("RGBA", (8, 8), (255, 255, 255, 255)), (96, ROW2_Y))
    blocks["white"] = flat_face_uvs(96, ROW2_Y, 8, 8, inset=2)

    tufts = []
    names = sorted(n for n in zf["bo_co_toi_uu"].namelist() if n.startswith("xa/") and n.endswith("_xa.obj"))
    assert len(names) == 12, names
    for n in names:
        v, vt, faces = parse_obj(text("bo_co_toi_uu", n))
        uniq, verts, idx = {}, [], []
        for tri in faces:
            for vi, ti in tri:
                if (vi, ti) not in uniq:
                    uniq[(vi, ti)] = len(verts)
                    verts.append((v[vi], vt[ti]))
                idx.append(uniq[(vi, ti)])
        tufts.append((n, verts, idx))

    os.makedirs(os.path.join(root, "engine/android/assets"), exist_ok=True)
    with open(os.path.join(root, "engine/android/assets/ground_atlas.rgba"), "wb") as f:
        f.write(atlas.tobytes())

    o = ["//! @generated by tools/asset_pipeline/pack_ground.py - do not edit by hand.",
         "//! Ground texture atlas (RGBA8, row-major, top row first) and per-face UVs of the ground block set.", "",
         f"pub const ATLAS_W: u32 = {ATLAS_W};", f"pub const ATLAS_H: u32 = {ATLAS_H};", "",
         "#[rustfmt::skip]", 'pub const ATLAS_RGBA: &[u8] = include_bytes!("../assets/ground_atlas.rgba");',
         "const _: () = assert!(ATLAS_RGBA.len() == (ATLAS_W * ATLAS_H * 4) as usize);", "",
         "/// UV of each corner of each face: `[face][corner] = [u, v]` (corner order matches the mesher).",
         "pub type FaceUv = [[[f32; 2]; 4]; 6];", "",
         "/// UV size of one 32x32 water animation frame (frames are an 8x2 grid starting at the water block UVs).",
         "pub const WATER_FRAME_UV: [f32; 2] = [32.0 / ATLAS_W as f32, 32.0 / ATLAS_H as f32];", ""]
    o += ["#[rustfmt::skip]", "pub static DIRT: [FaceUv; 3] = [" + ", ".join(fmt_uv(blocks[k]) for k in ("dirt_1", "dirt_2", "dirt_3")) + "];", ""]
    o += ["#[rustfmt::skip]", "pub static SAND: [FaceUv; 3] = [" + ", ".join(fmt_uv(blocks[k]) for k in ("sand_yellow", "sand_white", "sand_shell")) + "];", ""]
    for name, key in (("WATER", "water"), ("STONE", "stone"), ("GRASS_TOP", "grass_top"), ("WHITE", "white")):
        o += ["#[rustfmt::skip]", f"pub static {name}: FaceUv = {fmt_uv(blocks[key])};", ""]
    o += ["pub struct Tuft {", "    pub verts: &'static [([f32; 3], [f32; 2])],", "    pub indices: &'static [u16],", "}", "",
          "/// Grass/flower tuft cards (far-LOD models), origin at the base centre.", "#[rustfmt::skip]", f"pub static TUFTS: [Tuft; {len(tufts)}] = ["]
    for n, verts, idx in tufts:
        vs = ", ".join("([%.4f, %.4f, %.4f], [%.5f, %.5f])" % (p[0], p[1], p[2], t[0] * GRASS_SIZE / ATLAS_W, (1 - t[1]) * GRASS_SIZE / ATLAS_H) for p, t in verts)
        o.append(f"    // {n}")
        o.append(f"    Tuft {{ verts: &[{vs}], indices: &[{', '.join(map(str, idx))}] }},")
    o.append("];")
    with open(os.path.join(root, "engine/android/src/assets.rs"), "w") as f:
        f.write("\n".join(o) + "\n")
    print("atlas", atlas.size, "tufts", len(tufts), "blocks", sorted(blocks))


if __name__ == "__main__":
    main()
