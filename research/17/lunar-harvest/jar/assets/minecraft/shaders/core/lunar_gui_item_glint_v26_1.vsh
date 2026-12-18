#version 330

#moj_import <minecraft:light.glsl>
#moj_import <minecraft:fog.glsl>
#moj_import <minecraft:dynamictransforms.glsl>
#moj_import <minecraft:projection.glsl>
#moj_import <minecraft:sample_lightmap.glsl>

in vec3 Position;
in vec4 Color;
in vec2 UV0;
in ivec2 UV1;
in ivec2 UV2;
in vec3 Normal;
#ifdef GLINT_SPECIAL
in vec2 UV3;
#endif

#ifndef GLINT_NO_OVERLAY
uniform sampler2D Sampler1;
#endif
uniform sampler2D Sampler2;

out float sphericalVertexDistance;
out float cylindricalVertexDistance;
out vec4 vertexColor;
out vec4 overlayColor;
out vec4 lightMapColor;
out vec2 texCoord0;
out vec2 glintTexCoord;

void main() {
    gl_Position = ProjMat * ModelViewMat * vec4(Position, 1.0);
    sphericalVertexDistance = fog_spherical_distance(Position);
    cylindricalVertexDistance = fog_cylindrical_distance(Position);
    vertexColor = minecraft_mix_light(Light0_Direction, Light1_Direction, Normal, Color);
#ifdef GLINT_NO_OVERLAY
    overlayColor = vec4(0.0, 0.0, 0.0, 1.0);
#else
    overlayColor = texelFetch(Sampler1, UV1, 0);
#endif
    lightMapColor = sample_lightmap(Sampler2, UV2);
    texCoord0 = UV0;
#ifdef GLINT_SPECIAL
    glintTexCoord = (TextureMat * vec4(UV3, 0.0, 1.0)).xy;
#else
    glintTexCoord = (TextureMat * vec4(UV0, 0.0, 1.0)).xy;
#endif
}
