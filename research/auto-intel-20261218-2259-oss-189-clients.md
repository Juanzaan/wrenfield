# Auto-intel 2026-12-18 22:59 - OSS 1.8.9 clients: HUD/UI code worth porting (rotation #2)

Scope: legitimate 1.8.9 client/mod source only (no cheats, no anti-cheat evasion). Read via GitHub
raw/API and the Modrinth API. No downloaded binary was executed; no repo file was modified.
Tags: [WEB] read this pass from the listed URL; [LOCAL] read in this checkout; [INFERRED] reasoned
from the artifact/name, not observed at runtime.

Rotation choice: of the 8 areas, #2 has the fewest dossiers (18, 79, 89, 101 = 4 files; #1=6, #3=7,
#4=6, #5=10, #6=8, #8=9), and #7 was just covered by `auto-intel-20261218-2157-launcher-internals.md`.

## 1. What is new since our last docs

Baseline: `research/89-intel-oss-clients.md` and `18-oss-harvest.md`, both 2026-12-18. GitHub and
Modrinth were re-read at 22:5x; the deltas are hours old, not days.

| Item | Now | In 89 / 18 | Tag |
|---|---|---|---|
| `sebyaka864/corvid-client` | `0.11.137`; commits 2026-12-19T00:15Z "Small fixes from a review of the latest features", 00:11Z "Singleplayer worlds open without waiting for terrain", 2026-12-18T23:55Z "Mods list Disable button no longer flashes" | 89 recorded `0.11.127` (2026-12-18) | [WEB] |
| `makoclient/makoclient` | pushed 2026-12-19T01:28Z; commits include PR #501 `fix/1211-shots-dev-build` and #496 `feat/1211-mount-play` | 89 recorded a merge of `feat/1211-break-place`, release 0.1.31 | [WEB] |
| `Polyfrost/OneConfig` | pushed 2026-12-18T23:50Z; new commits "feat(ui): add a public TilePicker (#1593)", "feat(ui): add public effect and item catalogs (#1594)", "chore: remove unused fade_in_blur shader" | 89 recorded commit #1594 only | [WEB] |
| `Polyfrost/EvergreenHUD` | pushed 2026-12-18T18:20Z; "feat(hud): replay hud state through keyframe sync (#304)" (17:22Z) | not in 89 | [WEB] |
| Modrinth 1.8.9 files | `PolyZoom 1.0.5` and `Legacy GUI Blur 6.3.8+mc1.8.9-fabric` published 2026-12-19T00:44Z; `Legacy Tooltip Scroll 1.1.1` 00:13Z; `Custom Block Highlight 2.98+1.8.9` 2026-12-18T18:08Z | none of these four named in 89/18 | [WEB] |
| New OSS 1.8.9 client repos | none found beyond 89's list in this pass (checked the Modrinth updated feed and the four tracked repos) | 89's 20-row status board | [INFERRED] limited check |

Repo facts re-read from the GitHub API [WEB]: corvid MIT, 4,982 KB, 0 stars, pushed 2026-12-19T00:15Z;
makoclient GPL-3.0, 159,190 KB, 8 stars; aero-client GPL-3.0, 37,195 KB, pushed 2026-12-18T01:59Z;
OneConfig NOASSERTION (LGPL-3.0 + Additional Terms per 89), 339 stars, default branch `v1`;
Chatting GPL-3.0, 46 stars; EvergreenHUD GPL-3.0, branch `oneconfig`.

## 2. Exact sources

Web [WEB]:
- `https://api.github.com/repos/{sebyaka864/corvid-client,makoclient/makoclient,Polyfrost/OneConfig,Polyfrost/EvergreenHUD,lettingtimetell/aero-client,Polyfrost/Chatting}`
- `https://api.github.com/repos/<repo>/commits?per_page=3` and `/git/trees/<branch>?recursive=1`
- `https://raw.githubusercontent.com/sebyaka864/corvid-client/main/mod/src/corvid/{Modules,HudCache,HudModule}.java`
- `https://raw.githubusercontent.com/Polyfrost/OneConfig/v1/modules/hud/src/main/kotlin/org/polyfrost/oneconfig/api/hud/v1/HudStyle.kt`
- `https://raw.githubusercontent.com/makoclient/makoclient/main/crates/mako-mods/src/catalog.rs`
- `https://raw.githubusercontent.com/lettingtimetell/aero-client/main/mc-rs/crates/mc-ui/src/widget/fractional/{draw.rs,list.rs}`
- `https://raw.githubusercontent.com/Polyfrost/Chatting/main/docs/chattabs.md`
- `https://api.modrinth.com/v2/search?facets=[[versions:1.8.9]]&index=updated&limit=25`, plus `/project/<slug>` and `/project/<slug>/version` for the six 1.8.9 projects named below.

Local [LOCAL]: `research/81-module-parity-matrix.md`, `82-hud-editor-parity-matrix.md`,
`84-superiority-register.md`, `85-launcher-parity-matrix.md`, `86-lunar-public-feature-parity.md`,
`46-lunar-gap-register.md`, `89-intel-oss-clients.md`, `18-oss-harvest.md`.
No client source was available locally: `%TEMP%\swarm\web` clone dirs are empty except
`Lunar-Client-Reversal` (12,628 files, a tool repo, not client code) [LOCAL].

## 3. Extracted intel (code-level, not just paths)

### 3.1 OneConfig HUD style defaults [WEB raw, `v1`]

`HudStyle.kt` is 232 lines. Verified defaults: `font = Font.Minecraft`, `textColor = 0xFFFFFFFF`,
`shadow = false`, `shadowColor = 0x40000000`, `background = true`, `backgroundColor = 0x80000000`,
`border = false`, `borderColor = 0xFF000000`, `borderSize = 1f`, `radius = 4f`, `padding = 4f`,
`scale = 1f`, `textScale = 1f`, `caseType = 0`, `shadowOffsetX/Y = 2f`, nullable per-side
`paddingTop/Bottom/Left/Right = null`, `useGuiScale = true`, `fontFamily = ""`. Fields are
duplicated as `@Deprecated(..., level = HIDDEN)` for binary compatibility.

Against our look layer [LOCAL 84/56]: we have 10 anchors, PAD 2, radius 4.0, alpha floor 4,
per-character chroma. Deltas worth adopting: padding default 4 with per-side overrides, shadow
offset as separate x/y, border size as a float.

### 3.2 corvid HUD cache [WEB raw, MIT]

`HudCache.java` is 176 lines with 8 methods (`alphaSrc`, `alphaDst`, `bindTarget`, `glBlend`,
`draw` x2, `create`, `drawPicture`). Core refresh:

```java
if (resized || now - drawnAt >= 1e9 / refreshRate) { ... }
```

The HUD is rendered into a framebuffer at `refreshRate` instead of every frame; a resize invalidates
the picture. Text uses `tryBlendFuncSeparate(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, GL_ONE,
GL_ONE_MINUS_SRC_ALPHA)`; hotbar items use `tryBlendFuncSeparate(770, 771, 1, 0)` because items
carry 3D depth. Our HUD FBO already refreshes at 20 Hz [LOCAL 84/73], but 73 records no
resize-invalidation rule and no item-vs-text blend split; those are the two concrete steals.

### 3.3 corvid module registry [WEB raw]

`Modules.java` is 203 lines; the current revision has **68** `new <Class>(` registrations
(regex count). 89 recorded "94 `new` occurrences" [INFERRED]; the counts come from different
revisions/regexes, so use 68 for the current file and re-count before quoting. Registered classes
include 23 HUD classes (FpsHud, CpsHud, KeystrokesHud, PotionHud, CoordinatesHud, PingHud,
ClockHud, ServerHud, ComboHud, ReachHud, SpeedHud, MemoryHud, ItemCounterHud, CompassHud,
InventoryHud, SaturationHud, SessionHud, DayHud, PackHud, PlayerCountHud, CustomTextHud,
ArmorHud, StopwatchHud) plus Chat/Scoreboard/TabList/OldAnimations/Waypoints/Fog and other features.
`HudModule.java` (178 lines) keeps position in `public float x, y, scale = 1`.

### 3.4 makoclient mod registry contract [WEB raw, GPL-3.0]

`crates/mako-mods/src/catalog.rs` is 2,197 lines with 67 `ModInfo` occurrences (README claims 61
player mods). The struct:

```rust
ModInfo { id, name, description, category, new, hud: Option<(f32, f32)>, settings: &'static [SettingDef] }
```

Helpers: `setting(key)` and `movable_hud()` (`hud.is_some() || BOSS_BAR || SCOREBOARD`).
`SettingKind` variants verified in the file: **Toggle, Color, Key, Range, Choice** (5).
`STYLE_KEYS` has 7 entries: `background`, `blur`, `background_color`, `text_color`, `border`,
`border_color`, `match_theme`.

Against ours [LOCAL 84]: `OptionKind` has 9 variants but the Java bridge accepts 5
(`boolean/int/float/enum/color`), and 25 option pairs exist. The makoclient schema is a compact
target for mapping our option kinds and adding per-mod style overrides.

### 3.5 aero-client fractional layout [WEB raw, GPL-3.0]

`mc-rs/crates/mc-ui/src/widget/fractional/` contains `mod.rs`, `draw.rs` (430 lines),
`list.rs` (1,396 lines) and `shader.wgsl`. Numeric literals in `list.rs` include `0.05`, `0.02`,
`0.01`, `0.995`, `0.75`, `0.5`, `1.5` - fractional thresholds/clamps, not pixels [INFERRED from the
unit name and their use alongside `0.0/1.0`]. Our editor snaps in pixels (5 px centre, 2 px edge)
[LOCAL 84]; fractional snapping is gui-scale independent.

### 3.6 Chatting chat tabs [WEB raw docs, GPL-3.0]

`docs/chattabs.md` is 256 lines and documents schema versions 2 through 6 (current v6, Chatting
1.4.2-beta5). Tab JSON: `enabled`, `name`, `unformatted`, `lowercase`, `color`, `hovered_color`,
`selected_color`, and `starts[]` - a list of chat prefixes such as `"§r§9Party §8> "` that route a
message into the tab. File location moved from `W-OVERFLOW/Chatting/chattabs.json` to
`OneConfig/profiles/{PROFILE}/chattabs.json`. Read the model, not the code: GPL-3.0.

### 3.7 Fresh 1.8.9 Ornithe mods on Modrinth [WEB api]

All six returned by the `versions:1.8.9` facet with a real 1.8.9 file; version is the latest 1.8.9 one.

| Project | 1.8.9 version | Published | Downloads | Maps to our row |
|---|---|---|---|---|
| PolyZoom (1.8 Zoom) | 1.0.5 | 2026-12-19T00:44Z | 49,468 | `zoom` ROW-ONLY |
| Legacy GUI Blur | 6.3.8+mc1.8.9-fabric | 2026-12-19T00:44Z | 45,482 | `menu-blur` ROW-ONLY |
| Legacy Tooltip Scroll | 1.1.1 | 2026-12-19T00:13Z | 40,258 | `scrollable-tooltips` ROW-ONLY |
| Custom Block Highlight | 2.98+1.8.9 | 2026-12-18T18:08Z | 784,748 | `block-outline` ROW-ONLY |
| Overlay Tweaks | 2.0.1 | 2026-10-03 | 778,594 | `overlay-mod` ROW-ONLY |
| Mount Opacity | 1.2.3-hotfix.1 | 2026-10-21 | 670,460 | no row (ride transparency) |

Sources: PolyZoom `github.com/Polyfrost/PolyZoom`, GUI Blur `github.com/Polyfrost/Blur`,
Tooltip Scroll `github.com/Polyfrost/Tooltip-Scroll-Fabric/tree/1.8.9`, Custom Block Highlight
`github.com/Tektonikal/CustomBlockHighlight`, Overlay Tweaks/Mount Opacity on Codeberg
(MicrocontrollersDev). Licenses were not read this pass - check before porting.

## 4. Compare against current status

| Doc | Current number | What this pass adds |
|---|---|---|
| 81 | 121 registry rows = 23 implemented + 98 inert; 25 option pairs vs 1,553 Lunar options; 16/102 Lunar modules draw | Four ROW-ONLY rows now have a named 1.8.9 reference implementation: `zoom`, `menu-blur`, `scrollable-tooltips`, `block-outline` |
| 82 | 23 HUD elements, none FULL; Java editor has 11 anchors vs helper 10; no scale handle; six P0 defects | OneConfig defaults give the missing style fields; corvid gives the FBO invalidation rule |
| 84 | P0: numeric bridge (266 options), draw depth, per-entity hook, HUD inner caches; HUD look layer marked equal | The look layer is equal on padding/radius but not on per-side padding, shadow x/y, border size |
| 85 | 71 launcher features: 24 parity, 9 better, 14 partial, 15 missing, 9 dropped | Nothing new (launcher covered by the 21:57 auto-intel) |
| 86 | 99 public mods, 0 FULL, 16 draw; Apollo 19 PARTIAL / 16 MISSING; cosmetics 10 PARTIAL / 2 MISSING | Chat tabs have a verified public data model to port; note 86's line "research/82 does not exist" is stale - 82 is present (63,165 B) |
| 46 | Gap register by area | No count changes; the four reference implementations shorten four HUD rows |

## 5. Ranked top-5

| # | Item | Why | Effort |
|---|---|---|---|
| 1 | Port the four 1.8.9 Ornithe mods as references for `zoom`, `menu-blur`, `scrollable-tooltips`, `block-outline` | All four are ROW-ONLY in 81, self-contained, and freshly published for 1.8.9; direct module parity for little code | S each |
| 2 | Chat tab strip from Chatting's `chattabs.json` model | 84/86 rank chat surface P1; schema v6 verified with prefix routing and per-state colours | M |
| 3 | HUD style + cache deltas: per-side padding, padding 4, shadow x/y, border size (OneConfig); resize invalidation and text/item blend split (corvid) | Touches the P0 HUD cache item in 84 and every element at once | S-M |
| 4 | Adopt makoclient's registry contract: 7 ModInfo fields, 5 SettingKind, 7 STYLE_KEYS, `hud: Option<(f32,f32)>` | Aligns our 121-row registry and option model with a working Rust client | S |
| 5 | Fractional snapping in the HUD editor from aero's `widget/fractional` | Fixes gui-scale dependence of the current 5 px / 2 px snap | S-M |

Do not port: EvergreenHUD's sampled `oneconfig` branch shows modern 1.21 mixins
(`Mixin_ClientPacketListener_...`), so 84's "43 elements" figure was not re-verified here
[INFERRED]; Chatting and the Polyfrost mods are GPL - read the design, write our own.

## 6. Summary

1. Rotation #2 picked: only 4 OSS-client dossiers exist; #7 was already covered by the last auto-intel.
2. No new OSS 1.8.9 client repo appeared; the deltas are releases and commits in the tracked repos.
3. corvid is now 0.11.137 (was 0.11.127); makoclient and OneConfig also pushed within the last hours.
4. Four fresh 1.8.9 Ornithe mods map exactly onto four of our ROW-ONLY modules.
5. corvid's HUD cache is an FBO refreshed at `1e9 / refreshRate` with resize invalidation.
6. OneConfig's HudStyle defaults: radius 4, padding 4, border 1, shadow offset 2/2, bg 0x80000000.
7. makoclient's registry is ModInfo + 5 SettingKind + 7 STYLE_KEYS + optional HUD coordinates.
8. aero's fractional widget uses unit-interval thresholds (0.05, 0.02, 0.01, 0.995).
9. Chatting documents a v6 chat-tab JSON with prefix routing - the chat surface gap has a model now.
10. Our counts are unchanged (121 rows, 23 implemented, 25 option pairs); the win is four reference implementations and two HUD-cache details.
