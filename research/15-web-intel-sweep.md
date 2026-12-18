# 15 - Web intel sweep: HUD editor, mod menu, Apollo on 1.8.9, OptiFine, security, docs, Bedrock animation/Molang, emotes

**Desk:** research subagent (web + local read-only). **Date:** 2026-12-17, version section re-checked 2026-12-18 after the local date rollover. **Deliverable:** this file only. No code, docs or other files edited; no commits.
**Tags:** `[WEB]` live public web page fetched during this sweep; `[LOCAL]` read directly from the local read-only Lunar install (`%USERPROFILE%\.lunarclient`) or from this repo's research files; `[INFERRED]` our inference from the cited facts, not observed.
**Access date:** every `[WEB]` URL below was fetched on **2026-12-17** (local machine date, UTC offset unknown) unless a row says otherwise; the changelog/version check was repeated on **2026-12-18** and returned the same latest versions. URLs are given per claim or per table row.
**Scope rule:** no live probing of Lunar infrastructure, no secrets, tokens or account data. Only public docs, public repos, public issue trackers and the read-only local install.

## 0. TL;DR

1. **HUD editor mechanics are only documented in old patch notes.** Patch Notes #4 documents snapping, Ctrl multi-select, the per-mod scale box, Ctrl+Z/Y undo/redo, right-click reset, right-click drag out of bounds and arrow-key nudging; Patch Notes #17 documents snap-target fixes. No public text documents a grid overlay, numeric x/y entry, or the anchor↔absolute migration. `[WEB] https://www.lunarclient.com/news/patch-notes-4` / `.../patch-notes-17`
2. **Mod menu features are documented; its visual geometry is not.** Icons for all mods, descriptions, tooltips on every setting, NEW labels, compact mode, drag-reorder, option search and three sort modes (custom / last modified / alphabetical) are official; the July 2026 recap adds favorites. No official source describes category tabs or exact layout. `[WEB] https://www.lunarclient.com/news/patch-notes-7` `.../patch-notes-18`
3. **Apollo on 1.8.9 is supported, with module-level exceptions.** Totem Counter is **1.12+ only**; Border and Glint are **1.7-1.12 only**; Cooldown is **1.7+**. The Apollo plugin itself lists 1.8.9. Glow had a 1.8.9 black-screen bug when OptiFine Fast Render was ON, closed as fixed in Lunar `2.13.9-2406` (Feb 2024). `[WEB] https://lunarclient.dev/apollo/developers/modules/totemcounter`, `.../border`, `.../glint`, `https://github.com/LunarClient/Apollo/issues/111`
4. **Lunar 1.8.9 does not wrap OptiFine's `bfk`.** OptiFine ships as **binary xdelta patches** applied to vanilla classes: `OptiFine_v1_8.jar` contains 2,100 `patch/` entries (1,050 `.xdelta` + 1,050 `.md5`), including `patch/bfk.class.xdelta` and `bfk$1..$4`; the patcher jar carries javaxdelta/jbsdiff and `lunar/optifine_b3_1.8.9.csrg`. `bfk` is the vanilla class, patched. `[LOCAL]`
5. **Fast Render is the 1.8.9 trouble switch.** Lunar's own support docs say Fast Render ON disables 1.7-1.12 shaders (Motion Blur, Menu Blur, Color Saturation) and must be OFF for HUD Caching; the Apollo Glow bug was traced to it. Fast Math is documented only as an accuracy/perf option. `[WEB] https://support.lunarclient.com/solutions/how-to-fix-fps-issues-in-lunar-client`
6. **Security:** Minecraft2Shell was fixed in Lunar game `2.23.22` on 2024-11-24; Java4Shell (`CVE-2026-114938`) is fixed in the JRE that 1.8.9 actually runs here, Zulu `17.0.21.1` (the fixed 17 build). No 1.8.9-specific advisory was found. `[WEB]` + `[LOCAL]`
7. **Current versions:** game **`2.23.41-2651`** (local `lunarBuildData.txt` and public changelog); launcher **`3.8.9-ow`** locally, with the public changelog still showing `3.8.8` as the latest published launcher notes. 1.8.9 is still a supported subversion; no EOL statement exists. `[LOCAL]` `[WEB] https://www.lunarclient.com/changelog`
8. **Bedrock 1.8.0 animation:** keyframes are time→value maps with optional `{pre, post, lerp_mode}`, `loop` is `true|false|"hold_on_last_frame"`, and `animation_length` overrides the calculated last-keyframe time. `[WEB] https://bedrock.dev/docs/stable/Animations`, `https://learn.microsoft.com/en-us/minecraft/creator/reference/content/schemasreference/schemas/minecraftschema_actor_animation_1.8.0`
9. **Molang:** molangkit implements `if (cond) { } elif (cond) { } else { }` and `loop(count, { })` with exactly two arguments, plus `break`, `continue`, `return`. `for_each` is a declared keyword but no parser or executor for it was found in the current tree. `[WEB] https://github.com/LunarClient/molangkit`

---

## 1. HUD editor interaction mechanics

### 1.1 What public sources actually show

| Capability | Exact wording in the source | Source |
|---|---|---|
| Snapping | "Added mod snapping" | `[WEB]` Patch Notes #4, https://www.lunarclient.com/news/patch-notes-4 |
| Multi-select | "Added the ability to select multiple mods (CTRL + Left-Click)" | `[WEB]` Patch Notes #4, same URL |
| Per-mod scale | "Added scaling box to individual mods" | `[WEB]` Patch Notes #4, same URL |
| Undo / redo | "Added the ability to undo a mods movement (CTRL + Z)" / "Added the ability to redo a mods movement (CTRL + Y)" | `[WEB]` Patch Notes #4, same URL |
| Drag out of bounds | "Added the ability to move a mod out of the bounding box (Hold Right-Click)" | `[WEB]` Patch Notes #4, same URL |
| Reset position | "Added the ability to reset a mods relative position (Right-Click)" | `[WEB]` Patch Notes #4, same URL |
| Precise move | "Added the ability to use arrow keys for more precise mod movement" | `[WEB]` Patch Notes #4, same URL |
| Movement helper | "All these movement shortcuts can be found in the **Movement Helper** located in the bottom left corner of the hud layout menu" | `[WEB]` Patch Notes #4, same URL |
| Snap targets fixed | "Fixed mods failing to snap correctly sometimes after releasing the mouse button"; "Fixed the center snap not actually snapping mods"; "Mods now no longer snap to hidden mods (like Bedwars mod if you aren't on Bedwars)"; "It's now easier to position mods on the edge of the screen" | `[WEB]` Patch Notes #17, https://www.lunarclient.com/news/patch-notes-17 |
| Cursor feedback | "Dragging mods now switches the cursor to the MOVE pointer" | `[WEB]` Patch Notes #17, same URL |
| Scale handle in practice | "Hover over the mod you wish to rescale ... You will see a small green dot ... use the green dot and drag it towards the middle of your screen to increase the size" | `[WEB]` Hypixel Forums, 2020-06-29, https://hypixel.net/threads/how-do-i-change-the-gui-scale-of-lunar-client-because-the-max-scale-size-of-mods-is-really-small.3061034 |

Local corroboration of the current editor's action set (exact en_US labels): `selectDragMods`, `resetToClosest`, `dontLockDragging`, `toggleModSelection`, `undoMovements`, `redoMovements`, `moveWithPrecision`, `addModsToRegion`. `[LOCAL] %USERPROFILE%\.lunarclient\offline\multiver\lunar-lang.jar!lang/lunar/en_US.json`

### 1.2 What is not publicly documented

- **Grid overlay / grid snap:** no public source uses "grid" for the HUD layout editor. "Snapping" in the sources above is snapping to other mods, screen centre and screen edges. The `Grid`, `Grid Size`, `Grid Line Thickness`, `Grid Color` strings in en_US sit in the crosshair pixel-editor block (`crosshairGridSmall` ...), not the HUD movement block. `[WEB]` negative + `[LOCAL]`
- **Numeric x/y/scale entry:** no public source documents a numeric field for HUD position. The persisted model is numeric (`x`, `y` floats; `options.scale`), so the data is numeric even if the public UI evidence is drag-only. `[LOCAL] settings/game/*/mods.json`
- **Anchor ↔ absolute migration:** no public doc. Local profiles show both models coexisting: Default uses `position: topLeft|bottomRight` + x/y offsets; Arena PvP uses absolute pixel x/y with no `position`. Desk 12 already inferred this is a migration artefact. `[LOCAL]` + `[INFERRED]`
- **Undo grouping / selection internals:** only "undo a mods movement" is documented; whether an N-mod drag is one step is not public. Desk 12 specified one group per drag as our own design. `[INFERRED]`
- **Grid snap toggle keybind:** not documented. `[WEB]` negative

---

## 2. Mod-menu visual spec

| Feature | Exact wording | Source |
|---|---|---|
| Panel height | "Adjusted the Mod Menu's height to show all six mods instead of three" | `[WEB]` Patch Notes #6, https://www.lunarclient.com/news/patch-notes-6 |
| Drag reorder | "Added the ability to drag your mods around (Hold right-click for one second to drag)" | `[WEB]` Patch Notes #6, same URL |
| Search by options | "Added the ability to search mods by their options" | `[WEB]` Patch Notes #6, same URL |
| Search placement | "You can use the search bar at the top right to search any of our mods." | `[WEB]` Lunar, "Free Minecraft Mods on Lunar Client", https://www.lunarclient.com/news/free-minecraft-mods-on-lunar-client |
| Icons / descriptions / tooltips | "Added icons to all the mods"; "Added descriptions to every mod"; "Added tooltips to every setting"; "Added 'NEW' labels to mods that are new or have new settings" | `[WEB]` Patch Notes #7, https://www.lunarclient.com/news/patch-notes-7 |
| Compact mode | "Added a new compact mod menu, this can be enabled by pressing the 9 dots on the top right of the mod menu" | `[WEB]` Patch Notes #7, same URL |
| Bug report | "Added a new bug report button that can be accessed by pressing right shift and clicking the 'eye' icon in the bottom left" | `[WEB]` Patch Notes #7, same URL |
| Keybind conflict | "Added a tooltip to Lunar Client controls when keys are conflicting, the key will also turn red" | `[WEB]` Patch Notes #7, same URL |
| Sort modes | "Added the ability to sort mods by last modified"; "Added a sorting button to the mod menu that allows users to switch between alphabetical, last modified, or custom sort for their mods" | `[WEB]` Patch Notes #18, https://www.lunarclient.com/news/patch-notes-18 |
| Alphabetical option | "Added an option to sort your mods alphabetically" | `[WEB]` Patch Notes #12, https://www.lunarclient.com/news/patch-notes-12 |
| Favorites | "our Mod Menu now supports favoriting ... hover over any mod and click the star icon that appears in its top-left corner, and it'll jump straight to the top" | `[WEB]` Lunar recap, https://www.lunarclient.com/news/lunar-client-monthly-recap-july-2026 |

**Third-party prose, unverified:** TechBloat describes the menu as "a dark translucent panel over Minecraft", with "categories on the side", "each mod ... shown as a tile with its name, an icon, and an on/off toggle", and a settings button. That is a written description, not a screenshot, and some of it conflicts with the official list-centric wording ("show all six mods", compact mode). Treat as low confidence. `[WEB] https://www.techbloat.com/how-to-use-mods-with-lunar-client-full-guide.html`

**Not publicly documented:** exact panel dimensions, whether category tabs exist and their labels, tooltip placement/wrapping, the favorites icon persistence format, and the sort-button popover geometry. Desk 13's layout is our own design, not a capture of Lunar's. `[WEB]` negative

---

## 3. Apollo live behaviour on 1.8.9

### 3.1 Module-level version facts (official docs)

| Module | 1.8.9 status | Exact doc statement | Source |
|---|---|---|---|
| Totem Counter | **No** | "This module is only supported for 1.12 and above versions of Lunar Client." | `[WEB] https://lunarclient.dev/apollo/developers/modules/totemcounter` |
| Border | **Yes** (only on 1.7-1.12) | "This module is only supported for 1.7 to 1.12 versions of Lunar Client." | `[WEB] https://lunarclient.dev/apollo/developers/modules/border` |
| Glint | **Yes** (only on 1.7-1.12) | "This module is only supported for 1.7 to 1.12 versions of Lunar Client." | `[WEB] https://lunarclient.dev/apollo/developers/modules/glint` |
| Cooldown | **Yes** | "Display any in-game item, SVGs or textures found within resourcepacks! (1.7+)" | `[WEB] https://lunarclient.dev/apollo/developers/modules/cooldown` |
| Beam | **Yes** | "Backports all vanilla Minecraft beacon beam functionality, found on 1.8+ to the 1.7 version of Lunar Client." | `[WEB] https://lunarclient.dev/apollo/developers/modules/beam` |
| Hologram / Title | **Yes** | Same "backports ... found in 1.8+ to 1.7" wording. | `[WEB] https://lunarclient.dev/apollo/developers/modules/hologram`, `.../title` |
| Glow | **Yes, with a known 1.8.9 history** | Issue: "Glow Module doesn't work on 1.8.9"; maintainer: "it appears to be the Optifine setting 'Fast Render' being set to 'ON' ... We'll be looking into fixing it"; later "the most recent Lunar Client (`v2.13.9-2406`) deploy has resolved this issue." | `[WEB] https://github.com/LunarClient/Apollo/issues/111` (2024-01-23 to 2024-02-12) |
| Team, Waypoint, Notification, TNT Countdown, Staff Mod, Marker, Nametag, Chat | **No version restriction stated** in their docs | The module-page sweep found no "only supported" sentence for these. | `[WEB] https://lunarclient.dev/apollo/developers/modules` (all 35 module pages fetched 2026-12-17) |

The Apollo plugin itself lists **1.8.9** among supported Minecraft versions. `[WEB] https://modrinth.com/plugin/lunar-client-apollo`
Staff Mods are XRAY, BHOP and NAMETAGS; the docs warn "Enabling a staff mod may cause compatibility issues with anti-cheats. For example, your anti-cheat may flag staff members who use BHop, so exempt them from movement checks while it is granted." `[WEB] https://lunarclient.dev/apollo/developers/modules/staffmod`

### 3.2 Real-server and plugin evidence

- **ExyliaLib** (server library) documents Lunar Apollo integration: "Waypoints, HUD cooldowns, teams and rallies on Lunar and Feather". Its comparison table marks Waypoints, "Cooldowns next to the hotbar" and "Teammate markers" as yes for Lunar (Apollo), and cooldowns as not available on Feather. `[WEB] https://docs.exylia.net/en/docs/exylialib/client-integration`
- **Armstrong** is an Apollo-based plugin; its README says its "waypoints & disabled-mods module have been removed from this plugin (now configurable in Apollo)". `[WEB] https://github.com/Vaption/Armstrong`
- **AstralMC:** no public Apollo or Lunar developer docs were found. The homepage `https://astralmc.cc` returned 200 but its text contains no Apollo/Lunar mention. `[WEB]` negative. Local `settings/game/general.json` has an Apollo button command whitelist containing `"astralmc.cc /fc"` and `"astralmc.cc *"`, which shows the client-side Apollo button is configured for that server, not that AstralMC documents its modules. `[LOCAL]`
- **Hypixel:** no public evidence was found that Hypixel runs Apollo. Lunar's Hypixel pages describe client-side Hypixel mods, not an Apollo integration. Treat as unknown, not false. `[WEB]` negative, `[INFERRED]`

### 3.3 Apollo versions

- Newest GitHub release: **v1.3.0**, published 2026-10-14, tag commit `d4d241d`. Release notes: "Totem Counter Module", "Private Mod Status API", "Additional Staff Mods", "Sync LunarClient Mods & Options", "Bump to 1.3.0". `[WEB] https://github.com/LunarClient/Apollo/releases`
- Spigot lists **1.3.0** as released 2026-11-17. `[WEB] https://www.spigotmc.org/resources/api-apollo.116331/updates`
- Maven: `apollo-api` release `1.3.0`, latest `1.3.1-SNAPSHOT`; `apollo-protos` `0.2.10`. `[WEB] https://repo.lunarclient.dev/com/lunarclient/apollo-api/maven-metadata.xml`, `https://repo.lunarclient.dev/com/lunarclient/apollo-protos/maven-metadata.xml`
- No newer public Apollo release exists as of the access date; `1.3.1-SNAPSHOT` is unpublished. `[WEB]`

---

## 4. 1.8.9 OptiFine + Lunar specifics

### 4.1 OptiFine build in use

- Local Lunar 1.8.9 uses **OptiFine `1.8.9_HD_U_M6_pre2`**. The official M6 pre2 changelog is short: "fixed player items (santa hat) showing on invisible players (#5150)"; "fixed MacOS crash when using newer JDK versions (#4824)"; "compatible with Forge #1902"; dated `(01.11.2021)`. `[WEB] https://optifine.net/changelog?f=preview_OptiFine_1.8.9_HD_U_M6_pre2.jar`
- `OptiFine_v1_8.jar` is **not a merged OptiFine game jar**. It contains 2,100 `patch/` entries = 1,050 `.xdelta` + 1,050 `.md5`, e.g. `patch/bfk.class.xdelta`, `patch/bfk.class.md5`, `patch/bfk$1..$4`, plus `Config.class` and 97 `net/optifine/shaders/*` entries and 0 `shadersmod` entries. The separate `optifine-0.1.0-SNAPSHOT-all.jar` is the patcher: `at/spardat/xma/xdelta/JarDelta`, `JarPatcher`, `com/nothome/delta/*`, `io/sigpipe/jbsdiff/*`, and `lunar/optifine_b3_1.8.9.csrg`. `[LOCAL] %USERPROFILE%\.lunarclient\offline\multiver\OptiFine_v1_8.jar`, `optifine-0.1.0-SNAPSHOT-all.jar`
- **Answer to "bfk replacement or wrapper":** it is a **patch of the vanilla `bfk` class**, not a Lunar wrapper and not a Lunar-owned replacement. `lunar.jar` contains no `bfk` class; the patch file targets `bfk`. `[LOCAL]` (same jars). `[INFERRED]` that the runtime applies the patch at launch (the patcher classes are present; no launch log was replayed for the patch step).

### 4.2 Fast Render / Fast Math / HUD Caching / shaders

| Setting | Documented effect | Source |
|---|---|---|
| Fast Render ON | "On 1.7-1.12, this disables shaders such as Motion Blur, Menu Blur, and Color Saturation." | `[WEB] https://support.lunarclient.com/solutions/how-to-fix-fps-issues-in-lunar-client` |
| HUD Caching | "On OptiFine this needs **Fast Render turned OFF** to work." | `[WEB]` same support page; also `https://www.lunarclient.com/news/overhauling-minecraft-performance-boosts-and-custom-features` |
| Render Regions | Requires OptiFine. | `[WEB]` same support page |
| Turbo Nametags | "Faster nametag rendering (1.8 only)." | `[WEB]` same support page |
| Tile Entities | "Only affects 1.7-1.12." | `[WEB]` same support page |
| Fast Math | Recommended ON for FPS. OptiFine's own changelog records "fixed Fast Math accuracy" in the M5-era notes. No public source documents a GL-state change; `[INFERRED]` it changes arithmetic results/performance, not GL state. | `[WEB]` support page + `https://optifine.net/changelog?f=OptiFine_1.8.9_HD_U_M5.jar` |
| Shaders | OptiFine's own shader engine is what runs (97 `net/optifine/shaders` entries; no `shadersmod` classes). There is no separate ShadersMod layer in the local stack. | `[LOCAL]` + `[INFERRED]` |

**Fast Render + Apollo:** the Apollo Glow bug on 1.8.9 was caused by Fast Render ON, and the issue was closed after the Lunar `2.13.9-2406` deploy. This is the clearest documented case of Fast Render changing an in-game render feature on 1.8.9. `[WEB] https://github.com/LunarClient/Apollo/issues/111`

**Bundled Java:** 1.8.9 launches on Zulu `17.0.21.1` (`...\jre\c4515...\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\javaw.exe`). `[LOCAL]` launcher log 2026-12-17.

---

## 5. Minecraft2Shell / Java4Shell post-November status

| Item | Status | Source |
|---|---|---|
| Java4Shell (`CVE-2026-114938`) | OpenJDK 17.0.6+, 21, 25, 27 affected; fixed in 17.0.21.1, 21.0.13.1, 25.0.5.1, 27.0.1.1. Disclosure 2026-11-17. | `[WEB] https://research.jfrog.com/post/java4shell-vulnerability`, `https://www.cisa.gov/news-events/alerts/2026/11/17/critical-java-vulnerability-requires-immediate-patching` |
| Java4Shell in this 1.8.9 install | The actual JRE is Zulu `17.0.21.1`, i.e. the fixed 17 build. The launcher's own fix claim (Lunar 2.23.20) is not officially paired to the CVE by Lunar. | `[LOCAL]` + `[WEB]` JFrog; pairing caveat from desk 09 |
| Minecraft2Shell | Resource-pack FreeType RCE, public PoC 2026-11-22. Lunar changelog `2.23.22` (2026-11-24) "fixed the resource-pack vulnerability". | `[WEB] https://www.bisecthosting.com/blog/what-is-the-minecraft2shell-vulnerability`, `https://newsminecraft.com/minecraft2shell-resource-pack-exploit-fix/` |
| Current Lunar build | `2.23.41-2651`, newer than both fixes, so both fixes are included by version order. | `[LOCAL] lunarBuildData.txt` + `[WEB] https://www.lunarclient.com/changelog` |
| 1.8.9-specific 2026 security note | None found. The public advisories discuss Minecraft Java versions 1.20.5+ for Minecraft2Shell (FreeType) and Java runtimes for Java4Shell; no Lunar 1.8.9-specific statement exists. Whether 1.8.9's LWJGL2/bitmap-font path was ever exploitable via Minecraft2Shell is not stated publicly. | `[WEB]` negative + `[INFERRED]` |

---

## 6. Lunar's public docs that moved / current state

- **Client brand:** still at `https://lunarclient.dev/client-brand` (HTTP 200, 2026-12-17). Text: "The client brand is sent as a comma-delimited list of identifiers. For example: `lunarclient:<VERSION>,fabric`"; "The first identifier is always `lunarclient:<VERSION>`"; "As of 1st December 2025, the client brand was sent as a single string (`lunarclient:<VERSION>`)". Version format example `v2.12.0-2349` = v2.12.0 built in week 49 of 2023. `[WEB]`
- **Apollo public modules:** 35 listed (Auto Text Hotkey through Waypoint), plus private **Cosmetic** and **Mod Status**. Counted from `https://lunarclient.dev/apollo/developers/modules` and `.../private-modules` on 2026-12-17. This matches desk 09's 35 public module count; no module was added or removed in this sweep. `[WEB]`
- **HTTP API (new public surface):** base `https://api.lunarclientprod.com`; `POST /v1/user/{uuid}/cosmetics` (grant partner cosmetics, permanent or for a `duration`), `DELETE /v1/user/{uuid}/cosmetics` (revoke active partner grants), `GET /v1/user/{uuid}/appearance` (rank, nametag logo, Lunar+ colors, equipped badge, etc.); OpenAPI at `/openapi.json`. `[WEB] https://lunarclient.dev/http-api`, `https://lunarclient.dev/http-api/users/get-user-appearance`, `https://lunarclient.dev/http-api/partners/grant-cosmetics-to-a-player`, `.../revoke-cosmetics-from-a-player`
- **Apollo versions:** see §3.3 - 1.3.0 is the newest public release; 1.3.1-SNAPSHOT is on Maven but unpublished. `[WEB]`
- No moved/broken page was found: the client-brand, modules, private-modules and HTTP API pages all returned 200. `[WEB]`

---

## 7. Bedrock/GeckoLib 1.8.0 animation schema and Molang semantics

### 7.1 `actor_animation:1.8.0` fields

| Field | Semantics | Source |
|---|---|---|
| `loop` | Bool or `"hold_on_last_frame"`: stop, loop, or freeze on the last frame. | `[WEB] https://bedrock.dev/docs/stable/Animations`, `https://learn.microsoft.com/en-us/minecraft/creator/reference/content/schemasreference/schemas/minecraftschema_actor_animation_1.8.0` |
| `animation_length` | "default = time of last key frame. At what time does the system consider this animation finished?" Microsoft Learn: "override calculated value (set as the max keyframe or event time) and set animation length in seconds." | same |
| `anim_time_update` | Molang; "Defaults to `query.anim_time + query.delta_time`", i.e. advance in seconds. | `[WEB]` Microsoft Learn |
| `blend_weight` | Molang blend weight, default `1.0`; 0 = off, 1 = fully applied. | `[WEB]` bedrock.dev |
| `override_previous_animation` | Bool: reset the bone pose to bind pose before applying this animation. | `[WEB]` bedrock.dev |
| `start_delay` / `loop_delay` | Molang seconds before starting once / before each loop. | `[WEB]` Microsoft Learn |
| `bones` | Per-bone channels `position`, `rotation`, `scale`; each may be a constant, a Molang string, a vector, or a keyframe map. | `[WEB]` bedrock.dev |
| `timeline`, `sound_effects`, `particle_effects` | Timed events alongside the pose channels. | `[WEB]` bedrock.dev / Microsoft Learn |

### 7.2 Keyframe form and interpolation

- A channel can be a **constant** (`[0, 0, 0]` or a Molang string) or a **map of timestamp → value** (`"0.0": [0,0,0]`, `"0.5": [0,180,0]`). A scalar keyframe value applies to all three axes. `[WEB]` bedrock.dev
- A keyframe value may also be an object with `pre`, `post` and `lerp_mode`: pre is the value approaching the keyframe, post is the value leaving it. This is how a discontinuous step is authored. Example from the docs: `"0.5": { "post": [-0.8, 0, 0], "lerp_mode": "catmullrom" }`. `[WEB]` bedrock.dev
- Bedrock's stable docs say: "Currently only linear interpolation is supported. Key frame 'pre' and 'post' settings allow control of the interpolation curve at any key frame." Blockbench/third-party exporters may emit `catmullrom` or `step`; a parser should treat unknown `lerp_mode` as linear rather than fail. `[WEB]` bedrock.dev + `[INFERRED]`
- `animation_length` shorter than the last keyframe truncates playback; longer than the last keyframe holds/extrapolates to the end before looping. `[INFERRED]` from the definition; not separately documented.

### 7.3 Molang `if` / `loop` / `for_each`

From the public `LunarClient/molangkit` source on 2026-12-17: `[WEB] https://github.com/LunarClient/molangkit`

- Keyword enum includes `THIS("this")`, `RETURN("return")`, `LOOP("loop")`, `FOR_EACH("for_each")`, `BREAK("break")`, `CONTINUE("continue")`, `IF("if")`, `ELSE("else")`, `ELSE_IF("elif")`.
- `Parser.ifStatement()` requires `if ( <one condition> ) { ... }`, then optionally `elif ( <one condition> ) { ... }` (repeatable) and `else { ... }`. Error strings: `"Expect condition for if statement"`, `"Expect block after if statement"`.
- `Parser.loopStatement()` requires exactly two arguments: `loop(<count>, { ... })`; error `"Expect 2 arguments for loop"`, and `"Expect ';' after loop statement"`.
- `break;`, `continue;` and `return <expr>;` are statements inside blocks.
- **`for_each`: the keyword exists but no implementation was found.** A search of `Parser.java`, `Molang.java`, all `functions/*.java` and `ExecutionContext.java` for `for_each`/`ForEach` returned no match. Treat `for_each` as reserved/dead in the current engine unless a newer tree adds it. `[WEB]` + `[INFERRED]`

---

## 8. Emote / spray formats and broadcast

- **`.bobj` is the mchorse `io_export_bobj` format**, not a Lunar invention: a Blender 2.7 add-on that extends OBJ text with armature/bone keyframe data (`an` animation, `ao` actor/bone, `ag` group, `kf` keyframe). Public repo: `[WEB] https://github.com/mchorse/io_export_bobj`. Local samples confirm the grammar (`an emote_cobra_kick`, `ao right_leg`, `ag location 0`, `kf 0.000000 ... BEZIER ...`). `[LOCAL]` research/08 sample.
- **Lunar's emote models** are `.bobj` in the client jar (`lunar:emotes/models/entity/{default,slim,default_simple,slim_simple}.bobj`, `props.bobj`), while emote action files stream from assets. `[LOCAL]` desk 09 §2.2.
- **Legacy public emote broadcast:** the LCEmotes plugin (2019) registers outgoing/incoming plugin channel **`"Lunar-Client"`**, builds a 256-byte payload with `data[0] = 26`, the player UUID in bytes 1-16, and the emote id at `data[20]`, then sends it to every online player. `[WEB] https://github.com/chirpthetwerp/LCEmotes` (`java/us/blockgame/lcemotes/LCEmotes.java`)
- **Modern channel:** current Lunar registers `lunarclient:pm` `[LOCAL]` desk 09. No public specification of a `lunarclient:pm` emote/spray payload was found in this sweep. Third-party RE notes (unofficial) describe equipped emotes/sprays as `emotes.bin`/`sprays.bin` lists and use via websocket RPC `useEmote`/`useSpray`, not a documented plugin message. `[WEB] https://github.com/prometheusreengineering/minecraft-lunar/blob/main/CLAUDE.md` (unofficial). So the modern broadcast path is **not publicly confirmed**.
- **Sprays:** server-created sprays are part of the private Apollo Cosmetic module (`DisplaySprayMessage`, `RemoveSprayMessage`, `ResetSpraysMessage`); docs say sprays are client-local and removed when the backing chunk unloads. Player-to-player spray broadcast is not publicly documented. `[WEB] https://lunarclient.dev/apollo/developers/private-modules/cosmetic`
- **Bedrock persona animation:** `persona_actor_animation:1.8.0` exists in bedrock.dev's schema and uses the same loop/keyframe shape as entity animation. `[WEB] https://bedrock.dev/docs/stable/Schemas`

---

## 9. Latest Lunar Client version and 1.8.9 status (re-checked)

| Component | Value | Evidence |
|---|---|---|
| Game client | **`2.23.41-2651`** | `[LOCAL]` `lunar.jar!lunarBuildData.txt`: `lunarVersion=2.23.41-2651`, `fullGitHash=76adddb84219b4173b378fe1fd1c8e15edda4ff0`; `[WEB]` changelog page header `game - v2.23.41-2651` (re-checked 2026-12-18, unchanged) |
| Launcher | **`3.8.9-ow`** locally | `[LOCAL]` `logs/launcher/main.log`: `New Version: 3.8.9-ow`, `Release Date: 2026-12-17T18:39:42.546Z` |
| Launcher notes | Newest public notes still `3.8.8` (published 2026-12-14) | `[WEB] https://www.lunarclient.com/changelog`; 3.8.9 notes remain unpublished |
| Latest MC family | `26`, subversion `26.4.1` (prior desk, live metadata) | `[LOCAL]` cached metadata; not re-probed this sweep |
| 1.8.9 status | Present, supported; `1.8.9` is `default: true` inside family `1.8`, but family `1.8` itself is `default: false` (the launcher default is a newer family). Modules: `lunar` = "Lunar + OptiFine" (default) and `forge` = "Lunar + Forge". No EOL/legacy statement found. | `[LOCAL]` `launcher-cache/metadata/lunar-versions.json`; `[WEB]` support FPS article still covers 1.8.9 OptiFine, Apollo 1.3.0 lists 1.8.9 |

---

## 10. Contradictions / refinements vs earlier desks

| Earlier desk claim | This sweep | Verdict |
|---|---|---|
| 09 §1.1: "1.8.9 is alive and default" | Family `1.8` has `default: false`; subversion `1.8.9` has `default: true`. | **Refinement**: default within its family, not the launcher-wide default. |
| 09 §11 gap: Apollo 1.3.0 commit `63fda2a` | GitHub release tag `v1.3.0` points at `d4d241d`. | **Correction**: use `d4d241d` for the tagged release. |
| 09 §0: Apollo 1.3.0 added Totem Counter | True, but the module is 1.12+ only, so it cannot render on 1.8.9. | **Refinement**, affects 1.8.9 scope. |
| 09 §1.1: game 2.23.41 changelog published 2026-12-17T23:56Z | Public changelog page displays the 2.23.41 entry as "Published 12/16/2026". | **Likely display-date vs publish-timestamp**, not necessarily a conflict; noted. |
| 09 §11: HUD Editor mechanics unknown | Patch Notes #4/#17 + local labels now document snapping, Ctrl multi-select, scale handle, undo/redo, reset, arrow nudge. Grid/numeric entry/anchor migration remain unknown. | **Partially closed.** |
| 09 §11: Mod-menu visual spec unknown | Features (icons, descriptions, tooltips, NEW, compact, sort, favorites) are now sourced; geometry/categories still unknown. | **Partially closed.** |
| 09 §2.1: 1.8.9 runs OptiFine M6_pre2 | Confirmed, plus: it is applied as xdelta patches to vanilla classes, not shipped as a merged jar. | **Refinement**, supports the same conclusion. |

---

## 11. Still unknown (numbered)

1. Lunar HUD editor: whether a grid overlay exists, whether x/y/scale can be typed numerically, exact undo grouping, and the anchor↔absolute migration rule.
2. Lunar mod menu: exact visual geometry, whether category tabs exist and their labels, tooltip placement, favorites persistence format.
3. Whether Hypixel runs Apollo at all (no public evidence either way).
4. AstralMC's Apollo module usage and docs (none public; only a local command whitelist hint).
5. Exact 1.8.9 render behaviour of modules with no documented version restriction (Team markers, TNT countdown, Notification, Staff Mods) - docs are silent, no live test was allowed.
6. Apollo `1.3.1` content and release date (`1.3.1-SNAPSHOT` only on Maven).
7. OptiFine `M6_pre2` internals beyond its two-line changelog; Fast Math's exact algorithmic effect on GL-visible output.
8. Whether 1.8.9 was ever exposed to Minecraft2Shell, and an official Lunar statement pairing Java4Shell to `2.23.20`.
9. The modern emote/spray broadcast payload (`lunarclient:pm`? websocket RPC?) - no public spec.
10. `for_each` semantics in Lunar's Molang engine - keyword declared, no implementation found.
11. Lunar's own keyframe interpolation policy for `.anim.json` (Bedrock docs only; cached Lunar subset has no keyframes).
12. Launcher `3.8.9` changelog body (entry unpublished).
13. The exact Apollo module registry: 35 public module names vs 33 in the packet-util enable list vs 36 option entries (private `cosmetic`, `height_limit`, `marker`).
14. Whether the 1.8.9 version metadata changed after 2026-12-17 - this desk did not re-probe the live launcher API.
