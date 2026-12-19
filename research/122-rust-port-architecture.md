# 122 - Rust port architecture: Lunar Client, 1:1

Date: 2026-12-19. Subagent desk in `ojbs-lunarclient making` (Windows). One new file only: this one.
No `crates/`, `java/` or existing `research/*.md` was modified.

Tags: **[LOCAL]** = counted or read from an artifact on this machine in this session (Reversal tree,
installed jar tree, our repo); **[INFERRED]** = my estimate or architectural deduction, never stated
by a source; **[WEB]** = quoted from a prior research doc that fetched it, with that doc cited.

Evidence roots, shortened below:

| Short | Path |
|---|---|
| `REV` | `%TEMP%\swarm\web\Lunar-Client-Reversal` (readable renamed Lunar 2.22.35-2637 tree) |
| `JAR` | `%TEMP%\lunar-re` (extracted installed Lunar 2.23.41 jar, obfuscated names) |
| `OURS` | `C:\Users\jpzan\Downloads\ojbs-lunarclient making` |

**Version caution** [LOCAL, research/60]: REV is 2.22.35-2637, the installed jar is 2.23.41. Class
roles and algorithms transfer; exact names and some defaults do not. Where REV and JAR disagree, JAR
wins. Counts below are REV's and are an upper bound: 199 file names appear in both the compiling
main tree and the quarantined reference tree, so the same class can be counted twice.

**Depth caveat** [LOCAL]: REV is a partial rename. 5,778 of its 7,780 Lunar files are in
`src/reference/java`, readable but not compiling (REV `STATUS.md`). Obfuscated inner classes and
generated code remain; the obfuscated-name dossiers (research/28, 46, 50, 52) are the fallback.

---

## 0. Verdict

| Question | Answer |
|---|---|
| Can Lunar's whole client be Rust? | The **logic, data and pixels** can. The **JVM boundary** cannot: hooks, Minecraft object access and GL submission stay in a thin Java adapter. [INFERRED] |
| Which track? | **Track A (1:1 on top of 1.8.9)** is the only track that can be 1:1, because it keeps Minecraft's own renderer, physics and mod surface. |
| How big is Track A? | 20-30 dev-months remaining [INFERRED], 6-12 calendar months with a parallel swarm, 18-30 months single-dev. |
| Track B (Rust game too)? | Possible (makoclient, aero prove it [WEB, research/89]) but a **different product**: a wgpu renderer cannot reproduce Lunar's Java/OpenGL 2.1 + OptiFine pixels, and the Java mod ecosystem is lost. 24-36+ months [INFERRED]. |
| The hard number | Lunar's own code in REV: **7,779 classes / 612,885 lines**. JAR cross-check: **7,710 classes** under `com/moonsworth/lunar` plus ~5,650 classes in Lunar's own libraries. [LOCAL] |

The owner's bar is "everything Lunar has, we have, and it looks and behaves the same"
(`AGENTS.md`, substrate rule). Track A is how that bar is met without rewriting the game.

---

## 1. Inventory of Lunar's own code

### 1.1 Method

- Class and line counts: `Get-ChildItem -Recurse -Filter *.java`, grouped by path prefix, lines from
  `Get-Content | Measure-Object -Line`, across both REV trees (`src/main/java` and
  `src/reference/java`), `com/moonsworth` only. [LOCAL]
- JAR cross-check: `.class` file counts under `JAR\com\moonsworth\lunar` and
  `JAR\com\lunarclient`. [LOCAL]
- Not counted as Lunar: `REV\src\main\java\net\minecraft` (1,612 files / 240,399 lines) is
  Minecraft 1.8.9 MCP sources with Lunar's patches, and the third-party jars in `JAR`
  (protobuf, jgrapht, javassist, okhttp, molang, mxgraph, javazoom, ...). [LOCAL]

### 1.2 Lunar's own code by area

REV combined tree, `com/moonsworth` (duplicates possible, see header):

| Area | Classes | Lines | What it is |
|---|---:|---:|---|
| `client/framework` | 1,930 | 162,196 | module base classes, lifecycle, listeners, codegen. `framework/feature` alone is 1,752 / 147,997; `feature/mod` 799 / 68,906; `feature/rewind` 258 / 24,083; `feature/markers` 72 / 5,350; `feature/debug` 68 / 5,049; `feature/keystrokes` 64 / 3,026; `feature/tiertagger` 44 / 3,172; `feature/f3display` 34 / 2,834 |
| `client/mod` | 453 | 90,855 | the modules: skyblock 242 / 44,353; render 67 / 15,607; misc 72 / 16,112; hud 34 / 8,311; combat 23 / 3,792; player 9 / 1,630; movement 6 / 1,050 |
| `legacy` | 794 | 65,475 | multi-version (1.7/1.12) legacy support; not part of a 1.8.9 build |
| `bridge` | 1,194 | 29,660 | the Lunar-to-Minecraft bridge, mixin helpers, OptiFine/Forge shims |
| `client/driver` | 232 | 27,436 | holograms, nameplates, highlight, world-space UI |
| `client/replay` | 342 | 25,722 | Rewind: recording, timeline, playback, rewind handlers |
| `client/ui` | 245 | 23,965 | Lcui: `widget` 73 / 8,377, `hud` 73 / 6,460, `menu` 20 / 3,100 |
| `client/cosmetics` | 262 | 23,942 | gecko 78 / 4,848, molang 59 / 3,281, emote 46 / 3,727, skin 16 / 1,646, managers |
| `client/util` | 292 | 23,917 | math, IO, colour, collections |
| `client/config` | 248 | 22,111 | `option` 166 / 11,513, `profile` 15 / 3,821, overrides |
| `client/render` | 268 | 21,169 | shaders, pipelines, particles, textures, batching |
| `ichor` | 259 | 15,114 | Lunar's own class patcher/loader |
| `network` | 122 | 14,069 | account/social/service bus outside the game package |
| `client/event` | 391 | 12,092 | event bus and mixin payload types |
| `client/network` | 105 | 11,548 | `apollo` 45 / 5,235, `websocket` 7 / 1,971, `server` 32 / 2,166, mumble |
| `client/other` | 100 | 7,120 | remaining top-level client packages |
| `files` | 63 | 4,772 | file/config plumbing |
| `client/mixin` + `mixin` | 67 | 5,575 | real Minecraft mixins (`v1_8/mixin` 22 / 1,415 is inside the `v1_8` row) |
| `forge` | 75 | 3,139 | Forge entry points |
| `client/account` | 23 | 2,797 | skin/account in-game models |
| `client/chat` | 34 | 2,600 | chat model, conversations |
| `client/rewind` | 37 | 2,536 | rewind handlers |
| `replaymod` | 47 | 1,568 | ReplayMod integration |
| `client/command` | 34 | 1,129 | command parser |
| `altmanager` | 7 | 1,049 | alt manager |
| `loader` | 16 | 623 | dev loader |
| **Total** | **7,779** | **612,885** | |

### 1.3 JAR cross-check

`JAR` is the installed 2.23.41 game jar: 19,465 class files. [LOCAL]

| Package | Classes |
|---|---:|
| `com/moonsworth/lunar` (client 6,170, lib 513, rest obfuscated subpackages) | 7,710 |
| `com/lunarclient/websocket` | 2,615 |
| `com/lunarclient/apollo` | 1,483 |
| `com/lunarclient/dfu` | 484 |
| `com/lunarclient/gameipc` | 382 |
| `com/lunarclient/generated` | 304 |
| `com/lunarclient/common` | 199 |
| `com/lunarclient/adventure` | 80 |
| `com/lunarclient/authenticator` | 34 |
| `com/lunarclient/player` | 21 |
| `com/lunarclient/items` | 14 |
| `com/moonsworth/lunar/mainmenu` | 11 |
| `com/lunarclient/garden` | 7 |
| `com/lunarclient/election` | 6 |
| `com/lunarclient/minecraft` | 8 |
| `com/lunarclient/profiles` | 1 |

The JAR confirms the shape: Lunar's client is ~7.7k classes, and its network/services stack
(websocket + apollo + gameipc + common + generated + authenticator) is another ~5k.

### 1.4 Where the weight is

Three blocks dominate and they all matter for the port [LOCAL]:

1. **Modules and their framework** - `client/framework` + `client/mod` = 2,383 classes / 253,051 lines.
2. **Bridge and driver** - 1,426 classes / 57,096 lines: the Minecraft coupling (mixins are another 89 / 6,990).
3. **UI, cosmetics, replay** - 849 classes / 73,629 lines: the player-facing surface.

---

## 2. Area to Rust target

### 2.1 Ownership table

`Existing` means the crate already exists in the workspace; `new` is proposed.

| Lunar area (REV/JAR) | Rust owner | Java residue |
|---|---|---|
| Option model, config, profiles (`client/config` 248 / 22,111) | **ojbs-core** (`config`, `module_options`, `mods_spec`, `lunar_import`) + `ojbs-launch` for launcher config | none: file IO is Rust |
| Module framework, lifecycle, registry (`client/framework/feature/mod`, `ModsSettings.method1()`) | **ojbs-modules** (new) with the registry surface kept in **ojbs-core** | hook stubs only |
| Modules: combat, hud, misc, movement, player, render, skyblock (`client/mod` 453 / 90,855) | **ojbs-modules**; HUD elements in **ojbs-hud**; world visuals in **ojbs-render** | MC snapshots + draw calls |
| HUD elements, anchors, sizes (`client/ui/hud` 73 / 6,460) | **ojbs-hud** + **ojbs-ui** (element tree) | GL submission |
| HUD editor (`HudEditorScreen`, `HudEditorOverlay`, `HudEditorStateMachine`) | **ojbs-ui** (editor state) + **ojbs-hud** (external host) | input events |
| Mod menu, widgets, screens (`client/ui` 245 / 23,965) | **ojbs-ui** (new) | input + GL |
| Main menu / `com/moonsworth/webosr` (Ultralight HTML host; JAR `mainmenu` 11) | **ojbs-ui** native port, or the launcher's WebView2 | none in-game if native |
| Cosmetics renderer (`cosmetics/gecko` 78 / 4,848, `skin` 16 / 1,646, managers) | **ojbs-render** (math) + **ojbs-cosmetics** (policy) | entity/bone access, texture upload |
| Molang (`cosmetics/molang` 59 / 3,281) | **ojbs-render** (`molang`) | none |
| Emotes and sprays (`cosmetics/emote` 46 / 3,727, `SprayManager`) | **ojbs-cosmetics** + **ojbs-render** (`emote_anim`, `bobj`) | model access, placement raycast |
| Chat and commands (`client/chat` 34 / 2,600, `client/command` 34 / 1,129) | **ojbs-core** (`chat_patterns`, `commands`) | send, click/hover |
| Apollo codecs and handlers (`client/network/apollo` 45 / 5,235; JAR `apollo` 1,483) | **ojbs-core** (`apollo/*`, 38 families) + **ojbs-agent** (`apollo_modules`) | plugin-message send |
| Websocket, social, auth (`network` 122 / 14,069; `client/network/websocket` 7 / 1,971; JAR `websocket` 2,615) | **ojbs-accounts** (`lunar_net`) + **ojbs-agent** for the in-game channel | packet send |
| Server ping/discovery (`client/network/server` 32 / 2,166) | **ojbs-core** (`server_mappings`) + **ojbs-proto** (`status`) | none |
| Driver: holograms, nameplates, highlight (`client/driver` 232 / 27,436) | **ojbs-modules** (`driver`) + **ojbs-render** (billboards) + **ojbs-ui** (world-space text) | per-entity render hook |
| Replay/Rewind (`client/replay` 342 / 25,722; `replaymod` 47 / 1,568; `feature/rewind` 258 / 24,083) | **ojbs-replay** + **ojbs-agent** recording | packet interception |
| Bridge and mixins (`bridge` 1,194 / 29,660; mixins 89 / 6,990) | **ojbs-bridge** (new ABI) + **ojbs-agent** (Rust transformer) | hook stubs + facade |
| Perf patches (Minecraft patched tree; `client/render` 268 / 21,169) | **ojbs-agent** transforms + **ojbs-render** + **ojbs-hud** cache + `tools/native-bench` | GL state only |
| Launcher (separate Electron product [LOCAL, research/85]; JAR `gameipc` 382) | **ojbs-launch** (`game_ipc` already implemented) | none |
| Multi-version `legacy` (794 / 65,475), `v1_7`, `v1_12` | not ported: the product is 1.8.9 | n/a |
| `ichor`, `forge`, `loader` (350 / 18,876) | replaced by **ojbs-agent** (JVMTI) | n/a |

### 2.2 The three new crates, with the API they need

**`ojbs-modules`** - the Lunar feature framework, one module per `AbstractFeature` subclass.

```rust
pub struct ModuleId(pub &'static str);

pub trait Module: Send {
    fn id(&self) -> ModuleId;
    fn category(&self) -> Category;
    fn enabled(&self) -> bool;
    fn set_enabled(&mut self, on: bool);
    fn on_event(&mut self, ev: &GameEvent, state: &ModuleState, out: &mut Outbox);
}
```

`Outbox` is how modules act without touching Minecraft: it collects typed intents
(`SetHudLine`, `DrawBillboard`, `SendChat`, `PlaySound`, `SendPluginMessage`) that the host
(`ojbs-hud` or `ojbs-agent`) executes in order. That keeps every module unit-testable with a fake
state and no JVM.

**`ojbs-ui`** - Lunar's Lcui framework, expressed once and rendered by several backends.

```rust
pub trait UiBackend {
    fn rect(&mut self, r: Rect, color: Color);
    fn text(&mut self, run: &TextRun, at: Pos, style: TextStyle);
    fn texture(&mut self, id: TextureId, quad: Quad, uv: Uv);
    fn scissor(&mut self, r: Rect);
}

pub trait Widget {
    fn layout(&mut self, ctx: &LayoutCtx, bounds: Rect) -> Size;
    fn paint(&self, ctx: &PaintCtx, out: &mut dyn UiBackend);
    fn on_event(&mut self, ev: &UiEvent) -> EventFlow;
}
```

Backends: `ojbs-hud` (Win32 GDI/software canvas, external), an in-game display-list backend
(Java executor), and an offscreen test backend that writes PNGs for pixel diffs.

**`ojbs-bridge`** - the one ABI between Rust and the Java adapter, versioned and testable without a
JVM.

```rust
pub trait GameBridge {
    fn tick(&self) -> TickSnapshot;
    fn world(&self) -> WorldSnapshot;
    fn entities(&self) -> Vec<EntitySnapshot>;
    fn chat(&self, text: &str);
    fn plugin_message(&self, channel: &str, body: &[u8]);
    fn play_sound(&self, id: &str, volume: f32, pitch: f32);
    fn draw(&self, list: &DisplayList);
}

pub const BRIDGE_VERSION: u32 = 2;
```

`DisplayList` is the render batch: state commands, textured/text quads, scissors, matrices. One
`draw` call per frame crosses JNI with the whole list in a direct `ByteBuffer`; nothing in the list
crosses one call at a time. Snapshots are fixed-layout structs written into the same buffer, so a
frame costs a handful of JNI calls, not thousands. [INFERRED]

### 2.3 Existing crates and what they already hold

| Crate | Lines (src / all `.rs`) | `#[test]` matches | Holds today |
|---|---:|---:|---|
| ojbs-core | 57,635 / 57,635 | 744 | module registry and option model, config, HUD model/anchors, Apollo codecs (41 files in `src/apollo`, 38 families), chat patterns, commands, waypoints, staff/teamview, sound, Hypixel/server mappings, Lunar import, cosmetics metadata, input/keys, game state |
| ojbs-launch | 39,545 / 39,545 | 403 | launcher, JRE/assets/profiles/downloads, Win32 GUI, GameIPC client+server |
| ojbs-accounts | 28,589 / 29,681 | 328 | Microsoft/Lunar auth, `lunar_net` websocket/RPC/reconnect/proto, social (friends, conversations), alt manager, skins |
| ojbs-agent | 28,823 / 28,823 | 273 | JVMTI lifecycle, hooks, transformer rules, JNI, helper loader, Apollo client/state, render scene, cosmetics display, replay recording, native kernels |
| ojbs-proto | 13,069 / 16,533 | 144 | protocol 47 framing, handshake/status/login, play packets, crypto, capture, world, mock |
| ojbs-decomp | 15,940 / 16,154 | 135 | class parser/disassembler/emitter, remap, verify, jar tools |
| ojbs-render | 13,694 / 14,415 | 175 | WebP + mcmeta decode, atlas, skinning, gecko, molang, bobj, cloth, emotes animation, easing, OBJ, model parts, preview |
| ojbs-hud | 11,230 / 11,230 | 134 | external Win32 overlay, HUD modules, cache, editor, Lunar anchor model, chrome, fonts |
| ojbs-cosmetics | 10,855 / 10,855 | 116 | catalogue, clips, compat, emotes, playback, equip, item state, sprays, wardrobe, wheel |
| ojbs-apollo-mock | 4,776 / 8,238 | 46 | Apollo mock server over plugin channels |
| ojbs-replay | 6,754 / 8,061 | 88 | `.rewind`/`.mcpr` containers, events, codecs, playback, capture, conversion |
| **Total** | **230,910 / 241,170** | **2,586** | raw counts this session; the README status line reports a curated 156,190 Rust + 24,974 Java and 1,758 tests |

Java adapter today [LOCAL]: 12 files / 44,975 lines, of which the five real sources are
`OjbsScreen.java` 17,876, `OjbsHelper.java` 17,535, `OjbsWorld.java` 5,233, `ojbs/ingame/Boot.java`
2,466 and `Hooks.java` 1,287 (44,397 lines), plus 582 lines of harness stubs. It is not thin yet;
section 3 is how it gets thin.

---

## 3. What must stay Java

### 3.1 The four surfaces

| Surface | Why it must be JVM code | REV evidence | Can it shrink? | Floor [INFERRED] |
|---|---|---|---|---|
| **Injection points** into Minecraft/Forge | The code being patched is JVM bytecode loaded by the game; Forge's event bus is Java | `v1_8/mixin` 22 / 1,415; `bridge` 1,194 / 29,660; `client/mixin` | **Yes, a lot.** `ojbs-agent::transformer` already rewrites classes in Rust with bounded rules (`patches/lunar-v1_8.rules`, `redirect=`, `string=`) and `ojbs-decomp` emits class files. Java mixins become Rust transform rules plus one-line hook stubs. | 150-400 stub lines + rules |
| **Minecraft object access** | Obfuscated fields/methods, signed jar, per-release names; JNI per-field reads are slow | `framework/mod/AbstractFeature` holds `Bridge5_12 mc`; `driver`, `mod` | **Yes.** Snapshot DTOs once per tick/frame; Rust never sees an MC type. Reflection stays in one facade class. | 1,200-2,000 |
| **GL submission** | The GL context is created by LWJGL 2 on the game thread; Minecraft caches its own state | `client/render` 268 / 21,169; `bridge/glintcolorizer` | **Maybe.** Rust can build the whole display list; a Java executor is ~400-800 lines. Direct `opengl32.dll` calls from Rust are technically possible on the same thread [INFERRED] but unproven here: no GL call exists anywhere in `crates/` today [LOCAL, grep]. Spike before committing. | 400-800 (A1) or 0 (A2) |
| **Chat/command send, plugin channel, sound, clipboard** | These are NetHandler/Minecraft methods | `client/chat`, `network/apollo`, `client/audio` | No, they are already one-liners. Rust owns the codec and the decision. | 100-200 |

Minecraft's own font renderer is a fifth case: text can be drawn in Rust if glyph metrics come from
the font sheets (`research/56`, `115`), otherwise Java keeps `FontRenderer` for pixel parity. Either
way it is ≤300 lines.

### 3.2 The minimal Java surface

Target adapter, six responsibilities, ~3,000-5,000 lines [INFERRED]:

| File | Job | Lines |
|---|---|---|
| `ojbs/Hooks.java` | `native` declarations for frame/tick/chat/payload/entity/input events plus 1-line forwarders | 300-700 |
| `ojbs/Bridge.java` | snapshot structs and getters (player, world, entities, inventory, effects, chat, server) + actions (chat, plugin, sound, clipboard) | 1,200-2,000 |
| `ojbs/GlExecutor.java` | drain `DisplayList`, save/restore GL state, issue LWJGL calls, upload atlas updates | 400-800 |
| `ojbs/ingame/Boot.java` | child loader, `System.load` of the agent, lifecycle, fallbacks | 300-600 |
| `ojbs/ForgeEvents.java` | the single Forge listener that forwards to Hooks | 200-400 |
| `ojbs/Font.java` (only if Java text) | glyph widths and `FontRenderer` draw | 100-300 |
| **Total** | | **2,500-4,800** |

That is an ~88-94% cut from today's 44,397. The cut is credible because the biggest current files
are exactly the things Track A moves to Rust: the mod menu and HUD drawing (`OjbsScreen` 17,876),
HUD/module/config logic (`OjbsHelper` 17,535), and world effects (`OjbsWorld` 5,233). [LOCAL]

### 3.3 Why not zero Java

- The game is a Java 8 process; something in it must be a class the JVM can load and the game can call.
- Forge's event bus is Java objects. A Rust agent can transform classes but cannot subscribe to Forge events without a Java listener.
- LWJGL's GL context belongs to the game thread. Rust can call the same `opengl32.dll` entry points, but state ownership remains Minecraft's, so save/restore logic must live next to the game's render loop.
- Anticheat/server compatibility is about packets, not language. The Java adapter does not affect it; a rewritten game would. [INFERRED]

### 3.4 GL from Rust: A1 vs A2

| | A1: Java GL executor | A2: Rust calls `opengl32.dll` |
|---|---|---|
| Evidence | today's helper draws everything | none in `crates/` [LOCAL]; architecture is [INFERRED] |
| Cost | 400-800 Java lines, one JNI batch per frame | zero Java draw code, but function-pointer loading, state tracking and LWJGL context checks must be re-owned |
| Risk | low | medium: GL state corruption, threading, extension lookup |
| Recommendation | **default** | spike only after the bridge is stable; keep A1 behind the same `DisplayList` so the backend can swap |

### 3.5 The web main menu

REV's `com/moonsworth/webosr` (23 files / 414 lines, JAR 38 classes) is an embedded browser wrapper
with `config/UltralightConfig.java` [LOCAL]. The installed 1.8.9 main menu is the HTML host
`com.moonsworth.lunar.mainmenu.ui.qfzdsprmulbzlx`, and research/119 proved it cannot be driven
offscreen in the LWJGL 2 bridge because the browser wrapper is null there [LOCAL, research/119].

So "1:1 main menu" has two honest roads:

1. **Native Rust port of the HTML/CSS design** into `ojbs-ui` (pixel diff against real screenshots, since offscreen rendering is impossible). Owner: ojbs-ui.
2. **WebView2 in the launcher** for out-of-game surfaces, keeping the in-game menu native.

Ultralight itself is a C++ engine with a Java binding; embedding it from Rust is possible but it is a
redistribution and update burden. Recommendation: native port, evidence by screenshot diff. [INFERRED]

---

## 4. Track A - the 1:1 path (recommended)

### 4.1 Milestones

| Milestone | Content | Exit proof |
|---|---|---|
| **M0 substrate (now)** | agent + helper load in-game; HUD model; Apollo codecs; launcher; replay IO; cosmetics math | README "what works today" [LOCAL] |
| **M1 exact data model** | options tree, module registry, HUD defaults, settings persistence, profiles | 176 readable modules / 1,484 options imported and round-tripped; 112 HUD elements laid out |
| **M2 bridge v2 + Java shrink** | display list, snapshot DTOs, hook stubs, helper cut | Java ≤6,000 lines; ≤10 JNI calls/frame; live game draws a Rust HUD |
| **M3 Rust UI** | widget core, mod menu, HUD editor, notifications, keybind capture | mod menu and editor fully Rust-drawn; screenshot diffs; research/82 rows closed |
| **M4 modules 1:1** | all 102 installed modules drawing with Lunar geometry; skyblock depth | 102/102 draw paths; per-module parity tests |
| **M5 cosmetics, driver, Apollo render** | full emote/spray runtime, locker UI, holograms/nameplates/highlight, Apollo visuals | pixel scenes per category; all 38 Apollo families exercised |
| **M6 parity hardening** | replay UI, chat, social, perf, launcher gaps, pixel suite | no known parity gaps; release checklist |

Estimates [INFERRED]: M1 1-2 months, M2 1-2, M3 4-6, M4 5-8, M5 4-6, M6 3-5 single-dev; a swarm
overlaps them but live-game verification serializes M2 and M4.

### 4.2 Already done, by area

Coverage numbers are from the README parity audits (`research/81,82,84,85,86`) and ROADMAP [LOCAL].

| Area | Ours | Lunar | State |
|---|---|---|---|
| Modules by name | 99 / 102 | 102 installed (176 readable) | parity by name |
| Modules actually drawing | 16 | 102 | the big gap |
| Options represented | 1,553 in the model | 1,553 | bridge wiring in progress |
| HUD elements with a draw path | 23 + chat | 52 installed (112 in defaults table) | 0 fully Lunar-exact |
| HUD editor | 10 anchors, multi-select, undo, profiles, snapping | same model | feature parity, defects burning down |
| Apollo | 38 families decoded, 8/9 fixtures byte-identical, 32 typed states | 38 | breadth done, render wiring pending |
| Cosmetics engine | skinning, 33 easings, anim state machine, cloth, emote playback, sprays, 611/611 WebP | full Locker | engine ahead, UI behind |
| Chat | core model, patterns, geometry fixes | full chat | partial |
| Network/auth | `lunar_net` WS/RPC/reconnect, social, Microsoft refresh | full stack | mostly parity |
| Replay | containers, events, playback, capture; agent records `.mcpr`/`.rewind` | Rewind | IO done, UI behind |
| Launcher | 24 parity, 9 better, 14 partial, 15 missing (71 audited) | Electron launcher | ahead in some, behind in MS sign-in |
| Driver | per-entity render hook G-02, cosmetic HUD | holograms/nameplates | partial |
| Performance | HUD FBO cache, native kernels (3.7x transform, 1.25x mesh, 1.2x hash), OptiFine patches | OptiFine + own | measured wins, integration in progress |

### 4.3 Remaining work per area

Scale [INFERRED], one experienced dev: **S** ≤ 1 week, **M** 1-3 weeks, **L** 1-3 months, **XL** > 3 months.

| # | Area | Remaining | Effort | Why |
|---|---|---|---|---|
| 1 | Option/settings exactness | traits, ranges, colour HSB, keybinds, `mods.json` shape, profile clone | **M** | model exists; exactness is detail work |
| 2 | Module framework and lifecycle | registry-driven construction, load states, keybinds, Apollo option broadcast | **M** | base types are known (research/60) |
| 3 | Modules (non-skyblock) | 211 classes / 46,502 lines of module logic and drawing | **L** | 102 modules, each with geometry |
| 4 | Skyblock modules | 242 classes / 44,353 lines | **XL** | largest single block, server-specific |
| 5 | HUD elements | 112 elements, 1,213 option specs, exact text/rows | **L** | geometry is fiddly |
| 6 | HUD editor | state machine, snapping, records, profiles | **M** | editor already exists |
| 7 | Lcui UI framework | widgets, screens, scrolling, animation, input routing | **XL** | 245 classes, every menu depends on it |
| 8 | Mod menu | tabs, search, list, profiles, 28 option widget types | **L** | after 7 |
| 9 | Cosmetics engine glue | model transforms, cube UV, gecko upload, cloth determinism, emote timeline, sprays | **M** | math already ported |
| 10 | Cosmetics UI | locker, wardrobe, wheel, preview | **L** | full Lunar Locker |
| 11 | Chat | conversation model, embeds, stickers, input, click/hover | **M** | 34 classes |
| 12 | Apollo render wiring | every family applied to a draw path | **M** | handlers and state exist |
| 13 | Websocket/social/friends UI | friend list, party, presence, DMs | **L** | transport done, UI not |
| 14 | Replay playback UI | timeline, rewind, export, keyframes | **L** | IO done |
| 15 | Driver | holograms, nameplates, highlight, beam/border | **L** | 232 classes, render-heavy |
| 16 | Bridge v2 + Java shrink | ABI, facade, display list, hook stubs | **M** | enabling work, high leverage |
| 17 | Launcher gaps | 15 missing + 14 partial, MS sign-in | **M** | feature work, not architecture |
| 18 | Perf/rendering integration | OptiFine interactions, batching, shader passes | **L** | needs live profiling |
| 19 | Multi-version `legacy` | 794 classes / 65,475 lines | **deferred** | 1.8.9 is the product; a 1.7/1.12 port is a separate build |
| 20 | `ichor`/`forge`/`loader` | 350 classes / 18,876 lines | **replaced** | our JVMTI agent is the loader; no 1:1 port needed |

Sum of the in-scope rows: two XL, seven L, eight M -> ~20-30 dev-months with integration and
parity verification [INFERRED]. Calendar: 6-12 months with a parallel swarm, 18-30 single-dev.

### 4.4 Risks

| Risk | Likelihood | Effect | Mitigation |
|---|---|---|---|
| Lunar version drift (REV 2.22.35 vs JAR 2.23.41; every release renames) | high | hooks and defaults rot | keep obfuscated constants in isolated mapping tables; pin a reference version; fallback UI when a name is missing (already the pattern in Boot) |
| JNI crossing budget | medium | frame time | one batch per frame; snapshots into direct buffers; measure with the live rig |
| GL state ownership | high | visual corruption | save/restore around every pass (already done in OjbsWorld); A1 executor owns state |
| Pixel parity (font metrics, rounding, scaling) | high | "looks the same" fails | golden PNG suite; research/56, 115, 117 as the outside references |
| Java 8 runtime (major 52, no modern APIs) | medium | helper won't load on `jre-legacy` | keep the Java 8 target check in CI; agent tested on 17 today, must be verified on 8 |
| Obfuscated/unreadable behaviour (5,778 quarantined files) | medium | missing semantics | jar decompile + obfuscated-name dossiers; parity tests against real Lunar screenshots |
| HTML main menu cannot be tested offscreen | high | slow parity loop | native port + in-game screenshot diff only |
| Legal/redistribution | medium | release blocked | research only; no Lunar jar content in the product; constants isolated (ROADMAP release prep) |
| Estimates | high | planning slips | re-audit after M2; the delta is in UI and skyblock |

---

## 5. Track B - fully native Rust game

### 5.1 What it takes

A Rust Minecraft 1.8.9 client plus Lunar's feature set. The engine alone:

| Subsystem | Ours today | Needed |
|---|---|---|
| Protocol 47 | `ojbs-proto`: framing, handshake, status, login, play packet set, crypto, capture [LOCAL] | complete client-bound/out-bound play handling, compression, encryption, keep-alive |
| World and chunks | partial world types in `ojbs-proto` [LOCAL] | chunk store, palettes, lighting, block states, meshing |
| Renderer | `ojbs-render`: WebP/mcmeta, atlas, models, skinning, animation [LOCAL] | GPU device, pipelines, chunk passes, entity/item/block renderers, particles, sky, shaders |
| Entities | `ojbs-core::game_state` DTOs [LOCAL] | entity registry, interpolation, animation, AI-free client physics |
| Physics and tick | none | 20 TPS loop, player movement, collisions matching 1.8.9 |
| Sound | registry in `ojbs-core::sound` [LOCAL] | OpenAL engine, streaming OGG |
| Input | key tables in `ojbs-core::keys` [LOCAL] | windowing, raw input, controller |
| UI | `ojbs-ui` skeleton is a Track A deliverable | all vanilla screens + Lunar's |
| Assets/resource packs | WebP/texture decode [LOCAL] | pack loading, models, lang, fonts |
| Integrated server | none | singleplayer world |
| Auth | `ojbs-accounts` [LOCAL] | reuse |
| Anticheat compatibility | n/a | GrimAC/vanilla-parity physics harness |

Then every Lunar feature must be re-expressed against this new engine: cosmetics need a new entity/bone model, HUD needs new hooks, Apollo still works (it is network-only), replay needs new event sources.

### 5.2 What is lost for 1:1

- **Renderer parity is impossible.** Lunar is Minecraft's fixed-function OpenGL 2.1 path plus OptiFine and Lunar's own shader pipeline (`client/render` 268 / 21,169). A wgpu/D3D12 renderer is a different pipeline: different precision, blending, fog, shader semantics. Pixel-identical Lunar output cannot be guaranteed, only approximated. [INFERRED]
- **Java mod/Forge ecosystem is gone.** Lunar's own bridge is built around Minecraft classes (`bridge` 1,194 classes). A Rust client is a different modding world.
- **Server/anticheat behaviour** depends on matching 1.8.9 physics and packet timing exactly; a rewrite risks flags that the Java path never sees. [INFERRED]
- **WebOSR main menu** would be re-created or embedded anyway.
- **Lunar's jar cannot be a reference at runtime**; every behaviour must be re-derived.

### 5.3 References

Both facts below are from research/89 [WEB], not re-fetched here:

- **makoclient/makoclient** - Rust 1.8.9 client, protocol 47, GPL-3.0. 61 built-in mods, 1,400+ differential scenes against real 1.8.9, Grim harness, integrated server, launcher. It is the strongest proof that a Rust 1.8.9 client is real, and the strongest architectural reference for a mod registry + HUD in Rust. GPL-3.0 means concepts only for our closed build.
- **lettingtimetell/aero-client** - Rust + wgpu/winit 1.8.9 (and 1.7.10) client, GPL-3.0, 76 mods, fractional widget layout, modmenu/screens. Same caveat.

Neither is a Lunar replica. Neither has Lunar's HUD geometry, Apollo, cosmetics catalogue or WebOSR menu. They prove feasibility, not parity.

### 5.4 Effort and verdict

research/39 [LOCAL doc, sources WEB] estimates a 1.8.9 Rust client at 3-5 months minimum viable and 10-16 months playable for one dev, and says beating the JVM path on features is a multi-year fight. Add Lunar's 7,779 classes of behaviour reimplemented: **24-36+ months** single-dev [INFERRED].

Verdict: Track B is a different product - a Rust Minecraft client, not Lunar Client 1:1. Keep it as a long-term R&D lane only. Track A is the answer to the owner's requirement.

---

## 6. Crate graph and responsibilities (Track A)

### 6.1 Dependency graph

Layers: a crate only depends on the layer below it. Arrows are "depends on".

```
LAYER 0   ojbs-core                      (domain types, options, config, Apollo codecs, HUD model, chat, commands, waypoints)

LAYER 1   ojbs-proto        ojbs-render        ojbs-bridge
          (wire 47)          (assets, math)      (JNI ABI, DTOs, display list)

LAYER 2   ojbs-replay ──► ojbs-proto
          ojbs-ui     ──► ojbs-core, ojbs-render
          ojbs-modules──► ojbs-core
          ojbs-cosmetics ──► ojbs-core, ojbs-render
          ojbs-accounts   (standalone network/auth/social)
          ojbs-decomp     (standalone tooling)

LAYER 3   ojbs-hud   ──► ojbs-core, ojbs-ui, ojbs-modules, ojbs-render
          ojbs-agent ──► ojbs-bridge, ojbs-modules, ojbs-ui, ojbs-cosmetics, ojbs-render, ojbs-replay
          ojbs-launch──► ojbs-accounts, ojbs-decomp
          ojbs-apollo-mock ──► ojbs-core, ojbs-proto
          tools/native-bench (perf lab)
```

In-game runtime shape:

```
┌──────────────────────────── JVM (Java 8) ────────────────────────────┐
│  Minecraft 1.8.9 + Forge + OptiFine                                  │
│      │ hooks (Rust transform rules inject calls)                     │
│      ▼                                                              │
│  Java adapter  ~3-5k lines: Hooks, Bridge, GlExecutor, Boot          │
└──────▲──────────────────────────────────────────────────────────────┘
       │ JNI: few batched calls per frame (snapshots in, display list out)
┌──────┴──────────────────── ojbs-agent (Rust cdylib) ────────────────┐
│ JVMTI lifecycle · transformer rules · JNI · Apollo dispatch/state   │
│  ▲            ▲              ▲              ▲            ▲           │
│  │            │              │              │            │           │
│ ojbs-bridge  ojbs-modules   ojbs-ui     ojbs-cosmetics  ojbs-replay │
│  │            │              │              │                        │
│  └────────────┴──────┬───────┴──────────────┘                        │
│                      ▼                                               │
│                   ojbs-core ◄── ojbs-render                          │
└──────────────────────────────────────────────────────────────────────┘
        ojbs-hud (external overlay process) ──► ojbs-ui + ojbs-core
        ojbs-launch (launcher process) ──► ojbs-accounts
```

### 6.2 Per-crate responsibilities

| Crate | Track A responsibility | Lunar source area | Status |
|---|---|---|---|
| **ojbs-core** | domain types, exact option tree, config/profiles, Apollo codecs, HUD model/anchors, chat/commands, waypoints, serverdata, sound/input tables | `client/config`, `client/network/apollo` (codecs), `client/chat`, `client/command`, `client/ui/hud` model, `network/server` | existing, 57.6k lines |
| **ojbs-modules** (new) | module framework and lifecycle, all module logic, driver features, keybinds | `client/framework/feature/mod`, `client/mod`, `client/driver` logic | to create |
| **ojbs-ui** (new) | widget tree, screens, layout, theme tokens, animations, HUD editor state, mod menu, main menu native port | `client/ui`, `client/framework` UI parts, `webosr` | to create |
| **ojbs-render** | asset decode, atlas, text/mesh geometry, molang, gecko, skinning, cloth, bobj, easing, animation state | `client/cosmetics/{gecko,molang,skin,emote}` math, `client/render` | existing, 14.4k |
| **ojbs-cosmetics** | catalogue resolution, wardrobe, equip, emote playback, sprays, appearance API | `client/cosmetics` managers, `SprayManager` | existing, 10.9k |
| **ojbs-hud** | external Win32 overlay host, HUD element drawing and editor via ojbs-ui, fonts/chrome | `client/ui/hud`, `client/mod/hud`, design language | existing, 11.2k |
| **ojbs-bridge** (new) | JNI ABI, snapshot DTOs, display list encoding, event pump, bridge handshake/version | `bridge`, `v1_8/mixin` contract side | to create |
| **ojbs-agent** | JVMTI lifecycle, transform rules, JNI, helper loader, Apollo dispatch/state, in-game replay recording | `v1_8/mixin`, `ichor` (replaced), `client/network/apollo` handlers | existing, 28.8k |
| **ojbs-proto** | 1.8.9 wire for replay/tools/mock/ping | not ported; supports replay | existing, 16.5k |
| **ojbs-replay** | `.rewind`/`.mcpr` containers, events, playback, capture | `client/replay`, `replaymod`, `feature/rewind` | existing, 8.1k |
| **ojbs-accounts** | auth, websocket/RPC/social transport | `network`, `client/network/websocket`, `altmanager` | existing, 29.7k |
| **ojbs-launch** | launcher UI/CLI, JRE/assets/profiles, GameIPC | launcher product, `gameipc` | existing, 39.5k |
| **ojbs-decomp** | class parsing/emitting/remapping/verify | tooling | existing, 16.2k |
| **ojbs-apollo-mock** | Apollo server mock for codec tests | test infrastructure | existing, 8.2k |

---

## 7. Next 10 porting steps

Ordered by dependency: data model first, then the bridge that lets everything else land in Rust,
then UI and the feature blocks. Each names the Lunar source, the Rust destination and the proof.

| # | Lunar source | Rust destination | Proof |
|---|---|---|---|
| 1 | `client/config/option` 166 / 11,513: `AbstractOption`, codecs, `ColorOption` (alpha forcing, chroma, 0.015 HSB tolerance), `KeyBind` `{alt,shift,control,value}`, number ranges, traits | `ojbs-core` exact option tree | round-trip the three shipped profile `mods.json` files value-stable; HSB/keybind golden tests |
| 2 | `client/framework/feature/mod` 799 / 68,906 + `config/ModsSettings.method1()` module list | `ojbs-modules::registry` | snapshot equals `research/data/lunar-reversal-modules.json` (176 modules / 1,484 options); enable/disable lifecycle tests |
| 3 | `client/ui/hud`: `HudAnchor` (10 anchors, PAD 2.0, reach 30.0), `HudElementBase`, `HudSize`, `TypedHudRenderer` | `ojbs-hud` model + `ojbs-ui` element tree | layout golden for 112 elements on 3 profiles (research/117 data); 4-element pixel diff against research/116 |
| 4 | `bridge` 1,194 / 29,660 + `v1_8/mixin` 22 / 1,415 | `ojbs-bridge` ABI v2 + Java adapter | display-list and snapshot unit tests; Java source ≤ 6,000 lines; ≤ 10 JNI calls per frame measured; live game draws a Rust HUD |
| 5 | `client/ui/widget` 73 / 8,377 + `LcuiScreen` + animation primitives | `ojbs-ui::widget` | offscreen PNG against the menu spikes (research/64, 96); hit-test corpus; animation tests |
| 6 | `client/ui/menu/ModMenuWidget` 20 / 3,100 + option widgets (28 types) | `ojbs-ui::screens::mod_menu` | all 1,553 options render; search/sort/profile flows; screenshot diff |
| 7 | `client/ui/hud/HudEditor*` (screen 291 lines, overlay snap 5.0 / 2.0, state machine) | `ojbs-ui::hud_editor` | snap/undo/redo unit tests; research/82 parity rows closed |
| 8 | `client/cosmetics`: `CosmeticModelRenderer`, `ClothCloakSolver` (5x8, 2 iterations, damping 0.95/0.75, gravity 0.015), `CustomizableCube`, gecko `BedrockModel`, `MolangRuntime` (20 TPS), `EmoteAnimator` | `ojbs-render` + `ojbs-cosmetics` | numeric goldens (cloth determinism, hat transforms), molang corpus, gecko JSON parse, emote timeline windows |
| 9 | `client/network/apollo` 45 / 5,235: 42 handler classes, `ApolloModuleManager`, `ProtoConverter` | `ojbs-core::apollo` + `ojbs-agent::apollo_modules` | every family fixture round-trip; `ojbs-apollo-mock` scenario; HELP/dispatch table test (no handler outside the table) |
| 10 | `client/chat` 34 / 2,600 + `client/command` 34 / 1,129: `ConversationManager`, `CommandParser`, argument parsers, completer | `ojbs-core::{chat_patterns, commands}` | command parse corpus; chat pattern tests; click/hover event model tests |

After these ten: replay playback UI (`client/replay`), driver (`holograms`, `nameplates`, `highlight`), social/friends UI, cosmetics Locker, launcher gaps, perf integration.

---

## 8. Evidence appendix

### 8.1 Commands that produced the numbers

```powershell
# Lunar's own code, both REV trees
Get-ChildItem "$rev\com\moonsworth" -Recurse -File -Filter *.java |
  Group-Object <path prefix> | ForEach-Object { lines = ($_.Group | Get-Content | Measure-Object -Line).Lines }

# Jar cross-check
Get-ChildItem "$env:TEMP\lunar-re" -Recurse -File -Filter *.class | Group-Object <package prefix>

# Ours
Get-ChildItem crates -Directory | ForEach-Object {
  (Get-ChildItem $_ -Recurse -File -Include *.rs | Get-Content | Measure-Object -Line).Lines
}
Select-String -Path (Get-ChildItem crates -Recurse -Include *.rs).FullName -Pattern '#\[test\]' -AllMatches
Select-String -Path crates\*\src\*.rs -Pattern 'opengl32|glBegin|glDrawArrays|glTexImage2D|wglGetProcAddress'
```

### 8.2 Negative findings (recorded, not invented around)

- No OpenGL call exists in any `crates/*.rs` today; all drawing is Java/LWJGL or Win32 GDI. [LOCAL]
- `ojbs-core` has no Lunar-style option tree type yet; it has `mods_spec::OptionKind` and `module_options`. [LOCAL]
- The mod menu / HUD editor is still Java (`OjbsScreen.java` 17,876 lines). [LOCAL]
- The main menu is an HTML/Ultralight surface and cannot be rendered offscreen in the LWJGL 2 bridge. [LOCAL, research/119]
- No Lunar launcher code exists in REV or JAR; the launcher is a separate Electron product. [LOCAL, research/85]
- REV contains duplicate classes between main and reference trees (199 matching file names); counts are upper bounds. [LOCAL]
- Lunar's multi-version support (`legacy` 794 / 65,475) and its loader (`ichor` 259 / 15,114) are not needed for a 1.8.9 1:1 build; they are replaced by our agent or deferred. [INFERRED]

### 8.3 Open questions for the next pass

1. Can Rust call `opengl32.dll` on the game thread without breaking LWJGL's state? Needs a spike (A2).
2. What is the exact JNI cost per frame of a display list? Needs the live rig.
3. Does Lunar's 2.23.41 option set differ from REV 2.22.35 in values (not just names)? Needs a profile diff.
4. How much of the HTML main menu can be diffed without a browser? Needs screenshots from a real run.
5. How many of the 342 replay classes are Rewind-specific vs ReplayMod generic? Needs a per-file read.

### 8.4 Line-count reconciliation

The README status line reports 156,190 Rust lines / 24,974 Java helper lines / 1,758 tests, while this
doc counts 241,170 `.rs` lines, 44,975 Java lines and 2,586 `#[test]` matches. Both are honest with
different filters: the status figure is a curated source count, this one counts every file under
`crates/` (tests, examples, benches) and every line in `java/` (including harness stubs). For
architecture decisions the ratios matter, not the absolute: Rust is ~5x the Java, and the target is
~10x.
