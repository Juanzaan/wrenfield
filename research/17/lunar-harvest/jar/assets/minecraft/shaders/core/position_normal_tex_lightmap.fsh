#version 150

#moj_import <fog.glsl>

uniform sampler2D Sampler0;

uniform vec4 ColorModulator;
uniform float FogStart;
uniform float FogEnd;
uniform vec4 FogColor;

out vec2 texCoord0;
out float vertexDistance;
out vec4 vertexColor;
out vec4 normal;


void main() {
    vec4 color = texture(Sampler0, texCoord0) * vertexColor * ColorModulator;
    vertexColor = linear_fog(color, vertexDistance, FogStart, FogEnd, FogColor);
}