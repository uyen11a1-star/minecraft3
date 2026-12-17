use glam::{Mat4, Vec2, Vec3};

/// Near plane distance (also used to recover the eye position from the inverse view-projection).
pub const NEAR: f32 = 0.1;
/// Far plane; reaches the distant terrain tiles.
pub const FAR: f32 = 330.0;

/// First-person camera. Yaw 0 looks toward -Z.
pub struct Camera {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            pos: Vec3::new(0.0, 1.5, 8.0),
            yaw: 0.0,
            pitch: -0.1,
        }
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp)
    }

    /// `mv.x` strafes right, `mv.y` moves forward; `look` is in pixels.
    pub fn update(&mut self, dt: f32, mv: Vec2, look: Vec2) {
        const SPEED: f32 = 5.0;
        const SENS: f32 = 0.004;
        self.yaw += look.x * SENS;
        self.pitch = (self.pitch - look.y * SENS).clamp(-1.5, 1.5);
        let (sy, cy) = self.yaw.sin_cos();
        let fwd = Vec3::new(sy, 0.0, -cy);
        let right = Vec3::new(cy, 0.0, sy);
        self.pos += (fwd * mv.y + right * mv.x) * SPEED * dt;
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_to_rh(self.pos, self.forward(), Vec3::Y)
    }

    /// Vulkan-correct projection (depth 0..1, Y flipped).
    pub fn projection(aspect: f32) -> Mat4 {
        let mut p = Mat4::perspective_rh(70f32.to_radians(), aspect, NEAR, FAR);
        p.y_axis.y *= -1.0;
        p
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_decreases_z_at_yaw_zero() {
        let mut c = Camera::new();
        let z0 = c.pos.z;
        c.update(1.0, Vec2::new(0.0, 1.0), Vec2::ZERO);
        assert!(c.pos.z < z0);
    }

    #[test]
    fn pitch_is_clamped() {
        let mut c = Camera::new();
        c.update(0.0, Vec2::ZERO, Vec2::new(0.0, -100000.0));
        assert!(c.pitch <= 1.5);
    }
}
