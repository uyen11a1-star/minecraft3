// Shared by sky / cube / water shaders (pasted in by build.rs at the `#include "common.glsl"` line).
// Colours are display-space: the swapchain is UNORM, nothing is gamma-converted.
layout(push_constant) uniform PC {
    mat4 mvp;     // sky pass: inverse view-projection
    vec4 tint;    // xyz: camera position (world)
    vec4 params;  // x: time (s), y/z: chunk origin x/z
    vec4 params2; // x/y: water frame UV size
    vec4 sun;     // xyz: unit vector towards the sun, w: cloud cover 0..1
} pc;

// Profiling switches (bit mask sent in params2.z): 1 no clouds, 2 flat terrain lighting, 4 no per-vertex fog/cloud shadow,
// 8 no alpha-test discard, 16 terrain samples one fixed texel, 32 terrain outputs a constant colour, 64 flat water.
// CPU-side (vulkan.rs) bits 128 / 256 / 512 skip the sky / water / terrain draws.
bool dbg_on(int bit) { return (int(pc.params2.z + 0.5) & bit) != 0; }

// ---------------------------------------------------------------- tuning knobs
const float CLOUD_H = 100.0;     // cloud layer height (blocks)
const float FOG_START = 38.0;    // distance where haze starts
const float FOG_END = 108.0;     // distance where terrain is fully haze (a bit past the chunk radius)
const float SUN_GAIN = 0.78;     // strength of direct sunlight
const float CLOUD_SHADOW = 0.55; // how dark a cloud shadow is on the ground (0..1)

// ---------------------------------------------------------------- noise
float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + vec2(1.0, 0.0));
    float c = hash12(i + vec2(0.0, 1.0));
    float d = hash12(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// ---------------------------------------------------------------- clouds
// Noise value of the cloud layer at world position w (x, z), drifting with the wind.
float cloud_field(vec2 w, float t) {
    vec2 q = (w + vec2(t * 2.2, t * 0.9)) * 0.016;
    float n = 0.50 * vnoise(q) + 0.27 * vnoise(q * 2.07 + vec2(5.2, 1.3)) + 0.15 * vnoise(q * 4.3 + vec2(9.1, 3.7));
    return n / 0.92;
}
float cloud_density(float n) {
    float th = mix(0.66, 0.36, pc.sun.w);
    return smoothstep(th, th + 0.15, n);
}
// Wider ramp than cloud_density: keeps gradations inside thick clouds, used for lighting only.
float cloud_thick(float n) {
    float th = mix(0.66, 0.36, pc.sun.w);
    return smoothstep(th, th + 0.42, n);
}
// Cloud density over a world point, seen from the sun (for ground shadows).
float cloud_shadow(vec3 wp) {
    float up = max(pc.sun.y, 0.18);
    vec2 q = wp.xz + pc.sun.xz / up * (CLOUD_H - wp.y);
    return cloud_density(cloud_field(q, pc.params.x));
}

// ---------------------------------------------------------------- light colours
float day_amount(float h) { return smoothstep(-0.18, 0.22, h); }

// Colour of direct sunlight: white high up, orange near the horizon, nothing below it.
vec3 sun_color(float h) {
    float low = 1.0 - smoothstep(0.0, 0.5, h);
    return mix(vec3(1.0, 0.96, 0.88), vec3(1.0, 0.52, 0.2), low * low) * smoothstep(-0.04, 0.12, h);
}
// Skylight from above / bounce from the ground, blended by how much the surface faces up.
vec3 ambient_color(float h, vec3 n) {
    float day = day_amount(h);
    vec3 skyA = mix(vec3(0.05, 0.07, 0.17), vec3(0.50, 0.58, 0.74), day);
    vec3 gndA = mix(vec3(0.025, 0.03, 0.06), vec3(0.30, 0.28, 0.24), day);
    float dusk = exp(-pow((h - 0.03) / 0.2, 2.0));
    skyA = mix(skyA, skyA * vec3(1.12, 0.92, 0.86), dusk * 0.6);
    return mix(gndA, skyA, n.y * 0.5 + 0.5);
}

// Whole-surface lighting. vis: sun visibility 0..1 (baked), ao: ambient occlusion 0..1, cs: cloud shadow 0..1.
vec3 light_surface(vec3 n, float vis, float ao, float cs) {
    float h = pc.sun.y;
    float dayW = smoothstep(-0.08, 0.10, h);
    float ndl = max(dot(n, pc.sun.xyz), 0.0);
    float ndm = max(dot(n, -pc.sun.xyz), 0.0);
    float cloudK = 1.0 - CLOUD_SHADOW * cs * smoothstep(0.05, 0.30, h);
    vec3 direct = sun_color(h) * (SUN_GAIN * ndl * vis * cloudK) + vec3(0.16, 0.22, 0.40) * (ndm * (1.0 - dayW) * 0.9);
    vec3 col = ambient_color(h, n) * ao + direct * (0.5 + 0.5 * ao);
    // soft knee so bright sunlit faces roll off instead of clipping
    float m = max(col.r, max(col.g, col.b));
    float target = 0.85 + 0.15 * (1.0 - exp(-max(m - 0.85, 0.0) / 0.15));
    return col * mix(1.0, target / max(m, 0.0001), step(0.85, m));
}

// ---------------------------------------------------------------- sky
vec3 sky_color(vec3 dir, vec3 sun) {
    float h = sun.y;
    float day = day_amount(h);
    float dusk = exp(-pow((h - 0.03) / 0.2, 2.0));
    vec3 zen = mix(vec3(0.015, 0.03, 0.09), vec3(0.17, 0.38, 0.80), day);
    vec3 hor = mix(vec3(0.05, 0.07, 0.14), vec3(0.66, 0.80, 0.96), day);
    hor = mix(hor, vec3(0.98, 0.56, 0.34), dusk * 0.55);
    float y = max(dir.y, 0.0);
    vec3 col = mix(hor, zen, pow(y, 0.55));
    float sd = max(dot(dir, sun), 0.0);
    float ay = 1.0 - y;
    col += vec3(1.0, 0.50, 0.18) * (dusk * pow(sd, 5.0) * 0.75 * (0.4 + 0.6 * ay));
    col += vec3(1.0, 0.86, 0.62) * (day * (pow(sd, 24.0) * 0.28 + pow(sd, 3.0) * 0.08));
    float md = max(dot(dir, -sun), 0.0);
    col += vec3(0.25, 0.32, 0.50) * (pow(md, 40.0) * 0.35 * (1.0 - day));
    return mix(col, hor * 0.7, smoothstep(0.0, -0.2, dir.y));
}
// Colour of the haze at world point wp, seen from the camera: .rgb haze colour, .a amount.
vec4 fog_at(vec3 wp) {
    vec3 d = wp - pc.tint.xyz;
    float dist = length(d);
    vec3 dir = d / max(dist, 0.001);
    vec3 fdir = normalize(vec3(dir.x, 0.02, dir.z) + vec3(0.0, 0.0, 0.00001));
    float f = smoothstep(FOG_START, FOG_END, dist);
    return vec4(sky_color(fdir, pc.sun.xyz), f);
}
