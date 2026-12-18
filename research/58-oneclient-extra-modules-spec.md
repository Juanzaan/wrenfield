# 58 — OneClient feature mining + HCF teammate waypoint + HUD editor upgrades + extra modules

Date: 2026-12-18. Scope: research/spec only. Sources: `research/54`, `research/46`, `research/12`, `research/42`, `research/44`, `crates/ojbs-core/src/modules.rs`, `crates/ojbs-core/src/apollo/team.rs`, `java/ojbs-helper/src/OjbsScreen.java`, `OjbsHelper.java`, `OjbsWorld.java`, plus blobless clones under `%TEMP%\swarm\web` (OneConfig `f280e0f`, DataStorageV2 `9460438`, EvergreenHUD, Chatting, PolyPatcher, OneLauncher `acbdd2d`, LiquidbouncePlus-Reborn, luka-client, makoclient). Tags: `[LOCAL]` repo/install, `[WEB]` upstream repo path, `[INFERRED]` our design.

## 1. OneClient / OneConfig 1.8.9 feature mining

### 1.1 OneConfig HUD editor UX (source: OneConfig `modules/internal/.../HudDesignStudio.kt`, `HudEditorUIScreen.kt`, `modules/hud/.../HudPresets.kt`) [WEB]

Concrete features to port into our 1.8.9 Java/Rust stack (we lack all of them today; our editor is external `ojbs-hud` with 32-step undo and grid snap [LOCAL 12 §2]):

- Drag-snap anchors: `SNAP_DISTANCE_PX = 6f`, `ANCHOR_POINTS` (9 anchors), `anchorFractions`, `hitTestAnchorPoint`, guide lines (`anchorLine`, `anchorPickScrim`), settle edges (`settleSnapEdges`, `HudSnapEdge`).
- Multi-select: `primaryAwareSelection: SnapshotMutationPolicy<Set<Hud>>`, group drag with `DRAG_SLOP_PX = 3f`, `DOUBLE_CLICK_MS = 400L` to step into a group.
- Undo/redo: `Snapshot.withMutableSnapshot` implicit per gesture; OneConfig keeps retained scene (`retainsScene`, `forgetScene`) for undo history across opens.
- Profiles/presets: `HudPreset`, `HudPresetPreviewCanvas`, `HudPresetPart`, import/export via file drop (`onFilesDrop`), preset preview canvas.
- Searchable options: `SearchCorpus` + `SearchScope`, `rememberHasHudOptions`, search field in editor.
- Per-element reset: `HudCanvasResetMenu`, `resetAllHudsKey()`, per-HUD reset edges.
- Controller support: `controllerArrows`, `controllerPan`, `controllerFocusScope`, `isControllerMode`.
- Other polish: backdrop blur (`wantsBackdrop`), close animation (`guiCloseAnimationMillis`), sound (`UiSounds`), controller nudge (`CONTROLLER_NUDGE_PX = 4f`), panel nudge (`PANEL_NUDGE_PX = 24f`), reading row (`READING_ROW_PX = 16f`).

### 1.2 OneClient 1.8.9 modules/optimizations (source: Polyfrost/DataStorageV2 `data/oneclient/bundles/.mrpacks/1.8.9-ornithe/`, 102 entries / 84 unique) [WEB]

Counts and key items we lack or have only as inert catalog rows [LOCAL modules.rs]:

- HUD (8): `evergreenhud`, `vanillahud` (+ shared oneconfig/polycompose/polyplus/pylon/osl/kotlin). We lack EvergreenHUD's 30+ elements (CPS, Keystrokes, Mouse Strokes, Combo, Reach, Block Place Count, Armor Status, Potion Effects, Inventory, Item Counter/Tracker/Lore, Saturation, Player Preview/Head, Position, Facing, Direction strip, Speed, Biome, Block Above, Day, In-Game Time, Entity Counter, FPS avg/median/percentiles, Ping, TPS, Memory, Server Address, Play Time, Resource Pack, Clocks, Custom Text/Image, Shape, Weather, Social Stats, Battery, Shader pack, media Now Playing).
- Performance (20): `argentum`, `argentum-extras`, `asynclogger`, `cera`, `exploint`, `gla`, `legacydynamicfps`, `polydium`, `sarcio`, `sciophobia`, `slipstream`, `soundfix`, `starlight`, `windows-priority-boost` (+ shared). We lack all of these; PolyPatcher gives a second oracle (`HUDCaching.java`, `EntityCulling.java`, chunk/tile-entity mixins).
- QoL (57): `animations`, `autotext`, `better-screens`, `betterhurtcam`, `blur`, `chatblock`, `chatting`, `chattweaks`, `colorsaturation`, `confirm-disconnect`, `confirmresetkeys`, `crosshair`, `damagetint`, `droppeditemtweaks`, `favorita`, `forgecompat`, `fovchanger`, `freelook-oneconfig`, `glintcolorizer`, `hybedwars`, `hybridge`, `hychatter`, `hyinfo`, `hylobby`, `keyyyyyyyy`, `legacyskinlayers`, `legacywaveycapes`, `mountopacity`, `noteable`, `numerical-enchantments`, `o-itemphysiclite`, `oofmod`, `overflowparticles`, `overlaytweaks`, `packed-packs`, `polyblur`, `polynametag`, `polytime`, `polyweather`, `polyzoom`, `redaction`, `rendertweaks`, `screencapper`, `scrolltweaks`, `shaketweaks`, `smooth-scrolling-refurbished`, `smooth-skies`, `tipper`, `tntcountdown`, `tooltip-scroll`, `vignette-tweaks` (+ shared). We have only a handful as inert catalog rows (`colorsaturation`, `crosshair`, `damagetint`, `fog`-adjacent, `motionblur`, `zoom`-adjacent); chat tabs/buttons/popups are explicitly absent on 1.8.9 [LOCAL 44 §5].
- Utility (17): `behindyou`, `bettergamma`, `betternightvision`, `crashpatch`, `custom-block-highlight`, `hitbox`, `polysprint`, `smartsearch`, `soundtweaks`, `spark`, `urchin-mod` (+ shared). We have `hitbox` as inert row only.

### 1.3 OneLauncher features (source: OneLauncher `packages/oneclient_*`, GPL-3.0-only, Rust 1.97) [WEB]

Concrete launcher gaps we lack [LOCAL 46 launcher]: account flows/store (`oneclient_auth`, `accounts.rs`), MC install/profile resolution (`download.rs`, `profile.rs`), Java discovery/provisioning (`java_store.rs`), modpack install/update/dedupe/import/export (`modpacks/{install,mrpack,update,remove,share,duplicates,unlisted}.rs`), instance/bundle/profile/session persistence (`cluster`, `cluster_bundle`, `cluster_optional_mod`, `setting_profile`, `game_session`, `java`), crash surface/updating (`crash_report.rs`, `updater.rs`, `account_prompt.rs`), OneClient bundle enablement on imported instances (`polyplus/{instances,models}.rs`). Useful changelog ideas: preserve manually dropped resource packs, legacy-version profile resolution, per-version memory presets capped at half RAM, launcher crash log, G1 concurrent `System.gc()`, duplicate mod handling, OneClient bundles on imported instances, OneConfig-aware crash dialog.

### 1.4 What we lack (delta summary)

- HUD editor UX: all of §1.1 (we have external editor only, 32-step undo, grid snap) [LOCAL 12, 46].
- Chat: tabs, search, copy/save-as-image, heads, peek, shortcuts (Chatting) [WEB] — we have none [LOCAL 46 network/UI].
- Performance: HUD FBO cache, entity/tile culling, chunk update caps, font/batch optimizations (PolyPatcher/PolyPatcher mixins) [WEB] — none implemented [LOCAL 46 performance].
- Launcher: OAuth, single instance, crash handler/minidump, apply-on-exit updater, signing, tray, deep links [LOCAL 46 launcher].

## 2. HCF teammate waypoint — full implementation spec

Goal: render Lunar `lunarclient.apollo.team.v1` teammates as beams + labels + HUD list + edge indicators, with 64-block render scan and health-coloured distance text. Builds on existing `crates/ojbs-core/src/apollo/team.rs` codec and `OjbsWorld.java` beam/label pass [LOCAL].

### 2.1 Data model (Rust)

Files to edit/add:

- `crates/ojbs-core/src/apollo/team.rs` (existing): add
  - `pub struct TeamState { pub members: Vec<TeamMemberState>, pub revision: u64 }`
  - `pub struct TeamMemberState { pub player_uuid: String, pub display_name: String, pub marker_color: u32, pub last_location: Option<Location>, pub last_health: f32, pub last_max_health: f32 }`
  - `impl TeamState { pub fn apply_update(&mut self, msg: UpdateTeamMembers); pub fn reset(&mut self); pub fn hud_rows(&self) -> Vec<String>; pub fn teammate_color(&self, uuid: &str, health: f32, max_health: f32) -> u32; }`
  - `pub fn health_color(base: u32, health: f32, max: f32) -> u32` (base if health >= 0.6*max; yellow 0xFFE0A458 if >=0.3; red 0xFFE86A6A below).
- `crates/ojbs-core/src/modules.rs`: promote `teamview` row from `lunar_mod(...)` to an implemented `ModuleDef`:
  - id `teamview`, name `Team View`, category `Category::Hud`, default_enabled `true`, default_anchor `BottomRight`, dx 24, dy 160, implemented `true`, lunar_id `teamview`, default_options:
    `[("enabled","true"),("showBeams","true"),("showHud","true"),("showDistance","true"),("showHealthColor","true"),("renderDistance","64"),("maxTeammates","16"),("beamThroughBlocks","false")]`.
- `crates/ojbs-core/src/apollo.rs` (dispatcher): route `TeamMessage::Update`/`Reset` into `TeamState` (add field to app state) and call bridge push.

### 2.2 Bridge (agent -> Java helper)

- `crates/ojbs-agent/src/apollo_client.rs` (existing Apollo receive path): on `TeamMessage::Update`, build rows `"uuid|name|colorHex"` and call `ojbs.ingame.Boot.setTeamMembers(String[])`; on Reset call `Boot.clearTeam()`. Add `Boot.setTeamMemberHealth(uuid, health, maxHealth)` optional.
- Java `OjbsHelper.java`: add
  - `public static void setTeamMembers(String[] rows)` (stores `teamUuids[]`, `teamNames[]`, `teamColors[]`, `teamCount`, bumps revision)
  - `public static void clearTeam()`
  - `public static int getTeamMemberCount()`, `getTeamMember(int index)` returning `"name 42m"` (already used by `OjbsScreen` Apollo tab [LOCAL]) extended to `"name 42m HP 16/20"`.
  - `public static boolean isTeammate(String uuid)`, `public static int getTeammateColor(String uuid, float health, float maxHealth)`.

### 2.3 In-world render (Java `OjbsWorld.java`)

- Add static team maps: `teamUuids`/`teamNames`/`teamColors` arrays (cap 64) + `teamCount`, plus `setTeamMembers`/`clearTeam`/`isTeammate` methods.
- Add `renderTeamWaypoints(ave mc)` called inside `drawWorld` after `renderWaypoints`, gated by `teamCount > 0`:
  - Read `mc.f.f` player list; for each entity, `uuid = uuidOf(e)`; if not teammate skip.
  - Compute interpolated position `px,py,pz`; local player position from `info.g`; distance `d = sqrt(dx*dx+dy*dy+dz*dz)`; if `d > 64.0` skip.
  - Queue beam: `setBeam(floor(px), floor(py), floor(pz), color, false, currentDimension)` (reuse existing beam arrays).
  - Queue label: `setLabel(name, px, py+2.2, pz, color, true, dimension)` (distance appended by existing label pass).
  - Color = `OjbsHelper.getTeammateColor(uuid, health, maxHealth)` where health read via reflection `e.aS()`? Use `e.aO()`? We'll name `health()` reflection helper; if unavailable fall back to base color.
- Edge-of-screen indicators are HUD-side (§2.4), not world pass.

### 2.4 HUD list + edge indicators (Rust `ojbs-hud`)

- New `crates/ojbs-hud/src/modules/teamview.rs`: renders panel (name, distance, health bar, color) using `TeamState::hud_rows()`; updates every frame from shared state.
- Edge indicators: in render pass, for each teammate projected position, if projected point outside viewport, draw arrow on viewport edge pointing toward it with distance text; clamp to 8 px inset.
- `TeamState` pushed from agent via existing shared-memory/state channel used for other HUD modules.

### 2.5 Config options

Already listed in §2.1 modules.rs row; also expose in `OjbsScreen` Apollo/Team section (existing `getTeamMember` path) and HUD editor options panel.

## 3. HUD editor UX upgrades from OneConfig

Target: port selected OneConfig editor features into `java/ojbs-helper/src/OjbsScreen.java` (in-game HUD editor mode) and `OjbsHelper.java` bridge, keeping external `ojbs-hud` editor as fallback. Concrete widgets and state:

### 3.1 New state fields in `OjbsScreen`

- `hudEditMode` (bool), `hudSelected` (`int[]` selected module indices, cap 64), `hudSelectCount`.
- `hudUndoStack`/`hudRedoStack` (`String[]` of serialized snapshots, cap 50), `hudUndoDepth`, `hudRedoDepth`.
- `hudSnapGuideX`, `hudSnapGuideY` (int, -1 when none), `hudGridVisible`, `hudSnapEnabled`.
- `hudDragActive`, `hudDragStartX/Y`, `hudDragDeltaX/Y`, `hudScaleDrag` (bool), `hudDragThreshold = 3`.
- `hudSearchQuery`, `hudProfileName`, `hudPresetIndex`.

### 3.2 New helpers in `OjbsHelper`

- HUD table snapshot (mirror mod table): `getHudModuleCount()`, `getHudModuleId/Name/Enabled/Anchor/Dx/Dy/Scale(int index)`, `setHudModulePosition(id, anchor, dx, dy)`, `setHudModuleScale(id, scale)`, `setHudModuleEnabled(id, bool)`.
- Undo: `pushHudSnapshot()`, `undoHud()`, `redoHud()`, `resetHudModule(id)`.
- Profiles: `getHudProfileCount/Name`, `switchHudProfile(name)`, `createHudProfile(name)`, `deleteHudProfile(name)`, `exportHudProfile(path)`, `importHudProfile(path)`, `applyHudPreset(name)` (names: Default, Arena PvP, Hypixel Skyblock, UHC).
- Search: reuse existing `searchQuery` filtering in HUD mode.

### 3.3 Widget spec

- Handles: two 8x8 squares at top-right (gear = options, X = hide); hit padding 8 px; drag threshold 3 px; scale handle rounds to 0.01 and clamps per element (default 0.25..5.0).
- Snap: center threshold 5.0, edge threshold 2.0; draw guide lines when within threshold; model value stays unsnapped until commit (one undo step per drag).
- Multi-select: Ctrl+LMB toggles; group drag moves all selected by same delta; one undo group per gesture.
- Undo/redo: Ctrl+Z / Ctrl+Y, cap 50, burst coalescing 700 ms (NUDGE_BURST_MS) for repeated nudges.
- Numeric inspector: anchor dropdown, dx/dy fields, scale slider, background/textShadow toggles, generic options rows, per-option reset icon.
- Search + category chips: filter by id/name; chips All/New/Hud/Server/Mechanic/Dev (derive from Category).
- Profiles: sidebar list, cap 8, clone-on-create, import/export buttons, preset dropdown.
- Per-element reset: RMB runs `resetToClosest` (nearest anchor); `R` resets selected position; `Delete` disables selected.

### 3.4 Where to wire

- `OjbsScreen.drawBody()`: add `TAB_HUD_EDITOR` branch calling `drawHudEditor()` (canvas + handles + inspector).
- `OjbsScreen` input handlers: mouse drag/scale, Ctrl multi-select, RMB snap, keyboard undo/redo/nudge/reset/search.
- `OjbsHelper`: HUD table + undo + profile methods above; persist through existing atomic config write (`config.rs`).

## 4. Extra modules beyond Lunar and OneClient (20+)

Each row: `id | category | description | options (type=default) | work`. Categories: Hud/Gameplay/Misc. Types: bool/int/float/str/color/enum. Work: HUD-only (Rust overlay, state exists), hook (Java agent/game hook needed), agent (protocol/Apollo or network).

1. `keystrokes-advanced | Hud | Keystrokes with CPS, fade, custom rows/cols, mouse trail | rows=int:4, cols=int:4, fade=bool:true, mouseTrail=bool:false, colors=color | HUD-only (extend keystrokes module)`.
2. `combo-counter | Hud | Hits within a time window + combo display | windowMs=int:2000, minCombo=int:2, color=color | hook (attack events already in reach module)`.
3. `reach-display-advanced | Hud | Last hit reach with color tiers and history | history=int:5, tierGreen=float:2.8, tierYellow=float:3.0 | HUD-only (reach module exists)`.
4. `saturation-bar | Hud | Saturation/food bar with numeric | showNumbers=bool:true, color=color | HUD-only (saturation module exists)`.
5. `item-counter-advanced | Hud | Held item name/stack/durability/total inventory count | showDurability=bool:true, showTotal=bool:false | HUD-only (item_counter exists)`.
6. `velocity-meter | Hud | Speed in b/s with graph history | graph=bool:false, units=enum:b/s, color=color | HUD-only (velocity exists)`.
7. `zoom-smooth | Gameplay | Smooth zoom with scroll sensitivity and mouse sensitivity adjust | amount=float:4.0, smooth=bool:true, scroll=bool:true, sens=float:0.5 | hook (camera FOV)`.
8. `freelook | Gameplay | Free camera without rotating player | toggle=bool:false, sensitivity=float:1.0 | hook (camera)`.
9. `snaplook | Gameplay | Hold-to-look camera | keybind=key, returnOnRelease=bool:true | hook (camera)`.
10. `togglesprint-sneak | Gameplay | Toggle sprint/sneak | sprint=bool:true, sneak=bool:false, flash=bool:true | hook (input)`.
11. `inventory-move | Gameplay | Move in inventories | enabled=bool:true | hook (input)`.
12. `auto-tool | Gameplay | Auto select best tool | enabled=bool:true, preferSilk=bool:false | hook (inventory)`.
13. `fast-place | Gameplay | Faster block placement | delayMs=int:0, blocksOnly=bool:true | hook (input)`.
14. `no-jump-delay | Gameplay | Remove jump delay | enabled=bool:true | hook (movement)`.
15. `safe-walk | Gameplay | Prevent walking off edges | enabled=bool:false | hook (movement)`.
16. `name-protect | Misc | Hide/replace own name and skin | mode=enum:self, replacement=str:Player | hook (chat/nametag) + agent`.
17. `anti-bot | Misc | Filter tab-list bots for ESP/aura | enabled=bool:true, tabCheck=bool:true | hook (player list)`.
18. `custom-crosshair | Hud | Custom crosshair style/color/size | style=enum:default, color=color, size=float:1.0, gap=float:2.0 | HUD-only (overlay draw)`.
19. `hitbox-overlay | Hud | Show entity hitboxes (F3+B style) | enabled=bool:false, color=color, lineWidth=float:1.0 | hook (render)`.
20. `block-outline | Hud | Customize block outline color/width | color=color, width=float:1.0, depth=bool:true | hook (render)`.
21. `fullbright | Gameplay | Gamma/fullbright toggle | mode=enum:gamma, value=float:10.0 | hook (lightmap)`.
22. `time-changer | Gameplay | Fixed time of day | time=int:6000, enabled=bool:false | hook (world)`.
23. `weather-changer | Gameplay | Fixed weather | weather=enum:clear, enabled=bool:false | hook (world)`.
24. `chat-filter | Misc | Filter/mute chat by regex/substring | patterns=str:, mute=bool:false, highlight=bool:true | HUD-only (chat state)`.
25. `auto-reconnect | Misc | Auto reconnect after disconnect | delaySec=int:5, maxAttempts=int:10 | agent (connection)`.
26. `fps-limiter-menu | Gameplay | Menu/unfocused FPS limit | menuFps=int:60, unfocusedFps=int:30, unfocusedSound=bool:true | hook (display)`.
27. `motion-blur | Gameplay | Screen motion blur | strength=float:0.5, samples=int:8 | hook (post-process, L)`.
28. `breadcrumbs | Hud | Trail of recent positions | length=int:50, color=color, fade=bool:true | HUD-only (position history)`.
29. `jump-circle | Hud | Circle on jump landing | enabled=bool:false, color=color, radius=float:1.0 | hook (render)`.
30. `attack-effect | Hud | Particle/effect on attack | enabled=bool:false, type=enum:critical | hook (render)`.

(Prioritize first 12 for feasibility with current hooks; motion-blur/post-process last.)

## 5. Prioritized 10-step build order

1. **TeamState + teamview module row** (S) — deps: `apollo/team.rs`, `modules.rs`. Add structs/state/promote row.
2. **Agent bridge + OjbsHelper team getters** (M) — deps: 1, `apollo_client.rs`, `OjbsHelper.java`. Push team members, health.
3. **OjbsWorld team beam/label pass** (M) — deps: 2, `OjbsWorld.java`. 64-block scan, color, labels.
4. **HUD editor state + multi-select/undo** (M) — deps: 3 none; `OjbsScreen.java`, `OjbsHelper.java`. Fields, stacks, Ctrl multi-select, Ctrl+Z/Y.
5. **Drag-snap anchors + handles** (M) — deps: 4. 8x8 handles, snap guides, threshold, RMB reset.
6. **Profiles/presets/import-export** (M) — deps: 4. Sidebar, cap 8, import/export, preset dropdown.
7. **Search + categories + numeric inspector + per-element reset** (S) — deps: 4-5. Search field, chips, inspector, reset.
8. **Extra modules batch 1 (HUD-only 1-6, 18, 28)** (S) — deps: modules.rs registry + HUD renderer. Add rows + draw paths.
9. **Extra modules batch 2 (hooks 7-15, 20-22, 26)** (L) — deps: agent hooks. Input/camera/movement/lightmap.
10. **Edge indicators + health color + polish** (M) — deps: 3, team state. Screen-edge arrows, health tiers, config options, tests.

Effort legend: S = 1-2 days, M = 3-5 days, L = 1-2 weeks. Dependencies are sequential within a batch; batches 8 and 9 can run in parallel after 7.

## Scratch

Scratch root: `%TEMP%\swarm\oneclient\` (create as needed; no files written there by this spec). All clones remain under `%TEMP%\swarm\web`.

## Summary

- Mined OneConfig HUD editor UX, OneClient bundle inventory (102 entries), OneLauncher (Rust) features; we lack editor UX, chat tabs, perf culling, launcher OAuth/single-instance.
- Specified HCF teammate waypoint end-to-end: `TeamState`, `teamview` module row, agent bridge, `OjbsWorld` 64-block beam/label pass, HUD list, edge indicators, health color, config options.
- Specified HUD editor upgrades: drag-snap, multi-select, undo/redo 50, profiles import/export, search, presets, per-element reset; exact `OjbsScreen`/`OjbsHelper` additions.
- Listed 30 extra modules with ids, categories, options, work type; prioritized feasible HUD-only first.
- Provided 10-step build order with S/M/L effort and dependencies.