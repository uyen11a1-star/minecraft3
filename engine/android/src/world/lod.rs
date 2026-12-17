//! Distant terrain: coarse heightfield tiles drawn beyond the full-detail chunks (a Distant Horizons style far view).
//! Pure functions of (seed, tile): they sample the same `height_at` the chunk generator uses, every `STEP` blocks.
use super::block::Block;
use super::chunk::CS;
use super::mesher::block_uv;
use super::terrain::{height_at, SEA_LEVEL, SNOW_CAP, SNOW_LINE};
use crate::renderer::Vertex;

/// Tile width in chunks.
pub const TILE_CHUNKS: i32 = 4;
/// Tile width in blocks.
pub const TILE: i32 = TILE_CHUNKS * CS as i32;
/// Blocks between two height samples.
const STEP: i32 = 4;
const CELLS: i32 = TILE / STEP;
/// The far ground sits this far below the real terrain, so it hides under chunks that are already loaded.
const SINK: f32 = 2.0;
/// Same water surface height as the chunk mesher (top of a water block, lowered).
const WATER_Y: f32 = SEA_LEVEL as f32 + 0.9;

pub struct LodMesh {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub water: Vec<u32>,
    /// Cells left out because real chunks cover them.
    pub skipped: usize,
}

/// Top block of a terrain column of height `h` (mirrors `terrain::generate`).
fn surface(h: i32) -> Block {
    if h <= SEA_LEVEL + 1 {
        Block::Sand
    } else if h >= SNOW_CAP {
        Block::Snow
    } else if h >= SNOW_LINE {
        Block::SnowGrass
    } else {
        Block::Grass
    }
}

/// Middle of the block's top texture, so a whole far cell samples one flat colour.
fn top_uv(block: Block) -> [f32; 2] {
    let c = &block_uv(block, 0, 0, 0)[2];
    [
        c.iter().map(|p| p[0]).sum::<f32>() / 4.0,
        c.iter().map(|p| p[1]).sum::<f32>() / 4.0,
    ]
}

/// Mesh of tile (`tx`, `tz`). Positions are relative to the tile origin `(tx * TILE, 0, tz * TILE)`.
/// `skip = (centre chunk, radius)` leaves out the cells whose chunk is within `radius` of the centre.
pub fn build_tile(seed: u32, tx: i32, tz: i32, skip: Option<((i32, i32), i32)>) -> LodMesh {
    let n = (CELLS + 1) as usize;
    let mut h = vec![0i32; n * n];
    for gz in 0..n {
        for gx in 0..n {
            h[gz * n + gx] = height_at(seed, tx * TILE + gx as i32 * STEP, tz * TILE + gz as i32 * STEP);
        }
    }
    let mut mesh = LodMesh {
        verts: Vec::new(),
        indices: Vec::new(),
        water: Vec::new(),
        skipped: 0,
    };
    for cz in 0..CELLS {
        for cx in 0..CELLS {
            let (wx, wz) = (tx * TILE + cx * STEP, tz * TILE + cz * STEP);
            if let Some((c, r)) = skip {
                let (kx, kz) = (wx.div_euclid(CS as i32), wz.div_euclid(CS as i32));
                if (kx - c.0).abs().max((kz - c.1).abs()) <= r {
                    mesh.skipped += 1;
                    continue;
                }
            }
            let at = |dx: i32, dz: i32| h[(cz + dz) as usize * n + (cx + dx) as usize];
            // Counter-clockwise seen from above, like the mesher's top face: (x0,z1) (x1,z1) (x1,z0) (x0,z0).
            let corner = [at(0, 1), at(1, 1), at(1, 0), at(0, 0)];
            let (x0, x1) = ((cx * STEP) as f32, ((cx + 1) * STEP) as f32);
            let (z0, z1) = ((cz * STEP) as f32, ((cz + 1) * STEP) as f32);
            let xz = [(x0, z1), (x1, z1), (x1, z0), (x0, z0)];
            let avg = (corner.iter().sum::<i32>() as f32 / 4.0).round() as i32;
            let uv = top_uv(surface(avg));
            let base = mesh.verts.len() as u32;
            for (i, (x, z)) in xz.iter().enumerate() {
                mesh.verts.push(Vertex {
                    pos: [*x, corner[i] as f32 + 1.0 - SINK, *z],
                    color: [1.0, 1.0, 1.0],
                    uv,
                });
            }
            // Split along the flatter diagonal.
            let q = if (corner[0] - corner[2]).abs() <= (corner[1] - corner[3]).abs() {
                [0, 1, 2, 0, 2, 3]
            } else {
                [1, 2, 3, 1, 3, 0]
            };
            mesh.indices.extend(q.iter().map(|i| base + i));
            if avg <= SEA_LEVEL {
                let wuv = top_uv(Block::Water);
                let wbase = mesh.verts.len() as u32;
                for (x, z) in xz {
                    mesh.verts.push(Vertex {
                        pos: [x, WATER_Y, z],
                        color: [1.0, 1.0, 1.0],
                        uv: wuv,
                    });
                }
                mesh.water.extend([0, 1, 2, 0, 2, 3].iter().map(|i| wbase + i));
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_tile_has_one_quad_per_cell() {
        let m = build_tile(3, 0, 0, None);
        assert_eq!(m.skipped, 0);
        assert_eq!(m.indices.len(), (CELLS * CELLS * 6) as usize);
        assert!(m.verts.len() >= (CELLS * CELLS * 4) as usize);
        assert_eq!(m.water.len() % 6, 0);
    }

    #[test]
    fn heights_match_the_chunk_generator_so_tiles_meet_without_cracks() {
        for (tx, tz) in [(0, 0), (1, 0), (-3, 2)] {
            let m = build_tile(9, tx, tz, None);
            for v in m.verts.iter().filter(|v| v.pos[1] != WATER_Y) {
                let h = height_at(9, tx * TILE + v.pos[0] as i32, tz * TILE + v.pos[2] as i32);
                assert_eq!(v.pos[1], h as f32 + 1.0 - SINK);
            }
        }
    }

    #[test]
    fn every_triangle_faces_up() {
        let m = build_tile(5, 2, -1, None);
        for t in m.indices.chunks(3).chain(m.water.chunks(3)) {
            let p = |i: usize| glam::Vec3::from(m.verts[t[i] as usize].pos);
            let n = (p(1) - p(0)).cross(p(2) - p(0));
            assert!(n.y > 0.0, "triangle faces down or sideways: {n:?}");
        }
    }

    #[test]
    fn cells_under_loaded_chunks_are_skipped() {
        let full = build_tile(5, 0, 0, None);
        let cut = build_tile(5, 0, 0, Some(((1, 1), 1)));
        assert!(cut.skipped > 0);
        assert!(cut.verts.len() < full.verts.len());
        assert_eq!(cut.indices.len(), full.indices.len() - cut.skipped * 6);
    }

    #[test]
    fn far_ground_colours_follow_the_surface_rules() {
        assert_eq!(surface(SEA_LEVEL + 1), Block::Sand);
        assert_eq!(surface(SEA_LEVEL + 2), Block::Grass);
        assert_eq!(surface(SNOW_LINE), Block::SnowGrass);
        assert_eq!(surface(SNOW_CAP), Block::Snow);
    }
}
