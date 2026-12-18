# 90 - HUD, mod menu and editor UI intel (web sweep)

Date: 2026-12-18. Web-intel sweep for Lunar One. One new file, this one.
No `crates/`, `java/` or existing `research/*.md` was modified. No downloaded binary was executed.

**Tags.** `[WEB]` = read from a web source, cloned repository or official page this session.
`[LOCAL]` = read from this repo or from a prior dossier. `[INFERRED]` = deduction, not directly
observed. `no-data` = searched, nothing usable found.

**Corpus limits.** Screenshots, GIFs, videos and Figma/Dribbble/Behance shots could not be
inspected as text. Where the only source is an image, this document says so and extracts
nothing rather than guessing. All pixel values below come from source code, CSS or official
written notes.

---

## 0. Executive summary

1. **The modern HUD-editor language has converged.** Every client in the corpus does the same
   six things: a 1 px accent box around every element, corner handles on the selection, a
   snap engine with guide lines, a 3x3 or 9-point anchor model, a measurement readout, and a
   compact action bar next to the selection.
2. **Lunar is the reference for editor behaviour, OneConfig for editor features.**
   Lunar's public patch notes name snapping, multi-select, per-mod scaling boxes, undo/redo,
   hold-RMB to leave the bounds, RMB reset and arrow-key nudging `[WEB]`. OneConfig adds
   measurement badges, gap markers, groups, clipboard, 100-step undo and a shortcut sheet
   `[WEB]`.
3. **Exact, reusable constants are available.** The strongest set: grid `8` or `10` px,
   magnet threshold `4-8` px, micro-animation `100-150` ms, surface transitions `160-220` ms,
   undo depth `50-100`, keep-on-screen `12` px, measurement badge `16` px high with a
   `10` px font, anchor dot `5-8` px idle growing to `14` px active.
4. **Two palettes, not one.** In-game HUD chrome is near-black glass with a thin white/grey
   border and one accent. Editor chrome is a darker, more opaque surface with a brighter
   accent and semantic red/amber/green. Mixing them is what makes an editor look bolted on.
5. **Our biggest wins are parity, not novelty.** The Rust HUD still uses radius `5/6/7`
   instead of `4/0`, shadow defaults off, and v-centred text; the editors lack a scale
   handle, edge snapping, measurement and a shared palette (research/82). The web sweep says
   those are exactly the things every other client has.
6. **Design-resource sweep produced pointers, not specs.** Dribbble and Behance have
   Minecraft client UI concepts (for example "Krush - Minecraft PvP Client Website Showcase"
   and "Minecraft Cheat Client | UI/UX Design | arbuz.cc"), but they are images. Reddit
   returned no readable content. See §3.8.

---

## 1. Source corpus and pins

| Source | Pin / version | What it gave | Tag |
|---|---|---|---|
| OneConfig | commit `f280e0f` (2026-12-18), latest release 1.6.1 | HUD studio geometry, snap/measure constants, motion tokens, island chrome, palette themes, HUD style defaults | `[WEB]` |
| EvergreenHUD | commit `579dd81`, `3.10.4+1.8.9` | ~40 HUD elements on the OneConfig editor; shared font/colour/background/radius/shadow/padding options | `[WEB]` |
| LiquidBounce NextGen | commit `43a2a7e`; theme docs and HUD-editor blog | 10 px grid, 6 px magnet, 3x3 anchor zones, accent palette, editor CSS transitions | `[WEB]` |
| luka-client | commit `25b824b` (`luka 3.2.0`) | Editor colours, handles, action bar, guide lines, snap thresholds, undo depth | `[WEB]` |
| makoclient | commit `ac65690` | Panel radius, handle size, accent palette, snap radius/gap, guide geometry, animation durations, undo depth | `[WEB]` |
| PanelStudio / GameSense | commit `c37842a` | Animation curve and default speed, GameSense/Clear theme palettes, HUD panel composition | `[WEB]` |
| Lunar Client official notes | Patch Notes #4 and #7, HUD-setup article | Editor behaviour list, mod-menu features, Movement Helper, compact menu | `[WEB]` |
| OneConfig / EvergreenHUD docs | docs.polyfrost.org, polyfrost.org | HUD API model, editor purpose, designer features | `[WEB]` |
| Third-party HUD mods | Modrinth / CurseForge / client sites | Feature benchmarks: multi-select, snapping, right-click settings, scroll-resize, lock, profiles | `[WEB]` |
| Dribbble / Behance | search pages | Concept pointers only; images, no pixel data | `[WEB]` / no-data |
| Reddit | search | Page not readable through the fetch tool; no post data | no-data |

**Licences.** EvergreenHUD is GPL-3.0; OneConfig is LGPL-3.0 with Additional Terms; mako is
GPL-3.0. LiquidBounce and luka are open source - check each repository's `LICENSE` before
reuse. Read the numbers and re-implement the behaviour in our own code; do not copy their
source into a distributed build.

---

## 2. The converged pattern set

Twelve patterns worth having; most appear in at least three independent clients. These are
the "table stakes" for a HUD editor in 2026.

| # | Pattern | Typical values | Seen in |
|---|---|---|---|
| 1 | Outline every HUD while editing | 1 px accent, 20-50 % alpha fill on hover | Lunar, OneConfig, LiquidBounce, luka, mako |
| 2 | Corner handles on selection | 4-8 px squares/circles, hit box +2-4 px | Lunar (`5x5` scale), OneConfig (`3.5` px radius), luka (`8*u`), mako (`4` px) |
| 3 | Anchor model | 9-point or 10-point, resolved in unscaled space | Lunar (10), OneConfig (9), LiquidBounce (3x3 zones) |
| 4 | Snap to screen edges + centre | `4-8` px threshold | Lunar, OneConfig, LiquidBounce, luka, mako |
| 5 | Snap element-to-element | edges + centres, `2-8` px | OneConfig, LiquidBounce, luka, mako |
| 6 | Guide lines | 1 px accent, optional 6 px glow | Lunar (`0xFFD93CFF`), OneConfig, LiquidBounce, luka (`0xCCB26FFF`), mako |
| 7 | Gap / measurement badges | dashed `3/3`, badge `16` px high, `10` px font | OneConfig |
| 8 | Action bar near selection | settings / eye / lock / delete | OneConfig, luka, LiquidBounce |
| 9 | Undo/redo, grouped | `50` (Lunar, luka) to `100` (OneConfig) | Lunar, OneConfig, luka, mako (64) |
| 10 | Keep-on-screen clamp | `2` px (Lunar, mako) to `12` px (OneConfig) | all |
| 11 | Shortcut help | bottom-left plate, or a `?` / grouped sheet | Lunar (Movement Helper), luka (bottom-left), OneConfig (dialog) |
| 12 | Grid overlay | `8` or `10` px at `7-25 %` alpha | OneConfig (`8`, `7 %`), LiquidBounce (`10`), mako, luka (thirds only) |

---

## 3. Per-source concrete values

### 3.1 OneConfig + EvergreenHUD

OneConfig's HUD design studio (`modules/internal/.../ui/hud/screens/`) `[WEB]`.

**Snapping (`HudSnapping.kt`)**

| Constant | Value |
|---|---|
| `HUD_GRID_SIZE` | `8f` |
| `HUD_SNAP_SCREEN_PADDING` | `4f` |
| `HUD_MERGE_TOUCH` | `2f` |
| `ALIGN_EPSILON` | `0.01f` |
| `GAP_EPSILON` | `0.05f` |

Candidate lines per axis: screen `0`, `mid`, `max`, plus `4` px padding lines; every HUD
contributes start / centre / end. Gap snapping matches equal gaps within `GAP_EPSILON`, and
a midpoint candidate is added when an element sits between two neighbours.

**Studio interaction (`HudDesignStudio.kt`)**

| Constant | Value |
|---|---|
| `DRAG_SLOP_PX` | `3f` |
| `DOUBLE_CLICK_MS` | `400L` |
| `HUD_SCALE_STEP` | `0.25f` |
| `HUD_WIDTH_STEP` | `10f` |
| `NUDGE_BURST_MS` | `700L` |
| `READING_ROW_PX` | `16f` |
| `PANEL_NUDGE_PX` | `24f` |
| `CONTROLLER_NUDGE_PX` | `4f` |
| `SNAP_DISTANCE_PX` | `6f` |
| `HANDLE_RADIUS_PX` | `3.5f` |
| `ANCHOR_DOT_RADIUS_PX` | `5f` |
| `ANCHOR_HIT_RADIUS_PX` | `10f` |
| `SELECTION_HANDLE_REACH` | `4f` |
| `HUD_SIZE_BADGE_GAP` | `9f` |
| panel resize | `Spring.StiffnessMediumLow` |

Selection alphas: idle box `0.2`, hovered `0.5`, hidden `0.4`, temporary `0.8`; dragged fill
`0.10`; marquee fill `0.15`; group member `0.45`; entered group `0.35`. Dash patterns:
hidden `4/3`, group hover `5/3`, locked `2/4`.

**Measurement (`HudMeasure.kt`)**

| Constant | Value |
|---|---|
| measure line dash | `3f, 3f` |
| badge radius | `3.dp` |
| badge height | `16f` |
| badge padding | `5f` |
| badge font | `10f` |
| side-gap line alpha | `0.45f` |
| side-gap badge alpha | `0.9f` |
| grid line alpha | `0.07f` |

**Geometry (`HudGeometry.kt`, `HudIsland.kt`)**

| Constant | Value |
|---|---|
| keep-visible clamp | `MIN_VISIBLE_PX = 12f` |
| island width | `620.dp` (`740.dp` expanded) |
| island top | `20.dp` |
| island padding | `6.dp` |
| island control / row | `28.dp` / `32.dp` |
| island pill / panel radius | `26.dp` / `20.dp` |
| island glass alpha | `0.66f` |
| launcher glass / shadow | `0x9911171C` / `0x2E000000` |
| action-bar shadow | `12.dp` |
| action icons / gap | `24.dp` / `8.dp` |

**Motion (`Motion.kt`)**

| Token | Value |
|---|---|
| `Motion.fast` | `120` ms |
| `Motion.standard` | `150` ms |
| search expand | `220` ms, `FastOutSlowInEasing` |
| placement hint | `160` ms |

**HUD style defaults (`HudStyle.kt`)** `[WEB]`

```
font Minecraft, text 0xFFFFFFFF, shadow false (0x40000000 when on),
background true 0x80000000, border false 0xFF000000 at 1f,
radius 4f, padding 4f, scale 1f, shadow offset 2,2,
padding overrides null, useGuiScale true
```

**Background merging (`HudBackgroundMerge.kt`):** `TOUCH_TOLERANCE = 2f`,
`MIN_OVERLAP = 2f`, `MAX_LINK_DEPTH = 16`, `BLEND = 8f`, `MAX_BLEND_STEPS = 8`,
`CLIP_MARGIN = 4f`.

**Undo (`HudHistory.kt`):** `HISTORY_LIMIT = 100`, `FLOAT_TOLERANCE = 1e-3f`.

**Visibility gates (`Hud.kt`):** `showInF3`, `showInTab`, `showInScreens`, `showInChat` all
default `true`; per-HUD visibility keybind with Held/QuickPress and a 300 ms hold threshold
(research/71 §3) `[WEB]`.

**Palette (`PaletteThemes.kt`)** - OneConfig ships named palettes. Catppuccin Mocha is the
useful dark reference `[WEB]`:

```
page 0xC41E1E2E  sidebar 0xB3181825  chip 0xB2313244  modCard 0x59313244
component 0xFF313244  popup 0xFF181825  border 0x8045475A
text 0xFFCDD6F4  textSecondary 0xFF7F849C  accentText 0xFF11111B
shadow 0xFF11111B  thumb 0xFFCDD6F4  favorite 0xFFF9E2AF  track 0xFF585B70
accents: rosewater F5E0DC, flamingo F2CDCD, pink F5C2E7, mauve CBA6F7, red F38BA8,
maroon EBA0AC, peach FAB387, yellow F9E2AF, green A6E3A1, teal 94E2D5, sky 89DCEB,
sapphire 74C7EC, blue 89B4FA, lavender B4BEFE
```

EvergreenHUD adds ~40 elements and exposes font, colours, background, corner radius,
shadow and padding for every element from one settings page `[WEB]` (README).

### 3.2 LiquidBounce NextGen

`src-theme/src/routes/clickgui/tabs/hud_editor/` and `routes/hud/elements/` at `43a2a7e`
`[WEB]`.

| Thing | Value |
|---|---|
| editor grid | `HUD_EDITOR_GRID_SIZE = 10` |
| magnet threshold | `HUD_EDITOR_MAGNET_THRESHOLD = 6` |
| anchor zones | `3 x 3` (`left/center/right` x `upper/center/lower`) |
| anchor point idle | `8 x 8`, opacity `0.55` |
| anchor point active | `14 x 14`, `10 px` glow, `2 px` ring at `-6 px` inset |
| anchor point transition | `100 ms ease` (width, height, opacity, box-shadow) |
| element outline | `1 px` accent |
| element fill | accent at `30 %` |
| element fill transition | `100 ms ease` |
| magnetic reference fill | accent at `55 %` |
| guide line | `1 px` accent, `6 px` shadow at `70 %` |
| position badge | `14 px` high, `12 px` font, `5 px` below box, `100 ms` fade |
| editor fade | `200 ms` |
| grid colour | `#808080` at `25 %` |
| anchor zone border | text at `15 %`; active = accent |
| anchor zone fill | text at `3 %`; active = accent at `18 %` |

Base palette (`colors.scss`): surface `#000000`, text `#FFFFFF`, dim `#D3D3D3`,
accent `#4677FF`, accent hover = accent mixed 82 % with black, success `#4DAC68`,
error `#FC4130`, warning `#EFBF04`.

HUD-editor docs add: add-component drawer with one line of description per component,
drag with grid + magnetic snapping, anchor zones that keep the layout across resolutions and
GUI scales, per-component settings next to the component `[WEB]`.

### 3.3 luka-client

`luka-1.21.11/src/main/java/dev/luka/gui/HudEditor.java` and `LukaMenu.java` at `25b824b`
`[WEB]`.

| Thing | Value |
|---|---|
| accent | `0xFF8942DA` |
| guide | `0xCCB26FFF` |
| muted / label | `0xFF8E98A8` / `0xFFDCE1E9` |
| group box / title | `0xFF130F19` / `0xFFB57BFF` |
| editor scrim | gradient `0x38000000` -> `0x58000000`; peek mode `0x18000000` -> `0x28000000` |
| screen thirds | `0x3FFFFFFF` |
| hidden element fill | `0xA0080709` |
| hidden element outline | `0xFF5C6370` |
| hover tint | `0x308942DA` |
| selected outline | `1 px` white |
| corner handle | `8 * u` square, white ring + accent inner |
| `u` | `clamp(windowHeight / 600, 1, 2)` |
| action buttons | `13 x 12 * u`, fill `0xF00E0C10`, hover accent, X hover `0xFFC42B2B` |
| button bar | `RESET 50`, `ADD 50`, `DONE 48`, `? 20`, `20` high, `4 px` gaps, plate `0xC00E0C10` |
| button idle / hover | `0x14FFFFFF` / `0x33FFFFFF`; outline `0x4DFFFFFF` / `0x80FFFFFF` |
| active button | `0x736C36A9`, hover `0x8C7A45B8` |
| hint plate | `0xEE0E0C10`, radius `3`, text `0xFFB2BAC7`, `11 px` row pitch |
| library | `150` wide, `14 px` rows, `0xEE0E0C10`, hover `0xFF322343` |
| tag plate | `0xE00E0C10`, `12` high |
| snap | margin `3`, threshold `4`; guide match `1.5 * guiScale` |
| scale | step `0.05`, clamp `0.5..3` |
| undo | `50` |

Behaviour worth copying: the button bar sits under the screen centre where no HUD defaults;
the help plate shows until the editor has been left once, then only on `?`; hold RMB to peek;
the library lists switched-off HUDs.

### 3.4 makoclient

`crates/mako-client/src/mod_menu.rs` and `crates/mako-mods/src/config.rs` at `ac65690`
`[WEB]`.

| Thing | Value |
|---|---|
| panel radius | `PANEL_RADIUS = 10.0` |
| resize handle | `HANDLE = 4.0` |
| editor gear | `EDITOR_GEAR = 7.5` |
| snap gap | `SNAP_GAP = 2.0` |
| snap radius | `8.0 / guiScale` |
| guide | accent at alpha `0.9`, `1 px`; gap `4 px`, tick `6 px`, screen bound `9 px` |
| panel fill | `rgba(0x08090C, 0.62)`; `0.96` when focused |
| default accent | `0x27A9E1` |
| accent palette | 8: default, `0x3B82F6`, `0x14B8A6`, `0x22C55E`, `0xF59E0B`, `0xEF4444`, `0xA78BFA`, `0xE5E7EB` |
| drawer / tab / hub fade | `0.16 s` / `0.18 s` / `0.16 s` |
| undo steps | `64` |

The snap candidates per neighbour are: its start, its end minus our extent, centres aligned,
`end + 2` and `start - 2 - extent` (equal-gap snapping). Screen candidates are `4 px` margin,
centre and `max - margin`. The guide is drawn as two line segments with end ticks, not a
full-screen line.

### 3.5 PanelStudio / GameSense

`panelstudio/src/main/java/com/lukflug/panelstudio/` at `c37842a` `[WEB]`.

- **Animation:** `Animation.getValue()` interpolates over `getSpeed()` ms with
  `interpolate(w) = (w-1)^3 + 1` - a cubic ease-out. `animationSpeed` default in the example
  ClickGUI is `200` ms, range `0..1000`.
- **HUD panel:** `HUDPanel` wraps a HUD component in a closable panel; the panel adds
  `left + right + 2*border` width and `top + titleHeight + border + 2*border` height. The
  editor shows the panel outline + title only while the HUD editor is visible.
- **Description box:** `fontWidth + 4` by `height + 4`, text at `+2, +2`.
- **GameSense theme palette:** title/outline `#FF0000`; enabled `rgba(255,0,0,150)`;
  disabled `#000000`; settings `#1E1E1E`; font `#FFFFFF`; highlight `#0000FF`; hover overlay
  `rgba(255,255,255,64)`.
- **Clear theme palette:** title/enabled `#5A91F0`; disabled `#404040`; background
  `rgba(195,195,195,150)`; font `#FFFFFF`; scrollbar `#5A91F0`; highlight `#0000FF`; hover
  overlay `rgba(0,0,0,64)`.

This is the old-school ClickGUI lineage (GameSense 2.2). Useful as a reminder of the
minimum: a panel, a title row, a scrollbar, a description popup and a hover state.

### 3.6 Lunar Client official editor facts

From Lunar's own patch notes and articles `[WEB]`:

**Patch Notes #4 (HUD Layout):**
- mod snapping;
- multi-select with `CTRL + Left-Click`;
- scaling box on individual mods;
- undo `CTRL + Z`, redo `CTRL + Y`;
- hold Right-Click to move a mod out of the bounding box;
- Right-Click resets a mod's relative position;
- arrow keys for precise movement;
- all shortcuts listed in the **Movement Helper**, bottom-left of the HUD layout menu.

**Patch Notes #7 (Mod Menu):**
- icons on all mods, descriptions on every mod, tooltips on every setting;
- "NEW" labels for new mods/settings;
- compact mod menu toggled by the nine-dot button at the top right;
- key-conflict tooltip in controls, and the conflicting key turns red;
- profile editor with auto-enable per server and a profile icon.

**Shell geometry (from research/87 §2, read from the Lunar reversal tree)** `[LOCAL]`:
panel `492 x 303` centred; header `32`; divider `0.5` at `y+32.5`; tabs `16` high,
`fontWidth+16` wide, `8` gap; close `16x16` at `(w-24, 8)`; rail `105` wide at `y+42`;
content `x+110, y+42.5, w-115, h-48`; profile rows `14` high on a `16` pitch.

### 3.7 Third-party HUD mods (feature benchmarks)

These are not Lunar parity targets; they are the "what players already expect" list `[WEB]`.

| Mod / client | Patterns named in its docs |
|---|---|
| HUD Layout Editor (Modrinth) | Lunar-style editor, profiles, widgets, keystrokes with smooth press fade, armour durability bar, per-widget colours |
| NexUI | Figma-style studio, 50-step undo, multi-select, locking, copy/paste style, property inspector, smart guides |
| Laby HUD | snap to screen edges/centre/other widgets, Ctrl multi-select, Ctrl+A, scale `0.5..1.5` snapping to `1.0`, right-click menu, docking sound |
| OmniClient | drag to move, scroll to resize, right-click settings, snap to edges and centre |
| VoidClient | grid + snapping, mouse-wheel resize |
| HUD+ | drag, resize, reset, live preview, JSON config, themes |
| PrestigeBounce theme | staggered entrances, animated view changes, hover/press feedback, no reflow |
| hud designer | lock elements, reset one/all, live preview, visual resize handles |

The recurring vocabulary: **drag, resize, snap, lock, hide, reset, profile, search, undo**.
Anything missing from that list reads as an incomplete editor.

### 3.8 Design resources (Figma / Dribbble / Behance / Reddit)

`[WEB]` Pages found:
- Dribbble Minecraft UI search (`dribbble.com/search/minecraft-ui`) and game-menu search.
- Dribbble author page `dribbble.com/drawncodes` lists "Krush - Minecraft PvP Client Website
  Showcase" - a dark, competitive, modular client-menu concept.
- Behance search "Dark Game Interface hud design" lists "Minecraft Cheat Client | UI/UX
  Design | arbuz.cc" by Johnson Ogu.
- Figma has Minecraft UI community files and tutorials, but no machine-readable spec was
  retrievable.

`no-data`: Reddit search returned no readable content through the fetch tool, so no Reddit
showcase posts are cited. No pixel values were extracted from any image-only source; the
value above is as inspiration pointers, not as evidence.

What the text around those shots does establish: the visual vocabulary is **dark glass
surfaces, one saturated accent, compact cards, heavy use of rounded rectangles and soft
glow** - the same vocabulary the code sources quantify.

---

## 4. Colour systems

### 4.1 Two palettes

| Layer | Character | Examples |
|---|---|---|
| In-game HUD chrome | near-black translucent glass, thin border, white text, one small semantic accent | Lunar `0x6F000000` panel + `0x9F000000` border; OneConfig `0x80000000` bg; LiquidBounce base at `68-90 %` alpha; mako `rgba(08090C, 62 %)` |
| Editor chrome | darker/more opaque surface, brighter accent, selection fills, semantic red/amber | luka `0xEE0E0C10` plates + `0xFF8942DA` accent; OneConfig island glass; LiquidBounce `#4677FF`; PanelStudio GameSense red |

Mixing them is a visible defect: the editor accent should never become the HUD's text
colour, and the HUD's `0x6F` alpha should not be used for editor panels.

### 4.2 Palette table

| Source | Surface | Text | Accent | Danger / warning |
|---|---|---|---|---|
| Lunar HUD `[LOCAL]` | `0x6F000000` | `0xFFFFFFFF` | per-option | - |
| Lunar menu `[LOCAL]` | `0x601E1E1E` / `0x401E1E1E` / `0xB21A1818` border | `0xFFC1C0BE` label, `0xFFBEC3BD` key | - | clash `0xFFD94242` |
| Lunar editor | - | - | guide `0xFFD93CFF` | - |
| OneConfig | `0x80000000` HUD, island glass `0.66` | default theme-owned; Mocha example `0xFFCDD6F4` | theme accent | `error` theme token |
| LiquidBounce | `#000000` @ `68-90 %` | `#FFFFFF`, `#D3D3D3` dim | `#4677FF` | `#FC4130` / `#EFBF04` |
| luka | `0xF00E0C10`, `0xEE0E0C10`, `0xC00E0C10` | `0xFFDCE1E9`, `0xFF8E98A8` | `0xFF8942DA` | X hover `0xFFC42B2B`, X text `0xFFFF4A4A` |
| mako | `rgba(08090C, .62/.96)` | `0xFFFFFF` | `0x27A9E1` | palette red `0xEF4444` |
| PanelStudio GameSense | `#1E1E1E` settings | `#FFFFFF` | red `#FF0000` | highlight `#0000FF` |

### 4.3 What makes a palette read as "client"

1. One accent, used for selection, guides, enabled toggles and the active tab. Never two.
2. Three surface steps (page / panel / raised), all near-black with different alpha.
3. Two text tones: `~#DCE1E9` primary and `~#8E98A8` secondary.
4. Semantic colours only for semantics: red = destructive/conflict, amber = locked,
   green = enabled/positive.
5. Alpha, not lightness, separates the HUD from the world.

### 4.4 Suggested Ojbs tokens `[INFERRED]`

Derived from the table above, Lunar-first where the two disagree:

| Token | Value | Basis |
|---|---|---|
| `hud_panel` | `0x6F000000` | Lunar HUD default |
| `hud_border` | `0x9F000000` | Lunar HUD default |
| `hud_text` | `0xFFFFFFFF` | Lunar |
| `editor_surface` | `0xEE0E0C10` | luka plates |
| `editor_surface_raised` | `0xFF15171B` | mako raised fill |
| `editor_border` | `0x33FFFFFF` | LiquidBounce zone border / luka outline |
| `editor_text` | `0xFFDCE1E9` | luka label |
| `editor_text_dim` | `0xFF8E98A8` | luka muted |
| `editor_accent` | `0xFF8942DA` | luka accent (Lunar-adjacent magenta/violet) |
| `editor_guide` | `0xFFD93CFF` | Lunar snap guide |
| `editor_danger` | `0xFFC42B2B` | luka X hover |
| `editor_warning` | amber, `0xFFEFBF04` | LiquidBounce warning / locked box |
| `editor_success` | `0xFF4DAC68` | LiquidBounce success |

---

## 5. Motion

### 5.1 Measured durations

| Duration | Use | Source |
|---|---|---|
| `100` ms ease | anchor dot grow, element fill tint, position badge fade | LiquidBounce `[WEB]` |
| `120` ms | fastest UI transition (`Motion.fast`) | OneConfig `[WEB]` |
| `150` ms | standard UI transition | OneConfig `[WEB]` |
| `160` ms | hint placement; hub fade | OneConfig, mako `[WEB]` |
| `0.16-0.18` s | drawer / tab / hub | mako `[WEB]` |
| `200` ms | editor element fade-in; PanelStudio default panel animation | LiquidBounce, PanelStudio `[WEB]` |
| `220` ms FastOutSlowIn | search field expand | OneConfig `[WEB]` |
| `300` ms | visibility-key hold threshold | OneConfig `[WEB]` |
| `400` ms | double-click window (editor) | OneConfig `[WEB]` |
| `250` ms | double-click reset (Lunar) | research/56 `[LOCAL]` |
| `700` ms | nudge burst coalescing | OneConfig `[WEB]` |

### 5.2 Curves

| Curve | Formula / token | Source |
|---|---|---|
| Cubic ease-out | `(w-1)^3 + 1` | PanelStudio `[WEB]` |
| FastOutSlowIn | Compose `FastOutSlowInEasing` | OneConfig `[WEB]` |
| Linear approach | `approach(value, target, dt / seconds)` | mako `[WEB]` |
| Spring, medium-low | panel resize | OneConfig `[WEB]` |

### 5.3 Rules

- Animate **opacity, offset and scale**; never animate a control's layout size or position.
  PrestigeBounce's README states this explicitly: "Motion never reflows the ClickGUI or the
  HUD - every control keeps its static size and position" `[WEB]`.
- One-shot entrance: `150-200` ms; hover/press: `100` ms or instant.
- Snapping must be instant - a guide that eases lags the drag.
- Respect a reduced-motion flag (`Motion.reduced` exists in OneConfig) `[WEB]`.

---

## 6. Geometry cheat sheet

One table for build work. `gui` = GUI-scaled units unless `px` is written.

| Purpose | Value | Source |
|---|---|---|
| Editor grid | `8` or `10` | OneConfig / LiquidBounce |
| Magnet / snap threshold | `4`, `6`, `8` (client editor), `2` (edge precision, Lunar) | luka / OneConfig / LiquidBounce / mako / Lunar |
| Equal-gap tolerance | `2` touch/gap, `0.05` epsilon | OneConfig, mako |
| Drag slop | `3` | OneConfig, Lunar |
| Double click | `250` (Lunar), `400` (OneConfig) | `[WEB]`/`[LOCAL]` |
| Handle size | `4` (mako), `8x8` (Lunar gear/X), `5x5` (Lunar scale), `3.5` radius (OneConfig), `8*u` (luka) | mixed |
| Handle hit padding | `+2` (Lunar), `10` px anchor hit (OneConfig) | `[WEB]`/`[LOCAL]` |
| Anchor dot | `5` px idle, `8` px idle -> `14` px active | OneConfig, LiquidBounce |
| Selection outline | `1` px normal, `1.5-2` px selected | LiquidBounce, luka |
| Position badge | `14` px high, `12` px font | LiquidBounce |
| Measurement badge | `16` px high, `10` px font, `5` px pad, radius `3` | OneConfig |
| Guide line | `1` px; glow `6` px at `70 %` | LiquidBounce, mako |
| Grid alpha | `0.07` (OneConfig), `25 %` grey (LiquidBounce) | `[WEB]` |
| Keep on screen | `2` (Lunar) to `12` (OneConfig) | mixed |
| Undo depth | `32` (ours), `50` (Lunar, luka), `64` (mako), `100` (OneConfig) | mixed |
| Scale step | `0.01` (Lunar), `0.05` (luka), `0.25` (OneConfig) | mixed |
| HUD panel radius | `4` or `0` (Lunar), `4` (OneConfig), `10` (mako) | mixed |
| HUD text inset | `4` px | Lunar |
| HUD padding | `4` | Lunar, OneConfig |
| Anchor zones | `3x3` thirds | LiquidBounce, mako |
| Anchor model | `9` (OneConfig), `10` (Lunar) | mixed |
| Nudge | `1` px (Lunar/OneConfig), `10` px Shift, `24` px panel (OneConfig) | mixed |

---

## 7. Delta to OjbsScreen / OjbsHelper

Evidence for "ours" is research/82 and research/87 `[LOCAL]`.

| Area | Modern baseline | Ours today | Gap |
|---|---|---|---|
| Anchor set | 10 (Lunar) or 9 | Java editor has 11 incl. plain `bottomCenter`; Rust 10 | D3, fix table |
| Scale handle | 5x5 or corner handles | none in either editor | D19 |
| Snap | screen + element edges/centres, 2-8 px, guides | Java anchors only; Rust grid only | D18 |
| Guide colour | accent / Lunar magenta | Java `0x80FF7799` | D18 |
| Measurement | dashed line + badge | none | - |
| Anchor zones | 3x3 overlay while dragging | none | - |
| Undo | 50-100 grouped | Rust 32, Java 50 burst | D22 |
| Profiles | persisted | Java in-memory, 832-char export cap | D20/D21 |
| Keep visible | 12 px | 2 px | 71 §3 |
| HUD radius | 4 or 0 | Rust 5/6/7 | D7 |
| Text shadow | default true | Rust false | D8 |
| Baseline | `h/1.88` | Rust v-centred | D9 |
| Action bar | settings/eye/lock/delete | Java gear/X only; Rust none | D19 |
| Shortcut help | plate or sheet | hint line / 3-line cheatsheet | PARTIAL |
| Mod menu | icons, tooltips, NEW, compact, favourites | partial | Patch notes 7 parity |

---

## 8. Ranked top 10 UI improvements

Order is by visible impact per unit of work. Effort: **S** <= half a day, **M** 1-3 days,
**L** > 3 days. Files are named as targets; nothing here is implemented in this sweep.

### 1. HUD chrome parity pass - S (Java) / M (Rust)

Bring every element to Lunar's chrome rules: radius `4` when `roundedCorners` else `0`;
`4` px text inset; `textShadow` default `true`; text alpha floor `4`; baseline
`y + h/1.88 - lineH/2 + 0.5`; panel `0x6F000000`; border `0x9F000000` at `0.5`; offsets
applied at `1/scale` with the anchor pivot `origin - edgeRate*scale`.
Files: `crates/ojbs-hud/src/hud.rs`, `crates/ojbs-core/src/config.rs`, `OjbsHelper.java`.
Why first: it changes every element on screen and closes D7/D8/D9 in one pass. Sources:
research/56 §1, research/71 §5 `[LOCAL]`; OneConfig `HudStyle` `[WEB]`.

### 2. Selection chrome, handles and action bar - M

Draw a `1 px` accent box around every HUD in the editor; hover fill accent @ `20-30 %`;
selected box `1.5-2 px`; four `8x8` corner handles (white ring, accent fill) for resize, and
a `5x5` diamond `0xFF7FFFD4` for scale. Add a floating action bar with settings / eye /
lock / delete, `24 dp` icons, `8 dp` gaps, `12 dp` shadow, plate radius `8-10`.
Files: `OjbsScreen.java` HUD tab draw + hit test, `crates/ojbs-hud/src/editor.rs`.
Why: it is the single most recognisable "modern editor" cue. Sources: luka `[WEB]`,
OneConfig `[WEB]`, research/56 §4 `[LOCAL]`.

### 3. Snap engine with guide lines - M

Candidate lines per axis: screen `0`, centre, max, and `4 px` padding; every element's
start / centre / end. Threshold `6` px in the editor, with `2` px precision for edge-to-edge.
Equal-gap snapping at `2` px touch tolerance. Draw guides as `1 px` accent lines spanning
both boxes, alpha `0.9`, optional `6 px` glow at `70 %`. Hold Alt to disable.
Files: `OjbsScreen.hudSnapAdjustX/Y`, `crates/ojbs-hud/src/editor.rs`.
Sources: OneConfig `HudSnapping` `[WEB]`, LiquidBounce `[WEB]`, luka `[WEB]`, mako `[WEB]`.

### 4. Measurement overlay - M

While dragging or holding Alt, draw side gaps to the nearest neighbour and pair-distance
badges: dashed `3/3` lines, badge `16` px high, `5` px padding, `10` px font, radius `3`,
accent fill with on-accent text. Side-gap lines at `45 %`, badges at `90 %`.
Files: `OjbsScreen.java`, `editor.rs`.
Sources: OneConfig `HudMeasure` `[WEB]` (exact constants in §3.1).

### 5. 3x3 anchor-zone overlay and the 10-anchor fix - S

While dragging, show the screen as a `3x3` grid. Anchor dots `8 px` at `55 %` opacity;
the active dot grows to `14 px` with a `10 px` glow and a `2 px` ring, all over `100 ms`
ease. Zone border `15 %` white -> accent; fill `3 %` -> accent `18 %`. On drop, snap the
element to that zone's anchor. At the same time replace the Java editor's 11-entry anchor
table with Lunar's 10 and align indices with `OjbsHelper`.
Files: `OjbsScreen.java:217-223`, `4786-4813`; `crates/ojbs-hud/src/hud.rs`.
Sources: LiquidBounce `[WEB]`; research/82 D3 `[LOCAL]`.

### 6. Scale handle with pivot - M

Implement Lunar's scale handle: pivot `origin - edgeRate*scale`, dead zone `0.5` px,
`scale = round(mouseFactor*100)/100`, clamped to the element's min/max. Draw `5x5` at
`0xFF7FFFD4`. If the corner-resize model is preferred, follow mako/luka (`4 px`/`8*u` handles)
instead, but keep the pivot maths.
Files: `OjbsScreen.java` HUD editor, `editor.rs`, `hud_model.rs`.
Sources: research/56 §1.3-1.4, §4.1 `[LOCAL]`; mako `[WEB]`; luka `[WEB]`.

### 7. Undo/redo grouping and nudge coalescing - S

Group a gesture into one history entry, coalesce held-arrow nudges within `700 ms`, keep a
float tolerance of `1e-3`, clear redo on a new edit, cap Rust at `50` and Java at `100`.
Files: `crates/ojbs-hud/src/editor.rs`, `OjbsScreen.java`.
Sources: Lunar `50` `[LOCAL]`, luka `50` `[WEB]`, mako `64` `[WEB]`, OneConfig `100` `[WEB]`.

### 8. One palette source of truth - S

Replace the ad-hoc colours in both editors with the `OjbsTokens` table in §4.4: editor
surface `0xEE0E0C10`, raised `0xFF15171B`, border `0x33FFFFFF`, text `0xFFDCE1E9`, dim
`0xFF8E98A8`, accent `0xFF8942DA`, guide `0xFFD93CFF`, danger `0xFFC42B2B`, warning amber,
success `0xFF4DAC68`. Do not touch the in-game HUD chrome - that stays Lunar.
Files: `OjbsScreen.java`, `editor.rs`.
Why: the current Java guide `0x80FF7799` is neither Lunar nor coherent with the accent.
Sources: §4 table `[WEB]`.

### 9. Motion system - S

Adopt the durations in §5: `100` ms for handles/zones/badges, `150` ms standard,
`160-180` ms tabs and drawers, `200` ms editor fade, `220` ms search expand. Use cubic
ease-out as the default curve. Never animate layout size; respect a reduced-motion flag.
Files: `OjbsScreen.java`, `editor.rs`.
Sources: OneConfig, LiquidBounce, mako, PanelStudio `[WEB]`.

### 10. Mod-menu row and detail polish - M

Match the Lunar mod-menu affordances: `14x14` icon, `NEW` pill, favourite star, compact
mode toggled by a nine-dot button, setting tooltips, keybind chip `70x12` with an `8x8`
reset and a clash colour `0xFFD94242` plus a `14`-high radius-`4` tooltip, search `16` high,
chips `12` high, row `20` (compact `14`). Persist profiles and raise the export cap.
Files: `OjbsScreen.java`.
Sources: Lunar Patch Notes #4/#7 `[WEB]`; research/87 §2 and §5 `[LOCAL]`; research/82 D12-D22.

**Honourable mentions (11-15):** marquee + clipboard (copy/cut/paste/duplicate/select-all);
per-HUD visibility keybind with `300 ms` hold; `12 px` keep-on-screen clamp; shortcut-sheet
dialog grouped by Moving/Selecting/Editing; grid overlay at `7 %` alpha.

---

## 9. Sources

**Cloned or read from web sources**

- OneConfig - `https://github.com/Polyfrost/OneConfig`, commit `f280e0f`
- EvergreenHUD - `https://github.com/Polyfrost/EvergreenHUD`, commit `579dd81`
- LiquidBounce - `https://github.com/CCBlueX/LiquidBounce`, commit `43a2a7e`
  - HUD editor docs: `https://liquidbounce.net/docs/theme-system/hud-customization`
  - HUD editor blog: `https://liquidbounce.net/blog/article/yEg1V7uW`
  - Design concepts: `https://liquidbounce.net/blog/our-design-concepts-are-now-public-zZYIe4fw`
- luka-client - `https://github.com/lukalul/luka-client`, commit `25b824b`
- makoclient - `https://github.com/makoclient/makoclient`, commit `ac65690`
- PanelStudio - `https://github.com/lukflug/PanelStudio`, commit `c37842a`

**Official pages**

- Lunar Patch Notes #4 - `https://www.lunarclient.com/news/patch-notes-4`
- Lunar Patch Notes #7 - `https://www.lunarclient.com/news/patch-notes-7`
- Lunar HUD setup article - `https://www.lunarclient.com/news/the-best-hud-setup-for-lunar-client`
- OneConfig - `https://www.polyfrost.org/projects/oneconfig`; docs
  `https://docs.polyfrost.org/oneconfig/huds/creating-a-hud`
- Lunar features - `https://www.lunarclient.com/features`

**Third-party references**

- HUD Layout Editor - `https://modrinth.com/mod/hud-layout-editor`
- NexUI - `https://github.com/bitzzdev/NexUI`
- Laby HUD - `https://laby.net/client/mods/hud`
- OmniClient - `https://omni-client.com`
- VoidClient - `https://www.grav1ty.eu/en`
- HUD+ - `https://modrinth.com/mod/hud-plus`
- hud designer - `https://modrinth.com/mod/hud-designer`
- TechBloat Lunar mod guide -
  `https://www.techbloat.com/how-to-use-mods-with-lunar-client-full-guide-2.html`
- Dribbble Minecraft UI - `https://dribbble.com/search/minecraft-ui`;
  `https://dribbble.com/drawncodes`
- Behance HUD search -
  `https://www.behance.net/search/projects/Dark%20Game%20Interface%20hud%20design`

**Local context read**

- `research/56-lunar-hud-exact-port.md`, `research/71-hud-merge-lunar-oneclient.md`,
  `research/73-hud-performance-bakeoff.md`, `research/82-hud-editor-parity-matrix.md`,
  `research/87-lunar-settings-keybinds-re.md`, `research/13-mod-menu-visual-spec.md`

---

## Summary

- Every serious editor converges on: accent box, corner handles, 3x3 zones or 9/10-point
  anchors, magnetic guides, measurement badges and an action bar.
- Exact tokens: grid `8-10`, magnet `4-8`, micro-motion `100-150` ms, surfaces `160-220` ms,
  undo `50-100`, keep-visible `12`, badge `16`/`10`, anchor dot `5-8` -> `14`.
- Lunar's behaviour set + OneConfig's feature set + LiquidBounce's overlay language is the
  target shape; luka and mako give the compact in-game chrome.
- The top three builds for us: HUD chrome parity, editor selection chrome + handles, and the
  snap/guide engine.
