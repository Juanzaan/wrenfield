//LUNAR-SHADER-DEFINITION-MARKER

// Depth convention differs between reverse-Z (MC 26.2 default) and normal-Z (older versions,
// or when Iris shaders revert it on 26.2). REVERSE_Z is defined by the reverse-Z pipeline variant.
#ifdef REVERSE_Z
#define IS_BG(r)      ((r) == 0.0)
#define SILHOUETTE(r) (r)
#define IN_FRONT(c, p) ((c) >= (p))
#else
#define IS_BG(r)      ((r) == 1.0)
#define SILHOUETTE(r) (1.0 - (r))
#define IN_FRONT(c, p) ((c) <= (p))
#endif

vec4 fromDepth(vec2 c) {
    vec4 color = SAMPLE(CosmeticDepth, c);
    if (IS_BG(color.r)) {
        return vec4(0, 0, 0, 0);
    }
    return color;
}

float getGlowAlpha(vec2 coord, vec2 pixelSize) {
    vec4 blurColor = vec4(0.0);
    int blurSize = 4;

    for (int i = -blurSize; i <= blurSize; i++) {
        for (int j = -blurSize; j <= blurSize; j++) {
            vec4 neighborColor = fromDepth(coord + vec2(i, j) * pixelSize);
            blurColor += neighborColor;
        }
    }

    return (blurColor / float(blurSize * blurSize)).a * 0.05;
}

void main() {
    vec2 pixelSize = 1.0 / Resolution;
    vec4 cosmeticColor = SAMPLE(CosmeticDepth, uv);

    float cDepth = cosmeticColor.r;
    float pDepth = SAMPLE(SceneDepth, uv).r;
    cosmeticColor.a = SILHOUETTE(cosmeticColor.r);
    bool doHighlight = IN_FRONT(cDepth, pDepth);

    if (cosmeticColor.a != 0.0) {
        for (int i = -1; i <= 1; i++) {
            for (int j = -1; j <= 1; j++) {
                vec4 neighborColor = SAMPLE(CosmeticDepth, uv + pixelSize * vec2(i, j));
                neighborColor.a = SILHOUETTE(neighborColor.r);
                if (neighborColor.a == 0.0) {
                    if (doHighlight) {
                        OUT_COLOR = vec4(HighlightColor, 0.75);
                    } else {
                        discard;
                    }
                    return;
                }
            }
        }
        discard;
    } else {
        OUT_COLOR = vec4(HighlightColor, getGlowAlpha(uv, pixelSize));
    }
}
