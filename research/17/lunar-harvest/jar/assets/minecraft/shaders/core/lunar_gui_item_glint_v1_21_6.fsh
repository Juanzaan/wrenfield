#version 150

#moj_import <minecraft:fog.glsl>
#moj_import <minecraft:dynamictransforms.glsl>
#moj_import <minecraft:globals.glsl>

#ifdef GLINT_LEGACY_SAMPLER
#define GlintSampler Sampler3
#endif

uniform sampler2D Sampler0;
uniform sampler2D GlintSampler;

in float sphericalVertexDistance;
in float cylindricalVertexDistance;
in vec4 vertexColor;
in vec4 overlayColor;
in vec4 lightMapColor;
in vec2 texCoord0;
in vec2 glintTexCoord;

out vec4 fragColor;

void main() {
    vec4 color = texture(Sampler0, texCoord0);
    if (color.a < 0.1) {
        discard;
    }

    color *= vertexColor * ColorModulator;
    color.a = max(color.a, GlintAlpha);
    color.rgb = mix(overlayColor.rgb, color.rgb, overlayColor.a);
    color *= lightMapColor;

    vec3 glintColor = GlintAlpha * texture(GlintSampler, glintTexCoord).rgb;
    color.rgb += glintColor * glintColor;
    fragColor = apply_fog(color, sphericalVertexDistance, cylindricalVertexDistance,
        FogEnvironmentalStart, FogEnvironmentalEnd, FogRenderDistanceStart, FogRenderDistanceEnd, FogColor);
}
