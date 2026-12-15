#version 450
#include "common.glsl"
layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_color;
layout(location = 2) in vec2 in_uv;
layout(location = 0) out vec3 v_color;
layout(location = 1) out vec2 v_uv;
layout(location = 2) out vec3 v_wpos;
layout(location = 3) out vec4 v_fog;
layout(location = 4) out float v_cs;
void main() {
    vec3 p = in_pos;
    // Only the lowered top surface (fractional y) moves; the mesher puts it at y + 0.9.
    float top = step(0.5, fract(p.y));
    vec2 w = p.xz + pc.params.yz;
    p.y += top * 0.04 * (sin(w.x * 1.7 + pc.params.x * 1.6) + sin(w.y * 1.3 + pc.params.x * 1.2));
    gl_Position = pc.mvp * vec4(p, 1.0);
    vec3 wp = vec3(w.x, p.y, w.y);
    v_color = in_color;
    v_uv = in_uv;
    v_wpos = wp;
    v_fog = fog_at(wp);
    v_cs = cloud_shadow(wp);
}
