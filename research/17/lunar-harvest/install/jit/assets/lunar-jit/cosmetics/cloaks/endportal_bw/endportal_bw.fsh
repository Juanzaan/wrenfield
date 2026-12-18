LUNAR-SHADER-DEFINITION-MARKER

vec2 rotate(vec2 uv, float a) {
    float s = sin(a);
    float c = cos(a);
    // Create rotation matrix and multiply by vec2
    return mat2(c, -s, s, c) * uv;
}

vec3 hash(vec2 p) {
    return fract(sin(vec3(
        dot(p, vec2(127.1, 311.7)),
        dot(p, vec2(269.5, 183.3)),
        dot(p, vec2(419.2, 371.9))
    )) * 43758.5453);
}

const float DETAIL = 2.0;
const float BRIGHTNESS = 1.35;

const vec3 clrs[3] = vec3[](
    vec3(0.44980, 0.44980, 0.44980),
    vec3(0.55130, 0.55130, 0.55130),
    vec3(0.64460, 0.64460, 0.64460)
);

const vec3 baseColor = vec3(0.0429, 0.0429, 0.0429);

void main() {
    vec4 clip = PROJECTION_MAT * vec4(worldPos, 1.0);
    vec2 ndc = clip.xy / clip.w;
    vec2 screenUV = ndc * 0.5 + 0.5;

    vec3 col = baseColor;

    for (int i = 1; i < 16; i++) {
        int fi = 16 - i;
        vec2 move = vec2(0.0, TimeSeconds * 0.01);
        vec2 uuv = rotate(screenUV, float(fi) * hash(vec2(i, 0.19343493)).x);

        uuv = mod(uuv * (float(i) + DETAIL) * 0.8 + move, 1.0);

        vec4 tex = SAMPLE(EndPortal, uuv);
        col += tex.xyz * clrs[int(mod(float(i), 3.0))] * (1.0 - float(i) / 16.0) * BRIGHTNESS;
    }

    OUT_COLOR = vec4(col, 1.0);
}
