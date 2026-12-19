# intel-future-gl-rendering - OpenGL techniques that keep 1.8.9 pixels identical

Date: 2026-12-19. Web-intel desk, read-only. Scope: the OpenGL practices worth adopting in
`java/ojbs-helper` and `crates/ojbs-render` **without changing a single 1.8.9 pixel**.
Prior art read first: `02-render-ui-architecture.md`, `25-render-pipeline-bible.md`,
`36-lunar-batching-hud-caching-re.md`, `72-lunar-shaders-post-re.md`, `77-minecraft-hot-render-sites.md`,
`101-intel-1889-modding.md`, `110-intel-java-runtime-pitfalls.md`, `115-hud-visual-diff.md`,
`118-intel-1889-networking-internals.md`. Those cover Lunar's own batching/HUD cache and the vanilla
frame spine; this file does not repeat them. It documents the GL contract underneath and what a
modern implementation may change for free versus what it must not touch.

**Tagging.** `[WEB]` = read from a public source this session (URL given). `[LOCAL]` = read from an
artifact in this repo (source dump, dossier). `[INFERRED]` = reasoned from sourced facts, not directly
observed. `no-data` = searched, nothing authoritative found. Every numeric constant is quoted from
a source; nothing is rounded by memory.

**Source families.** Minecraft 1.8.9 MCP source via the `MavenMCP-1.8.9` mirror (rendered on
`mc-packet-reference.netlify.app`, raw files on `raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9`),
LWJGL 2.9.4 source, Khronos reference pages and extension specs, OptiFine documentation, LearnOpenGL,
and archived Khronos wiki pages. Full ledger in §5.

---

## 0. Verdict

1.8.9 is a **compatibility-profile, fixed-function renderer** that draws through four different
submission paths at once: immediate mode (`glBegin` for font glyphs), the CPU-backed Tessellator
(one `glDrawArrays` per batch), display lists (chunks and sky when VBO is off), and one real VBO
path (chunks when `useVbo`). It runs on a GL 2.1 feature baseline, on a context created with **no
version request**, **no multisampling**, **no sRGB**, **depth 24**, and **no requested stencil**.

The modernization that is free of visual change is therefore narrow and specific:

- **State ownership and exact restore** (the biggest real bug source in injected overlays).
- **Exact reproduction of vanilla's texture filters, mip chain, atlas insets and FBO formats.**
- **VBO/VAO batching only where draw order, blend state and vertex data are preserved.**
- **Shaders that are algebraically identical to the fixed-function pipeline** (modulate, fog,
  alpha test, lightmap), verified against golden frames.

Everything that changes sampling (linear filtering of pixel art, hardware mip generation,
anisotropic filtering, MSAA/FXAA/SSAA, sRGB framebuffers, fractional GUI scaling) is a
**deliberate visual change** and must stay opt-in, never in the parity path.

---

## 1. The 1.8.9 GL baseline, with constants

### 1.1 Context and default framebuffer

| Fact | Value | Evidence |
|---|---|---|
| LWJGL | 2.9.4 | `[WEB]` crash logs: https://www.minecraftforum.net/forums/support/java-edition-support/2935232-crash-playing-older-version-1-8-9 ; https://github.com/PolyMC/PolyMC/issues/1533 |
| Window creation | `Display.create((new PixelFormat()).withDepthBits(24))` | `[WEB]` `Minecraft.createDisplay` https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/Minecraft.java |
| PixelFormat defaults | depth 8 (overridden to 24), alpha 0, stencil 0, **samples 0**, **sRGB false** | `[WEB]` LWJGL `PixelFormat.java` https://raw.githubusercontent.com/LWJGL/lwjgl/master/src/java/org/lwjgl/opengl/PixelFormat.java |
| GL version requested | none; driver default compatibility context | `[INFERRED]` from `Display.create(PixelFormat)` having no context-attrib path in LWJGL 2.9.4 |
| Feature detection | FBO if GL>=1.4 + separate blend + FBO ext; shaders if GL 2.1 or ARB; VBO if GL 1.5 or ARB | `[WEB]` `OpenGlHelper.initializeTextures` https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/renderer/OpenGlHelper.java |
| GL error checking | `glGetError()` once per frame (`checkGLError("Pre render"/"Post render")`) | `[WEB]` `Minecraft.runGameLoop` |

Consequence `[INFERRED]`: on a current driver the game gets a **4.6 compatibility profile** but only
ever asks for 2.1-era behaviour. `glBegin`, display lists, `GL_QUADS`, matrix stacks and `GL_ALPHA_TEST`
all remain legal. A core-profile context would break the client, so any Rust/GL helper loaded into
this process must request a **compatibility** profile and test capabilities, not assume 2.1.

VAOs are core only in GL 3.0 `[WEB]` https://registry.khronos.org/OpenGL-Refpages/gl4/html/glGenVertexArrays.xhtml;
on a 2.1 context they exist only through `GL_ARB_vertex_array_object`. `glMapBufferRange` and
`glBlitFramebuffer` are likewise 3.0 entry points `[WEB]`
https://registry.khronos.org/OpenGL-Refpages/gl4/html/glMapBufferRange.xhtml ,
https://registry.khronos.org/OpenGL-Refpages/gl4/html/glBlitFramebuffer.xhtml .

### 1.2 Framebuffer formats (vanilla main FBO)

`Framebuffer` is `net/minecraft/client/shader/Framebuffer.java` `[WEB]`
https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/shader/Framebuffer.java :

| Property | Exact value |
|---|---|
| Color attachment | `glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL)` |
| Color filter | `GL_NEAREST` (9728) for min and mag |
| Color wrap | `GL_CLAMP` (10496) - the legacy border-clamp mode, not `GL_CLAMP_TO_EDGE` |
| Depth attachment | renderbuffer `GL_DEPTH_COMPONENT24` (33190) when `useDepth` |
| Stencil | none at all (no stencil attachment; default framebuffer only asks for 0 stencil bits) |
| Complete check | `glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE` throws |

Present path (`framebufferRenderExt(fbW, fbH, true)`): `colorMask(true,true,true,false)`,
`disableDepth`, `depthMask(false)`, `ortho(0, fbW, fbH, 0, 1000, 3000)`, `loadIdentity`,
`translate(0,0,-2000)`, `viewport(0,0,fbW,fbH)`, texture 2D on, lighting/alpha/blend off, quad with
`POSITION_TEX_COLOR`, then depth and color masks restored. **Alpha is not written to the window.**
The blit is a textured quad through a `GL_NEAREST` texture, not `glBlitFramebuffer`.

The same `Framebuffer` class backs the entity-outline target and the vanilla post-processing
`ShaderGroup` targets `[WEB]` `RenderGlobal.makeEntityOutlineShader`, `Minecraft.startGame`.

`framebufferClear()`: `clearColor(framebufferColor)` (main FBO is set to `(0,0,0,0)`), `clearDepth(1.0)`,
`clear(16640)` = `GL_COLOR_BUFFER_BIT (16384) | GL_DEPTH_BUFFER_BIT (256)`.

### 1.3 Projection, viewport, GUI scale

All from `EntityRenderer` `[WEB]` unless noted:

| Site | Exact call |
|---|---|
| World pass | `Project.gluPerspective(fov, displayWidth/displayHeight, 0.05F, farPlaneDistance * MathHelper.SQRT_2)` |
| `farPlaneDistance` | `renderDistanceChunks * 16` (float) |
| Sky pass | perspective `0.05F, far * 2.0F`, then restored to `far * SQRT_2` |
| Hand pass | perspective `0.05F, far * 2.0F` |
| Rain/cloud-adjacent pass | one site uses `far * 4.0F`, then restores `far * SQRT_2` |
| HUD / screen overlay | `matrixMode(GL_PROJECTION); loadIdentity; ortho(0, scaledWidth_d, scaledHeight_d, 0, 1000, 3000); matrixMode(GL_MODELVIEW); loadIdentity; translate(0,0,-2000)` (`setupOverlayRendering`) |
| Clear before screen | `clear(GL_DEPTH_BUFFER_BIT)` (256) |
| FOV | `70.0F` default, `gameSettings.fovSetting` when used, scaled by hand modifier, underwater `* 60/70`, death curve |

`ScaledResolution` `[WEB]`
https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/gui/ScaledResolution.java :
integer `scaleFactor` starting at 1, incremented while `width/(s+1) >= 320 && height/(s+1) >= 240`,
capped by `guiScale` (0 = no cap), and forced even (unless 1) when the unicode font is active.
`scaledWidthD = displayWidth / scaleFactor` as a **double**; `scaledWidth = ceil(scaledWidthD)`.

Consequence `[INFERRED]`: GUI coordinates are logical pixels; at scale 2 one logical pixel is
exactly two framebuffer pixels. Fractional GUI scaling, or drawing text at non-integer positions,
breaks the 1:1 mapping and changes every glyph edge. Keep the integer factor.

### 1.3.1 Fixed-function state at startup

`Minecraft.startGame` sets `[WEB]`: `enableTexture2D`, `shadeModel(7425)` (GL_SMOOTH),
`clearDepth(1.0)`, `enableDepth`, `depthFunc(515)` (GL_LEQUAL), `enableAlpha`,
`alphaFunc(516, 0.1F)` (GL_GREATER, 0.1), `cullFace(1029)` (GL_BACK), projection/modelview reset.
`GL_DITHER` and `GL_MULTISAMPLE` start enabled by GL default `[WEB]`
https://registry.khronos.org/OpenGL-Refpages/gl4/html/glEnable.xhtml (initial values TRUE for those two,
FALSE for the rest). No vanilla call was found that disables dithering; for pixel parity, leave it in
the same state on both paths.

### 1.4 Texture upload, filters, mipmaps

`TextureUtil` `[WEB]`
https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/renderer/texture/TextureUtil.java :

- Uploads always use `internalformat = GL_RGBA`, `format = GL_BGRA`,
  `type = GL_UNSIGNED_INT_8_8_8_8_REV` (Windows-friendly byte order), through a 4 Mi pixels direct
  `IntBuffer` (`glTexSubImage2D` in rows of at most `4194304 / width`).
- `allocateTextureImpl` sets `GL_TEXTURE_MAX_LEVEL`, `MIN_LOD 0`, `MAX_LOD level`, `LOD_BIAS 0`, then
  allocates every level with `glTexImage2D(..., i, GL_RGBA, w >> i, h >> i, 0, GL_BGRA,
  GL_UNSIGNED_INT_8_8_8_8_REV, null)`.
- Mipmaps are generated **in software**, not by the driver: components are converted to linear with
  `pow(c/255, 2.2)`, averaged, and converted back with `pow(avg, 0.45454545454545453)`. Alpha is
  averaged only over texels whose alpha is nonzero (divided by 4 regardless), and for levels > 0 an
  averaged alpha below 96 is forced to 0.
- `TextureAtlasSprite.initSprite` insets each sprite's UVs by `0.01 / atlasWidth` and
  `0.01 / atlasHeight` `[WEB]` https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/renderer/texture/TextureAtlasSprite.java .

`AbstractTexture.setBlurMipmapDirect(blur, mipmap)` `[WEB]`
https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/renderer/texture/AbstractTexture.java
is the filter state machine:

| blur | mipmap | GL_TEXTURE_MIN_FILTER | GL_TEXTURE_MAG_FILTER |
|---|---|---|---|
| false | false | `GL_NEAREST` (9728) | `GL_NEAREST` |
| false | true | `GL_NEAREST_MIPMAP_LINEAR` (9986) | `GL_NEAREST` |
| true | false | `GL_LINEAR` (9729) | `GL_LINEAR` |
| true | true | `GL_LINEAR_MIPMAP_LINEAR` (9987) | `GL_LINEAR` |

The block atlas is initialized with `setBlurMipmapDirect(false, mipmapLevels > 0)` `[WEB]`
`Minecraft.startGame`. `TextureMap.loadTextureAtlas` uploads each sprite's software mip chain into
the atlas `[WEB]`. Per-layer `setBlurMipmap(...)` / `restoreLastBlurMipmap()` calls bracket special
passes (e.g. damaged-block icons in `EntityRenderer` lines 1389-1391 and 1434-1436) `[WEB]`.

OptiFine adds (all opt-in, all pixel-changing) `[WEB]` https://optifine.net:
Mipmap level OFF/1/2/3/Max, Mipmap type Nearest/Linear, Anisotropic Filtering OFF/2/4/8/16,
Antialiasing OFF/2/4/6/8/12/16.

### 1.5 Block atlas

- One stitched atlas, max size `GL_MAX_TEXTURE_SIZE` from the driver, `mipmapLevels` from settings;
  the stitcher reserves mip padding; sprites that are not power-of-two cap the level count `[WEB]`
  `TextureMap.loadTextureAtlas`.
- Missing sprite is a 16x16 magenta/black checker `[WEB]` `TextureUtil` static block.
- Animation frames replace sub-rects of the atlas in place (`updateAnimation` ->
  `TextureUtil.uploadTextureMipmap`) `[WEB]` `TextureAtlasSprite`.

### 1.6 Text

`FontRenderer` `[WEB]`
https://raw.githubusercontent.com/Marcelektro/MavenMCP-1.8.9/master/src/main/java/net/minecraft/client/gui/FontRenderer.java :

- ASCII sheet `textures/font/ascii.png` is treated as a 16x16 grid; the code computes `j/16` and
  `i/16` for cell size and samples `i = ch%16*8`, `j = ch/16*8` over `128.0F`. The default sheet is
  128x128, 8x8 cells.
- Per-glyph advance is measured from the rightmost non-transparent column:
  `(int)(0.5 + col * (8.0F/cellW)) + 1`; space is hard-coded `3 + 1 = 4`.
- `renderDefaultChar` uses `glBegin(GL_TRIANGLE_STRIP)` with four `glTexCoord2f`/`glVertex3f`
  pairs; V spans `+7.99F`, U spans `l - 0.01F`.
- After each glyph, `posX += (int)f` - advances are truncated to integers, so glyph origins stay on
  whole pixels.
- Shadow: draw at `(x+1, y+1)` with `color = (color & 16579836) >> 2 | color & -16777216`.
- Unicode pages are 256x256 (`textures/font/unicode_page_%02x.png`), metrics from
  `font/glyph_sizes.bin` (one byte per char, nibbles = left/right).
- The font texture is loaded through `SimpleTexture` with no `.mcmeta`, so `blur=false, clamp=false`
  -> `GL_NEAREST` + `GL_REPEAT` `[WEB]` `SimpleTexture.loadTexture` and `TextureUtil.uploadTextureImageAllocate`.
- `FONT_HEIGHT = 9`.

### 1.7 Blend / alpha / depth state machine (observed pairs)

`glBlendFuncSeparate` semantics from `[WEB]`
https://registry.khronos.org/OpenGL-Refpages/gl4/html/glBlendFuncSeparate.xhtml ; initial values
`ONE, ZERO, ONE, ZERO`. Pairs read in the 1.8.9 sources:

| Call site | (srcRGB, dstRGB, srcA, dstA) | Meaning |
|---|---|---|
| World translucent, HUD, most GUI layers | `(770, 771, 1, 0)` | `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`; alpha `ONE, ZERO` |
| Damaged-block overlay, item glint | `(770, 1, 1, 0)` | `SRC_ALPHA, ONE` (additive in RGB) |
| Entity outline composite | `(770, 771, 0, 1)` | `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`; alpha `ZERO, ONE` |
| Damaged blocks pre-pass | `(774, 768, 1, 0)` | `DST_COLOR, SRC_COLOR` |

Alpha test: `GL_ALPHA_TEST` on, `GL_GREATER` (516) with ref `0.5` for the world and `0.1` for the HUD
and screens `[WEB]` `EntityRenderer.renderWorld` / `updateCameraAndRender`, corroborated `[LOCAL]`
`25-render-pipeline-bible.md` §1.

Order of operations `[INFERRED]` from the GL pipeline and the `glAlphaFunc` wording ("the incoming
fragment is drawn if it also passes subsequent stencil and depth buffer tests" `[WEB]`
https://registry.khronos.org/OpenGL-Refpages/gl2.1/xhtml/glAlphaFunc.xml): texture environment ->
fog -> alpha test (discard) -> stencil -> depth test/write -> blend -> dither -> framebuffer. A
fragment killed by alpha test never writes depth. A shader port that does `discard` after writing
depth, or that blends before testing alpha, changes occlusion.

### 1.8 Geometry submission paths

| Path | Mechanism | Evidence |
|---|---|---|
| Font glyphs | immediate `glBegin(GL_TRIANGLE_STRIP)` | `[WEB]` `FontRenderer.renderDefaultChar` |
| Tessellator (entities, GUI, particles, item models, sky...) | CPU direct `ByteBuffer`, one static instance, `new Tessellator(2097152)` ints -> `bufferSizeIn * 4` = 8 MiB | `[WEB]` `Tessellator.java`, `WorldRenderer.java` |
| Tessellator draw | client arrays via `glVertexPointer`/`glTexCoordPointer`/`glColorPointer`/`glNormalPointer`, `glDrawArrays`, then disable arrays | `[WEB]` `WorldVertexBufferUploader.java` |
| Chunk VBO path | one `GL_ARRAY_BUFFER` per chunk/layer, `glBufferData`, stride **28** bytes: pos 3f@0, color 4ub@12, uv 2f@16, lightmap 2s@24; `glDrawArrays(GL_QUADS=7)`; no VAO, no index buffer | `[WEB]` `VboRenderList.java`, `VertexBuffer.java` |
| Chunk display-list path | `glNewList(GL_COMPILE)` when VBO off | `[WEB]` `RenderGlobal.renderBlockLayer`, `renderSky`, `renderStars` |
| Sky/stars | VBO or display list depending on `useVbo` | `[WEB]` `RenderGlobal` |

So "immediate mode" is only the font path; everything else already batches on the CPU and issues
one draw per batch. The real cost is per-batch client-array setup and buffer re-specification, not
per-vertex `glVertex`.

---

## 2. Parity techniques

### 2.1 Fixed-function vs programmable pipeline

The rule: a shader may replace fixed function only if it computes the **same value in the same
space at the same stage**. For the 2D/HUD path that is exactly reproducible:

- vertex: `gl_Position = gl_ProjectionMatrix * gl_ModelViewMatrix * gl_Vertex` (GLSL 120
  `ftransform()`), same matrices fed in the same order;
- texture: `GL_MODULATE` is `Cv = Cp * Cs`, `Av = Ap * As` `[WEB]`
  https://registry.khronos.org/OpenGL-Refpages/gl2.1/xhtml/glTexEnv.xml ;
- fog: applied to RGB after texturing, alpha untouched; `GL_LINEAR` factor
  `(end - d) / (end - start)`, `GL_EXP2` factor `exp(-(density*d)^2)`;
- alpha test: strict `GL_GREATER`, i.e. discard when `alpha <= ref`;
- no sRGB conversion, no dithering changes, same clamp to [0,1] on UNORM8 write.

A parity fragment shader for the vanilla textured path (GLSL 120):

```glsl
// parity.frag - algebraically identical to the 1.8.9 fixed-function path
uniform sampler2D uTex;
uniform float uAlphaRef;      // 0.5 world, 0.1 HUD
uniform vec3  uFogColor;
uniform float uFogStart;
uniform float uFogEnd;

varying vec4  vColor;
varying vec2  vUV;
varying float vEyeDist;

void main() {
    vec4 c = vColor * texture2D(uTex, vUV);              // GL_MODULATE
    float f = clamp((uFogEnd - vEyeDist) / (uFogEnd - uFogStart), 0.0, 1.0);
    c.rgb = mix(uFogColor, c.rgb, f);                     // fog: RGB only
    if (c.a <= uAlphaRef) discard;                        // GL_GREATER
    gl_FragColor = c;
}
```

For lit item/entity passes, either keep fixed-function lighting (two lights at the exact
`RenderHelper` positions `[WEB]` `RenderHelper.java`) or port the full per-light equation with the
same material and `GL_COLOR_MATERIAL` tracking; a "looks the same" approximation is a visual change.
The multitexture lightmap stage is a combiner: read back `GL_TEXTURE_ENV_MODE` and the
`GL_COMBINE_*` state at the draw site and mirror it; do not assume `GL_MODULATE` for unit 1.

`[INFERRED]` GLSL 120 compatibility built-ins (`ftransform`, `gl_FogFragCoord`, `gl_FrontColor`)
give the closest bit-for-bit match because they lower to the same fixed-function hardware path;
availability depends on the driver's compatibility profile and must be probed.

### 2.2 VAO/VBO batching vs immediate mode

What can change with no pixel difference:

- replace client-array setup with a VAO per **vertex format** (not per draw) and a VBO;
- keep the exact vertex format and stride (the chunk format is 28 bytes, table in §1.8);
- keep `GL_QUADS` (draw mode 7) in a compatibility profile. Converting quads to triangles can change
  pixels on the shared diagonal because the split is implementation-defined `[INFERRED]`;
  `GL_QUADS` was removed from core 3.2+, another reason to stay compatibility;
- keep draw order inside each blend layer. Merging opaque draws is safe only when state is identical
  and primitives do not overlap; translucent draws must stay back-to-front;
- stream dynamic buffers with orphaning (`glBufferData(..., NULL, ...)`) or
  `glMapBufferRange(GL_MAP_WRITE_BIT | GL_MAP_INVALIDATE_BUFFER_BIT)` instead of re-specifying every
  frame `[WEB]` https://web.archive.org/web/20250118034434/https://www.khronos.org/opengl/wiki/Buffer_Object_Streaming ;
- use display lists only for static geometry whose replayed state is exactly what the VBO+state path
  would set.

What must not change: the matrices, the per-vertex data (including the 4-bit-per-channel color bytes
and the short lightmap coords), the draw mode, the texture unit assignments, and the state at draw.

### 2.3 Texture atlasing and mipmaps

- Keep vanilla's **software** mip chain (§1.4). `glGenerateMipmap` `[WEB]`
  https://registry.khronos.org/OpenGL-Refpages/gl4/html/glGenerateMipmap.xhtml is "repeated,
  filtered reduction" - a box filter in whatever space the implementation chooses, almost always
  linear-light or simple byte average. It does not reproduce vanilla's gamma-2.2 average nor the
  alpha<96 cut, so cutout edges and translucent fades differ at distance.
- Keep the UV inset (`0.01/atlasSize`) and the stitcher's mip padding; without them, nearest-mip
  sampling bleeds neighbouring sprites.
- Keep `GL_NEAREST_MIPMAP_LINEAR` for mipmapped pixel-art layers. `GL_LINEAR_MIPMAP_LINEAR` is the
  OptiFine "Linear" mipmap type, a deliberate change.
- Anisotropic filtering (`TEXTURE_MAX_ANISOTROPY_EXT = 0x84FE`, initial 1.0, max query 0x84FF) `[WEB]`
  https://registry.khronos.org/OpenGL/extensions/EXT/EXT_texture_filter_anisotropic.txt is OptiFine
  only and changes oblique surfaces. Opt-in.
- `ojbs-render`'s atlas (`crates/ojbs-render/src/atlas.rs`) documents a half-texel inset for
  bilinear cosmetic sampling. That is correct for cosmetics but must **not** be reused for 1.8.9 HUD
  glyph/icon sampling, which is nearest and uses the vanilla inset.

### 2.4 FBO formats

Parity target for anything that emulates the vanilla main target or HUD cache:

| Attachment | Format | Params |
|---|---|---|
| Color | `GL_RGBA8` (`glTexImage2D` with sized internal format, `GL_RGBA`/`GL_UNSIGNED_BYTE` upload) | `MIN/MAG = GL_NEAREST`, `WRAP = GL_CLAMP` (or `CLAMP_TO_EDGE`, §2.9), `MAX_LEVEL = 0` if no mips |
| Depth | `GL_DEPTH_COMPONENT24` renderbuffer (`33190`), `GL_DEPTH_ATTACHMENT` | not sampled |
| Depth+stencil (only if we need stencil) | `GL_DEPTH24_STENCIL8` (`0x88F0`), `GL_DEPTH_STENCIL_ATTACHMENT` | `[WEB]` https://registry.khronos.org/OpenGL-Refpages/gl4/html/glRenderbufferStorage.xhtml |

Rules:

- Use **sized** internal formats, not `GL_RGBA`/`GL_RGB`; unsized formats let the driver choose
  precision `[WEB]` https://web.archive.org/web/20241215205445/https://www.khronos.org/opengl/wiki/Common_Mistakes .
- Set `GL_TEXTURE_MAX_LEVEL` (and `BASE_LEVEL`) so a mipmap min filter cannot make the texture
  incomplete.
- Prefer a renderbuffer for depth unless a pass must sample depth; `glBlitFramebuffer` requires
  matching depth formats for depth copies `[WEB]`
  https://registry.khronos.org/OpenGL-Refpages/gl4/html/glBlitFramebuffer.xhtml .
- Do **not** enable `GL_FRAMEBUFFER_SRGB`, and do not use `GL_SRGB8_ALPHA8`. With it disabled, or with
  a non-sRGB attachment, values are written unchanged; with it enabled the destination is linearized
  before blending and the result is re-encoded `[WEB]`
  https://registry.khronos.org/OpenGL/extensions/ARB/ARB_framebuffer_sRGB.txt . 1.8.9 never selects
  an sRGB pixel format (`PixelFormat.sRGB = false`) and uploads every texture as plain `GL_RGBA`.
- For HDR intermediate buffers used by optional shader effects, `RGBA16F` is fine **as long as** the
  final composite writes to an RGBA8 non-sRGB target with the same math as vanilla; the buffer
  precision itself changes rounding, so it belongs to the opt-in path.

### 2.5 Blending state machine

Model it as one immutable struct and dedupe on it:

```rust
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub struct BlendState {
    pub src_rgb: u32, pub dst_rgb: u32,
    pub src_alpha: u32, pub dst_alpha: u32,
    pub eq_rgb: u32, pub eq_alpha: u32,   // GL_FUNC_ADD by default
    pub alpha_test: Option<(u32, f32)>,   // (GL_GREATER, 0.5 | 0.1)
    pub color_mask: [bool; 4],
    pub depth_mask: bool,
}
```

Presets observed in 1.8.9: `TRANSLUCENT = (770,771,1,0)`, `ADDITIVE = (770,1,1,0)`,
`OUTLINE = (770,771,0,1)`, `DAMAGE = (774,768,1,0)`. Never let a draw inherit ambient state; set the
whole tuple before each draw and restore the previous tuple after injected overlays. `glBlendEquation`
is never changed by vanilla as far as the read sources show `[INFERRED]`; assert `GL_FUNC_ADD`.

### 2.6 Text rendering

- **Parity path:** keep the bitmap atlas. 1.8.9's look is defined by nearest sampling of 8x8 glyph
  cells at integer positions, integer advances, a 1px shadow at `(x+1,y+1)` with the exact shadow
  color, and `FONT_HEIGHT = 9`. `crates/ojbs-render/src/font.rs` already pins these constants
  (`FONT_HEIGHT`, `ASCENT`, `SPACE_WIDTH`, `SHADOW_OFFSET`, `ASCII_WIDTHS`) `[LOCAL]`; keep them the
  single source of truth and add golden tests.
- **Scalable path (opt-in):** MSDF via `msdfgen` (MIT `[WEB]` https://github.com/Chlumsky/msdfgen ,
  README and LICENSE.txt) reproduces sharp corners with a 3-channel distance field; the fragment
  shader takes the median of RGB and maps it through `screenPxRange()`. Good for the launcher,
  settings previews and the HUD editor at arbitrary zoom. It antialiases by construction, so it is
  not 1:1 and never goes into the in-game HUD parity path.
- If TTF rasterization is used at all, rasterize at the exact target pixel size (the `fontdue`
  dependency in `ojbs-render`), never scale the bitmap.
- `GL_UNPACK_ALIGNMENT` must be 1 for single-channel glyph uploads `[WEB]`
  https://learnopengl.com/In-Practice/Text-Rendering .

### 2.7 Anti-aliasing

| Option | 1.8.9 status | Parity effect |
|---|---|---|
| MSAA | not requested (samples 0); OptiFine offers AA 2/4/6/8/12/16 `[WEB]` optifine.net | changes every silhouette pixel; opt-in only |
| FXAA | only as a post shader (`shaders/post/fxaa.json` exists `[WEB]` `EntityRenderer`; `MC_FXAA_LEVEL` macro 2/4 `[WEB]` OptiFine `shaders.txt`) | changes edges; opt-in |
| SMAA | not present | opt-in post pass |
| SSAA | not present | downscale must use `glBlitFramebuffer(..., GL_LINEAR)`, not a nearest-textured quad (vanilla FBO texture is `GL_NEAREST`) |
| `GL_LINE_SMOOTH` / polygon smooth | available but not used by default | leave off |

OptiFine's exact AA implementation is not published; `[INFERRED]` from the advertised sample counts
and LWJGL's `PixelFormat.withSamples` (which switches to the ARB pixel-format selection path and can
crash buggy drivers `[WEB]` `PixelFormat.java`), it is multisampled default-framebuffer MSAA. `no-data`
for a primary source confirming it.

For our own overlay: MSAA on the **default framebuffer only** (the resolve happens at swap), never on
the HUD-cache FBO (a resolve after a blit differs), and never when a parity screenshot is being taken.

### 2.8 sRGB and precision

- 1.8.9 does all math in display-referred space: textures are sampled as stored bytes, lighting and
  blending are gamma-space operations, and the result is written to an RGBA8 buffer with no encode.
  This is the look. `GL_FRAMEBUFFER_SRGB` is off by default and was never enabled in the read code
  `[INFERRED]`; enabling it would linearize blending and re-encode, visibly changing alpha edges and
  fades `[WEB]` ARB_framebuffer_sRGB.
- `GL_DITHER` is on by default `[WEB]` glEnable. With RGBA8 destinations it is usually a no-op, but
  if any target is lower precision, dithering changes low bits. Match the state on both paths.
- Shader `highp` on desktop is IEEE 32-bit float; fixed function is also float. The real precision
  trap is **CPU-side**: 1.8.9 builds camera/chunk offsets in `double` and casts to `float` per vertex
  (`WorldRenderer.pos(double)` -> `putFloat((float)(x + xOffset))` `[WEB]` `WorldRenderer.java`).
  Preserve the order `(x + offset)` as double, then cast once; pre-casting the offset changes far-away vertices.

### 2.9 Pitfall table

| Pitfall | Consequence | Guard |
|---|---|---|
| `glPushAttrib(8256)` / `glPopAttrib` around cached-state code | `GlStateManager`'s cached enable/blend values desync from the server state after pop; later `enable/disable` calls are skipped and the wrong state leaks | never mix pushAttrib with the cache; or re-sync the cache after pop. 8256 = `GL_ENABLE_BIT(0x2000)` + `GL_LIGHTING_BIT(0x40)` `[WEB]` glPushAttrib refpage |
| raw `glActiveTexture` / `glBindTexture` outside the cache | cache believes another unit/texture is bound | all injected GL goes through the same state owner |
| deleting a bound texture | binding becomes 0, cache may keep the dead name | unbind before delete |
| incomplete texture (mipmap min filter without mips) | samples black | set `MAX_LEVEL` or upload the chain |
| `GL_CLAMP` vs `GL_CLAMP_TO_EDGE` | edge texels differ when a border is used; with no border and NEAREST they coincide `[INFERRED]` | keep vanilla's `GL_CLAMP` only on the parity FBO; use `CLAMP_TO_EDGE` for new targets |
| `GL_UNPACK_ALIGNMENT` left at 4 for R8 glyphs | skewed/diagonal glyphs | set 1 around the upload, restore after |
| `glGetError` every frame | pipeline stall | use `KHR_debug`/`GL_DEBUG_OUTPUT` when available; error checks at boundaries only |
| non-integer GUI scale / fractional text positions | every glyph edge resamples | integer scale factor, floor positions |
| sRGB enable or `GL_SRGB8` textures | blended edges and gradients shift | assert disabled in the parity path |
| linear filtering on the 8x8 font or block atlas | pixel art blurs | nearest in the parity path |
| hardware mip generation | distant cutout/translucent sprites differ | software chain per §1.4 |
| VAO left bound | later `glBindBuffer(GL_ELEMENT_ARRAY_BUFFER)` edits the VAO | bind 0 after each batch |
| FBO left bound / viewport left changed | everything after draws to the wrong target or wrong rect | RAII restore of FBO + viewport |
| alpha test replaced by blend | depth writes and occlusion change | `discard` before depth write |

---

## 3. Adoption map - no look change

### `java/ojbs-helper`

1. **State owner for injected GL.** One class that snapshots and restores the exact tuple
   (blend funcs/equations, alpha test, depth test/mask/func, cull, texture unit/binding, color mask,
   FBO, viewport, shader program, VAO) around every hook. The cache in `GlStateManager` is not a
   full state owner (it tracks enables but not texenv, filters, bindings per unit after deletes, or
   pushAttrib). This removes the classic "HUD renders fine then the world goes transparent" leak.
2. **Use the game's own Tessellator / GlStateManager for injected geometry** instead of raw
   `glBegin` in hooks - same vertex format, same upload path, same cache, same draw.
3. **Keep the 50 ms HUD-cache contract** from `36-lunar-batching-hud-caching-re.md` `[LOCAL]`:
   invalidate through the dirty flag rather than forcing per-frame redraws; respect the ortho
   `(0, w, h, 0, 1000, 3000)` + `translate(0,0,-2000)` projection when drawing into the cache.
4. **No sRGB, no MSAA, no fractional scale in the parity path.** If AA is wanted, add it as a
   separate post pass over the finished frame.
5. **Text through `FontRenderer`**, not a TTF path, whenever the output must match.

### `crates/ojbs-render`

1. **Mip-chain parity generator.** Port `TextureUtil.generateMipmapData` exactly (gamma 2.2
   average, alpha rules, level count) and unit-test it against vectors generated from 1.8.9
   `[WEB]` `TextureUtil`. This is the single highest-value rendering change: it lets any Rust-side
   atlas be uploaded with vanilla's mips instead of the driver's.
2. **Atlas metadata for mipmaps.** `atlas.rs` already has deterministic packing, padding and a
   half-texel inset; add a flag distinguishing "bilinear cosmetic sampling" (current inset) from
   "1.8.9 nearest sampling" (vanilla `0.01/atlasSize` inset, mip padding per level).
3. **Integer-advance font is already right.** Keep `font.rs`'s `ASCII_WIDTHS`/`FONT_HEIGHT` as the
   only metrics source; add golden-image tests for the shadow color formula and the `(int)` advance.
4. **MSDF only for preview surfaces.** `preview.rs` is GL-free by design; an MSDF glyph cache can
   live beside the bitmap path as a separate `FontAtlas` mode used by the Locker/launcher preview,
   never by the HUD.
5. **Upload format preference.** For RGBA8 on Windows, `GL_BGRA` +
   `GL_UNSIGNED_INT_8_8_8_8_REV` is the fast path (vanilla uses it; Common Mistakes agrees
   `[WEB]` archive). Keep decode output in the byte order the uploader wants.

---

## 4. Ranked top-10 - what to adopt next

| # | Adoption | Where | Visual risk | Payoff |
|---|---|---|---|---|
| 1 | Full GL-state snapshot/restore around every injected draw | helper | none | kills state-leak bugs, the #1 HUD corruption source |
| 2 | Software mip-chain parity generator + golden vectors | render | none | distant sprites match vanilla exactly |
| 3 | FBO parity constants (RGBA8, DEPTH24, NEAREST, MAX_LEVEL, no sRGB) | helper + render | none | correct formats, no incomplete-texture black |
| 4 | Fixed-function-parity shaders for the HUD/2D path (modulate, fog, alpha test) | helper | none if golden-tested | enables programmable effects later without changing pixels |
| 5 | VAO per vertex format + VBO with orphaning for dynamic HUD geometry | helper | none if order/state preserved | fewer driver calls, same triangles |
6 | Bitmap font locked to NEAREST + integer advances + exact shadow | helper + render | none | text is the most visible parity surface |
| 7 | `glMapBufferRange`/`glBufferData(NULL)` streaming policy instead of per-frame re-spec | helper | none | less implicit sync |
| 8 | Optional MSAA/FXAA/SMAA/SSAA as an explicit post/context option, off in parity mode | helper | opt-in only | user choice, screenshots stay exact |
| 9 | `GL_FRAMEBUFFER_SRGB` guard + `GL_DITHER` state assertions | helper + render | none | prevents silent color-space drift |
| 10 | MSDF glyph cache for launcher/menu/preview at arbitrary zoom | render | opt-in surfaces only | crisp scalable UI text without touching HUD |

Not recommended: core-profile migration, hardware mipmaps for the block atlas, anisotropic
filtering by default, sRGB pipeline, MSAA on the HUD-cache FBO, fractional GUI scaling.

---

## 5. Source ledger

| Source | Version / license | Used for |
|---|---|---|
| `MavenMCP-1.8.9` (Marcelektro) via raw.githubusercontent | Minecraft 1.8.9 MCP source; Mojang code, private research use | `Framebuffer`, `TextureUtil`, `TextureMap`, `TextureAtlasSprite`, `AbstractTexture`, `SimpleTexture`, `GlStateManager`, `FontRenderer`, `RenderHelper`, `OpenGlHelper`, `Tessellator`, `WorldRenderer`, `WorldVertexBufferUploader`, `VboRenderList`, `RenderGlobal`, `EntityRenderer`, `ScaledResolution`, `Minecraft` |
| `mc-packet-reference.netlify.app` | MIT site content; MC source verbatim | rendered source access |
| LWJGL 2.9.4 `PixelFormat.java` | BSD-3-Clause | pixel format defaults, samples/sRGB fields |
| Khronos refpages: `glEnable`, `glTexImage2D`, `glGenerateMipmap`, `glGenVertexArrays`, `glMapBufferRange`, `glBlitFramebuffer`, `glBlendFuncSeparate`, `glAlphaFunc`, `glTexEnv`, `glPushAttrib` | SGI FreeB / Open Publication License | exact API semantics and version support |
| `EXT_texture_filter_anisotropic` | NVIDIA/Khronos extension spec | anisotropy tokens and semantics |
| `ARB_framebuffer_sRGB` | Khronos extension spec | sRGB conversion equations, default off |
| Archived Khronos wiki: `Buffer_Object_Streaming`, `Common_Mistakes` | CC-licensed wiki content, Wayback snapshot | streaming strategies, UFPs |
| LearnOpenGL: Framebuffers, Anti-Aliasing, Gamma Correction, Text Rendering | Joey de Vries; reference only, no code copied | FBO completeness, MSAA resolve, gamma, text |
| OptiFine docs: `optifine.net` features, `OptiFineDoc/doc/shaders.txt` | OptiFine project | AA/mipmap/AF options, shader buffer formats, FXAA macro |
| `msdfgen` | MIT, Viktor Chlumsky | MSDF generation and usage shader |
| Valve "Improved Alpha-Tested Magnification for Vector Textures" (SIGGRAPH 2007), linked from msdfgen README | Valve | original SDF text technique |

Reachability notes: khronos.org wiki pages returned HTTP errors this session and were read through
Wayback snapshots `[WEB]`; the GLSL 1.20 spec PDF was unreachable, so compatibility built-in claims
are marked `[INFERRED]`.

---

## 6. Negative findings / no-data

- `no-data`: no primary OptiFine source showing how AA levels map to samples; MSAA is `[INFERRED]`
  from the sample counts and LWJGL's `samples` field.
- `no-data`: no public OptiFine source for mipmap type -> filter mapping; Nearest vs Linear is a UI
  label, and the mapping to `GL_NEAREST_MIPMAP_LINEAR` / `GL_LINEAR_MIPMAP_LINEAR` is `[INFERRED]`
  from the names.
- `no-data`: no explicit statement that 1.8.9 never enables `GL_FRAMEBUFFER_SRGB`; the conclusion is
  `[INFERRED]` from `PixelFormat.sRGB = false`, plain `GL_RGBA` uploads, and no sRGB token in the
  classes read.
- `no-data`: exact fixed-function combiner state for the lightmap unit was not located in the
  dossiers or read classes; the recommendation is to query it at the draw site rather than assume.
- `[INFERRED]`: quad diagonal on GL_QUADS conversion is implementation-defined; verify with a
  pixel-diff test before converting any quads to triangles.
