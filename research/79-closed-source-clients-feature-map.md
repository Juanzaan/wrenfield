# 79 - Closed-source 1.8.9 PvP client feature map

Generated 2026-12-18. Scope: feature surface of the major closed-source 1.8.9-era PvP/ghost clients, compared with our registry (`crates/ojbs-core/src/modules.rs`), `research/57` (Lunar module catalog diff) and `research/61` (Lunar Reversal harvest), plus Lunar/OneClient.

Method: public web sources only - official sites, feature pages, public GitHub forks/READMEs, forum listings, store pages, YouTube descriptions/transcripts. No installer, loader or injected binary was downloaded or run. Tags: **[WEB]** = stated by a public source, **[INFERRED]** = derived from the client class or a fork, not confirmed by the vendor.

Evidence quality varies hard in this scene. Several vendors publish no module list on purpose (the list is the product), and a lot of "client" pages are SEO farms with invented lists. Where a source is a farm or a fork, the row says so.

---

## 1. Per-client table

| Client | 1.8.9? | What it is | Evidence | Module surface | HUD / UI | Unique or notable | Claimed optimizations |
|---|---|---|---|---|---|---|---|
| **Raven B4** | Yes - 1.8.9 Forge, plus a modern 1.21.x branch | Paid closed client in the Raven lineage (blowsy). Raven B+/B3 forks are open source. | [WEB] mc-cheats.com/clients/raven; github.com/xXxVPNxXx/Raven-B; 9minecraft Raven XD page; Terminus comparison page | ~Raven B4 list is not public. The free Raven XD fork advertises Hypixel (Tower/Lowhop, LongJump, NoFall, AntiVoid), BlocksMC (NoSlow, AntiVoid, Tower), Intave (KillAura, Scaffold, NoSlow), GrimAC (KillAura, Scaffold, NoSlow, Velocity, Fly), Polar (NoSlow), Minemen (Fly), plus "undetectable" AimAssist, AutoClicker, HitSelect, MoreKB, Block-In, LegitScaffold; common TimerRange, Backtrack, client-side AntiCheat. | ClickGUI with rebindable keys and exportable profiles per server [WEB, low confidence - SEO page]. Config in `.minecraft/raven`. | Anticheat-targeted module sets are the Raven identity; B4 is the paid successor. | FPS-oriented, no numbers published [WEB]. |
| **Rise** | Yes - 1.8.9 classic through 26.2 (Rise NextGen 7.0.0) | Paid ($45 lifetime) multi-version client; injects into Lunar, Dawn, OneClient, Fabric, Prism. | [WEB] riseclient.com/rise and /features (fetched 2026-12-18) | **181 modules** published: Combat 48, Movement 42, Render 48, Utility 43. Includes Kill Aura, Velocity (9 modes), Back Track, Reach, Criticals, Crystal Aura, Auto Mace, Anchor Macro, Hit Select, W-Tap, Jump Reset, Keep Range, Aim Assist, Trigger Bot, Left/Right Clicker, Scaffold (Polar/Legit Telly/Matrix/NCP/Verus/Vulcan/Grim/Watchdog presets), Chest Stealer, Inventory Manager, Auto Tool, Breaker, Disabler, Anti Bot, Anti Void, Clutch, No Fall, No Slow, Speed/Flight with named anticheat modes, ESP (2D/3D/shader/block/item/pearl), Name Tags, Target Info, Tracers, Indicators, Free Cam, Zoom, X-Ray, Music Player, Staff Detector, Translator. | ArrayList, Tab GUI, Session Stats, BPS/CPS/FPS counters, hotbar and scoreboard styling, Target Info HUD. ClickGUI: search every module/setting/command, 16 unit types across 326 settings, 38 themes. | Per-anticheat modes (Grim/NCP/Polar/Intave/Matrix/Watchdog/Vulcan), JavaScript Script API with live reload and public GitBook docs, Spotify/YouTube Music/Cider lyrics, 13-language chat/scoreboard/nametag translation, friend list, per-server configs, Streamer Mode, Self Destruct. | "0 FPS on Vulkan renderer" marketing; up to 1000 FPS claim [WEB]. No independent numbers. |
| **Prestige** | Historically 1.8.9 injectable; current product is Fabric 1.21.11 / 26.2 | Paid injectable ghost client plus a free modern Fabric build. | [WEB] prestigeclient.net, prestige-client.live, kryptonclient.com (fetched) | Modern free build: **47 modules / 6 categories** - Combat (Aimbot, Triggerbot, WTap, Silent Aim, Hit Flick), Crystal (Auto Crystal, Auto Hit Crystal, Auto Totem, Anchor Macro, Breach Swap, Double/Safe Anchor, Crystal Optimizer, Auto Drain), Mace (Auto Mace, Auto Pearl Catch, Instant Lunge, Ebounce, Elytra Wind Charge, Wind Charge Macro, Auto Cart), Player (Sprint, Auto Tool, Fast Place), Render (ESP, HUD, Hit Effect, Themes), Misc (Anti Bot, Configs, Self Destruct). The 1.8.9 build's exact list is not public. | Right-Shift GUI, module settings, themes, HUD overlays. Injectable panel with profiles. | Crystal/Mace PvP focus, breach swap, auto pearl catch, ghost-grade visuals. | "High FPS, zero stutter" marketing [WEB]. |
| **Feather** (now Dawn) | Yes - Forge 1.8.9 profile supported | Launcher/client platform, acquired by InPvP, rebranded Dawn. Not a cheat client; a mod platform. | [WEB] feathermc.com, dawn.gg/pvp-client, minecraft.pl comparison | **40+ built-in mods** plus arbitrary Forge/Fabric mod import. Named: FPS, Keystrokes, ToggleSprint, Armor Status, Potion Effects, Ping, Nick Hider, Tier Tagger, Block Overlay, Perspective/Freelook, Waypoints, voice chat, screenshots, Discord status, Zoom, Coordinates, Pack Organizer, Server Address. Dawn claims 100+ modules. | HUD editor with drag/resize, mod manager/library, skin manager. | Cross-server chat, built-in voice chat, free server hosting. | Explicit FPS boost / performance mods; no numbers [WEB]. |
| **Vulcan** | n/a | **No 1.8.9 client by this name found.** Vulcan is a widely known server anticheat. | [WEB] spigotmc.org Vulcan anticheat resource; searches return only the anticheat | None found. | None found. | Treat as no-data unless the name means a private client. [INFERRED] | n/a |
| **Astro** | AstroClient: yes, Forge 1.8.9 | Two things share the name: an open-source 1.8.9 AstroClient and a closed "Astro" PvP client with no public docs. | [WEB] github.com/brrock/astro-client (fetched 2026-12-18) | Open-source AstroClient: **39 modules, 72 typed settings** - ToggleSprint, ToggleSneak, Freelook, Hitboxes, FOV Changer, NoHurtCam, Nametags, Scoreboard, Custom Crosshair, Motion Blur, Menu Blur, Time Changer, Weather Changer, Block Outline, AutoGG, Chat Mod, plus HUD modules (FPS, coords, CPS, keystrokes, ping, clock, memory, server address, day counter, direction, combo, reach, item count, resource pack, armor status, potion effects, Bedwars stats/timers, cooldowns). | Draggable/scalable HUD overlays through built-in HUD editor (key H), Right-Shift ClickGUI, config JSON, Hypixel API key command. | Bedwars HUD cluster, client-user markers in nametags/tab. | None claimed. |
| **Novo** | Unknown | **No verifiable public documentation found.** The nearest real 1.8.9 name in search results is Novoline. | No source identified; "Novoware" pages are SEO garbage | None verified. | None verified. | Treat as no-data. [INFERRED] | n/a |
| **Moon** | Yes - 1.8.9 | Paid 1.8.9 client with a Lua scripting API; strong PvP/minigame focus. | [WEB] nullforums.net Moon listing; github.com/omerstyle/Minecraft-Moon README (fetched) | Not published in full. Advertised: enhanced PvP tools, Lua API for custom scripts, render modules, "beautiful GUI", powerful Kill Aura and Anti-Knockback for Hypixel Bedwars [WEB]. | Custom GUI, render modules, settings screen [WEB]. | **Lua scripting API** is the headline; script-driven modules. | "Optimized performance" claimed [WEB]. |
| **ZeroDay** | 1.8.8/1.8.9 | Paid ($70) ghost/hybrid client by Nefarious Intent; heavy per-server preset focus. | [WEB] nefintentbusiness.wixsite.com/zeroday (fetched 2026-12-18) | Server presets published: Hypixel (AntiBot, Glide fly, InvCleaner, KillAura, NoFall, ChestStealer, Velocity, Scaffold, AutoSettings, Bypass Warnings); Mineplex (AntiBot:Gwen, Speed, NoFall, InvCleaner, KillAura, ChestStealer/ChestAura, CustomKB, AutoEat, Scaffold, AutoSettings); CubeCraft (AntiBot, LongJump, Speed, Scaffold, InvCleaner, KillAura, ChestStealer, CustomKB, GeneratorESP, AutoSettings). Plus built-in ghost client, OptiFine, AntiBot modes, Tick/Hypixel/Single KillAura modes + AutoBlock, rare hacks, full Alt Manager, Undetectable World Downloader. | **TabGUI with settings + ClickGUI with settings**, cloud profiles, command prefix changer, setup wizard, wallpaper changer, parallax main menu. | **AutoSettings per server/anticheat**, cloud-stored profiles shared with friends, SelfDestruct for screenshare bypass, server preset commands from cloud. | Bypass-oriented; no FPS numbers. |
| **Latenci** | 1.7.10 - 1.21.4 (1.8.9 included) | Paid clicker + ghost client; 65+ modules; "Bypass Advanced" private tier. | [WEB] latenci.in (fetched 2026-12-18) | **65+ modules**: Combat 18, Movement 12, Utility 15, Visuals 20. Visible in the live preview: Auto Clicker (min/max CPS, jitter, butterfly, block-hit profiles), Reach (range + sprint check), Kill Aura, AntiBot (12 checks: tab list, name, ping, health, invisible, facing, teleport...), Backtrack (latency, release-on-hit), Criticals, Blink, Auto Rod, Auto Block, Hit Select, Shield Breaker, Breach Swap, Spear Double Tap, Auto Pot, Aim Assist (normal/silent, horizontal/vertical speed, FOV), Velocity, Trigger Bot, Knockback Displace, Right Clicker, Anti Fireball, W-Tap, Target Strafe, Auto Mace, Wind Charge Aura, Auto Soup. | Interactive ClickGUI preview: tabs Combat/Visuals/Move/Utility/Accounts/Settings, toggles, sliders, per-module "more options", Ctrl-F search. Stream-proof HUD. Cloud configs. One-click Self Destruct. | Humanised Gaussian/G jitter clicker is the core product; per-ping W-tap calibration; arms-race setting groups. | "Zero clutter", no numbers. |

### Other notable closed 1.8.9 clients seen in sources

| Client | Notes |
|---|---|
| **Vape V4** | The reference ghost client. 1.8.9 Forge/vanilla plus modern versions, injectable. 50+/56+ modules, 1.8.9-only Clutch, GUI tabs Overlays/Friends/Profiles/Macros, public profiles [WEB: KiLAB YouTube review transcript, vape.gg]. Not in the requested list but the market standard. |
| **Augustus** | 1.8.9 specialist, ~209 modules and a settings tree reported in the tens of thousands of values [WEB: 9minecraft, Terminus comparison]. |
| **Tenacity, Sigma 5, Spicy, Memeware, Novoline** | Named in the 1.8.9 packet-reference table for specific modules (Aura, Velocity, Timer, Criticals, Blink) [WEB: mc-packet-reference.netlify.app/1.8.9/modules]. Module-level detail beyond that was not published. |

---

## 2. Version notes

- **1.8.9-native (classic):** Raven lineage, Moon, ZeroDay (1.8.8/1.8.9), AstroClient, Vape V4's legacy build, Augustus, the injectable Prestige line, Latenci's 1.8.9 profile.
- **1.8.9 plus modern in one product:** Rise (1.8.9-26.2), Prestige (legacy injectable plus modern Fabric), Feather/Dawn (Forge 1.8.9 profile next to modern profiles), Latenci (1.7.10-1.21.4).
- **Not 1.8.9 at all:** Vulcan (anticheat, not a client), the current Prestige Fabric build (1.21.11/26.2), Feather's modern profiles.

---

## 3. Feature union across these clients

Grouped by category, deduplicated. Attribution is only where a source named it.

### Combat / ghost
Kill Aura (switch/single/multi, silent rotations, ray-trace, through-walls), Aim Assist (normal/silent, FOV, speed curves), Trigger Bot, Criticals, Reach (module), Velocity (modes: Standard, Grim, Buffer Abuse, Delay, Universal, Watchdog, Attack Reduce, Ground, Intave), Back Track, Lag Range, Timer Range, Hit Select, W-Tap, Jump Reset, Block Hit, Keep Range, Keep Sprint, Target Strafe, Anti Bot (checks: tab list, name, ping, health, invisible, facing, duplicate name, teleport), Left/Right Clicker, Auto Rod, Auto Pot/Soup, Shield Breaker, Breach Swap, Auto Mace, Mace Killer, Anchor Macro, Crystal Aura, Auto Totem, Auto Head, Auto Weapon, Hit Timing, Crit Deflection, Knockback Displacement, Spear Rush/Double Tap.

### Movement
Scaffold (with anticheat presets), Legit Scaffold (edge sneak), Tower/Lowhop, Clutch, Anti Void, No Fall, No Slow, No Web, Speed (anticheat modes), Flight (anticheat modes), Long Jump, Phase, No Clip, Step, Jesus, Sprint, Inventory Move, Blink, No Jump Delay, No Click Delay, Snap Tap, Target Strafe, Boat Speed/Flight, Elytra Flight/Bounce, Anti Stuck.

### Utility / inventory
Chest Stealer, Chest Aura, Inventory Manager/Cleaner, Auto Tool, Auto Armor, Refill, Auto Eat, Fast Place, Fast Use, Fast Break, Nuker, Packet Mine, Breaker (beds), Bed Plates, Ghost Hand, Air Place, Anti Fireball, Auto GG, Chat Macros/Spammer, Auto Respawn, Anti AFK, Ping Spoof, Client Spoofer, Resource Pack Spoofer, Mod Privacy, Disabler, Auto Settings per server, World Downloader, Alt Manager, Cookie Switcher.

### Render / ESP
2D ESP, 3D ESP, Shader ESP, Block ESP, Item ESP, Pearl ESP, Storage ESP, Tracers, Indicators (offscreen arrows), Name Tags, Target Info/Target HUD, Hit Effects, Kill Effects, Trajectories, Free Cam, Free Look, Zoom, X-Ray, Light ESP, Base Finder, Chunk Differences, Murder Mystery helper, Bed Plates, Region Map, Item Physics, Animations, Particles, No Hurt Cam, Custom Crosshair, Block Outline, Motion Blur, Menu Blur, Time/Weather Changer.

### HUD
ArrayList, Tab GUI, Target HUD, Session Stats, BPS/CPS/FPS counters, Reach Display, Combo Counter, Ping average/spike, Memory states, Totem Counter, Potion Counter, Cooldowns, Stopwatch/Timer, Staff Detector, Player List, Music Player with lyrics, Pack Display, Shader Display, Armor/Potion/Keystrokes/Coordinates/Clock/Direction/Day/FPS/Server Address.

### Client infrastructure
ClickGUI with search across modules/settings/commands, units on numeric settings, themes (Rise 38), HUD editor (drag, resize, snap, presets), per-server profiles/configs, cloud configs, config export/sharing, friend/enemy/target lists, self destruct, streamer mode, panic key, scripting APIs (Rise JavaScript with GitBook docs, Moon Lua), translation, voice chat, Discord RPC, music integration, alt manager, anticheat auto-settings, parallax main menu, setup wizard.

### Claimed optimizations
FPS boost engines, entity/tile culling, HUD caching, memory cleaners, adaptive quality, Vulkan renderer support (Rise, Stein, VulkanMod-LWJGL3), CPU saver when unfocused, font cache limits. Most are marketing claims; only the Vulkan renderer projects have a technical trail.

---

## 4. Delta against our registry, Lunar and OneClient

Our registry: 106 rows, 23 implemented HUD modules, 83 inert catalog rows mirroring Lunar's catalog (`modules.rs`). `research/57`: Lunar 2.23.41 = 102 modules / 1553 options. `research/61`: Lunar Reversal 2.22.35 = 176 top-level modules / 1484 options. OneClient adds EvergreenHUD's 30+ HUD elements and 20 performance mods (`research/58`).

So Lunar/OneClient already cover most **visual** surface. The closed-source clients' real delta is **combat, movement, inventory and client infrastructure**, which our registry does not implement at all.

### 4.1 HUD-only gaps (fit our current architecture)

| Feature | Where it comes from | Sketch |
|---|---|---|
| ArrayList | Rise, Vape, all | New `ojbs-hud` module: sort enabled ids by width, right-anchored rows, per-row background, colour from theme. |
| Session Stats | Rise | Count kills/wins/playtime from game events the agent already forwards; render three lines + reset key. |
| BPS / Speedometer | Rise, Astro | `velocity` already computes blocks/s - add a smoothed average and a bar option. |
| Target HUD | Rise, Latenci, Prestige | Needs current attack target from agent; draw head, name, health bar, armor, ping. HUD-only once the target id is pushed. |
| Combo Counter | Lunar catalog (inert), Rise | Count hits within a timeout window; reset on damage taken. Agent-side counter, HUD-side draw. |
| Staff Detector / Player List | Rise, ZeroDay | Read tab list names + ranks through the agent; HUD panel with distance and gamemode. |
| Ping average/spike | Lunar `ping` options | Keep a ring buffer of samples; colour spikes; show avg/median/max. |
| Music Player | Rise | Launcher-side media session read (Windows SMTC), push title/artist/lyrics to HUD. |
| Totem Pop Counter | Lunar `totemcounter` (inert) | Count `EntityStatus` totem pops per player; HUD rows. |
| Tab GUI | Rise, ZeroDay | Keyboard-driven panel: arrows move, right opens settings, drawn from the same registry. |

### 4.2 Needs hook / agent work

| Feature | Where it comes from | Sketch |
|---|---|---|
| Ghost combat pack: Aim Assist, Hit Select, W-Tap, Block Hit, Jump Reset | Rise, Latenci, Prestige, Vape | Agent-side rotation/attack hooks. Start with aim assist (post-mouse rotation clamp) and hit select (delay attack packet until hurt-time window). Each is a separate module with its own options. |
| Velocity with anticheat modes | Rise, Latenci, Raven XD | Cancel/scale `S12PacketEntityVelocity`; modes are different packet strategies. |
| Reach | Rise, Latenci, Vape | Extend attack distance check client-side; only works where the server accepts it. |
| Backtrack / Lag Range / Timer Range | Rise, Raven XD | Hold incoming position packets for N ms and release on hit; needs packet queue in the agent. |
| Scaffold / Legit Scaffold / Tower | Rise, ZeroDay | Auto-place under feet with rotation, sprint/edge detection; per-anticheat presets are config rows. |
| Chest Stealer / Inventory Manager / Auto Tool | Rise, ZeroDay, Vape | Inventory screen automation: shift-click whitelist, throw blacklist, best-tool swap. |
| Auto Pot / Auto Soup / Auto Rod / Shield Breaker | Rise, Latenci | Hotbar switch + use with delay and rotation; shield breaker swaps axe on block. |
| Anti Bot | Rise, Latenci, ZeroDay | Filter entities by tab list, name pattern, ping, health; expose one global target filter. |
| Anti Void / Clutch / Anti Fireball | Rise, ZeroDay | Fall detection + block placement; fireball entity intercept. |
| Disabler / AutoSettings per anticheat | Rise, Raven XD, ZeroDay | Named preset bundles that toggle option sets; no packet work of its own beyond the modules it configures. |
| Self Destruct / Streamer Mode | Rise, Vape, ZeroDay, Latenci | Detach agent, hide names/skins/server ids, wipe config in memory. |

### 4.3 UI / client infrastructure gaps

| Feature | Where it comes from | Sketch |
|---|---|---|
| ClickGUI search across modules, settings and commands | Rise ("type . in chat") | One search index over registry ids/names and option keys; filter both the module list and the settings panel. |
| Units on numeric settings | Rise (16 units / 326 settings) | Extend the option spec `key\|type\|value\|default\|min\|max\|label` with a unit field; render "300 ms", "3.0 blocks", "90°". |
| Themes | Rise 38, Prestige, Astro | Token set (bg, accent, text, border, per-module colour) in config; one theme file per theme; live preview. |
| Profiles / per-server configs / cloud sharing | Rise, ZeroDay, Latenci, Vape | Config directory keyed by server address; export/import JSON; optional cloud endpoint; profile switcher in ClickGUI. |
| Friend/enemy/target list | Rise, Vape | One list in core state, consumed by HUD, ESP and combat filters. |
| HUD editor drag/resize/snap/undo/presets | Feather, Astro, OneConfig (research/58) | Already specced in research/58 §3 - multi-select, anchors, undo stack, presets, per-element reset. |
| Scripting API | Rise JS, Moon Lua | Launcher-side script host with a module API that registers into the registry at runtime; only worth it after the module surface is real. |
| Alt manager | ZeroDay, Vape | Launcher account store; already partly covered by Lunar Cookies work (research/66). |
| Discord RPC / translation / voice chat | Rise, Feather | Launcher integrations; RPC is trivial, translation needs an API, voice chat is a subsystem of its own. |

---

## 5. UI replication notes (OjbsScreen / OjbsHelper / ojbs-launch)

- **Rise ClickGUI** [WEB]: category rail plus a searchable module list, settings on right-click, every numeric with a unit, 38 themes. Replicate in `OjbsScreen` as: left category chips, middle module list with enable toggles, right settings pane; a single search box that matches module and option names; theme tokens in one class so HUD and GUI share them. Search over commands too ("type . in chat") maps to our command palette.
- **Latenci GUI** [WEB]: bottom tab bar Combat/Visuals/Move/Utility/Accounts/Settings, direct-click toggles, inline sliders, per-module "more options" expander, Ctrl-F. Replicate: `TAB_*` constants already exist in OjbsScreen; add an accounts tab backed by the launcher and a settings tab backed by client config.
- **Prestige GUI** [WEB]: interactive module preview where clicking a module shows its settings. Replicate as a "preview mode" of the settings pane - hover shows defaults, click applies.
- **ZeroDay** [WEB]: TabGUI plus ClickGUI, cloud profiles, setup wizard, wallpaper changer, parallax main menu. The TabGUI is the cheap win (keyboard-driven, no mouse); the main-menu parallax belongs to `ojbs-launch` if we want it.
- **Feather/Astro HUD editors** [WEB]: drag, resize, grid, per-element settings, HUD key. Our gap is exactly research/58 §1.1 (snap anchors, multi-select, undo/redo, presets, searchable options). Implement in `OjbsScreen` HUD edit mode with state in `OjbsHelper`; the external `ojbs-hud` editor stays as fallback.
- **Option typing** [LOCAL research/57 G-03]: colour options currently fall through to boolean in `OjbsScreen`. Any theme work needs a real colour widget in the option spec parser before it can be themed.

---

## 6. Licensing / legal

- All named clients are **closed source and commercially licensed**. We take ideas, behaviour and public descriptions, not code or binaries. No decompiled vendor code is included in this document.
- Several are paid with licence terms that forbid leaks/resale (ZeroDay's own TOS page is explicit) [WEB]. Do not redistribute their jars or extracted assets.
- The Raven lineage is mixed: Raven B+/B3 community forks are public on GitHub under their own licences (Raven B+ edition repo: Apache-2.0), while Raven B4 itself is paid. If we reuse anything from the forks, check the licence per repo.
- Open-source clients named alongside the closed ones (LiquidBounce GPL-3.0, SkidBounce GPL-3.0, Hydrogen, AstroClient, Moon's repo MIT) are evidence sources only; copying from GPL clients into a non-GPL product is a licence problem. Feature names and UX patterns are not copyrightable; implementation code is.
- Trademark: "Raven", "Rise", "Prestige", "Feather", "ZeroDay", "Latenci" are their owners' names. Use generic module names in our UI.
- **Public API docs that exist:** Rise JavaScript Script API (riseclient.gitbook.io/riseclient-docs) [WEB], Moon Lua API (README only) [WEB], Prestige feature pages [WEB]. Raven B4, Vulcan, Novo and the 1.8.9 Prestige build publish nothing.

---

## 7. Top-15 missing features, ranked by value

Effort relative to this codebase: S = days, M = weeks, L = more than a month. "HUD" = purely drawing on data the agent already has. "Hook" = needs agent/packet/game hooks.

| # | Feature | Why it matters | Effort | Needs |
|---|---|---|---|---|
| 1 | ClickGUI search + units + theme tokens | Every client's core UX; multiplies every module after it. | M | HUD/UI (`OjbsScreen`) |
| 2 | Per-server config profiles + export/import | Players expect configs to travel; cheap once registry options are typed. | S-M | HUD/UI + `ojbs-launch` |
| 3 | Friend/enemy/target list | One filter consumed by HUD, ESP and every combat module. | S | Hook-lite (agent state) |
| 4 | Target HUD | Most-wanted HUD element; needs one target id from the agent. | S | HUD + agent target push |
| 5 | HUD editor upgrades (snap, multi-select, undo, presets) | Already specced in research/58; makes every HUD element usable. | M | HUD/UI (`OjbsScreen`/`OjbsHelper`) |
| 6 | ESP suite: 2D/3D, tracers, storage/block ESP | The biggest visual gap vs closed clients; Lunar has inert rows only. | M | Hook (entity list/render) |
| 7 | Ghost combat pack: Aim Assist, Hit Select, W-Tap, Block Hit | The actual value prop of a 1.8.9 PvP client. | M | Hook (rotation/attack packets) |
| 8 | Velocity with modes | Small, high impact, well-understood packet work. | S | Hook (velocity packet) |
| 9 | Scaffold / Legit Scaffold / Tower | Every utility client has it; touches movement + placement. | M | Hook (movement/placement) |
| 10 | Chest Stealer + Inventory Manager + Auto Tool | Daily-driver utility; no packets beyond inventory clicks. | M | Hook (inventory) |
| 11 | Auto Pot / Auto Rod / Shield Breaker / Auto Soup | Combat sustain pack; each is small once hotbar switching exists. | M | Hook (hotbar/use) |
| 12 | Anti Bot + global target filter | Required for the combat pack to behave on real servers. | S | Hook-lite (entity/tab data) |
| 13 | Session Stats + ArrayList + BPS/Combo HUD | Cheap, visible, makes the client feel alive. | S | HUD only |
| 14 | Self Destruct + Streamer Mode + Panic | Trust features; screenshare survival is a selling point. | S-M | Hook + UI |
| 15 | Scripting API (JS or Lua) | Long-term multiplier, but only valuable after the module surface exists. | L | Launcher/core |

Honourable mentions that did not make the cut: Anti Void/Clutch (M, hook), Backtrack/Lag Range (M, hook, high anticheat risk), AutoSettings per anticheat (S once presets exist), Music Player with lyrics (S, launcher), Alt Manager (S-M, launcher - overlaps research/66), Disabler (L, hook, fragile), Voice Chat (L, separate subsystem).

---

## 8. Sources

- riseclient.com/rise and riseclient.com/features (fetched 2026-12-18)
- latenci.in (fetched 2026-12-18)
- feathermc.com; dawn.gg/pvp-client
- prestigeclient.net; prestige-client.live; kryptonclient.com
- nefintentbusiness.wixsite.com/zeroday (fetched 2026-12-18)
- github.com/brrock/astro-client; github.com/omerstyle/Minecraft-Moon; github.com/xXxVPNxXx/Raven-B
- nullforums.net Moon listing
- 9minecraft.net Raven XD and Augustus pages
- mc-cheats.com/clients/raven
- spigotmc.org Vulcan anticheat resource
- mc-packet-reference.netlify.app/1.8.9/modules
- vape.gg; KiLAB "Vape V4.18 Update Review" YouTube transcript
- terminusclient.com comparison pages
- Local: `crates/ojbs-core/src/modules.rs`, `research/57`, `research/58`, `research/61`
