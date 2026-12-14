#version 450
layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_color;
layout(location = 2) in vec2 in_uv;
layout(location = 0) out vec3 v_color;
layout(location = 1) out vec2 v_uv;
layout(push_constant) uniform PC {
    mat4 mvp;
    vec4 tint;
    vec4 params; // time, chunk origin x, chunk origin z, unused
    vec4 params2; // water frame uv size (u, v)
} pc;
void main() {
    vec3 p = in_pos;
    // Only the lowered top surface (fractional y) moves; the mesher puts it at y + 0.9.
    float top = step(0.5, fract(p.y));
    vec2 w = p.xz + pc.params.yz;
    p.y += top * 0.04 * (sin(w.x * 1.7 + pc.params.x * 1.6) + sin(w.y * 1.3 + pc.params.x * 1.2));
    gl_Position = pc.mvp * vec4(p, 1.0);
    v_color = in_color * pc.tint.rgb;
    v_uv = in_uv;
}
