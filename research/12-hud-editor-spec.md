# 12 - HUD editor design spec (Lunar behaviour -> our editor)

Desk: read-only research. Sources mined offline: `research/06`, `07`, `08`, `09` §3, `research/apollo/mod-options-full.json`,
`crates/ojbs-hud/src/{hud.rs,main.rs}`, `crates/ojbs-core/src/{config.rs,modules.rs}`, and the local Lunar install under
`%USERPROFILE%\.lunarclient` (`settings/game/profile_manager.json`, `Default/mods.json`, `Default/mods/*.json`, `waypoints.json`).
No Lunar art, code, or assets are copied; only facts and data-model shapes.

Tag legend: **[LOCAL]** read directly from files on this machine (install or repo). **[DOC]** stated in a research doc or
Lunar-doc-derived material. **[INFERRED]** design inference of ours, not observed.

---

## 1. Data model

### 1.1 HUD element record (Lunar, as observed)

| Field | Type | Observed values / defaults | Tag |
|---|---|---|---|
| `id` / entry key | string | `FPS`, `CPS`, `KEYSTROKES`, `ARMORSTATUS`, `COORDINATES`, `POTION_EFFECTS`, `DIRECTION_HUD`, `ZOOM`, `FREELOOK`; child ids are `<MOD>_<CHILD>` (`KEYSTROKE_KEY_W`, `ARMORSTATUS_PROTECTION_CHILD`, `COORDINATES_X_CHILD`) | [LOCAL] |
| `enabled` | bool | optional; absent = mod default (`FPS true`, `COORDINATES false` seen). 70/99 mods default off | [LOCAL] |
| `position` | enum string | `topLeft`, `topRight`, `bottomLeft`, `bottomRight`, `middle_left` seen; `HudAnchor` enum has 11: `topLeft, topCenter, topRight, middleLeft, middleCenter, middleRight, bottomLeft, bottomCenterLeft, bottomCenterRight, bottomRight` | [LOCAL][DOC] |
| `x`, `y` | float | anchor offsets: `-0.099999905`, `27.9`, `51.679993`, `0.5`, `-96.0`; absolute model: `94.0`, `-1.0`, `37.0` | [LOCAL] |
| `scale` | float (option) | default `1.0`; 34 mods carry it; range `0.25..5.0`; exceptions `0.5..1.5` (bossbar, locatorbar, titles), `0.5..2.0` (markers), `0.25..2.0` (particlechanger). Editor rounds scale to `0.01` and clamps to the element's min/max | [LOCAL][DOC] |
| `textShadow` | bool (option) | `false` on FPS/CPS/POTION_EFFECTS; 28 mods have `text-shadow`, true 21 / false 7 | [LOCAL] |
| `background` | bool (option) | `false` on FPS/CPS; 26 mods, default true 21 / false 5 | [LOCAL] |
| `backgroundColor` etc. | color object | `{"value":1543767044,"chroma":true}`, `{"value":-7237231}` (lineColor), `{"value":-1778384897}` (backgroundPressedColor). `value` = signed int32 ARGB; `chroma` = animated colour | [LOCAL] |
| `panelIndex` | int | custom sort order; Default profile observed 1,2,5,7,8,9,10,11,14,15,16,17,26,33,57,58,61,62,81,84,86,88,89; documented range 0..95; dense 1..N with gaps where disabled mods were removed | [LOCAL] |
| `seen` | bool | "new mod" tutorial marker | [LOCAL] |
| `lastModified` | int ms epoch | `1797013060422` | [LOCAL] |
| `options` | map | heterogeneous: bool, float, numeric string, enum text, keybind `KEY_*`, color object, nested object | [LOCAL] |
| `version`/`coreVersion` | int | `44` / `4` in per-mod files and Default profile | [LOCAL] |

Per-mod override files `Default/mods/<MOD>.json` carry the same record plus `version/coreVersion`; the aggregate
`mods.json` holds `MOD_ID -> record`. Both are optional-key tolerant, so every file must be parsed as a map, never a strict struct [LOCAL].

### 1.2 The two coordinate models

- **A - anchor + offset** (Default profile): `position` names an anchor, `x`/`y` are offsets in GUI-scaled units. Survives
  resolution changes by construction. Our `Anchor` enum + `dx`/`dy` is exactly this model, with the documented rule
  "`dx`/`dy` always point inward" (`TopRight` = `cw - dx - w`) [LOCAL modules.rs][LOCAL hud.rs].
- **B - absolute pixels** (Arena PvP profile): only `x`/`y`, no `position`; values are screen-space pixels (`FPS x=94 y=19`,
  `KEYSTROKES x=-1 y=-1`) [LOCAL]. `-1` reads as "default corner" [INFERRED].
- Coexistence is a migration artefact: profiles created before/after the editor migration [DOC 09 §3.2].
- Sign convention differs between A in Lunar and ours: Lunar stores `bottomRight y=-96` for a panel lifted off the bottom
  edge [LOCAL], while our `BottomRight` resolves `ch - dy - h`, so positive `dy` moves inward [LOCAL hud.rs]. Our editor must
  keep our own convention and translate only when importing Lunar data (invert `y` for bottom anchors) [INFERRED].
- Lunar offsets are floats; our `dx`/`dy` are `i32` canvas pixels [LOCAL config.rs]. Keep `i32` for compatibility and round on
  import [INFERRED].

### 1.3 Colour and chroma

ARGB `u32`/`i32` everywhere: `[u8;4]` RGBA arrays in our theme [LOCAL config.rs], hex strings `#AARRGGBB` in the mod-option
catalog (`#6F000000` = 44% black panel, `#9F000000` = 62% border) [DOC 07], signed int32 + `chroma` in Lunar profile JSON [LOCAL].
`chroma:true` animates the hue; the schema keeps it as a sibling flag, never packed into the int [INFERRED].

### 1.4 Profiles

`profile_manager.json` = array `{name, displayName, default, active, iconName, server}`; four profiles on this install
(`Default` active, `Arena PvP`, `Hypixel Skyblock`, `UHC`, icons `crossed-swords`/`hypixel`/`apple`) [LOCAL]. Per-profile
directories hold `general.json`, `controls.json`, `performance.json`, `mods.json`, `mods/` [LOCAL 04]. Lunar caps profiles at 8 [DOC 08].

---

## 2. Capability list for our editor

| # | Capability | Lunar evidence | Priority |
|---|---|---|---|
| 1 | Drag to move, group drag of selection | `selectDragMods`, drag offsets per element | P0 [DOC] |
| 2 | Snap to nearest anchor + snap preview | `resetToClosest` on RMB, `HudAnchor.getMousePosition`, thresholds `field2=5.0`, `field3=2.0` | P0 [DOC] |
| 3 | Numeric entry of x/y/scale | "Position" option row, `NumberSliderWidget`, `NumberOptionWidget` | P1 [DOC] |
| 4 | Multi-select | `CTRL + Mouse1 - toggleModSelection` | P1 [DOC] |
| 5 | Undo / redo (grouped steps) | `CTRL+Z undoMovements`, `CTRL+Y redoMovements`, snapshots restore id/scale/x/y/enabled | P1 [DOC] |
| 6 | Options panel per element | hover gear handle opens element settings; `FeatureSettingsWidget` | P0 [DOC] |
| 7 | Search | `searchPlaceholder`, fuzzy/prefix filter | P1 [DOC] |
| 8 | Categories | chips `all, new, hud, server, mechanic, dev`; our registry has `Category::{Hud,Misc}` | P1 [DOC][LOCAL] |
| 9 | Profile switch | sidebar list, pencil edit, cap 8 | P1 [DOC] |
| 10 | Reset position / reset all | `resetToClosest`, reset-position and reset-settings icons | P0 [DOC] |
| 11 | Z-order from `panelIndex` | panelIndex is the persisted custom order | P0 [LOCAL] |
| 12 | Custom / alphabetical / last-modified sort | three documented sort modes | P2 [DOC] |
| 13 | Scale handle drag | second 8x8 handle, 0.01 rounding, per-element clamp | P1 [DOC] |
| 14 | Hide / delete selected | `CTRL+X` hides as one undo step; overlay `X` deletes | P1 [DOC] |
| 15 | Grid overlay and grid snap | not documented for Lunar; our addition | P1 [INFERRED] |
| 16 | Arrow nudge, Shift = fine | `moveWithPrecision` | P1 [DOC] |

---

## 3. Interaction state machine

States: `EDIT_OFF -> IDLE -> HOVER -> PRESS_PENDING -> (DRAG | SCALE_DRAG) -> SNAP_PREVIEW -> COMMIT`, plus modal
`OPTIONS_OPEN`, `SEARCH`, `PROFILE_MENU`, `CONFIRM_RESET`. The names are ours; only the behaviours are Lunar-documented [DOC 08 §1.3] [INFERRED].

- **EDIT_OFF.** Editor closed. HUD renders normally. Opening: `Right Shift` (mod-menu key), or the `editHudLayout` button; fade/scale-in over 1000 ms, highlight colour anim 500 ms [DOC].
- **IDLE.** Full-screen overlay over the live HUD and dimmed world. Shortcut cheat sheet bottom-left, `mods` pill centre, cosmetics/emotes icons flanking, bug-report icon bottom-left [DOC]. Mouse cursor is free; game keeps running [INFERRED].
- **HOVER.** Topmost element under the cursor gets a thin outline plus two 8x8 handles at its top-right (gear = settings, X = hide/toggle); handle glyphs darken on hover, go white when active [DOC]. Hit test uses reverse z-order (`panelIndex` descending) with 8 px padding (`field1=8.0`) [DOC]. Hover highlight is colour-animated, not instantaneous [DOC].
- **PRESS_PENDING.** LMB/RMB down on an element. If not selected: clear selection unless Ctrl held, then add. Per-element drag offset captured. `Ctrl+LMB` toggles one element in/out of selection [DOC].
- **DRAG.** Movement past a 3 px threshold moves all selected elements by the same delta. Offsets are updated in the model live; render is per frame. RMB on an element (or a release with no movement) runs `resetToClosest` [DOC].
- **SCALE_DRAG.** Dragging the second handle updates `options.scale`, rounded to 0.01, clamped to the element min/max [DOC].
- **SNAP_PREVIEW.** While dragging, if the element's centre or edge is within 5.0 units of an anchor position, draw the anchor guide and show the snapped ghost; the model value stays unsnapped until commit so undo records one clean step [DOC thresholds; preview rendering INFERRED].
- **COMMIT.** On release: push one undo group (timestamp `stepId`), reassign `panelIndex` if the drop reordered the panel, persist to disk atomically. A drag of N elements is one undo step [DOC grouping; persistence INFERRED].

**Keyboard** (all [DOC] unless noted): `Ctrl+Z` undo, `Ctrl+Y` redo, `Ctrl+X` hide selected as one step, arrows nudge, `Shift+arrow` fine step, `Ctrl+LMB` multi-select, `RMB` snap to nearest anchor. Ours additionally: `Escape` close options then editor, `R` reset selected position, `G` grid toggle, `S` snap toggle, `Delete` disable selected, `Ctrl+A` select all, `Ctrl+D` duplicate profile? no - duplicate is profile-only, `/` focus search, `F2` rename profile [INFERRED].

**Overlay behaviour while editing.** Editor consumes mouse and keyboard; HUD hotkeys are suppressed; game input keeps flowing unless the host pauses [INFERRED]. Elements still render their live data (so the layout is judged against real content), state-dependent panels that are empty are shown as placeholder boxes so they remain draggable [INFERRED]. Grid, anchor markers, and safe-area border are editor-only layers drawn above HUD, below handles [INFERRED].

---

## 4. `ojbs-hud.json` schema

Superset of today's `Config` (`{general, hud:{scale,fontPath,theme}, modules:{id:{enabled,keybind,anchor,dx,dy,options}}}`,
camelCase, `Anchor` kebab-case, root `#[serde(default)]`) [LOCAL config.rs][LOCAL modules.rs]. Current default path is
`%APPDATA%\ojbs\config.json`; the spec treats `hud.json` as the same document under its new name [LOCAL main.rs].

```json
{
  "general": {
    "onlyWhenFocused": true, "exitKey": "END", "windowTitleOverride": "",
    "processNames": ["javaw.exe", "java.exe", "lunarclient.exe"],
    "titleHints": ["Minecraft", "Lunar Client"], "classNames": ["LWJGL", "GLFW30"]
  },
  "hud": {
    "scale": 1.0, "fontPath": "",
    "theme": {
      "accent": [78,150,255,240], "panel": [10,12,18,185], "key": [20,24,34,180],
      "keyPressed": [78,150,255,235], "text": [255,255,255,255],
      "textDim": [168,178,196,230], "border": [255,255,255,30]
    },
    "editor": { "grid": 8, "snap": true, "showGrid": false, "snapThreshold": 5.0,
                "handlePadding": 8.0, "dragThreshold": 3.0, "scaleStep": 0.01 }
  },
  "modules": {
    "fps": {
      "enabled": true, "keybind": "", "anchor": "top-right", "dx": 14, "dy": 14,
      "panelIndex": 7, "locked": false,
      "options": { "background": "true", "textShadow": "false", "scale": "1.05" }
    },
    "clock": {
      "enabled": true, "keybind": "", "anchor": "top-left", "dx": 14, "dy": 50,
      "panelIndex": 2, "locked": false,
      "options": { "use24h": "false", "backgroundColor": "{\"value\":1543767044,\"chroma\":true}" }
    }
  }
}
```

Compatibility rules:

1. Every new key is optional with a serde default. Old files (no `editor`, `panelIndex`, `locked`) load unchanged; new files load in old builds because unknown fields are ignored (no `deny_unknown_fields`) [LOCAL config.rs].
2. Missing `panelIndex` = 0 = "registry order"; the editor assigns dense indices on first save [INFERRED].
3. `locked` mirrors Lunar `lock-to-vanilla-position`: a locked element cannot be moved or scaled in the editor [DOC 07].
4. Per-element `scale` stays in `options` (string or number, read via a tolerant `option_f32`) to match Lunar's option model and avoid a struct break; `hud.scale` remains the global multiplier, effective size = `hud.scale * options.scale` [LOCAL][DOC 07].
5. Colour objects are stored as JSON strings inside `options` for now, matching Lunar's `{value, chroma}` shape; a typed `ColorOption` is a later migration [LOCAL][INFERRED].
6. Profiles are separate files: `%APPDATA%\ojbs\profiles.json` (index: `[{name, active, icon, server}]`) and `%APPDATA%\ojbs\profiles\<slug>.json` (full copies of this document). `hud.json` never grows a profile key, so it stays a valid `Config` [INFERRED].
7. Loading uses the existing deep merge over registry defaults; unknown module ids are dropped before merge; `null` keeps defaults; BOM accepted; non-object root is a parse error [LOCAL config.rs].
8. Saving is atomic (`.tmp` + rename) [LOCAL config.rs].

---

## 5. Edge cases

| Case | Required behaviour | Tag |
|---|---|---|
| Off-screen after resolution change | Keep stored offsets; clamp only the drawn rect into the client area (list panels already clamp); show an "off-screen" badge with reset action; never silently rewrite the stored position | [LOCAL hud.rs][INFERRED] |
| Element wider/taller than screen | Clamp to `0..(cw - w)` like the list panel; editor shows it pinned at top-left | [LOCAL hud.rs] |
| Overlapping elements | Hit test topmost by `panelIndex` desc; Alt+click cycles the stack; overlap is legal, never a merge/delete | [DOC 08 merge behaviour][INFERRED] |
| Overlapping anchors | Two elements on one anchor are offset from each other, not merged; guide shows both | [INFERRED] |
| Min/max scale | Per element clamp `0.25..5.0` default (metadata may narrow it); global `hud.scale` stays `0.5..4.0` (existing `normalized()` clamp); scale rounds to `0.01` | [LOCAL mod-options-full][LOCAL config.rs][DOC] |
| DPI change / HiDPI | Re-read client area each frame; use physical canvas pixels for rendering and convert mouse coords to the same space; handle `WM_DPICHANGED` by re-clamping and redrawing, offsets unchanged | [DOC 08 method18/19][INFERRED] |
| Multi-monitor | Client-relative coordinates only; never store screen-space absolute positions (the legacy model breaks when the game moves monitors); migrate absolute entries to nearest anchor on load | [LOCAL two models][INFERRED] |
| Malformed config | Parse error -> built-in defaults, existing file left untouched, banner in editor; refuse to overwrite until backed up; BOM tolerated; non-object root rejected | [LOCAL main.rs][LOCAL config.rs] |
| Unknown module ids | Dropped at load today; editor shows an orphan notice before the first save and writes a `.bak` so dropped entries are recoverable | [LOCAL config.rs][INFERRED] |
| Duplicate `panelIndex` | Stable sort by index then registry order; editor renumbers densely on save | [INFERRED] |
| Negative offsets on bottom/right anchors | Legal; resolve formula already handles them; editor numeric field must accept negatives | [LOCAL hud.rs] |
| Odd dimensions on center anchor | Use `(cw - w) * 0.5`, keep the existing rounding (no half-pixel half-open discrepancy across modules) | [LOCAL hud.rs] |
| Hotkey clash while editing | Editor swallows all keys; module hotkeys resume on close | [INFERRED] |
| Config changed on disk while editor open | Detect mtime change, prompt reload/discard; never blind-save over external edits | [INFERRED] |
| Empty live data | Draw a placeholder box in editor so the element stays selectable | [INFERRED] |

---

## 6. Build order

1. **Config model extension.** Add `panelIndex: i32` (default 0), `locked: bool` (default false), `hud.editor` block, and `option_f32` helper to `ojbs-core`.
   *Acceptance:* old `config.json` fixtures load byte-identical values; new keys round-trip; `cargo test -p ojbs-core` green; scale still clamped `0.5..4.0`.
2. **Editor overlay shell + hit testing.** Toggle via a key, capture mouse, render outline and two handles on hover; draw cheat-sheet panel.
   *Acceptance:* hovering each of 23 registry modules outlines exactly that module; overlapping modules pick the higher `panelIndex`; Escape closes.
3. **Drag, snap preview, commit.** Move one element, snap to nearest of 5 anchors within threshold, commit and persist.
   *Acceptance:* dragging FPS to each anchor writes the expected anchor and offset; RMB resets to nearest anchor; one drag = one saved change; round-trip survives restart.
4. **Numeric entry + options panel + search/categories.** Per-element inspector (anchor dropdown, dx/dy, scale slider, background/textShadow toggles, generic `options` rows), search filter and category chips.
   *Acceptance:* typing `dx = 100` moves the element exactly 100 px inward for all anchors; scale slider clamps and rounds; every option in `options` renders an editable row by type; search finds "keystrokes" and "staff".
5. **Multi-select, undo/redo, nudge.** Ctrl+click selection, group drag, Ctrl+Z/Y stacks, arrow nudge with Shift fine step, Ctrl+X hide.
   *Acceptance:* a 3-element drag undoes in one step; redo restores exact positions; 10 rapid moves produce 10 undoable groups; undo restores enabled state after Ctrl+X.
6. **Z-order and sort.** Reorder selected elements to change `panelIndex` (drag in a list or "bring forward/back"), sort modes custom / alphabetical / last-modified; profile create/switch/rename/delete with cap 8.
   *Acceptance:* reordering updates draw order immediately and persists; switching profiles swaps all module positions; deleting the active profile falls back to Default.
7. **Hardening: migration, DPI, multi-monitor, malformed input.** Absolute-coordinate migration, off-screen badges, DPI change handling, backup-before-save, mtime conflict prompt.
   *Acceptance:* an Arena-PvP-style absolute file migrates to anchors and renders identically at 1280x720 and 2560x1440; a corrupt file opens the editor in defaults mode with the original untouched; moving the game window across monitors with different DPI keeps every element in the same logical spot.

Deliberate deviations from Lunar: no merge-on-drop of elements, no cosmetics/emotes shortcuts, no animated logo. Kept: direct manipulation, anchor snapping, handles, Ctrl multi-select, grouped undo, arrow nudge, panelIndex ordering, per-element options and scale.
