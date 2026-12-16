#version 450
#include "common.glsl"
layout(location = 0) in vec2 v_ndc;
layout(location = 0) out vec4 out_color;
void main() {
    vec4 n = pc.mvp * vec4(v_ndc, 0.0, 1.0);
    vec4 f = pc.mvp * vec4(v_ndc, 1.0, 1.0);
    vec3 near_p = n.xyz / n.w;
    vec3 dir = normalize(f.xyz / f.w - near_p);
    vec3 cam = near_p;
    vec3 sun = pc.sun.xyz;
    float t = pc.params.x;
    float h = sun.y;
    float day = day_amount(h);
    vec3 col = sky_color(dir, sun);
    float up = smoothstep(0.0, 0.2, dir.y);

    // stars: one point per cell of a 3D grid on the sphere, twinkling, only at night
    float night = (1.0 - day) * up;
    if (night > 0.01) {
        vec3 p = dir * 140.0;
        vec3 c = floor(p);
        float hs = hash12(c.xy + c.z * 37.1);
        float d = length(fract(p) - 0.5);
        float star = step(0.985, hs) * smoothstep(0.3, 0.0, d) * ((hs - 0.985) / 0.015 * 0.7 + 0.3);
        star *= 0.75 + 0.25 * sin(t * 3.0 + hs * 50.0);
        col += vec3(0.85, 0.9, 1.0) * star * night;
    }

    // sun and moon discs
    float sd = dot(dir, sun);
    float md = dot(dir, -sun);
    float sunDisc = smoothstep(0.9990, 0.9996, sd);
    float moonDisc = smoothstep(0.9992, 0.9996, md);
    vec3 sunC = sun_color(h);

    // clouds: one flat layer, lit from the sun side, thick parts grey underneath, silver edges
    if (dir.y > 0.005 && !dbg_on(1)) {
        float tt = (CLOUD_H - cam.y) / dir.y;
        vec2 wp = cam.xz + dir.xz * tt;
        float n0 = cloud_field(wp, t);
        float dens = cloud_density(n0);
        if (dens > 0.001) {
            vec2 sdir = normalize(sun.xz + vec2(0.0001, 0.0));
            float thickL = cloud_thick(cloud_field(wp + sdir * 14.0, t));
            float trans = exp(-thickL * 1.9);
            vec3 amb = mix(vec3(0.07, 0.09, 0.17), vec3(0.68, 0.74, 0.85), day);
            vec3 moonL = vec3(0.16, 0.20, 0.32) * (1.0 - day);
            vec3 cc = amb + sunC * (0.55 * trans) + moonL;
            cc *= 1.0 - 0.3 * cloud_thick(n0);
            float edge = dens * (1.0 - dens) * 4.0;
            cc += sunC * (pow(max(sd, 0.0), 6.0) * edge * 0.45);
            float a = dens * smoothstep(0.0, 0.16, dir.y);
            col = mix(col, cc, a);
            sunDisc *= 1.0 - a * 0.9;
            moonDisc *= 1.0 - a * 0.9;
        }
    }
    col = mix(col, vec3(1.0, 0.97, 0.86), sunDisc * smoothstep(-0.04, 0.05, h));
    col = mix(col, vec3(0.88, 0.92, 1.0), moonDisc * (1.0 - day));
    out_color = vec4(col, 1.0);
}
