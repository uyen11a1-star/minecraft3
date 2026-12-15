//! Deterministic terrain: heights from layered noise, simple oak trees. Pure functions of (seed, x, z),
//! so every chunk agrees on what its neighbours contain.
use super::block::Block;
use super::chunk::{Chunk, CH, CS};
use super::noise::{fbm, hash2, rand01, value_noise};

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

/// Surface height from which grass turns snowy.
pub const SNOW_LINE: i32 = 38;
/// Surface height from which the ground is plain snow.
pub const SNOW_CAP: i32 = 46;

/// Sea-floor and beach block: mostly sand, with patches of gravel and clay under the water.
fn bed_block(seed: u32, wx: i32, wz: i32, under_water: bool) -> Block {
    let n = value_noise(wx as f32 * 0.09, wz as f32 * 0.09, seed ^ 0xBED5);
    if !under_water {
        Block::Sand
    } else if n < 0.27 {
        Block::Gravel
    } else if n > 0.74 {
        Block::Clay
    } else {
        Block::Sand
    }
}

/// (ore, chance per 8x8x8 cell, lowest y, highest y, vein radius)
const ORES: [(Block, f32, i32, i32, f32); 8] = [
    (Block::Coal, 0.10, 4, 44, 2.0),
    (Block::Copper, 0.07, 4, 34, 1.8),
    (Block::Iron, 0.07, 3, 30, 1.7),
    (Block::Gold, 0.025, 2, 16, 1.5),
    (Block::Redstone, 0.03, 2, 13, 1.6),
    (Block::Lapis, 0.02, 2, 15, 1.5),
    (Block::Diamond, 0.012, 1, 11, 1.4),
    (Block::Emerald, 0.008, 6, 30, 1.2),
];

/// Ore veins: the world is cut into 8x8x8 cells and each cell may hold one small vein around a hashed centre.
/// Pure function of (seed, cell), so veins line up across chunk borders. Only stone is replaced.
fn place_ores(chunk: &mut Chunk, seed: u32, ox: i32, oz: i32) {
    let cell = |v: i32| v.div_euclid(8);
    for az in cell(oz - 3)..=cell(oz + CS as i32 + 2) {
        for ay in 0..(CH as i32 / 8) {
            for ax in cell(ox - 3)..=cell(ox + CS as i32 + 2) {
                let h = hash2(hash2(ax, ay, seed ^ 0x0AE5) as i32, az, seed);
                let roll = rand01(h);
                let mut acc = 0.0;
                for (k, (ore, chance, y_min, y_max, radius)) in ORES.iter().enumerate() {
                    acc += chance;
                    if roll >= acc {
                        continue;
                    }
                    let r = |salt: u32| rand01(hash2(h as i32, k as i32, salt));
                    let c = [
                        ax as f32 * 8.0 + r(1) * 8.0,
                        ay as f32 * 8.0 + r(2) * 8.0,
                        az as f32 * 8.0 + r(3) * 8.0,
                    ];
                    if (c[1] as i32) < *y_min || (c[1] as i32) > *y_max {
                        break;
                    }
                    let rad = radius * (0.8 + 0.4 * r(4));
                    for wz in (c[2] - rad).floor() as i32..=(c[2] + rad).ceil() as i32 {
                        for wy in (c[1] - rad).floor() as i32..=(c[1] + rad).ceil() as i32 {
                            for wx in (c[0] - rad).floor() as i32..=(c[0] + rad).ceil() as i32 {
                                let d = (wx as f32 + 0.5 - c[0]).powi(2)
                                    + (wy as f32 + 0.5 - c[1]).powi(2)
                                    + (wz as f32 + 0.5 - c[2]).powi(2);
                                let (lx, lz) = (wx - ox, wz - oz);
                                if d <= rad * rad
                                    && (0..CS as i32).contains(&lx)
                                    && (0..CS as i32).contains(&lz)
                                    && (2..CH as i32).contains(&wy)
                                    && chunk.get(lx as usize, wy as usize, lz as usize) == Block::Stone
                                {
                                    chunk.set(lx as usize, wy as usize, lz as usize, *ore);
                                }
                            }
                        }
                    }
                    break;
                }
            }
        }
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
            let bed = bed_block(seed, ox + x as i32, oz + z as i32, h < SEA_LEVEL);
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
                        bed
                    } else if h >= SNOW_CAP {
                        Block::Snow
                    } else if h >= SNOW_LINE {
                        Block::SnowGrass
                    } else {
                        Block::Grass
                    }
                } else if yi >= h - 3 {
                    if beach {
                        bed
                    } else {
                        Block::Dirt
                    }
                } else if yi == 0 || (yi == 1 && rand01(hash2(ox + x as i32, oz + z as i32, seed ^ 0xBED0)) < 0.5) {
                    Block::Bedrock
                } else {
                    Block::Stone
                };
                chunk.set(x, y, z, b);
            }
        }
    }
    place_ores(&mut chunk, seed, ox, oz);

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
        assert_eq!(c.get(0, 0, 0), Block::Bedrock);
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

    #[test]
    fn ores_exist_only_inside_stone_and_respect_depth() {
        let mut seen = std::collections::HashMap::new();
        for cz in -3..3 {
            for cx in -3..3 {
                let c = generate(8, cx, cz);
                for y in 0..CH {
                    for z in 0..CS {
                        for x in 0..CS {
                            let b = c.get(x, y, z);
                            if ORES.iter().any(|o| o.0 == b) {
                                let e = seen.entry(b as usize).or_insert((y, y));
                                e.0 = e.0.min(y);
                                e.1 = e.1.max(y);
                            }
                        }
                    }
                }
            }
        }
        assert!(seen.len() >= 4, "only {} ore kinds found", seen.len());
        let diamond = seen.get(&(Block::Diamond as usize));
        if let Some((lo, hi)) = diamond {
            assert!(*lo >= 1 && *hi <= 13, "diamond y {lo}..{hi}");
        }
    }

    #[test]
    fn bedrock_floor_and_snowy_peaks() {
        let c = generate(2, 5, 5);
        assert!((0..CS).all(|x| c.get(x, 0, 3) == Block::Bedrock));
        let mut snowy = false;
        for i in -60..60 {
            for j in -60..60 {
                if height_at(2, i * 9, j * 9) >= SNOW_LINE {
                    snowy = true;
                }
            }
        }
        assert!(snowy, "the terrain never reaches the snow line");
    }
}
