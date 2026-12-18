#version 150

uniform sampler2D Sampler0;

in vec2 texCoord0;
in vec4 vertexColor;

out vec4 fragColor;

void main() {
    vec3 rgb = texture(Sampler0, texCoord0).rgb * vertexColor.rgb;
    fragColor = vec4(rgb, 1.0);
}
