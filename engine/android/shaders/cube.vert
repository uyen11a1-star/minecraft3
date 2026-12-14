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
    gl_Position = pc.mvp * vec4(in_pos, 1.0);
    v_color = in_color * pc.tint.rgb;
    v_uv = in_uv;
}
