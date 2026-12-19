# 121 — Lunar themes and customisation RE

How Lunar Client customises its look: main-menu themes (seasonal windows, panorama/splash
selection), mod-menu panel themes (`GuiTheme`), colour options and chroma, identity colours
(profile / Lunar Plus / logo), fonts, and where each value is stored.

Tagging: `[LOCAL]` = read directly in an artifact on this machine; `[INFERRED]` = a role
assigned from call sites, not proven by a name.

## 0. Sources

| Key | Tree |
|---|---|
| `$REV` | `%TEMP%\swarm\web\Lunar-Client-Reversal\src` (reference decompile: `src\reference\java\...`; recovered: `src\main\java\...`) |
| `$CLASSES` | `%TEMP%\lunar-re` (installed Lunar classes + extracted assets) |
| `$LUI` | `crates\ojbs-launch\assets\lunar-ui` |
| `$LGUI` | `java\ojbs-helper\assets\lunar-gui` |
| `$LCFG` | `crates\ojbs-launch\assets\lunar-config` |
| `$OURS` | `crates\ojbs-launch\src\gui\{theme,render,lunar_assets}.rs`, `java\ojbs-helper\src\OjbsScreen.java` |

Prior docs cross-checked: 30 (main menu), 35 (settings files), 52 (menu loader), 65 (chat +
main menu, §2.4 themes), 90 (HUD UI), 112 (design language).

---

## 1. Four independent colour systems

Lunar does not have one "theme". It has four unrelated mechanisms that a user experiences as
"customisation". `[LOCAL]` code structure.

| # | System | Owned by | Persisted in | Scope |
|---|---|---|---|---|
| A | Main-menu theme (splash + panorama) | `ui.mainmenu.MainMenuTheme` / `SeasonalTheme` / `MainMenuThemeManager` | `main_menu_theme_manager.json` | Main menu background only |
| B | Panel theme (`GuiTheme`) | `framework.feature.mod.GuiTheme` | per-mod option (`storageOverlayTheme`, `inventorySearchTheme`) | Panel/box/inset chrome of the new GuiRenderer screens |
| C | Colour options + chroma | `config.option.ColorOption` | each option's JSON (`general.json`, per-mod JSON, `favorite_colors.json`) | Every tinted surface, HUD, text |
| D | Identity colours | `config.profile.ProfileColor`, `account.LunarPlusManager` | profile JSON, `internal.json` | Profile accent, Plus colour, logo tint |

Fonts are a fifth, smaller axis (§6).

---

## 2. Main-menu theme system

### 2.1 Interfaces and flow

`$REV\reference\...\ui\mainmenu\MainMenuTheme.java` `[LOCAL]`

```java
interface MainMenuTheme {
    default ResourceLocationBridge method1() { return null; }   // splash icon/texture
    default ResourceLocationBridge method2() { return null; }   // panorama base
    default boolean method3() { return false; }                 // [INFERRED] theme active flag
    default boolean method4() { return true; }                  // [INFERRED] show in picker
    default boolean method5() { return false; }                 // [INFERRED] HTML/WebOSR surface
    String name();
    default List<String> additions() { return List.of(); }      // web-only decorations
}
```

`SeasonalTheme<T>` adds the date predicate pair: `method1(LocalDateTime, Month)` is the pure
predicate and `method2()` evaluates it against `LocalDateTime.now()`.

`MainMenuThemeManager` (`...\ui\mainmenu\MainMenuThemeManager.java`) implements
`JsonFileConfig` and is the only persisted theme state `[LOCAL]`:

| Field | Meaning |
|---|---|
| `field1` | manual selection (`selected`) |
| `field2` | last automatic theme (`automatic`) |
| `field3` | currently resolved `MainMenuTheme` |
| `field4` | balloon mini-game high score |
| `field5` | theme computed from the date |
| `field6` | one-shot load latch |

Selection algorithm (`method3`, `[LOCAL]`), first match wins:

```
auto   = first SeasonalTheme in MainMenuHomeScreen.field21 whose method1(now, month) is true
        else LunarTheme
if automatic != auto.name:  selected = ""      // season flip clears the manual pick
if selected not empty:      return theme named selected, else LunarTheme
else:                       return auto
```

`MainMenuHomeScreen` owns the list `field21` and the default `field22 = new LunarTheme()`
`[LOCAL]`. `MainMenuScreen.init()` picks the splash from the resolved theme (or Lunar's), and
`method1(...)` draws splash full-screen then `MainMenuBackground.method3(...)` `[LOCAL]`.

`MainMenuBackground` renders a 6-face rotating cube into a 256×256 dynamic texture and blits it
as the panorama `[LOCAL]`. Faces are addressed as `lunar:<panoramaBase>_<face>.png`, face
`0..5` (e.g. `backgrounds/panorama_0.png`..`_5.png`). `panoramaSpeed` comes from the game
settings. Rotation advances in `method4()`.

`HomeThemeBridge` (`driver\bridge\HomeThemeBridge.java`, legacy twin
`driver\core\gui\mixin\HomeThemeBridgeLegacy.java`) is the JS RPC for the theme picker
`[LOCAL]`. It emits:

```json
{ "themes": [ { "id": "lunar", "name": "<translated>", "splash": "<panorama path>",
                "isSelected": true, "additions": ["snow"] } ],
  "theme": "lunar", "additions": ["..."], "year": 2025, "balloonHighscore": 0 }
```

Note the quirk kept from doc 65: the key is `"splash"` but the value is `theme.method2()`
(the panorama path), not `method1()`. `"year"` is `LocalDate.now().getYear()` minus 1 when the
month is January or February (static initialiser). Callbacks: `selectTheme(name)`,
`selectDefaultTheme()`, `playSound()`, `playSuccessSound()`, `playFailSound()`,
`openWrapped()`, `openAdvent()`, `setBalloonHighscore(int)`, `openStoreCoins()`.
`selectTheme` writes `MainMenuThemeManager.method6(name)` and re-inits the background.
Sounds are `lunar:sound/transition.ogg`, `fireworks.blast`, `mob.villager.hit` `[LOCAL]`.

### 2.2 Theme table

All from `$REV\reference\...\ui\mainmenu\*Theme.java` `[LOCAL]`. Asset paths are
`lunar:` unless stated.

| Class | `name()` | Splash | Panorama base | `additions()` | When active |
|---|---|---|---|---|---|
| `LunarTheme` (`field22`) | `lunar` | `backgrounds/splash.png` | `backgrounds/panorama` | — | default / fallback |
| `BedrockTheme` | `bedrock` | `backgrounds/bedrock/splash.png` | `backgrounds/bedrock/panorama` | — | never in picker (filtered by `instanceof BedrockTheme`) |
| `TournamentTheme` | `tournament` | `backgrounds/splash.png` | `backgrounds/panorama` | — | tournament server present (`ThreadModuleDump80.field14 != null`) |
| `HalloweenTheme` | `halloween` | `backgrounds/new_year/splash.png` | `backgrounds/new_year/panorama` | — | 2025-10-24 .. 2025-11-03 |
| `NewYearTheme` | `new_year` | `backgrounds/new_year/splash.png` | `backgrounds/new_year/panorama` | `fireworks`, `countdown` | 2025-12-31 .. 2026-01-07 |
| `ChristmasTheme` | `christmas` | `backgrounds/christmas/splash.png` | `backgrounds/christmas/panorama` | `santaHat`, `snow`, `radio` | month == DECEMBER |
| `AnniversaryTheme` | `anniversary` | `backgrounds/spring/splash.png` | `backgrounds/spring/panorama` | — | April 6 |
| `SpringTheme` | `spring` | `backgrounds/spring/splash.png` | `backgrounds/spring/panorama` | — | MAR, APR, MAY, JUN |
| `JapanTheme` | `japan` | `backgrounds/japan/splash.png` | `backgrounds/japan/panorama` | `cherry-blossom` | month == JULY |
| `SummerTheme` | `summer` | `backgrounds/spring/splash.png` | `backgrounds/spring/panorama` | — | JUL, AUG, SEP |
| `VanillaTheme` | `vanilla` | `backgrounds/splash.png` | `minecraft:textures/gui/title/background/panorama` | — | forced always |
| `ClassicTheme` | `classic` | `backgrounds/classic/splash.png` | `backgrounds/classic/panorama` | — | forced always (unreachable automatically, see below) |

There is no `lunarlion` Java theme in the tree; `$LUI\backgrounds\lunarlion\` is an asset set
with no code reference `[LOCAL asset / negative finding]`.

### 2.3 Seasonal windows are hard-coded

`MainMenuHomeScreen.field21`, in evaluation order `[LOCAL]`:

```java
Tournament  -> method6(..., false, () -> ThreadModuleDump80.field14 != null)
Halloween   -> method5(..., LocalDateTime.of(2025,10,24,0,0), LocalDateTime.of(2025,11,3,0,0))
NewYear     -> method5(..., LocalDateTime.of(2025,12,31,0,0), LocalDateTime.of(2026,1,7,0,0))
Christmas   -> method2(..., Month.DECEMBER)
Anniversary -> method3(..., MonthDay.of(Month.APRIL, 6))
Spring      -> method2(..., MARCH, APRIL, MAY, JUNE)
Japan       -> method2(..., JULY)
Summer      -> method2(..., JULY, AUGUST, SEPTEMBER)
Vanilla     -> method10(..., true)
Classic     -> method10(..., true)
```

`SeasonalThemeHandler` factories map to predicate shapes `[LOCAL]`: `method2` = month set
(`Data`), `method3` = exact `MonthDay` (`Data5`), `method4` = `MonthDay` window (`Data4`),
`method5` = `LocalDateTime` window (`Data3`), `method6` = condition + supplier (`Data2`),
`method10` = forced (`Data6`).

Consequences worth carrying into a port:

- The Halloween and New Year windows are **absolute 2025/2026 timestamps** and go stale. Today
  (2026-12-19) the New Year window for the coming year no longer matches. `[LOCAL]` values,
  `[INFERRED]` that upstream edits them yearly.
- In the automatic loop `MainMenuThemeManager.method3` calls `method1`, and `Data6` does not
  override `method1` (its force flag lives in `method2`). `VanillaTheme` therefore always
  matches and, being last-but-one, is the automatic fallback after every seasonal window;
  `ClassicTheme` is unreachable automatically. `[LOCAL]` code, `[INFERRED]` intent.
- The picker filter uses `method2()`, so forced themes (Vanilla, Classic) are always listed
  while month/window themes appear only in season. Doc 65 §2.4 reaches the same reading.

### 2.4 Persistence

`main_menu_theme_manager.json`, global settings root (not per-profile; doc 35 §5) `[LOCAL]`:

```json
{ "selected": "<manual theme name or ''>", "automatic": "<last auto theme>", "balloonHighscore": 0 }
```

### 2.5 Background assets

`$LUI\backgrounds` mirrors Lunar exactly: **59 PNGs** `[LOCAL]` count both sides.

| Dir | Files | Used by |
|---|---|---|
| root | `splash.png`, `panorama_0..5.png`, `dirt_background.png`, `post-default-403x171.png` | Lunar/Tournament/Vanilla splash; Lunar/Tournament panorama; `dirt_background` is the default texture fallback (`ThreadModuleDump72`, `DownloadedImageCache`); `post-default` is the blog-post fallback (`ui.blog.BlogPost`) |
| `bedrock/` | splash + 6 | BedrockTheme |
| `christmas/` | splash + 6 | ChristmasTheme |
| `classic/` | splash + 6 | ClassicTheme |
| `japan/` | splash + 6 | JapanTheme |
| `lunar/` | `splash.png` only | theme-named splash; the Lunar panorama lives at the root |
| `lunarlion/` | splash + 6 | no code reference |
| `new_year/` | splash + 6 | NewYearTheme and HalloweenTheme |
| `spring/` | splash + 6 | SpringTheme, SummerTheme, AnniversaryTheme |

`mainMenuStyle` (`GeneralSettings.field50`, `EnumOption`, default `LUNAR`) switches between
`LUNAR("lunarStyle")` and `VANILLA("vanillaStyle")` main menus in `general.json` `[LOCAL]`.

---

## 3. Mod-menu panel theme: `GuiTheme`

`$REV\main\...\framework\feature\mod\GuiTheme.java` `[LOCAL]`:

```java
enum GuiTheme {
    DEFAULT_LIGHT(-3750202), DEFAULT_DARK(-12566464), DARK_BLUE(-13617840);
    public final int mainColor, searchNoMatchOverlay, panelBackground, panelBorderRight,
                     panelBorderLeft, panelBorderOut, insetBackground, insetBorderRight,
                     insetBorderLeft;                    // all derived in the ctor
}
```

Constants: `searchNoMatchOverlay = -1728053248` and `panelBorderOut = -16777216` are fixed for
all themes. The rest derive with `java.awt.Color.brighter()/darker()` (factor 0.7, truncating):

| Theme | main/panel | panelBorderLeft, insetBorderRight | panelBorderRight, insetBorderLeft | insetBackground |
|---|---|---|---|---|
| `DEFAULT_LIGHT` | `0xFFC6C6C6` | `0xFFFFFFFF` | `0xFF434343` | `0xFF8A8A8A` |
| `DEFAULT_DARK` | `0xFF404040` | `0xFF5B5B5B` | `0xFF151515` | `0xFF2C2C2C` |
| `DARK_BLUE` | `0xFF303550` | `0xFF444B72` | `0xFF10111B` | `0xFF212538` |

(Computed with Java's exact `Color.brighter/darker` semantics; `[LOCAL]` formula, derived
values `[INFERRED]` arithmetic.)

Consumers: `PanelRenderer`, `BoxRenderer`, `MixinHelper24/25/26`, `ItemStackRenderer`
(`getTheme().panelBorderOut / panelBorderLeft / panelBorderRight / insetBackground /
insetBorderLeft / insetBorderRight / searchNoMatchOverlay`) `[LOCAL]`.

Selection: `GuiRenderer.theme` defaults to `GuiTheme.DEFAULT_LIGHT` and `setTheme` is called by
exactly two screens `[LOCAL]`:

- `StorageOverlay` (`mod.skyblock.storageoverlay`): `EnumOption<Gui2Extension5> "storageOverlayTheme"`,
  default `LIGHT`.
- `InventorySearch`: `EnumOption<Gui2Extension5> "inventorySearchTheme"`, default `LIGHT`.

`Gui2Extension5` (`...\impl\click\storageoverlay\mixin\Gui2Extension5.java`) `[LOCAL]`:

| Enum | id / translation key | GuiTheme |
|---|---|---|
| `LIGHT` | `defaultLight` | `DEFAULT_LIGHT` |
| `DARK` | `defaultDark` | `DEFAULT_DARK` |
| `BLUE` | `darkBlue` | `DARK_BLUE` |

Language path `features.STORAGE_OVERLAY.info`. There is no other menu-theme option in the tree:
a grep for `GuiTheme` returns only the enum, `GuiRenderer`, `GuiComponent`, the two option
owners and the renderers `[LOCAL, negative finding]`.

---

## 4. Colour options and chroma

`ColorOption` (`$REV\reference\...\config\option\ColorOption.java`) is an `IntegerOption`
plus three sub-options `[LOCAL]`:

| Sub-option | Key | Default | Range |
|---|---|---|---|
| `ToggleOption` | `chroma` | off | — |
| `IntegerOption` | `chromaSpeed` | 40 | 1..100 |
| `EnumOption<Gui2Extension>` | `chromaType` | `WAVE` | `WAVE`, `SHIFT` |

Serialised shape (`ColorOption.Data.method4()` provider):

```json
{ "value": "#aarrggbb",
  "chroma": { "chroma": true, "chromaSpeed": 40, "chromaType": "WAVE" },
  "hex": "rrggbbaa", "hue": 0.0, "saturation": 0.0, "brightness": 0.0, "alpha": 0.0 }
```

Parsing (`method10(String)`) accepts a plain int, `#hex`, or an object with `hex`, or
`hue`/`saturation`/`brightness`/`opacity` (opacity only for alpha-capable options) `[LOCAL]`.

Chroma math lives in `util.rewindhandlers.Gui2Extension` `[LOCAL]`:

- `WAVE`: hue phase from `(now + x * 2.0E7 * scale) / (1.0E10 * scale)`, i.e. position-dependent.
- `SHIFT`: hue phase from `now / (1.0E10 * scale)`, i.e. time-only.
- `scale = (100.1 - chromaSpeed) / 100`, so higher speed → shorter period.
- The result keeps the option's alpha, saturation and brightness and replaces hue.

`ChromaTexture` (`render.texture.ChromaTexture`) builds a 256×256 RGBA8 dynamic texture
`lunar:lunar_chroma_tex`, x = hue, y = brightness, used to draw chroma gradients in pickers
`[LOCAL]`. `render.color.AnimatedColor.method12()` returns
`AnimatedColor.method11(-65536, ColorAnimation.WAVE, 50)` `[LOCAL]`.

Where colour options are wired:

| Owner | Option | Default |
|---|---|---|
| `GeneralSettings.field51` (`method66()`) | `hudLayoutColor` — global HUD/logo accent | `-1` (white) |
| `GeneralSettings` `globalColorOptions` | `textColor`, `borderColor`, `bracketColor`, `backgroundColor`, … | various |
| `OverlayMod` | `customGuiColors` toggle; `containerTint`, `hotbarTint`, `menuTint`; `guiTextColor`, `menuTextColor` | tints `0xFF4B4B4B`, text `0xFFD7D7D7` |
| `MenuBlur` | `blurStrength` (int, default 4, 0..20); per screen `blur<Lunar|Inventory|Pause>Toggle` (true) and `blur<...>Background` (Lunar `0`, others `0x6F000000`) | as named |
| every mod option | e.g. `blockOutlineColor`, crosshair, keystroke colours | per option |

Favourite swatches: `FavoriteColorsConfigRescued` writes `favorite_colors.json` `[LOCAL]`:

```json
{ "version": 44, "colors": { "favColor0": { <ColorOption json> }, "favColor1": { ... } } }
```

Each entry is re-created as `OptionFactory.method8(name)` and keeps its own chroma trio.

---

## 5. Identity colours: profile, Lunar Plus, logo

**Profile colour** `[LOCAL]` `config.profile.ProfileColor`:

```json
{ "mode": "STATIC" | "RAINBOW" | "CHROMA",
  "color": { "red": 0, "green": 0, "blue": 0, "alpha": 255 } }
```

`ProfileData.getColor(key)` parses it; `toRgba()` packs `a<<24|r<<16|g<<8|b`; `RAINBOW` and
`CHROMA` both set `isChroma()`. The consumer that paints it is not in this tree (only profile
importers call it), so its on-screen use is `[INFERRED]` launcher/web profile accent.

**Lunar Plus colour** `[LOCAL]` `account.LunarPlusManager`:

- per profile stored in `internal.json` as `lunarPlusColor`, a `MapOption` of
  `uuid.hashCode() -> int` (`InternalSettings.field7`; `method7(uuid)` reads, `method8(uuid, int)`
  writes with alpha forced to `0xFF`).
- pushed to the web UI as
  `{ "lunarPlus": { "isLunarPlus": bool, "plusColor": "#RRGGBB", "logoColor": "#RRGGBB" },
     "active": 0, "availableColors": [ { "color": 0, "name": "...", "index": 0 } ] }`
  `plusColor` is the user's pick (default `0xFFFFFF` when unknown); `logoColor` comes from the
  equipped cosmetic's colour (`CosmeticManager.Data`), also `0xFFFFFF` when absent.
- `LunarPlusBridge.setColor(int)` validates against `availableColors` then calls
  `updateLunarPlusColor` over the websocket `[LOCAL]`.

**Logo colour** `[LOCAL]`: `AnimatedLogoWidget` tints `animatedlogo/128/logo_128_no_stars.png`
(the anniversary hat variant when `EventChest.field2`) with
`GeneralSettings.method66().method14(0.0F) | 0xFF000000`, i.e. the `hudLayoutColor` chroma
colour, or plain `-1` (white) when the widget is constructed with the no-tint flag. The 8 star
layers are separate PNGs animated with random 4–12 s timers. `LcuiScreen.method122` tints the
cosmetic preview with the same colour. Assets: `$LUI\animatedlogo\128\{logo-anniversary-hat,
logo-santa-hat,logo_128_no_stars,logo_128_star_1..8}.png` and the 64 px set.

---

## 6. Fonts

`FontRegistry` (`render.font.FontRegistry`) loads 17 cached faces from 5 TTFs `[LOCAL]`:

| TTF | Faces (size) |
|---|---|
| `lunar:fonts/roboto-bold.ttf` | 10, 12, 14, 16, 18, 22 |
| `lunar:fonts/roboto-medium.ttf` | 10, 13, 18 |
| `lunar:fonts/roboto-light.ttf` | 12, 14, 16, 18, 22, 38 |
| `lunar:fonts/raleway-extrabold.ttf` | 22 |
| `lunar:fonts/raleway-light.ttf` | 22 |

The full 14-file Roboto/Raleway set ships in `$LUI\fonts`, `$LGUI\fonts` and
`$CLASSES\assets\lunar\fonts` (identical names). Emoji glyphs come from
`assets/lunar/emoji` + `font/emoji.json` `[LOCAL]`.

---

## 7. Storage map

| File | Keys | Owner |
|---|---|---|
| `main_menu_theme_manager.json` | `selected`, `automatic`, `balloonHighscore` | `MainMenuThemeManager` |
| `general.json` | `mainMenuStyle`, `hudLayoutColor`, `textColor`, `borderColor`, `bracketColor`, `backgroundColor`, `mainMenuMuted`, `background` | `GeneralSettings` |
| `internal.json` | `lunarPlusColor` (uuid-hash map), `knownEmotes`, `knownSprays`, `knownCosmetics`, `editedEmotes`, `editedSprays` | `InternalSettings` |
| `favorite_colors.json` | `colors.favColorN` (ColorOption objects) | `FavoriteColorsConfigRescued` |
| per-mod JSON (`OVERLAY_MOD.json`, `MENU_BLUR.json`, …) | each option, colour objects as §4 | mod classes |
| `mods.json` / `STORAGE_OVERLAY` family | `storageOverlayTheme` | `StorageOverlay` |
| `mods.json` / `INVENTORY_MOD` family | `inventorySearchTheme` | `InventorySearch` |
| `launcher.json` | `settings.*` only — **no theme key** `[LOCAL, negative finding]` | launcher |
| profile JSON | `mode` + `color{r,g,b,a}` under whatever key `ProfileData.getColor` is given | account profile |

---

## 8. Master table: theme → assets → where used

| Theme | Assets | Where used |
|---|---|---|
| `lunar` | `backgrounds/splash.png`, `backgrounds/panorama_0..5.png`, `animatedlogo/*` | `MainMenuScreen` splash, `MainMenuBackground` panorama, `AnimatedLogoWidget` |
| `bedrock` | `backgrounds/bedrock/*` | `BedrockTheme`; excluded from the picker |
| `classic` | `backgrounds/classic/*` | `ClassicTheme`; forced but unreachable automatically |
| `vanilla` | `minecraft:textures/gui/title/background/panorama`, `backgrounds/splash.png` | `VanillaTheme`; automatic fallback |
| `tournament` | root splash + panorama | `TournamentTheme` |
| `halloween` | `backgrounds/new_year/*` | `HalloweenTheme` |
| `new_year` | `backgrounds/new_year/*` | `NewYearTheme` (`fireworks`, `countdown`) |
| `christmas` | `backgrounds/christmas/*`, `animatedlogo/128/logo-santa-hat.png` | `ChristmasTheme` (`santaHat`, `snow`, `radio`) |
| `anniversary` | `backgrounds/spring/*`, `animatedlogo/128/logo-anniversary-hat.png` | `AnniversaryTheme`; logo hat via `EventChest.field2` |
| `spring` | `backgrounds/spring/*` | `SpringTheme`, `SummerTheme`, `AnniversaryTheme` |
| `japan` | `backgrounds/japan/*` | `JapanTheme` (`cherry-blossom`) |
| `summer` | `backgrounds/spring/*` | `SummerTheme` |
| `lunarlion` | `backgrounds/lunarlion/*` | no code reference |
| (panel themes) | none — colours are code constants | `GuiTheme` → `PanelRenderer`, `BoxRenderer`, `MixinHelper24/25/26`, `ItemStackRenderer` |

---

## 9. Our delta

### 9.1 `OjbsScreen` (helper Java)

Current state `[LOCAL]` `java\ojbs-helper\src\OjbsScreen.java`:

- **No theme concept at all.** Grep for `theme|Theme|GuiTheme|DEFAULT_LIGHT|DEFAULT_DARK|DARK_BLUE`
  returns nothing. The palette is a flat block of ~80 `private static final int` ARGB constants
  (panel glass `0xE01E1E1E`, header `0xE0262626`, border `0xFF1A1818`, accent `0xFF4F94FC`,
  text `0xFFE8EAED`, …), each documented against the Lunar texture it was sampled from.
- The colour picker already ports the chroma contract: `CHROMA_WAVE = 0`, `CHROMA_SHIFT = 1`,
  `CHROMA_SPEED_MIN/MAX/DEFAULT = 1/100/40`, labels `{"WAVE","SHIFT"}`, 12 shown default
  swatches, 14-value `PICKER_DEFAULTS`.
- Missing vs Lunar: the `GuiTheme` palette switch (`DEFAULT_LIGHT`/`DEFAULT_DARK`/`DARK_BLUE`)
  with derived borders, the per-screen theme option, `favorite_colors.json` persistence of
  picker swatches, and the profile/Plus colour surfaces.

Smallest complete delta: add a `THEMES` int table (3 palettes × panel/inset/border values
from §3) and a `themeIndex` selected in Settings, route every panel fill through accessor
methods instead of the constants, and keep the current palette as the default.

### 9.2 Launcher (`theme.rs`)

Current state `[LOCAL]` `crates\ojbs-launch\src\gui\theme.rs`: one flat dark palette as
`COLORREF` constants (`BG #14151C`, `PANEL #0E0F15`, `RAISED #1C1D25`, `HOVER #262833`,
`BORDER #2C2E3A`, `ACCENT #1FC7FF`, …) plus DIP metrics. There is no `Theme` struct and no
runtime switching; `app.rs`, `render.rs` and `win32.rs` read the constants directly (100+
references) `[LOCAL]`. Lunar's equivalent menu palette is the three-value `GuiTheme`, so the
delta is: introduce a `Theme` struct carrying the 9 derived colours per palette, keep the
current constants as the default instance, and add a settings row that cycles it.

### 9.3 Fonts

`[LOCAL]` The launcher registers **DM Sans** (`lunar_assets::UI_FONT_FACE = "DM Sans"`, files
`ui/assets/DMSans-{Regular,Medium,SemiBold,Bold}.ttf` via `AddFontResourceExW(FR_PRIVATE)`),
falling back to Segoe UI; `FontRole` sizes are 13/13/11/11/18/22/32/12/10 DIP. The Lunar
Roboto/Raleway TTFs and the emoji font are present in `$LUI\fonts`/`$LGUI\fonts` but are not
consumed by the GDI path. Delta: map `FontRole` to Lunar's real faces (Raleway 22 for brand,
Roboto medium/light for body) once the TTFs are registered.

### 9.4 Main-menu themes / launcher config

`[LOCAL]` `$LCFG` has no theme key (only `general.json` `mainMenuMuted`/`background` and
`launcher.json` settings), and the launcher has no seasonal predicate or panorama switcher
today (doc 65 §7 rates it L, palette only). The 59 background PNGs are already in `$LUI`, so
the missing work is code: theme table + date predicate + splash/panorama picker persisted in a
`main_menu_theme_manager.json`-shaped file.

---

## 10. Build order (top 6)

| # | Item | Size | Why |
|---|---|---|---|
| 1 | `Theme` struct in `crates/ojbs-launch/src/gui/theme.rs` with the 3 `GuiTheme` palettes (derived borders) and the current palette as default | **S** | Pure data refactor; unblocks every other theming task without touching layout |
| 2 | `OjbsScreen` theme switch: 3-palette table + Settings row, constants routed through accessors | **S** | Closes the biggest parity gap (no theme concept) with a bounded diff |
| 3 | Chroma engine sharing: WAVE/SHIFT hue math from `Gui2Extension` in both launcher and helper picker, with speed 1..100 default 40 | **M** | The helper already has the UI and constants; only the shared formula is missing |
| 4 | Main-menu theme table + seasonal predicate + splash/panorama selection from `$LUI\backgrounds`, persisted like `main_menu_theme_manager.json` | **M** | Assets are complete; needs the date windows ported (and refreshed, they are 2025/2026) |
| 5 | Global accent `hudLayoutColor` wired to the logo tint and HUD editor guide, plus `ProfileColor` parsing for the profile rail | **M** | One option drives several surfaces; matches Lunar's field51 usage |
| 6 | Full theme picker parity: `themes[]` payload, `additions`, picker sounds, balloon high score, wrapped `year` | **L** | Web-UI behaviour; only worth it once 1–5 land |
