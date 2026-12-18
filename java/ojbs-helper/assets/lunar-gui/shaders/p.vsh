#version 130

attribute vec3 vertex;

uniform mat4 projMat;

void main() {
    gl_Position = projMat * vec4(vertex, 1.0);
}
