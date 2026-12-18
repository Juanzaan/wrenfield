# 72 - Lunar shaders and post-processing RE

Tags: **[LOCAL]** = read directly from a shipped asset or decompiled class in this session; **[INFERRED]** = reasoned from code, not directly observed.

Sources:
- Repo assets `java/ojbs-helper/assets/lunar-gui/shaders/**` **[LOCAL]**
- Reversal tree `%TEMP%\swarm\web\Lunar-Client-Reversal` (shader package, `lunar-assets` cloak shaders) **[LOCAL]**
- Installed jar classes `%TEMP%\lunar-re`, decompiled with Vineflower 1.x + JDK 21 into `%TEMP%\swarm\shaders\out*` **[LOCAL]**
- Prior docs: `research/25-render-pipeline-bible.md`, `research/36-lunar-batching-hud-caching-re.md`, `research/02-render-ui-architecture.md`, `research/16`, `17`, `56`.

---

## 1. Inventory - every shader Lunar ships

### 1.1 GUI shaders (assets, `lunar:shaders/*`)

| File | Stage | Attributes | Uniforms | Varyings | What it draws |
|---|---|---|---|---|---|
| `font.vsh` | vertex | `vertex` vec3, `color` vec4, `uv` vec2 | `projMat` mat4 | `texCoord` vec2, `vertexColor` vec4 | TTF text glyph quads |
| `font.fsh` | fragment | - | `textureSampler` sampler2D | same | `texture(tex, uv) * vertexColor` |
| `p.vsh` | vertex | `vertex` vec3 | `projMat` mat4 | - | solid positions |
| `p.fsh` | fragment | - | - | - | constant `vec4(1)` |
| `pc.vsh` | vertex | `vertex` vec3, `color` vec4 | `projMat` mat4 | `vertexColor` vec4 | solid colored geometry |
| `pc.fsh` | fragment | - | - | same | `vertexColor` |
| `pt.vsh` | vertex | `vertex` vec3, `uv` vec2 | `projMat` mat4 | `texCoord` vec2 | textured quad |
| `pt.fsh` | fragment | - | `textureSampler` sampler2D | same | `texture(tex, uv)` |
| `ptc.vsh` | vertex | `vertex` vec3, `color` vec4, `uv` vec2 | `projMat` mat4 | `texCoord`, `vertexColor` | textured + tinted quad |
| `ptc.fsh` | fragment | - | `textureSampler` sampler2D | same | `texture(tex, uv) * vertexColor` |

All ten are `#version 130`, use the fixed names `gl_FragColor`, `texture()`, `attribute`/`varying`. **[LOCAL]**
The four variants are the GUI renderer's vertex formats: position-only, position+color, position+uv, position+color+uv. **[INFERRED]** from the shader shapes and Lunar's `zisxmqufxxccuy` vertex-format class.

Representative bodies:

```glsl
// font.vsh
#version 130
attribute vec3 vertex;
attribute vec4 color;
attribute vec2 uv;
varying vec2 texCoord;
varying vec4 vertexColor;
uniform mat4 projMat;
void main() {
    texCoord = uv;
    vertexColor = color;
    gl_Position = projMat * vec4(vertex, 1.0);
}
```

```glsl
// font.fsh
#version 130
varying vec2 texCoord;
varying vec4 vertexColor;
uniform sampler2D textureSampler;
void main() {
    gl_FragColor = texture(textureSampler, texCoord) * vertexColor;
}
```

```glsl
// pc.vsh / pc.fsh
#version 130
attribute vec3 vertex;
attribute vec4 color;
varying vec4 vertexColor;
uniform mat4 projMat;
void main() {
    vertexColor = color;
    gl_Position = projMat * vec4(vertex, 1.0);
}
// ---
#version 130
varying vec4 vertexColor;
void main() { gl_FragColor = vertexColor; }
```

`p.*` is `pc.*` minus color; `pt.*` is `pc.*` with `uv`/`textureSampler` instead of color; `ptc.*` is the union. **[LOCAL]**

### 1.2 Post-processing shaders (`lunar:shaders/post/*.glsl`)

All post shaders share a generated prologue (`fhcsjcxlmshizc`, section 3.2) and the same fullscreen vertex stage: `POS` vec3 and `UV` vec2 in, `uv` out. **[LOCAL]**

| File | Samplers | Uniforms | Defines | Consumer |
|---|---|---|---|---|
| `blit.glsl` | `DiffuseSampler` | `SourceRect` vec4, `DestinationRect` vec4 | - | framebuffer copy utility |
| `color_saturation.glsl` | `DiffuseSampler` | `Hue`, `Saturation`, `Brightness`, `Contrast` float | - | COLOR_SATURATION feature |
| `cosmetic_highlight.glsl` | `CosmeticDepth`, `SceneDepth` | `HighlightColor` vec3, `Resolution` vec2 | `REVERSE_Z` variant | cosmetics menu outline/glow |
| `menu_blur.glsl` | `DiffuseSampler` | `BlurDir` vec2, `Radius`, `Sigma` float, `OneTexel` vec2 | - | MENU_BLUR feature |
| `motion_blur.glsl` | `DiffuseSampler`, `PrevSampler` | `Phosphor` vec3 | - | MOTION_BLUR feature |
| `rewind_dof.glsl` | `DiffuseSampler`, `DepthSampler` | `BlurDir` vec2, `OneTexel` vec2, `DepthTransform` vec2, `FocusDist`, `FocalLength`, `CocScale`, `MaxRadius`, `FirstPass` float | - | Replay/Rewind DOF |

### 1.3 Cloak shaders (`lunar-assets`, `assets/lunar/shaders/cloaks/`)

- `lunarplus_glow_logo.fsh` - animated Lunar+ logo glow. Uses `uv`, `OutSize`, `TimeSeconds`, `VelocitySmooth`, `LunarPlusColor`, `LunarLogo` sampler. **[LOCAL]**
- `testerplus_rainbow.fsh` - HSV rainbow cloak with `TimeSeconds`, `uv`, `OUT_COLOR`. **[LOCAL]**

### 1.4 Shaders embedded as Java strings

`ShaderSource` in the Reversal tree holds four built-in sources **[LOCAL]**:
1. GUI vertex: `POS`/`UV` in, fullscreen triangle (`outPos = vec4(POS.xy,0,1); outPos -= 0.5; outPos *= 2; gl_Position = vec4(outPos.xy, 0.2, 1)`), `uv = POS.xy`.
2. GUI vertex with model view: same plus `worldPos`/`normal`, with a `LEGACY_MODELVIEW_RESIZE` branch.
3. Debug fragment: `OUT_COLOR = vec4(uv.x, uv.y, 0.0, 1.0)`.
4. Debug fragment that draws the six sides of a box in different colors from `uv` (`vec3(NONE/SET)`, GLSL-1.20-safe if/else, no `switch`).

---

## 2. Post shader bodies

### 2.1 `blit.glsl` - framebuffer copy

Samples a sub-rectangle of the source and discards outside the destination rect.

```glsl
//LUNAR-SHADER-DEFINITION-MARKER
void main() {
    vec2 position = (uv - DestinationRect.xy) / DestinationRect.zw;
    if (any(lessThan(position, vec2(0.0))) || any(greaterThanEqual(position, vec2(1.0)))) {
        discard;
    }
    OUT_COLOR = SAMPLE(DiffuseSampler, SourceRect.xy + position * SourceRect.zw);
}
```

Java sets `SourceRect = {0,0,1,1}` and `DestinationRect = {0,0,1,1}` by default (`fzpabuphiduemu.byqkuofxbpmvve`). **[LOCAL]**

### 2.2 `color_saturation.glsl` - HSBC grade

Hue is a Rodrigues rotation around `(0.57735,0.57735,0.57735)`; saturation is a manual luminance lerp (the author notes `dot`/`lerp` did not compile); contrast pivots on 0.5; brightness is an add.

```glsl
void applyHue(inout vec4 color, float hue) {
    float angle = radians(hue);
    vec3 k = vec3(0.57735, 0.57735, 0.57735);
    float cosAngle = cos(angle);
    color.rgb = color.rgb * cosAngle + cross(k, color.rgb) * sin(angle) + k * dot(k, color.rgb) * (1.0 - cosAngle);
}
void applySaturation(inout vec4 color, float saturation) {
    float dot = sqrt(color.r * color.r * 0.299 + color.g * color.g * 0.587 + color.b * color.b * 0.114);
    color.r = dot + (color.r - dot) * saturation;
    color.g = dot + (color.g - dot) * saturation;
    color.b = dot + (color.b - dot) * saturation;
}
vec4 applyHSBCEffect(vec4 startColor, vec4 hsbc) {
    float _Hue = 360 * hsbc.r;
    float _Brightness = hsbc.b * 2 - 1;
    float _Contrast = hsbc.a * 2;
    float _Saturation = hsbc.g * 2;
    vec4 outputColor = startColor;
    applyHue(outputColor, _Hue);
    outputColor.rgb = (outputColor.rgb - 0.5) * _Contrast + 0.5;   // contrast
    outputColor.rgb = outputColor.rgb + vec3(_Brightness);         // brightness
    applySaturation(outputColor, _Saturation);
    outputColor = vec4(outputColor.rgb, 1.0);
    return outputColor;
}
void main() {
    OUT_COLOR = applyHSBCEffect(SAMPLE(DiffuseSampler, uv), vec4(Hue, Saturation, Brightness, Contrast));
}
```

### 2.3 `cosmetic_highlight.glsl` - silhouette + glow

Depth convention is selected at compile time. `CosmeticDepth` is the depth of the cosmetic render; `SceneDepth` is the world depth. Background is `1.0` in normal-Z and `0.0` in reverse-Z.

```glsl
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
    if (IS_BG(color.r)) return vec4(0, 0, 0, 0);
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
```

Note: `blurSize*blurSize` is 16 while the loop sums 81 taps, so the glow alpha is `sum/16*0.05 = sum/320` - a deliberate-looking but very faint glow. **[LOCAL]**
`REVERSE_Z` is a variant define. Java registers two shader variants (`cosmetic_highlight` and `cosmetic_highlight_normal_z`) and picks the normal-Z one when the active pipeline reports normal depth (`mthedipqvswffv.xxlbkuopyvocef()`). **[LOCAL]** exact meaning of the flag is **[INFERRED]** from the shader comment.

### 2.4 `menu_blur.glsl` - separable Gaussian

Each pair of taps is merged into one bilinear fetch placed between them by weight. The input must be sampled with linear filtering. Alpha is summed, not averaged, to match a previous box blur.

```glsl
void main() {
    vec2 texelStep = OneTexel * BlurDir;
    float ratioStep = exp(-1.0 / (Sigma * Sigma));
    float ratio = sqrt(ratioStep);
    float weight = 1.0;

    vec4 center = SAMPLE(DiffuseSampler, uv);
    vec3 blurred = center.rgb;
    float totalWeight = 1.0;
    float totalAlpha = center.a;

    for (float x = 1.0; x <= Radius; x += 2.0) {
        weight *= ratio;
        ratio *= ratioStep;
        float nearWeight = weight;
        weight *= ratio;
        ratio *= ratioStep;
        float pairWeight = nearWeight + weight;
        if (pairWeight <= 0.0) break;

        vec2 offset = texelStep * (x + weight / pairWeight);
        vec4 positive = SAMPLE(DiffuseSampler, uv + offset);
        vec4 negative = SAMPLE(DiffuseSampler, uv - offset);

        blurred += (positive.rgb + negative.rgb) * pairWeight;
        totalWeight += 2.0 * pairWeight;
        totalAlpha += 2.0 * (positive.a + negative.a);
    }
    OUT_COLOR = vec4(blurred / totalWeight, totalAlpha);
}
```

### 2.5 `motion_blur.glsl` - frame history

`Phosphor.r` is the blend factor, `Phosphor.g` the mode (V1=0, V2=1, V3=2).

```glsl
void main() {
    vec4 CurrTexel = SAMPLE(DiffuseSampler, uv);
    vec4 PrevTexel = SAMPLE(PrevSampler, uv);
    float factor = Phosphor.r;

    if (Phosphor.g == 0) {                       // V1: phosphor trail
        OUT_COLOR = vec4(max(PrevTexel.rgb * vec3(factor), CurrTexel.rgb), 1.0);
    } else if (Phosphor.g == 1) {                // V2: mix
        OUT_COLOR = vec4(mix(PrevTexel.rgb, CurrTexel.rgb, factor), 1.0);
    } else {                                    // V3: decay blend
        PrevTexel.a = max(0.0, min(PrevTexel.a - 0.325, PrevTexel.a * factor * 0.95));
        vec3 blendedRGB = PrevTexel.rgb * PrevTexel.a + CurrTexel.rgb * (1.0 - PrevTexel.a);
        OUT_COLOR = vec4(blendedRGB, 1.0);
    }
}
```

### 2.6 `rewind_dof.glsl` - depth of field

Two separable passes. The horizontal pass stores the signed circle of confusion in the output alpha (`0.5 + 0.5*coc/maxRadius`); the vertical pass reads it back from the color texture because sampling the depth of the target being written is a feedback loop.

```glsl
float viewDistance(vec2 coord) {
    return DepthTransform.y / (SAMPLE(DepthSampler, coord).r - DepthTransform.x);
}
float signedCoc(float dist) {
    float coc = CocScale * (FocusDist - dist) / (dist * max(FocusDist - FocalLength, 0.05));
    return clamp(coc, -MaxRadius, MaxRadius);
}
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

    for (float r = -MaxRadius; r <= MaxRadius; r += 1.0) {
        if (r == 0.0) continue;
        vec2 coord = uv + OneTexel * r * BlurDir;
        vec4 texel = SAMPLE(DiffuseSampler, coord);
        float tapCoc = cocAt(texel, coord);
        float tapBlur = abs(tapCoc);
        float dist = abs(r);

        float weight = clamp(tapBlur - dist + 1.0, 0.0, 1.0);
        if (tapCoc <= 0.0) {
            weight *= clamp(centerBlur - dist + 1.0, 0.0, 1.0);
        } else if (FirstPass > 0.5 && tapBlur > dist) {
            float chord = sqrt(tapBlur * tapBlur - dist * dist);
            if (chord > abs(spreadCoc)) spreadCoc = chord;
        }
        blurred += texel.rgb * weight;
        totalWeight += weight;
    }
    OUT_COLOR = vec4(blurred / totalWeight, FirstPass > 0.5 ? 0.5 + 0.5 * spreadCoc / MaxRadius : 1.0);
}
```

---

## 3. Runtime shader framework

### 3.1 Definition, injection and resources

- Shader sources are Java strings carrying `LUNAR-SHADER-DEFINITION-MARKER`; the marker is required for the patcher to touch the source. Sources without the marker pass through unchanged. **[LOCAL]** `fhcsjcxlmshizc.fcuiakajrwhkyj`.
- Injected shaders live under resource domain `lunar-shaders`, path `lunar/shader-inject/<id>.vsh` / `.fsh`. **[LOCAL]** `fzpabuphiduemu`, `uoxprikwesvzav`.
- Post shaders are read from `lunar:shaders/post/<name>.glsl`. **[LOCAL]** `gmvoqnbpkmjqox.jbeyuvrpsfgkyy`.
- Each post-effect definition implements `awodjopfeatidn`:
  - `ujydlafquvwsyf()` / `xwngbnfuaeyytc()` return vertex/fragment source,
  - `ltqdcybihuidoc(BiConsumer<String, xjmmanzqbzlkbh>)` declares typed uniforms,
  - `jjhcgqhffnuuep(Consumer<String>)` declares sampler uniforms,
  - `bkzylxncchbkeg()` returns a JSON description of the same (for the shader editor),
  - `yjklpdkraprnjl()` returns the render pipeline/state.
- `uoxprikwesvzav` builds the pipeline, registers it with the render system (`ffsypedrydjumu`), and can be destroyed/rebuilt on resource reload (`smizxzmkkarogv`).
- `fbmieohxaujorl` is the post-effect runtime: it caches one shader pipeline per target framebuffer, creates a same-size temp FBO, draws the effect into it, then blits it back over the original. That "process in place" wrapper is why every effect below can be described as one or two full-screen draws over the main framebuffer. **[LOCAL]**

### 3.2 GLSL patching and version selection

`fhcsjcxlmshizc.fcuiakajrwhkyj` takes the raw source, strips the marker, and prepends a prologue. **[LOCAL]**

| Condition | Result |
|---|---|
| VulkanMod present, or Lunar build `CURRENT >= 1835204648` | `#version 450` (+ `GL_ARB_separate_shader_objects` at 4648) |
| `CURRENT >= 1835204616` | `#version 330` |
| older | `#version 120` |

Prologue contents:
- `#define LUNAR_IN in` / `LUNAR_OUT out` on modern, `attribute`/`varying` on legacy.
- `SAMPLE(tex,uv)` -> `texture2D` on legacy, `texture` on modern; `OUT_COLOR` -> `gl_FragColor` or `fragColor`.
- `POS` -> `gl_Vertex.xyz` (legacy) or `Position`; `UV` -> `gl_MultiTexCoord0` or `UV0`; `NORMAL` likewise.
- `MODEL_VIEW_MAT`/`NORMAL_MAT`/`PROJECTION_MAT` -> `gl_*Matrix` on legacy, `LunarModelViewMat`/`LunarNormalMat`/`LunarProjectionMat` on modern.
- Reserved words are renamed `patch` -> `lunar_patch`, etc. for Vulkan/GL 4.5 compatibility.
- Uniforms are declared individually, or inside a `LunarUniforms` std140 UBO on `CURRENT >= 1835204638`.
- For GLSL 1.20, a `texture()` wrapper over `texture2D` is emitted when the source calls `texture(`.

Attributes declared by the framework: `Position` vec3 + `uv` vec2 for screen shaders; the 3D format adds `Normal` vec3, `UV0` vec2, `worldPos` vec3, `normal` vec3 (`zisxmqufxxccuy`). **[LOCAL]**

### 3.3 Uniform types

`xjmmanzqbzlkbh` covers bool/int/uint/float vectors, doubles, matrices and buffer handles, with `asGlslType()` and `asMojangType()`. `cxhazwwvsbxwtl` is the uniform container exposed to Java; samplers are bound with `bridge$bindSampler(name, texture)`. **[LOCAL]**

### 3.4 Framebuffer abstraction

`stwcjpgcgoklcu` is the framebuffer interface (bind, blit to screen/another target, clear, create at size, color texture accessor, depth texture accessor, linear-filtering toggle, delete). `rooaznmcisgymc` is the builder; `fbmieohxaujorl` and the effects use it directly. **[LOCAL]**

Observed formats:
- Color readback is `GL_RGBA` + `GL_UNSIGNED_BYTE` (`RGBA8` path). **[LOCAL]** `irxlddwvphvqjs`.
- Depth readback is `GL_DEPTH_COMPONENT` + `GL_FLOAT` (`DEPTH32` path). **[LOCAL]** same class.
- Post-effect and mip targets are allocated through the builder with a "flag" argument and are later switched to linear filtering, so they are 8-bit color targets. The depth-attachment flag names are obfuscated; effects that call `bridge$getDepthTexture()` on their target do have a depth attachment. **[INFERRED]**
- Exact internal formats (`GL_RGBA8`, `GL_DEPTH_COMPONENT24/32F`) live in a platform implementation that is not in the readable class set. **[INFERRED]** from the readback formats above.

### 3.5 Loading, compile and fallback

- Resource lookup: if the shader id is missing from the inject map, the resource manager returns `null` and the caller keeps the vanilla path. If the source is missing, `gmvoqnbpkmjqox` throws `IllegalStateException("Failed to find bundled shader")`. **[LOCAL]**
- GL capability gates: `xqjpvupnwspita.CURRENT` is a Lunar build id, not an MC version; features check it before enabling newer paths. **[LOCAL]**
- The WebOSR quad renderer (`ajgmnlrpxdxliq`) is an explicit fallback example: if `OpenGL32` is absent it compiles `#version 120` with `attribute`/`varying` and no VAO; otherwise `#version 150 core`, VAO, and sampler objects. It restores program, texture, viewport, scissor, blend, depth, cull and alpha state after drawing. **[LOCAL]**
- Cosmetic highlight wraps shader preparation in a try/catch and logs `"Unable to prepare the cosmetic highlight shader"`; a failure simply skips the highlight. **[LOCAL]**
- Menu blur skips the pass when the computed radius is `< 1`. **[LOCAL]**
- Motion blur / saturation have no local try/catch: a missing shader would surface as a logged runtime exception from the pipeline layer, and the feature would not draw. **[INFERRED]**

---

## 4. Post-processing chain

### 4.1 Summary table

| Effect | Trigger / option default | Target | Passes | Temp FBOs |
|---|---|---|---|---|
| Motion blur | `MOTION_BLUR` feature; **off** by default; strength 5 (1-10), type V3 | main framebuffer, in place | blur pass + history copy | 1 history (full res) |
| Color saturation | `COLOR_SATURATION`; **off**; hue 0, sat/bright/contrast 5 (0-10), grayscale off | main framebuffer, in place | 1 HSBC pass + blit back | 1 (full res) |
| Menu blur | `MENU_BLUR`; **on**; strength 4 (0-20); Lunar/Inventory/Pause toggles | main framebuffer, in place | optional down chain, H blur, V blur, optional up chain | mip chain + 2 ping-pong |
| Rewind DOF | Replay `dof` toggle; strength 8 (0-20); focus POINT/PLAYER; focus time 0.15 s | replay framebuffer, in place | H pass + V pass | 1 ping-pong pair |
| Cosmetic highlight | cosmetics menu; always when a cosmetic is hovered/selected | main framebuffer, additive | silhouette + glow composite | 3 full-res (cosmetic, outline, depth copy) |
| Blit | any framebuffer copy | arbitrary | 1 | - |

### 4.2 Motion blur

Java (`frzthinbbggnhm`, `ibklkkhknvanem`) **[LOCAL]**:
- Keeps a history FBO at the main framebuffer size (recreated on resize).
- Binds `PrevSampler` to the history color texture, `DiffuseSampler` to the current frame.
- Runs the pass in place, then copies the result into the history FBO for the next frame.
- `Phosphor = (factor, typeId, 0)`.
  - factor base = `strength / 10`.
  - V1: `0.7 + strength/100*3 - 0.01` (default 5 -> 0.84), mode 0.
  - V2: `1 - min(base, 0.99)` (default 5 -> 0.5), mode 1.
  - V3: `base` (default 0.5), mode 2.
- Apollo options: `motion-blur.enabled` default false, `value` 1-10 default 5, deprecated `old-blur`. **[LOCAL]** `ModMotionBlur`.

First frame after start: history is the current framebuffer, so there is no black flash. **[LOCAL]**

### 4.3 Color saturation

Java (`fvsytunjyrzoou`, `pvczztzucvhydt`) **[LOCAL]**:
- One pass over the main framebuffer with `Hue/Saturation/Brightness/Contrast`.
- Each slider 0-10 is normalized to `value/10`, clamped to `0.99` max. Grayscale forces saturation 0.
- Defaults: hue 0, sat/bright/contrast 5 -> saturation 1.0, contrast 1.0, brightness 0, no hue rotation.
- Shader uniforms are read as `hsbc`: hue in turns, saturation x2, brightness `2b-1`, contrast `2a`.

### 4.4 Menu blur

Java (`lqihywptrmahal`, `efentekxgldfmn`) **[LOCAL]**:
- Runs only when a Lunar UI screen / inventory / pause screen is open and the per-screen toggle is on; 125 ms throttle timer.
- `strength = option * timerFraction`, `sigma = sqrt(2*strength*(strength+1)/3)`, `radius = ceil(sigma*2.5)`.
- Mip thresholds `{0, 3, 12}`: choose the deepest level whose sigma threshold is met.
- If level > 0:
  1. Downsample by successive blits to levels 1..level (each level is `ceil(w/2^i) x ceil(h/2^i)`).
  2. Separable Gaussian at that level with `sigma / 2^level`, `radius = ceil(sigma'*2.5)`.
  3. Upsample by successive blits back to level 0.
- If level == 0: separable Gaussian at full resolution.
- Every blur pass alternates between two ping-pong FBOs at the working resolution; `BlurDir` is `(1,0)` then `(0,1)`, `OneTexel = 1/width, 1/height` of the **source**.
- Linear filtering is forced on during the pass and restored afterwards.
- Background colors: Lunar `0x00000000`, inventory/pause `0x6F000000` (alpha 111). The whole ARGB is scaled by the timer fraction (or by 0.75 when idle), so the panel fades with the blur.

### 4.5 Rewind DOF

Java (`vglvzqpjhtmaqm`, `tpfbicuzmkmuxh`) **[LOCAL]**:
- Only in the replay/rewind renderer, when `dof` is on and `blurStrength > 0`.
- Focus distance: either the distance from the camera to the focus entity (PLAYER mode, with screen-space offsetX/offsetY), or the depth at a screen point (POINT mode) read back as `DEPTH32`.
- Focus distance is smoothed exponentially: `k = 1 - exp(-dt*3/focusTime)`.
- `MaxRadius = max(fbHeight*0.03, 1)` (e.g. 32 px at 1080p).
- `FocalLength = 0.012 / tan(fov/2)`.
- `CocScale = FocalLength * strength / 4`.
- `CocScale` is then multiplied by `FocalLength / 0.024 * fbHeight` when uploaded.
- `DepthTransform` from render distance: `far = renderDistance*16*(modern ? 4.0 : sqrt(2))`; normal-Z `(far/(far-0.05), -far*0.05/(far-0.05))`, reverse-Z `(-0.05/(far-0.05), 0.05*far/(far-0.05))`.
- Two passes: H (`FirstPass=1`, `DepthSampler` = scene depth), then V (`FirstPass=0`, `DepthSampler` = H result color texture).

### 4.6 Cosmetic highlight

Java (`yzueczlqkwfxat`, `ieapbgzajrjczi`, `eirjbegqnxhtap`) **[LOCAL]**:
- Three full-resolution FBOs: the cosmetic render (color + depth), the highlight/outline target, and a scene-depth copy.
- The scene depth is copied once per frame into a color texture wrapper so the shader can sample it.
- Composite is drawn with additive blending: `glBlendFunc(GL_SRC_ALPHA, GL_ONE)`.
- Two draws: the selected cosmetic and the hovered cosmetic, each with its own highlight color.
- The shader also discards pixels whose cosmetic depth is behind the scene depth, so the outline does not show through walls.
- `Resolution` uniform is the framebuffer size divided by the GUI scale.

### 4.7 Draw state for post passes

From `gmvoqnbpkmjqox.yjklpdkraprnjl()` **[LOCAL]**:
- Primitive `TRIANGLE_STRIP`, vertex format `Position + uv`.
- Depth test `NO_DEPTH_TEST`, cull disabled, alpha cutout threshold 0.0.
- Fullscreen triangle on modern builds (`minecraft:core/screentriangle`), quad on older (`core/screenquad`).
- The cosmetic highlight composite explicitly sets additive blending and restores `SRC_ALPHA, ONE_MINUS_SRC_ALPHA` afterwards. **[LOCAL]**

---

## 5. Font pipeline

### 5.1 Atlas

`ouhvuxxouywikl` registers named fonts, each a `puvgbcstzksfxn(ResourceLocation ttf, float size)` **[LOCAL]**:
- `ROBOTO_10_MED`, `ROBOTO_10_BOLD`, `ROBOTO_12_LIGHT/BOLD`, `ROBOTO_13_MED`, `ROBOTO_14_LIGHT/BOLD`, `ROBOTO_16_LIGHT/BOLD`, `ROBOTO_18_LIGHT/MED/BOLD`, `ROBOTO_22_LIGHT/BOLD`, `RALEWAY_22_LIGHT/EXTRA_BOLD`, `ROBOTO_38_LIGHT`.
- TTFs are `lunar:fonts/roboto-*.ttf` and `raleway-*.ttf`.

`puvgbcstzksfxn` is a TTF rasterizer (java.awt.Font) with:
- Four glyph tables per size: regular (base), bold, italic, italic-bold, stored as generated textures `"<font>-cfont_bold-<size>"`, `-cfont_italic-`, `-cfont_italic_bold-`. **[LOCAL]**
- `mzdnojmgjkeykk[256]` glyph tables per page. **[LOCAL]**
- A `Function<Float,Integer>` color provider (`hzqyutajkenmqk`) evaluated per glyph x position - this is the chroma hook. **[LOCAL]**
- Shadow as a second draw at `(+1,+1)` with a darkened color (`nfbzxywytdowxd.isaqnlpxejbbgj`), gated by a `shadow` flag. **[LOCAL]**
- Missing glyphs fall back to the 256-entry table default.

Emoji are a separate bitmap atlas: `lunar:textures/font/emoji_<n>.png`, 16x16 grid of 16 px cells per 256 px sheet, UV step `0.0625`, 256 glyphs per sheet, driven by `emoji.json`. **[LOCAL]** `vkakxigzrwqbcg`, `uclzwlvutkwych`.

### 5.2 Shader pair

`font.vsh` transforms per-glyph quads with the GUI projection and forwards `uv` + ARGB. `font.fsh` multiplies the atlas sample by the vertex color. So:
- color, alpha and chroma all arrive as per-vertex color; the shader has no time or chroma uniform,
- the atlas is plain bitmap alpha (TTF rasterized), not SDF,
- the shadow is a second draw, not a shader branch.

### 5.3 Reimplementation notes for our HUD

- Minimal port: keep `avn` for layout, but draw glyphs ourselves with `Position + uv + color` quads and `font.glsl`. Chroma is CPU-side: `hue = f(x + time)` -> ARGB per glyph.
- The TTF atlas is the real work: rasterize each glyph once per size with `java.awt.Font`, pack into a 256-glyph page, upload as `GL_ALPHA`/`GL_RGBA`, and cache per (font, size, style).
- Emoji: copy the 16x16 sheet convention and UV step.

---

## 6. Pass order

Individual chains are [LOCAL]; the order between independent features is [INFERRED].

1. World renders into the main framebuffer (MC).
2. **Motion blur** (if on): main -> temp -> main, then main -> history. [LOCAL chain]
3. **Rewind DOF** (replay only): H then V over the replay framebuffer. [LOCAL chain]
4. **Color saturation** (if on): main -> temp -> main. [LOCAL chain]
5. **Menu blur** (screen open): downsample chain, H, V, upsample chain, all blits back to main. [LOCAL chain]
6. **Cosmetic highlight** (cosmetics menu): separate cosmetic/depth targets, then additive composite over main. [LOCAL chain]
7. **Blit** is the copy primitive used by every step above.

The features are independent handlers of the same end-of-frame render event; each processes the main framebuffer in place. The composition order therefore equals the feature registry order. The config migration list orders them `MOTION_BLUR`, `COLOR_SATURATION`, `REPLAYMOD`, `MENU_BLUR` **[LOCAL]**, which is consistent with motion blur running first and menu blur last, but this is not an explicit render-order declaration **[INFERRED]**. Practical consequence: with all effects on, saturation grades the already motion-blurred image, and menu blur blurs the graded image.

---

## 7. Our delta

### 7.1 What the helper has today

`java/ojbs-helper/src` is four files (`OjbsHelper`, `OjbsScreen`, `OjbsWorld`, `ojbs/ingame/Boot`) **[LOCAL]**:
- Fixed-function `GL11` immediate mode for 3D overlays (ESP, tracers, waypoints) and 2D HUD (quads, rounded rects, arcs).
- Vanilla `avn` font renderer for all text; no TTF atlas, no per-glyph color.
- One `EXTFramebufferObject` FBO for HUD caching: RGBA8 color only, NEAREST filtering, 50 ms redraw floor, direct-draw fallback when incomplete (`OjbsHelper` ~line 3052).
- No GLSL, no shader program cache, no depth texture, no post-processing.

### 7.2 Priority plan

| Order | Pass | Why first | Effort | Where |
|---|---|---|---|---|
| 1 | Color saturation (HSBC) | one shader, one FBO, no depth/history; proves the GLSL + FBO plumbing | **S** | `OjbsWorld.render(ave)` after HUD; FBO helper next to `hudCacheReady` |
| 2 | Cosmetic highlight (HUD-space) | no scene depth if limited to HUD sprites; big visual payoff in the cosmetics screen | **M** | `OjbsHelper` HUD draw path; reuse the HUD FBO pattern with an alpha target |
| 3 | Motion blur | needs one history FBO and a frame-delta clamp | **M** | `OjbsWorld.render(ave)`; history fields in `OjbsHelper` |
| 4 | Menu blur | mip chain + separable Gaussian + upsample; most code | **L** | `OjbsScreen` render when a screen is open; share the post FBO pool |
| 5 | Rewind DOF | needs depth texture copy from MC's depth renderbuffer; only useful with a replay camera | **L** | defer; `OjbsWorld` if a cinematic camera is added |
| 6 | TTF/chroma text | shader is trivial, atlas is the work; chroma alone can be done with vanilla font per-char colors | **M** shader / **L** full atlas | `OjbsHelper` HUD text path |

### 7.3 Concrete first patch (saturation)

- Add to `OjbsHelper`: `postProgram`, `postFbo`, `postTexture`, `postWidth/Height`, compiled lazily.
- GLSL 120 pair:
  - vertex: `attribute vec2 pos; attribute vec2 uv; varying vec2 vUv; void main(){ vUv=uv; gl_Position=vec4(pos,0,1); }`
  - fragment: the HSBC body from section 2.2 with `texture2D`.
- In `OjbsWorld.render(ave)` at the existing `ave.h()V` hook: bind the temp FBO, draw a fullscreen quad sampling the main framebuffer texture, then blit back (reuse the existing EXT blit path).
- Guard: skip when `OpenGL20` is unavailable or the FBO is incomplete; keep the current direct path.

### 7.4 Risks and constraints

- 1.8.9 context is typically OpenGL 2.1: use `#version 120`, `GL20`, and `ARB/EXT_framebuffer_object`; do not assume VAOs or `texture()`.
- MC 1.8.9's framebuffer depth is a renderbuffer, not a texture. Any depth-sampling pass (cosmetic highlight with occlusion, DOF) must copy depth into our own texture (`glCopyTexImage2D` with `GL_DEPTH_COMPONENT` or `EXT_framebuffer_blit`). That copy is what makes those passes M/L instead of S.
- All passes must save/restore blend, depth, cull, program, texture binding and viewport, as the WebOSR renderer does.
- Keep the HUD cache FBO separate from the new post FBOs; the HUD cache is NEAREST and color-only by design.

---

## 8. References

- Shader assets: `java/ojbs-helper/assets/lunar-gui/shaders/**`
- Post-effect Java: `fzpabuphiduemu`, `gmvoqnbpkmjqox`, `fbmieohxaujorl`, `uoxprikwesvzav`, `fhcsjcxlmshizc`
- Effects: `frzthinbbggnhm`/`ibklkkhknvanem` (motion blur), `fvsytunjyrzoou`/`pvczztzucvhydt` (saturation), `lqihywptrmahal`/`efentekxgldfmn` (menu blur), `vglvzqpjhtmaqm`/`tpfbicuzmkmuxh` (DOF), `yzueczlqkwfxat`/`ieapbgzajrjczi`/`eirjbegqnxhtap` (cosmetic highlight)
- Fonts: `ouhvuxxouywikl`, `puvgbcstzksfxn`, `vkakxigzrwqbcg`, `uclzwlvutkwych`
- Framebuffer/depth: `stwcjpgcgoklcu`, `rooaznmcisgymc`, `hgdaycbdwtbxyh`, `irxlddwvphvqjs`, `ebkewbvszbxybf`
- Prior docs: `research/25`, `research/36`, `research/02`, `research/16`, `research/17`, `research/56`
