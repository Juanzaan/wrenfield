//LUNAR-SHADER-DEFINITION-MARKER

void main() {
    vec2 position = (uv - DestinationRect.xy) / DestinationRect.zw;
    if (any(lessThan(position, vec2(0.0))) || any(greaterThanEqual(position, vec2(1.0)))) {
        discard;
    }
    OUT_COLOR = SAMPLE(DiffuseSampler, SourceRect.xy + position * SourceRect.zw);
}
