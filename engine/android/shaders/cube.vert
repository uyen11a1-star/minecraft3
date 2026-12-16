#version 450
#include "common.glsl"
layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_color; // r: baked legacy shade, g: sun visibility, b: ambient occlusion x variation
layout(location = 2) in vec2 in_uv;
layout(location = 0) out vec3 v_color;
layout(location = 1) out vec2 v_uv;
layout(location = 2) out vec3 v_wpos;
layout(location = 3) out vec4 v_fog;
layout(location = 4) out float v_cs;
void main() {
    gl_Position = pc.mvp * vec4(in_pos, 1.0);
    vec3 wp = in_pos + vec3(pc.params.y, 0.0, pc.params.z);
    v_color = in_color;
    v_uv = in_uv;
    v_wpos = wp;
    if (dbg_on(4)) {
        v_fog = vec4(0.0);
        v_cs = 0.0;
    } else {
        v_fog = fog_at(wp);
        v_cs = cloud_shadow(wp);
    }
}
