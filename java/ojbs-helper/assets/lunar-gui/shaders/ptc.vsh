#version 130

attribute vec3 vertex;
attribute vec4 color;
attribute vec2 uv;

varying vec2 texCoord;
varying vec4 vertexColor;

uniform mat4 projMat;

void main() {
    texCoord = uv;
    vertexColor = color;
    gl_Position = projMat * vec4(vertex, 1.0);
}
