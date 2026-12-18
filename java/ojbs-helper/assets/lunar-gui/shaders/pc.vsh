#version 130

attribute vec3 vertex;
attribute vec4 color;

varying vec4 vertexColor;

uniform mat4 projMat;

void main() {
    vertexColor = color;
    gl_Position = projMat * vec4(vertex, 1.0);
}
