//! Voxel world: chunk streaming around the camera, terrain generation and meshing with a per-frame time budget.
mod block;
mod chunk;
mod lod;
mod mesher;
mod noise;
mod terrain;

use crate::renderer::{MeshId, Vertex};
use chunk::{Chunk, CH, CS};
use glam::{Mat4, Vec3, Vec4};
use mesher::Neighbors;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const EYE_HEIGHT: f32 = 1.7;

/// Where finished meshes go. Implemented by the renderer; tests use a mock.
pub trait MeshSink {
    fn upload(&mut self, verts: &[Vertex], indices: &[u32], water: &[u32]) -> Result<MeshId, String>;
    fn retire(&mut self, id: MeshId);
}

type Key = (i32, i32);

/// Chunks inside the near ring where distant tiles still overlap the real chunks (they hide under them).
const LOD_OVERLAP: i32 = 3;
/// A distant tile is rebuilt once the player has moved more than this many chunks from where it was cut.
const LOD_REBUILD_MOVE: i32 = 2;

/// One distant-terrain tile and the player chunk its near-ring cut-out was made for.
struct LodTile {
    id: Option<MeshId>,
    center: Key,
    excluded: bool,
}

pub struct World {
    seed: u32,
    radius: i32,
    chunks: HashMap<Key, Chunk>,
    /// `None` = chunk meshed but has nothing to draw (or the upload failed).
    meshes: HashMap<Key, Option<MeshId>>,
    center: Option<Key>,
    /// Chunks still to generate, farthest first so `pop()` yields the nearest.
    pending_gen: Vec<Key>,
    /// Every chunk inside the view radius, nearest first.
    mesh_order: Vec<Key>,
    /// Radius of the distant terrain in chunks, 0 = off.
    lod_radius: i32,
    lod: HashMap<Key, LodTile>,
    /// Distant tiles in range, nearest first.
    lod_order: Vec<Key>,
}

fn chunk_of(v: f32) -> i32 {
    (v / CS as f32).floor() as i32
}

fn cheb(a: Key, b: Key) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

fn dist2(a: Key, b: Key) -> i32 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}

fn frustum_planes(m: Mat4) -> [Vec4; 6] {
    let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
    // Clip space: -w <= x,y <= w and 0 <= z <= w (Vulkan depth range).
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2]
}

fn aabb_visible(planes: &[Vec4; 6], min: Vec3, max: Vec3) -> bool {
    planes.iter().all(|p| {
        let x = if p.x >= 0.0 { max.x } else { min.x };
        let y = if p.y >= 0.0 { max.y } else { min.y };
        let z = if p.z >= 0.0 { max.z } else { min.z };
        p.x * x + p.y * y + p.z * z + p.w >= 0.0
    })
}

impl World {
    pub fn new(seed: u32, radius: i32) -> Self {
        Self {
            seed,
            radius,
            chunks: HashMap::new(),
            meshes: HashMap::new(),
            center: None,
            pending_gen: Vec::new(),
            mesh_order: Vec::new(),
            lod_radius: 0,
            lod: HashMap::new(),
            lod_order: Vec::new(),
        }
    }

    /// Like `new`, plus coarse distant terrain out to `lod_radius` chunks.
    pub fn with_lod(seed: u32, radius: i32, lod_radius: i32) -> Self {
        let mut w = Self::new(seed, radius);
        w.lod_radius = lod_radius;
        w
    }

    /// Standing height (y of the walkable surface) at a world position; water counts as its surface.
    pub fn ground_height(&self, x: f32, z: f32) -> f32 {
        let h = terrain::height_at(self.seed, x.floor() as i32, z.floor() as i32);
        (h.max(terrain::SEA_LEVEL) + 1) as f32
    }

    pub fn spawn_point(&self) -> Vec3 {
        Vec3::new(8.5, self.ground_height(8.5, 8.5) + EYE_HEIGHT, 8.5)
    }

    /// Streams chunks around `pos`, spending at most `budget` on generation and meshing this frame.
    pub fn update(&mut self, pos: Vec3, budget: Duration, sink: &mut dyn MeshSink) {
        let cc = (chunk_of(pos.x), chunk_of(pos.z));
        if self.center != Some(cc) {
            self.recenter(cc, sink);
        }
        let start = Instant::now();
        while start.elapsed() < budget {
            if let Some(key) = self.next_meshable() {
                self.build_mesh(key, sink);
            } else if let Some(key) = self.pending_gen.pop() {
                self.chunks.insert(key, terrain::generate(self.seed, key.0, key.1));
            } else if let Some(key) = self.next_lod() {
                self.build_lod(key, sink);
            } else {
                break;
            }
        }
    }

    fn recenter(&mut self, cc: Key, sink: &mut dyn MeshSink) {
        self.center = Some(cc);
        let r = self.radius;
        let far = |k: &Key, limit: i32| (k.0 - cc.0).abs().max((k.1 - cc.1).abs()) > limit;
        self.chunks.retain(|k, _| !far(k, r + 2));
        let gone: Vec<Key> = self.meshes.keys().copied().filter(|k| far(k, r + 1)).collect();
        for k in gone {
            if let Some(Some(id)) = self.meshes.remove(&k) {
                sink.retire(id);
            }
        }
        self.pending_gen.clear();
        self.mesh_order.clear();
        for dz in -(r + 1)..=(r + 1) {
            for dx in -(r + 1)..=(r + 1) {
                let k = (cc.0 + dx, cc.1 + dz);
                if !self.chunks.contains_key(&k) {
                    self.pending_gen.push(k);
                }
                if dx.abs() <= r && dz.abs() <= r {
                    self.mesh_order.push(k);
                }
            }
        }
        self.pending_gen.sort_by_key(|k| -dist2(*k, cc));
        self.mesh_order.sort_by_key(|k| dist2(*k, cc));

        self.lod_order = self.lod_tiles(cc);
        let keep: std::collections::HashSet<Key> = self.lod_order.iter().copied().collect();
        let stale: Vec<Key> = self.lod.keys().copied().filter(|k| !keep.contains(k)).collect();
        for k in stale {
            if let Some(LodTile { id: Some(id), .. }) = self.lod.remove(&k) {
                sink.retire(id);
            }
        }
    }

    /// Chunks around the player that never need distant ground (it would be fully hidden).
    fn lod_inner(&self) -> i32 {
        self.radius - LOD_OVERLAP
    }

    /// Does tile `k` overlap the part of the near ring that is cut out of distant tiles?
    fn lod_touches_near(&self, k: Key, c: Key) -> bool {
        let inner = self.lod_inner();
        let (x0, z0) = (k.0 * lod::TILE_CHUNKS, k.1 * lod::TILE_CHUNKS);
        let last = lod::TILE_CHUNKS - 1;
        x0 <= c.0 + inner && x0 + last >= c.0 - inner && z0 <= c.1 + inner && z0 + last >= c.1 - inner
    }

    /// Distant tiles within range of chunk `cc`, nearest first, without the ones completely inside the near ring.
    fn lod_tiles(&self, cc: Key) -> Vec<Key> {
        if self.lod_radius <= 0 {
            return Vec::new();
        }
        let t = (self.lod_radius + lod::TILE_CHUNKS - 1) / lod::TILE_CHUNKS;
        let tc = (cc.0.div_euclid(lod::TILE_CHUNKS), cc.1.div_euclid(lod::TILE_CHUNKS));
        let inner = self.lod_inner();
        let last = lod::TILE_CHUNKS - 1;
        let mut tiles = Vec::new();
        for dz in -t..=t {
            for dx in -t..=t {
                let k = (tc.0 + dx, tc.1 + dz);
                let (x0, z0) = (k.0 * lod::TILE_CHUNKS, k.1 * lod::TILE_CHUNKS);
                let inside =
                    x0 >= cc.0 - inner && x0 + last <= cc.0 + inner && z0 >= cc.1 - inner && z0 + last <= cc.1 + inner;
                if !inside {
                    tiles.push(k);
                }
            }
        }
        tiles.sort_by_key(|k| dist2(*k, tc));
        tiles
    }

    /// Nearest distant tile that is missing, or whose cut-out no longer matches where the player is.
    fn next_lod(&self) -> Option<Key> {
        let c = self.center?;
        self.lod_order.iter().copied().find(|k| match self.lod.get(k) {
            None => true,
            Some(t) => (t.excluded || self.lod_touches_near(*k, c)) && cheb(c, t.center) > LOD_REBUILD_MOVE,
        })
    }

    fn build_lod(&mut self, key: Key, sink: &mut dyn MeshSink) {
        let c = self.center.unwrap_or((0, 0));
        let inner = self.lod_inner();
        let skip = (inner >= 0).then_some((c, inner));
        let mesh = lod::build_tile(self.seed, key.0, key.1, skip);
        let id = if mesh.verts.is_empty() {
            None
        } else {
            match sink.upload(&mesh.verts, &mesh.indices, &mesh.water) {
                Ok(id) => Some(id),
                Err(e) => {
                    log::error!("distant tile {key:?} upload failed: {e}");
                    None
                }
            }
        };
        let tile = LodTile {
            id,
            center: c,
            excluded: mesh.skipped > 0,
        };
        if let Some(LodTile { id: Some(old), .. }) = self.lod.insert(key, tile) {
            sink.retire(old);
        }
    }

    /// Nearest chunk that has no mesh yet and whose four neighbours are generated.
    fn next_meshable(&self) -> Option<Key> {
        self.mesh_order.iter().copied().find(|k| {
            !self.meshes.contains_key(k)
                && [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)]
                    .iter()
                    .all(|(dx, dz)| self.chunks.contains_key(&(k.0 + dx, k.1 + dz)))
        })
    }

    fn build_mesh(&mut self, key: Key, sink: &mut dyn MeshSink) {
        let mesh = {
            let get = |dx: i32, dz: i32| self.chunks.get(&(key.0 + dx, key.1 + dz));
            match (get(0, 0), get(-1, 0), get(1, 0), get(0, -1), get(0, 1)) {
                (Some(c), Some(nx), Some(px), Some(nz), Some(pz)) => {
                    mesher::build(c, &Neighbors { nx, px, nz, pz }, key.0, key.1)
                }
                _ => return,
            }
        };
        let id = if mesh.verts.is_empty() {
            None
        } else {
            match sink.upload(&mesh.verts, &mesh.indices, &mesh.water_indices) {
                Ok(id) => Some(id),
                Err(e) => {
                    log::error!("chunk {key:?} upload failed: {e}");
                    None
                }
            }
        };
        self.meshes.insert(key, id);
    }

    /// Meshes inside the camera frustum, with their world-space origins.
    pub fn visible(&self, view_proj: Mat4) -> Vec<(MeshId, Vec3)> {
        let planes = frustum_planes(view_proj);
        let size = Vec3::new(CS as f32, CH as f32, CS as f32);
        let far_size = Vec3::new(lod::TILE as f32, CH as f32, lod::TILE as f32);
        let far = self.lod.iter().filter_map(|(k, t)| {
            let id = t.id?;
            let origin = Vec3::new((k.0 * lod::TILE) as f32, 0.0, (k.1 * lod::TILE) as f32);
            aabb_visible(&planes, origin, origin + far_size).then_some((id, origin))
        });
        self.meshes
            .iter()
            .filter_map(|(k, id)| {
                let id = (*id)?;
                let origin = Vec3::new((k.0 * CS as i32) as f32, 0.0, (k.1 * CS as i32) as f32);
                aabb_visible(&planes, origin, origin + size).then_some((id, origin))
            })
            .chain(far)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        next: usize,
        uploads: usize,
        retired: usize,
    }

    impl MeshSink for Mock {
        fn upload(&mut self, verts: &[Vertex], indices: &[u32], water: &[u32]) -> Result<MeshId, String> {
            assert!(!verts.is_empty());
            assert!(!indices.is_empty() || !water.is_empty());
            self.uploads += 1;
            self.next += 1;
            Ok(MeshId(self.next))
        }
        fn retire(&mut self, _id: MeshId) {
            self.retired += 1;
        }
    }

    const BIG: Duration = Duration::from_secs(30);

    #[test]
    fn streams_chunks_around_the_camera() {
        let mut w = World::new(1, 2);
        let mut sink = Mock::default();
        w.update(w.spawn_point(), BIG, &mut sink);
        assert!(sink.uploads > 0);
        assert_eq!(w.chunks.len(), 7 * 7); // radius 2 + 1 ring of margin
        assert!(w.meshes.len() <= 5 * 5);
    }

    #[test]
    fn far_chunks_are_unloaded_and_meshes_retired() {
        let mut w = World::new(1, 2);
        let mut sink = Mock::default();
        w.update(Vec3::new(8.0, 30.0, 8.0), BIG, &mut sink);
        let first = sink.uploads;
        w.update(Vec3::new(8.0 + 16.0 * 50.0, 30.0, 8.0), BIG, &mut sink);
        assert!(sink.retired > 0 && sink.retired <= first);
        assert!(w.chunks.len() <= 7 * 7);
    }

    #[test]
    fn zero_budget_still_makes_progress_later() {
        let mut w = World::new(2, 1);
        let mut sink = Mock::default();
        w.update(Vec3::ZERO, Duration::ZERO, &mut sink);
        assert_eq!(sink.uploads, 0);
        w.update(Vec3::ZERO, BIG, &mut sink);
        assert!(sink.uploads > 0);
    }

    #[test]
    fn frustum_culls_behind_the_camera() {
        let eye = Vec3::new(0.0, 5.0, 0.0);
        let view = Mat4::look_to_rh(eye, Vec3::NEG_Z, Vec3::Y);
        let mut proj = Mat4::perspective_rh(70f32.to_radians(), 1.5, 0.1, 200.0);
        proj.y_axis.y *= -1.0;
        let planes = frustum_planes(proj * view);
        let size = Vec3::new(16.0, 64.0, 16.0);
        let ahead = Vec3::new(-8.0, 0.0, -40.0);
        let behind = Vec3::new(-8.0, 0.0, 40.0);
        assert!(aabb_visible(&planes, ahead, ahead + size));
        assert!(!aabb_visible(&planes, behind, behind + size));
    }

    #[test]
    fn spawn_is_above_the_terrain() {
        let w = World::new(7, 2);
        let s = w.spawn_point();
        assert!(s.y >= terrain::SEA_LEVEL as f32 + 1.0 + EYE_HEIGHT);
    }

    #[test]
    fn distant_tiles_add_meshes_and_draws() {
        let pos = Vec3::new(8.0, 70.0, 8.0);
        let (mut plain, mut far) = (World::new(7, 2), World::with_lod(7, 2, 16));
        let (mut a, mut b) = (Mock::default(), Mock::default());
        plain.update(pos, Duration::from_secs(60), &mut a);
        far.update(pos, Duration::from_secs(60), &mut b);
        assert!(b.uploads > a.uploads + 10, "{} vs {}", b.uploads, a.uploads);
        let view = Mat4::perspective_rh(1.2, 1.0, 0.1, 400.0)
            * Mat4::look_at_rh(pos, pos + Vec3::new(1.0, -0.1, 0.0), Vec3::Y);
        assert!(far.visible(view).len() > plain.visible(view).len());
    }

    #[test]
    fn distant_tiles_follow_the_player() {
        let mut w = World::with_lod(7, 2, 12);
        let mut s = Mock::default();
        w.update(Vec3::new(8.0, 70.0, 8.0), Duration::from_secs(60), &mut s);
        let before = s.uploads;
        w.update(Vec3::new(600.0, 70.0, 8.0), Duration::from_secs(60), &mut s);
        assert!(s.uploads > before);
        assert!(s.retired > 0);
    }

    #[test]
    fn distant_tiles_are_rebuilt_only_after_moving_a_few_chunks() {
        let mut w = World::with_lod(7, 6, 16);
        let mut s = Mock::default();
        w.update(Vec3::new(8.0, 70.0, 8.0), Duration::from_secs(60), &mut s);
        let settled = s.uploads;
        w.update(Vec3::new(8.0 + 16.0, 70.0, 8.0), Duration::from_secs(60), &mut s);
        let one_chunk = s.uploads - settled;
        // Moving one chunk only streams the chunks at the new edge, not every distant tile again.
        assert!(one_chunk < 30, "{one_chunk}");
    }
}
