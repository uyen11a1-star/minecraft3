#version 450
layout(location = 0) in vec3 v_color;
layout(location = 1) in vec2 v_uv;
layout(location = 0) out vec4 out_color;
layout(set = 0, binding = 0) uniform texture2D u_tex;
layout(set = 0, binding = 1) uniform sampler u_samp;
void main() {
    vec4 t = texture(sampler2D(u_tex, u_samp), v_uv);
    if (t.a < 0.5) {
        discard;
    }
    out_color = vec4(t.rgb * v_color, 1.0);
}
