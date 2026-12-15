#version 450
layout(location = 0) out vec2 v_ndc;
// One fullscreen triangle, no vertex buffer. Depth is exactly 1.0, so only pixels no terrain covered pass.
void main() {
    vec2 p = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    v_ndc = p * 2.0 - 1.0;
    gl_Position = vec4(v_ndc, 1.0, 1.0);
}
