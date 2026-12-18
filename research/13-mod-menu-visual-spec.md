# 13 - Mod menu visual spec (`OjbsScreen`, `axu` shell)

**Desk:** research subagent (read-only). **Date:** 2026-12-17. **Status:** design spec, no code changed.
**Target:** our in-game mod menu on 1.8.9. Current shell: `OjbsScreen extends axu`, opened by RSHIFT, tabs HUD/Mods/Cosmetics [LOCAL `java/ojbs-helper/src/OjbsScreen.java`, `OjbsHelper.java`]. Lunar's default for `modMenu` is also Right Shift [LOCAL `08-ingame-ui-cosmetics-intel.md`].
**Rule:** capability parity with Lunar's menu surface, original visuals. Only dimensions and behaviour facts are reused; no Lunar art, textures, code or layout files.

Evidence tags: `[LOCAL]` repo file or read-only local Lunar install, `[DOC]` Apollo/mod docs or official docs, `[INFERRED]` this spec's own design decision.

## 0. Source facts this spec is built on

| Fact | Value | Tag |
|---|---|---|
| Lunar menu panel | 492 x 303 logical px, centred; header 32; divider y+32.5; left rail 105; content at x+110, y+42.5, w−115 | [LOCAL] 08 |
| Lunar tabs | 16 px tall, centred, 8 px gaps; close 16x16 at (w−24, +8) | [LOCAL] 08 |
| Lunar profile rail | rows 14 px in 16 px slots from y+43; pencil at x+95; profile cap 8 | [LOCAL] 08 |
| Lunar content panes | Mod list and a one-mod detail pane (`FeatureSettingsWidget`) are separate views in the content region | [LOCAL] 08; single-pane at reference is this spec's choice [INFERRED] |
| Lunar settings tab | sub-tabs general / performance / controls; search 100x14; 4 px scrollbar; 2-column compact options; 15 px indent | [LOCAL] 08 |
| Lunar mod catalogue | 99 mods, 1,312 documented options | [DOC] 07 |
| Option types | Boolean 805, String/color 267, Float 159, Integer 76, Double 4, Long 1 | [DOC] 07 |
| Bounds / descriptions | 240 options with min+max (66 mods); 263 with a description; 10 mods have only `enabled` | [DOC] 07 |
| Sort strings | `CUSTOM: Your Custom Sorting \| LAST MODIFIED: Sort Mods by Last Modified \| ALPHABETICAL: Sort Mods Alphabetically` | [LOCAL] 09 |
| Persisted order | `panelIndex` per mod, dense 1..N with gaps after removals; observed up to 89 | [LOCAL] 09 |
| Per-mod file shape | `{version, coreVersion, enabled?, options{}, panelIndex, lastModified, seen?}` plus nested child objects | [LOCAL] `Default\mods\*.json` |
| Per-profile map | `mods.json`: `MOD_ID -> {options, panelIndex, position, x, y, enabled}` | [LOCAL] 09 |
| Profile list | `profile_manager.json` array of `{name, displayName, default, active, iconName, server}` | [LOCAL] install |
| Chat labels | `modMenu`, `searchPlaceholder`, `sortingOptions`, `profileOptions`, `profileName`, `hudDisplayOptions`, `hudOptions`, `hudMods`, `menuBlur`, `toggleKeybindClash` ("Clashes with: $0") | [LOCAL] `lunar-lang.jar` `en_US.json` |
| Current panel clamp | `min(320, l-16) x min(180, m-16)`, falls back to full screen below 80 | [LOCAL] `OjbsScreen.layout()` |
| Font | `avn` has `int[256] charWidth`, `fontHeight` field `a` = 9 | [LOCAL] javap of `1.8.9.jar` `avn.class` |
| No disk I/O in helper | Render callback must stay lean; no disk I/O, no blocking | [LOCAL] README / 02 |

## 1. Panel model

### 1.1 Dimensions

- **DIP** = one 1.8.9 GUI-scaled unit (`avr` scale). At GUI scale 2, 1 DIP = 2 physical px; the layout below never uses fractions.
- Panel: `W = min(492, l - 16)`, `H = min(303, m - 16)`; if `W < 320` or `H < 180`, use `W = l`, `H = m` (keeps the current shell's fallback [LOCAL]). Floor `W,H` at 40.
- Position: `x = (l - W) / 2`, `y = (m - H) / 2` [LOCAL current behaviour]. All ints.
- Reference: 492 x 303 at `l >= 508 && m >= 319` (GUI scale 2 on 1080p gives 960 x 540 logical, so the reference fits).

### 1.2 Regions (relative to panel origin)

| Region | Rect | Notes |
|---|---|---|
| Header | `0,0,W,32` | Title `ojbs` at `10,11`; tab strip centred, 16 tall at `y=8`; version text right of tabs; close 16x16 at `W-24,8`. 1 px divider at `y=32`. |
| Body | `0,33,W,H-51` | Ends above the footer. |
| Profile rail | `0,33,105,H-51` | 5 px inner pad; list starts `y=43`; footer buttons bottom-aligned. |
| Content | `110,42,W-115,H-64` | Search row, chip row, then list or detail. |
| Footer | `0,H-18,W,18` | Left: `RSHIFT close - ESC back`; right: save status / `Ctrl+Z undo`. |

- Rail: profile slot 16 high (row 14 + 2), cap 8 profiles [LOCAL] 08]; active row filled, icon 8x8, name ellipsized at 70 px, pencil 8x8 at `x+95`. Bottom stack: `Edit HUD` 88x11, `New Profile` 94x12, `Import` 94x12, 4 px gaps [LOCAL] 08 geometry].
- Content internal: search row `16` high at content top; chip row `12` high at `+20`; list top `+38`. Detail state replaces search/chips with a 24 px detail header.

### 1.3 Tabs and per-tab contents

Five tabs: **HUD, Mods, Cosmetics, Apollo, Settings** (today's shell has the first three [LOCAL]).

| Tab | List | Detail / actions |
|---|---|---|
| HUD | Registry modules (16 today [LOCAL] README), row shows enabled toggle, anchor chip, scale | Anchor 5-way selector, `dx`/`dy` steppers (-4096..4096), scale slider 0.5..4.0 [LOCAL] `config.rs` clamp], module options |
| Mods | Module catalogue, sorted/filtered (schema holds 99 mods / 1,312 options [DOC] 07) | Option rows for one mod, reset defaults / reset position, keybind toggle |
| Cosmetics | Appearance panel text from the Route A worker, read-only | Refresh button; 14-line / 96-char cap already enforced Rust-side [LOCAL] |
| Apollo | Read-only stores: cooldowns 32, notifications 8, beams 32, borders 32, team 32 [LOCAL] `OjbsHelper` caps | Debug line `apollo b=… br=… team=… cd=… n=…` [LOCAL], per-store clear |
| Settings | Sub-tabs General / Performance / Controls [LOCAL] 08 grammar] | Profile options (name, icon, server), menu blur [LOCAL lang `menuBlur`], GUI scale override, HUD scale, reset all |

### 1.4 Focus and hover states

| State | Visual (1 px, no AA) | Rules |
|---|---|---|
| Hover | Fill `0x14FFFFFF` over the row; cursor text only on clickable widgets | Mouse only; never implies focus |
| Selected row | Fill `0x224E96FF` + 2 px accent bar at left edge | Survives scroll and filter changes by mod id |
| Keyboard focus | 1 px accent outline inset 1, drawn last | Always visible; one focus owner per screen |
| Active tab | 2 px accent underline + white label | Inactive tab label dim `0xFF9AA3B2` |
| Disabled | Text `0xFF606870`, no hover fill, no ring | Still readable |
| Drag source | 60% alpha ghost row following the cursor; 1 px insertion line | Custom sort only |
| Key capture | Chip turns accent, label `Press a key...`, red border on conflict | Swallows all input |

### 1.5 Scroll behaviour

- Viewport: list height `= H - 64 - 38` = 201 at reference; detail options viewport `= content height - 24` (or -38 with the options search).
- Row pitch: comfortable 24 (20 row + 4 gap), compact 16 (14 + 2). Toggle via the layout button [LOCAL] 08 has large/compact].
- Visible rows: `floor((viewport - 8) / pitch)` -> **8 comfortable / 12 compact** at reference; 15 / 23 at a 420-tall panel.
- Wheel: one notch = 3 rows; clamped `0..max(0, contentRows - visibleRows)`. No smooth/inertial scrolling, integer offsets only.
- Scrollbar: 4 px wide, right edge, thumb `max(8, viewport^2 / contentHeight)`, draggable.
- Keyboard: selection scrolls minimally into view; PageUp/PageDown = one viewport.
- The options list is virtualized: only visible rows plus 2 overscan are built.

### 1.6 Search chips

Chip 12 px high, 4 px horizontal padding, 4 px gap, 1 px border when selected. Horizontal wheel scroll when the row overflows; 8x12 `<`/`>` arrows and 8 px edge fade.

| Group | Chips | Mode |
|---|---|---|
| Status | `All`, `On`, `Off` | single-select, `All` default |
| Attribute | `Has settings` | toggle; hides mods whose option count is 0 (10 mods [DOC] 07) |
| Category | `HUD`, `Combat`, `Render`, `Server`, `Mechanic`, `Dev` | single-select, `All` implied when none; `Dev` hidden unless build flag [LOCAL] 08 hides dev the same way] |

- Disabled chips (no matches in the current query) drop to `0xFF606870` and do not respond to hover/click.
- Search field: 16 high, magnifier 8x8, placeholder `Type to search...` [LOCAL lang]. Matching is case-insensitive substring on display name, mod id and option keys; multi-word queries AND their prefixes [LOCAL] 08 fuzzy/prefix grammar].
- `Esc` clears the query first, then closes the menu.

## 2. Mod list

### 2.1 Row anatomy (20 px, full content width)

| Element | Rect | Behaviour |
|---|---|---|
| Drag handle | `x+2, y+5, 6x10` (2x3 dots) | Visible on hover/selected in CUSTOM only; drag reorders |
| Badge | `x+9, y+3, 14x14` | Mod icon if present, else first letter in uppercase on a colour from a stable hash of the mod id (own palette) |
| Name | `x+27, y+6` | Ellipsized by measured width; full name in a tooltip |
| Keybind chip | right `50..90`, 10 high | `KEY_RBRACKET` -> `RBRACKET`, max 40 px, ellipsis; empty when unbound |
| Option count | right-aligned ending `x+w-28` | Dim number, hidden when the mod has only `enabled` |
| Enabled toggle | track 12x6 at `x+w-18, y+7`; hit rect 16x16 | On = accent, off = `0xFF3A3F4A`; knob 4x4 moves 6 px |

- Unknown mod id: `?` badge, name dim, `unknown mod` suffix, options read-only, still reorderable and disableable.
- Favourite star 8x8 appears at the left of the name only in LAST MODIFIED sort, to explain pinning.

### 2.2 Sort modes (exact behaviour)

| Mode | Comparator | UI |
|---|---|---|
| `CUSTOM` | Ascending `panelIndex` (missing = `i32::MAX`), then display name case-insensitive, then id | Drag to reorder. Drop writes dense `panelIndex = 1..N` over the full catalogue: extract visible ids, reorder them, merge back into their visible slots, keep hidden mods' relative order |
| `LAST MODIFIED` | Favourites first, then `lastModified` descending (missing = 0), then name, then id [LOCAL] 08 comparator] | Favourites pinned; star shown |
| `ALPHABETICAL` | Display name case-insensitive, then id; favourites not pinned | Plain A-Z |

Control: 14 px dropdown at the search row right showing the current mode. Click cycles `CUSTOM -> LAST MODIFIED -> ALPHABETICAL`; right-click opens a 3-row popover with the exact Lunar descriptions read as tooltips [LOCAL] 09]. Sort order never mutates `panelIndex` except a CUSTOM drag.

## 3. Options pane (mod detail)

- Header 24 px: back chevron 8x8, badge 14x14, name, enabled toggle at right.
- Meta line 10 px: `31 options - HUD - toggle RBRACKET`, dim.
- Optional options search 14 px; groups are 14 px headers from the option key prefix.
- Option row 24 px: label at `x+8`, width `min(160, 55%)`; widget right-aligned at `x+w-8`; reset 8x8 on hover. Descriptions in a tooltip, never inline (rows never grow).

| Option type | Count in Lunar docs [DOC] 07 | Widget |
|---|---|---|
| Boolean | 805 | Toggle 12x6; click anywhere on the row toggles |
| String (all colors) | 267 | HSV popover (below) |
| Float / Double | 163 | Slider, track 100x2, knob 4x8, value text 40 right |
| Integer / Long | 77 | Slider, integer step 1 |
| Enum (our schema) | 0 in docs; modes are booleans/bounded numbers [DOC] 07 | Segmented control if <= 4 values and it fits, else dropdown |
| Keybind (our schema; lives in `options`/`controls.json` [LOCAL] 09) | - | Key capture chip 50x14 |
| List (our schema) | - | Editable rows, 16 high each |
| Text (our schema) | - | Single-line field 14 high |

- **Slider:** step `1` for integer/long; float step = `10^-decimals(default)` clamped `0.01..1`, or `(max-min)/100` when no default. Click track jumps, drag updates, Shift is 1/10 step, double-click value opens an 8-char numeric edit. Out-of-range or NaN values clamp to min and show a 6x6 warning dot.
- **Enum:** segmented segments 14 high, 6 px padding, 1 px divider, accent underline on the selected one; dropdown popover max 8 rows x 14 with a 4 px scrollbar.
- **Color:** popover 120x84: SV square 64x48, hue bar 8x48, alpha bar 8x48, hex field 64x12, preview 12x12. Hex accepts `#RRGGBB`, `#AARRGGBB` and 8 digits without `#`; alpha 0..255 shown as a percent; invalid input keeps the last valid value. Defaults are `#AARRGGBB` (alpha first) [DOC] 07].
- **Keybind:** click -> capture next `Keyboard.getEventKey()` or mouse button (MOUSE4/5 exist in real configs [LOCAL] 09); `Esc` cancels; right-click or Delete clears [LOCAL lang "Right click to clear."]. Conflict: chip border red and tooltip `Clashes with: <mod>[, <mod>]` [LOCAL lang]; one 6x6 red triangle at the chip's left; assignment is still allowed.
- **List:** rows of field 120 + remove 8x8, `+ Add` row, cap 64 entries, 32 chars each.
- **Text:** max length per option (default 32, path 128, chat-like 256); caret 1 px blinking 500 ms; Left/Right/Home/End, Backspace/Delete, Ctrl+A, Ctrl+V paste sanitized to one line (strip CR/LF and control chars).
- No enum/keybind/list/text option exists in Lunar's 1,312 docs today [DOC] 07; those widgets are for our own schema and for per-mod keybind files.

### 3.1 Keyboard navigation

| Context | Keys |
|---|---|
| Global | `Tab`/`Shift+Tab` cycle regions (tabs -> rail -> search -> chips -> sort -> list -> footer); `Esc` back one level, then close |
| Tabs | Left/Right move, Enter activates |
| List | Up/Down, Home/End, PageUp/PageDown, Enter or Right opens detail, Left collapses |
| Detail | Up/Down rows, Left/Right adjust or cycle, Enter activate, Space toggle, Tab next row, Home/End, Esc back |
| Key capture | Any key captures; Esc cancels; Delete clears |

Focus ring is a 1 px accent rectangle inset 1 in the focused widget's rect. Focus is stored by stable widget id, so it survives list rebuilds, filtering and sort changes.

## 4. Data flow

### 4.1 Ownership

| Concern | Owner | Why |
|---|---|---|
| Mod/option schema, defaults, min/max | Rust (`ojbs-core`) | Single registry shared by HUD, agent and menu [LOCAL] README |
| Persisted values, profiles, `panelIndex` | Rust | Atomic config lives in `ojbs-core::Config` [LOCAL] `config.rs` |
| Validation, clamping, unknown-id filtering, deep merge, BOM strip | Rust | Already implemented [LOCAL] `config.rs` |
| Debounce, atomic write, undo stack | Rust | Helper must not touch disk [LOCAL] contract |
| Cosmetics text, Apollo stores, debug line | Rust worker builds, render thread pushes | Existing revision-gated push [LOCAL] `appearance_display.rs`, `render.rs` |
| Focus, selection, scroll, hover, caret, capture, drag | Helper (`OjbsScreen`) | Per-frame transient UI state |
| Rendering only | Helper | GL context is current at `ave.h()` [LOCAL] |

### 4.2 Push/pull contract (proposed, mirrors the existing `Boot` pattern)

- Rust -> helper: `Boot.pushMenuModel(String json)` and `Boot.pushMenuStatus(String line)`, called on the render thread only when a revision changes (same pattern as `last_pushed_revision` [LOCAL] `render.rs`). Model capped 64 KiB; strings sanitized and capped like `setHudCosmetics` [LOCAL].
- Helper -> Rust: `OjbsHelper.pollMenuEvent() -> String`, drained once per frame after `Boot.onFrame`. Events: `toggle:<MOD>`, `set:<MOD>:<KEY>=<JSON>`, `reorder:<MOD>:<INDEX>`, `profile:<NAME>`, `undo`, `redo`, `close`. Bounded queue 256, oldest dropped with a counter.
- The helper never opens a file, never blocks, never throws; the Rust side keeps the last good config in memory.

### 4.3 Files

| File | Shape | Source |
|---|---|---|
| `hud.json` (logical; today `%APPDATA%\ojbs\config.json` [LOCAL] `main.rs`) | `{general, hud, modules{MOD_ID:{enabled, keybind, anchor, dx, dy, options{}}}}` | [LOCAL] `Config` |
| `mods\<MOD_ID>.json` | `{version, coreVersion, enabled, options{}, panelIndex, lastModified, favorite?}` plus nested child objects | [LOCAL] Lunar shape |
| `mods.json` (per profile) | `MOD_ID -> {options, panelIndex, position, x, y, enabled}` | [LOCAL] 09 |
| `controls.json` | Global keybinds (menu key, wheel keys) | [LOCAL] 09 split |
| `profiles.json` | `[{name, icon, server, active}]`, cap 8 | [LOCAL] `profile_manager.json`, 08 |

### 4.4 Write path

1. Event applied to the in-memory `Config` (last good copy).
2. Undo entry pushed: `{seq, mod, key, old, new, coalesceKey, ts}`. Slider drags coalesce while `(mod,key)` matches within 500 ms; **depth 32**, redo cleared on any new edit.
3. Mark dirty; deadline `now + 250 ms` (trailing debounce).
4. Writer thread at the deadline serializes pretty JSON, writes a sibling `.tmp`, fsyncs, renames over the target [LOCAL] `Config::save` pattern], then re-reads to verify.
5. Immediate flush on menu close, profile switch, world unload or JVM shutdown.
6. Write failure: keep dirty, retry `250 -> 2000 ms` backoff, footer shows `save failed: <err>`, never lose the in-memory edit.
7. Load: BOM strip, parse, deep-merge over defaults, drop unknown module ids, clamp [LOCAL] `config.rs`]. Parse failure keeps defaults in memory, shows a red banner and does **not** overwrite the file until an explicit save.

## 5. 1.8.9 font and GL constraints

- `avn` glyph widths are integer px from `int[256] charWidth`; `fontHeight` (`a`) = 9 [LOCAL] javap]. Always measure with `fr.a(String)`, never count characters.
- No anti-aliasing: the font is a bitmap atlas. Draw text at integer coordinates; shadow is exactly +1,+1; no fractional `glScalef` (only 1x or 2x for headings).
- Line pitch = `fr.a + 2` = 11 [LOCAL] `OjbsScreen` uses this].
- Ellipsis: binary-search the longest prefix whose measured width plus `"..."` fits (existing `fit()` [LOCAL]).
- Text outside `glBegin/glEnd`; rectangles as `GL_QUADS`; save/restore matrix mode, enables, blend, colour and texture binding in a `finally` [LOCAL] `OjbsHelper`.
- Clipping: `GL_SCISSOR_TEST` with integer rects converted to physical px by the GUI scale; restore after.
- GUI scale comes from `avr` and may be AUTO; never assume 2. All DIP values are ints, so 1x and 2x are exact multiples; a 1 DIP border is 1 px at 1x and 2 px at 2x.

| Metric | DIP | Note |
|---|---:|---|
| Panel max / reference | 492 x 303 | [LOCAL] 08 |
| Header / divider / footer | 32 / 1 / 18 | |
| Tab height / gap | 16 / 8 | [LOCAL] 08 |
| Rail width / content inset | 105 / 110 | [LOCAL] 08 |
| Profile slot / row | 16 / 14 | [LOCAL] 08 |
| Search row / chip row | 16 / 12 | |
| Mod row / gap / pitch | 20 / 4 / 24 | compact 14/2/16 |
| Option row / group header | 24 / 14 | |
| Toggle track / knob | 12x6 / 4x4 | |
| Keybind chip / badge | 50x14 max / 14x14 | |
| Slider track / knob | 100x2 / 4x8 | |
| Scrollbar / focus ring | 4 / 1 | |
| Text line pitch | 11 | `fr.a + 2` |

## 6. Edge cases

| Case | Behaviour |
|---|---|
| Empty mod list | Centred `No mods installed`; chips and search still active; no crash |
| 1,312 options, 200-row cap | Virtualize: row pool capped at 200 widgets, only visible + 2 overscan built; `O(n)` per frame, memory independent of option count |
| Malformed config | Banner `config unreadable: <err>`, defaults in memory, no overwrite until explicit save [LOCAL] BOM/deep-merge rules still apply |
| Unknown mod id | `?` badge, `unknown mod`, options read-only, still reorderable/disableable |
| Huge option name | Ellipsized label, full text in a tooltip wrapped at 200 DIP; row height fixed |
| Search no results | `No matches for "<q>"` + clear button; distinct from the empty-list state |
| Keybind conflict | Red chip + `Clashes with: ...` tooltip; assignment allowed, never silent |
| Option with no min/max | Slider falls back to 0..1 for float, 0..100 for int, with a warning dot |
| `min > max` | Swap on load, one footer warning |
| GUI scale change while open | Relayout from `avr`; keep tab, selection id, scroll fraction; clamp offsets |
| Ninth profile | `New Profile` disabled with tooltip `Profile limit reached (8)` [LOCAL] 08 |
| Duplicate profile names | Suffix ` (2)` in the rail; file name uses the stored id, not the display name |
| Apollo stores full | Fixed caps ([LOCAL] `OjbsHelper`); oldest cooldown recycled, notifications ring-buffer |
| Concurrent Lunar write | We own our files only; never write `%USERPROFILE%\.lunarclient` |

## 7. Build order

1. **Model + config layer (Rust).** Menu snapshot types, option schema, per-mod files, profiles.
   *Accept:* round-trip of all option types; malformed config keeps the last good copy; 32-deep undo with coalescing; 250 ms debounce coalesces 10 edits into 1 write; atomic rename verified by a kill test.
2. **JNI bridge.** `Boot.pushMenuModel` / `pushMenuStatus` / `pollMenuEvent`, revision-gated, bounded queue.
   *Accept:* harness pushes a 99-mod/1,312-option model, polls events back; zero disk I/O on the render thread; oversized or null strings are rejected safely; helper never throws.
3. **Screen skeleton.** Header, tabs, rail, search, chips, list/detail regions, footer, focus/ring states at 492x303 and at the 320x180 minimum.
   *Accept:* regions never overlap from 320x180 to 640x420; every coordinate integer; renders at GUI scale 1 and 2; only 5 tabs, 8 profiles max.
4. **List, search, sort.** Row anatomy, chips, three sort modes, drag reorder, virtualization.
   *Accept:* 99-mod list sorts deterministically in all three modes; CUSTOM drag persists dense `panelIndex`; filter+reorder keeps hidden mods' order; 8/12 visible rows at reference.
5. **Options pane.** All widget mappings, keyboard navigation, capture, conflict warning, reset.
   *Accept:* every type edits and reverts; keyboard-only run reaches every widget; focus ring always visible; conflict names the other mod; 1,312 options scroll under the 200-row cap.
6. **Persistence + edge cases.** Debounced atomic writes, undo/redo, banners, empty/no-result/unknown states, save failure path.
   *Accept:* every row in section 6 has a test; killing the game after a flush loses nothing older than 250 ms; reopening restores tab, profile and selection; no write ever targets the Lunar install.
