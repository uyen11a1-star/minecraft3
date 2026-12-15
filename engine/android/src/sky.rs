//! Sun and sky state shared with the shaders.
use glam::Vec3;
use std::f32::consts::TAU;

/// Direction (towards the sun) the mesher bakes its shadows for. Keep equal to `SUN_DIR` in `world/mesher.rs`.
pub const BAKED_SUN: [f32; 3] = [0.458, 0.814, 0.356];
/// false: the sun stays at `BAKED_SUN`, so the baked shadows always match the sky.
/// true: a day/night cycle (sun, colours, stars, moon). Baked shadows do not follow the sun yet, so they look wrong
/// away from midday; turn this on once shadows are re-baked or replaced by a shadow map.
pub const DAY_CYCLE: bool = false;
/// Length of a full day in seconds when `DAY_CYCLE` is on.
pub const DAY_LENGTH_SECS: f32 = 480.0;
/// Where in the day the cycle starts (0 = sunrise, 0.25 = noon, 0.5 = sunset, 0.75 = midnight).
const START_PHASE: f32 = 0.18;
/// Cloud cover 0 (clear) ..= 1 (overcast).
pub const CLOUD_COVER: f32 = 0.5;

/// Unit vector towards the sun after `time` seconds.
pub fn sun_dir(time: f32) -> Vec3 {
    if DAY_CYCLE {
        let a = (time / DAY_LENGTH_SECS + START_PHASE).fract() * TAU;
        Vec3::new(a.cos(), a.sin(), 0.35).normalize()
    } else {
        Vec3::from_array(BAKED_SUN).normalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_is_a_unit_vector_above_the_horizon_by_default() {
        let s = sun_dir(12.3);
        assert!((s.length() - 1.0).abs() < 1e-5);
        assert!(s.y > 0.5);
    }
}
