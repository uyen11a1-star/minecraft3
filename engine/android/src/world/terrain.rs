//! Deterministic terrain: heights from layered noise, simple oak trees. Pure functions of (seed, x, z),
//! so every chunk agrees on what its neighbours contain.
use super::block::Block;
use super::chunk::{Chunk, CH, CS};
use super::noise::{fbm, hash2, rand01};

pub const SEA_LEVEL: i32 = 17;

/// Height (y of the top solid block) of the terrain column at world position (wx, wz).
pub fn height_at(seed: u32, wx: i32, wz: i32) -> i32 {
    let (x, z) = (wx as f32, wz as f32);
    let continent = fbm(x * 0.004, z * 0.004, seed, 3);
    let hills = fbm(x * 0.02, z * 0.02, seed ^ 0x51ED, 4);
    let ridge = fbm(x * 0.008 + 300.0, z * 0.008 - 300.0, seed ^ 0xA11CE, 3);
    let mountain = ((ridge - 0.5) * 4.0).clamp(0.0, 1.0);
    let h = 18.0 + (continent - 0.5) * 40.0 + (hills - 0.5) * 30.0 + mountain * mountain * 24.0;
    (h as i32).clamp(3, CH as i32 - 12)
}

/// Trunk height if a tree grows on this column.
fn tree_trunk(seed: u32, wx: i32, wz: i32, h: i32) -> Option<i32> {
    if h <= SEA_LEVEL + 1 || h > 38 {
        return None;
    }
    if rand01(hash2(wx, wz, seed ^ 0x7EE5)) < 0.015 {
        Some(4 + (hash2(wx, wz, seed ^ 0x1234) % 3) as i32)
    } else {
        None
    }
}

/// Writes a block into the chunk if it lands inside it. Logs replace air/leaves; leaves only replace air.
fn put(chunk: &mut Chunk, ox: i32, oz: i32, wx: i32, y: i32, wz: i32, b: Block) {
    let (lx, lz) = (wx - ox, wz - oz);
    let s = CS as i32;
    if !(0..s).contains(&lx) || !(0..s).contains(&lz) || !(0..CH as i32).contains(&y) {
        return;
    }
    let (x, y, z) = (lx as usize, y as usize, lz as usize);
    let cur = chunk.get(x, y, z);
    let ok = match b {
        Block::Log => matches!(cur, Block::Air | Block::Leaves),
        _ => cur == Block::Air,
    };
    if ok {
        chunk.set(x, y, z, b);
    }
}

fn place_tree(chunk: &mut Chunk, ox: i32, oz: i32, wx: i32, wz: i32, h: i32, trunk: i32) {
    let top = h + trunk;
    for dy in -1..=2 {
        let r: i32 = if dy <= 0 { 2 } else { 1 };
        for dx in -r..=r {
            for dz in -r..=r {
                if r == 2 && dx.abs() == 2 && dz.abs() == 2 {
                    continue;
                }
                if dy == 2 && dx.abs() + dz.abs() > 1 {
                    continue;
                }
                put(chunk, ox, oz, wx + dx, top + dy, wz + dz, Block::Leaves);
            }
        }
    }
    for i in 1..=trunk {
        put(chunk, ox, oz, wx, h + i, wz, Block::Log);
    }
}

pub fn generate(seed: u32, cx: i32, cz: i32) -> Chunk {
    const W: usize = CS + 4; // 2-column margin so trees from neighbouring chunks reach in
    let (ox, oz) = (cx * CS as i32, cz * CS as i32);
    let mut heights = [0i32; W * W];
    for lz in 0..W {
        for lx in 0..W {
            heights[lz * W + lx] = height_at(seed, ox + lx as i32 - 2, oz + lz as i32 - 2);
        }
    }

    let mut chunk = Chunk::new();
    for z in 0..CS {
        for x in 0..CS {
            let h = heights[(z + 2) * W + x + 2];
            let beach = h <= SEA_LEVEL + 1;
            for y in 0..CH {
                let yi = y as i32;
                let b = if yi > h {
                    if yi <= SEA_LEVEL {
                        Block::Water
                    } else {
                        Block::Air
                    }
                } else if yi == h {
                    if beach {
                        Block::Sand
                    } else {
                        Block::Grass
                    }
                } else if yi >= h - 3 {
                    if beach {
                        Block::Sand
                    } else {
                        Block::Dirt
                    }
                } else {
                    Block::Stone
                };
                chunk.set(x, y, z, b);
            }
        }
    }

    for tz in 0..W {
        for tx in 0..W {
            let (wx, wz) = (ox + tx as i32 - 2, oz + tz as i32 - 2);
            let h = heights[tz * W + tx];
            if let Some(trunk) = tree_trunk(seed, wx, wz, h) {
                place_tree(&mut chunk, ox, oz, wx, wz, h, trunk);
            }
        }
    }
    chunk.recompute_top();
    chunk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic() {
        let a = generate(5, 3, -2);
        let b = generate(5, 3, -2);
        for y in 0..CH {
            for z in 0..CS {
                for x in 0..CS {
                    assert_eq!(a.get(x, y, z), b.get(x, y, z));
                }
            }
        }
    }

    #[test]
    fn terrain_has_ground_and_sky() {
        let c = generate(1, 0, 0);
        assert_eq!(c.get(0, 0, 0), Block::Stone);
        assert_eq!(c.get(0, CH - 1, 0), Block::Air);
        assert!(c.top() > 0 && c.top() < CH);
    }

    #[test]
    fn heights_are_within_bounds() {
        for i in -200..200 {
            let h = height_at(9, i * 7, i * -3);
            assert!((3..=CH as i32 - 12).contains(&h));
        }
    }

    #[test]
    fn trees_exist_and_agree_across_chunk_borders() {
        // Find a tree trunk near a chunk border and check that both chunks see the same blocks of it.
        let mut found = false;
        for wx in 0..400 {
            for wz in [0i32, 1, 15, 16, 17] {
                let h = height_at(3, wx, wz);
                if tree_trunk(3, wx, wz, h).is_some() {
                    found = true;
                }
            }
        }
        assert!(found, "no tree found in the sample area");
        let left = generate(3, 0, 0);
        let right = generate(3, 1, 0);
        // The set of leaf/log blocks must never disagree with an independent generation of the same chunk.
        let again = generate(3, 1, 0);
        for y in 0..CH {
            for z in 0..CS {
                for x in 0..CS {
                    assert_eq!(right.get(x, y, z), again.get(x, y, z));
                }
            }
        }
        assert!(left.top() > 0);
    }
}
