//! Turns a chunk into triangles: hidden faces are culled, every vertex gets a colour with directional
//! shading and ambient occlusion baked in.
use super::block::Block;
use super::chunk::{Chunk, CH, CS};
use super::noise::{hash2, rand01, value_noise};
use crate::assets::{self, FaceUv};
use crate::renderer::Vertex;

pub struct Neighbors<'a> {
    pub nx: &'a Chunk,
    pub px: &'a Chunk,
    pub nz: &'a Chunk,
    pub pz: &'a Chunk,
}

#[derive(Default)]
pub struct ChunkMesh {
    pub verts: Vec<Vertex>,
    /// Opaque triangles.
    pub indices: Vec<u32>,
    /// Water triangles, drawn in a separate translucent pass.
    pub water_indices: Vec<u32>,
}

struct View<'a> {
    c: &'a Chunk,
    nb: &'a Neighbors<'a>,
    /// Highest solid y in this chunk and its four neighbours (ends sun rays early).
    top: i32,
}

impl View<'_> {
    /// Block at chunk-local coordinates that may fall into a neighbouring chunk.
    /// Diagonal chunks are not available, so they read as air (only affects AO at four chunk corners).
    fn get(&self, x: i32, y: i32, z: i32) -> Block {
        if y < 0 {
            return Block::Stone;
        }
        if y >= CH as i32 {
            return Block::Air;
        }
        let s = CS as i32;
        let in_x = (0..s).contains(&x);
        let in_z = (0..s).contains(&z);
        let chunk = match (in_x, in_z) {
            (true, true) => self.c,
            (false, true) => {
                if x < 0 {
                    self.nb.nx
                } else {
                    self.nb.px
                }
            }
            (true, false) => {
                if z < 0 {
                    self.nb.nz
                } else {
                    self.nb.pz
                }
            }
            (false, false) => return Block::Air,
        };
        chunk.get(x.rem_euclid(s) as usize, y as usize, z.rem_euclid(s) as usize)
    }
}

/// (normal, u axis, v axis, face kind, directional shade). u × v = normal, so quads are counter-clockwise.
type FaceDef = ([i32; 3], [i32; 3], [i32; 3], f32);
const FACES: [FaceDef; 6] = [
    ([1, 0, 0], [0, 0, -1], [0, 1, 0], 0.78),
    ([-1, 0, 0], [0, 0, 1], [0, 1, 0], 0.70),
    ([0, 1, 0], [1, 0, 0], [0, 0, -1], 1.00),
    ([0, -1, 0], [1, 0, 0], [0, 0, 1], 0.50),
    ([0, 0, 1], [1, 0, 0], [0, 1, 0], 0.88),
    ([0, 0, -1], [-1, 0, 0], [0, 1, 0], 0.82),
];
const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
const AO: [f32; 4] = [0.50, 0.68, 0.84, 1.00];

/// Height of a water surface inside its block; the water vertex shader waves the lowered vertices.
const WATER_LEVEL: f32 = 0.9;
/// Fixed sun (normalised) and how dark a vertex gets when blocks stand between it and the sun.
const SUN_DIR: [f32; 3] = [0.458, 0.814, 0.356];
const SHADOW: f32 = 0.55;
const SUN_STEPS: usize = 24;
const SUN_STEP: f32 = 0.6;

/// Vertex colour channels: r = legacy baked brightness, g = sun visibility 0..1 (0 = shadowed, soft across a face),
/// b = ambient occlusion x per-block variation. The shaders light the surface from g and b with the live sun.
fn visibility(lit: f32) -> f32 {
    ((lit - SHADOW) / (1.0 - SHADOW)).clamp(0.0, 1.0)
}

/// 1.0 if the chunk-local point `q` can see the sun, `SHADOW` if a block is in the way (trees, hills, overhangs).
fn sun_light(v: &View, q: [f32; 3]) -> f32 {
    let mut p = q;
    for _ in 0..SUN_STEPS {
        p[0] += SUN_DIR[0] * SUN_STEP;
        p[1] += SUN_DIR[1] * SUN_STEP;
        p[2] += SUN_DIR[2] * SUN_STEP;
        if p[1] >= (v.top + 2) as f32 {
            return 1.0;
        }
        if v.get(p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32)
            .is_opaque()
        {
            return SHADOW;
        }
    }
    1.0
}

/// Share of grass blocks that carry a grass/flower tuft.
const TUFT_CHANCE: f32 = 0.30;

/// Sand colour patches (yellow, white, shell) follow low-frequency noise so they come in clumps.
fn sand_variant(wx: i32, wz: i32) -> usize {
    let n = value_noise(wx as f32 * 0.07, wz as f32 * 0.07, 0x5A9D);
    if n > 0.62 {
        1
    } else if n < 0.17 {
        2
    } else {
        0
    }
}

/// Atlas UVs of one block. Dirt, logs and leaves pick one of three variants per block.
pub(super) fn block_uv(block: Block, wx: i32, wy: i32, wz: i32) -> &'static FaceUv {
    let pick = |salt: u32| (hash2(wx.wrapping_mul(31) ^ wy, wz, salt) % 3) as usize;
    match block {
        Block::Air | Block::Stone => &assets::STONE,
        Block::Grass => &assets::GRASS,
        Block::SnowGrass => &assets::SNOW_GRASS,
        Block::Dirt => &assets::DIRT[pick(0xD1A7)],
        Block::Bedrock => &assets::BEDROCK,
        Block::Sand => &assets::SAND[sand_variant(wx, wz)],
        Block::Gravel => &assets::GRAVEL,
        Block::Clay => &assets::CLAY,
        Block::Snow => &assets::SNOW,
        Block::Water => &assets::WATER,
        Block::Log => &assets::LOG[pick(0x106)],
        Block::Leaves => &assets::LEAVES[pick(0x1EAF)],
        Block::Coal => &assets::COAL,
        Block::Copper => &assets::COPPER,
        Block::Iron => &assets::IRON,
        Block::Gold => &assets::GOLD,
        Block::Diamond => &assets::DIAMOND,
        Block::Redstone => &assets::REDSTONE,
        Block::Lapis => &assets::LAPIS,
        Block::Emerald => &assets::EMERALD,
    }
}

/// Adds one grass/flower card on top of the grass block at `p` (chunk-local), if this column gets one.
fn add_tuft(mesh: &mut ChunkMesh, view: &View, p: [i32; 3], wx: i32, wz: i32) {
    let r = |salt: u32| rand01(hash2(wx, wz, salt));
    if r(0x7A57) >= TUFT_CHANCE {
        return;
    }
    let tuft = &assets::TUFTS[(hash2(wx, wz, 0x7ABC) % assets::TUFTS.len() as u32) as usize];
    let (s, c) = (r(0xA46) * std::f32::consts::TAU).sin_cos();
    let scale = 0.85 + 0.3 * r(0x5CA1);
    let (cx, cz) = (
        p[0] as f32 + 0.5 + r(0x11) * 0.5 - 0.25,
        p[2] as f32 + 0.5 + r(0x22) * 0.5 - 0.25,
    );
    let var = 0.88 + 0.12 * r(0x33);
    let lit = sun_light(view, [cx, p[1] as f32 + 1.1, cz]);
    let shade = var * lit;
    let base = mesh.verts.len() as u32;
    for (v, uv) in tuft.verts {
        let (x, z) = (v[0] * scale, v[2] * scale);
        mesh.verts.push(Vertex {
            pos: [cx + x * c + z * s, p[1] as f32 + 1.0 + v[1] * scale, cz - x * s + z * c],
            color: [shade, visibility(lit), var],
            uv: *uv,
        });
    }
    mesh.indices.extend(tuft.indices.iter().map(|&i| base + u32::from(i)));
}

fn face_visible(block: Block, neighbour: Block) -> bool {
    if block == Block::Water {
        neighbour == Block::Air
    } else {
        !neighbour.is_opaque()
    }
}

/// 0 (fully occluded corner) ..= 3 (open) for the vertex at corner (su, sv) of a face.
fn vertex_ao(v: &View, p: [i32; 3], n: [i32; 3], u: [i32; 3], w: [i32; 3], su: i32, sv: i32) -> usize {
    let solid = |dx: i32, dy: i32, dz: i32| v.get(p[0] + n[0] + dx, p[1] + n[1] + dy, p[2] + n[2] + dz).is_opaque();
    let s1 = solid(u[0] * su, u[1] * su, u[2] * su);
    let s2 = solid(w[0] * sv, w[1] * sv, w[2] * sv);
    let c = solid(u[0] * su + w[0] * sv, u[1] * su + w[1] * sv, u[2] * su + w[2] * sv);
    if s1 && s2 {
        0
    } else {
        3 - (s1 as usize + s2 as usize + c as usize)
    }
}

/// Builds the mesh of chunk (cx, cz). Vertex positions are chunk-local; the renderer translates by the chunk origin.
pub fn build(chunk: &Chunk, nb: &Neighbors, cx: i32, cz: i32) -> ChunkMesh {
    let top = [chunk, nb.nx, nb.px, nb.nz, nb.pz]
        .iter()
        .map(|c| c.top())
        .max()
        .unwrap_or(0);
    let view = View {
        c: chunk,
        nb,
        top: top as i32,
    };
    let mut mesh = ChunkMesh {
        verts: Vec::with_capacity(4096),
        indices: Vec::with_capacity(6144),
        water_indices: Vec::new(),
    };
    let (ox, oz) = (cx * CS as i32, cz * CS as i32);
    for y in 0..=chunk.top() {
        for z in 0..CS {
            for x in 0..CS {
                let block = chunk.get(x, y, z);
                if block == Block::Air {
                    continue;
                }
                let p = [x as i32, y as i32, z as i32];
                let var = 0.88 + 0.12 * rand01(hash2(ox + p[0] * 7 + p[1] * 131, oz + p[2] * 13 + p[1] * 17, 0xC0FFEE));
                let water_top_open = block == Block::Water && view.get(p[0], p[1] + 1, p[2]) != Block::Water;
                for (fi, (n, u, w, shade)) in FACES.into_iter().enumerate() {
                    let nbk = view.get(p[0] + n[0], p[1] + n[1], p[2] + n[2]);
                    if !face_visible(block, nbk) {
                        continue;
                    }
                    let mut ao = [3usize; 4];
                    if block != Block::Water {
                        for (i, (su, sv)) in CORNERS.iter().enumerate() {
                            ao[i] = vertex_ao(&view, p, n, u, w, *su, *sv);
                        }
                    }
                    let base = mesh.verts.len() as u32;
                    let uvs = block_uv(block, ox + p[0], p[1], oz + p[2]);
                    for (i, (su, sv)) in CORNERS.iter().enumerate() {
                        let mut pos = [0.0f32; 3];
                        for (k, slot) in pos.iter_mut().enumerate() {
                            *slot = p[k] as f32 + 0.5 + 0.5 * (n[k] + u[k] * su + w[k] * sv) as f32;
                        }
                        if water_top_open && pos[1] > p[1] as f32 + 0.99 {
                            pos[1] = p[1] as f32 + WATER_LEVEL;
                        }
                        let sun_facing =
                            n[0] as f32 * SUN_DIR[0] + n[1] as f32 * SUN_DIR[1] + n[2] as f32 * SUN_DIR[2] > 0.05;
                        let lit = if block != Block::Water && sun_facing {
                            sun_light(
                                &view,
                                [
                                    pos[0] + n[0] as f32 * 0.1,
                                    pos[1] + n[1] as f32 * 0.1,
                                    pos[2] + n[2] as f32 * 0.1,
                                ],
                            )
                        } else {
                            1.0
                        };
                        let k = shade * AO[ao[i]] * var * lit;
                        mesh.verts.push(Vertex {
                            pos,
                            color: [k, visibility(lit), AO[ao[i]] * var],
                            uv: uvs[fi][i],
                        });
                    }
                    // Split along the diagonal through the two brighter corners to avoid AO artefacts.
                    let q = if ao[0] + ao[2] >= ao[1] + ao[3] {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [1, 2, 3, 1, 3, 0]
                    };
                    let target = if block == Block::Water {
                        &mut mesh.water_indices
                    } else {
                        &mut mesh.indices
                    };
                    target.extend(q.iter().map(|i| base + i));
                }
                if block == Block::Grass && view.get(p[0], p[1] + 1, p[2]) == Block::Air {
                    add_tuft(&mut mesh, &view, p, ox + p[0], oz + p[2]);
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_with(c: &Chunk, nb: &Neighbors) -> ChunkMesh {
        build(c, nb, 0, 0)
    }

    #[test]
    fn single_block_has_six_faces() {
        let mut c = Chunk::new();
        c.set(5, 5, 5, Block::Stone);
        c.recompute_top();
        let e = Chunk::new();
        let m = build_with(
            &c,
            &Neighbors {
                nx: &e,
                px: &e,
                nz: &e,
                pz: &e,
            },
        );
        assert_eq!(m.verts.len(), 24);
        assert_eq!(m.indices.len(), 36);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.verts.len()));
    }

    #[test]
    fn shared_faces_are_culled() {
        let mut c = Chunk::new();
        c.set(5, 5, 5, Block::Stone);
        c.set(6, 5, 5, Block::Dirt);
        c.recompute_top();
        let e = Chunk::new();
        let m = build_with(
            &c,
            &Neighbors {
                nx: &e,
                px: &e,
                nz: &e,
                pz: &e,
            },
        );
        assert_eq!(m.verts.len(), 10 * 4);
    }

    #[test]
    fn faces_toward_a_solid_neighbour_chunk_are_culled() {
        let mut c = Chunk::new();
        c.set(0, 5, 5, Block::Stone);
        c.recompute_top();
        let e = Chunk::new();
        let mut wall = Chunk::new();
        wall.set(CS - 1, 5, 5, Block::Stone);
        let m = build_with(
            &c,
            &Neighbors {
                nx: &wall,
                px: &e,
                nz: &e,
                pz: &e,
            },
        );
        assert_eq!(m.verts.len(), 5 * 4);
    }

    #[test]
    fn water_only_shows_faces_toward_air() {
        let mut c = Chunk::new();
        c.set(5, 5, 5, Block::Water);
        c.set(6, 5, 5, Block::Water);
        c.recompute_top();
        let e = Chunk::new();
        let m = build_with(
            &c,
            &Neighbors {
                nx: &e,
                px: &e,
                nz: &e,
                pz: &e,
            },
        );
        assert_eq!(m.verts.len(), 10 * 4);
    }

    #[test]
    fn vertices_stay_inside_the_chunk_box() {
        let mut c = Chunk::new();
        for x in 0..CS {
            for z in 0..CS {
                c.set(x, 0, z, Block::Stone);
            }
        }
        c.recompute_top();
        let e = Chunk::new();
        let m = build_with(
            &c,
            &Neighbors {
                nx: &e,
                px: &e,
                nz: &e,
                pz: &e,
            },
        );
        assert!(!m.verts.is_empty());
        for v in &m.verts {
            assert!((0.0..=CS as f32).contains(&v.pos[0]));
            assert!((0.0..=CH as f32).contains(&v.pos[1]));
            assert!((0.0..=CS as f32).contains(&v.pos[2]));
            assert!(v.color.iter().all(|c| (0.0..=1.0).contains(c)));
        }
    }

    #[test]
    fn terrain_mesh_has_valid_uvs_tufts_and_indices() {
        use super::super::terrain;
        let chunks: Vec<Chunk> = (0..9).map(|i| terrain::generate(4, i % 3, i / 3)).collect();
        let c = |dx: usize, dz: usize| &chunks[dz * 3 + dx];
        let m = build(
            c(1, 1),
            &Neighbors {
                nx: c(0, 1),
                px: c(2, 1),
                nz: c(1, 0),
                pz: c(1, 2),
            },
            1,
            1,
        );
        assert!(!m.verts.is_empty());
        assert!(m.indices.iter().all(|&i| (i as usize) < m.verts.len()));
        assert!(m.verts.iter().all(|v| v.uv.iter().all(|t| (0.0..=1.0).contains(t))));
        let tuft_verts: usize = assets::TUFTS.iter().map(|t| t.verts.len()).min().unwrap();
        assert!(m.verts.len() > tuft_verts, "expected some tufts on the grass");
    }

    #[test]
    fn atlas_data_is_consistent() {
        assert_eq!(
            assets::ATLAS_RGBA.len(),
            (assets::ATLAS_W * assets::ATLAS_H * 4) as usize
        );
        for t in assets::TUFTS.iter() {
            assert!(t.indices.iter().all(|&i| (i as usize) < t.verts.len()));
            assert_eq!(t.indices.len() % 3, 0);
        }
        let singles = [
            &assets::WATER,
            &assets::GRASS,
            &assets::SNOW_GRASS,
            &assets::STONE,
            &assets::BEDROCK,
            &assets::GRAVEL,
            &assets::CLAY,
            &assets::SNOW,
            &assets::COAL,
            &assets::COPPER,
            &assets::IRON,
            &assets::GOLD,
            &assets::DIAMOND,
            &assets::REDSTONE,
            &assets::LAPIS,
            &assets::EMERALD,
        ];
        let all = assets::DIRT
            .iter()
            .chain(assets::SAND.iter())
            .chain(assets::LOG.iter())
            .chain(assets::LEAVES.iter());
        for f in all.chain(singles) {
            assert!(f.iter().flatten().flatten().all(|t| (0.0..=1.0).contains(t)));
        }
    }

    #[test]
    fn water_goes_to_its_own_index_list_and_is_lowered() {
        let mut c = Chunk::new();
        c.set(5, 5, 5, Block::Water);
        c.recompute_top();
        let e = Chunk::new();
        let m = build_with(
            &c,
            &Neighbors {
                nx: &e,
                px: &e,
                nz: &e,
                pz: &e,
            },
        );
        assert!(m.indices.is_empty());
        assert_eq!(m.water_indices.len(), 36);
        let highest = m.verts.iter().map(|v| v.pos[1]).fold(0.0f32, f32::max);
        assert!((highest - 5.9).abs() < 1e-4, "{highest}");
    }

    #[test]
    fn blocks_in_the_way_of_the_sun_darken_vertices() {
        let e = Chunk::new();
        let nb = Neighbors {
            nx: &e,
            px: &e,
            nz: &e,
            pz: &e,
        };
        let mut open = Chunk::new();
        open.set(8, 5, 8, Block::Stone);
        open.recompute_top();
        let mut covered = Chunk::new();
        covered.set(8, 5, 8, Block::Stone);
        for x in 6..11 {
            for z in 6..11 {
                covered.set(x, 8, z, Block::Stone);
            }
        }
        covered.recompute_top();
        // The stone is the first block meshed; its top face is the third face (vertices 8..12).
        let brightest_top = |m: &ChunkMesh| m.verts[8..12].iter().map(|v| v.color[0]).fold(0.0f32, f32::max);
        let lit = brightest_top(&build_with(&open, &nb));
        let shaded = brightest_top(&build_with(&covered, &nb));
        assert!(shaded < lit * 0.7, "lit {lit} shaded {shaded}");
    }
}
