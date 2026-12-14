/// Vertex layout: position (vec3) + colour tint (vec3) + atlas UV (vec2).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
}
