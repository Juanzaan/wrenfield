# 08 — In-game UX & Cosmetics Intel (Lunar 1.8.9 reference → ojbs original design)

**Author:** In-Game UX & Cosmetics Intel Researcher (subagent)
**Date:** 2026-12-17
**Nature of this report:** *behavioural/UX reference only*. The archive copy is a deobfuscated snapshot of the Lunar client; the local `.lunarclient` install is public/observable on-disk downloads. **Nothing here is a licence to reuse Lunar code, art, textures, models, sounds, names, or asset catalogues.** Section 6 draws the line between "same usage grammar, original implementation/art" and "do not touch".
**Cross-refs:** `01-protocol-dossier.md` (cosmetics protocol feasibility), `02-render-ui-architecture.md` (hook map / render options), `04-launcher-ux.md` (launcher UX). Overlap is avoided; this file is the in-game UI + emote/cosmetic/spray data + asset-format shape.

### Sources actually inspected

| Source | Path | Notes |
|---|---|---|
| Archive (Java, behaviour only) | `%TEMP%\opencode\lc-recon\Lopesnextgen__LunarClient\src\reference\java\com\moonsworth\lunar\...` (below: `…/lunar/…`) | Classes are partly deobfuscated; some methods are `methodN()`/garbled names. Names cited only where legible. |
| Local install | `%USERPROFILE%\.lunarclient\textures\assets\lunar\...` | `emotes\emotes.json`, `emotes\{models,textures,icons}`, `cosmetics.json`, `cosmetics\{index,indexes,compat.json,constants.molang,functions.molang}`, `sprays.json`, `badges.json`, `icons\`, `badges\`, `misc\` |
| Local JIT cache | `%USERPROFILE%\.lunarclient\jit\assets\lunar-jit\cosmetics\{cloaks,wings,models}` | 668 files, 29.6 MB |
| Launcher web UI bundle | `%USERPROFILE%\.lunarclient\ui\<sha1>\static\*.js` (3 builds, 76 JS each; inspected `e305378c…`) | Web components (`emote-wheel-component.js`, `spray-wheel-component.js`, `wheel.js`, `cosmetic-preview-modal.js`, `cosmetic-preview-escape-menu.js`, `marker-wheel-view.js`, `locker-settings.js`, `add-waypoint-view.js`, plus index chunks) |

---

## 1. In-game UI inventory (from the archive)

### 1.0 UI framework / primitives (what every screen is built from)

| Class (package under `client/ui/`) | Role / legible members |
|---|---|
| `LcuiScreen` | Base for all Lunar-style screens (`implements Bridge7_8, EventRegistrar`). Holds `width`, `height`, scaled logical dims `field9/field10`, widget list `field11` (CopyOnWriteArrayList, from `method25()`/`method4(reg)…`), `getScale()` (MC GUI scale × `field6=2.0F` user scale, with `Type.ALL/MODS` overrides; doubles at very high scale factors), `MenuBlur` background blur/colour wash (alpha clamped `min(alpha/255, 0.75)`), screen-space scissor/clip `field12`, click routing in reverse z-order (`method16` hit-test respects overlapping widgets), `method15()` UI click sounds (`gui.button.press` / `ui.button.click`, **throttled to one per 50 ms**), and a huge library of static draw helpers: rounded rects (`method53/method56/…`), gradients, circles/arcs (`method60–63`), texture blits with colourize (`method29–46`), 9-slice-ish corner cuts (`method51`), tooltip box (`method70–73`, animated 1000 ms colour pulse via `AnimatedValue(1000L, …)`), radial/curved progress arcs. `method18`/`method19` detect HiDPI ("displayHeight/logicalHeight"). |
| `GuiWidget` | Base widget: `x,y,width,height`, hover offsets `field1/field2`, parent `field4`, enabled/visible predicates (`BooleanSupplier field8`), children nested via `WidgetPanel<T>` (`field16` list, `AttachedPanel`), click/key/render/update hooks (`method1..method8`, `method3(render)`), background render toggle (`getShader`), rendered tooltip key (`field10` + args). |
| `CursorManager`, `MousePosition`, `Click2Base` | Cursor state, mouse helpers, click handling. |
| `ScreenStack`, `LcuiPopupScreen` | Screen stack + popup base (`field24=20.0F` margin, `OptionWidget` list). |
| Widget library `client/ui/widget/` (69 files) | Option rows: `OptionWidget`, `ToggleButtonWidget`, `CheckboxWidget`, `NumberSliderWidget`, `NumberOptionWidget`, `MultiNumberOptionWidget`, `CycleOptionWidget`, `CyclingEnumOptionWidget`, `DropdownWidget`, `EnumDropdownWidget`, `MultiSelectWidget`, `ColorPickerOptionWidget` (23 KB, extended picker), `KeybindOptionWidget`, `KeybindCaptureWidget` (10 KB — press-to-capture modal), `KeybindToggleWidget`, `KeybindResetWidget`, `TextOptionWidget`, `TextLabelWidget`, `TextFieldWidget`, `CommandOptionWidget`, `ListOptionWidget`, `ExpandableListOptionWidget`, `CollapsibleListOptionWidget`, `SoundListOptionWidget`, `ResourcePackListWidget`, `CrosshairEditorWidget`, `CrosshairPreviewWidget`, `BiomePreviewWidget`, `DayNightOptionWidget`, `ArmorHudOptionWidget`, `ApplyToAll*`, `HoverInfoOptionWidget`, `ResetDefaultsWidget`, `ProgressBarWidget`, `IconTextButton`, `TextButtonWidget`, `IconWidget`, `SpacerWidget`, `ScrollListWidget`, `TitledWidget`, `NavigationButtonWidget`, `MenuButtonWidget`, `WidgetContainer`, `AttachedPanel`. **Design read:** every setting is a row widget with hover tooltip; pickers are popovers; keybinds capture-next-key. |

Precision/HUD primitives: `client/ui/hud/` (65 files) — `HudComponent`, `HudRow`, `HorizontalHudRow`, `TextHudComponent`, `TextureHudComponent`, `ItemStackHudComponent`, `ToggleHudComponent`, `TwoColumnHudComponent`, `ScrollableHudComponent`, `HideableHudComponent`, `ConditionSetBuilder`/`HudConditionSet` (conditional visibility), `HudAlignment`, `HudAnchor` (11 anchors: `topLeft, topCenter, topRight, middleLeft, middleCenter, middleRight, bottomLeft, bottomCenterLeft, bottomCenterRight, bottomRight`), plus mixins for vanilla render hooks (`MixinCore*`).

### 1.1 Main menu (title screen / branding)

| Class (`client/ui/mainmenu/`) | Key facts |
|---|---|
| `MainMenuScreen extends LcuiScreen` | Base title screen; language path `.mainmenu`; background resource field. |
| `MainMenuHomeScreen extends MainMenuScreen` | Active home screen. Fixed `LunarTheme field22 = new LunarTheme()`. Seasonal/themed variants selected in `field21` list via `SeasonalThemeHandler`: `TournamentTheme` (dynamic), `HalloweenTheme` (Oct 24–Nov 3), `NewYearTheme` (Dec 31–Jan 7), `ChristmasTheme` (December), `AnniversaryTheme` (April 6), `SpringTheme` (Mar–Jun), `JapanTheme` (July), `SummerTheme` (Jul–Sep), `VanillaTheme`, `ClassicTheme`, `LunarTheme`. Extra promo badges chosen by flag/RNG in `field20`: `memeLogo` (rng `nextInt(1e9)==69`), `blog`, `trailer`, `wrapped`, `liveExperience`, `advent`, `discordCta`. Starts `PollingRateDetector` on open. |
| `MainMenuThemeManager` / `MainMenuTheme` / `MainMenuThemeId` | Persists selection to `main_menu_theme_manager.json` with keys `selected` / `automatic`; `MainMenuTheme` is an interface (background, splash, music hooks). |
| `LunarTheme` | Assets: `lunar:backgrounds/splash.png`, `lunar:backgrounds/panorama` (panorama = 6-face resource dir convention). `ClassicTheme` uses `backgrounds/classic/*`. |
| `MainMenuBackground` | Renders theme background/panorama with animated transition (static `field1..4` state, current `ResourceLocationBridge field5`). |
| `AnimatedLogoWidget` | 8-piece animated logo: `static final ResourceLocationBridge[] field19 = new ResourceLocationBridge[8]`, per-piece `Data[] field20`, `float[] field21`; constants `field16=8`, `field17=0.15F`; resources `lunar:animatedlogo/128/logo_128_no_stars.png`, `logo-anniversary-hat.png`, `logo_128_star_<i>.png`. Also reused in the HUD editor (64×58.5 at top-centre). |
| `MainMenuButton` | Theme-aware button wrapper (`DualMarkerScreenLegacy`); used to open `FeatureSettingsScreen` / `HudEditorScreen` from the title screen too. |
| `SeasonalThemeHandler`, `ThemeCondition`, `*Theme` | Date/condition-gated themes. |

**Flow:** launch → `MainMenuHomeScreen` (theme panorama + animated 8-part logo + splash + main buttons + promo chips) → buttons open vanilla screens or Lunar screens via `MainMenuButton(screen)`. `DemoMenu` reads in the archive: the main menu is *brand-first*: large animated logo top-centre, stacked buttons, promo chips in corners.

### 1.2 Mod menu (the "settings" UI) — default key **Right Shift**

`ControlsSettings` (`client/config/ControlsSettings.java`, lines 37–41): `OptionFactory.method17("modMenu").method2(KeyCode.KEY_RSHIFT)` → **run `new HudEditorScreen()`** (line 204; the mod-menu screen is *the HUD editor*). Hold-key guard `CCCHIHCOIHIHRICIRCRIICHHHRHIIH(true)` (hold-to-show style).

| Class (`client/ui/menu/`) | Key facts |
|---|---|
| `FeatureSettingsScreen extends LcuiScreen` | Hosts one `ModMenuWidget`; also draws in-game HUD behind when opened from the world (`EventRenderHudLegacy`). Language path `.settings`. `HoverAnimation(5000L)` background shimmer. **Layout: panel 492 × 303 logical px, centred** (`init()` line 38–40). |
| `ModMenuWidget extends GuiWidget implements EditState` | The whole menu. **Header height 32**, divider at y+32.5, radius 4/3.25/5, colours `1612586526` outline, `1075715614` fill gradient, `905969664` header wash. **Tabs** (`EditableLabelWidget` list `field16`, centred, 8 px gaps, 16 px tall): `mods`, `settings`, `waypoints`, plus `staff` only when staff mod enabled. **Close button** `ProgressBarWidget` 16×16 at `(w−24, +8)` with `icons/exit-17x17.png`. **Left sidebar** width **105**: profile list rows 16 px tall starting y+43 (each row: 14 px tall, active row highlighted, glyph-spaced label, pencil icon `icons/pencil-64.png` at x+95 → opens `ProfileEditorScreen`; click switches `ModProfileManager` active profile; cap **8 profiles**); footer buttons: `editHudLayout` (88×11 at x+8, y+h−15.5, font `FontRegistry.method7()` = small caps face) → opens `HudEditorScreen`; `saveNewProfile` (94×12 at x+5, y+h−46; disabled at ≥7 profiles, clicking creates `profile_<rand>`); `importProfile` (94×12 at y+h−60, only if external profile importer available, routes to `/profile_import`). Left column background panels: y+42 h−70 list, y+h−66 h 38 footer, rounded 8. **Content area** placed at `(x+110, y+42.5, w−115, h−48)` — i.e. right ~77% of the panel. Screenshot-level summary: *dark translucent glassy panel, top tab strip, slim left rail for profiles, large right content pane.* |
| `ModSearchWidget extends WidgetPanel` (default `mods` tab) | Top row: category chips `ChildLabelWidget`: **`all`**, then framework `Calculator2Handler` categories **`new`, `hud`, `server`, `mechanic`, `dev`** (dev hidden unless build allows), ("none" is internal). Search field with magnifier icon `icons/assets/magnifying-glass-12x12.png` and placeholder `searchPlaceholder`. `SortModeWidget` cycles sort modes: `GeneralSettings.Type4` = **`LAST_MODIFIED` ("lastModified"), `ALPHABETICAL` ("alphabetical"), `CUSTOM` ("custom")** (last-modified puts favourites first `.thenComparing(lastModified)`); icons `lunar:icons/sort_icons/*.png`. `LayoutToggleWidget` toggles **large vs compact** menu: `icons/large-menu-24x24.png` / `icons/compact-menu-24x24.png`. A favourites filter toggle (star) exists (general option `method68()`); tooltip = `Description`. Per-mod cards are `EditorToolbarWidget` (or `ModConflictAlertWidget` when conflicts shown). Reordering fixes indexes so "custom" order stays contiguous. |
| `ModListWidget extends WidgetPanel` (the `settings` tab) | Top: `TypeLabelWidget` tabs from `Calculator2Type` enum: **`general`, `performance`, `controls`** (`OptionCategory.GENERAL/PERFORMANCE/CONTROLS`, icons `lunar:ui/setting/general-52x52.png` etc.); a search field (100×14) at right; a vertical 4 px scrollbar `DropdownWidget`; options rendered as widgets from the `SettingsContainer` for the active category, filtered by fuzzy/prefix search (lowercase contains, multi-word prefix match). **2-column flow for compact options**: option `method3()` true → half width, up to 2 per row; full-width otherwise; indent 15 px for non-label options; `LabelOption` spans full width. |
| `FeatureSettingsWidget extends WidgetPanel<OptionWidget<?>> implements ScreenLifecycle` | One mod's detail pane: header with mod icon + name + `originalAuthors` + `description`, `ToggleButtonWidget` toggles (enabled, favourites, …), keybind toggle (`Field25 FeatureToggleKeybind`, icons `icons/keybind-24x24.png`, tooltips `toggleKeybind`, `toggleKeybindTooltip`, `toggleKeybindTooltipClear`, `toggleKeybindClash`), reset-to-defaults (`icons/reset-settings-24x24.png`, tooltip `resetToDefaults`), reset position (`icons/reset-position-24x24.png`, tooltip `resetPosition`), settings search (`searchPlaceholder`), grouped option rows. |
| Supporting widgets | `EditableLabelWidget` (tab/chip: text + 16 px padding, 16 high, animated text colour `AnimatedValue(540752699, 553648127)`, active state, text vertical offset for shadow), `ChildLabelWidget` (adds category), `TypeLabelWidget`, `SortModeWidget`, `LayoutToggleWidget`, `IconTextButton`, `ModConflictAlertWidget`, `FeatureSettingsScreen`, `ProfileEditorScreen`, `SearchResultsWidget` (staff tab). |
| Settings model | `client/config/{ControlsSettings,GeneralSettings,PerformanceSettings,ModsSettings,InternalSettings,GlobalOptionsSettings,SettingsContainer,SettingsManager}.java` + `config/option/*` (`ClientOption`, `SettingsTree*`, `ModifierKeybindOption`, `ToggleOption`, `ColorOption`, `SimpleKeybindOption`, `KeyCombo`, `OptionFactory`). `ModProfile`/`ModProfileManager` (`client/config/profile/`), importers for Badlion/Feather profiles. |

**Controls defaults (`ControlsSettings`, `controls.json`)** — this is the usage grammar worth matching:

| Action | Option id | Default |
|---|---|---|
| Open mod menu / HUD editor | `modMenu` | **Right Shift** |
| Waypoints manager | `waypointsKeybind` | **M** |
| Emote wheel | `emoteWheelKeybind` | **B** |
| Spray wheel | `sprayWheelKeybind` | **Y** |
| Spray snap | `spraySnapKeybind` | unbound |
| Spray always snap | `sprayAlwaysSnap` | `true` |
| Drop stack | `dropStack` | Left Ctrl (modifier) |
| Friend menu | `friendMenuKey` | Tab (combo) |
| Emote quick slots 1–8 | `emote1Keybind`…`emote8Keybind` | unbound modifier keybinds |
| Spray quick slots 1–8 | `spray1Keybind`…`spray8Keybind` | unbound modifier keybinds |
| Remove spray | `removeSprayKeybind` | unbound |
| Emote/spray wheel guards | Open only when: no Lunar screen open, player entity exists, renderer `READY`, **F3 not held**. Wheel closes on pressing its own keybind again (mouse button 0). | |

Emote/spray quick-slot actions show error notifications when empty: `"No emote selected in slot N"` / `"No spray selected in slot N"`, `"Sprays are disabled, you must enable sprays first"`.

### 1.3 HUD editor (drag / snap / scale / toggle)

| Class (`client/ui/hud/`) | Key facts |
|---|---|
| `HudEditorScreen extends LcuiScreen implements HudEditorWidget` | Shortcut list `field20` built from `EditorShortcut.method1(key, action, id)` / `method2(mod, key, action, id)` and merged with overlay's own list (`field21.method1()`): **`Mouse1 hold — addModsToRegion`**, **`Mouse1 hold — selectDragMods`**, **`Mouse2 click — resetToClosest`**, **`CTRL + Mouse1 — toggleModSelection`**, **`CTRL+Z — undoMovements`**, **`CTRL+Y — redoMovements`**; overlay adds **`X` delete selected**, **ctrl-arrow?** (overlay adds `CTRL+X` etc.), plus **arrow keys = move with precision** (`Up/Left/Down/Right`, `moveWithPrecision`). Overlay help panel drawn when shortcuts tooltip shown: 240 wide, positioned at `(0, screenH − 185)`, header `shortcutsMovement`, keycaps (12 px rows) + `| <label>`, `+` between combo keys, aqua action label. |
| | Centre cluster when the HUD editor opens (all 28×28 unless noted): `AnimatedLogoWidget` 64×58.5 at centre−32, centre−80; **`mods`** pill 100×28 at centre−50, centre−14 (returns to `FeatureSettingsScreen`); **cosmetics button** 28×28 at centre+54 (icon `icons/assets/cosmetic-28x28.png`, label `btnCosmetics`) → `/locker` with `LockerSectionLegacy.COSMETICS`; **emotes button** 28×28 at centre−82 (icon `icons/assets/emote-28x28.png`, label `btnEmotes`) → `/locker` with `EMOTES`. A **bug-report eyeball** `ProgressBarWidget` 24×24 at (32, h−28) with `icons/eye-24.png`, label `reportABug`, opens `https://support.lunarclient.com` (disabled unless allowed). Labels use `AnimatedValue` colour transitions on hover; favourite-star corner badge via `LcuiScreen.method70–73` (`icons/stars/star-64x64.png`, `reset-16x16.png`); `getLanguagePath() = gui.movement`. |
| `HudEditorOverlay` | 1296 lines of editor logic. State: `HudElementRegistry field5`, `HudEditorState field6`, hovered `field19`, dragged `field20`, `List<MovableHudElement> selected`, `Map<MovableHudElement, Data2> drag offsets vec`, **`Data` snapshots for undo (`field15/field17`) and redo (`field16`)** with timestamp step ids; `ColorAnimation(500L)` highlight; `HudElementAnimation(1000L)` open/close; `field1=8.0F, field2=5.0F, field3=2.0F` (hit padding / snap thresholds). |
| | **Interaction loop (legible in `method3`/`method4`/`method5`):** hover determines `field19`; per-element draw shows two **8×8 glyph handles** top-right (`icons/mainmenu/cog-20x20.png` settings, `icons/exit-17x17-small.png` remove/toggle) placed at computed handle coords, darken on hover, white when active. **Left-click on handle** → open that element's settings or toggle. **Left/right click down on element** → if not already selected: unless `Ctrl` held, clear selection; add element; store per-element drag offset; then dragging moves *all selected* elements together. **Right-click** (or on release with no drag = "click") → **`resetToClosest`**: snap to nearest `HudAnchor` computed by `HudAnchor.getMousePosition(...)`; second handle (`method27`) = scale handle: drag updates scale via `setScale(...)`, rounded to 0.01 and clamped by element min/max. **Ctrl+Left** toggles a single element in/out of selection. **RMB click on the element** also resets to closest anchor. **Keys** (`method5`): Ctrl+Z pops last undo group (grouped by timestamp `stepId`) restoring id/scale/x/y/enabled; Ctrl+Y redo; Ctrl+X hides all selected (`setEnabled(false)`) as one undo step; **LEFT/RIGHT/UP/DOWN** nudge selected elements by step (shift = fine step, `moveWithPrecision`); `float scale-step` constants; selected elements tracked in `selected`. Released drag with no movement on an already-selected item starts click logic. **Delete/drag-drop:** dropping onto another element's region can hide/merge (handled by `HudEditor` type + `Data3`). Any key handled sets `state` via `HudEditorStateMachine` + `HudElementRegistryImpl`. |
| `HudEditor`, `HudEditorWidget`, `HudEditorState`, `HudEditorStateMachine`, `HudElementRegistry(Impl)`, `MovableHudElement(Impl)`, `HudEditorState` | Plumbing: registry of movable elements (`id()`, `method2/3` x/y, `method6/7` min/max scale, `method8()` enabled?, `getScale()/setScale()`, `method12/13()` centre offsets), state machine events (grab handle / release / key), animation `HudElementAnimation`. |
| Human read | Full-screen live HUD overlay; everything is draggable directly in place; blue/white hover highlight; **two 8px handles per hovered element** (gear + X); left-drag moves selection; **right-click snaps to nearest screen anchor**; **two-finger scale via drag handle**; `Ctrl` multi-select; `Ctrl+Z/Y` history; arrow keys nudge; bottom-left **shortcut cheat sheet**; centre **pill "mods"** back; flanking **cosmetics / emotes** shortcut icons; bottom-left **bug report** icon. |

### 1.4 Notifications / toasts

`client/ui/notification/` + `client/gui/notification/`:

| Class | Key facts |
|---|---|
| `NotificationManager extends ItemSetHandler<Notification>` | Queue `ConcurrentLinkedQueue<Notification> field3`; plays `lunar:sound/friend_message.ogg` on push; language path `popups`; exposes notification settings/options. |
| `Notification` | Constants: `field1 = 200.0F` (max width), `field2 = 125.0F` (min?/height cap), `field3 = 20.0F`, default **duration `2500L` ms**; `NotificationAnchor field5 = TOP_RIGHT`; `ColorAnimation field6` slide/fade; `long field7` timestamp; `ResourceLocationBridge field8` icon; `NotificationType field9` (INFO/ERROR/…); `boolean field10`; `title`, `List<String> message lines`, `String iconKey`; `float width/height`; colours text `-1`, bg `-1358954496` (0xB0000000 dark), accent `1076176165` (0x40240305-ish border), `553648127` (0x21000000?). Serialised fields: `type, anchor, durationMs, title, message, icon`. |
| `NotificationAnchor` | 4 corners: `topLeft`, `bottomLeft`, `topRight` (default), `bottomRight`; each with horizontal+vertical anchor functions (stacking per corner). |
| `FormattedNotification`, `FriendNotification`, `FriendNotificationLong`, `HostedWorldNotification`, `ProgressNotification` (screenshot feature) | Specialised toasts: friend messages (uuid, message, chat shortcut, `friendsHint`), hosted world (`hostedWorldHint`), long multi-line variants, progress toast. |
| `DesktopNotifier` | OS-level notifications: Linux `notify-send --app-name=Lunar Client --urgency=critical|normal|low --icon lunar/logo/logo-64x64.png title message`; macOS `osascript`; Windows native `LunarNotification`; env vars `LUNAR_NOTIFICATION_TITLE/MESSAGE`. |

Read: **200 px wide card, 2.5 s default, corner-anchored stack, slide-in via colour animation, icon + bold title + wrapped message lines, dark translucent background, accent border; error variant used for all user-facing failures (empty emote slot, sprays disabled, failed spray).**

### 1.5 Account / profile / skin / cosmetics screens

| Class | Key facts |
|---|---|
| `ProfileEditorScreen extends LcuiScreen` | Profile editor opened from the mod-menu sidebar pencil. Fields: `profileName`, `icon` selector, `lblServer` (server filter), `shortDescriptionChars`; buttons `save`, `reset`, `delete`, `updateDefaults`; confirm texts `.resetProfile`, `.deleteConfirm`, `.updateDefaults`, `.backConfirm`; back button `icons/cosmetics/back-40x40.png`; profile icons under `lunar:icons/profiles/<name>.png`, chosen from an enum of glyphs: `CLOCK, APPLE, HYPIXEL, SWORDS, MOUSE, …`; `TitledWidget` header; layout width constant `152.0F`; `ModProfile` persisted in `ModProfileManager` (max 8). |
| `CosmeticsScreen extends LcuiScreen` (abstract) | Holds a `CosmeticsBrowserWidget field19` + return screen. Not the only cosmetics UI: it is the legacy Java browser. |
| `CosmeticsBrowserWidget extends GuiWidget implements EditState` (abstract) | Browser chrome: return button `btnReturn` (`icons/cosmetics/back-40x40.png`), add-skin button `btnAddSkin` (`icons/add-64x64.png`), search field `searchPlaceholder`, `DropdownWidget` filter, two `ProgressBarWidget` (scroll/loading), entries list `entries` + filtered `field20`. |
| **In-game Locker (modern, web-driven)** | Actual wardrobe/emotes/sprays UI is a web "Rewind" overlay rendered through the driver: route **`/locker`** (`DriverRouteRegistryLegacy.field13`, `field14=/emote_wheel`, `field15=/spray_wheel`), context `LockerContextLegacy(LockerSectionLegacy.{COSMETICS,EMOTES,SPRAYS,…}, subType, hideSidebar)`. Java↔JS bridge `client/driver/core/gui/mixin/{CosmeticsBridge,EmotesBridge,SpraysBridge}.java` with `@CallbackJS` methods. `LockerSettingsOverlay` JS: **900×600 px responsive modal, option scopes whitelist `interfaceOptions, cosmeticOptions, emoteOptions, sprayOptions`** (`locker-settings.js`). |
| `CosmeticsBridge` callbacks/fields | JS API keys: `getCosmeticData`, `requestData`, `sync`, `updateContext`, `options`, `cosmetic`, `cosmeticHeight`, `owned`, `active`, `preview`, `seen`, `markAsSeen`, `markAllAsSeen`, `toggleCosmetic`, `unequipAll`, `showCosmeticLocker`, `previewCosmetics`, `setCosmeticFavorite`, `updateCosmeticOption`; messages: `"<x> was unequipped as it is incompatible with <y>"`, `purchase_lunar_plus`, popups. Cosmetic options: `showClothCloaksForOthers`, `flipArm`, `showHatAboveHelmet`, `showOverChestplate`, `showOverLeggings`, `showOverBoots`, `showCosmetic`-ish booleans. Payload item shape: `{id, name, type, metadata, seen, active, owned, options, cosmetics, preview}`. |
| `SpraysBridge` callbacks | `selectSpray`, `unequipAll`, `remove`, `showSprayLocker`, `add`; toasts `Removed Spray` / `Added Spray` + `"has been removed from slot N"`; error `"Sprays are disabled, you must enable sprays first"`, `"Failed to create spray"`. |
| `EmotesBridge` callbacks | `@CallbackJS("emote")` (slot index → `EmoteManager.method20(slot)` → play), `selectEmote(Integer slot)` (called by the wheel on unmount with the hovered slot; `-1` = none; **500 ms cooldown** `field1`), `showEmoteLocker()`, `unequipAll()`, `remove(slot)`, `add(emoteId, slot, jamId)`; toasts `Removed Emote` / `Added Emote` + `" has been added to slot N"`; closing wheel on its own keybind. |
| Cosmetic preview (store) | JS `cosmetic-preview-modal.js`: modal listing preview entries, each with a 3D player model (`skin SELF`, `display DEFAULT`, `zoom 0.8`, draggable/zoom/rotate, `showCompanions`), name, price value + currency + fraction digits, primary button = **Preview** / **Join World** / disabled **Previewing**; empty state `noPreviews`. `cosmetic-preview-escape-menu.js`: escape-layer menu with `returnToGame` (primary), `checkout` (success, if instant checkout available), `previewCosmetics` (secondary), `backToStore` (secondary), `exitPreview` (error). |

### 1.6 Emote wheel & spray wheel (in-game overlays)

In-game these are **web components** rendered by the Rewind overlay (`/emote_wheel`, `/spray_wheel`; routes flagged `isRewind=true`, pause=false, allowMovementKeys=false). Keybinds B / Y (above). The JS components (`emote-wheel-component.js` 17.2 KB, `spray-wheel-component.js` 12.9 KB, shared `wheel.js` 10.5 KB, `window-base.js` 14 KB) give exact geometry and behaviour:

**Emote wheel (`emote-wheel-component.js`)**
- Full-screen overlay, **fade-in `0.15s ease-in`**, radial dark gradient `radial-gradient(62.22% 62.22% at 50% 100%, rgba(0,0,0,0.63), transparent)`. Vertical stack, **gap 50px**.
- **Wheel: 480×480 SVG** (`X`, `J` containers 480×480), 8 segments per page (**`S = 8`**). Each segment: transparent `segment-bg` path, hover overlay `segment-hover` (opacity 0 → 1, **`transition: opacity 0.2s`**, `data-selected=true` for the highlighted slice), a circular gradient border, number `i+1` in SVG text. Segment hover background `rgba` gradient + highlighted arc path.
- Per-page items: label at radius ~**30/150°→ base** (`d(s, 30, −60)`), image at radius **75** (`d(s, 75, 0)`) , music note at radius **125** (`d(s, 125, −28)` if the emote has a jam). Image 90×90 box (`e1` 90×90 img; `n1` min-height 70 column, gap 8; `s1` music row). Icon/label opacity `.5` → `1` on hover/selected, with `-webkit-filter` transition. Missing slot = empty transparent segment.
- **Selected detail panel** (`C1`): emote `name` 32px weight 700 colour `--colors-neutrals-space-12`, music title 16px weight 700 colour `space-11` + music image (fallback `steve.png`).
- **Footer controls** (`d1`): round buttons **settings gear** (17×16) → `setActiveOverlay(LOCKER_SETTINGS)`; **Equip Emotes** button (blue pill) → `emote.showEmoteLocker()`; **Mute Jams / Unmute Jams** toggle (persists `setting.update(GENERAL, "playJams", !muted)`), tooltip placement top. Play click sound via `playClickSound()`.
- **Paging** (`x1`): `activePage`, `totalPages = ceil(emotes.length / 8)`; **mouse wheel** on the container scrolls pages (passive listener, throttled via `V(...)`, clamped 0..totalPages−1); arrows `LeftArrow`/`RightArrow` at sides (disabled at ends); centred **"Page N"** label 16px 700, min/max width 65px; arrows are buttons with hover `background 0.2s`.
- **State/flow:** input `{emotes: [{id, name, resource, …}], equippedEmotes: [{slotId, emoteId, jamId}], jams: [{id, name, image}], onSettingsClick, onEquipClick, onMuteClick, muted}`. The wheel displays **equipped slots** (slotId 0..max), each slot renders a 3D emote preview player (`EMOTE_WHEEL_<id>`, astronaut dark skin, front display, `IN_COSMETIC_PLAYER_MODEL`). Hover selects (`onSelectEmote` → local ref `a.current = index`); **on unmount it calls `emote.selectEmote(a.current)`** → Java plays that slot and closes screen. Clicking a slice also calls `emote.emote(slot)`.

**Spray wheel (`spray-wheel-component.js`)** — same 480 wheel, 8 per page, fade 0.15s, same paging, same footer minus mute: gear + **Equip Sprays** (`spray.showSprayLocker`). Item shape `{id, name, texture, …}`; item image **78×73** in a circle `rgba(19,20,26,0.20)`; hover applies `brightness(80%)` + `drop-shadow(0 0 8px rgba(255,255,255,0.35))`; selection by hover (`onSelectSpray/onDeselectSpray`); **click selects** → `onMouseDown()` (places spray; `spray.selectSpray(slot)` likely on unmount); `marker-wheel-view.js` reuses `wheel.js` with 32px images for the waypoint/marker wheel (`/marker_wheel`).

### 1.7 Waypoints & other screens/routes

- `client/framework/feature/waypoints/`: `Waypoint` (JSON fields: `name, icon, server, world, location, dimension, dimensionKey, visible, renderConfig, sortIndex, groupId, addedAt, isHandledByServer, isDeathWaypoint, skyBlockLocation, skyBlockLocationName, isSkyBlockWaypoint, forced, customDimensionKey, groupIndex`; builder + distance), `Waypoints/Waypoints2`, `WaypointStringPool`, `BadlionWaypointImporter`, `JourneyMapWaypointImporter`, plus `client/driver/waypoint/*` (`ConfigureWaypointProps`, `WaypointJsApi`, `WaypointGroupBridge`, import API). Keybind **M** opens route `/configure_waypoint` (`field17`).
- Launcher-side JS (`add-waypoint-view.js`, `configure-waypoint-modal.js` 27 KB, `sort-popover.js`, `icon-popover.js`): supports creating/editing a waypoint (name, group, server, world, position prefilled from player), **group management** (`onCreateGroup`, `handleDeleteGroup`), delete, server-scoped groups sorted alphabetically, icon picker, colour picker.
- `DriverRouteRegistryLegacy` route list (usage grammar): `/` (home), `/home_wrapped`, `/server_discovery`, `/multiplayer_wrapped`, `/hud`, `/language`, `/rewind`, `/rewind_effects`, `/rewinds_list`, **`/locker`**, **`/emote_wheel`**, **`/spray_wheel`**, `/spirit_leap`, `/navigator`, **`/configure_waypoint`**, `/screenshot_upload`, `/profile_viewer`, `/profile_import`, `/marker_wheel`, `/store_preview_escape_menu`, `/shader_cloak_editor`.
- Misc screens: `gui/ConfirmDialog`, `ConfirmScreen`, `PlayerConfirmDialog`, `BugReportScreen`, `HostWorldScreen`, `LoadingScreen`; `prompt/{OpenUrlPrompt, RunCommandPrompt, MaliciousUrlPrompt, MaliciousServerPrompt}` (inline prompts with a primary action) ; `client/ui/alert/DismissedAlertStore` (persisted dismiss state for home-screen alerts).

---

## 2. Emote system data

### 2.1 `emotes.json` (44,375 B) — top-level keys `props`, `actions`, `meshes`, `emotes`

| Key | Type | Count | Content |
|---|---|---|---|
| `props` | array of resource paths | **54** | `lunar:emotes/models/props/<name>.bobj` (individual props, also cached as `props.bobj` bundles). |
| `actions` | array of resource paths | **188** | `lunar:emotes/models/actions/<name>.bobj`; entries = `base.bobj` + 187 action files (`get_funky_ik`, `shimmer_ik`, `star_power` are alternates without matching emote names). |
| `meshes` | object name→mesh def | **54** | Fields per mesh: `visible` (bool, all), `normals` (bool, all), `texture` (all 54 → `lunar:emotes/textures/<name>.webp`), optional `modern_texture` (1), `animated_texture` (1). Unreferenced by any emote: `coin_heads, coin_tails, rps_rock, rps_paper, rps_scissors` (5 — used by morph sub-animations). |
| `emotes` | array of emote defs | **184** | IDs 7–706 (unique), names unique (snake_case). |

**Emote entry fields** (frequency over 184):

| Field | Present | Notes |
|---|---|---|
| `id` | 184 | int, catalog key. **Only place ID↔name lives locally**; icons are `textures/assets/lunar/emotes/icons/<id>.webp` (172 present; 12 IDs have no icon, no extra icons). Ownership/equipped slots live server-side (not on disk). |
| `name` | 184 | **Exactly matches an action file** `emotes/models/actions/<name>.bobj` for all 184. Animation name inside the BOBJ is `emote_<name>` (e.g. `emote_cobra_kick`). |
| `duration` | 184 | ticks; range **11–1195** (×50 ms = 0.55–59.75 s). Used as loop modulo when looping. |
| `looping` | 184 | **89 true**, 95 false. |
| `author` | 184 | `McHorse` 181, `LostHer` 1, `Acacia` 2 (emote system derives from McHorse's Emoticons mod format). |
| `morph` | 40 | string morph name (legacy Blockbuster/mchorse morph): `disgusted, sneeze, crying, popcorn, pure_salt, avatar_air/earth/fire/water, bubbles, cold, fireworks, rainbow, sparkles, spit, around, brewing, candies, candy_puke, pandoras_box, cup_of_joe, ice_skating, iceberg, snowball_fight, cobra_kick, pwr, blow_kiss, charge_up, high_five, breathing, karate_chop, zen, wand, tip_hat, lucky_day, instruments_guitar/keys/saxophone/trombone, js`. |
| `meshes` | 39 | array `{name, show_at}`; `show_at` = tick offset at which the prop becomes active (0 for most, e.g. `ice_skating` has `christmas_ice_skates` at 38; `popcorn` at 1). Refers to keys of `meshes`. |
| `stopOnMove` | 24 | cancel emote when player moves. |
| `renderCloak` | 4 | `false` for `twerk, bench_press, possessed, wednesday` (hide cloak). |
| `particleEffect` | 1 | `make_it_rain`. |

**Mapping emote → animation → props:** `emotes[i].name` → action BOBJ `actions/<name>.bobj` whose `an` blocks are `emote_<name>`; `emotes[i].meshes[j].name` → `meshes[name].texture` + prop BOBJ `props/<name>.bobj`, spawned at `show_at` ticks. `Emote.getMetadata()` = `Emotes.get(name).getMetadata()` (int metadata id from the legacy Emotes registry, stored with the equipped slot `{slotId, emoteId, jamId, metadata}`). Songs ("jams", `StyngrSong`) are separate/online (`EmoteGift`, `recommendedJams`, `emoteGift`).

### 2.2 Local emote models & rendering needs

- **Counts:** `emotes/models` = **276 files** → `actions/` 188 `.bobj`, `props/` 54 `.bobj`, `entity/` 11 files (5 JSON + 6 `.bobj`), plus bundle files at `models/` root: `actions.bobj` **16.3 MB**, `actions-1..8.bobj`, `props.bobj` 832 KB, `props-2..13.bobj`, `props_simple.bobj`, `base` inside actions. Total `.bobj` 271, **54.7 MB**; textures 43 `.webp` (55.4 MB total incl. icons/models).
- **`.bobj`** (Blender BOBJ text, McHorse/Emoticons format), header comment `# Blender v2.79 (sub 0) BOBJ keyframes: '<blend>'`, then three record families:
  - `an <action name>` (e.g. `emote_cobra_kick`) — **192 unique names**: 187 `emote_*` + base anims (`consume, crouching, crouching_idle, dying, …` in `base.bobj`).
  - `ao <bone>` — animated bone/object target (`right_leg`, `right_arm`, …), `ag <location|rotation|scale> <axis 0|1|2>` — animation group, then `kf <tick> <value> BEZIER <handleL> <handleLval> <handleR> <handleRval>` keyframes (de Casteljau/Bezier segment). Ticks are 1/20 s.
  - Mesh side: `o <object>` / `o_arm <name>` (sub-model marker), `v`, `vw` (weighted?), `vt`, `vn`, `f` (faces), `arm_name`, `arm_bone`, `arm_action` (12/12/7 uses) — arm-attached sub-meshes for props.
  - Rendering needs: parse tokens, evaluate Bezier keyframes at `timerTicks` (loop `% duration`), pose the **6-part biped** from entity JSON, draw props at `show_at`, apply `meshes[].texture`, hide cloak if `renderCloak=false`, stop on movement if `stopOnMove`.
- **`models/entity/*.json`** (5 files, ~1.1–1.3 KB): player body definitions. Sample `default.json`: `{name:"Steve", primaryMesh:"body", scale:0.9375, scaleGui:0.9375, renderHeldItems:true, leftHands/rightHands:{low_left_arm.end:{rx,ry,z,y}}, head:"head", meshes:{body:{normals,smooth,texture:"minecraft:textures/entity/steve.png"}, armor_helmet/chest/leggings/feet:{visible:false,…}, popcorn:{visible:false, texture:"lunar:emotes/textures/popcorn.webp"}}}` — i.e. the entity model can carry **extra named meshes** used by morphs. Files: `default.json`, `default_simple.json`, `legacy.json`, `slim.json`, `slim_simple.json`.
- **Textures** (`emotes/textures/`, 43 webp): mostly small — 64×64 ×15, 32×32 ×7, 128×128 ×6, 30×30 ×2, 16×16 ×2, 32×64, 70×22, 256×256, 40×320, 128×64; one animated texture with `.mcmeta` (`mm_lava_chicken.webp.mcmeta`, 62 B). `Emote.java` icons resolve `lunar:emotes/icons/<id>.webp`.
- **Morph/runner classes:** `cosmetics/emote/{Emote, EmoteImpl, EmoteManager, EmoteModel, EmoteAnimator, EmoteRenderLayer, MorphRenderer, MorphTimeline, MorphTracker, MorphTransform, BOBJModel, BOBJMesh, LegacyBOBJMesh, MeshBatch, GeckoComputePipeline, MolangResourceModel, ConditionalOutfitTree, *EquipCondition, PhysicsPoint, DistanceConstraint}` and `cosmetics/gecko/EmoteDefinition` (new GeckoLib-backed emote definition: `CosmeticMetadata, EmoteModel, MolangRuntime, AnimationTaskEntry…`). `EmoteAnimator`: `timer % duration` when looping; evaluates morph timeline active windows `start ≤ t < start+length`.
- **In-game collection/wardrobe:** emotes are owned/licensed via account (`EmoteGift`: `id, grantedAt, expiresAt, List<Integer> emoteIds, EmoteGiftInfo`); `EmoteManager` error strings: `"You do not own that emote."`, `"Invalid emote soundtrack."`, `"Unknown error."`, options `emotesDisabled`, `disableStreamerMode`, localised `gui.emotes` (`loops`, `duration`, `expiresIn`, `gifter`, `recommendedJams`). 8 equip slots (`equippedEmotes[{slotId,emoteId,jamId}]`).

---

## 3. Cosmetics data / model formats

### 3.1 `cosmetics.json` (5,866 entries, array; snapshot 2026-12-17)

**Entry schema (100% present):**

| Field | Type | Notes |
|---|---|---|
| `id` | int | unique catalog id (e.g. 10022 latest, down to 1) |
| `name` | string | display name ("Viper Timberline", "Judelow Ears") |
| `resource` | string | `lunar:cosmetics/...` — always under that prefix; extension `.webp` (non-GeckoLib texture/cloak/bandanna/bodywear/mask) or `.gek.json` (GeckoLib wrapper) |
| `category` | enum | 20 values (table below) |
| `indexType` | string | `NONE` (4429), else model/texture-variant key e.g. `bandanna`(413), `mask`(224), `""`(55), `bowtie`(49), `tie`(46), `facebandanna`(43), `lunar_bucket_hat_v2`(31), `halloween_mask`(31), `buckethat`(29), `skateboard`(23), `buckle_backpack`(14), `halo`(14)… ties entry to `cosmetics/indexes/{hats,bodywear}.json` tuning |
| `morph` | string/null | 10 entries have non-empty morph (`ice_wings_2026_snowflakes`, `jetpack_fire`, `snow_trail`, `snow_sparkle_aura`, `frosty_wings_sparkle`, `easter_petals`, `heart_aura`, `sparkleaura`); 2,882 `""`, 2,974 `null` |
| `morphDuration` | int/null | `60` ticks for those 10 (`indexes/cosmetic_morphs.json` = map id→`{morph, cycleTimeTicks}`) |
| `geckolibCosmetic` | bool | **1,518 true / 4,348 false** |
| `special` | bool | 304 true (special-case render/behaviour) |
| `animated` | bool | 3,712 true / 2,154 false (strip-animated textures `.mcmeta` or animated bones) |
| `hideOnProfileExternal` | bool | 20 true |
| `colors` | string[] | e.g. `["GREEN","WHITE"]` (161 empty), 16-ish palette names: WHITE, BLACK, BLUE, RED, GREEN, PURPLE, PINK, GREY, YELLOW, GOLD, ORANGE, BROWN, CYAN, etc. |
| `tags` | string[] | `ANIMALS` 601, `AESTHETIC` 444, `HOLIDAY` 236, `SIMPLE` 215, `SCARY` 167, `LOGO` 114, `JAPANESE` 96, `GOOFY`, `FOOD`, `MINECRAFT`, `MYTHICAL`, `LANDSCAPE`, `8_BIT`… |
| `releasedAt` | ISO date | sort key for "newest" |
| `compatibilityPreset` | string/null | 198 entries use presets (see 3.3) |
| `scalable` | bool | 43 true (user-adjustable height/scale; `cosmeticHeight` in bridge) |
| `slots` | string[] | equip slots (see 3.3); e.g. `["head"]`, `["cloak"]`, `["head","face","chest","body_upper","body_lower","feet"]`, `["wings"]`, `["aura"]`, `["held_shovel_stone"]` |
| `item_material` | string | only 5 (held item skins): `STONE/GOLD/WOOD/NETHERITE/DIAMOND` |

**Category matrix (catalog count / GeckoLib / non-GL / morphs / resource ext):**

| category | n | GeckoLib | non-GL | morph | resource |
|---|---|---|---|---|---|
| `cloak` | 2760 | 0 | 2760 | 0 | `.webp` (`cosmetics/cloaks/<file>.webp`) + optional `.mcmeta` |
| `hat` | 523 | 177 | 346 | 0 | GL `.gek.json` (`models/gek/hats/…`) or non-GL `.webp` (`models/hats/…/textures/…`) |
| `suits` | 191 | 191 | 0 | 0 | `.gek.json` (`models/gek/suits/…`) |
| `dragon_wings` | 430 | 221 | 209 | 3 | GL `.gek.json` (`models/gek/wings/…`) or non-GL `.webp` (`cosmetics/wings/…`) |
| `belts` | 54 | 19 | 35 | 0 | mixed |
| `pet` | 486 | 486 | 0 | 0 | `.gek.json` (`models/gek/pets/…`) |
| `auras` | 78 | 78 | 0 | 5 | `.gek.json` (`models/gek/auras/…`) |
| `neckwear` | 72 | 18 | 54 | 0 | mixed (`models/gek/suits/...`) |
| `shoes` | 105 | 105 | 0 | 0 | `.gek.json` |
| `companion` | 70 | 70 | 0 | 0 | `.gek.json` (`models/gek/companions/…`) |
| `wristwear` | 32 | 32 | 0 | 0 | `.gek.json` |
| `shields` | 44 | 44 | 0 | 0 | `.gek.json` (+ optional `.display.json`) |
| `bandanna` | 456 | 0 | 456 | 0 | `.webp` (`models/hats/facebandanna/textures/…`) |
| `backpack` | 170 | 64 | 106 | 2 | mixed (`.gek.json` or `.webp`) |
| `glasses` | 39 | 7 | 32 | 0 | mixed |
| `shovel` 3, `sword` 2, `gadget` 1 | 6 | 6 | 0 | 0 | `.gek.json` (`models/gek/items/…`) + `item_material` |
| `mask` | 255 | 0 | 255 | 0 | `.webp` |
| `bodywear` | 95 | 0 | 95 | 0 | `.webp` (`models/bodywear/<indexType>/textures/…`), tuned by `indexes/bodywear.json` |

**Slots observed in catalog:** `cloak` 2760, `head` 825, `pet` 486, `wings` 430, `face` 270, `back` 170, `feet` 105, `head+face+chest+body_upper+body_lower+feet` 99, `chest` 95, `aura` 78, `neck` 72, `companion` 70, `head+eyes+face` 69, `waist` 54, `body_upper+body_lower` 44, `shield` 44, `body_upper` 38, `head+face` 38, `eyes` 35, `wrist` 32, `halo` 19, `head+eyes` 16, `body_lower` 9, `body_upper+body_lower+feet` 2, `held_shovel_*` 4, `held_sword_*` 3, `gadget` 1.

### 3.2 Local cache layout & path mapping (`jit` vs `textures`)

- **Runtime catalogue**: `textures/assets/lunar/cosmetics.json` (array). **Indexes**: `textures/assets/lunar/cosmetics/indexes/{hats.json, bodywear.json, cosmetic_morphs.json, shader_textures.json}`; `textures/assets/lunar/cosmetics/compat.json` (slots/presets); `constants.molang` + `functions.molang` (Molang prelude: `c.pi`, `c.delta`, `c.current_tick = floor(q.life_time*20)`, `c.in_special_env`, etc.); `cosmetics/index` CSV index (below); `cosmetics/cow.webp(+mcmeta)` sample.
- **CSV `cosmetics/index`** (4,911 lines): `id,?,?,name,?,geckolibFlag,category,indexType,resource,animated,tags(pipe),colors(pipe)` — e.g. `9003,,,BSOD Shades,,true,glasses,NONE,cosmetics/models/gek/hats/bsod_shades/bsod_shades.gek.json,true,8_BIT,BLUE|BLACK`. Resource is relative to `lunar-jit` namespace.
- **Downloads live in two namespaces:**
  - `textures` (`assets/lunar/…`): catalogue, JSON indexes, emote files, icons/badges/misc/particles/shaders; legacy `textures/assets/lunar/cosmetics/` is metadata only.
  - **`lunar-jit`** (`%USERPROFILE%\.lunarclient\jit\assets\lunar-jit\…`): fetched cosmetic **art**. `resource = "lunar:cosmetics/..."` → file **`jit/assets/lunar-jit/cosmetics/...`**. E.g. `lunar:cosmetics/cloaks/viper_timberline.webp` → `jit/.../cosmetics/cloaks/viper_timberline.webp`; `lunar:cosmetics/models/gek/hats/round_glasses/round_glasses.gek.json` → same relative path under `jit/.../`.
- **GeckoLib bundle** = one folder: `<name>.gek.json` (wrapper, 83 local) + `<name>.geo.json` (83) + `<name>.anim.json` (82) + `<name>.webp` (266 textures across all) + optional `.webp.mcmeta` (7 in gek), `.display.json` (item transforms), `devil_tail_*.gek.json` variant textures, `*.block.display.json`/`held.display.json`.
- **Non-GeckoLib** = flat `.webp` (sometimes strip-animated + `.mcmeta`), in `cosmetics/cloaks/` (192 files incl. mcmeta), `cosmetics/wings/` (17), `models/hats/…` (94 files incl. facebandanna/mask/etc.), `models/bodywear/…` (25 files incl. 13 `.obj` models + per-indexType textures).
- **Local cache coverage (this machine, 2026-12-17):** catalog 5,866 vs **267 resources cached** (107 cloaks, 26 bandanna, 32 pets, 23 wings, 21 hats, 15 auras, 8 neckwear, 6 shoes, 5 companions, 5 backpacks, 4 suits/wristwear/glasses, 2 belts/masks/bodywear, 1 shields, 0 held items). GeckoLib: **82 of 1,518** `.gek.json` bundles cached; non-GL: 185 of 4,348. On-demand download confirmed: `jit` has only `assets/` (plus launcher-side indexes elsewhere). `textures/assets/lunar/cosmetics/index` is stale vs `cosmetics.json` (4,911 vs 5,866).
- **`indexes/hats.json` / `bodywear.json`** — map `indexType` → tuning: `compat` (e.g. `"headwear_full"`), `heightOffsetRange: [min,max]` (in blocks), `skinLayerFit: {translateY, scale}`, `showWithArmor: bool`, `bodyPart: "HEAD"`. `hats.json` ~120 keys; `bodywear.json` ~90 keys. `shader_textures.json` lists shader-cloak textures (cloaks with `.fsh` GLSL fragment + texture, e.g. `testerplus_shader_rainbow`, `lunarplus_glow`, `staff_*`); 1 `.fsh` cached.
- **`indexes/cosmetic_morphs.json`** — id→`{morph, cycleTimeTicks}` for 10 pet/aura/wings entries.

### 3.3 Slot / compatibility model (`compat.json`)

- **Slots (24)** with descriptions: `head` (top/sides of head: hats, headbands, ears, horns, crowns), `halo`, `eyes` (glasses/goggles/visors), `face` (mouth/nose: masks, beards, face bandannas), `neck`, `chest` (ties/bowties), `body_upper`, `body_lower`, `waist`, `feet`, `wrist`, `back`, `cloak`, `wings`, `shield`, `aura`, `companion`, `pet` (**limit 2**, shoulder pets), `held_{sword|pickaxe|axe|shovel|hoe|hand}_{material}`, `gadget` (limit 2, one per hand).
- **default_slots** maps category→slots: `hat→head`, `bandanna→head`, `glasses→eyes`, `mask→face`, `neckwear→neck`, `bodywear→chest`, `suits→[body_upper, body_lower]`, `belts→waist`, `shoes→feet`, `wristwear→wrist`, `backpack→back`, `cloak→cloak`, `dragon_wings→wings`, `shields→shield`, `auras→aura`, `companion→companion`, `pet→pet`, `sword/pickaxe/axe/shovel/hoe/hand→held_*_{material}`, `gadget→gadget`.
- **Presets** (overrides for multi-slot pieces, 198 entries): `suits_full_coverage [head,face,chest,body_upper,body_lower,feet]` (99), `suits_top [body_upper]` (38), `suits_bottom [body_lower]` (9), `suits_boots [body_upper,body_lower,feet]` (2), `headwear_full [head,eyes,face]` (27), `headwear_head_face [head,face]` (7), `headwear_head_eyes [head,eyes]` (6), `headwear_eyes [eyes]` (5), `headwear_halo [halo]` (5), `headwear_face [face]` (2).
- **Compatibility semantics** (from `CosmeticsBridge` messages): equipping one cosmetic un-equips any active cosmetic whose slot set collides (unless same item); suits can cover multiple slots at once.

### 3.4 GeckoLib formats (Bedrock geometry 1.12.0 + Molang)

**`.gek.json` wrapper (83 local; the actual per-cosmetic manifest):**
```
{ "type": "pet", "attached_bone": "SHOULDER",           // SHOULDER 57, NONE 18, HEAD 3
  "model": "lunar:cosmetics/.../<n>.geo.json",
  "texture": "lunar:cosmetics/.../<n>.webp",
  "animation": "lunar:cosmetics/.../<n>.anim.json",
  "state_machine": { "name": "molang"|"single", "default_transition_ticks": "8",
     "controllers":[{ "name":"main_controller", "states":[{ "anim":"swimming",
        "plays_when":"q.is_swimming", "transition_easing":"easeInOutSine", "transition_ticks":"9" }, …]}] },
  "transformations": [ {"transformType":"translate","values":{"gui":{x,y,z}}} ],   // 13
  "show_during_emote": true, "animated_texture": true, "attributes": {...},
  "default_anim": "...", "states": {...}, "special_cosmetic_type": "...",
  "item_transformation": {...}, "render_first_person": true, "item_render_type": "...",
  "compat": "...", "hide_left_leg"/"hide_right_leg": true, "cosmetic_options": [...] }
```
Top-level key frequencies over local 83: `type, model, texture, animation` 83; `attached_bone, state_machine` 78; `transformations` 13; `show_during_emote` 20; `animated_texture` 12; `attributes` 5; `default_anim` 5; `states` 5; `special_cosmetic_type` 4; `compat` 4; `cosmetic_options` 4; `render_first_person` 3; `hide_left_leg/right_leg` 1; `item_transformation` 1; `item_render_type` 1. Types: `pet 56, backpack 9, suits 8, companion 5, hat 3, shields 1, wristwear 1`. State machines: `single` 28 (just `{anim, transition_tick_length:8}`), `molang` 50 (57 controllers, 192 states; easing `easeInOutSine` 155, `easeOutSine` 8, `easeOutBack` 2, `easeOutExpo` 1). Common `plays_when`: `1`, `q.is_in_gui`, `q.is_elytra_flying`, `q.is_swimming`, `(c.afk_timer >= 5) && !q.is_in_gui && !q.is_in_preview_model`, `q.is_in_water && !q.is_swimming`, `c.ground_speed_smoothed >=1.3 …`, `q.distance_from_surface <= 2 && q.is_in_water` etc.

**`.geo.json`** (83 files, all `format_version 1.12.0`; `geometry` array of `{description:{identifier:"geometry.aura"|…, texture_width, texture_height, visible_bounds_width/height/offset:[x,y,z]}, bones:[…]}`):
- `texture_width/height` vary widely (e.g. 128×128 ×6, 32×32 ×10, 64×64 ×4, tiny 5×…–30×… boxes for particle sheets) — **use the model's declared texture atlas size, not the image's pixel size** (image may be a strip animation multiple of the atlas: e.g. cloak 704×544 base ×N frames, see 3.5).
- Bones per model: **min 1, median 22, max 323**; bone shape: `{name, parent?, pivot:[x,y,z], rotation?:[x,y,z], cubes?:[{origin, size, uv, inflate?, mirror?, rotation?, pivot?}]}`; parent chains (322 parented bones in the 2nd sample) → transform = parent × translate(pivot) × rot × translate(−pivot) standard Bedrock.
- `visible_bounds` on all 83 (culling box in blocks; e.g. aura 4×5.5 offset y 2.25).

**`.anim.json`** (82 files; `animations` map name→`{loop:true (258) | false?, animation_length?, bones:{<boneName>:{rotation|position|scale:{vector:[x,y,z] or keyframed {0.0:{vector|pre|post}, …}}}}}`):
- Animation names: `main` 50, `idle` 23, `swimming` 23, `elytra` 23, `afk` 19, `gui` 19, `water` 16, `walk` 14, `horizontal` 12, `flying` 5, `sleeping` 3, `swimming_underwater/run/flight/flavor` 1 each.
- Channels: `rotation` 5410, `position` 2982, `scale` 2644 (counts over local files).
- **Molang expressions dominate**: `q.life_time` 21,490, `math.cos` 18,626, `math.clamp` 2,832, `query.anim_time` 1,575, `math.sin` 588, `math.mod` 388, `query.life_time` 245, `q.head_y_rotation`, `q.is_crouching`, `q.is_swimming`, `v.is_slim_skin`, `v.wing_y_jerk`, `q.local_z_velocity`, `v.lvs_z/y/x`, `q.is_sprinting`, `v.is_moving_smoothed`, `q.body_y_rotation`, `q.is_flying`, `q.is_under_water`, `math.lerp`, `q.y_velocity`, `math.random`, `math.abs`, plus custom `c.*`/`v.*` variables from `constants.molang`/`functions.molang`. A minimal evaluator needs: arithmetic, `math.{sin,cos,clamp,mod,lerp,abs,min,max,pow,sqrt,round,floor,random,randomi}`, `q.*` query feed, `v.*` per-model vars, `c.*` globals. Rotation values in keyframes/formulas are **degrees**; positions are model units (Bedrock: 16 units = 1 block; entity scale 0.9375 in `default.json` for player).

### 3.5 Non-GeckoLib formats

- **`.obj` bodywear** (34 local, `cosmetics/models/bodywear/<indexType>/<name>.obj`): Blender 2.93 export, e.g. `bitcoinchain.obj` 68 KB (`v 492, vt 878, vn 76, f 988`, `mtllib Bitcoin.mtl`, 1 `o`); larger `bowtie.obj` 135 KB, `lovelocket.obj` 127 KB. Coordinates ~±0.3 units (blocks). Uses `mtllib`/`usemtl` but no `.mtl` on disk — **bind texture by catalog `indexType` + texture file** in the same folder (`<indexType>.webp` or `textures/*.webp`). Rendered attached to player chest/head/etc. by category.
- **Textures `.webp`**: cloaks 105 cached — dominant sizes **704×544** (10), **704×6528** (8), **176×2040** (5), **88×1020** (5), **176×1088** (4), **704×8160** (4) — i.e. **base 704×544 atlases (or 88×68/176×136 variants), vertical strip animations are multiples (×12, ×15) with `.mcmeta`**. Wings 15: **752×512** (13), 752×3072, 752×7680. Sample `.mcmeta`: `{ "animation": { "frametime": 2, "width": 176, "height": 136 } }` (frametime in ticks, frame width/height; height = total/width, frames = 12). **Render = slice vertical strip at `width×height` using `frametime` ticks per frame.**
- **Cape/cloak rendering:** `CloakTextureSlicer`, `ClothCloakSolver`, `ClothCloakUpdater`, `ShaderCloakRenderer`, `VanillaCapeManager`, `BodywearCosmetic`, `CosmeticModelRenderer`, `CosmeticLayerRenderer(Impl)`, `PlayerModelPartMap`, `PlayerModelPartVisibility`, `ElytraTextureLoader(Legacy)`, `ElytraTextureMetadata`; options `showClothCloaksForOthers`, cloak vs elytra handling; `hats.json` `heightOffsetRange`, `skinLayerFit` (translateY, scale) for hats that follow the skin layer; `bodywear.json` `showWithArmor` (false for tie/bowtie/jetpack/necklaces). `indexes/bodywear.json` also `bodyPart: "HEAD"`, `heightOffsetRange` for glasses.
- **`cosmetics/constants.molang` / `functions.molang`** (6.8 KB / 7.6 KB): shared Molang prelude used by gecko models. Should be loaded before evaluating `.anim.json` expressions.

### 3.6 Practical first-renderer order (recommended)

1. **Cloaks (webp + strip `.mcmeta`)** — flat quad on the vanilla cape anchor; 2,760 catalog entries, 107 cached, zero skeletal work; covers the largest share of what a user sees. Second: **wings as flat textured quads** (209 non-GL entries + 75 cached) anchored at upper back.
2. **Simple OBJ bodywear** (tie/bowtie/backpacks/necklaces/chains; 34 `.obj` local, `indexType`→texture) — static mesh + catalog webp; apply `showWithArmor` and `heightOffsetRange`.
3. **Static gecko hats / masks / bandannas** — `.gek.json` → `.geo.json` + `.webp`, `single` state machine, bones with cubes only, no animation; `attached_bone: HEAD`, `skinLayerFit`.
4. **GeckoLib animated: hats/backpacks/suits → pets/companions (SHOULDER) → auras/wings/shields** — needs parent-chain bone transforms, cube UV atlas (`texture_width/height`), state machine (`single` then `molang`), and a Molang evaluator for `q.life_time`/`q.anim_time`/`math.*`; `show_during_emote`, `hide_left_leg/right_leg`, `transformations.gui` for preview.
5. **Pets/companions** need the extra query feed (`q.is_in_gui`, `q.is_swimming`, `q.is_elytra_flying`, `q.is_in_water`, `q.is_crouching`, `q.head_*_rotation`, `c.afk_timer`, `c.ground_speed_smoothed`, `c.in_special_env`, `q.distance_from_surface`, velocities) — ship after static/animated player-attached pieces. **Morphs (10 entries)** and **shader cloaks** last.

---

## 4. Sprays

### 4.1 `sprays.json` (local, 7 entries, array)

**Fields (all 7 present):** `id` (int), `name`, `resource` (`lunar:sprays/<file>.webp`; runtime texture actually mounted under **`lunar-jit`** namespace — `SprayEntry` creates `ResourceLocationBridge.create("lunar-jit", path)`), `canCover` (bool), `animated` (bool), `glowing` (bool), `particleColor` (hex RGB, e.g. `B11E31`, `E6E6E6`), `width` (float, blocks, default 1), `height` (float, 1), `offsetX`, `offsetY` (float|null), `durationTicks` (int|null), `durationMilliseconds` (int|null). **Current 7 local entries** are the baseline/default sprays (ids 103 Happy Holidays!, 102 Lunar Client, 69 Lunar (Gold), …); the full spray catalogue is **remote** (not fully on disk — only 7 here; the wheel receives `sprays: [{id, name, texture, width, height, offsetX, offsetY, particleColor, animated, emissive, canCover, duration, isFreeLunarPlus}]` from `SprayManager`/`SprayEntry.provide()`).

**`SprayEntry` JSON contract for UI (`provide()`):** `{id, name, texture, width, height, offsetX, offsetY, particleColor, animated, emissive, canCover, duration, isFreeLunarPlus}`; helpers: `method2() = width<=1 && height<=1`; `method3() = offsetX != 1.0F && offsetY != 0.0F`.

### 4.2 Runtime model (`SprayManager`, 908 lines; `SprayPlacement*`, `SprayPlacementTracker`)

- Max active sprays **`field6 = 8`** (`getMaxActiveSprays()`); constants `field4 = 900`, `field5 = 600` (spray projection/raycast tuning); default **8 equip slots** (`spray1..8Keybind`), `sprayWheelKeybind = Y`, `spraySnapKeybind`, `sprayAlwaysSnap = true`.
- Assets: `lunar:sound/spray/spraySound1..4.ogg` (one played on placement, attenuation `NONE`, pitch/vol 1.0), textures `lunar-jit` path (cached webp; strip animation for `animated`), `particleColor` used for particles/emissive tint; `glowing`/`emissive` → full-bright render; `canCover` → hides behind/overlapping other sprays; `duration` → lifetime ticks; `width/height` → quad size in blocks; `offsetX/offsetY` → nudge from hit point.
- **Placement:** raycast from player eye along look vector to a block face (checks collision face full/occlusion face full + view-blocking), project onto the face plane, snap by `SprayPlacementTracker` (grid snap; `sprayAlwaysSnap` or hold `spraySnap`; the wheel `onClick` triggers `spray selectSpray` → `SprayManager.method6(...)`), enforce `maxActiveSprays` (oldest evicted), sound, optional particle burst; removal via `removeSprayKeybind`/`SprayManager.method5()`; placement state holder `SprayPlacement {method6 offset}`. Sprays are stored server-side per world (`spray.json`/server API, see `01-protocol-dossier.md`).
- **UX:** hold **Y** → radial 480 px wheel, 8/page, hover highlights + `brightness(80%)`/drop-shadow, click places; gear → locker settings; "Equip Sprays" → locker sprays section; empty slot or disabled sprays → error toast.

---

## 5. Own-brand design guidance (ojbs original implementation)

### 5.1 What to borrow vs what is off-limits

| Borrow (usage grammar / interaction patterns / layout ideas — not code or art) | Do NOT use |
|---|---|
| Keybind map concept: RShift-style hold-to-open menu, M waypoints, B emote wheel, Y spray wheel, 8 quick slots via modifier+key, all rebindable with clash warnings | Lunar's key names, `controls.json` format, anything copied from `ControlsSettings.java` |
| Radial wheel geometry: 8×60° segments, 480 px dial, page indicator "Page N / total", scroll-to-page, hover-to-preview + click-to-play/place, centre/footer equip button, mute toggle | Lunar's SVG paths, gradients, exact colours/CSS, React component code, `emote-wheel-component.js` / `wheel.js` code |
| Mod-menu layout: centred ~492×303 dark glass panel, top tab strip, slim profile rail, right content pane, search + category chips + sort + grid/compact toggle, per-mod detail pane with keybind/reset | Lunar's textures, fonts (custom glyph fonts), icons (`icons/*.png`), brand name/logo, exact hex colours |
| HUD editor: in-place direct manipulation, hover gear/X handles, anchor snapping on right-click, drag-scale handle, Ctrl multi-select, Ctrl+Z/Y history, arrow-key nudge, bottom-left shortcut cheat-sheet | Lunar's `HudEditorOverlay` logic/names, anchor set copy-paste, exact animation curves/timings verbatim |
| Toasts: corner-anchored stack, icon+title+lines, 2.5 s default, error variant | Lunar's `friend_message.ogg` sound, toast art |
| Emote/spray/cosmetic data *concepts*: catalogue entries with id/name/category/slots/colors/tags, emote fields (duration ticks, looping, author, stopOnMove, meshes/props), spray fields | **`emotes.json`, `cosmetics.json`, `sprays.json`, `badges.json`, `index`, all `.bobj`/`.geo.json`/`.anim.json`/`.obj`/`.webp`/`.mcmeta`/`.molang` files, `compat.json`, icon/emoji art, names of cosmetics/emotes ("fresh", "Viper Timberline"…), `McHorse` animations** — treat as read-only behavioural reference |
| GeckoLib/Bedrock 1.12 geometry + Molang as an *industry-standard open format* (Bedrock geometry is publicly documented) | Any actual Lunar model/texture/anim JSON content; the emote `.bobj` format is McHorse/Emoticons-derived — write our own export/import or author original animations |
| Locker sections (Cosmetics / Emotes / Sprays / Badges), preview modal with 3D model, compatibility presets | Lunar's "Lunar Plus", currency/checkout flows, "Lunar Client" names/marks |

**Hard line:** no Lunar brand tokens anywhere (name, logo, `lunar:` namespaces, `animatedlogo/*`, `backgrounds/splash.png`, custom fonts, icon sheets, sounds). Original icons/fonts must be authored for ojbs (e.g. our own 16/18 px stroke icon set, our own UI font or a permissively licensed one). If we want a demo catalogue, generate synthetic placeholder items with our own names and procedurally drawn textures (e.g. 64×64 colored glyphs) rather than shipping Lunar's assets.

### 5.2 Screens & flows to build (original)

| # | Screen | Flow / elements | Original art needs |
|---|---|---|---|
| 1 | **Mod menu** (`RShift` default) | Centred panel; tabs `Mods / Settings / Waypoints`; header search (magnifier), category chips (`all`, `new`, `hud`, `server`, `mechanics`, `dev`), sort cycle (Recent / A–Z / Custom), grid⇄compact toggle, favourites filter; mod cards with name, icon, short description, toggle, gear → detail pane; detail pane: icon, name, author, description, enable toggle, favourite star, keybind chip (click → capture key, clash highlight, clear), reset defaults, reset position, search options, 2-column compact option rows (toggle, slider, dropdown, color swatch → popover, keybind, text); left profile rail (max 8 profiles, pencil → profile editor, footer: Edit HUD layout / New profile / Import); close X top-right; click sound throttled 50 ms. | App icon set (tabs, magnifier, pencil, cog, key, reset, sort, layout, star, close, arrows, plus/minus, check, chevron); panel background (9-slice rounded dark glass, our own colours); fonts; profile glyph set (8–12 original).
| 2 | **HUD editor** (`RShift` → from menu or direct) | Live HUD visible over blurred/dim world; hover element → thin outline + top-right two 8 px handles (gear, hide); left-drag moves (multi-select with Ctrl, group drag); right-click/drag-release snaps to nearest of 9–11 screen anchors with snap guide; scale handle drag (0.01 steps, clamp per element); Ctrl+Z/Y undo/redo (grouped steps); Ctrl+X hides selection; arrow keys nudge (Shift = 1 px); centre pill "Mods" back; flanking Cosmetics/Emotes icons; bottom-left bug-report button; bottom-left shortcut cheat-sheet panel (keycaps + labels); fade/scale-in 1000 ms, highlight colour anim 500 ms. | Own handle glyphs, anchor-grid indicator, shortcut panel chrome, centre pill/icon buttons, logo-free branding slot.
| 3 | **Emote wheel** (`B` hold or toggle) | Fade-in 150 ms radial gradient; 480 px ring, 8 slices/page numbered 1–8; slice hover/selected highlight 200 ms; emote preview image 90 px at radius 75 + name label at radius ~30; selected detail panel (name large, soundtrack title small); page arrows + "Page N" + mouse-wheel paging; footer: settings gear (opens locker settings modal scoped to cosmetic/emote/spray/interface options), "Equip Emotes" pill (opens wardrobe Emotes tab), Mute/Unmute music; on close plays hovered slot; quick-slot keybinds 1–8; empty-slot error toast. | Own ring/segment vector shapes (can be procedural), own default emote art (original characters/poses/textures), own slot number/label typography, own UI chrome + click/equip sounds.
| 4 | **Spray wheel** (`Y` hold) | Same dial; 8/page; circular item thumbnails 78 px, hover brightness + glow; click to place (raycast to block, snap grid, up to 8 active, 4 original spray-pop sounds, particle burst with per-spray colour); footer gear + "Equip Sprays"; quick-slot keybinds; Remove Spray key. | Original spray catalogue art (stickers/tags in our style), own thumbnails, own sound pack, own placement reticle/preview.
| 5 | **Wardrobe / Cosmetics tab** (from menu, HUD editor, or wheel "Equip") | Locker sections: Cosmetics / Emotes / Sprays / Badges (tabs or sidebar). Cosmetics: slot filter chips (Head, Halo, Eyes, Face, Neck, Chest, Torso, Legs, Waist, Feet, Wrist, Back, Cloak, Wings, Shield, Aura, Companion, Pet, Held, Gadget), category filters, search, colour filter chips, tag filter, sort (Recent/Name/Rarity), favourites, owned/unowned state, 3D/sprite preview pane with drag-rotate/zoom, name + description + rarity, "Equip"/"Unequip", slot-conflict toast ("X unequipped — incompatible with Y"), compatibility badges, height/scale slider for scalable items, "show over armour" toggles. Emotes: grid/list of emote cards (icon by id, name, duration, looping, author, owned/expired state, preview animation button), 8 equip slots strip (drag/click assign), soundtrack picker + mute, "No emote selected in slot N" guard. Sprays: grid, 8 slots, preview on block face, animated indicator. Profile viewer: player model with cosmetics, badges, name; preview/checkout modal if a store exists later (3D preview + price + actions). | Original 3D/skeletal models & textures (or procedural placeholder set), original icons per slot/category, rarity frames, equip/unequip/lock/star icons, empty-state illustrations, backdrop blur/gradient, own badge art.
| 6 | **Toasts** | 200 px card, corner selectable (4 corners), icon + title + wrapped lines, 2.5 s, slide-in, info/success/error variants; error used for all slot/config failures. | Own icons, own sound (short soft chime), own card chrome.
| 7 | **Waypoints** (`M`) | Manager list grouped by server/world, add/edit/delete, group create/delete, icon picker, colour picker, visibility toggle, share/import; in-world markers + marker wheel (`/marker_wheel`-style radial quick pick with 32 px icons). | Own waypoint glyphs, colour swatches, marker art.
| 8 | **Main menu / title** | Brand-first: animated original logo (multi-piece, 8 elements, ~150 ms stagger feel), themeable background (our own panorama/splash sets + seasonal variants), stacked primary buttons, promo chips (optional), Discord link. | Original logo (our brand), original splashes/panorama, own button skin.
| 9 | **Profile editor** | Name (char limit + counter), icon grid, server scope, short description, Save / Reset / Update defaults / Delete (with confirm dialogs), Back. | Own profile glyph grid, dialog chrome.

### 5.3 Data model recommendation for our own catalogue (original)

Keep the *shape* (it's a clean design), with our own names/values: `cosmetics.json` entries `{id, name, resource, category, indexType, morph, morphDuration, geckolib, special, animated, hideOnProfileExternal, colors[], tags[], releasedAt, compatibilityPreset, scalable, slots[], item_material?}`; `compat.json` `{slots{name:{description,limit?}}, default_slots{category→slots}, presets{name→slots}}`; `emotes.json` `{actions[], props[], meshes{name:{visible,normals,texture,animated_texture?}}, emotes[{id,name,duration,looping,author,morph?,meshes[{name,show_at}]?,stopOnMove?,renderCloak?,particleEffect?}]}` with icons `icons/<id>.webp`; `sprays.json` `[{id,name,resource,canCover,animated,glowing,particleColor,width,height,offsetX,offsetY,durationTicks,durationMilliseconds}]`; indexes per `indexType` with `{compat, heightOffsetRange, skinLayerFit, showWithArmor, bodyPart}`. **Use our own namespace** (e.g. `ojbs:`), our own IDs (don't reuse Lunar ids), and generate/label all art as original.

### 5.4 Asset-pipeline checklist (what "original art" concretely means)

- **UI:** 1 UI font (or vanilla MC font), ~40–60 original monochrome 16/18/24/28 px icons, 9-slice panel textures (dark glass + light theme), toasts/buttons/chips/sliders/dropdowns/scrollbars/checkboxes, wheel ring + segment shapes (procedural SVG/canvas is fine), rarity/tag/colour chip swatches, shortcut keycap glyphs.
- **Cosmetic demo set (minimum viable showcase, all original):** 6 flat cloaks 704×544 (1 static, 1 strip-animated 704×6528 + `.mcmeta`), 4 flat wings 752×512, 2 bodywear `.obj` + textures, 3 GeckoLib-style models authored by us (one static hat, one idle-animated pet with shoulder attach + state machine, one aura with `q.life_time` motion) in Bedrock 1.12 geometry + Molang, 2 emotes (own BOBJ-equivalent keyframe clips + prop) — enough to validate every renderer path without touching a single Lunar file.
- **Audio:** own click, equip, page-turn, wheel-open, spray-place (×4 variants), toast chime; do not reuse `friend_message.ogg`/`spraySound*.ogg`.
