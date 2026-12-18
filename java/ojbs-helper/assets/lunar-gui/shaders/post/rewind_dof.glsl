//LUNAR-SHADER-DEFINITION-MARKER

// DepthTransform holds (alpha, beta) picked java-side for the active depth
// convention, so that view distance = beta / (depth - alpha)
float viewDistance(vec2 coord) {
    return DepthTransform.y / (SAMPLE(DepthSampler, coord).r - DepthTransform.x);
}

// Thin lens circle of confusion in pixels, positive in front of the focus plane
float signedCoc(float dist) {
    float coc = CocScale * (FocusDist - dist) / (dist * max(FocusDist - FocalLength, 0.05));
    return clamp(coc, -MaxRadius, MaxRadius);
}

// The horizontal pass carries the signed CoC in the swap alpha for the vertical
// pass, as sampling the depth of the target being drawn into is a feedback loop
float cocAt(vec4 texel, vec2 coord) {
    return FirstPass > 0.5 ? signedCoc(viewDistance(coord)) : (texel.a - 0.5) * 2.0 * MaxRadius;
}

void main() {
    vec4 center = SAMPLE(DiffuseSampler, uv);
    float centerCoc = cocAt(center, uv);
    float centerBlur = abs(centerCoc);

    vec3 blurred = center.rgb;
    float totalWeight = 1.0;
    float spreadCoc = centerCoc;

    // Scatter-as-gather: walk the full radius and accept any tap whose own blur
    // disc reaches this pixel, so blurred foreground spills over sharp backdrops
    for (float r = -MaxRadius; r <= MaxRadius; r += 1.0) {
        if (r == 0.0) {
            continue;
        }

        vec2 coord = uv + OneTexel * r * BlurDir;
        vec4 texel = SAMPLE(DiffuseSampler, coord);
        float tapCoc = cocAt(texel, coord);
        float tapBlur = abs(tapCoc);
        float dist = abs(r);

        float weight = clamp(tapBlur - dist + 1.0, 0.0, 1.0);
        if (tapCoc <= 0.0) {
            // Taps behind the focus plane also stay inside this pixel's own disc,
            // so background blur neither invades nor halos sharp foreground
            weight *= clamp(centerBlur - dist + 1.0, 0.0, 1.0);
        } else if (FirstPass > 0.5 && tapBlur > dist) {
            // Vertical reach of the foreground disc, rounds the spread out
            float chord = sqrt(tapBlur * tapBlur - dist * dist);
            if (chord > abs(spreadCoc)) {
                spreadCoc = chord;
            }
        }

        blurred += texel.rgb * weight;
        totalWeight += weight;
    }

    OUT_COLOR = vec4(blurred / totalWeight, FirstPass > 0.5 ? 0.5 + 0.5 * spreadCoc / MaxRadius : 1.0);
}
