#version 330

#moj_import <minecraft:fog.glsl>
#moj_import <minecraft:projection.glsl>
#moj_import <minecraft:light.glsl>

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

const vec4 Color = vec4(1.0, 1.0, 1.0, 1.0);

in vec3 Position;
in vec2 UV0;
in vec3 Normal;

out vec2 texCoord0;
out float sphericalVertexDistance;
out float cylindricalVertexDistance;
out vec4 vertexColor;

void main() {
    gl_Position = ProjMat * ModelViewMat * vec4(Position, 1.0);
    sphericalVertexDistance = fog_spherical_distance(Position);
    cylindricalVertexDistance = fog_cylindrical_distance(Position);

    texCoord0 = UV0;
    vertexColor = minecraft_mix_light(Light0_Direction, Light1_Direction, Normal, Color);
}
