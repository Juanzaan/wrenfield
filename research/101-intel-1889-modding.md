# 101 - 1.8.9 modding and shader ecosystem intel (web-intel agent 3)

**Date:** 2026-12-18. **Scope:** the 1.8.9 modding/shader ecosystem around our stack, which already runs
`OptiFine_v1_8.jar` (HD U M6_pre2). **Writes:** this file only. No `crates/`, `java/` or existing
`research/*.md` was touched.

**Method.** Web search plus page reads, and archive listing/string extraction from the already-installed
OptiFine M6_pre2 library jar (read-only; nothing was executed). No file was downloaded into
`%TEMP%\swarm\intel3\` this pass because every artifact needed was either on the machine or readable as a
web page. Baseline docs read first to avoid duplicates: `32-optifine-runtime`, `72-lunar-shaders-post-re`,
`76-minecraft-1889-performance-mods`, `06-late-stage-intel`, `mcp/SOURCES.md`, `88`/`89`/`90`/`91`.

**Tags.** `[WEB]` = read from the URL/page this sweep. `[LOCAL]` = read from this machine (repo docs or
the OptiFine jar archive). `[INFERRED]` = deduction, not directly observed. `no-data` = searched,
nothing usable found.

---

## 0. Headline

1. **The 1.8.9 OptiFine line is frozen at the HD U M series.** `M5` is the last *final* build listed by
   shaderpacks.com (`U M5`, Forge `#1902`, shaders yes, dated 2021-01-24) `[WEB]`, while
   `M6_pre2` (build `20211101-204933`) is the newest preview and the exact build Lunar ships
   `[LOCAL 32/09]`. The in-game version checker in our own M6_pre2 run reported `M5` as newest `[LOCAL 32]`.
2. **On 1.8.9 there is no separate shader mod anymore.** Karyonix's ShadersMod was folded into OptiFine
   for 1.8.8/1.8.9; standalone ShadersMod stops at `v2.4.12` for 1.8 (2015-06-30), then 1.9/1.9.4/1.10
   releases, and is incompatible with OptiFine. OptiFine is the only 1.8.9 shader loader. `[WEB]`
3. **OptiFine's 1.8.9 shader pipeline is a finite, mapped surface**: 97 archive entries under
   `net/optifine/shaders/` in M6_pre2, four program stages (`GBUFFERS`, `SHADOW`, `DEFERRED`,
   `COMPOSITE`), plus `final`, and named program objects in render order (below). `[LOCAL]`
4. **Forge 1.8.9 ends at `11.15.1.2318` (2017-06-07)**, still the recommended build; the live 1.8.9 dev
   toolchain in practice is **Gradle 2.7 + ForgeGradle 2.1 on Java 8**, not ForgeGradle 1.2. `[WEB]`
5. **Shader packs are generally not version-specific**; the shader mod is. Several modern packs still
   ship explicit 1.8.9 builds: **BSL v10.0**, **Complementary Unbound r5.8.1** and **Reimagined r2.0**,
   **Chocapic13 High Performance / V6 Lite**. `[WEB]`
6. **Lunar's OptiFine is not stock.** Lunar ships the M6_pre2 installer bundle plus a 93,438-byte delta
   helper containing xdelta/jbsdiff patchers and per-version `.csrg` mapping files
   (`lunar/optifine_b3_<mc>.csrg`). `[LOCAL 32]`

---

## 1. OptiFine 1.8.9

### 1.1 Versions

| Version | Status | Evidence |
|---|---|---|
| HD U M5 | Last "Final" per shaderpacks.com; Forge `#1902`; shaders yes | `[WEB]` https://shaderpacks.com/optifine |
| HD U M6_pre1 | Preview; "fixed MacOS crash when using newer JDK versions (#4824)", "compatible with Forge #1902 (25.03.2021)" | `[WEB]` optifine.net changelog |
| HD U M6_pre2 | Newest build, `20211101-204933`, the one in our install and in Lunar | `[LOCAL 32]` |
| HD U M6 | Listed as "Stable" by one French reference table (April 2025) | `[WEB]` journaldufreenaute.fr - conflicts with M5-final above; unresolved |

The M6_pre2 changelog also carries the `M5` fixes (particles at crosshair, sign editing, horse random
entities) and older H-line shader work. A known M5/M6_pre2 bug: FPS cap resets every launch; the
community workaround edits `avh.class` bytes or the matching `avh.class.xdelta` inside the installer
(`0x4D44 04->03`, `0x5722 04->03`). `[WEB]` https://github.com/sp614x/optifine/issues/5625

### 1.2 What OptiFine changes on 1.8.9 (relevant to us)

From the changelog pages `[WEB]` and prior dossiers `[LOCAL]`:

- **Shaders** (H1 line onward): integrated ShadersMod pipeline. "Not compatible with classic
  Antialiasing, Anisotropic Filtering and Fast Render" `[WEB]` - matches our note that Fast Render
  disables shaders and HUD caching `[LOCAL 32/36]`.
- **Fast Render, Render Regions, Smart Animations, chunk loading modes, Fast Math** `[LOCAL 26/76/91]`.
- Shader feature history worth knowing: geometry shaders `.gsh` support (#1355), per-program alpha test
  and blend mode, variable composite resolution (#1103), `gaux1..gaux4` custom-texture uniforms,
  `/reloadShaders` and `/reloadChunks` commands, `#include` fixed on first line (L2). `[WEB]` changelog
- `-Dshaders.debug.save=true` saves active shaders to `shaderpacks/debug` (H2). `[WEB]`
- OptiFine options live in `optionsof.txt` (e.g. `fastRender`) `[LOCAL 32]`.

### 1.3 Lunar's OptiFine fork

- `OptiFine_v1_8.jar` = 2,584,186 B, SHA-256 (16) `D57B7FD7BD519BBE`, 2,683 entries: 2,100 `patch/`
  entries (1,050 `.xdelta` + 1,050 `.md5`), 408 `net/optifine/*`, transformer/installer classes,
  `launchwrapper-of-2.2.jar`, docs/assets. Manifest `Main-Class: optifine.InstallerFrame`,
  `TweakClass: optifine.OptiFineForgeTweaker`, `TweakOrder: -1000`. `[LOCAL 32]`
- `optifine-0.1.0-SNAPSHOT-all.jar` (93,438 B) is Lunar's delta helper, not a runner: contains
  `at/spardat/xma/xdelta/{JarDelta,JarPatcher}`, `com/nothome/delta/*`, `io/sigpipe/jbsdiff/*`, Lunar's
  own classes, and `lunar/optifine_b3_<version>.csrg` mapping files. `[LOCAL 32; archive listing this sweep]`
- Observed csrg format (from the 1.12.2 file in the jar; the 1.8.9 file exists per 32):
  `Config net/optifine/Config` and
  `net/optifine/gui/IOptionControl getOption ()Lbid$a; getOptionOF` ->
  `... ()Lnet/minecraft/client/settings/GameSettings$Options; getOptionOF` - i.e. OptiFine's MCP-named
  references mapped onto the obfuscated 1.8.9 class/member names. `[LOCAL]`
- Lunar's 1.8.9 runtime: Zulu Java **17.0.21.1**, LWJGL 2.9.4, Mixin **0.8.7**, loader `ichor`, modules
  `lunar` ("Lunar + OptiFine") and `forge` (`ichor+forge`). `[LOCAL 09]`

### 1.4 OptiFine alternatives and forks on 1.8.9

Detailed in `91` §1.1; short list: **Legacy OptiFabric** (`tildejustin/optifabric`, Modrinth
`legacy-optifabric`) to run OptiFine on Ornithe/Legacy Fabric `[WEB 91]`; **Argentum** (Ornithe 1.8.9,
ARR, Celeritas LGPL-3.0) `[WEB 91]`; **TotallyFine** (LGPL-3.0) `[WEB/LOCAL 76]`; **NotFine** is 1.7.10
only `[WEB]`. Lunar's patched OptiFine is a private fork, source `no-data`.

---

## 2. Shader ecosystem on 1.8.9

### 2.1 Lineage

`daxnitro` GLSL Shaders Mod -> `karyonix` **ShadersMod** (v2.4.12 for 1.8, 2015-06-30; v2.5.0 for 1.9;
v2.5.1 for 1.9.4; v2.5.2 for 1.10; last line 1.12, 2017) -> merged into **OptiFine** for 1.8.8/1.8.9.
From the ShadersMod thread: "For Minecraft 1.8.8 - 1.8.9: sp614x has merged ShadersMod's feature into
OptiFine." `[WEB]` https://www.minecraftforum.net/forums/mapping-and-modding/minecraft-mods/1286604-shaders-mod-updated-by-karyonix

The 1.8.9 install path is therefore: OptiFine -> Video Settings -> Shaders -> drop zip in
`shaderpacks/`. Shaderpacks are not version-specific; the loader is. `[WEB]`

### 2.2 OptiFine M6_pre2 shader pipeline inventory `[LOCAL]`

97 archive entries under `net/optifine/shaders/`. The ones that matter for a reimplementation:

| Area | Classes |
|---|---|
| Core | `Shaders`, `ShadersRender`, `ShadersTex`, `Program`, `Programs`, `ProgramStage`, `ProgramStack`, `ShadowUtils`, `SMath` |
| Vertex pipeline | `SVertexBuilder`, `SVertexFormat`, `SVertexAttrib` |
| Textures | `MultiTexID`, `CustomTexture`, `CustomTextureLocation`, `CustomTextureRaw`, `DefaultTexture`, `SimpleShaderTexture`, `HFNoiseTexture`, `FlipTextures` |
| Alias tables | `BlockAliases`, `EntityAliases`, `ItemAliases` |
| Pack parsing | `config/ShaderPackParser`, `ShaderParser`, `ShaderMacros`, `ShaderMacro`, `ShaderOption*` (8 variants), `Property*`, `RenderScale`, `ShaderProfile`, `ShaderLine`, `ScreenShaderOptions` |
| Uniforms | `uniform/ShaderUniforms`, `ShaderUniform1f/1i/2f/2i/3f/4f/4i/M4`, `ShaderExpressionResolver`, `ShaderParameterFloat/Bool/Indexed`, `CustomUniform(s)`, `Smoother`, `UniformType` |
| GUI | `gui/GuiShaders`, `GuiShaderOptions`, `GuiSlotShaders`, `GuiButton*ShaderOption`, `GuiSliderShaderOption` |

Program stages verified in `ProgramStage.class`: `SHADOW`, `GBUFFERS`, `DEFERRED`, `COMPOSITE` (plus the
`final` program). `Programs.class` builds them with `makeGbuffers`, `makeShadow`, `makeDeferred`,
`makeComposite`, `makeComposites`, `makeDeferreds`.

Named program fields in `Shaders.class`, in render order:

```
gbuffers: ProgramNone, ProgramBasic, ProgramTextured, ProgramTexturedLit, ProgramSkyBasic,
          ProgramSkyTextured, ProgramClouds, ProgramTerrain, ProgramTerrainSolid,
          ProgramTerrainCutoutMip, ProgramTerrainCutout, ProgramDamagedBlock, ProgramBlock,
          ProgramBeaconBeam, ProgramItem, ProgramEntities, ProgramEntitiesGlowing,
          ProgramArmorGlint, ProgramSpiderEyes, ProgramHand, ProgramWeather, ProgramWater,
          ProgramHandWater
shadow:   ProgramShadow, ProgramShadowSolid, ProgramShadowCutout
deferred: ProgramDeferredPre, ProgramDeferred (ProgramsDeferred)
composite:ProgramCompositePre, ProgramComposite (ProgramsComposite)
final:    ProgramFinal
meta:     ProgramCount, ProgramsAll
```

Render-phase entry points also in `Shaders.class`: `beginRender`, `beginRenderPass`, `beginSky`,
`beginUpdateChunks(1/2)`, `beginClouds`, `beginEntities`, `beginSpiderEyes`, `beginEntitiesGlowing`,
`beginLivingDamage`, `beginBlockEntities`, `beginLitParticles`, `beginParticles`, `beginWeather`,
`beginWater`, `beginHand`, `beginFPOverlay`, `beginLeash`, `endRender`.

`shaders.properties` keys read by `ShaderPackParser` (verified strings): `shadowMapResolution`,
`shadowMapFov`, `shadowDistance`, `shadowDistanceRenderMul`, `shadowIntervalSize`,
`generateShadowMipmap`, `shadowHardwareFiltering(0/1)`, `shadowtex0/1Mipmap`, `shadowcolor0/1Mipmap`,
`shadowtex0/1Nearest`, `shadowcolor0/1Nearest`, and the per-world override directory `/shaders/world`.
Uniforms set up by `Shaders`: `shadowLightPosition`, `worldTime`, `shadowAngle`, `shadowPassInterval`,
`shadowMapWidth/Height/FOV/HalfPlane/IsOrtho`, `shadowProjection(+Inverse)`,
`shadowModelView(+Inverse)`, `shadowtex0/1`, `shadowcolor0/1`, `worldDir`.

### 2.3 Pack format and 1.8.9 constraints

- A shaderpack is a zip (or folder) with `shaders/` containing `gbuffers_*.vsh/fsh`, `shadow*.vsh/fsh`,
  `deferred*.fsh`, `composite*.fsh`, `final.fsh`, optional `.gsh`, `shaders.properties`,
  `block.properties`, `item.properties`, `lang/`, `lib/` includes. Program names above are exactly the
  names the pack files must use. `[LOCAL jar + INFERRED from the program table]`
- **GLSL ceiling:** 1.8.9 runs a typical OpenGL 2.1 context, so `#version 120`, `texture2D`, no compute,
  no `layout(location=)`, no SSBOs. Our own post work already assumes this. `[LOCAL 72 §7.4]`
- Classic AA, AF and Fast Render must be off for shaders. `[WEB]` OptiFine changelog

### 2.4 Packs with explicit 1.8.9 builds `[WEB]`

| Pack | 1.8.9 evidence |
|---|---|
| BSL Shaders | v10.0 (2025-05-10), v10.0p1, v8.4.02.x listed for MC 1.8.9 - https://shaderpacks.com/bsl-shaders |
| Complementary Reimagined | r2.0 compatibility lists 1.8.9 - https://modrinth.com/shader/complementary-reimagined/version/r2.0 |
| Complementary Unbound | r5.8.1 FAQ: supports 1.8.9 through 1.21.10 - https://complementaryshaders.com/unbound |
| Complementary (index) | vr5.3-vr5.6 tagged MC 1.8.9 - https://shaderpacks.com/complementary-shaders |
| Chocapic13 High Performance | shaderLABS list: MC 1.8.9-1.20.1 - https://optifine.net/shaderPacks |
| Chocapic13 V6 Lite | page lists 1.8.9 - https://minecraftstorage.com/shaders/chocapic13-v6-lite |
| SEUS, Sildur's Vibrant, KUDA, Continuum | named in a 2016 1.8.9 OptiFine install video - https://www.youtube.com/watch?v=_qft8fZXq0s ; exact current versions that still run on 1.8.9: no-data |

Chocapic13's own install notes (CurseForge) say "shaders should work as long as Optifine is updated",
recommend Old Lighting OFF/DEFAULT and sky ON - useful defaults for a 1.8.9 smoke test. `[WEB]`

---

## 3. Forge 1.8.9

| Fact | Value | Evidence |
|---|---|---|
| Latest build | `11.15.1.2318`, 2017-06-07; Recommended = same | `[WEB]` https://files.minecraftforge.net/net/minecraftforge/forge/index_1.8.9.html |
| Version family | `11.15.1.x` from 2016-01 to 2017-06 (2318 last) | `[WEB]` same page |
| Official Java | Java 8 | `[WEB]` install guides |
| Forge on modern Java | `lol.trq.lazarus` boots Forge 1.8.9 on Java 17/21/25 (LWJGL2 or LWJGL3) | `[WEB]` https://github.com/trq-lol/lol.trq.lazarus |
| OptiFine compat | OptiFine M6_pre1+ "compatible with Forge #1902" | `[WEB]` optifine.net changelog |
| Dev toolchain seen live | Gradle 2.7 wrapper + "legacy ForgeGradle 2.1" on a 1.8.9 mod | `[WEB]` https://github.com/skeptikql-arch/BridgeEssentials |
| Mixin on 1.8.9 | Mixin 0.8.7 in Lunar's runtime | `[LOCAL 09]` |
| Lunar Forge module | `forge` module, loader `ichor+forge`, "Lunar + Forge, OptiFine + ReplayMod" | `[LOCAL 09]` |

ForgeGradle **1.2** is the older toolchain line the mission named; no 1.8.9 project in this sweep used it,
and the one live example used 2.1. `[INFERRED: 1.2 is the 1.7.10/early-1.8 era setup; 2.x is what 1.8.9
MDKs settled on]`. The 1.8.9 MDK zip from the Forge download page (`forge-1.8.9-11.15.1.2318-mdk.zip`)
`[INFERRED from the download page structure]` pairs with the Java 8 JDK.

---

## 4. MCP and mappings

Already covered in `06-late-stage-intel.md` §2 and `research/mcp/SOURCES.md`; consolidated here:

| Item | Facts | Evidence |
|---|---|---|
| MCP `stable_22` for 1.8.9 | `fields.csv`, `methods.csv`, `params.csv`; 6,585 fields / 6,730 methods / 9,060 params | `[LOCAL 06]` |
| `joined.srg` 1.8.9 | 27,891 lines; obfuscated -> SRG; cached at `%USERPROFILE%\.gradle\caches\minecraft\de\oceanlabs\mcp\mcp\1.8.9\joined.srg` | `[LOCAL mcp/SOURCES]` |
| MCP snapshot `20160301-1.8.9` | Strict subset of stable_22 (0 renames, 6 fewer methods) - skip | `[WEB 06]` |
| MCPBot status | No new 1.8.9 mappings; stable_22 is the terminal set | `[INFERRED]` |
| Feather `1.8.9+build.2` `mergedv2` | CC0; 2,874 classes / 8,917 fields / 9,987 methods / 13,472 params | `[WEB 06]` |
| Ornithe `mergedv2` | Same mapping family used by Legacy Fabric/Ornithe tooling | `[WEB 89]` |
| Lunar mappings | `lunar-platform-mappings-v1_8.jar` 17,748,244 B; `.kin` format; Lorenz/Atlas parse them | `[LOCAL 09/54]` |

Net: no new mappings work for 1.8.9. Keep `stable_22` + `joined.srg` for SRG anchors and add Feather for
readable names (already recommended in `06`).

---

## 5. Forge mods worth knowing (crosswalk, not a re-sweep)

Technique detail lives in `76`/`91`; this table is "what it changes and why it matters".

| Mod | What it changes | Notes |
|---|---|---|
| Patcher / PolyPatcher | HUD FBO cache, font display lists, entity culling, VisGraph cap, batch models, Compact LUT | OptiFine-math replacement; PolyPatcher is CC BY-NC-SA `[LOCAL 76/WEB 91]` |
| FoamFix | BlockState bit-packing, model dedup, BlockPos patch | Memory; `[LOCAL 76]` |
| Phosphor Legacy (Forge) | Lighting engine rewrite | `[LOCAL 76]` |
| EntityCulling | Async voxel occlusion for entities/block entities | `[LOCAL 76]` |
| BetterFPS | Trig LUTs, beacon/hopper throttles, TNT cap | Mixed community reports `[LOCAL 76]` |
| FastCraft | Broad chunk/light/gen optimisation | Closed; deobf on Codeberg `[LOCAL 76]` |
| Old Animations / Orange's 1.7 Animations v6.7 | 1.7-style item/swing animations | Requires OptiFine H7+ for shaders compat `[WEB]` https://hypixel.net/threads/oranges-1-7-animations-mod-v6-7-1-8-9-forge.630311 |
| ReplayMod 2.6.24 | Replay recording/playback | Shipped by Lunar on 1.8.9 `[LOCAL 09]`; mixin source map in `88` §4 |
| 5zig, ChromaHUD, AutoGG, Levelhead, Keystrokes, MouseDelayFix, RawInput | HUD/QoL/input | Well-known 1.8.9 mods; exact versions no-data this sweep `[INFERRED]` |
| OneClient bundle mods (102 entries) | HUD/Performance/QoL/Utility | Authoritative list `[LOCAL 54]` |

---

## 6. Modpacks and bundles

| Pack | What it is | Evidence |
|---|---|---|
| Max FPS (`maxfps1.8.9`) | Modrinth 1.8.9 performance pack, 19 FPS mods, GPL-3.0-or-later | `[WEB 91]` |
| Rapid Optimization (`rapid_optimization`) | Cross-version Chinese optimisation pack, MIT | `[WEB 91]` |
| OneClient bundles | HUD / Performance / QoL / Utility mod sets, the closest thing to a maintained 1.8.9 "modpack" | `[LOCAL 54]` |
| Lunar stock profiles | Arena PvP (36 top-level module IDs), Hypixel Skyblock, UHC `mods.json` | `[LOCAL 54]` |
| Forge PvP packs (general) | no catalogue verified this sweep | no-data |

---

## 7. Modding tools

| Tool | Version/state | Use |
|---|---|---|
| Forge 1.8.9 MDK | `11.15.1.2318` line `[INFERRED]` | Minimal Forge mod skeleton |
| Gradle wrapper | `2.7` in a live 1.8.9 project `[WEB]` | Pairs with ForgeGradle 2.1 |
| ForgeGradle | `2.1` (legacy) `[WEB]`; `1.2` named by the mission but not seen on 1.8.9 `[INFERRED]` | Deobf/dev workspace |
| MCP 1.8.9 workspace | `Bzdhyp/MCP-1.8.9`: vanilla 1.8.9 + OptiFine M6_pre2 with most OF reflection removed, "Use JDK17" `[WEB]` https://github.com/Bzdhyp/MCP-1.8.9 | Ready-made OptiFine dev workspace |
| Mixin | `0.8.7` in Lunar `[LOCAL 09]` | Hook parity with Lunar |
| Vineflower | Used in our own OptiFine/Lunar RE `[LOCAL 32/72]` | Decompile |
| Lorenz / Atlas / Mercury | Lunar mapping tooling, MIT/MPL `[LOCAL 54]` | `.kin` mapping read/transform |
| OptiFine installer driver | `optifine.Installer.doInstall(File)` (32) | Rebuild OptiFine outside Lunar |
| `JarPatcher`/`JarDelta` | xdelta/jbsdiff helpers `[LOCAL 32]` | Reproduce Lunar's OptiFine patch application |
| Ornithe / Legacy Fabric toolchain | Feather mappings, Legacy LWJGL3 `[WEB 06/89/91]` | Java 25/ZGC test lane |
| Lazarus runtime | Forge 1.8.9 on Java 17-25 `[WEB]` | If Forge lane matters |

---

## 8. What matters for our stack (we already run OptiFine M6_pre2)

- **Our OptiFine is stock; Lunar's is patched.** Lunar applies xdelta patches and a `.csrg` remap at
  launch. Any hook that touches a patched class (`bfk`/EntityRenderer is in the patch set) sees Lunar's
  shape, not ours. Test against both. `[LOCAL 32]`
- **The shader pipeline is already fully enumerated above**, so if we ever implement shaderpack loading
  or compare our post chain to OptiFine's, we start from the real program list, not a guess. Our current
  post system mirrors Lunar's post effects (`72`), not OptiFine's pack pipeline.
- **Fast Render off** when testing shaders or HUD caching. `[LOCAL 32]`
- **Shaderpacks are not a dependency to adopt** - they are a test corpus. BSL/Complementary/Chocapic13
  all ship 1.8.9 builds, which gives us a realistic regression set if we ever load packs.
- **Forge compatibility is a separate lane.** Lunar proving `ichor+forge` works on 1.8.9 means it is
  possible; it does not mean we need it.
- **Mappings are settled**: `stable_22` + `joined.srg` are terminal; Feather is the readable CC0 add-on.

---

## 9. Ranked top-10: what to take next

1. **OptiFine M6_pre2 shader surface as our parity checklist** - the program list, stages and
   `shaders.properties` keys in §2.2. Already extracted from the local jar; turn it into an ordered
   checklist for any post/shader work.
2. **A 1.8.9 shaderpack smoke-test corpus** - BSL v10.0, Complementary Unbound r5.8.1, Reimagined r2.0,
   Chocapic13 V6 Lite/HP. Cheap to assemble, tells us immediately whether a pack loader or our post chain
   is wrong.
3. **Lunar OptiFine delta map** - extract `lunar/optifine_b3_1.8.9.csrg` from the 93 KB helper and diff
   its class set against stock M6_pre2. This is the exact list of classes Lunar remaps; it directly
   informs hook stability.
4. **OptiFine shader feature history (H1-H7) as a compatibility matrix** - geometry shaders, gaux
   textures, per-program blend/alpha, variable composite resolution. Packs rely on specific ones.
5. **Forge 1.8.9 toolchain only if a Forge lane appears** - MDK 2318, Gradle 2.7, ForgeGradle 2.1, Java 8;
   Lazarus for modern Java.
6. **`Bzdhyp/MCP-1.8.9` workspace** - OptiFine M6_pre2 already merged into an MCP tree, JDK17; fastest
   way to build experiments against OptiFine internals.
7. **Feather `1.8.9+build.2` mappings (CC0)** - readable names with 13,472 params; pairs with `stable_22`.
8. **`LunarClient/ReplayModMixins` v1_8** - 46 MIT files, the official Lunar 1.8 injection map for replay
   camera, fullbright and GUI (already ranked in `88`).
9. **Legacy OptiFabric + Ornithe 1.8.9** - the Java 25/ZGC test lane for OptiFine behavior without the
   Java 8 runtime.
10. **Old Animations / ReplayMod / 5zig-style QoL crosswalk** - only for module parity, not core work;
    most technique detail already lives in `54`/`76`/`89`.

---

## 10. no-data and unresolved

- Lunar's OptiFine fork source, its full patched-class list, and the contents of the 1.8.9 `.csrg` beyond
  the format observed on the 1.12.2 file: no-data (private).
- Whether a non-preview OptiFine `M6` (vs `M6_pre2`) exists: conflicting pages (`M5` Final vs `M6`
  Stable); unresolved.
- Exact newest 1.8.9-compatible versions of SEUS, Sildur's Vibrant, KUDA and Continuum: no-data.
- A general 1.8.9 Forge modpack catalogue beyond Max FPS / Rapid Optimization: no-data.
- Any controlled 1.8.9 shader FPS benchmark: no-data (same conclusion as `91`).
- ForgeGradle 1.2 on 1.8.9 MDKs: not observed; 2.1 was observed.

---

## 11. Sources

**Web `[WEB]`**
- https://optifine.net/changelog (1.8.9 H-line through M6_pre2 entries)
- https://optifine.net/shaderPacks (shaderLABS pack list)
- https://shaderpacks.com/optifine and https://shaderpacks.com/bsl-shaders and https://shaderpacks.com/complementary-shaders
- https://files.minecraftforge.net/net/minecraftforge/forge/index_1.8.9.html
- https://modrinth.com/shader/complementary-reimagined/version/r2.0
- https://complementaryshaders.com/unbound
- https://minecraftstorage.com/shaders/chocapic13-v6-lite
- https://www.curseforge.com/minecraft/shaders/chocapic13-shaders
- https://www.minecraftforum.net/forums/mapping-and-modding/minecraft-mods/1286604-shaders-mod-updated-by-karyonix
- https://www.minecraftforum.net/forums/minecraft-java-edition/discussion/2578806-shaders-for-1-8-9-os-x
- https://github.com/sp614x/optifine/issues/5625 and https://github.com/sp614x/optifine/issues/4481
- https://github.com/Bzdhyp/MCP-1.8.9
- https://github.com/trq-lol/lol.trq.lazarus
- https://github.com/skeptikql-arch/BridgeEssentials
- https://hypixel.net/threads/oranges-1-7-animations-mod-v6-7-1-8-9-forge.630311
- https://www.youtube.com/watch?v=_qft8fZXq0s (2016 1.8.9 shader install)

**Local `[LOCAL]`**
- `research/32-optifine-runtime.md`, `research/72-lunar-shaders-post-re.md`,
  `research/76-minecraft-1889-performance-mods.md`, `research/06-late-stage-intel.md`,
  `research/09-intel-sweep.md`, `research/91-intel-performance.md`, `research/mcp/SOURCES.md`
- `%TEMP%\optifine-build\mc\libraries\optifine\OptiFine\1.8.9_HD_U_M6_pre2\OptiFine-1.8.9_HD_U_M6_pre2.jar`
  (archive entry listing and class strings; nothing executed)

Bench notes: the shader pipeline inventory is the reusable part - 97 entries, four stages, 34 named
programs in render order. The OptiFine/Forge version lines are settled: M6_pre2 and 11.15.1.2318.
