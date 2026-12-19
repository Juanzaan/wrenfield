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

## Rules

- Read-only jars; extract copies to `%TEMP%`.
- Cite class + method for every claim, tag `[LOCAL]` or `[INFERRED]`.
- Never paste decompiled Minecraft source into the repo; signatures and field facts only.
