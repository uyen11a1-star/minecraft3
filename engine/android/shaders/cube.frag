#version 450
#include "common.glsl"
layout(location = 0) in vec3 v_color;
layout(location = 1) in vec2 v_uv;
layout(location = 2) in vec3 v_wpos;
layout(location = 3) in vec4 v_fog;
layout(location = 4) in float v_cs;
layout(location = 0) out vec4 out_color;
layout(set = 0, binding = 0) uniform texture2D u_tex;
layout(set = 0, binding = 1) uniform sampler u_samp;
void main() {
    if (dbg_on(32)) {
        out_color = vec4(0.5, 0.6, 0.5, 1.0);
        return;
    }
    vec4 t = texture(sampler2D(u_tex, u_samp), dbg_on(16) ? vec2(0.01) : v_uv);
    if (dbg_on(16)) {
        t.a = 1.0;
    }
    if (t.a < 0.5 && !dbg_on(8)) {
        discard;
    }
    if (dbg_on(2)) {
        out_color = vec4(t.rgb * 0.8, 1.0);
        return;
    }
    // Face normal from screen derivatives, flipped to face the camera (every visible face does).
    vec3 c = cross(dFdx(v_wpos), dFdy(v_wpos));
    float l = dot(c, c);
    vec3 n = l > 1e-12 ? c * inversesqrt(l) : vec3(0.0, 1.0, 0.0);
    if (dot(n, pc.tint.xyz - v_wpos) < 0.0) {
        n = -n;
    }
    vec3 lit = light_surface(n, v_color.g, v_color.b, v_cs);
    vec3 col = mix(t.rgb * lit, v_fog.rgb, v_fog.a);
    out_color = vec4(col, 1.0);
}
