# 89 — OSS 1.8.9 client/module intel sweep (web-intel agent 2)

**Date:** 2026-12-18. **Scope:** public GitHub only. **Baseline:** `research/54-web-harvest-lunar-one.md`
and `research/18-oss-harvest.md` (both 2026-12-18). **Writes:** this file only.

**Method:** GitHub REST repository search, git-tree API, raw files, and `commits.atom` / `releases.atom`
feeds. No repository was cloned, and no downloaded binary was executed. `%TEMP%\swarm\intel2` was prepared
as the working directory but the sweep needed no local downloads. Search was unauthenticated, so GitHub
code search was unavailable (401); module lists come from trees and raw registries, not code search.

**Evidence tags:** `[WEB]` = read this sweep from the listed GitHub URL/file; `[INFERRED]` = deduction
from names, paths, or counts; `no-data` = nothing found. Stars, push dates and release tags move, so
re-check before acting.

**License shorthand:** **port** = practical source to study/adapt; **notice** = permissive, keep
copyright/license; **copyleft** = do not merge into a closed distributed build unless its terms are
accepted; **reference** = read ideas/facts only (no license, or third-party ownership dominates).

---

## 0. Headline

- **Two active Rust 1.8.9 clients are now OSS:** `makoclient/makoclient` (still shipping, now with a
  v774 client crate beside the 1.8.9 base) and `lettingtimetell/aero-client` (1.8.9 + 1.7.10 in Rust,
  `mc-rs`, 76 mod declarations, GPL-3.0). `grizzlyclient` advertises a native Rust/Vulkan 1.8.9 client
  but publishes only an issue tracker.
- **New 1.8.9 OSS since the last harvest:** `sebyaka864/corvid-client` (MIT, Forge 1.8.9 on Java 25),
  `x7/wraith` (C/C++ injectable, no license), `ycftbwc/SlipperSteve` (native C++20 1.8.9, no license),
  and `naczo5/aoko-client` (C++ injector + C#/ImGui GUI, GPL-3.0).
- **OneClient is current:** OneLauncher shipped **OneClient 2.16.0** on 2026-12-18; OneConfig is now a
  **1.8.9 Ornithe** target as well as Fabric 1.21+/26.x, and its HUD API is the most complete public HUD
  editor model found.
- **FDPClient remains the live LiquidBounce legacy fork:** 363 module `.kt` files and a Svelte 5
  `nextgen-theme` HUD/ClickGUI. LiquidBounce itself is nextgen (v0.43.0), not 1.8.9.
- **Rust 1.8.9 is rare.** `Ruthenium` and `Eternal Client` are Rust + Vulkan but target 26.3 / 26.4,
  not 1.8.9; they are architecture references only.
- **Prestige has no official OSS 1.8.9 source.** Search found download shells and one decompiled
  1.21.11 tree, which is neither official nor 1.8.9.

---

## 1. Status board

All rows `[WEB]` from the repo's atom feed / tree / README on 2026-12-18 unless marked otherwise.
"1.8.9" says whether the repo is actually a 1.8.9 client/mod.

| Repo | 1.8.9 role | Latest commit | Latest release | License | Activity |
|---|---|---|---|---|---|
| `Polyfrost/OneConfig` | 1.8.9 Ornithe config/HUD library | 2026-12-18 | `v1.6.2+post.1` (2026-11-09) | LGPL-3.0 + Additional Terms | active |
| `Polyfrost/OneLauncher` | OneClient launcher | 2026-12-18 | `OneClient 2.16.0` (2026-12-18) | GPL-3.0 (per `research/54`) | active |
| `Polyfrost/DataStorageV2` | OneClient 1.8.9 bundle manifests | 2026-12-18 | none | GPL-3.0 | active |
| `Polyfrost/Legacy-Starlight` | 1.8.9 Ornithe lighting engine | 2026-11-24 | `1.0.0` (2026-11-24) | GPL-3.0 | active |
| `makoclient/makoclient` | Rust 1.8.9 engine/client | 2026-12-18 | `0.1.31` (2026-12-15) | GPL-3.0 | very active |
| `lettingtimetell/aero-client` | Rust 1.8.9 + 1.7.10 client | 2026-12-18 | `Aero Client 1.2.0 Beta` (2026-12-18) | GPL-3.0 | very active |
| `sebyaka864/corvid-client` | Java Forge 1.8.9 (modern189) | 2026-12-18 | `Corvid 0.11.127` (2026-12-18) | MIT | very active |
| `lukalul/luka-client` | Java 1.8.9 / 1.7.10 client | 2026-12-17 | `luka 3.2.0` (2026-12-17) | GPL-3.0; Vulkan repo AGPL-3.0 | very active |
| `SkidderMC/FDPClient` | Kotlin Forge 1.8.9 (LiquidBounce fork) | 2026-12-18 | `RELEASE B18` (2026-11-21) | GPL-3.0 | very active |
| `CCBlueX/LiquidBounce` | nextgen, not 1.8.9 | 2026-12-17 | `v0.43.0` (2026-11-20) | GPL-3.0 | active |
| `liquidbounceplusreborn/LiquidbouncePlus-Reborn` | legacy 1.8.9 fork | 2024-11-22 | `bidk` (2023-11-20) | GPL-3.0 | stale |
| `evaan/ApeClient` | 1.8.9 external-GUI base | 2020-11-08 | `First Release` (2020-10-26) | GPL-3.0 | archived |
| `LeWarpy/AxolotlClient` | 1.8.9 launcher/client (old) | 2022-04-07 | `1.4.0` (2022-03-28) | MIT | archived |
| `WizClient/WizClient-1.8.9-Version` | 1.8.9 client base | 2022-08-20 | none | MIT | archived |
| `kami-blue/client` | 1.12.2 framework | 2021-04-21 | `2.04.21-3c581c22b` (2021-04-21) | LGPL-3.0 | archived |
| `x7/wraith` | C/C++ injectable 1.7.10/1.8.9 | 2026-12-18 | `Latest build` (2026-12-18) | **no license file** | active |
| `ycftbwc/SlipperSteve` | native C++20 1.8.9 (Linux/Wayland) | 2026-12-18 | none | **no license file** | active |
| `naczo5/aoko-client` | C++ injector for Lunar 1.8.9 + C# GUI | 2026-12-16 | `aoko v12.0` (2026-11-07) | GPL-3.0 | active |
| `grizzlyclient/grizzly-issues` | native Rust/Vulkan 1.8.9 client tracker | 2026-12-16 | none | none (issues only) | no source |
| `6a0/Ruthenium` | Rust + Vulkan, **26.3 not 1.8.9** | 2026-12-18 | none | NOASSERTION | active |
| `EternalCoder454/Eternal-Client` | Rust + Vulkan, **26.4 not 1.8.9** | 2026-12-18 | `Eternal Client 0.1.20` (2026-12-18) | GPL-3.0 | very active |
| `Kibrel/Kibrel-s-PVP-Client` | AxolotlClient 3.0.6+1.8.9 fork | 2026-12-06 | none | NOASSERTION | active-ish |

---

## 2. Per-repo notes

### 2.1 OneClient / Polyfrost

#### `Polyfrost/OneConfig`
- URL: https://github.com/Polyfrost/OneConfig
- Latest commit 2026-12-18: `feat(ui): add public effect and item catalogs (#1594)` `[WEB]`.
- Latest release `v1.6.2+post.1`, 2026-11-09 `[WEB]`.
- License: LGPL-3.0 **plus Additional Terms v1.0** (`LICENSE`, README) `[WEB]`. Treat as copyleft with
  extra restrictions, not plain LGPL.
- 1.8.9 status: README lists **Minecraft 1.8.9 on Ornithe** alongside Fabric 1.21.1/1.21.11/26.1–26.4;
  build example uses `:minecraft:1.8.9-ornithe:build` `[WEB]`.
- What is new / worth taking: a real HUD API and HUD editor, not just a settings screen. Paths:
  - `modules/hud/src/main/kotlin/org/polyfrost/oneconfig/api/hud/v1/HudManager.kt`
  - `.../HudStyle.kt`, `HudGroups.kt`, `HudClickRegions.kt`, `HudBackgroundMerge.kt`,
    `HudCloning.kt`, `HudPresets.kt`, `HudPreview.kt`, `HudResize.kt`, `HudViewport.kt`,
    `HudSuppression.kt`, `ExternalPlacement.kt`, `LegacyHudMarker.kt`, `TextHud.kt`, `HudFonts.kt`
  - `minecraft/src/main/kotlin/org/polyfrost/oneconfig/internal/ui/compose/impls/HudEditorUIScreen.kt`
    and `OneConfigUIScreen.kt` (Compose-based editor)
  - `minecraft/src/main/kotlin/org/polyfrost/oneconfig/internal/ui/hud/LegacyHudRenderer.kt` and
    `CompatOverlayRenderer.kt`
  - `minecraft/src/main/kotlin/org/polyfrost/oneconfig/api/ui/v1/platform/HudFrameHooks.kt`,
    `VanillaHud.kt`, `OneConfigComposeScreen.kt`
  - `minecraft/src/main/java/org/polyfrost/oneconfig/internal/mixin/render/Mixin_HudFrameState.java`,
    `Mixin_VanillaHudFootprint*.java`, `Mixin_HudRenderEvent.java`, `Mixin_HudPrepareEvent.java`
  - tests: `modules/hud/src/test/java/.../HudBackgroundMergeTest.java`, `HudCompatRegressionTest.java`,
    `HudDeletionPersistenceTest.java`, `HudCompatRestartTest.java`
- Port note: the HUD editor interaction model (drag, resize, group, clone, preset, suppression,
  background merge, click regions) maps directly to `research/82-hud-editor-parity-matrix.md`. Keep it
  isolated and write our own implementation unless the Additional Terms are accepted.

#### `Polyfrost/OneLauncher`
- URL: https://github.com/Polyfrost/OneLauncher
- Latest commit 2026-12-18: `fix: name the page the back button goes to after going back` `[WEB]`.
- Release `OneClient 2.16.0` on 2026-12-18; previous: 2.15.0 (2026-12-13), 2.14.1 (2026-12-05),
  2.14.0 (2026-11-30) `[WEB]`. OneClient ships roughly weekly.
- License GPL-3.0 (recorded in `research/54`).
- Paths worth reading: `packages/oneclient_app/src/view/app/settings/*` (accounts, appearance,
  changelog, java, language, launcher, minecraft, storage), `packages/oneclient_app/src/layout/settings_shell.rs`,
  `packages/oneclient_app/src/components/{cluster_menu,context_menu,filter_menu,screenshot_viewer}.rs`,
  `packages/oneclient_core/src/settings`.
- Why: the settings information architecture and profile/screenshot flows are the closest public
  equivalent to our launcher parity matrix (`research/85-launcher-parity-matrix.md`).

#### `Polyfrost/DataStorageV2`
- URL: https://github.com/Polyfrost/DataStorageV2
- Latest commit 2026-12-18: `chore(update-bundles)` `[WEB]`.
- License GPL-3.0. Root of interest: `data/oneclient/bundles/.mrpacks/1.8.9-ornithe/`.
- `research/54` already enumerated the 102 bundle entries / 84 unique entries. Re-pull the manifests
  when doing the next OneClient parity pass; they change without a release.

### 2.2 Rust 1.8.9 clients (highest-value new code)

#### `makoclient/makoclient`
- URL: https://github.com/makoclient/makoclient
- Latest commit 2026-12-18 (merge of `feat/1211-break-place`); release `0.1.31` 2026-12-15 `[WEB]`.
- License GPL-3.0. 8 stars, but star count is a poor signal here; the tree is 7,661 entries.
- README `[WEB]`: 61 built-in mods, protocol 47, 1,400+ differential scenes against real 1.8.9,
  Grim anticheat harness, Peakstone WASM mod sandbox, integrated server.
- New / notable `[INFERRED from paths]`: `crates/mako-client-v774/` with `v774_hud.rs`,
  `v774_hud_mods.rs`, `v774_options.rs`, `v774_pack_screen.rs`, `v774_server_hud.rs`,
  `v774_server_screens.rs` implies a second protocol target (v774 = 1.21.4) sharing the HUD layer
  with 1.8.9. README still brands the product as 1.8.9 `[WEB]`.
- Exact paths worth reading:
  - `crates/mako-mods/src/catalog.rs` — `BUILTIN` registry, `ModInfo`, `SettingDef`, `SettingKind`,
    `STYLE_KEYS`, categories. ~64 `ModInfo` literals; README says 61 player mods `[WEB]`.
  - `crates/mako-mods/src/config.rs` — `ModConfig`, `Placement`, `SettingValue`, theme/wallpaper.
  - `crates/mako-mods/src/features.rs` — server-controlled feature switches (`ServerPolicy`).
  - `crates/mako-client-base/src/hud_mods.rs` (2,256 lines) and `hud.rs` — HUD element drawing.
  - `crates/mako-client-base/src/widgets.rs`, `menu_theme.rs`, `mods.rs` (690 lines),
    `unicode_font.rs`, `font.rs`.
  - `crates/mako-client/src/mod_menu.rs` plus `mod_menu/{locker,profiles,settings_search,shop,peakstone}.rs`.
  - `crates/mako-client-v774/src/v774_hud.rs`, `v774_hud_mods.rs`, `v774_options.rs`.
  - `crates/mako-difftest/` for the 1.8.9 differential harness.
- Module names verified in `catalog.rs` include Keystrokes, CPS, FPS, Armor status, Potion status,
  Coordinates, Toggle sprint, Freelook, Ping, Direction, Custom crosshair, Zoom, Creative fly boost,
  Item counter, Playtime, Day counter, Stopwatch, Combo counter, Health indicator, Block info,
  Cooldowns, Clock, Pack display, Server address, Memory, Toggle sneak, Hurt cam, Block outline,
  FOV changer, Hit colour, Nick hider, Nametag, Glint color, Motion blur, Particle changer, Menu blur,
  Speedometer, Saturation, Compass, Inventory HUD, Paper doll, Low fire, View model `[WEB]` (list
  truncated; read the file for all entries).
- Port note: the cleanest Rust expression of a mod registry + per-mod settings + HUD placement we have.
  GPL-3.0 means concepts/architecture only unless we accept copyleft.

#### `lettingtimetell/aero-client` (`mc-rs`)
- URL: https://github.com/lettingtimetell/aero-client
- Latest commit 2026-12-18: `Release 1.2.0 Beta: 60 TPS PvP Mode; slim arms, quick respawn, XP orb...`;
  release `Aero Client 1.2.0 Beta` 2026-12-18 `[WEB]`.
- License GPL-3.0 `[WEB]`. 2,784 tree entries. Rust + wgpu/winit, Vulkan or D3D12.
- 1.8.9 status: yes, protocol 47, multiplayer-only, plus a 1.7.10 mode (protocol 5) `[WEB]`.
- Features `[WEB]`: mod menu with search/profiles/pins, 60 TPS PvP mode, Bed Wars build height and
  resource HUDs, item renderer (custom item textures), TAA/FXAA, SSAO, anisotropic filtering, motion
  blur, menu blur, volumetric clouds, optional shaders, replay mods, Spotify, Discord presence.
- Module count: 76 `pub mod` declarations in `mc-rs/crates/mc-mods/src/mods/mod.rs` `[WEB]` count.
- Exact paths:
  - `mc-rs/crates/mc-mods/src/mods/mod.rs` and `mc-rs/crates/mc-mods/src/catalog.rs`
  - `mc-rs/crates/mc-client/src/app/mods/*.rs` (one implementation file per mod; `m1_hud.rs` through
    `m9_waypoints.rs` group the menu, `nw_*` files are vanilla-window tweaks)
  - `mc-rs/crates/mc-ui/src/modhud/` and `modhud/elements/`
  - `mc-rs/crates/mc-ui/src/widget/fractional/` (fractional layout units)
  - `mc-rs/crates/mc-ui/src/screens/modmenu/`, `screens/options/`, `screens/chat/`, `screens/replay/`
  - `mc-rs/crates/mc-client/src/app/config.rs`
- Port note: the fractional widget layout and per-mod file layout are directly reusable ideas for our
  HUD editor. GPL-3.0, same copyleft caveat.

#### Rust 1.8.9, no source: `grizzlyclient`
- `grizzlyclient/grizzly-issues` (https://github.com/grizzlyclient/grizzly-issues) is the official
  issue tracker for "Grizzly Client (Native Rust and Vulkan Minecraft 1.8.9 PvP Client)" `[WEB]`.
- No source repository was found in search. Treat as closed source; only feature-request titles are
  readable. `no-data` for code.

#### Modern Rust clients (not 1.8.9; architecture only)
- `6a0/Ruthenium` (https://github.com/6a0/Ruthenium): Rust + Vulkan, **targeting 26.3**, NOASSERTION
  `[WEB]`. Useful paths: `crates/ruthenium-mods/src/module.rs`, `modules.rs`,
  `crates/ruthenium-ui/src/hud/container/`, `crates/ruthenium/src/menu/mods`. Its module/HUD trait
  split is a good modern Rust design reference, but the 1.8.9 hooks do not transfer.
- `EternalCoder454/Eternal-Client` (https://github.com/EternalCoder454/Eternal-Client): Rust + Vulkan
  for **26.4**, GPL-3.0, release 0.1.20 on 2026-12-18 `[WEB]`. Paths: `eternal-client-core/src/ui/hud.rs`,
  `eternal-gui/src`, `plugins/example-hud/src`, `eternal-render/src/renderer/pipelines/menu_overlay`.
  Multi-version protocol translation and Vulkan pipeline organisation are the interesting parts;
  it is not a 1.8.9 client.

### 2.3 Java 1.8.9 clients

#### `lukalul/luka-client`
- URL: https://github.com/lukalul/luka-client
- Latest commit 2026-12-17: `luka 3.2.0: Change skin, desktop and mic sound in replays, hitbox cho...`;
  release `luka 3.2.0` 2026-12-17 (3.1.3 on 2026-12-16, 3.1.2/3.1.1 on 2026-12-15) `[WEB]`.
- License GPL-3.0; Vulkan renderer lives in `lukalul/luka-vulkan` under AGPL-3.0 `[WEB]`.
- 1.8.9 and 1.7.10, Windows/Linux `[WEB]`. 3,412 tree entries.
- Feature modules: 57 `add(new ...)` registrations in
  `cbui-ornithe/src/main/java/dev/cbui/feature/Features.java` `[WEB count, INFERRED module count]`.
  Registered modules include Saturation, Look Around, View Angle, Hotbar Wheel, Better Hurt Cam,
  Steady Cam, Hurt Tint, Sky Horizon, World Effects, View Overlays, Particles, Glint 1.7, Ground Items,
  Held Item, Level Digits, Block Overlay, Break Progress, Sky Clock, Custom Weather, Fog Control,
  Sound Mixer, Fuse Timer, Labels, Hitboxes, Crosshair, Old Animations, No Glint, Raw Input, Shot Chat,
  Crash Guard, Staff Mode, Server Features, Leave Guard, Center Inventory, Zoom, Auto Reconnect,
  FPS Profiler, Fullbright, Chat, Chat Macros, Instant Replay, Nick Hider, Tab List, Luka Online,
  Hide Blocks, Discord Status, Snap Tap, Snap Look, Render Scale, Colour Correction, Screen Tweaks `[WEB]`.
- Exact paths worth reading:
  - `cbui-ornithe/src/main/java/dev/cbui/feature/Features.java` (registry)
  - `cbui-ornithe/src/main/java/dev/cbui/feature/crashguard/{CrashGuardModule,CrashRecovery,GlRescue,PasteSites,RecoveryScreen}.java`
  - `cbui-ornithe/src/main/java/dev/cbui/feature/{shotchat,instantreplay,snaptap,snaplook,hotbarwheel,renderscale}/`
  - `cbui-ornithe/src/main/java/dev/cbui/config/{LunarImport,StylePresets,PerfOptions,OptimalPreset,LowLatency,Migrations}.java`
  - `cbui-ornithe/src/main/java/dev/cbui/hud/`, `.../gui/`, `.../font/`
  - `luka-1.21.11/src/main/java/dev/luka/{module,setting,gui,config}/` for the multiversion abstraction
- Port note: `LunarImport.java` is a direct read for our Lunar config import, and the crash-guard
  package is a complete "recover instead of closing" flow. GPL-3.0.

#### `sebyaka864/corvid-client`
- URL: https://github.com/sebyaka864/corvid-client
- Latest commit/release: 2026-12-18, `Corvid 0.11.127` (0.11.124–0.11.127 all on 2026-12-18) `[WEB]`.
- License MIT `[WEB]`; 280 tree entries; Forge 1.8.9 on modern189 (Java 25) with a Rust launcher `[WEB]`.
- Module registry: `mod/src/corvid/Modules.java` (202 lines) has 94 `new` occurrences `[WEB count;
  INFERRED: includes HUD/theme/style singletons, not only toggle modules]`.
- HUD modules named in the imports: ArmorHud, CustomTextHud, ClockHud, ComboHud, CompassHud,
  CoordinatesHud, CpsHud, DayHud, FpsHud, InventoryHud, ItemCounterHud, KeystrokesHud, MemoryHud,
  PackHud, PingHud, PlayerCountHud, PotionHud, ReachHud, SaturationHud, ServerHud, SessionHud,
  SpeedHud, StopwatchHud `[WEB]`.
- Feature modules named: BossBar, Cape, OptiFineCape, HdFont, OldAnimations, RoundedChat, Chat,
  ChatAnimations, Scoreboard, TabList, BlockOutline, ChatCopy, ChatFilter, BackgroundFps,
  DurabilityWarning, Fog, FoodTooltip, Friends, HitSounds, OwnNametag, Reconnect, SoundFilter,
  ChatMentions, ChatTimestamps, ChatToggle, CleanScreen, CompactChat, Crosshair, DamageTint,
  DurabilityTooltip, Fullbright, HitParticles, MenuBlur, MotionBlur, NickHider, ShareCoordinates,
  StaticFov, DynamicLights, TimeChanger, TntTimer, ToggleSprint, Waypoints, Zoom `[WEB]`.
- Exact paths: `mod/src/corvid/Modules.java`, `HudOverlay.java`, `HudCache.java`, `HudStyle.java`,
  `HudModule.java`, `LinesHud.java`, `TextHud.java`, `Config.java`, `Module.java`, `Setting.java`,
  `mod/src/corvid/feature/*`, `mod/src/corvid/hud/*`, `mod/src/corvid/gui/*`,
  `mod/src/corvid/core/ScreenTransformer.java`.
- Why it ranks high: **MIT** is the cleanest license among the active 1.8.9 clients, and the HUD
  cache/overlay split is small enough to read end to end.

#### `SkidderMC/FDPClient`
- URL: https://github.com/SkidderMC/FDPClient
- Latest commit 2026-12-18: `test(clickgui): guard legacy Chromium search normalization`;
  release `RELEASE B18` 2026-11-21 (B17 2026-06-24, B16 2025-12-02) `[WEB]`.
- License GPL-3.0, with the README caveat that some bundled third-party code is not covered `[WEB]`.
- 1.8.9 Forge, mixin-based; README also documents injecting into official Lunar 1.8.9 with ZAVZ
  (`fdpclient-inject-<version>.jar`, `docs/LUNAR.md`) `[WEB]`.
- Module count: 363 `.kt` files under `features/module/modules/` `[WEB tree count]`. Sample paths
  verified in `modules/client/` and `modules/combat/` (Animations, AntiBot, AutoConfig, BetterTitle,
  BrandSpoofer, ChatControl, ClickGUIModule, DiscordRPC, GameDetector, HUDModule, HudDesigner,
  HideAppearance, IRCModule, Rotations, SnakeGame, SpotifyModule, TabGUIModule, TargetFocus,
  TargetModule, Teams, Wings; combat: AiAim, Aimbot, AntiAim, ArmorFilter, ArmorSwap, AutoArmor,
  AutoBlock, AutoBow, AutoClicker, AutoDodge, AutoProjectile, AutoRod, AutoShoot, AutoTrap,
  AutoWeapon, Backtrack, BlockIn, BlockTrap, CornerTrap, Criticals, EasyPearl, FakeLag, FastBow,
  FightBot, ForwardTrack, GommeMode, HitBox, HitSelect, Ignite, InfiniteAura, KBDisplacement,
  KeepSprint, KillAura, LagRange, NoMissCooldown, PerfectHit...) `[WEB]`.
- Exact paths:
  - `src/main/java/net/ccbluex/liquidbounce/features/module/Module.kt`, `Category.kt`,
    `ModuleBind.kt`, `ModuleCommand.kt`
  - `src/main/java/net/ccbluex/liquidbounce/features/module/modules/client/{HUDModule,HudDesigner,ClickGUIModule,TargetModule,TargetFocus,BotPredicates}.kt`
  - `src/main/java/net/ccbluex/liquidbounce/config/{Value,ConfigSystem,ValueGroups,ValueOrganizer,IncludeConfiguration,LegacyModuleMerges}.kt`
  - `nextgen-theme/src/routes/hud/elements/{hotbar,inventory,keystrokes,notifications,performance,tabgui}/`
  - `nextgen-theme/src/routes/clickgui/tabs/hud_editor/` and `nextgen-theme/public/components/*.json`
    (per-element HUD presets: armoritems, arraylist, blockcounter, effects, hotbar, keystrokes,
    scoreboard, tabgui, taco, targethud, watermark...)
- UI stack `[WEB]`: Svelte 5.33, Vite 6.4, TypeScript 5.6, Sass, `nouislider`, `@simonwep/pickr`,
  `chart.js`, `svelte-spa-router`.

#### LiquidBounce and legacy forks
- `CCBlueX/LiquidBounce` (https://github.com/CCBlueX/LiquidBounce): latest commit 2026-12-17,
  `v0.43.0` 2026-11-20, GPL-3.0 `[WEB]`. **Nextgen, not 1.8.9**; architecture/ideas only.
- `liquidbounceplusreborn/LiquidbouncePlus-Reborn`: last commit 2024-11-22, last release 2023-11-20,
  GPL-3.0 `[WEB]`. Stale; still a readable legacy module/value/HUD-designer tree, but FDPClient is
  the better current fork.
- `SkidderMC/FDPClient` is the maintained 1.8.9 descendant (above).

#### Archived 1.8.9 bases
- `evaan/ApeClient` (https://github.com/evaan/ApeClient): last commit 2020-11-08, one release
  2020-10-26, GPL-3.0, archived `[WEB]`. External ClickGUI process/window model is still a useful
  second-window reference.
- `WizClient/WizClient-1.8.9-Version`: last commit 2022-08-20, no releases, MIT, archived `[WEB]`.
  Early, buggy base; module names only.
- `kami-blue/client`: last commit 2021-04-21, LGPL-3.0, archived `[WEB]`. 1.12.2 framework; registry
  and settings design reference, not 1.8.9 hooks.
- `LeWarpy/AxolotlClient`: last commit 2022-04-07, `1.4.0` 2022-03-28, MIT, archived `[WEB]`. The
  AxolotlClient project moved to Codeberg; active 1.8.9 derivatives are
  `Kibrel/Kibrel-s-PVP-Client` (AxolotlClient 3.0.6+1.8.9, NOASSERTION) and
  `AlexWeber64/legacy-fabric-1.8.9-client` (NOASSERTION) `[WEB]`.

### 2.4 Native / injectable 1.8.9 clients

#### `x7/wraith`
- URL: https://github.com/x7/wraith
- Latest commit/release: 2026-12-18 `Latest build` `[WEB]`. License: **no LICENSE file** (raw
  `LICENSE` returns 404) `[WEB]` → reference only.
- C injectable for 1.7.10 and 1.8.9, Windows/Linux/macOS; 167 tree entries, 74 under
  `src/client/modules/` `[WEB]`.
- Module categories verified: `combat/` (aim_assist, auto_weapon, hit_select, hitboxes, lag_range,
  left_clicker, piercing, reach, right_clicker, sprint_reset, velocity, weapons), `movement/`
  (edge, fast_accel, instant_stop, inventory_walk, keep_sprint, no_jump_delay, no_slow, null_move,
  safe_walk, sprint), `utility/` (anti_bot, auto_rod, auto_tool, blink, block_in, bridge_assist,
  chest_stealer, fake_lag, fast_mine, fast_place, friends, ghost_hand...), plus `visuals/` `[WEB]`.
- Exact paths: `src/client/modules/module.h` (Setting/Module/ModuleManager model),
  `src/client/modules/module.cpp`, `src/client/gui/gui.h`, `src/client/gui/fonts/`,
  `src/client/config/config_manager.cpp`, `src/injector/gui/injector_gui.cpp`.
- Why: compact JNI + native-menu architecture with a settings model (`Toggle`, `Mode`, `Slider`,
  `Range`, `visible_if`) that is easy to study.

#### `ycftbwc/SlipperSteve`
- URL: https://github.com/ycftbwc/SlipperSteve
- Latest commit 2026-12-18; no releases; **no LICENSE file** (404) `[WEB]` → reference only.
- Native C++20 1.8.9 (protocol 47) PvP client for Linux/Wayland, built from scratch; 81 tree entries
  `[WEB]`. README describes a PvP arena preview and benchmark modes `[WEB]`.
- Exact paths: `src/core/config.hpp`, `src/game/hud_state.{hpp,cpp}`,
  `src/render/hud_renderer.{hpp,cpp}`, `src/render/entity_renderer.{hpp,cpp}`,
  `src/render/world_renderer.{hpp,cpp}`, `PROGRESS.md`.
- Why: one of very few native 1.8.9 renderers with an explicit HUD state/render split, and a
  benchmark harness. Small enough to read fully.

#### `naczo5/aoko-client`
- URL: https://github.com/naczo5/aoko-client
- Latest commit 2026-12-16: `Redesign the public Aoko site and introduce Plus as upcoming`;
  release `aoko v12.0` 2026-11-07 `[WEB]`.
- License GPL-3.0 `[WEB]`. C++ injector (`McInjector`, ImGui + MinHook) plus a C#/WPF control app
  (`Aoko/`), 411 tree entries.
- Module registry: `Aoko/Core/ModuleCatalog.cs` is a canonical `Entry(Id, DisplayName, OverlayProbe,
  IsEnabled, RequiredSurfaces, DevOnly, ManagedOnly, Beta, Settings)` table with a `Surfaces` flags
  enum (`KeybindGui`, `KeybindMaps`, `DiscordRpc`, `OverlayList`, `Capability`) and per-module
  `SettingSpec(WireKey, Property, Min, Max, Default)` `[WEB]`. Registered modules include
  AutoClicker, Right Click, Jitter, Click in Chests, Break Blocks, Aim Assist, Triggerbot, Kill Aura
  (dev/beta), SpeedBridge, GTB Helper, Pixel Party Assist, Nametags, Nick Hider, Closest Player,
  Fight Status, Chest ESP, Chest Stealer, Refill, Block ESP, BedPlates, Reach, Velocity (3 settings),
  AutoTotem, Auto Rod `[WEB]`.
- Exact paths: `Aoko/Core/ModuleCatalog.cs`, `Aoko/Core/HudLayout.cs`,
  `McInjector/src/main/cpp/hud_layout.h`, `McInjector/src/main/cpp/beta_modules_core.h`,
  `Aoko.Tests/ModuleRegistrationTests.cs`, `website/src/content/docs/modules/**`.
- Why: the `ModuleCatalog` surface contract is a strong pattern for keeping module registry, GUI,
  keybinds, overlay, capabilities, and tests in sync. GPL-3.0.

### 2.5 Peripheral 1.8.9 OSS spotted in the sweep

| Repo | Latest activity | License | Why note it |
|---|---|---|---|
| `Polyfrost/Legacy-Starlight` | 1.0.0, 2026-11-24 | GPL-3.0 | Starlight lighting engine for 1.8.9 Ornithe/Fabric |
| `Marcelektro/ReplayMod-LegacyFabric` | 2026-12-11 | GPL-3.0 | Patcher that builds ReplayMod for 1.8.9 LegacyFabric/Ornithe (OneClient) |
| `LooFifteen/legacy-netty` | 2026-12-12 | MIT | Updates Netty on 1.8.9 Fabric |
| `LooFifteen/legacy-guava` | 2026-12-16 | MIT | Updates Guava on 1.8.9 Fabric |
| `ResinCoreAI/ResinHUD` | 2026-12-18 | AGPL-3.0 | Standalone HUD library spanning 1.8.9–26.x on Fabric/Forge/NeoForge/Legacy |
| `VermeilDev/Vermeil-Companion` | 2026-12-13 | GPL-3.0 | Companion mod for Vermeil (Fabric/NeoForge/Legacy Forge 1.8.9) |
| `Xi-mizuiro/BedwarsInfoHud` | 2026-12-18 | MIT | 1.8.9 Bed Wars info HUD for Forge/Lunar/other |
| `nullure/moonmark` | 2026-12-03 | MIT | Lunar player logos in OneClient 1.8.9 |
| `spikyspikyspiky/lunar-oneclient` | 2026-11-27 | not checked | Lunar cosmetics/emotes/locker viewer in OneClient |
| `laiongabriel/lunar-agents` | 2026-11-23 | not checked | Java agents (ASM) for Lunar 1.8.9 |

---

## 3. HUD implementation index (read in this order)

1. **OneConfig** — the most complete public HUD *editor* API. Start with
   `modules/hud/src/main/kotlin/org/polyfrost/oneconfig/api/hud/v1/HudManager.kt`, then
   `HudStyle.kt`, `HudClickRegions.kt`, `HudGroups.kt`, `HudBackgroundMerge.kt`, then
   `minecraft/src/main/kotlin/org/polyfrost/oneconfig/internal/ui/compose/impls/HudEditorUIScreen.kt`
   and `internal/ui/hud/LegacyHudRenderer.kt`.
2. **makoclient** — Rust HUD drawing and mod registry:
   `crates/mako-client-base/src/hud_mods.rs` (2,256 lines), `hud.rs`,
   `crates/mako-mods/src/catalog.rs`, `crates/mako-mods/src/config.rs`.
3. **aero-client** — HUD elements and fractional layout:
   `mc-rs/crates/mc-ui/src/modhud/`, `modhud/elements/`, `widget/fractional/`,
   `mc-rs/crates/mc-client/src/app/mods/*.rs`.
4. **FDPClient** — HUD designer and web-rendered HUD:
   `src/main/java/net/ccbluex/liquidbounce/features/module/modules/client/HudDesigner.kt`,
   `HUDModule.kt`, `nextgen-theme/src/routes/hud/elements/`,
   `nextgen-theme/src/routes/clickgui/tabs/hud_editor/`, `nextgen-theme/public/components/*.json`.
5. **corvid-client** — small, MIT, easy to read:
   `mod/src/corvid/HudOverlay.java`, `HudCache.java`, `HudStyle.java`, `HudModule.java`,
   `LinesHud.java`, `TextHud.java`.
6. **luka-client** — HUD and editor UI under `cbui-ornithe/src/main/java/dev/cbui/hud/` and
   `.../gui/`, with `Features.java` as the registration point.
7. **SlipperSteve** — native HUD state/render split: `src/game/hud_state.*`,
   `src/render/hud_renderer.*`.

Cross-check against `research/82-hud-editor-parity-matrix.md`; the recurring missing pieces in our
build are group/drag/resize semantics, per-element cloning and presets, background merging, click
regions, and a suppression/visibility system.

## 4. UI framework index

| Repo | UI stack | Exact paths |
|---|---|---|
| OneConfig | Java/Kotlin + Compose-like PolyCompose screens | `minecraft/src/main/kotlin/.../internal/ui/compose/impls/{OneConfigUIScreen,HudEditorUIScreen}.kt`, `api/ui/v1/platform/OneConfigComposeScreen.kt` |
| FDPClient | Svelte 5 + Vite 6 web UI rendered in-game; `nouislider`, `pickr`, `chart.js` | `nextgen-theme/src/routes/{clickgui,hud}/`, `nextgen-theme/package.json` |
| makoclient | Custom Rust renderer; mod menu in `crates/mako-client/src/mod_menu/`; Tauri 2 launcher; Slint launcher pages | `crates/mako-client-base/src/menu_theme.rs`, `widgets.rs`, `crates/mako-launcher-slint/src/pages/mods/` |
| luka-client | `cbui` HUD/GUI framework; separate Vulkan renderer | `cbui-ornithe/src/main/java/dev/cbui/{gui,hud,font}/` |
| corvid-client | Forge GUI + `ScreenTransformer` | `mod/src/corvid/gui/`, `core/ScreenTransformer.java` |
| aero-client | `mc-ui` in Rust (screens, widget, modhud) | `mc-rs/crates/mc-ui/src/{screens,widget,modhud}/` |
| aoko-client | ImGui (C++) + C#/WPF control app | `McInjector/src/main/cpp/imgui/`, `Aoko/` |
| wraith | Native C++ GUI with baked fonts | `src/client/gui/gui.h`, `gui/fonts/`, `src/injector/gui/` |

## 5. Rust 1.8.9 client work

| Project | 1.8.9 | Rust surface | Verdict |
|---|---|---|---|
| `makoclient/makoclient` | yes | whole client: protocol 47, render, physics, HUD, mods, integrated server, launcher | **Primary Rust reference.** GPL-3.0. |
| `lettingtimetell/aero-client` | yes (+1.7.10) | `mc-rs`: client, mods, UI, render | **Second primary reference.** GPL-3.0. |
| `grizzlyclient` | claimed | none published | Closed source; issue tracker only. |
| `6a0/Ruthenium` | no (26.3) | Rust + Vulkan client | Architecture only, not 1.8.9. |
| `EternalCoder454/Eternal-Client` | no (26.4) | Rust + Vulkan client, protocol translation | Architecture only, not 1.8.9. |
| `sebyaka864/corvid-client` | yes (Java client) | Rust launcher | Useful launcher pattern, not a Rust client. |

Other Rust results in this sweep (`veyra-client`, `astucy`, `HermesClient`, `vantage-client`,
`arctic-launcher`, `Salami Client`, `Medusa-Client`) are launchers or non-1.8.9 clients `[WEB]` and
do not add to the client core. No additional OSS Rust 1.8.9 client was found.

## 6. Ranked top-10: what to port next

Ranking weighs (a) direct usefulness to Lunar One's HUD/mod-menu parity, (b) how much of the design is
readable, and (c) license adaptability. "Port" here means write our own Rust implementation from the
design; only MIT sources are candidate for direct code adaptation.

1. **corvid-client HUD core + module registry** (MIT). Read `HudOverlay`, `HudCache`, `HudStyle`,
   `HudModule`, `LinesHud`, `TextHud`, `Modules.java`. Smallest complete 1.8.9 HUD implementation with
   the cleanest license.
2. **OneConfig HUD API and editor** (LGPL-3.0 + Additional Terms). Read `modules/hud/.../HudManager.kt`,
   `HudStyle`, `HudClickRegions`, `HudGroups`, `HudBackgroundMerge`, `HudEditorUIScreen.kt`,
   `LegacyHudRenderer.kt`. Best interaction model for drag/resize/group/preset.
3. **makoclient HUD + mod catalog** (GPL-3.0). Read `hud_mods.rs`, `hud.rs`, `catalog.rs`,
   `config.rs`, `mod_menu/`. Best Rust expression of per-mod settings and HUD placement.
4. **aero-client HUD elements + fractional layout** (GPL-3.0). Read `mc-ui/src/modhud/`,
   `widget/fractional/`, `mc-mods/src/mods/mod.rs`, `mc-client/src/app/mods/`. Best Rust UI-layout
   ideas.
5. **FDPClient nextgen HUD/ClickGUI theme** (GPL-3.0). Read `nextgen-theme/src/routes/hud/elements/`,
   `routes/clickgui/tabs/hud_editor/`, `public/components/*.json`, `HudDesigner.kt`. Most complete
   public HUD-element preset catalogue.
6. **OneConfig vanilla HUD footprint mixins** (LGPL-3.0 + AT). Read
   `internal/mixin/render/Mixin_VanillaHudFootprint*.java`, `Mixin_HudFrameState.java`,
   `Mixin_HudRenderEvent.java`, `LegacyVanillaHudSampler.java`. This is how to measure and merge
   around vanilla HUD elements exactly.
7. **luka-client Lunar import + crash guard + chat screenshot** (GPL-3.0). Read
   `cbui-ornithe/.../config/LunarImport.java`, `feature/crashguard/`, `feature/shotchat/`,
   `feature/snaptap/`, `feature/renderscale/`. Directly serves config import and crash recovery.
8. **FDPClient value/config model** (GPL-3.0). Read `config/Value.kt`, `ValueGroups.kt`,
   `ConfigSystem.kt`, `ValueOrganizer.kt`, `IncludeConfiguration.kt`. Mature setting types and
   serialization for a large module set.
9. **aoko-client ModuleCatalog contract** (GPL-3.0). Read `Aoko/Core/ModuleCatalog.cs`,
   `HudLayout.cs`, `Aoko.Tests/ModuleRegistrationTests.cs`. Adopt the *pattern* (one registry entry
   declares GUI/keybind/overlay/capability/settings surfaces, tests enforce it) for our module registry.
10. **SlipperSteve native HUD state/render split** (no license, reference only). Read
    `src/game/hud_state.*`, `src/render/hud_renderer.*`, `src/core/config.hpp`. Useful for a lean C++
    HUD path; do not copy code.

**Do not spend time porting:** ApeClient, WizClient, KAMI Blue, LiquidbouncePlus-Reborn (all stale or
archived); LiquidBounce nextgen (not 1.8.9); Ruthenium/Eternal (modern versions only).

## 7. No-data, dead ends, and limits

- **Prestige:** `no-data` for official OSS 1.8.9 source. GitHub search returned `nick9016/Prestige-Client`
  (download/site repo, 2026-12-08), `neuberghero-debug/prestige-client-src` (decompiled Fabric
  **1.21.11** sources, 2026-11-07), and unrelated "prestige" clients `[WEB]`. None is an official
  1.8.9 source tree; do not treat the decompiled 1.21.11 tree as 1.8.9 or as licensed.
- **Grizzly Client:** issue tracker only; no source repo found `[WEB]`.
- **AxolotlClient:** original GitHub repo is archived (2022); the project moved to Codeberg. Active
  1.8.9 forks on GitHub are derivatives with `NOASSERTION` licensing `[WEB]`.
- **Ape / Wiz / KAMI:** archived or inactive since 2020–2022 `[WEB]`.
- **LiquidBounce legacy:** the official repo is nextgen; use FDPClient for maintained 1.8.9 code.
- **Search limits:** unauthenticated GitHub search, no code search, and a 60-request/hour API budget.
  Repos that do not mention "1.8.9", "protocol 47", "Lunar", "Legacy Fabric" or "Ornithe" in their
  metadata can be missed. Module counts marked `[INFERRED]` come from path/registry regex counts and
  should be re-counted in the source before being quoted as exact.
