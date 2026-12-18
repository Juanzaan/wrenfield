#version 330

#moj_import <fog.glsl>

// Inlined <minecraft:dynamictransforms.glsl> (26.2): that include only exists from 1.21.5+,
// but MC 1.21.2-1.21.4's ShaderManager eagerly resolves #moj_import for EVERY *.vsh/*.fsh it
// can list — on standalone the jar-backed `lunar` resource pack exposes this file to that scan,
// and an unresolvable import NPEs ShaderManager.prepare and drops ALL resource packs.
layout(std140) uniform DynamicTransforms {
    mat4 ModelViewMat;
    vec4 ColorModulator;
    vec3 ModelOffset;
    mat4 TextureMat;
};

uniform sampler2D Sampler0;

in vec2 texCoord0;
in float sphericalVertexDistance;
in float cylindricalVertexDistance;
in vec4 vertexColor;

out vec4 fragColor;

void main() {
    vec4 color = texture(Sampler0, texCoord0) * vertexColor * ColorModulator;
    if (color.a < 0.1) {
        discard;
    }
    fragColor = apply_fog(color, sphericalVertexDistance, cylindricalVertexDistance, FogEnvironmentalStart, FogEnvironmentalEnd, FogRenderDistanceStart, FogRenderDistanceEnd, FogColor);
}
