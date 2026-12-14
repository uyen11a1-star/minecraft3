#version 450
layout(location = 0) in vec3 v_color;
layout(location = 1) in vec2 v_uv;
layout(location = 0) out vec4 out_color;
layout(set = 0, binding = 0) uniform texture2D u_tex;
layout(set = 0, binding = 1) uniform sampler u_samp;
layout(push_constant) uniform PC {
    mat4 mvp;
    vec4 tint;
    vec4 params; // time, chunk origin x, chunk origin z, unused
    vec4 params2; // water frame uv size (u, v)
} pc;
void main() {
    float f = mod(floor(pc.params.x * 8.0), 16.0);
    vec2 off = vec2(mod(f, 8.0), floor(f / 8.0)) * pc.params2.xy;
    vec4 t = texture(sampler2D(u_tex, u_samp), v_uv + off);
    out_color = vec4(t.rgb * v_color, clamp(t.a * 1.25, 0.0, 1.0));
}
