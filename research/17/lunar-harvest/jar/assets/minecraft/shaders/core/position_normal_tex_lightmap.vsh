#version 150

#moj_import <light.glsl>

in vec3 Position;
in vec3 Normal;
in vec2 UV0;
in ivec2 UV2;

uniform mat4 ModelViewMat;
uniform mat4 ProjMat;

// These are the lights used for
uniform vec3 Light0_Direction;
uniform vec3 Light1_Direction;


//
uniform sampler2D Sampler0;
// Sampler2 is the lightmap texture unit
uniform sampler2D Sampler2;

out vec2 texCoord0;
out float vertexDistance;
out vec4 vertexColor;
out vec4 normal;

void main() {
    gl_Position = ProjMat * ModelViewMat * vec4(Position, 1.0);

    texCoord0 = UV0;
    vertexDistance = length((ModelViewMat * vec4(Position, 1.0)).xyz);
    vertexColor = minecraft_mix_light(Light0_Direction, Light1_Direction, Normal, vec4(1.)) * texelFetch(Sampler2, UV2 / 16, 0);
    normal = ProjMat * ModelViewMat * vec4(Normal, 0.0);
}
