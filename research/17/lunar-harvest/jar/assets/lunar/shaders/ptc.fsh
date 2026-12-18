#version 130

varying vec2 texCoord;
varying vec4 vertexColor;

uniform sampler2D textureSampler;

void main() {
    gl_FragColor = texture(textureSampler, texCoord) * vertexColor;
}
