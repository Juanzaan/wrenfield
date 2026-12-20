# auto-intel 20261219-2112 - HUD + menu design patterns

Worker: permanent intel sweep pass. Repo: `C:\Users\jpzan\Downloads\ojbs-lunarclient making`.
Date: 2026-12-19 21:12 local. Scope: one focused intel/steal/RE pass on HUD + menu design patterns.

Constraints honoured: `docs/SWARM-STOP` absent (`GO`) [LOCAL]; no `crates/`, `java/`, existing
`research/*.md` or assets modified; this is the only new file; scratch dir `%TEMP%\swarm\auto`
created but unused (no downloaded artifact needed extraction); no downloaded binary was executed;
Lunar-only public material was read, no cheat or anti-cheat evasion involved.

Tags: **[WEB]** read from a live page/repo this pass; **[LOCAL]** read in this checkout or an
artifact on this machine; **[INFERRED]** reasoned from the sources, not directly measured.

---

## 0. Topic pick

`research/` holds **137** `.md` dossiers [LOCAL: `Get-ChildItem research -Filter *.md`]. Six are
auto-intel files, and their topics are already taken:

| recent auto-intel file | topic it covers |
|---|---|
| `research/auto-intel-20261218-2157-launcher-internals.md` | launcher/network internals |
| `research/auto-intel-20261218-2259-oss-189-clients.md` | OSS 1.8.9 client code |
| `research/auto-intel-20261219-0004-renderer-hotpaths.md` | 1.8.9 renderer hot paths |
| `research/auto-intel-20261219-1816-lunar-mappings-ecosystem.md` | Lunar updates/mappings/leaks |
| `research/auto-intel-20261219-1922-apollo-protocol-schemas.md` | Apollo/protocol schemas |
| `research/auto-intel-20261219-2018-189-performance-native.md` | 1.8.9 performance mods/native techniques |

The candidate list also includes cosmetics/emotes/waypoints/chat data. **HUD/menu design
patterns** was picked because it is the only candidate with no auto-intel coverage at all and it
sits under the largest cluster of missing rows in the gap register (46 UI + HUD sections) and the
HUD parity matrix (82). Cosmetics/emotes is the next uncovered topic and belongs in a later pass.

---

## 1. Web intel

### 1.1 Lunar's own HUD/menu direction (live changelog)

Source: <https://www.lunarclient.com/changelog> [WEB].

- `game - v2.23.41-2651`, published 12/16/2026:
  - main menu music player gained a **skip button** to jump to the next song;
  - inventory and hotbar item icons disappearing until **F3+T** was pressed - fixed;
  - **Diana Mob HUD** failing to find mobs hit by an Extremely Real Shuriken - fixed;
  - companions rendering behind walls / under the floor - fixed;
  - **Cycle Mod Profiles keybind** resetting after changing it in a world and closing the game - fixed.
- `game - v2.23.33-2650`, published 12/09/2026:
  - SkyBlock **Profit Tracker** with custom trackers, a HUD, session History and Lifetime stats;
  - Lunar+ Color **None** option to hide the plus on the nametag;
  - FPS and rendering performance improvements across supported versions.

Reading: Lunar keeps the HUD surface growing (new game-specific HUDs), keeps polishing the menu
shell (music skip, profile keybind persistence) and treats HUD bugs as first-class. A parity target
that stops at element count will always be behind; the durable lesson is the *extension surface*
for game-specific HUDs.

### 1.2 Lunar monthly recaps - HUD/menu features with dates

| Month | Feature | Source |
|---|---|---|
| Oct 2026 | **Rounded HUD backgrounds** plus an **Apply To All** option in General settings | <https://www.lunarclient.com/news/lunar-client-monthly-recap-october-2026> |
| Sep 2026 | **Effect Duration Bars** in inventory and on the Potion Effects HUD, with colour and stylisation options | <https://www.lunarclient.com/news/lunar-client-monthly-recap-september-2026> |
| Aug 2026 | **Vanilla HUD style** for Potion Effects (Mode Selector) and Armor Status (Vanilla Mode toggle); Height Limit Mod overlay (darkened block / barrier / both, gradient slider) + a Y-coordinate HUD; Caught Critters List HUD | <https://www.lunarclient.com/news/lunar-client-monthly-recap-august-2026> |
| Apr 2026 | **Inventory HUD** (custom background, hide when empty, grid or blank) | <https://www.lunarclient.com/news/lunar-client-monthly-recap-april-2026> |
| Jan 2026 | **F3 Display Mod** - add/remove F3 components, move them, and show them on the HUD with F3 closed | <https://www.lunarclient.com/news/lunar-client-monthly-recap-january-2026> |
| Nov 2026 | Keystrokes **Mouse Tracker** + click-count-only mode; Overlay Mod per-block outline colours, water/lava source outlines, custom health/hunger colours | <https://www.lunarclient.com/news/lunar-client-monthly-recap-november-2026> |

All rows [WEB]. The pattern across the year: Lunar moves *vanilla HUD* and *HUD styling* into the
same option system as mod HUDs (vanilla style selectors, F3 elementisation, rounded corners with
apply-to-all, duration bars). That is exactly the "elementize everything, then style globally"
model described in §4.

### 1.3 Open-source HUD/menu frameworks

**PanelStudio** - <https://github.com/lukflug/PanelStudio>, MIT [WEB]. Read at tree
`c37842afb75cb613aa0694cbc31ad98940486658`, files under
`panelstudio/src/main/java/com/lukflug/panelstudio/hud/`:

- `HUDGUI.java` (3,092 B): extends the click-GUI `GUI` and carries **two** visibility
  predicates - `guiVisibility` for the ClickGUI and `hudVisibility` for the HUD editor. HUD
  components are added through `addComponent(component, visible)` with
  `guiVisibility.isOn() && visible.isOn()`.
- `HUDPanel.java` (6,852 B): wraps a HUD component in a draggable panel with a title bar,
  outline and a `border` inset. Position math translates by
  `-panelRenderer.getLeft() - border, -panelRenderer.getTop() - titleRenderer.getDefaultHeight() - panelRenderer.getBorder() - border`
  and back on set. Width is `component width + left + right + 2*border`.
- `HUDComponent.java` (3,047 B): abstract base with a `Point position`, a `configName`, an
  abstract `Dimension getSize(IInterface)`, and persistence through
  `IPanelConfig.savePositon(position)` / `loadPosition()`.
- `HUDList.java` (843 B): the list of HUD components.

The stealable architecture is clean: **HUD element = fixed component with its own config name and
size; editor = the same component tree under a second visibility predicate; persistence is
per-element position**. That is the same shape as Lunar's per-mod JSON record and our
`ModuleConfig`.

**OneConfig** - <https://github.com/Polyfrost/OneConfig>, Kotlin, default branch `v1`, 340 stars,
70 forks, 222 open issues, pushed 2026-12-19T20:23:21Z [WEB: GitHub API]. README [WEB]:
a settings screen with **one card per mod**, search and a keybinds page (Right Shift opens it),
a **HUD editor for moving, scaling and restyling**, and **profiles** that each keep a separate
copy of settings. Supports 1.8.9 on Ornithe. Licence is LGPL-3.0 **plus** the OneConfig
additional terms [WEB: README].

**EvergreenHUD** - <https://github.com/Polyfrost/EvergreenHUD>, GPL-3.0 [WEB]. "around 40 HUD
elements" across Combat/Player/World/Performance/Clocks/Custom/Online. Key pattern: font, colours,
background, corner radius, shadow and padding can be set **for every element at once** from one
settings page [WEB: README].

**VanillaHUD** - <https://github.com/Polyfrost/VanillaHUD>, GPL-3.0 [WEB]. Turns Minecraft's own HUD
into moveable/scalable/hideable elements: hotbar children (health, hunger, armor, air, mount,
XP bar, XP level) are **separate elements**; tab-list options include hold-or-toggle, player limit,
ping as a coloured number with per-range colours, hiding fake ping, self on top, custom header/
body/footer/row backgrounds and a PNG background; titles get auto-scale [WEB: README].

**Stein HUD** - <https://github.com/stein-project/hud>, MPL-2.0, Minecraft 1.8.9 [WEB]. Grid editor on
Right Shift with per-element options; config at `config/steinhud.json`; element ids like
`steinhud.armor` are a compatibility contract; tab list supports **up to 500 players instead of 80**,
ping bars/number/both, filters (clan, my clan, allies, enemies), sorting (ping, name) and grouping
[WEB: README].

**BoxHud** - <https://github.com/Boxadactle/BoxHud> [WEB]. 25 widgets, drag-and-drop, per-widget
scale/colour/outline/background/alignment, **10 crosshair presets** and a dynamic crosshair that
turns red when an entity is in range, dark red for a critical hit and green for an interactable
block; double-click a widget in the positioning screen to customise it [WEB: README].

**1.8.9 Forge precedents**: `BasicHUD` (<https://github.com/Marschi47/BasicHUD>, MIT) opens its
config with K and uses drag-and-drop [WEB]; `OpenUtils` (<https://github.com/zhgmx/OpenUtils>,
GPL-3.0) ships a settings screen plus a layout editor [WEB]. Declarative HUD experiments:
`hudsmith` (<https://github.com/MaxLeiter/hudsmith>, HTML/CSS HUD) and `hudder`
(<https://github.com/NGSpace/hudder>, custom DSL/JS HUD) [WEB].

---

## 2. Local intel (verified at HEAD)

### 2.1 Constants in our tree

| Fact | Value | Evidence |
|---|---|---|
| Lunar anchors | exactly **10** (`ALL: [LunarAnchor; 10]`, no plain `bottomCenter`) | `crates/ojbs-hud/src/hud.rs:305-316` [LOCAL] |
| Anchor padding | `PAD = 2.0` | `hud.rs:277` [LOCAL] |
| Anchor/order option keys | `lunarAnchor`, `panelIndex` | `hud.rs:280,282` [LOCAL] |
| Scale range | `MIN_SCALE = 0.25`, `MAX_SCALE = 5.0` | `crates/ojbs-hud/src/editor.rs:24-25` [LOCAL] |
| Undo depth | `UNDO_DEPTH = 50` | `editor.rs:27` [LOCAL] |
| Options panel | `PANEL_WIDTH = 272.0`, `ROW_H = 26.0`, `PANEL_TOP = 74.0` | `editor.rs:29,40,41` [LOCAL] |
| Save debounce | `SAVE_DEBOUNCE = 250 ms` | `editor.rs:31` [LOCAL] |
| Scale grip | `SCALE_HANDLE = 5.0` (Lunar's 5x5 aqua grip), dead zone 0.5 px | `editor.rs:33,35` [LOCAL] |
| Position bound | `POSITION_LIMIT = 1_000_000` | `editor.rs:38` [LOCAL] |
| Snap tolerances | `CENTER_TOL = 5.0`, `EDGE_TOL = 2.0` | `editor.rs:155-156` [LOCAL] |
| Helper HUD capacity | `HUD_ELEMENT_COUNT = 70` | `java/ojbs-helper/src/OjbsHelper.java:243` [LOCAL] |
| Helper mod capacity | `MAX_MODS = 96` | `OjbsHelper.java:1485` [LOCAL] |

### 2.2 The parity matrices have drifted from HEAD

This is the most actionable local finding of the pass.

- `research/82` records `HUD_ELEMENT_COUNT = 23` at `OjbsHelper.java:217` and `MAX_MODS = 64` at
  `:427`; HEAD has **70** at `:243` and **96** at `:1485` [LOCAL]. The "six HUD rows cannot appear in
  the editor" capacity defect in 82 §4 is therefore already addressed at HEAD.
- `research/82` records the Rust editor undo depth as **32** and no scale handle; HEAD has
  `UNDO_DEPTH = 50` and `SCALE_HANDLE = 5.0` [LOCAL: `editor.rs:27,33`].
- `editor.rs:81` still says "The 32-deep config snapshot stack" while `:27` defines 50 [LOCAL].
  One stale comment, worth fixing when that file is next touched.

Conclusion: 82's P0 list must be re-verified before anyone works from it. D1 (no config-to-helper
bridge), D2 (scale divisor), D3 (11 vs 10 Java anchors), D4 (editor never seeds from live config),
D5 (Rust anchor math in canvas space) and D6 (HUD hidden under screens) are claims about code that
has been moving; some may now be fixed, all need a fresh read.

### 2.3 Editor constants from Lunar (documented in 52/56, restated in 82 §4)

10 anchors, pad 2, reach 30, hit padding 8, gear/X handle 8x8, scale handle 5x5 `0xFF7FFFD4`,
snap centre 5 / edge 2, drag threshold 3, clamp 2, undo 50, double-click 250 ms, scale step 0.01
[LOCAL via `research/82` §4; original sources `research/52`, `research/56`].

Our HEAD matches several of these exactly (`PAD 2`, centre 5 / edge 2, undo 50, 5x5 grip) and still
lacks the element-to-element edge snap pass and the double-click reset [LOCAL: 82 §4, `editor.rs`].

---

## 3. Comparison with the parity matrices and the gap register

| Matrix | Bottom line | Bearing on HUD/menu patterns |
|---|---|---|
| **81** module parity | Lunar installed surface **102 modules / 1,553 options**; Reversal adds **176 / 1,484**; our `REGISTRY` is **121 rows = 23 implemented HUD + 98 inert**, **99/102** have a row, **16/102** draw, **0 FULL**, **334/1,553** options (21.5%) sit in a drawing module, **25** option pairs declared; **266** numeric options drop to boolean in `sanitizeOptionSpec` [LOCAL] | The bottleneck is the option surface, not element count. Any HUD design work should land options, not just boxes. |
| **82** HUD/editor parity | **52** Lunar rows: **19** with some path, **33** none, **0 FULL**; six P0 defects D1-D6 [LOCAL] | The direct spec for this pass. Re-verify against HEAD (§2.2). |
| **84** superiority | Not yet a better player product; better substrate; **HUD look layer equal**; in-game HUD editor **equal**, edge = second external editor; HUD caching, mod menu, chat behind [LOCAL] | Design parity is not the win; pipeline and option coverage are. |
| **85** launcher parity | **71** launcher features: 24 parity, 9 better, 14 partial, 15 missing, 9 dropped [LOCAL] | Menu-chrome context: our launcher is native Win32 vs Lunar's Electron; parity is partial by construction, so menu patterns should be judged per-feature. |
| **86** public-catalogue parity | **99** public mods: **0 FULL, 99 PARTIAL** (16 draw, 83 row-only); Apollo **35 public**: **19 PARTIAL, 16 MISSING** [LOCAL] | Public promise vs behaviour: every advertised HUD is only partial on our side. |
| **46** gap register | UI rows missing: card grid, favourites, 2-column options, HSV picker, profile rail, 40x20 toggle, 30 ms slider debounce, advanced shield, 1000 ms menu animation, emoji provider, main-menu shell (L); HUD rows missing include bossbar, action bar, crosshair, hurtcam, item physics, tab, nametag, PvP info [LOCAL] | The ranked list in §5 is drawn from these rows. |

Note: `research/86` says "`research/82-*.md` does not exist in this checkout" [LOCAL]. It exists
now, so 86's cross-reference is stale too - a symptom of the same moving tree.

---

## 4. Reusable patterns (what to steal)

1. **Element record is the unit of truth.** PanelStudio persists per-element position under a
   config name; Lunar persists a per-mod JSON record (`enabled`, `position`, `x`, `y`, `scale`,
   `textShadow`, `background`, colour objects, `panelIndex`, `seen`, `lastModified`, `options`);
   Stein keeps positions per element id. Our `ModuleConfig` already matches; the missing piece is
   the bridge that feeds it to the Java draw path (82 D1/D4).
2. **One component tree, two visibility predicates.** PanelStudio's `HUDGUI` separates
   `guiVisibility` from `hudVisibility`. Our editor must render the live HUD under a second
   predicate instead of seeding every entry at `topRight, 0, 0` (82 D4/D6).
3. **Every element reports its own size.** `HUDComponent.getSize()` is what the editor hit-tests
   and lays out. Empty-data elements need a placeholder size, or they become unselectable
   (82 D6).
4. **Anchor edge is a constraint, not an origin.** Lunar's formula pins the anchor edge and
   applies offsets at `1/scale`; our Rust path adds `dx` in canvas space (82 D5). PanelStudio's
   `HUDPanel` does the equivalent correctly by translating panel chrome around the component.
5. **Global style + per-element override.** EvergreenHUD's global page (font, colours, background,
   corner radius, shadow, padding) is the pattern behind Lunar's "Apply To All" for rounded
   backgrounds (Oct 2026). Our fixed radii 5/6/7 and unread `roundedCorners`/`border` options are
   the gap.
6. **Elementize vanilla HUD.** VanillaHUD makes hotbar children, bossbar, tab, action bar, title
   and scoreboard separate elements. Lunar does the same with F3, inventory, potion/armor vanilla
   styles and duration bars. Our missing rows (bossbar, action bar, tab, chat) are exactly this.
7. **Tab list is a feature, not a widget.** Stein: 500 players, filters, groups, sorting.
   VanillaHUD: fake-ping hiding, coloured ping ranges, self-on-top, PNG background. Our tab row
   is MISSING (82).
8. **State machines for dynamic elements.** BoxHud's crosshair has a preset enum plus three
   states (entity in range / crit / interactable). Lunar's dynamic bow/attack crosshair is the
   same idea. Our crosshair row is MISSING.
9. **Menu shell polish is cheap and visible.** Lunar keeps shipping music skip, rounded corners,
   apply-to-all, profile keybind persistence. These are S-sized changes with high perceived value.
10. **Licences decide what "steal" means.** Patterns and behaviour are free to reimplement;
    code is not. See §6.

---

## 5. Ranked top 5 (effort = [INFERRED] from the size of the diff)

| # | Item | Why now | Effort |
|---|---|---|---|
| 1 | **Config-to-helper bridge + editor seeding from live config** (82 D1, D4) | Without it every HUD option edit is cosmetic; all 70 helper elements always draw at defaults. Highest leverage, smallest diff. | **S-M** (1-3 d) |
| 2 | **Anchor/scale/pivot correctness** (82 D2, D3, D5): one shared 10-anchor table on both sides, offsets divided by scale, scale pivot `origin - edgeRate*scale`, tests at scale 0.5/1/2/4 | Elements drift off their edge as soon as scale changes; a table shared by Java and Rust removes D3 permanently. | **S** (1-2 d) |
| 3 | **Finish the in-game editor**: scale handle, element-to-element 2 px snap, centre 5 px snap, guide colour `0xFFD93CFF`, 250 ms double-click reset, port the external editor into `OjbsScreen` with 50-step grouped undo | 82 §4 still lists these as MISSING/PARTIAL; HEAD already has the 5x5 handle constant and 50-step undo. | **M** (3-5 d) |
| 4 | **Global HUD style layer**: rounded corners + apply-to-all, per-element override, read `roundedCorners`/`border`, replace fixed radii 5/6/7 with theme tokens, add the effect-duration bar to the potion HUD | Matches Lunar Oct/Sep 2026 direction and EvergreenHUD's global-style pattern; reuses `hud_style.rs` tokens (`DEFAULT_RADIUS`, `GUIDE_ARGB`, `SCALE_HANDLE_ARGB`). | **S-M** (2-4 d) |
| 5 | **Elementize vanilla HUD + tab list**: bossbar, action bar, tab and chat as real elements; tab with 500-player cap, ping bars/number/both, ping-range colours, fake-ping clamp, self-on-top, filters/groups; crosshair preset + state machine | Clears four MISSING rows at once and adopts the strongest OSS patterns (Stein, VanillaHUD, BoxHud). | **M-L** (5-10 d; split 5a tab M, 5b bossbar/action bar M, 5c crosshair S) |

Honourable mentions, all S and all Lunar-verified: F3 elementisation, inventory HUD, keystrokes
mouse tracker/click counts, Spirit Leap diagonal/quadrant layouts, per-block outline colours.

---

## 6. Licence notes for reuse

| Project | Licence | How to use it |
|---|---|---|
| PanelStudio | MIT | Patterns and code reuse with attribution. |
| Apollo | MIT | Reference for HUD/Apollo data shapes. |
| BasicHUD | MIT | Read and reuse with attribution. |
| OneConfig | LGPL-3.0 + additional terms | Read for behaviour; do not copy code into our tree. |
| EvergreenHUD, VanillaHUD, OpenUtils | GPL-3.0 | Read for behaviour only; copying code would force GPL on our tree. |
| Stein HUD | MPL-2.0 | File-level copyleft; reimplement, do not paste. |
| BoxHud | not checked this pass | Treat as read-only until checked. |
| Lunar Client | proprietary | Behaviour parity only; never assets or code. |

Recommendation: every item in §5 is a **clean-room behaviour reimplementation** in our own Rust
and Java, using the OSS projects as specifications, not sources.

---

## 7. Sources

Web: `lunarclient.com/changelog`; `lunarclient.com/news/lunar-client-monthly-recap-{january,
february,april,august,september,october,november}-2026`; `github.com/lukflug/PanelStudio` (tree
`c37842afb75cb613aa0694cbc31ad98940486658`); `github.com/Polyfrost/OneConfig` (branch `v1`);
`github.com/Polyfrost/EvergreenHUD`; `github.com/Polyfrost/VanillaHUD`; `github.com/stein-project/hud`;
`github.com/Boxadactle/BoxHud`; `github.com/Marschi47/BasicHUD`; `github.com/zhgmx/OpenUtils`;
`github.com/MaxLeiter/hudsmith`; `github.com/NGSpace/hudder`.

Local: `research/{81,82,84,85,86}-*.md`, `research/46-lunar-gap-register.md`, `research/12`,
`research/52`, `research/56`, `research/71`, `crates/ojbs-hud/src/{hud.rs,editor.rs}`,
`java/ojbs-helper/src/OjbsHelper.java`.

---

## 8. Ten-line summary

```
1.  HUD/menu design patterns was the least-covered topic: 137 research dossiers, 6 auto-intel files, none on it.
2.  Lunar's 2026 direction is elementize-and-style: F3, inventory, vanilla potion/armor styles, rounded corners with Apply To All, effect duration bars.
3.  Lunar's menu shell keeps getting S-sized polish (music skip, profile keybind persistence), so shell parity is a moving target, not a one-time port.
4.  PanelStudio's HUDGUI/HUDPanel/HUDComponent split is the cleanest OSS model: one component tree, two visibility predicates, per-element persisted position and self-reported size.
5.  EvergreenHUD adds the global-style-plus-override pattern (~40 elements, one style page); VanillaHUD and Stein HUD show how to elementize vanilla HUD and build a real tab list (500 players, filters, groups).
6.  Our HEAD already matches several Lunar editor constants: 10 anchors, PAD 2, snap 5/2, undo 50, 5x5 scale grip, 0.25-5.0 scale.
7.  The parity matrices are stale at HEAD: HUD_ELEMENT_COUNT is 70 (not 23), MAX_MODS is 96 (not 64), undo depth is 50 (not 32); even editor.rs:81 still says 32.
8.  Matrix roll-up still stands: 0 FULL modules, 99/99 public mods PARTIAL, 16/102 Lunar modules drawing, 35 public Apollo modules split 19 PARTIAL/16 MISSING.
9.  Top five to do next: config-helper bridge, anchor/scale/pivot correctness, editor scale handle + edge snap, global style layer, elementized vanilla HUD + tab list.
10. All five are clean-room behaviour reimplementations; GPL/LGPL/MPL projects are read as specs, never copied into our tree.
```
