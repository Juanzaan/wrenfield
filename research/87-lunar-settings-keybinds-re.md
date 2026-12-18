# 87 - Lunar settings pages, keybind system and vanilla options integration

Read-only reverse engineering. Sources on this machine:

| Alias | Artifact |
|---|---|
| `$REV` | `%TEMP%\swarm\web\Lunar-Client-Reversal` - decompiled Lunar client, 9,391 `.java` files under `src/main` + `src/reference` |
| `$JAR` | `%TEMP%\lunar-re` - installed jar classes decompiled with Vineflower (`%TEMP%\lunar-tools\vineflower.jar`, JDK 21) |
| `$CFG` | `crates/ojbs-launch/assets/lunar-config` - private-use copy of Lunar's settings tree (`MANIFEST.txt` has size + SHA-1 per file) |
| `$OURS` | `java/ojbs-helper` and `crates/ojbs-*` in this repo |

Tags: **[LOCAL]** read directly from one of the artifacts above; **[INFERRED]** deduced from
bytecode shape, call sites or JSON; **[PRIOR n]** already covered by `research/n`.
Note on names: `$REV` class names are decompiler aliases (`ThreadModuleDump63`,
`Framework7Extension`, ...), not Lunar's real identifiers; packages are real. `$JAR` turned out
to contain the public API and libraries only - no settings/keybind client classes - so every
client-side claim below comes from `$REV`.

---

## 1. The `SettingsPage` enum - full inventory

`$REV/src/main/java/com/moonsworth/lunar/client/config/option/SettingsPage.java` **[LOCAL]**

```java
public enum SettingsPage {
   GENERAL("generalOptions", PhosphorIconLegacy.PI_SETTINGS02_SOLID),
   COLOR("colorOptions", PhosphorIconLegacy.PI_COLOR_PALETTE_SOLID),
   SETTINGS("settings", PhosphorIconLegacy.PI_SETTINGS02_SOLID),
   CONTROLS("controls", PhosphorIconLegacy.PI_KEYBOARD_WIRELESS_SOLID),
   OTHER("otherOptions", PhosphorIconLegacy.PI_SETTINGS02_SOLID),
   HUD("hudOptions", PhosphorIconLegacy.PI_MONITOR01_SOLID),
   RENDER("renderOptions", PhosphorIconLegacy.PI_CAMERA_DEFAULT_SOLID),
   AUDIO("audioOptions", PhosphorIconLegacy.PI_SPEAKER_ON_SOLID),
   STOPWATCHES("stopwatches", PhosphorIconLegacy.PI_TIMER_DEFAULT_SOLID),
   TIMERS("timers", PhosphorIconLegacy.PI_TIMER_DEFAULT_SOLID),
   INVENTORY("inventory", PhosphorIconLegacy.PI_BAG_SACK_POUCH_SOLID),
   CHAT("chat", PhosphorIconLegacy.PI_CHAT_DEFAULT_SOLID),
   DUNGEONS("dungeons", PhosphorIconLegacy.PI_DANGER_SKULL_SOLID),
   FARMING("farming", PhosphorIconLegacy.PI_AC_LEAF_SOLID),
   MINING("mining", PhosphorIconLegacy.PI_DIAMOND_COMPONENT_SOLID),
   FISHING("fishing", PhosphorIconLegacy.PI_WATER_DOUBLE_DROPLET_SOLID),
   SLAYER("slayer", PhosphorIconLegacy.PI_DANGER_SKULL_SOLID),
   CRIMSON_ISLE("crimsonIsle", PhosphorIconLegacy.PI_FIRE_DEFAULT_SOLID),
   END("end", PhosphorIconLegacy.PI_EYE_ON_SOLID),
   FORAGING("foraging", PhosphorIconLegacy.PI_CAMP_FIRE_SOLID),
   TAB_WIDGETS("tabWidgetsOptions", PhosphorIconLegacy.PI_REPEAT_RECTANGULAR_SOLID),
   EVENT("eventOptions", PhosphorIconLegacy.PI_CALENDAR_CHECK_SOLID),
   LOTUS_ATOLL("lotusAtoll", PhosphorIconLegacy.PI_BEACH_UMBRELLA_SOLID),
   SPIDERS_DEN("spidersDen", PhosphorIconLegacy.PI_BUG_SOLID),
   SKILLS("skills", PhosphorIconLegacy.PI_TOOLS_SOLID),
   ITEMS("items", PhosphorIconLegacy.PI_SHIELD_SOLID);
   private final String name; private final PhosphorIconLegacy icon;
}
```
26 values, constructor `(lang id, Phosphor icon)`; `getName()` returns the lang id and is
`@Subst("generalOptions")` - i.e. it is an I18n key under `settings`, not a display string.
`getIcon()` returns the stroke icon drawn in the category rail.

### 1.1 What the enum actually is

`research/65` §4.1 calls it "26-page SettingsPage enum". That is only half true. It is the
**shared category taxonomy** used by two systems:

1. **Settings tree section ids.** `GeneralSettings` files its main block under
   `SettingsPage.GENERAL`; `PerformanceSettings` does the same in its own scope;
   `LoadingStageImpl` (Rewind) files under `GENERAL` and `CONTROLS`; each mod files its
   sections under `SettingsPage.GENERAL / COLOR / HUD / CONTROLS / <game category>`
   (`CategorizedSettingsBuilder.method4(page, consumer)`).
2. **Mod categories.** Every mod declares `ModCategories.method2(SettingsPage.X)` or
   `method3(page...)` in its constructor (`ModCategories` is a 17-line interface over
   `ModCategorySet`). The mods tab and per-mod settings use these to group mods.

The **global Settings tab rail is not 26 pages**. It is three chips - GENERAL /
PERFORMANCE / CONTROLS - from the three `SettingsContainer`s registered in
`SettingsManager.method4()` (`$REV/.../client/config/SettingsManager.java`) **[LOCAL]**:

```java
this.method5().method3("general", this.field2);
this.method5().method3("performance", this.field3);
this.method5().method3("controls", this.field4);
```

`research/35` §1 lists a 29-value cousin enum (`...BEHAVIORS, TOGGLES, ... NOTES`) from the
older obfuscated tree. The current tree has 26 and no `BEHAVIORS`, `TOGGLES` or `NOTES`
**[LOCAL]** - treat 35's extra three as removed/renamed in this build.

### 1.2 Per-page inventory (measured)

Counts are `SettingsPage.X` references across `$REV/src` (matches), with distinct owning
classes and examples from a scripted scan of every `.java` file **[LOCAL]**.

| Page (lang id) | Icon | Refs | Owners | What it controls / example owners |
|---|---|---:|---:|---|
| GENERAL `generalOptions` | settings | 144 | 137 | Catch-all client page and the default section for mods: `GeneralSettings`, `PerformanceSettings`, `CoordinatesChildHudModImpl2`, `PvpInfoStatHud` |
| COLOR `colorOptions` | palette | 59 | 59 | Per-mod colour groups: `CoordinatesBiomeChildMod`, `Cooldowns`, `PvpInfoStatHud` |
| DUNGEONS `dungeons` | skull | 47 | 47 | SkyBlock dungeon mods: `BettermapHud`, `SkyblockChestProfit`, `SkyblockTerminalSolvers` |
| HUD `hudOptions` | monitor | 21 | 20 | HUD element display/layout: `ArmorStatusElementChildMod`, `PotionEffects`, `SkyblockArrowPoisonHud` |
| MINING `mining` | diamond | 19 | 19 | `SkyblockCompletedCommissions`, `SkyblockCrystalHollowsMap`, `SkyblockFossilExcavationSolver` |
| FARMING `farming` | leaf | 18 | 18 | `SkyblockComposterHud`, `SkyblockCropTrackerHud`, `SkyblockVisitorHud` |
| ITEMS `items` | shield | 15 | 15 | `SkyblockArmorDyeColor`, `SkyblockEnchantDisplay`, `SkyblockStackingEnchants` |
| FISHING `fishing` | droplet | 13 | 13 | `SkyblockFishingBaitHud`, `SkyblockFishingCircleOverlay`, `SkyblockFishingHotspotLocator` |
| SETTINGS `settings` | settings | 13 | 13 | Generic per-mod settings for simple HUD mods: `Debug`, `Clock`, `Cps`, `DayCounter`, `Memory` |
| INVENTORY `inventory` | bag | 11 | 11 | `SkyblockBitsShopHelper`, `SkyblockCroesusChests`, `SkyblockWardrobeHotkeys` |
| EVENT `eventOptions` | calendar | 10 | 10 | `SkyblockBurrowLocating`, `SkyblockChocolateFactory`, `SkyblockDianaMobHud` |
| FORAGING `foraging` | campfire | 9 | 9 | `SkyblockCaughtCrittersHud`, `SkyblockForagingBeaconSolver`, `SkyblockLassoHelper` |
| SLAYER `slayer` | skull | 7 | 7 | `SkyblockBlazeSlayer`, `SkyblockBossTimer`, `SkyblockEndermanSlayer` |
| CHAT `chat` | chat | 7 | 7 | `SkyblockAutoCopyRareDrops`, `SkyblockChatCommands`, `SkyblockChatWaypoints` |
| CRIMSON_ISLE `crimsonIsle` | fire | 7 | 7 | `SkyblockChestProfit`, `SkyblockGravityWellWaypoints`, `SkyblockKuudra` |
| TIMERS `timers` | timer | 6 | 6 | `StopwatchTimer`, `SkyblockDungeonTimer`, `SkyblockStormHud` |
| RENDER `renderOptions` | camera | 6 | 6 | `LightOverlay`, `SkyblockHideFallingBlocks`, `SkyblockHideFarEntities` |
| SKILLS `skills` | tools | 5 | 5 | `SkyblockSkillGlobeHud`, `SkyblockSkillProgressBarHud`, `SkyblockSkillXpTrackerHud` |
| LOTUS_ATOLL `lotusAtoll` | umbrella | 4 | 4 | `SkyblockFishingCircleOverlay`, `SkyblockHideLotusfishNametag`, `SkyblockLilyPadHelper` |
| CONTROLS `controls` | keyboard | 4 | 4 | Controls page, `Waypoints`, `Radio`, `SkyblockStorageHoverPreview` |
| OTHER `otherOptions` | settings | 3 | 3 | `OverlayMod`, `OverlayTotemAnimation` |
| AUDIO `audioOptions` | speaker | 2 | 2 | `KnockbackTrainer`, `Radio` |
| END `end` | eye | 2 | 2 | `SkyblockEndNodeHighlight` |
| SPIDERS_DEN `spidersDen` | bug | 2 | 2 | `SkyblockSpiderDenRainHud` |
| TAB_WIDGETS `tabWidgetsOptions` | repeat | 2 | 2 | `SkyBlockTabWidgetHud` |
| STOPWATCHES `stopwatches` | timer | 1 | 1 | `StopwatchCounter` |

There is no page-level icon or title registry beyond this enum: a page exists when a
`SettingsPage` value is used as a section id, and the section's icon/title come from
`CategorizedSettingsBuilder.method4` calling `method2(page.getName(), page.getIcon(), ...)`
**[LOCAL]**.

---

## 2. Settings screens: architecture and exact geometry

### 2.1 The 492x303 host

`$REV/src/reference/java/com/moonsworth/lunar/client/ui/menu/FeatureSettingsScreen.java` **[LOCAL]**

```java
public class FeatureSettingsScreen extends com.moonsworth.lunar.client.ui.LcuiScreen {
   private ModMenuWidget field19;
   @Override protected List<GuiWidget> method25() {
      return ImmutableList.of(this.field19 = new ModMenuWidget(this, null));
   }
   @Override public void init() {
      float var1 = 492.0F; float var2 = 303.0F;
      this.field19.method2(this.method22() / 2.0F - var1 / 2.0F,
                           this.method23() / 2.0F - var2 / 2.0F, var1, var2);
   }
   @Override public void close() {
      if (this.field19.method17() instanceof ModSearchWidget)
         ThreadModuleDump63.method4().method40().OHOOCIIHRRIRCHOIIHHROORHIOIORC();
      if (this.field19 != null) this.field19.close();
   }
   @Override public String getLanguagePath() { return super.getLanguagePath() + ".settings"; }
}
```

One widget, centred, reference size **492 x 303**. This is the same number `research/52` §3.1
found (`root.layout(sw/2 - 246, sh/2 - 151.5, 492, 303)`), so the geometry is confirmed twice.

### 2.2 Shell `ModMenuWidget` - exact draw constants

`$REV/.../client/ui/menu/ModMenuWidget.java`, `method3` and `method2` **[LOCAL]**. Java colour
ints converted to ARGB.

```java
LcuiScreen.method56(r, x - 1, y,          width + 2, height,     4.0F, 1612586526);  // 0x601E1E1E outer
LcuiScreen.method56(r, x,     y + 1,      width,     height - 2, 3.25F, 1075715614); // 0x401E1E1E inner
LcuiScreen.method117(r, x,    y + 1,      width,     height - 2, 5.0F, -1306912744); // 0xB21A1818 outline
LcuiScreen.method106(r, x,    y + 1,      width,     32.0F,      5.0F, 905969664);   // 0x36000000 header
LcuiScreen.method94(r, x,     y + 32.5F,  width,     0.5F,             553648127);   // 0x20FFFFFF divider
LcuiScreen.method101(r, x, y + height - 20, 105, 19, 7.0F, 536870912, false, true, true, false); // footer
LcuiScreen.method101(r, x, y + 42, 105, height - 70, 8.0F, 536870912, false, true, false, true); // rail
```

| Element | Geometry |
|---|---|
| Panel | 492 x 303, radius 4 outer / 3.25 inner, border radius 5 |
| Header | 32 high, radius 5 top, divider 0.5 px at y+32.5 |
| Tabs | centred at y+8, 16 high, width `font(text)+16`, 8 px gaps |
| Close | 16 x 16 at `(w-24, 8)` |
| Profile rail | `(0, y+42, 105, h-70)` radius 8 |
| Rail footer | `(0, y+h-20, 105, 19)` radius 7 |
| Content | `(x+110, y+42.5, w-115, h-48)` |
| Profile rows | start y+43, pitch 16, row 14 high; icon 8x8 at x+2, label x+12, pencil 8x8 hit x+95..x+104 |
| Footer buttons | `editHudLayout` 88x11 at (8, h-15.5); `saveNewProfile` 94x12 at (5, h-46); `profileSharingMenu` 94x12 at (5, h-60); `importProfile` 94x12 at (5, h-74) |

Tab labels are created as `EditableLabelWidget(this, "mods" / "settings" / "waypoints" / "staff")`;
`staff` is added only when a staff mod is enabled (`ModMenuWidget` constructor) **[LOCAL]**.
Widget behaviour and tab state are the same menu described in `research/42` **[PRIOR 42]**.
The settings tab is opened by `FeatureSettingsWidget`; the waypoints tab opens the WebOSR UI
instead of a Java page (`research/52` §3.2) **[PRIOR 52]**.

### 2.3 Global pages and per-mod pages

- `SettingsManager` builds three `SettingsContainer`s - `GeneralSettings`,
  `PerformanceSettings`, `ControlsSettings` - and persists each as its own file:
  `general.json`, `performance.json`, `controls.json` (`method5()` returns the file name;
  `SettingsContainer.method6()` resolves `settings/game/<profile>/<name>`).
- `SettingsContainer.method10(SettingsTreeAssembler)` builds the tree; sections are
  `SettingsSectionImpl` objects created by `CategorizedSettingsBuilder.method4(SettingsPage,
  Consumer)`; option leaves are `ClientOption`s with traits (`OptionTraits`: `badges`,
  `is_global`, `number_rules`, `feature_link`, `lang_id`, `data_provider`, ...).
- Per-mod pages: `FeatureSettingsWidget.method2()` walks the mod's `Framework5` option
  container, creates one `OptionWidget` per option, then for every
  `SettingsPage -> List<Framework7Extension>` entry from the mod's `AlertExtension` it either
  appends the mods into an existing `ListOptionRowWidget` whose option id equals the page
  name, or inserts a new `ListOptionRowWidget(LabelOption(page.getName()))` header at the
  position of an existing `SpacerWidget` with the same id **[LOCAL]**.
- The JSON tree is rendered by the WebOSR React bundle (`option-container.js`,
  `bridge-option-renderer.js`, `window.js`), not by Java widgets; Java only builds and
  serialises the tree (`research/35` §1) **[PRIOR 35]**.

### 2.4 Option inventory of the three global pages

Counts from field declarations in `$REV` **[LOCAL]**; per-field defaults/ranges are the
literal builder values, cross-checked against `research/35` §3 **[PRIOR 35]**. Counted as
option-typed fields / `OptionFactory` call sites (inline options included).

| Page | File | Option fields | Sections |
|---|---|---:|---|
| General `GeneralSettings` | `general.json` | 73 / 84 | main, `hudOptions`, `notificationOptions`, `reminders`, `resourcePackOptions`, `modOptions`, `cosmeticOptions`, `emoteOptions`, `sprayOptions`, `interfaceOptions`, `privacyOptions`, `serverSafetySettings`, `globalColorOptions`, `globalBackgroundOptions`, `globalBooleanOptions` |
| Performance `PerformanceSettings` | `performance.json` | 20 / 20 | `turboOptions`, main, `entityOptions` |
| Controls `ControlsSettings` | `controls.json` | 25 / 25 | main, `emoteKeys`, `sprayKeys`, plus one section per `drmbgffdrptjle` keybind-category provider |

`research/35` §3 counted 67 + 12 inline for General and 26 for Performance; the difference is
a build/version gap, not a contradiction of the section list **[INFERRED]**. Two values in 35
are wrong for this build and are corrected from code here: `uiScrollSpeed` is `32` (range
`1..100`), not `100 (1..300)`, and `lunarSoundsVolume` is a float `1.0 (0..1)`, not an int
`100 (0..100)` (`GeneralSettings.java` lines 232-241) **[LOCAL]**. 35's global
`roundedCorners` is an ArmorStatus HUD option in this build (`Armorstatus.java:120`), not a
General option.

Representative options with exact type/default/range:

| Page | Option | Type | Default | Range / step |
|---|---|---|---|---|
| General | `advancedMode` | toggle | false | - |
| General | `rawMouseInput` | toggle | platform (JSON: true) | - |
| General | `autoReconnectDelay` | int | 5 | 5..60 |
| General | `autoReconnectMaxAttempts` | int | 3 | 1..10 |
| General | `lunarSoundsVolume` | float | 1.0 | 0..1 |
| General | `sneakAnimationSpeed` | float | 1.0 | 0..2 |
| General | `uiScrollSpeed` | int | 32 | 1..100 |
| General | `mainMenuStyle` | enum | LUNAR | - |
| General | `useMinecraftScale` | enum | AUTO | - |
| General | `popupLocation` | enum | TOP_RIGHT | - |
| General | `backgroundHeight` | int | 18 | 10..24 |
| General | `backgroundWidth` | int | 56 | 40..72 |
| General | `borderThickness` | float | 0.5 | 0.5..3 |
| General | `backgroundColor` | colour | 1862270976 (`0x6F000000`) | ARGB |
| General | `background` / `brackets` / `textShadow` | toggle | true | - |
| General | `border` | toggle | false | - |
| Performance | `limitFps` | int | 30 | 15..300 |
| Performance | `menuFpsLimit` | int | 120 | 30..500 |
| Performance | `entities` / `tileEntities` | int | 48 | 16..256 |
| Performance | `terrainAtlasMinLod` | double | 0.0 | 0..4 |
| Performance | `lazyChunkLoading` | enum | MEDIUM | - |
| Performance | `webUiSamples` | enum | OFF | - |
| Controls | `modMenu` | keybind (MC) | `KEY_RSHIFT` | - |
| Controls | `waypointsKeybind` | keybind (MC) | `KEY_M` | - |
| Controls | `emoteWheelKeybind` | keybind (MC) | `KEY_B` | - |
| Controls | `sprayWheelKeybind` | keybind (MC) | `KEY_Y` | - |
| Controls | `dropStack` | modifier keybind | `KEY_LCONTROL` | no value key, no clash |
| Controls | `friendMenuKey` | modifier keybind | SHIFT + TAB | - |
| Controls | `sprayAlwaysSnap` | toggle | true | - |

Live JSON overrides in `$CFG` differ from code defaults where the install has user edits
**[LOCAL]**: `$CFG/game/Default/controls.json` is
`{"version":44,"coreVersion":4,"addWaypoint":"KEY_NONE","waypointsKeybind":"KEY_NONE"}`
(code default for `waypointsKeybind` is `KEY_M`; `addWaypoint` is not in `ControlsSettings`).
`general.json` is
`{"version":44,"coreVersion":4,"mainMenuMuted":false,"pollingRateWarning":false,"rawMouseInput":true,"background":false,"apolloButtonCommandWhitelist":["astralmc.cc /fc","astralmc.cc *"]}`.
`performance.json` has no overrides. The full 67+ option table is `research/35` §3.

### 2.5 Option types

The 42 `OptionFactory` methods, their runtime classes, driver types, defaults, widget and
JSON shape are already tabulated in `research/69` §1 **[PRIOR 69]**. The keybind-relevant
ones:

| # | Builder | Runtime | Driver | Default | Widget |
|---|---|---|---|---|---|
| 17 | `SimpleKeybindOption.Data` | `SimpleKeybindOption extends AbstractKeybindOption<KeyCode>` | `KEYBIND` | `KEY_NONE` | `KeybindResetWidget` |
| 18 | `ModifierKeybindOption.Data` | `ModifierKeybindOption extends AbstractKeybindOption<KeyCombo>` | `KEYBIND` | `KeyCombo(KEY_NONE)` | `KeybindToggleWidget` |
| 16 | `AutoTextHotkeyOption.Data` | `AutoTextHotkeyOption` | `KEYBIND` | unset | `KeybindCaptureWidget` |

---

## 3. Keybind system

### 3.1 Two option shapes, two value models

`AbstractKeybindOption<T>` (`$REV/.../config/option/AbstractKeybindOption.java`) **[LOCAL]**
holds everything common:

```java
private final Set<KeyBindingClashEntry> keyBindingClashes = new HashSet<>(0);
private final boolean disabledInGui;      // suppressed while any screen is open
private final boolean ignoreRecentKeyPress;
private long lastPressTime;
private boolean down;
private int holdThreshold = 200;           // ms
private final List<Runnable> pressActions = new ArrayList<>();
private final List<BooleanConsumer> holdListeners = new ArrayList<>();
public abstract boolean isKeyDown();
public abstract boolean method7();         // modifiers actually held?
public abstract KeyCode method8();         // the value key
public boolean isUnique() { return keyBindingClashes == null || keyBindingClashes.size() <= 1; }
```

`SimpleKeybindOption extends AbstractKeybindOption<KeyCode>` adds
`HashBiMap<SimpleKeybindOption, MixinHelper_15> keybindRegistry` (option <-> real Minecraft
`KeyBinding`), a `category` defaulting to `"Lunar Client"`, `showInControls` and
`ignoreClashing` flags, and lazily creates the MC binding on first assignment
(`Bridge.method8().method12(getName(), Bridge.method18().method4(getValue()), category, showInControls)`)
**[LOCAL]**.

`ModifierKeybindOption extends AbstractKeybindOption<KeyCombo>` keeps a static
`Set<ModifierKeybindOption> field15` and one extra flag `field16` (participates in clash
detection; `.method11()` turns it off). Its `isKeyDown()` requires every recorded modifier to
be physically down **and** the value key down, and `method17()` renders
`"CTRL + " / "ALT + " / "SHIFT + " + key.getName()` **[LOCAL]**.

Value model (`KeyCombo`, mirrored by `KeyBind`):

```java
public static final Codec<KeyCombo> field1 = RecordCodecBuilder.create(var0 -> var0.group(
      Codec.BOOL.optionalFieldOf("alt", false).forGetter(KeyCombo::method5),
      Codec.BOOL.optionalFieldOf("shift", false).forGetter(KeyCombo::method6),
      Codec.BOOL.optionalFieldOf("control", false).forGetter(KeyCombo::method7),
      Nameplate.method25(KeyCode::values).fieldOf("value").forGetter(KeyCombo::method8)
   ).apply(var0, KeyCombo::new));
```

Read order is **alt, shift, control, value**; the display order is **CTRL, ALT, SHIFT, key**
**[LOCAL]**. `equals`/`hashCode` use all four components. `KeyBind` is the identical record
with a different `KeyCode` codec (`ExtraCodecs.method25`).

`KeyCode` is a 257-line enum of `(vk)` constants: `KEY_NONE(0)`, letters/digits as ASCII,
`KEY_*` for every keyboard key, and `KEY_MOUSE1..16`; `fromMouseButton(n)` maps 0..15 to
`KEY_MOUSE(n+1)` and `isMouse()` tests the prefix **[LOCAL]**
(`$REV/src/main/java/com/moonsworth/lunar/bridge/KeyCode.java`).

### 3.2 How binds are registered

**(a) Per module, automatically.** Every `AbstractFeature` gets one toggle keybind in
`method5()` `$REV/.../framework/mod/AbstractFeature.java` **[LOCAL]**:

```java
if (!this.method2(Framework.field16) && var1 != null && var1.method4()
    && this.method3(Framework.field6).flatMap(ModEnabledState::method1).isPresent()) {
   this.method5(Framework.field21, var1x -> new FeatureToggleKeybind(this));
}
```

`FeatureToggleKeybind` builds the option id as
`CaseFormat.UPPER_UNDERSCORE.to(LOWER_CAMEL, modId) + "ToggleKeybind"` (e.g. `zoomToggleKeybind`),
default `KEY_NONE`, label `toggleKeybindName`, and on press toggles the mod (or shows the
server's allowed/disallowed mod message when the server restricts it)
`$REV/.../framework/mod/FeatureToggleKeybind.java` **[LOCAL]**. It registers itself into the
mod's settings page through `OptionRegistrant.method1(RootSettingsAssembler)`.

**(b) Per HUD element.** HUD elements are features too: `ArmorStatusElementChildMod extends
AbstractFeature` **[LOCAL]**, so each enabled HUD child gets its own `<id>ToggleKeybind`
inside the parent mod's option tree and is persisted in the parent's `mods/<MOD>.json`.
There is no separate HUD keybind registry; the HUD editor adds position/keybind rows to the
same option list (`research/52` §3.4: keybind icon at `x+w-18`, reset position at `-18`, both
14x14 in the detail header). The HUD element record and its per-element options are
`research/12` §1.1 **[PRIOR 12]**.

**(c) Global controls page.** `ControlsSettings` creates 5 `SimpleKeybindOption`s
(`modMenu`, `waypointsKeybind`, `emoteWheelKeybind`, `sprayWheelKeybind`,
`spraySnapKeybind`) and 20 `ModifierKeybindOption`s (8 emote, 8 spray, remove-spray,
drop-stack, friend-menu) **[LOCAL]**. `modMenu` is `showInControls`, so it appears in the
vanilla Controls list, and its press action opens the HUD editor.

**(d) Vanilla `KeyBinding` interop.** `SimpleKeybindOption` owns a real `KeyBinding`
registered under the option's category; `SimpleKeybindOption.keybindRegistry` is the
`HashBiMap` both sides use to find each other. `KeyBindingMixin` (`@Mixin(KeyBinding.class)`)
adds `lunar$clashesWith` and `lunar$siblingName`, implements `bridge$getClashesWith()`
(returns empty when `size() <= 1`), `bridge$setClashesWith(Set<KeyBindingEntry>)` (removes
self/sibling by id), and a `setKeyCode` tail hook that writes the new key back into the
matching `SimpleKeybindOption` then refreshes clashes **[LOCAL]**.

`KeyBindingOrder` (`$REV/.../client/config/KeyBindingOrder.java`) keeps a static list of
Lunar bindings and reorders the vanilla array so they sort last:

```java
public static KeyBindingBridge[] method1(KeyBindingBridge[] items0) {
   ArrayList list1 = Lists.newArrayList(items0);
   list1.removeAll(field1);
   list1.addAll(field1);
   return list1.toArray(new KeyBindingBridge[0]);
}
```
No call site survives in the decompiled tree **[INFERRED]** the bridge calls it around
`GameSettings.keyBindings` reconstruction.

**(e) Categories.** Default category string is `"Lunar Client"`; a mod can override it with
its own category (`SimpleKeybindOption.method3(Framework7Loader)`), and keybind-category
providers implement `order()`/`greawpfkshqvjy()` and are loaded with `@AutoService`
(`mod-name-tag` order 0, `mod-waypoint` order 1) (`research/35` §1/§3) **[PRIOR 35]**.

### 3.2.1 Hiding disabled mod categories from the vanilla Controls screen

`GuiKeyBindingListMixin` overwrites `getListEntry`/`getSize` with a cached filtered list
**[LOCAL]**:

```java
List list1 = Ref.method4().method40().method10();          // disabled mod categories
if (!list1.equals(this.lunar$cachedDisabledMods)) {
   IGuiListEntry[] items2 = Arrays.copyOf(this.listEntries, this.listEntries.length);
   Collections.reverse(Arrays.asList(items2));
   MutableBoolean mutableboolean3 = new MutableBoolean(false);
   this.lunar$cachedListEntries = Arrays.stream(items2).filter(arg2x -> {
      if (arg2x instanceof KeyEntry keyentry3x) {
         KeyBindingBridge mixinhelper_154 = ... keyentry3x.keybinding ...;
         SimpleKeybindOption opt = (SimpleKeybindOption) SimpleKeybindOption.keybindRegistry.inverse().get(mixinhelper_154);
         if (opt != null && opt.isHidden()) return false;
         String text6 = mixinhelper_154.bridge$getCategory();
         if (list1.contains(text6)) return false;
         mutableboolean3.setValue(true);
      } else if (arg2x instanceof CategoryEntry) {
         if (!mutableboolean3.getValue()) return false;
         mutableboolean3.setValue(false);
      }
      return true;
   }).toArray(IGuiListEntry[]::new);
   Collections.reverse(Arrays.asList(this.lunar$cachedListEntries));
}
```

`KeyBindingModMixin` does the other half: it wraps `IntHashMap.addKey` in
`resetKeyBindingArrayAndHash` so a Lunar bind is skipped while its option is registered
(`method17() == true`) or its category is disabled, and it cancels `setKeyBindState` for keys
whose category belongs to a disabled mod **[LOCAL]**.

### 3.3 Capture UI and state machine

Java widget (`KeybindResetWidget` for single keys, `KeybindToggleWidget` for combos)
**[LOCAL]**:

| Thing | Constant |
|---|---|
| Value chip | 70 x 12 at `(x+w-82, y+2)` |
| Reset button | 8 x 8 at `(x+w-9, y+3)`, only when `!option.isDefault()` |
| Row height | 14 (0 when hidden) |
| Label colour | `-4079426` = `0xFFC1C0BE` |
| Chip text normal | `-4275267` = `0xFFBEC3BD` |
| Chip text clash | `-2538942` = `0xFFD94242` |
| Capture text | `"?"` while armed |
| Clash tooltip | 14 high, radius 4, fill `-1879048192` = `0x90000000`, text white at +12.5/+9, width `fontWidth+10` |

Capture rules:
- Click the chip: arm (`field18 = !field18`, chip shows `?`).
- `Esc` while armed: set the bind to `KEY_NONE` (clear) and disarm.
- Left click while armed: clear to `KEY_NONE`.
- Mouse buttons 2..5 while armed: `KeyCode.valueOf("KEY_MOUSE" + (button + 1))`.
- Any other key while armed: build `KeyCombo(alt, shift, ctrl, key)` from the currently held
  modifiers (`Bridge.method18().method1(KEY_LMENU/LSHIFT)` and `LcuiScreen.isCtrlKeyDown()`).
- `KeybindCaptureWidget` (auto-text hotkeys) adds: F-key-as-modifier commit-on-release,
  a deny button (the `deny-16x16.png` icon), a lock icon (`padlock-16x16.png`) with tooltip
  `hotkeyBtnLocked`, and a command field at `(x+w-235, y+2, 140, 12)` **[LOCAL]**.

Web UI chip (`assets/index.css` / `option-container.js`) **[PRIOR 35]**: `min-width: 200px`,
padding `8px 12px`, gap 4, radius 8, icon 18x18; modifier chips plus a `+` divider; `?` while
capturing; normal `background: space-alpha-3`, text `space-11`; hover/editing `space-5` /
`space-12`; conflict `redstone-alpha-3` / `redstone-11`. Badges are 13x13 pills: `ADVANCED`
(shield) and `DUPLICATE_KEY` (alert triangle, tooltip "This key is assigned to another
setting...").

### 3.4 Conflict detection

`ThreadModuleDump63` (`$REV/.../client/util/ThreadModuleDump63.java`) owns it **[LOCAL]**:

```java
private static final Map<ThreadModuleDump63.Data, Set<KeyBindingClashEntry>> field3 = new HashMap<>();
private static final Map<Object, ThreadModuleDump63.Data> field4 = new HashMap<>();
private static final Set<AbstractKeybindOption<?>> field5 = new LinkedHashSet<>();
private static int field6;                                 // defer depth
private static final Map<String, String> field7 = new HashMap<>(); // id -> display name
```

- Clash key `Data` is `(KeyCode name, shift, alt, control)` for modifier binds and just
  `(KeyCode name)` for simple binds (`method29`). Vanilla/registered MC binds use
  `keyBinding.bridge$getKey().name()`.
- Entries are `KeyBindingClashEntry(id, KeyBindingOrigin, owner)` with
  `KeyBindingOrigin { MINECRAFT, LUNAR }` **[LOCAL]**. Lunar id = option id, display name =
  option name; MC id = untranslated key description, display = translated.
- `KEY_NONE` never clashes (`method19` line 201).
- Skipped: hidden options, options whose feature is disabled (`method30`), categories in the
  disabled-mod list (`method23`), `SimpleKeybindOption` with `ignoreClashing`,
  `ModifierKeybindOption` with `field16 == false`.
- Clash sets propagate to both sides: `AbstractKeybindOption.method6(set)` (returns true when
  changed, adds `ADVANCED` badge if not unique, refreshes `DUPLICATE_KEY`), and
  `KeyBinding.bridge$setClashesWith(set)`.
- Refresh is deferred by a depth counter: `method28(owner)` increments `field6`, recomputes,
  and `method22()` only flushes the badge updates when `--field6 <= 0`. A full pass
  (`method28(null)`) walks `ModifierKeybindOption.field15`, `SimpleKeybindOption.keybindRegistry`
  and `gameSettings.keyBindings`, then calls `Bridge.method8().method67()`.
- Assignment is **not** blocked by a clash; the UI only turns the chip red and shows the
  tooltip. `AbstractKeybindOption.Data.provide()` serialises them:
  `"clashesWith":[{"id":"<translated>","source":"LUNAR"|"MINECRAFT"}]` **[LOCAL]**.

### 3.5 Dispatch (press and hold)

`GuiRewindhandlers6Task` (same logic as `KeybindOptionListener`, different decompiled event
aliases) subscribes to `KeybindEvent` and `EventMouseButtonLegacy`, converts
mouse button n to `KEY_MOUSE(n+1)`, and for every registered `AbstractKeybindOption`
**[LOCAL]**:

```java
if (option.method8().equals(key)) {
   OptionFeatureLink link = option.method7(OptionTraits.field8);
   if (link == null || link.getFeature().isEnabled()) {
      if (!option.method11() || ThreadModuleDump63.method11() == null) {   // disabledInGui
         if (!option.method12() || !GuiRewindhandlers3.method4()) {         // ignoreRecentKeyPress
            if (option.isKeyDown() && option.method7() && down) {
               option.method11(System.currentTimeMillis());
               option.method12(true);
               for (Runnable r : option.method15()) r.run();                // pressActions
            } else if (option.isDown() && option.method7() && !down) {
               option.method12(false);
               if (System.currentTimeMillis() - option.method13() <= option.method14()) {
                  for (BooleanConsumer c : option.method16()) c.accept(true);  // short hold
                  return;
               }
               for (BooleanConsumer c : option.method16()) c.accept(false);    // long hold
            }
         }
      }
   }
}
```

`holdThreshold` is 200 ms. Options register in the constructor
(`GuiRewindhandlers6Task.method1(this)`), and `FeatureToggleKeybind` adds its toggle as a
press action (`this.field2.method3(this::method6)`) **[LOCAL]**.

### 3.6 Persistence format

| Scope | File | Shape |
|---|---|---|
| Global controls page | `settings/game/<profile>/controls.json` | flat `{optionId: "KEY_*"}` plus `version`, `coreVersion` |
| Emote/spray binds | `cosmetic-controls.json` | same flat map |
| Per-mod binds | `mods/<MOD_ID>.json` | `{"options": {"<optionId>": value, ...}, "version":44, "coreVersion":4}` |
| Global extras | `global_options.json` | `cycleModProfiles` modifier bind |
| Vanilla keys | `options.txt` + Lunar overlay `optionsLC.txt` | see §4 |

Rules from `AbstractOption.method1(JsonObject)` **[LOCAL]**:

```java
if (this.field5 != null && !Objects.equals(this.ICCOIHCHIRROOOHIOIHOCIIHHICCCI(), this.getDefaultValue())) {
   this.field5.encodeStart(JsonOps.INSTANCE, this.ICCOIHCHIRROOOHIOIHOCIIHHICCCI()) ...
} else if (var2 == null) {
   var3.remove(this.field4);
}
```

Only non-default values are written; loading a missing key restores the default
(`AbstractOption.load` line 302). A keybind option with children is written as
`{"<optionId>": {"value": ..., "<childId>": ...}}`.

Real files from `$CFG` **[LOCAL]**:

```json
// game/Default/mods/ZOOM.json
{"version":44,"coreVersion":4,"options":{"zoomKeybind":"KEY_LMENU"},"panelIndex":5}
// game/Default/mods/FREELOOK.json
{"version":44,"coreVersion":4,"options":{"freelook":"KEY_V"},"seen":true,"lastModified":1797010594223,"panelIndex":62}
// builtin-profiles/arena_pvp/controls.json  (legacy flat shape, pre-V1)
{"emoteWheelKeybind":"KEY_G","toggleChat":"KEY_H","toggleChatShift":false,
 "toggleChatControl":false,"toggleChatAlt":false,"addWaypoint":"KEY_NONE"}
```

The arena_pvp/UHC files read as the **V0 shape** **[INFERRED]**: a modifier bind stored as
the base key plus three booleans (`toggleChatShift/Control/Alt`). V1 stores the same thing as
the `KeyCombo` object `{alt, shift, control, value}`. The migration schema is `$CFG/conversion/V0toV1`:
`options.json` maps 888 legacy flat keys to current ids, with type suffixes
`_bl` 518, `_nr` 180, `_kblc` 78, `_hk` 51, `_kb` 13, plus enum/colour/mode/etc. **[LOCAL]**.
`enumValues.json` maps enum values (e.g. all 10 HUD `position` names), `features.json` maps
mod ids to feature ids.

Reset paths: `option.reset()` restores the default (the 8x8 reset button and the web
`reset(scope, id, featureId)` callback); `Esc` during capture is a separate **clear to
`KEY_NONE`**, not a reset **[LOCAL]**.

---

## 4. Vanilla options integration

Lunar does not replace vanilla option screens. It keeps 1.8.9's screens and patches
`GameSettings` + `KeyBinding`, adding data and guards. Evidence: `$REV/src/main/java/net/minecraft/client/gui`
still contains `GuiOptions`, `GuiVideoSettings`, `GuiControls`, `GuiKeyBindingList`,
`GuiScreenOptionsSounds`, `GuiLanguage`, `ScreenChatOptions`, `GuiScreenResourcePacks`,
`GuiMultiplayer` **[LOCAL]**.

| Vanilla surface | Lunar patch | Where |
|---|---|---|
| Root options | none in layout; `GuiOptions` opens the same screens | `net/minecraft/client/gui/GuiOptions.java`; `GuiOptionsMixin` only implements the bridge |
| Video settings | Lunar `videoOptions` array (graphics, render distance, AO, fps limit, anaglyph, bobbing, GUI scale, gamma, clouds, particles, fullscreen, vsync, mipmaps, block alternatives, VBO, entity shadows); shader/lighting guard before opening shaders | `GuiVideoSettings.java`; `GuiVideoSettingsMixin` |
| Controls | Lunar binds appended to `gameSettings.keyBindings`, disabled categories hidden, clash tooltip, reverse order | `GuiControls.java`, `GuiKeyBindingList.java`, `GuiKeyBindingListMixin`, `GuiControlsMixin` |
| Sounds | untouched | `GuiScreenOptionsSounds.java` (0 Lunar matches) |
| Language | untouched screen; `GuiLanguageMixin` only implements `GuiLanguageBridge` | `GuiLanguage.java`, `GuiLanguageMixin` |
| Chat options | untouched | `ScreenChatOptions.java` |
| Resource packs | Lunar-owned rewrite of the list screen: search field, "show incompatible", clear-glass/coloured-string options, RPGG icon | `GuiScreenResourcePacksMixin` (21 KB), `GuiResourcePackListMixin` |
| Server list | mixins add pinned-server handling, title hiding, move up/down guards, blocklist | `GuiMultiplayerMixin`, `GuiMultiplayerMixin2`, `GuiMultiplayerBlocklistMixin` |
| Snooper | untouched | `GuiSnooper.java` |

### 4.1 The `options.txt` overlay (`VanillaOptionsFile`)

This is the important one for parity. `GameSettingsMixin` redirects vanilla's own
`options.txt` load/save through a JSON overlay **[LOCAL]**:

```java
@Inject(method = "loadOptions", at = @At("HEAD"))
public void impl$beforeLoadOptions(CallbackInfo var1) {
   if (this.lunar$gammaOverridden) this.impl$swapSavedGamma();
   VanillaOptionsFile.method1(this.optionsFile.getParentFile());   // reads optionsLC.txt
}
@Redirect(method = "loadOptions",
   at = @At(target = "Lnet/minecraft/nbt/NBTTagCompound;getString(Ljava/lang/String;)Ljava/lang/String;", value = "INVOKE"))
public String impl$getString(NBTTagCompound var1, String var2) {
   return VanillaOptionsFile.method3(var2, new JsonPrimitive(var1.getString(var2))).getAsString();
}
@Redirect(method = "saveOptions", at = @At(target = "Ljava/io/PrintWriter;println(Ljava/lang/String;)V", value = "INVOKE"))
public void impl$saveSetting(PrintWriter var1, String var2) {
   VanillaOptionsFile.method5(var2);   // mirror into optionsLC JSON
   var1.println(var2);
}
@Inject(method = "saveOptions", at = @At("TAIL"))
public void impl$saveOptionsOverwrite(CallbackInfo var1) {
   ClientEventBus.method29().method12(OptionsSavedEvent.class, OptionsSavedEvent::new);
   VanillaOptionsFile.method2(this.optionsFile.getParentFile());  // writes optionsLC.txt
   ...
}
```

- `optionsLC.txt` is a JSON object next to `options.txt`; when a key exists there it wins
  over `options.txt`, then three migration passes run: `TypeCoercionMigration`,
  `KeyCodeOptionMigration` + `KeyNameOptionMigration`, `FovOptionMigration` **[LOCAL]**.
- The key-name tables (`VanillaOptionsFile` static block) map vanilla keys to
  `(lang name, KeyCode, legacy LWJGL index)`, e.g. `key.mouse.left -> KEY_MOUSE1, -100`,
  `key.keyboard.a -> KEY_A, 30`, `key.keyboard.left.shift -> KEY_LSHIFT, 42` **[LOCAL]**.
- `KeyCodeOptionMigration` converts numeric `key_*` values to names and clamps
  `maxFps 0 -> 60`, `chatOpacity >= 0.4`; `KeyNameOptionMigration` converts string names to
  the legacy index and clamps chat opacity the same way **[LOCAL]**.
- `maxFps` and `enableVsync` are intercepted before vanilla parses them and written
  straight into `limitFramerate` / `enableVsync` (`impl$loadOptions$split$v1_12` and the
  `split(":")` redirect), then re-emitted by the overlay on save **[LOCAL]**.
- Gamma override: `bridge$setGammaOverride(f)` stores the real gamma and applies the
  override; `bridge$removeGammaOverride()` restores it; load/save swap the saved value in and
  out so the override never persists to disk **[LOCAL]**.
- `GameSettingsDefaultsMixin`: `useVbo = true` at `loadOptions` HEAD, `EnumSet.allOf(
  EnumPlayerModelParts)` for model parts, and `saveOptions` is cancelled while Rewind is
  active **[LOCAL]**.

### 4.2 What ours should mirror

`$OURS` has no `GameSettings`/`KeyBinding` integration at all: `OjbsWorld.java` mentions
`GameSettings` only in a comment. The minimum parity set:
1. One `GameSettings` bridge with the same gamma-override discipline (so brightness toggles
   never overwrite the user's saved gamma).
2. A JSON overlay beside `options.txt` (same file name if importing a Lunar profile) with
   per-key precedence and the key-name table.
3. Registration of every module bind into `gameSettings.keyBindings` under a `Lunar`
   category, with the `HashBiMap`-style registry and the `resetKeyBindingArrayAndHash` filter.
4. Clash metadata on each `KeyBinding` (`clashesWith`, sibling name) so the vanilla controls
   list can draw Lunar's tooltip.
5. The `maxFps`/`vsync` split and the `chatOpacity` clamp during import.

---

## 5. Geometry and style - one-page reference

### 5.1 Java screens (GUI-scaled units)

| Surface | Constants |
|---|---|
| `FeatureSettingsScreen` | 492 x 303, centred |
| Shell | radius 4/3.25/5; header 32; divider 0.5 at y+32.5; rail 105 wide at y+42, h-70; content x+110, y+42.5, w-115, h-48 |
| Tabs | 16 high, `font+16` wide, 8 gap, centred at y+8; close 16x16 at (w-24, 8) |
| Detail pane | header 25 (radius 8 top), body radius 12 bottom, divider at y+24; option rows 20 pitch (14 for keybind rows); 15 px indent; halves `w/2` |
| Option search | 100 x 14 |
| Keybind widget | chip 70x12 at x+w-82; reset 8x8 at x+w-9; row 14 |
| Profile rail | rows 14 high, pitch 16 from y+43; pencil hit 9 px |

### 5.2 Web settings window (`assets/index.css`, `option-container.js`) [PRIOR 35]

900x700 default (small 475x700, min 375x300), sidebar 300 (300..350), content padding 24,
gap 24/16/12; half rows `calc(50% - 12px)`; page title 24/700; section 18/500 + 21x20
chevron; sidebar icon 16x16; toggle 40x20 track / 12 knob (`sm 32x16, lg 48x24`); slider
debounce 30 ms; keybind chip min 200, padding 8x12, radius 8, icon 18; badge 13x13;
scrollbar track 16 with 6 px visible thumb, radius 16, min 36.

Palette: `space-1 #13141A`, `space-2 #1A1B21`, `space-3 #22232C`, `space-5 #2F313B`,
`space-7 #464752`, `space-11 #B1B3C0`, `space-12 #EDEEF3`; emerald `#00FF65/#08F361/#07F361`,
alpha-4 `rgba(3 253 21/.18)`; redstone `#FF4D4F/#FF8F88`, alpha-3 `rgba(253 0 0/.19)`.

### 5.3 Java palette (ARGB)

`0x601E1E1E` outer panel, `0x401E1E1E` inner, `0xB21A1818` border, `0x36000000` header,
`0x20FFFFFF` hairline, `0x20000000` rail/footer, `0x35000000` detail header,
`0xFFC1C0BE` option label, `0xFFBEC3BD` key text, `0xFFD94242` key clash, `0x90000000`
tooltip fill, `0xFFFFFFFF` tooltip text **[LOCAL]**.

---

## 6. Our delta and build order

### 6.1 Where we are [OURS]

`java/ojbs-helper/src/OjbsScreen.java` (288 KB) already mirrors the Lunar shell:
`PANEL_W_REF = 492`, `PANEL_H_REF = 303`, `RAIL_W = 105`, `HEADER_H = 32`, `TAB_H = 16`,
`TAB_GAP = 8`, `TAB_PAD_X = 16`, close 16 at (w-24, 8), content offsets 110/42/115/48,
profile rail constants 42/70/43/16/14, `PROFILE_MAX = 8`, `OPTION_ROW_H = 20`,
`CHIP_H = 14` (lines 157-197) **[OURS]**.

The Settings tab is `SETTINGS_CATS = {"General", "Appearance", "Profile"}` with
`settingsChip`, and only four options exist:

```java
public static final int SETTING_COUNT = 4;
// labels: "Compact rows", "Show counts", "Show badges", "Footer hints"
// hints : "16 px rows instead of 20", "Option count on each mod row",
//         "First-letter badge on each mod row", "Key hints in the footer"
private int settingCategory(int setting) {          // OjbsScreen
   switch (setting) { case 2: return 1; /* show badges -> appearance */ default: return 0; }
}
```

`drawSettingsTab()` draws the chips, a divider, then either `drawProfileCategory()` (chip 2:
active profile, `n / 8 profiles`, a read-only list, "Pencil renames; New Profile at the rail
foot clones.") or the two-column option rows with a switch at `sw-22` and the note
"Session-only until Rust persists them." `OjbsHelper` stores them as four static booleans
(`settingCompactRows`, `settingShowCounts`, `settingShowBadges`, `settingFooterHints`) with
`getSetting/setSetting` - no persistence, no per-row reset, no advanced flag.

Keybinds today: `modKeybinds[i]` per mod row (pushed in `id|name|enabled|category|optionCount|keybind`),
capture via `captureOption`/`capturingKey`, `captureKeyName()` builds `CTRL+SHIFT+A` from
LWJGL down-state, `assignKeybind()` writes `OjbsHelper.addModEdit(modId, "keybind", value)`,
and `findConflict()` only compares the exact string against the other mod rows
(`equalsIgnoreCase`) - no vanilla bindings, no modifiers model, no per-option clash sets.

Rust side: `ModuleConfig { enabled, keybind: String, anchor, dx, dy, options }`
(`crates/ojbs-core/src/config.rs:177`), resolved through `keys::vk_from_name`
(`crates/ojbs-core/src/keys.rs`, 118 lines, Windows VKs) and dispatched by
`hotkey_action(vk)` (exit key wins, then registry order). `keys.rs` explicitly rejects
"Ctrl+F6" and any multi-character unknown (`garbage_is_rejected` test line 115). The Lunar
importer translates `KEY_*` names (`translate_key`, `lunar_import.rs:672`) and caps
`controls` at `MAX_CONTROLS = 4096`.

### 6.2 Gap table

| # | Surface | Lunar | Ours today | Where to add |
|---|---|---|---|---|
| 1 | Settings persistence | per-profile JSON, non-default only | 4 static booleans, session-only | `OjbsHelper.java`, `OjbsScreen.java`, `crates/ojbs-core/src/config.rs` |
| 2 | Keybind model | `{alt, shift, control, value}` | single key string | `config.rs`, `keys.rs`, `lunar_import.rs` |
| 3 | Clash detection | full registry + vanilla, deferred refresh, badges | exact string compare between mod rows | `OjbsScreen.java`, `OjbsHelper.java`, `modules.rs` |
| 4 | MC KeyBinding registration | `HashBiMap`, category, reset-all, hidden categories | none | Java bridge in `java/ojbs-helper` + `crates/ojbs-agent` |
| 5 | Settings tree | page/section/group, advanced, per-row reset | flat 4-row list | `OjbsScreen.java` |
| 6 | Search/collapse | global search, collapsible sections, shield | mod search only; no collapse | `OjbsScreen.java` |
| 7 | Option files | `mods/<MOD>.json`, `controls.json`, `global_options.json` | per-mod edit ring only | `crates/ojbs-core` + helper |
| 8 | Vanilla options bridge | `optionsLC.txt` overlay, gamma/fps/vsync, migrations | none | `crates/ojbs-core`, `java/ojbs-helper` |

### 6.3 Top-8 build order

S = one file, <150 lines; M = 2-4 files; L = new subsystem.

| # | Build | Size | Why | Files |
|---|---|---|---|---|
| 1 | Persist the Settings-tab booleans | **S** | Removes the "session-only" note; smallest visible win | `OjbsHelper.java`, `OjbsScreen.java`, `config.rs` |
| 2 | Keybind row parity: `?` capture, Esc clear, 8x8 reset, clash colour/tooltip | **S** | Closes the visible gap against KeybindResetWidget/ToggleWidget | `OjbsScreen.java` |
| 3 | Modifier keybind value (`{key, ctrl, shift, alt}`) with parse/format + migration | **M** | Foundation for everything else; matches `KeyCombo` codec | `config.rs`, `keys.rs`, `lunar_import.rs` |
| 4 | Clash registry across modules + vanilla binds, pushed to helper | **M** | Lunar's distinguishing feature; makes 3 useful | `modules.rs`, `config.rs`, `OjbsHelper.java`, `OjbsScreen.java` |
| 5 | Settings page/section model with advanced flag and per-row reset | **M** | Turns the 4-row list into Lunar's tree | `OjbsScreen.java`, `OjbsHelper.java` |
| 6 | Search across settings + collapsible sections | **M** | Scales the tree; matches web UI behaviour | `OjbsScreen.java` |
| 7 | Register module binds as vanilla `KeyBinding`s under a Lunar category | **M** | Lets Lunar binds appear in the controls list, reset-all, hide categories | `java/ojbs-helper` bridge, `crates/ojbs-agent` |
| 8 | `options.txt` + overlay bridge with gamma/fps/vsync handling | **L** | Full vanilla parity; touches import and launch | `crates/ojbs-core`, `java/ojbs-helper` |

---

## 7. Evidence index and limits

- Shell/geometry: `$REV/.../client/ui/menu/FeatureSettingsScreen.java`,
  `ModMenuWidget.java`, `FeatureSettingsWidget.java`; `research/52` §3.1-3.5 **[PRIOR 52]**.
- Page enum and categories: `$REV/src/main/java/com/moonsworth/lunar/client/config/option/SettingsPage.java`,
  `.../framework/mod/ModCategories.java`, `.../framework/feature/mod/gui/mixin/Gui.java` (category
  rows); `research/65` §4.1 **[PRIOR 65]**.
- Settings containers: `.../client/config/SettingsManager.java`, `SettingsContainer.java`,
  `GeneralSettings.java`, `PerformanceSettings.java`, `ControlsSettings.java`;
  `research/35` §3 **[PRIOR 35]**.
- Keybind options: `AbstractKeybindOption.java`, `SimpleKeybindOption.java`,
  `ModifierKeybindOption.java`, `KeyCombo.java`, `KeyBind.java`,
  `framework/mod/FeatureToggleKeybind.java`.
- Conflict engine: `client/util/ThreadModuleDump63.java` (lines 69-363), `bridge/horsestats/KeyBindingClashEntry.java`,
  `.../KeyBindingOrigin.java`.
- Capture widgets: `client/ui/widget/KeybindResetWidget.java`, `KeybindToggleWidget.java`,
  `KeybindOptionWidget.java`, `KeybindCaptureWidget.java`, `ui/menu/KeybindToggleRow.java`.
- Vanilla integration: `legacy/mixin/GameSettingsMixin.java`, `GameSettingsDefaultsMixin.java`,
  `GameSettingsOptifineMixin.java`, `KeyBindingMixin.java`, `KeyBindingMixin2.java`,
  `KeyBindingModMixin.java`, `GuiKeyBindingListMixin.java`, `GuiControlsMixin.java`,
  `GuiVideoSettingsMixin.java`, `GuiScreenResourcePacksMixin.java`,
  `client/config/migration/VanillaOptionsFile.java`.
- Defaults/JSON: `$CFG/game/Default/*`, `$CFG/builtin-profiles/*`, `$CFG/conversion/V0toV1/*`,
  `$CFG/README.md`.

Limits:
- `$JAR` did not contain the settings/keybind client classes, so no `javap` descriptors were
  produced for them; all class-level claims are from decompiled source in `$REV`.
- WebOSR React sources are minified; CSS constants are literal but their composition at a
  given window size is **[INFERRED]** (`research/35` §7).
- The `$CFG/game/Default` files are a copy of a live install, so a few values are user edits,
  not shipped defaults (called out where they differ from code).
- `KeyBindingOrder` has no surviving call site; its use is **[INFERRED]**.
