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
    if (dbg_on(64)) {
        out_color = vec4(0.1, 0.3, 0.6, 0.6);
        return;
    }
    float f = mod(floor(pc.params.x * 8.0), 16.0);
    vec2 off = vec2(mod(f, 8.0), floor(f / 8.0)) * pc.params2.xy;
    vec4 t = texture(sampler2D(u_tex, u_samp), v_uv + off);
    float time = pc.params.x;
    vec3 view = normalize(pc.tint.xyz - v_wpos);
    vec3 c = cross(dFdx(v_wpos), dFdy(v_wpos));
    float l = dot(c, c);
    vec3 n = l > 1e-12 ? c * inversesqrt(l) : vec3(0.0, 1.0, 0.0);
    if (dot(n, view) < 0.0) {
        n = -n;
    }
    // Surface ripples (same waves as the vertex shader plus a finer pair) perturb the normal of the top face.
    vec2 w = v_wpos.xz;
    float gx = 0.068 * cos(w.x * 1.7 + time * 1.6) + 0.045 * cos(w.x * 5.3 + time * 2.9 + w.y * 1.9);
    float gz = 0.052 * cos(w.y * 1.3 + time * 1.2) + 0.045 * cos(w.y * 4.7 - time * 2.3 + w.x * 2.1);
    vec3 nw = n.y > 0.5 ? normalize(vec3(-gx * 3.0, 1.0, -gz * 3.0)) : n;

    vec3 base = t.rgb * light_surface(nw, v_color.g, v_color.b, v_cs);
    float fres = 0.04 + 0.96 * pow(1.0 - max(dot(nw, view), 0.0), 4.0);
    vec3 r = reflect(-view, nw);
    r.y = max(r.y, 0.02);
    r = normalize(r);
    vec3 refl = sky_color(r, pc.sun.xyz);
    float h = pc.sun.y;
    float day = day_amount(h);
    vec3 sunC = sun_color(h);
    if (r.y > 0.03) {
        float tt = (CLOUD_H - v_wpos.y) / r.y;
        float dens = cloud_density(cloud_field(v_wpos.xz + r.xz * tt, time));
        vec3 cc = mix(vec3(0.07, 0.09, 0.17), vec3(0.62, 0.70, 0.82), day) + sunC * 0.3;
        refl = mix(refl, cc, dens * 0.8 * smoothstep(0.03, 0.25, r.y));
    }
    refl += sunC * (pow(max(dot(r, pc.sun.xyz), 0.0), 220.0) * 4.0);
    vec3 col = mix(base, refl, fres * 0.85);
    col = mix(col, v_fog.rgb, v_fog.a);
    float alpha = clamp(t.a * 1.25, 0.0, 1.0);
    out_color = vec4(col, mix(alpha, 1.0, fres * 0.7));
}
