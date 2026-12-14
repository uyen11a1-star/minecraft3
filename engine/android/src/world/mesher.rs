//! Turns a chunk into triangles: hidden faces are culled, every vertex gets a colour with directional
//! shading and ambient occlusion baked in.
use super::block::{Block, Face};
use super::chunk::{Chunk, CH, CS};
use super::noise::{hash2, rand01};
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
    pub indices: Vec<u32>,
}

struct View<'a> {
    c: &'a Chunk,
    nb: &'a Neighbors<'a>,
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
type FaceDef = ([i32; 3], [i32; 3], [i32; 3], Face, f32);
const FACES: [FaceDef; 6] = [
    ([1, 0, 0], [0, 0, -1], [0, 1, 0], Face::Side, 0.78),
    ([-1, 0, 0], [0, 0, 1], [0, 1, 0], Face::Side, 0.70),
    ([0, 1, 0], [1, 0, 0], [0, 0, -1], Face::Top, 1.00),
    ([0, -1, 0], [1, 0, 0], [0, 0, 1], Face::Bottom, 0.50),
    ([0, 0, 1], [1, 0, 0], [0, 1, 0], Face::Side, 0.88),
    ([0, 0, -1], [-1, 0, 0], [0, 1, 0], Face::Side, 0.82),
];
const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
const AO: [f32; 4] = [0.50, 0.68, 0.84, 1.00];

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
    let view = View { c: chunk, nb };
    let mut mesh = ChunkMesh {
        verts: Vec::with_capacity(4096),
        indices: Vec::with_capacity(6144),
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
                let var = 0.94 + 0.12 * rand01(hash2(ox + p[0] * 7 + p[1] * 131, oz + p[2] * 13 + p[1] * 17, 0xC0FFEE));
                for (n, u, w, face, shade) in FACES {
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
                    for (i, (su, sv)) in CORNERS.iter().enumerate() {
                        let mut pos = [0.0f32; 3];
                        for (k, slot) in pos.iter_mut().enumerate() {
                            *slot = p[k] as f32 + 0.5 + 0.5 * (n[k] + u[k] * su + w[k] * sv) as f32;
                        }
                        let src = if block == Block::Grass && face == Face::Side && *sv < 0 {
                            Block::Dirt.color(Face::Side)
                        } else {
                            block.color(face)
                        };
                        let k = shade * AO[ao[i]] * var;
                        mesh.verts.push(Vertex {
                            pos,
                            color: [src[0] * k, src[1] * k, src[2] * k],
                        });
                    }
                    // Split along the diagonal through the two brighter corners to avoid AO artefacts.
                    let q = if ao[0] + ao[2] >= ao[1] + ao[3] {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [1, 2, 3, 1, 3, 0]
                    };
                    mesh.indices.extend(q.iter().map(|i| base + i));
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
}
