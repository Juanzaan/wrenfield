# auto-intel 2026-12-19 20:18 - 1.8.9 performance mods and native/low-latency techniques

**Scope:** one focused intel pass over the live 1.8.9 performance ecosystem and the native/low-latency
techniques around it: Modrinth project state, the Ornithe renderer stack (Polydium, Argentum, Sarcio),
PolyPatcher's technique list, OptiFine's 1.8.9 line, LWJGL3/raw-input/reflex/upscaling.
**Method:** Modrinth API v2 (`/search`, `/project/{slug}`, `/project/{slug}/version`) with a
`versions:1.8.9` facet, `raw.githubusercontent.com` READMEs, `optifine.net/downloads` and
`ornithemc.net`. No jar, installer, game binary or release asset was downloaded, and nothing
downloaded was executed.
**Scratch:** `%TEMP%\swarm\auto` - no files needed this pass; API JSON was parsed in memory.
**Writes:** this file only. `crates/`, `java/`, `assets/` and existing `research/*.md` untouched.
**Stop check:** `docs/SWARM-STOP` does not exist `[LOCAL]` (checked 2026-12-19 20:1x).

Tags: **[WEB]** = verified this pass from the URL/API named. **[LOCAL]** = verified in this repo or on
this machine. **[INFERRED]** = deduction from the two.

---

## 0. TL;DR

1. **The 1.8.9 scene is now Ornithe-first.** **Polydium** has **1,131,994** downloads, latest 1.8.9
   build `v1.4.46` (2026-12-17), and it **requires Argentum** as a dependency `[WEB]`.
2. **Argentum** (Celeritas-based, ARR) is at `1.3.1` (2026-12-16) with **9** 1.8.9 versions and
   **66,580** downloads; **Sarcio** (memory fixes, LGPL-3.0-or-later) is at `1.2.1` (2026-12-10),
   **44,183** downloads `[WEB]`.
3. **PolyPatcher is still the densest Forge reference:** **1,265,268** downloads, 1.8.9 build
   `1.10.4` (2026-08-27), **8** 1.8.9 versions, 45 stars / 18 forks / 1,615 commits, CC BY-NC-SA 4.0
   `[WEB]`.
4. **EntityCulling's 1.8.9 build is frozen** at `1.5.0-forge-1.8.9` (2022-05-25) - the only 1.8.9
   version, despite **201,315,154** total downloads `[WEB]`.
5. **OptiFine's 1.8.9 line is finished:** `HD U M5` is the last stable (2021-01-24, Forge #1902);
   `M6 pre1` (2021-03-26) and `M6 pre2` (2021-11-01) were never promoted `[WEB]`.
6. **Low latency is a separate mod stack now:** **Pylon** (SDL3 windowing, `pylon.rawInput=true`
   default), **Reflex AntiLag** (`1.2.1+forge-1.8.9`, 2026-12-19), **MMCSS** priority boost and
   **legacy-lwjgl3** `[WEB]`.
7. **Purescale** is a category our register does not have: FSR1 / XSSS / XAIS upscaling plus frame
   generation, **73,006** downloads, `1.4.0` (2026-12-19), **5** Forge 1.8.9 versions `[WEB]`.
8. Polydium's **40% average-FPS** claim is vendor-stated; its changelog shows the wins are
   **caching/batching** (partial-region HUD cache with self-disable, particle batching, item baking),
   not native code `[WEB]`+`[INFERRED]`.

---

## 1. Coverage check - why this topic

`research/*.md` already holds 100+ dossiers `[LOCAL]`. The five recent `auto-intel-*.md` files cover
five of the eight candidate areas: `lunar-mappings-ecosystem` (1), `oss-189-clients` (2),
`apollo-protocol-schemas` (6), `launcher-internals` (7), `renderer-hotpaths` (8) `[LOCAL]`.

That leaves three: **HUD/menu design patterns**, **1.8.9 performance mods/native techniques** and
**cosmetics/emotes/waypoints/chat data**. HUD/menu and cosmetics were refreshed by hand dossiers in
the last day (`119` 18:04, `121` 18:12, `125` 19:57, `114` 00:16) and their best sources are Lunar's
own jar, already harvested `[LOCAL]`. **Performance/native** has no auto-intel pass at all, its
external sources changed this week (versions dated 2026-12-10..19 below), and it maps directly to
open P1 work: `84` §3 #8 (performance transformers) and the eight low-latency launcher properties with
no game-side consumer (`84` L70). Picked performance/native.

---

## 2. Exact sources

| # | Source | What it gave | Tag |
|---|---|---|---|
| 1 | `https://api.modrinth.com/v2/search?facets=[["versions:1.8.9"],["project_type:mod"]]` | project discovery for 1.8.9 | [WEB] |
| 2 | `https://api.modrinth.com/v2/project/{polydium,argentum,argentum-extras,sarcio,lomka,purescale,patcher,entityculling,foamfix,asynclogger,veloxcaelo,pylon,reflex-antilag,ksyxis,axolotlclient,renderlib-1.8.9-port,microoptimizations,smooth-skies,windows-priority-boost,moehreag-legacy-lwjgl3,ai-improvements}` | downloads, licenses, source URLs, followers | [WEB] |
| 3 | `https://api.modrinth.com/v2/project/{slug}/version?game_versions=["1.8.9"]` | latest 1.8.9 version, date, loader, version count | [WEB] |
| 4 | `https://raw.githubusercontent.com/Polyfrost/Polydium/main/README.md` | Polydium feature list, Vulkan scoping | [WEB] |
| 5 | `https://raw.githubusercontent.com/Polyfrost/PolyPatcher/main/README.md` | PolyPatcher performance feature inventory | [WEB] |
| 6 | `https://raw.githubusercontent.com/QuicksilverMC/argentum/main/README.md` | Argentum feature list, license | [WEB] |
| 7 | `https://raw.githubusercontent.com/notdevcody/pylon/main/README.md` | Pylon SDL3/LWJGL3, property defaults | [WEB] |
| 8 | `https://raw.githubusercontent.com/Tythee/Minecraft-Reflex/main/README.md` | Reflex CPU/GPU pacing design | [WEB] |
| 9 | `https://raw.githubusercontent.com/moehreag/legacy-lwjgl3/main/README.md` | LWJGL3 on 1.8.9, Java 17 example, +20 fps claim | [WEB] |
| 10 | `https://optifine.net/downloads` | OptiFine 1.8.9 version line and dates | [WEB] |
| 11 | `https://ornithemc.net/` + `https://ornithemc.net/download` | Ornithe supports Fabric/Quilt through 1.14.4 | [WEB] |
| 12 | `research/46`, `76`, `91`, `100`, `101`, `81`, `82`, `84`, `85`, `86` | parity and gap baselines | [LOCAL] |

Negative finding: `api.github.com` returned **403** for every repo this pass (shared-IP rate limit), so
GitHub star/fork counts are HTML-only where cited and otherwise omitted `[WEB]`.

---

## 3. Verified inventory

### 3.1 1.8.9 performance projects on Modrinth (2026-12-19)

Downloads are project totals across all versions, not 1.8.9-only `[WEB]`. "1.8.9 versions" counts
versions whose `game_versions` includes 1.8.9.

| Project | Downloads | Latest 1.8.9 | Date | Loader | License | Source |
|---|---:|---|---|---|---|---|
| Polydium (VulkanMod+) | 1,131,994 | v1.4.46 | 2026-12-17 | ornithe | Polyform Shield | Polyfrost/Polydium |
| Argentum | 66,580 | 1.3.1 | 2026-12-16 | ornithe | ARR | QuicksilverMC/argentum |
| Argentum Extras | 63,175 | 1.3.1 | 2026-12-16 | ornithe | ARR | argentum/extras |
| Sarcio | 44,183 | 1.2.1 | 2026-12-10 | ornithe | LGPL-3.0-or-later | QuicksilverMC/TimelessFix |
| Lomka | 46,796 | mc1.8.9-1.0.0-forge | 2026-12-14 | forge | LGPL-3.0-only | Starlevka/Lomka |
| Purescale | 73,006 | 1.4.0 | 2026-12-19 | forge | Apache-2.0 | none published |
| PolyPatcher | 1,265,268 | 1.10.4 | 2026-08-27 | forge | CC BY-NC-SA 4.0 | Polyfrost/PolyPatcher |
| Entity Culling | 201,315,154 | 1.5.0-forge-1.8.9 | 2022-05-25 | forge | tr7zw Protective | tr7zw/EntityCulling |
| FoamFix | 1,419,695 | 0.6.3a | 2023-11-10 | forge | custom (GPL-3.0+CE per 76) | asiekierka/FoamFix |
| AI Improvements | 15,146,343 | 0.0.1b20160401184840 | 2024-06-06 | forge | ARR | BuiltBrokenModding |
| Async Logger | 3,305,497 | 2.2.3+1.8.9-ornithe | 2026-10-14 | ornithe | LGPL-3.0-only | decce6/AsyncLogger |
| Velox Caelo | 615,279 | 1.1.0 | 2024-07-01 | forge | ARR | nea89o/veloxcaelo |
| Windows Priority Boost | 396,301 | 1.0.0 | 2026-08-04 | ornithe/legacy-fabric/quilt | MIT | girlbossdev/MinecraftMMCSS |
| Pylon (Raw Input) | 89,656 | 0.3.3 | 2026-12-12 | forge/fabric/ornithe/java-agent | LGPL-3.0-only | notdevcody/pylon |
| legacy-lwjgl3 | 27,350 | 1.4.11-1 | 2026-11-12 | ornithe | LGPL-2.1-only | moehreag/legacy-lwjgl3 |
| Reflex AntiLag | 754,285 | 1.2.1+forge-1.8.9 | 2026-12-19 | forge | ARR | Tythee/Minecraft-Reflex |
| Ksyxis | 9,758,074 | 1.4.6 | 2026-10-08 | fabric/forge/ornithe/quilt | MIT | VidTu/Ksyxis |
| AxolotlClient | 718,924 | 3.2.3+1.8.9 | 2026-12-19 | ornithe | LGPL-3.0-or-later | codeberg.org/AxolotlClient |
| RenderLib 1.8.9 port | 34,384 | 1.8.9-1.4.5.5 | 2026-01-16 | forge | ARR | my-life-is-bad/RenderLib-1.8.9-port |
| MicroOptimizations | 115,331 | 1.0.0 | 2024-08-08 | forge | LGPL-2.1-only | codeberg.org/MicrocontrollersDev |
| Smooth Skies | 2,691,940 | 2.12.2 | 2026-10-03 | ornithe | LGPL-3.0-only | codeberg.org/MicrocontrollersDev |

Version counts on 1.8.9: Polydium 3, Argentum 9, Sarcio 5, Lomka 4, Purescale 5, PolyPatcher 8,
EntityCulling 1, FoamFix 2, Pylon 11, legacy-lwjgl3 35, Reflex 6, AxolotlClient 38 `[WEB]`.

### 3.2 The Ornithe 1.8.9 renderer stack

**Polydium** `[WEB]` (Polyfrost, Polyform Shield, Modrinth slug `polydium`):
- Required dependency is **Argentum** (`project_id QRMV06RW`) `[WEB]`.
- `v1.4.46` changelog: "HUD cache now only redraws the parts of the screen that have HUD on them,
  and turns itself off when it measures slower than drawing the HUD normally"; glass HUD elements
  show the HUD under them while F3 is open; Argentum direct rendering on by default except macOS;
  faster sidebar scoreboard; fewer allocations ticking/rendering entities and HUD; unknown keys in
  `polydium.json` preserved `[WEB]`.
- README features: batched particle rendering, particle section culling using Sodium's culled
  sections, GUI item baking, cached block-entity lighting, entity cull boxes and shadow lookups,
  shader/pipeline/resource-pack caching, F3 screen caching on a refresh interval `[WEB]`.
- **Correction to a reading of `91`:** the README's Vulkan section is explicitly scoped to
  `1.21.11-26.1.2`; the `(VulkanMod+)` title is a Modrinth search artifact ("blame Modrinth search"),
  so on 1.8.9 Polydium is a general Ornithe optimization mod, **not** a Vulkan renderer `[WEB]`.
  `91`'s "WIP VulkanMod + LWJGL3 1.8.9 renderer" line should be read that way `[INFERRED]`.
- Vendor claim: "**improves average FPS by 40%**" alongside the OneClient modpack `[WEB]` - no
  hardware, settings or test method published `[WEB]`.

**Argentum** `[WEB]` (QuicksilverMC, ARR; Celeritas jar stays LGPL-3.0):
- Celeritas-based terrain meshing; instancing for players/mobs/animals including attachments;
  optimized nametags; block-entity instancing and baking; faster enchantment glint; item baking in
  GUIs; faster font rendering; optimized cloud/rain/snow; HUD element optimizations; entity and
  particle occlusion culling; Celeritas video-settings menu `[WEB]`.
- Vendor claim: "Users have reported **2-5x** the framerates compared to vanilla or OptiFine" `[WEB]`.
- `cera` subproject reimplements MCPatcher/OptiFine resource-pack extensions; SwanSong is OSL-3.0 `[WEB]`.

**Sarcio** `[WEB]` (QuicksilverMC/TimelessFix, LGPL-3.0-or-later): memory-leak fixes, lower memory for
worlds/chunks/textures/networking, fewer per-frame allocations ("fewer lag spikes from garbage
collection"), rendering/entity/sound/GUI bugfixes, faster server-list ping; config `sarcio.json`,
also surfaced in Argentum's video settings `[WEB]`.

**Lomka** `[WEB]` (LGPL-3.0-only): small optimizations, fewer redundant allocations, faster resource
loading and world generation; its own page states the code was created with AI assistance `[WEB]`.

**legacy-lwjgl3** `[WEB]` (LGPL-2.1-only): runs LWJGL3 on legacy-fabric versions, "current only tested
1.8.9"; README example uses `temurin-17` and claims "a bump of about 20 fps" on one machine with
LWJGL 3.3.1 `[WEB]` - single rig, no method.

### 3.3 Native / low-latency techniques

| Technique | Implementation | Verified detail | Tag |
|---|---|---|---|
| Raw mouse input | Pylon `notdevcody/pylon` | SDL3 windowing; `pylon.rawInput=true` default, `pylon.fullscreen=borderless` default, `pylon.highDpi=false`, `pylon.ime=true`; fixes high-polling-rate mouse lag and stuck keys | [WEB] |
| LWJGL3 windowing | legacy-lwjgl3, Pylon | replaces LWJGL2; Wayland fixes; proper clipboard, IME, resize | [WEB] |
| CPU/GPU frame pacing | Reflex AntiLag `Tythee/Minecraft-Reflex` | estimates CPU and GPU time and auto-caps frames; "reduce waiting time" in ns, negative values add wait; works on any GPU; author flags a timestamp-placement imperfection | [WEB] |
| Windows MMCSS | Windows Priority Boost `girlbossdev/MinecraftMMCSS` | registers Minecraft as a game so the Windows Multimedia Class Scheduler boosts it | [WEB] |
| Upscaling + frame generation | Purescale | renders low-res, reconstructs to screen res; HUD/menus stay native; upscalers FSR1, XSSS, XAIS; DLSS/neural rendering mentioned in the 1.3.5 changelog; no source published | [WEB] |
| Modern Java | Ornithe + legacy-lwjgl3 | Java 17 shown in the README; `91` recorded Java 25 as possible on Ornithe | [WEB] / [LOCAL: 91] |
| GC flags | `research/100` | G1GC/ZGC flag detail already documented locally | [LOCAL] |

### 3.4 OptiFine 1.8.9 line

From `optifine.net/downloads` `[WEB]`: `Minecraft 1.8.9` lists preview `HD U M6 pre2` (01.11.2021),
preview `HD U M6 pre1` (26.03.2021) and stable `HD U M5` (24.01.2021), all Forge #1902. Nothing newer
as of this page read.

### 3.5 PolyPatcher technique inventory (README-verified)

Performance features named in the README `[WEB]`: Entity Culling (default on) with an interval in ms
and "smart" disable under OptiFine shaders; entity and player back-face culling; per-category render
distance (tile entity, hostile, passive, player, global); Batch Model Rendering (single draw call,
default); Optimized Font Renderer (default) and Cache Font Data (default); Limit Chunk Updates +
Chunk Update Limit; Low Animation Tick (1000 -> 500 per second, default); Unfocused FPS + amount;
HUD Caching + cached-frame count; Compact LUT / Fast Math (explicitly replaces BetterFPS and
OptiFine fast math); Optimized World Swapping; Downscale Pack Images.

Changelog extras `[WEB]`: special tile entities rendered once per frame instead of twice, quicker
tile-entity unload, fewer `EnumFacing` allocations, FastUtil in Forge internals, skipped first model
bake, asynchronous FML loading, Forge entrypoint caching, texture-manager and enchantment memory-leak
fixes.

---

## 4. Delta vs our corpus

What `76` and `91` already had `[LOCAL]`: the 35-artifact survey, 22 cloned repos, the technique
ranking, the Sodium-class Ornithe stack (Argentum/Sulfide/Radium/Carbon/Nothirium), the vendor
benchmark table and the Java-runtime split.

New this pass `[WEB]`:
- Exact current versions and adoption counts for 21 projects (table 3.1), including the Ornithe
  stack being actively released this week.
- Polydium `1.4.46`'s **adaptive, partial-region HUD cache** design and its dependency on Argentum.
- The **Vulkan scoping correction**: Vulkan is modern-only; 1.8.9 Polydium is not a Vulkan path.
- **Pylon's** property defaults (raw input on, borderless default) and **Purescale's** named
  upscalers - neither is in `76`/`91`.
- EntityCulling's 1.8.9 build is a 2022 one-off; OptiFine's 1.8.9 line is over.

Nothing in this pass changes our schema, mappings or parity counts `[LOCAL]`.

---

## 5. Cross-check with gap register 46 and parity matrices 81,82,84,85,86

| Finding | Our row | Our status | What changes |
|---|---|---|---|
| HUD partial-region cache + self-disable | `46` performance "HUD caching" (L231) | none `[LOCAL]` | Public reference design now exists; still breakpoint-only |
| HUD inner caches (font display-list, measure) | `84` §3 #4 (L178), P0 | FBO only; per-character substring, width re-measure, 12 `glGet*` `[LOCAL]` | Two independent wins confirmed by PolyPatcher/Argentum |
| Entity culling / distance | `46` "Entity distance culling" (L232) | none `[LOCAL]` | PolyPatcher ships it by default; EntityCulling 1.8.9 frozen |
| Dynamic/unfocused FPS | `46` "Dynamic FPS" (L240) | none, effort S `[LOCAL]` | PolyPatcher already ships the exact feature |
| Per-mesh VBO / VAO pool / chunk update limit | `46` L234-236, L238 | none `[LOCAL]` | Celeritas-meshed Argentum is the reference |
| Native kernel integration | `84` §1 (L59), P2 #12 | bench-only; mesh 1.25x, light 0.72x `[LOCAL]` | Polydium's 40% is Java-side caching, not native - consistent with keeping light in Java |
| Raw input | `84` (L70) launcher property `rawInput`, no consumer | design only `[LOCAL]` | Pylon proves default-on raw input on 1.8.9 |
| Frame pacing | `84` (L70) `prerenderedFrames` | no consumer `[LOCAL]` | Reflex is a working 1.8.9 implementation |
| Timer resolution | `84` (L70) `timerResolution` | no consumer `[LOCAL]` | MMCSS is the Windows-native route |
| Fullscreen / vsync | `84` (L70) `exclusiveFullscreen`, `vsync` | no consumer `[LOCAL]` | Pylon exposes borderless/exclusive/overhang |
| GC preset | `84` (L70) `gcPreset` | no consumer `[LOCAL]` | Ornithe runs on modern Java; `100` has the flags |
| Upscaling / frame generation | not in `46` or `84` | absent | **New category**; Purescale is the 1.8.9 proof |
| FPS HUD element | `82` L151 PARTIAL; `81` L87 (16 options, PARTIAL); `86` L117 PARTIAL | text only, no `showFPSText`/`reverseOrder`, no format tokens `[LOCAL]` | HUD cache must invalidate around it; format tokens still open |
| Performance transformer ranking | `86` rank 41 `performance.transformers` L; `84` §3 #8 P1 | open `[LOCAL]` | Ordering ("HUD caches first, then entity distance culling") still holds |

`46` still lists 11 performance rows (10 `none`, 1 `partial` OptiFine agent compatibility) `[LOCAL]`;
this pass changes the *reference material*, not the row count.

---

## 6. What to steal / implement next

1. **HUD cache v2** (Polydium 1.4.46 + PolyPatcher HUD Caching): cache only HUD-occupied regions,
   keep a rolling measurement and **auto-disable** when the cache is slower, skip caching transparent
   "glass" elements that must show the world, and cache the FPS counter text so it invalidates on
   value change. This stays breakpoint-only - the one performance win reachable without a transformer
   (`46` L231, `84` #4).
2. **Font cache** (PolyPatcher "Optimized Font Renderer" + "Cache Font Data"; Argentum "faster font
   rendering"): per-string display lists plus a width/measure cache keyed by (text, scale). Directly
   attacks `84` #4's "per-character substring, width re-measure" finding.
3. **Low-latency consumers for properties the launcher already owns** (`84` L70): wire `rawInput`
   (Pylon), `timerResolution` (MMCSS), `prerenderedFrames` (Reflex-style pacing), `exclusiveFullscreen`
   / `vsync` (Pylon modes) and `gcPreset`. No new launcher surface - just a game-side reader per key.
4. **Entity distance/occlusion culling** (`46` L232): PolyPatcher's interval-based occlusion with
   per-category render distances is the reference; cache cull boxes per entity (Polydium does this).
5. **Chunk/terrain pipeline** (`46` L234-236, L238): Celeritas-style meshing + per-mesh VBO + VAO pool
   + chunk update limit. Biggest effort, biggest structural win.
6. **Particle batching + section culling** (Polydium): write whole particle layers into the vertex
   buffer and skip sections the chunk culler already rejected - maps to `46` "Particle optimisations".
7. **Upscaling (FSR1)** in our render path: the cheapest portable upscaler Purescale names; render
   low-res, reconstruct, keep HUD at native resolution. Frame generation is a second phase.

---

## 7. Ranked top-5

| Rank | Work | Effort | Why it ranks here |
|---|---|---|---|
| 1 | HUD cache v2: partial regions, adaptive self-disable, FPS text cache | S/M | Breakpoint-only, no transformer; closes `46` L231 and part of `84` #4 |
| 2 | Font display-list + width cache | S/M | Attacks a P0 HUD cost (`84` #4); two mods independently ship it |
| 3 | Game-side consumers for the 8 low-latency launcher properties | S each (M total) | Launcher knobs already exist (`84` L70); Pylon/Reflex/MMCSS are references |
| 4 | Entity distance + occlusion culling transformer | L | First real rendering transformer; `46` L232 and `84` #8 |
| 5 | FSR1 upscaling in the render path | M | New category (`46`/`84` have no row); biggest GPU-bound win per line |

Next tier, not ranked: chunk mesh pipeline (L), particle batching (M), GUI item baking (S),
unfocused FPS (S), shader/pipeline caching (M).

---

## 8. Open questions / unverified

- **No independent 1.8.9 FPS number** was found or produced this pass. Polydium 40%, Argentum 2-5x and
  legacy-lwjgl3 +20 fps are vendor claims with no rig or method `[WEB]`. Nothing was executed.
- **GitHub API 403** - star/fork/commit counts for Ornithe repos were not re-verified. PolyPatcher's
  45 stars / 18 forks / 1,615 commits come from the HTML page `[WEB]`.
- **Purescale source is unpublished**; the upscaler internals (FSR1 vs XSSS vs XAIS) are unverified
  beyond the project body `[WEB]`.
- **Ornithe's Java version matrix** is not stated on the pages read; Java 17 evidence is
  legacy-lwjgl3's README, Java 25 is `91`'s earlier finding `[LOCAL: 91]`.
- **Sulfide / Carbon / Radium 1.8.9 forks** are not on Modrinth under those slugs; their state is
  unchanged from `91` and was not re-verified `[LOCAL: 91]`.

---

## 9. Ten-line summary

1. The 1.8.9 scene moved to Ornithe: Polydium 1,131,994 downloads, v1.4.46 (2026-12-17), requires Argentum.
2. PolyPatcher is still the densest Forge reference: 1,265,268 downloads, 1.10.4 (2026-08-27), 8 versions for 1.8.9.
3. EntityCulling's 1.8.9 build has been frozen at 1.5.0-forge since 2022-05-25 - the only 1.8.9 version.
4. OptiFine's 1.8.9 line ended at M5 (2021-01-24); M6 pre1/pre2 previews were never promoted.
5. Low latency is now separate mods: Pylon (SDL3, raw input default on), Reflex AntiLag, MMCSS, legacy-lwjgl3.
6. Purescale (73,006 downloads, 1.4.0 today) adds FSR1/XSSS/XAIS upscaling and frame generation - a category our register lacks.
7. Polydium's 40% FPS claim is vendor-stated; its wins are HUD partial-region caching, particle batching and item baking, not native code.
8. Our 46 HUD-caching row and 84 #4 font-cache row now have concrete public reference designs to port.
9. Ranked next: HUD cache v2 (S/M), font cache (S/M), low-latency consumers (S each), entity culling (L), FSR1 upscaling (M).
10. Unverified: independent 1.8.9 FPS numbers, Ornithe's Java matrix and non-Modrinth Sodium forks - nothing was executed this pass.
