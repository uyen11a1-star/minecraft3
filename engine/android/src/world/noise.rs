//! Small deterministic value-noise helpers (no dependencies).

/// Integer hash of a 2D cell, mixed with a seed.
pub fn hash2(x: i32, z: i32, seed: u32) -> u32 {
    let mut h =
        (x as u32).wrapping_mul(0x27d4_eb2d) ^ (z as u32).wrapping_mul(0x1656_67b1) ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

/// Maps a hash to `[0, 1)`.
pub fn rand01(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_216.0
}

fn lattice(ix: i32, iz: i32, seed: u32) -> f32 {
    rand01(hash2(ix, iz, seed))
}

/// Smooth bilinear value noise in `[0, 1]`.
pub fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let (x0, z0) = (x.floor(), z.floor());
    let (fx, fz) = (x - x0, z - z0);
    let (ix, iz) = (x0 as i32, z0 as i32);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let a = lattice(ix, iz, seed);
    let b = lattice(ix + 1, iz, seed);
    let c = lattice(ix, iz + 1, seed);
    let d = lattice(ix + 1, iz + 1, seed);
    let top = a + (b - a) * u;
    let bottom = c + (d - c) * u;
    top + (bottom - top) * v
}

/// Fractal sum of value noise, normalised back to `[0, 1]`.
pub fn fbm(x: f32, z: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0f32, 0.5f32, 1.0f32, 0.0f32);
    for o in 0..octaves {
        sum += amp * value_noise(x * freq, z * freq, seed.wrapping_add(o * 101));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic_and_spread() {
        assert_eq!(hash2(3, -7, 42), hash2(3, -7, 42));
        assert_ne!(hash2(3, -7, 42), hash2(-7, 3, 42));
        assert_ne!(hash2(3, -7, 42), hash2(3, -7, 43));
    }

    #[test]
    fn noise_stays_in_unit_range() {
        for i in -50..50 {
            let n = fbm(i as f32 * 0.37, i as f32 * -0.91, 7, 4);
            assert!((0.0..=1.0).contains(&n), "{n}");
        }
    }
}
