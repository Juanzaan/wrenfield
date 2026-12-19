---
name: minecraft-189-re
description: Reverse engineer Minecraft 1.8.9 (vanilla + OptiFine) for hooks and field access. Use when a task needs 1.8.9 obfuscated class/field names, MCP mappings, render-loop order, GL state, or OptiFine-specific behavior. Companion to lunar-deobf for Lunar Client work.
---

# Minecraft 1.8.9 RE

1.8.9 is obfuscated (`ave` = Minecraft, `bhc` = ActiveRenderInfo, ...). We have MCP
mappings locally so nothing has to be guessed.

## Local inputs

- Game jar: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar`
- LWJGL: `%APPDATA%\.minecraft\libraries\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar`
- MCP: `research/mcp/1.8.9/joined.srg`, `research/mcp/mcp_stable-22-1.8.9/{fields,methods,params}.csv`
- OptiFine: `OptiFine_v1_8.jar` (HD U M6 pre2) + patcher under the Lunar install (see `research/19-lunar-platform-mappings.md`)
- Docs: `research/02-render-ui-architecture.md` (class map, call order, projection), `research/25-render-pipeline-bible.md` (method-level call order + GL state + hook points)

## Resolve a name

```powershell
# obf -> MCP
Select-String -Path research\mcp\1.8.9\joined.srg -Pattern 'bhm/'
# MCP field name -> obf
Select-String -Path research\mcp\mcp_stable-22-1.8.9\fields.csv -Pattern '^field_70695_bV,'
```

## Verified map (keep this table current)

| Need | Fact |
|---|---|
| Minecraft instance | `ave.A()Lave;` |
| Display size (px) | `ave.d` width, `ave.e` height |
| World | `ave.f` (`bdb`, WorldClient) |
| Local player | `ave.h` (`bew` -> `wn` -> `pr` -> `pk`) |
| Font renderer | `ave.k` (`avn`) |
| Entity renderer | `ave.o` (`bfk`, `EntityRenderer`) |
| Settings / FOV | `ave.t` (`avh`), `avh.aI` float |
| Timer / partial ticks | private `ave.Y` (`avl`), `avl.c` |
| Player position | `pk.s/t/u` doubles (prev `p/q/r`) |
| Player motion | `pk.v/w/x` doubles |
| Player yaw/pitch | `pk.y` / `pk.z` |
| Camera feet | static `bhc.b/c/d` doubles (TileEntityRendererDispatcher) |
| Camera yaw/pitch | `auz.f` / `auz.g` (ActiveRenderInfo) |
| Eye height | `wn.bI()` float |
| ModelBiped | `bbj` |
| RenderPlayer | `bln` (`RenderPlayer`) |
| RendererLivingEntity | `bjl` (`RendererLivingEntity`) |
| RenderManager | `biu` (`RenderManager`); per-entity dispatcher `biu.a(Lpk;DDDFFZ)Z` |
| RenderGlobal | `bfr` (`ave.g`) |
| GuiIngame / GuiNewChat | `avo` (`GuiIngame`) / `avt` (`GuiNewChat`) |
| NetHandlerPlayClient | `bcy` (`ave.u()`) |
| GuiScreen | `axu` (`ave.m`, current screen) |
| ActiveRenderInfo | `auz` (yaw `f`, pitch-ish `g`) |
| TileEntityRendererDispatcher | `bhc` (camera x/y/z are its static `b/c/d`) |
| Held item | `wn.bZ()Lzx;`, name `zx.q()`, count `zx.b` |
| Scoreboard | `adm.Z()Lauo;`, objective `auo.a(1)`, title `auk.d()`, scores `auo.i(auk)` |
| Tab list | `bcy.d()` collection of `bdc`, profile `bdc.a()` |
| Sneaking | `pk.av()` |
| Chat packet | `fy` (`S02PacketChat`), text `fy.a` (`eu` `IChatComponent`) |
| Custom payload in/out | `gg` (inbound, `a` channel / `b` buffer), `im` (outbound, `C17PacketCustomPayload`) |
| Send queue | `bcy.a(ff)` generic outbound overload; network manager `bcy.a()` (`ek`) |
| Packet buffer | `em` (`PacketBuffer`, wraps a Netty `ByteBuf`) |
| Handler interfaces | `fj` (`INetHandlerPlayClient`), `ic` (`INetHandlerPlayServer`) |
| RenderHelper | `bfl` (static `E()`, `m(int)`), used in `runGameLoop` |
| Camera view entity/world | `bhc.g` (`pk`), `bhc.f` (`adm`) |
| Debug FPS | `ave.ao` (static int) |
| Current server | `ave.Q` (`bde`), IP `bde.b`, ping `bde.e` |
| FoodStats | `wn.bl` (protected), getter `wn.cl()` -> `xg`, food `xg.a`, saturation `xg.b` |
| Potion effects | `pr.bl()` -> `Collection<pf>`; `pf.a/b/c()` = id/duration/amplifier |
| Dimension | `ave.f` -> `adm.t` (`anm` provider) -> `anm.q()` (int) |
| World name / time | `adm.x` (`ato`), `ato.k()` name, `ato.g()` total ticks |
| Player UUID | `pk.aq` (protected), fallback `pk.aK()`; profile `wn.bH`/`wn.cd()` |
| World players | `adm.f` (`List<pk>`), read via `toArray()` and cap the copy |

## Networking (`research/118`)

Obf map: `ek` NetworkManager, `el` EnumConnectionState, `fg` EnumPacketDirection
(`a` SERVERBOUND, `b` CLIENTBOUND), `ff` Packet, `em` PacketBuffer, `gg` S3F custom
payload (inbound), `im` C17 custom payload (outbound), `en` decoder, `eo` encoder,
`eq` splitter, `er` prepender, `ei`/`ej` compression decoder/encoder, `eg`/`eh`
encryption decoder/encoder, `fh` PacketThreadUtil.

Pipeline, head -> tail:
`timeout -> decrypt -> splitter -> decompress -> decoder -> encrypt -> prepender -> compress -> encoder -> packet_handler`.

- Play state: 74 clientbound + 26 serverbound packets; matches `crates/ojbs-proto`'s
  registry test exactly.
- Plugin ids: `S3F` `0x3F` (63) inbound, `C17` `0x17` (23) outbound. Vanilla 1.8.9 has
  no `REGISTER` handler - the client sends `C17("REGISTER", ...)` itself.
- Caps: `S3F` payload 1,048,576; `C17` 32,767; channel read 20 chars; decompressed
  frame 2,097,152; outer frame max a 3-byte varint (2,097,151).
- Compression threshold is runtime state (`S03` login, `S46` play), never a constant.
- Inbound `bcy` handlers begin on the Netty thread; `fh.a` schedules the game thread
  and throws `ThreadQuickExitException` to unwind Netty. A breakpoint at handler head
  is on the Netty thread.

## Hooks and render order

Read `research/25-render-pipeline-bible.md` before choosing a hook. Short version:
`ave.h()V` (updateDisplay) runs once per frame after world, HUD and current screen are
drawn and before `Display.update()`, so it is the safe place for overlays; drawing that
needs the world camera should hook `bfk` instead.

**Class-loader rule for patched classes.** A class that calls into a callback host must be
able to see that host from its own loader. Define `ojbs/Hooks` (and bridge interfaces) in the
loader that loaded the patched class - the system/app loader at `VMInit`, then each class's
own loader from `ClassPrepare` - never in the helper's child `ByteLoader`; a child-loader
class is invisible to vanilla classes and the first callback dies with
`NoClassDefFoundError`. See `crates/ojbs-agent/src/render.rs`
(`ensure_callback_classes*`) and `research/74-lunar-patch-rules.md`.

## GL parity contract (`research/intel-future-gl-rendering.md`)

1.8.9 is a compatibility-profile, fixed-function renderer: LWJGL 2.9.4, no GL version
request, no multisampling, no sRGB, depth 24, no stencil. `glBegin`, display lists,
`GL_QUADS`, matrix stacks and alpha test all remain legal. A helper loaded into the process
must request a **compatibility** profile and probe capabilities, not assume 2.1.

| Surface | Exact fact |
|---|---|
| Main FBO | colour `GL_RGBA8`, min/mag `GL_NEAREST`, wrap `GL_CLAMP`, depth renderbuffer `GL_DEPTH_COMPONENT24`, no stencil. Present is a textured quad, not `glBlitFramebuffer`, and alpha is not written to the window |
| Overlay ortho | `ortho(0, scaledW, scaledH, 0, 1000, 3000)` then modelview `translate(0,0,-2000)`; clear depth only before a screen |
| Alpha test | on, `GL_GREATER`; ref 0.5 world, 0.1 HUD/screens. A fragment killed by alpha test never writes depth |
| Blend tuples | translucent `(770,771,1,0)`, additive `(770,1,1,0)`, outline `(770,771,0,1)`, damaged-block `(774,768,1,0)`; equation stays `GL_FUNC_ADD` |
| Texture upload | `GL_RGBA`/`GL_BGRA`/`GL_UNSIGNED_INT_8_8_8_8_REV`. Mips are generated **in software**: components to linear with `pow(c/255,2.2)`, average, back with `pow(avg,0.4545...)`; alpha averaged over non-zero texels but divided by 4, and alpha < 96 forced to 0 above level 0 |
| Atlas UVs | every sprite inset by `0.01 / atlasWidth` and `0.01 / atlasHeight` |
| Font | 8x8 cells. Advance from the rightmost non-transparent column, truncated to int. Shadow at +1,+1 with `(color & 16579836) >> 2 \| color & -16777216`. `FONT_HEIGHT = 9`; NEAREST + REPEAT |
| Chunk VBO | stride 28: position 3f@0, colour 4ub@12, uv 2f@16, lightmap 2s@24; `GL_QUADS` (7); no VAO, no index buffer |

Parity rules:

- Keep the integer GUI scale (`ScaledResolution` increments while `w/(s+1) >= 320 && h/(s+1) >= 240`).
  Fractional scale or non-integer text positions resample every glyph edge.
- In the parity path: no sRGB framebuffer, no MSAA, no hardware mipmaps, no anisotropic
  filtering, no linear filtering on the 8x8 font or block atlas. Those are deliberate visual
  changes, opt-in only.
- Keep quads as quads - the diagonal split when converting to triangles is
  implementation-defined.
- Preserve draw order inside each blend layer; translucent draws stay back-to-front.
- Build camera/chunk offsets in double and cast once per vertex; pre-casting the offset changes
  far-away vertices.
- Own GL state explicitly: snapshot/restore the full tuple around injected draws, never mix
  `glPushAttrib` with `GlStateManager`'s cache, unbind before deleting, restore FBO and
  viewport, bind VAO 0 after a batch.
- `GL_UNPACK_ALIGNMENT` must be 1 for single-channel glyph uploads.
- Keep `crates/ojbs-render/src/font.rs` constants (`FONT_HEIGHT`, `ASCII_WIDTHS`,
  `SHADOW_OFFSET`) as the single metrics source. `ojbs-render`'s half-texel atlas inset is for
  bilinear cosmetic sampling, never for 1.8.9 nearest HUD sampling.

## Hot render sites

`research/77-minecraft-hot-render-sites.md` ranks the 1.8.9 render/tick methods by expected
win. Static instruction counts from `javap -c` (complexity, not a profile):

| Site | Method | Count |
|---|---|---|
| `bht` RenderChunk | `rebuildChunk(FFFLbhn;)V` | whole-section mesher, top target |
| `bgf` BlockModelRenderer | `renderModelAmbientOcclusionQuads` | 314 ins / 57 calls |
| `bgf` | `fillQuadBounds` | 415 ins / 64 branches / 46 calls |
| `bgf` | `renderModelStandardQuads` | 214 ins / 29 calls |
| `bff` RegionRenderCache | `getBlockState` / `getCombinedLight` | 22 ins / 24 ins |
| `bbj` ModelBiped | `setRotationAngles` | 604 ins |
| `bfn` ItemRenderer | first-person hand path | 145 + 204 + 122 ins |
| `bho` ChunkRenderDispatcher | `updateChunkNow` / `updateChunkLater` / `updateTransparencyLater` / `runChunkUploads` | 25 / 35 / 38 / 49 ins |
| `aug` AxisAlignedBB | `calculateX/Y/ZOffset` | 73 ins / 13 branches each |

## OptiFine

- 1.8.9 OptiFine ships as ~1,050 xdelta patches over vanilla classes (`bfk` included), so
  OptiFine-patched classes are the real runtime classes under Lunar.
- Fast Render disables shaders and blocks HUD Caching; if a hook goes dark with Fast
  Render on, find the OptiFine replacement method rather than the vanilla one.
- `net/optifine/*` classes are on the classpath at runtime; grep for `Config.isFastRender()`.
- Version on this machine: **HD U M6_pre2** (`OptiFine_1.8.9_HD_U_M6_pre2`, build
  `20211101-204933`). Shader surface: 97 archive entries under `net/optifine/shaders/`,
  four program stages (`GBUFFERS`, `SHADOW`, `DEFERRED`, `COMPOSITE`) plus `final`, and
  34 named programs. Inventory in `research/101-intel-1889-modding.md` section 2.2;
  our own shader/post findings in `research/72-lunar-shaders-post-re.md`.
- The 1.8.9 OptiFine line is frozen: M5 is the last final, M6_pre2 the newest preview and
  what Lunar ships. Shaders are merged into OptiFine on 1.8.9 - there is no separate
  ShadersMod. `-Dshaders.debug.save=true` dumps active shaders to `shaderpacks/debug`.
- Forge 1.8.9 ends at `11.15.1.2318`; the working toolchain is Gradle 2.7 + ForgeGradle 2.1
  on Java 8 (`research/101`).

## Crash signatures (1.8.9)

Top engines: OptiFine class replacement, Mixin injection mismatch, memory exhaustion
(`research/111`, 60 signatures + 22 detection assertions).

- `AbstractMethodError: ...ModelRotation.apply(...)` or `NoSuchMethodError: TextureMap.<init>` -
  OptiFine replaced a class another mod compiled against; match OptiFine to the Forge build.
- `NoClassDefFoundError: net/optifine/gui/GuiScreenOF` - wrong OptiFine build for the MC line.
- `1281`/`1282` are `GL_INVALID_VALUE`/`GL_INVALID_OPERATION`, **not** OOM. OOM is `1285`.
- Duplicate ASM/Mixin generations surface as `NoSuchMethodError` on an ASM class or
  `ClassNotFoundException: org.objectweb.asm.commons.ClassRemapper`.
- `jre-legacy` is 8u51: it has the `invokedynamic`/`newInvokeSpecial` bug (JDK-8051045) and an
  old CA store. Prefer a current Java 8 for development; the launcher downloads Mojang's.
- Read a crash report by `Description:` phase (`Initializing game`, `Ticking screen`,
  `Rendering entity in world`), then `-- Head --`, then the deepest `Caused by`.
- Lunar runs 1.8.9 on Java 17 (Zulu 17.0.21.1); our launcher pins Java 8 (`jre-legacy`).
  Test on both when a bug is Java-version shaped (`research/100`).

## Rules

- Read-only jars; extract copies to `%TEMP%`.
- Cite class + method for every claim, tag `[LOCAL]` or `[INFERRED]`.
- Never paste decompiled Minecraft source into the repo; signatures and field facts only.
- The 1.8.9 jar is signed. A harness class in the default package next to it throws
  `SecurityException: signer information does not match`; put harness classes in their own package.
- GetFieldID/GetMethodID on a subclass resolve inherited members; only fields declared on the
  class itself need that exact class.
- Verify a field's role by descriptor and call site, not by name: `wn.a` is ender chest, not FoodStats.
