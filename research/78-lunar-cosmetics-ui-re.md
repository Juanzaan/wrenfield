# 78 - Lunar cosmetics experience: implementation-grade spec

Research desk, read-only. `[LOCAL]` = read on this machine (Reversal source tree, installed jar, metadata JSON, Locker JS, this repo). `[INFERRED]` = deduced from the cited facts. No Lunar code or asset bytes are reproduced wholesale; only class/method names, constants, geometry and short excerpts.

Reads on top of `research/33-lunar-cosmetics-ui-re.md` (Locker JS + jar map), `research/22-lunar-emotes-sprays-re.md` (emotes/sprays), `research/51-lunar-cosmetics-emotes-model-re.md` (model pipeline), `research/52-lunar-menu-ui-loader-re.md` (menu loader), `research/61-lunar-reversal-data-harvest.md` (metadata harvest). This file is the UI/UX contract: what the screen shows, in what order, at what size, and which callback mutates which model.

Sources actually read for this pass:

| Source | Path |
|---|---|
| Reversal tree | `%TEMP%\swarm\web\Lunar-Client-Reversal\src\{main,reference}\java` |
| Installed jar classes | `%TEMP%\lunar-re` (obfuscated names only; readable names below come from the Reversal tree) |
| Metadata | `assets\lunar-metadata\reversal-2.22.35\**` (cosmetics.json 5,582; compat.json 1,397 B; emotes.json; sprays.json; badges.json; indexes) |
| Current Lunar textures | `%USERPROFILE%\.lunarclient\textures\assets\lunar\{cosmetics.json (5,866), cosmetics\compat.json (3,036 B), sprays.json, badges.json}` |
| Locker web UI | `%USERPROFILE%\.lunarclient\ui\3e187ab146bd641ff6863b1e70fb36ec329ae0d1\static\{index5,wheel,emote-wheel-component,spray-wheel-component,cosmetic-preview-modal,cosmetic-preview-escape-menu,locker-settings,sort-popover,tab-filter-options,responsive-modal}.js` |
| Our repo | `java\ojbs-helper\src\{OjbsScreen,OjbsHelper}.java`, `crates\ojbs-cosmetics\src\*`, `crates\ojbs-core\src\cosmetics.rs`, `crates\ojbs-render\src\*` |

---

## 0. Numbers at a glance

| Quantity | Value | Evidence |
|---|---:|---|
| Native Locker window (fallback UI) | 492 x 303 px, centred | `[LOCAL]` `CosmeticsScreen.init()`: `float var1 = 492.0F; float var2 = 303.0F;` |
| Locker tabs (web) | 7: `COSMETICS, EMOTES, OUTFITS, SPRAYS, NAMETAG, SKIN_CHANGER, JAMS` | `[LOCAL]` `N` enum, `index5.js` |
| Locker sections (Java route) | 7: `COSMETICS, EMOTES, OUTFITS, SPRAYS, LUNARPLUS, BADGES, SKIN_CHANGER` | `[LOCAL]` `LockerSection` / `LockerSectionLegacy` |
| Cosmetic categories | 27 (`CosmeticCategoryType`) | `[LOCAL]` enum; doc 33 counted 28 on the newer jar |
| Top-level cosmetic tabs | 9 | `[LOCAL]` entries with `parent == null`: `CLOAK, HEADWEAR, PET, COMPANION, BODYWEAR_UI, AURAS, SUITS, ITEM, DEV_COSMETICS` |
| Cosmetic catalogue entries | 5,582 in repo metadata; 5,866 in the current textures copy | `[LOCAL]` |
| Cosmetic slots | 24 | `[LOCAL]` `compat.json` (new) `slots` table; `CosmeticSlot` enum has 6 render anchors |
| Grid cell (Locker) | 185 x 225, gap 10 | `[LOCAL]` `He=185, Le=225`, `gap:10` |
| Outfit list row height | 198 | `[LOCAL]` `l1=198` used as `itemHeight` of `OUTFITS_TAB` |
| Virtual list overscan | 2 rows (cosmetics/emotes/sprays), 1 (outfit switcher) | `[LOCAL]` `bufferSize:2` |
| Scrollbar reserve | 16 px | `[LOCAL]` `pt=16` |
| 3D preview zoom (locker) | 0.65 | `[LOCAL]` `zoom:.65` on `TEST_PLAYER_DUMMY*` |
| Camera preset scale factor | 3.8333333 | `[LOCAL]` `HologramCameraPresetLegacy` |
| Wheel | 480 x 480 (lg) / 340 (sm), outer r 240, hole r 97, 8 segments of 45 deg, first edge -112.5 deg | `[LOCAL]` `wheel.js`, `emote-wheel-component.js`, `spray-wheel-component.js` |
| Emote slots | 8 | `[LOCAL]` `emote1..8Keybind`, 8 wheel segments |
| Spray slots | 8 | `[LOCAL]` `spray1..8Keybind`, `SprayManager.field6 = 8` |
| Max active sprays | default 1, runtime-adjustable | `[LOCAL]` `SprayManager.field14 = 1`, `method46(int)` |
| Max blocks one spray may cover | 8 | `[LOCAL]` `this.field6 <= 8` in `SprayPlacementImpl.method1` |
| Pet / gadget limits | 2 / 2 | `[LOCAL]` new `compat.json`, `Wardrobe::{PET_LIMIT,GADGET_LIMIT}` |
| Emotes in metadata | 182 | `[LOCAL]` `emotes.json` |
| Sprays / badges in metadata | 5 / 42 (repo) vs 7 / 46 (current textures) | `[LOCAL]` |
| Settings modal | 900 x 600 | `[LOCAL]` `locker-settings.js` |

---

## 1. Class map

The Locker is a **web (React) overlay** on route `/locker`; the Java classes are data providers and `@CallbackJS` handlers behind it. Obfuscated jar names are quoted only where the Reversal tree has no readable class.

| Role | Reversal-tree class | Jar-side name (doc 33) |
|---|---|---|
| Locker entry / keybind | - | `ui.osr.vvalhkxczivprj` |
| Section registry | - | `ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.ggiklkyijfxfej` |
| Cosmetics page bridge | `driver.core.gui.mixin.CosmeticsBridge` | `...rcdsqcxfgdihkj.fexhfnhqvgltkl` |
| Emotes page bridge | `driver.core.gui.mixin.EmotesBridge` | `...gowssjewlooojy` |
| Sprays page bridge | `driver.core.gui.mixin.SpraysBridge` | `...dhrwkhyrrhuloy` |
| Outfits page bridge | `driver.bridge.OutfitBridge` | `...hvrejofnrtsnoa` |
| Badges page bridge | `driver.bridge.BadgeBridge` | `...elqjugcomphhae` |
| Store-preview bridge | `driver.bridge.CosmeticPreviewBridge` | - |
| 3D model bridge | `driver.hologram.HologramModelBridge` (core twin: `driver.core.holograms.Holograms`) | - |
| Category enum | `cosmetics.CosmeticCategoryType` (27) | `...ygkraympifupqu.pculonbxhqvryb` |
| Catalogue entry | `cosmetics.CosmeticIndexEntry` | `...ygkraympifupqu.bcphmverwqzrse` |
| Owned item | `cosmetics.OwnedCosmetic` | `...ygkraympifupqu.wybdbbojwkneor` |
| Selected item + options | `cosmetics.CosmeticMetadata` | `...ygkraympifupqu.ualxlqyeaowwql` |
| Per-item options JSON | `framework.feature.Module2` (`Map<String,Object>`) | - |
| Outfit model | `cosmetics.Outfit` | `...wospsvkpidfirw.fxtykuhrhzgdox` |
| Outfit manager | `cosmetics.OutfitManager` | `...wospsvkpidfirw.pjbodaukxgrytt` |
| Cosmetic manager | `cosmetics.CosmeticManager` | `...ptqluowbnpxkso.jmkmslxjuxulpd` |
| Emote manager | `cosmetics.emote.EmoteManager` | `...ptqluowbnpxkso.jdqsdivcadrhqo` |
| Spray manager | `cosmetics.SprayManager` | - |
| Badge manager | `account.BadgeManager` | - |
| Compat engine | `cosmetics.CosmeticCompatibility` + `CosmeticCompatibilityPreset` + `CompiledCompatibilityPreset` | `...unlyjennzomsux.uxibiwmefcuctj` |
| Camera presets | `driver.core.holograms.mixin.HologramCameraPresetLegacy` (14) | `...pumwaeauzhhggw.yvaaraequvksns` |
| Apollo cosmetic handler | `network.apollo.CosmeticApolloHandler` | - |

`[INFERRED]` The visual tree never lives in the jar: the Java side publishes JSON through `GuiIterator` and receives callbacks through `@CallbackJS`; the React app in `index5.js` draws everything.

---

## 2. Locker shell

- Route: `DriverRouteRegistryLegacy.field13` = Locker; `DriverRouteRegistryLegacy.field14` = emotes; `field15` = sprays; `field23` = store preview.
- Context JSON (`LockerContextLegacy.method2`): `{ "type": <LockerSection>, "subType": <string|null>, "hideSidebar": <bool> }`.
- Opening from a bridge: `LcuiScreen.method15()` then `DriverViewportLegacy.method50().method17(DriverRouteRegistryLegacy.field13, new LockerContextLegacy(LockerSectionLegacy.COSMETICS, null, false))` (`CosmeticsBridge.method17`, `@CallbackJS("showCosmeticLocker")`; `EmotesBridge.method5` for `EMOTES`; `SpraysBridge.method7` for `SPRAYS`).
- Tab enum (web): `COSMETICS`, `EMOTES`, `OUTFITS`, `SPRAYS`, `NAMETAG`, `SKIN_CHANGER`, `JAMS`; dispatch `COSMETICS -> el`, `EMOTES|JAMS -> dl`, `NAMETAG -> wl`, `SPRAYS -> Kl`, `SKIN_CHANGER -> Zl`, `OUTFITS -> Ml` `[LOCAL]` `index5.js`.
- Settings modal opens from the gear in the wheel or the list header: `locker-settings.js` renders `responsive-modal` at `width:"900px", height:"600px"`, scopes `GENERAL` with whitelist `["interfaceOptions","cosmeticOptions","emoteOptions","sprayOptions"]` `[LOCAL]`.
- Responsive modal behaviour (`responsive-modal.js`): black backdrop animates `rgba(0,0,0,0) -> rgba(0,0,0,0.5)` over 200 ms, content slides `y:30 -> 0`, closes on backdrop mousedown unless the target or an ancestor has class `prevent-modal-close` `[LOCAL]`.
- Exit button (`locker-exit-button.js`): square 36/38/40 px for sm/md/lg, radius `var(--spacings-radii-2)`, background `--colors-neutrals-space-3`, hover `redstone-red-alpha-5`, glyph `#B1B3C0 -> redstone-red-11`, 20x20 cross `[LOCAL]`.

---

## 3. Cosmetics tab

### 3.1 Tab tree (`CosmeticCategoryType`)

Each enum value is one tab node; children are registered in the constructor (`var4.children.add(this)`). Fields: `name` (translation key), `parent`, `renderAs` (`CosmeticType`: `HAT, CLOAK, BODYWEAR, WINGS, GECKOLIB`), `display` (camera preset), `iconPath = "icons/cosmetics/" + icon + ".png"`, `storeLinkName`, `showCosmetic` toggle.

Full tree `[LOCAL]`:

| Node | Parent | renderAs | Camera preset | Icon |
|---|---|---|---|---|
| `CLOAK` | - | CLOAK | CLOAK | `cloak-40x40` |
| `HEADWEAR` | - | HAT | HAT | `hat-40x40` |
| `HAT` | HEADWEAR | HAT | HAT | `hat-40x40` |
| `BANDANNA` | HEADWEAR | HAT | HAT | `bandana-28x28` |
| `GLASSES` | HEADWEAR | HAT | HAT | `glasses-40x40` |
| `MASK` | HEADWEAR | HAT | HAT | `mask-28x28` |
| `PET` | - | GECKOLIB | - | `pet-40x40` |
| `COMPANION` | - | GECKOLIB | - | `companion-40x40` |
| `BODYWEAR_UI` | - | BODYWEAR | BUST | `bodywear-40x40` |
| `BACKPACK` | BODYWEAR_UI | BODYWEAR | CLOAK | `backpack-40x40` |
| `BODYWEAR` | BODYWEAR_UI | BODYWEAR | BUST | `bodywear-40x40` |
| `NECKWEAR` | BODYWEAR_UI | BODYWEAR | BUST | `necklace-64x64` |
| `WINGS` | BODYWEAR_UI | WINGS | WING | `wings` |
| `BELTS` | BODYWEAR_UI | BODYWEAR | BELT | `belts-40x40` |
| `SHOES` | BODYWEAR_UI | BODYWEAR | SHOES | `shoes-40x40` |
| `WRISTWEAR` | BACKPACK | GECKOLIB | - | `wristwear-40x40` |
| `SHIELDS` | BACKPACK | GECKOLIB | - | `shields-40x40` |
| `AURAS` | - | BODYWEAR | DEFAULT | `auras-40x40` |
| `SUITS` | - | BODYWEAR | SUITS | `suits-40x40` |
| `ITEM` | - | GECKOLIB | ITEM | `item-40x40` |
| `SWORD/PICKAXE/AXE/SHOVEL/HOE/HAND` | ITEM | GECKOLIB | ITEM | `item-40x40` |
| `DEV_COSMETICS` | - | GECKOLIB | DEFAULT | `devCosmetics-40x40` |

Held-item set (`HELD_ITEM_COSMETICS`): `SHIELDS, ITEM, SWORD, PICKAXE, AXE, SHOVEL, HOE, HAND`. `from(String)` also accepts the alias `dragon_wings -> WINGS`.

`provide()` (the JSON the UI receives per tab node):

```json
{ "id": "<name>", "name": "<translated>", "icon": "icons/cosmetics/x.png",
  "display": "<preset>", "storeLinkName": "...", "isShown": true,
  "parent": "<parent name>", "children": [ ... ],
  "amountOwned": 12, "hasNewItems": true }
```

`amountOwned` counts owned entries whose category is this node or one of its direct children; `hasNewItems` is true when any owned id is absent from the persisted seen set (`InternalSettings.method21()`, `knownCosmetics`, `LongOpenHashSet`).

### 3.2 Item payload (one cell)

`OwnedCosmetic.provide()` + `CosmeticMetadata.provide()` + `CosmeticsBridge.method2`'s `owned` flag produce the per-item contract `[LOCAL]`:

| Key | Type | Source |
|---|---|---|
| `id` | long | catalogue id |
| `name` | string | catalogue name |
| `resourceLocation` | string | texture/model path (`lunar-jit:` after index load) |
| `display` | string? | camera preset of the category |
| `itemType` | string? | `BridgeType2_4` for held items (`SWORD`, `AXE`, ...) |
| `itemMaterial` | string? | `ItemRenderMaterial` |
| `animated` | bool | catalogue |
| `tags` | string[] | catalogue |
| `colors` | string[] | catalogue |
| `type` | string | category name (`DEV_COSMETICS` when the entry is a dev entry) |
| `desiredSkin` | string | always `ASTRONAUT_DARK` |
| `isFreeLunarPlus` | bool | free Lunar+ list contains id, and Lunar+ is active |
| `isFavorite` | bool | favourite set contains id, and Lunar+ is active |
| `isKnown` | bool | seen set contains id |
| `showOverChestplate` / `showOverLeggings` / `showOverBoots` / `showHatAboveHelmet` | bool | armour-slot override flags for the item |
| `expireTime` / `expiresIn` | long / string | ownership expiry; `0` + "expires in N days" when future, timestamp + "expired N days ago" when past |
| `grantedAt` / `grantedAtReadable` | long / string | grant instant, `0`/"Unknown" when absent |
| `gifter` | object? | gift info |
| `artistErrors` / `artistWarnings` | string[]? | dev validation |
| `metadata` | object | per-item option JSON (`CosmeticMetadata.provide`) |
| `owned` | bool | added only in `getCosmeticData` |

### 3.3 List modes, filters, sort, search

- List state enum `dt`: `OWNED=0`, `FILTER=1`, `SEARCH=2` - exactly one mode at a time `[LOCAL]` `index5.js`.
- Filter chips: `Animated`, `Scalable` (`De = {Animated, Scalable}`); plus `colors` (14 names), `tags` (44 in the repo snapshot) and the type list `["hand","gadget"]` special-cased as `Ma` `[LOCAL]`.
- Sort options (`id`, `label`, `shortLabel`, comparator; favourites always float to the top): `equipped-first` ("Equipped first", EQ), `new-first` ("New first", NEW; unknown items after known), `alpha-asc` ("Alphabetical (A-Z)", A-Z), `alpha-desc`, `acquired-recent` ("Acquired (Most recent)", ACQ), `acquired-oldest` ("Acquired (Oldest)", ACQ) `[LOCAL]`. Emote list uses `equipped-first` as well.
- Search field: 200 px wide in the filter bar; free text.
- Search algorithm `oe({items, query, fields})` `[LOCAL]`:
  1. trim + lowercase; empty query returns everything;
  2. split the query on `os = /[\s\-/_.,:;!?()[\]'"]+/`;
  3. exact substring matches on any field keep their order and come first;
  4. then items where every token matches (`ls`);
  5. otherwise fuzzy score `L1(tokens, texts)`, keep `score > 0`, sort descending.
- Sort popover: trigger button, dropdown width 225 (`tab-filter-options.js`), state persisted per `sortId` (`locker-emotes`, `locker-jams`, ...).

### 3.4 Grid geometry (virtual list)

Component `Me` is a virtualised grid. Constants `[LOCAL]`: `He = 185` (`minItemWidth`), `Le = 225` (`itemHeight`), `gap = 10`, `bufferSize = 2`, `pt = 16` (scrollbar reserve), `J = 8`.

Formulas `[LOCAL]` from `index5.js`:

```js
cols = max(1, floor((width - (hasScrollbar ? 16 : 0) + gap) / (minItemWidth + gap)))
rows = ceil(totalItems / cols)
needsScrollbar = rows*itemHeight + max(0, rows-1)*gap > height
visibleRows = ceil((height + gap) / (itemHeight + gap)) + 1
innerHeight = rows*itemHeight + max(0, rows-1)*gap
```

- Column count is viewport-derived, so the wardrobe reflows.
- Overscan `bufferSize` rows above and below; rows are flushed through `flushSync` with a rAF budget of **8 items per frame** `[LOCAL]`.
- When the scrollbar is needed the list gets `margin-right: -16px` and the column maths compensates.
- Row band: `startRow = max(0, floor(scrollTop/rowH) - buffer)`, `endRow = min(rows, startRow + visible + 2*buffer)`.
- The outfit list is single-column: `OUTFITS_TAB` passes `minItemWidth: 9999`, `itemHeight: 198`.

Native fallback geometry `[LOCAL]` `CosmeticsBrowserWidget.method2(var x, var y, var w, var h)`:

| Element | Rect |
|---|---|
| Search field | `(x+60, y+15, 220, 18)` |
| Add-skin button | `(x+285, y+15, 18, 18)` |
| Category dropdown | `(x+285, y+38, 3, h-58)` (third value is the gutter/scroll width `[INFERRED]`) |
| Back button | `(x+7, y+h-33, 26, 26)` |
| Entry viewport clip | `(x+60, y+40, w-60, h-60)` |

Hit test for an entry: `entry.x >= x+40 && mouseY > y+40 && mouseY < y+h-20` and the entry is not clipped above/below the dropdown viewport `[LOCAL]`.

### 3.5 Selection / preview panel

The right pane (`Te > je > ot`) contains, top to bottom `[LOCAL]` `index5.js`:

1. Outfit title strip (`Pt`, modal button optional).
2. 3D preview (`V`, hosted in `it`), see 3.6.
3. Category/material selector (`ka`) - `itemType` + `itemMaterial` for held items.
4. Equipped-on-dummy list (`xa`) - every equipped cosmetic with its selected id and a settings gear.
5. Action row (`Ia`): Equip/Unequip (`toggleCosmetic`), Favorite/Unfavorite (`setCosmeticFavorite`), plus the `...` menu (discord CTA, expiry tooltip).

Equip button state is driven by the payload: `owned` gates it, `active` switches Equip/Unequip, `isKnown` drives the "new" bubble. A conflict toast appears on reconcile: `"<x> was unequipped as it is incompatible with <y>"` `[LOCAL]` `CosmeticsBridge.method16`.

A selected item can also open a dedicated sub-page (`Wa`) with `onReturn`; the list keeps `setTabOverride` so returning restores the grid.

### 3.6 3D preview model (rotation / zoom)

**Component props** (web `V`, JSON in `addModel`/`updateModel`) `[LOCAL]`: `id, type ("PLAYER"|"COSMETIC"), group, position, zoom, canDragModel, canRotateHorizontal, canRotateVertical, canManuallyZoom, ignoreDisplayZoomOffsets`; plus `skin, display, cosmetics[], renderContext, skinOverride, emoteId, emoteMetadata, emoteOnHover, canHoverCosmetics, renderNametag, itemType, itemMaterial, showCompanions, companionOffsetX/Y`.

Locker instances `[LOCAL]`:

| Id | Use | display | zoom | Interaction flags |
|---|---|---:|---:|---|
| `TEST_PLAYER_DUMMY` | full outfit while editing | `DUMMY` | 0.65 | drag, rotate H/V, zoom, hover cosmetics |
| `TEST_PLAYER_DUMMY_FIT` | outfit preview | `DUMMY` | 0.65 | drag, rotate H/V, zoom |
| `TEST_PLAYER_DUMMY_SC` | skin changer | `DUMMY` | 0.65 | drag, rotate H/V, zoom |
| `EMPTY_PLAYER_DUMMY_CS` | one cosmetic | category preset | 0.65 | drag, rotate H/V, zoom, `ignoreDisplayZoomOffsets` |
| `EMOTE_WHEEL_<id>` | emote wheel cell | `FRONT` | - | skin `ASTRONAUT_DARK`, context `IN_COSMETIC_PLAYER_MODEL` |
| `COSMETIC_PREVIEW_MODAL_<id>` | store preview modal | `DEFAULT` | 0.8 | drag, rotate H/V, zoom, showCompanions |

**Camera presets** `[LOCAL]` `HologramCameraPresetLegacy` - `(id, scaleFactor 3.8333333, rotation list of Vector4f(angle,x,y,z), xOffset, yOffset, zoom)`:

| Preset | Rotations (deg about axis, in order) | xOff | yOff | zoom |
|---|---|---:|---:|---:|
| `FRONT` | identity | 0.5 | 0.0 | 1.0 |
| `BACK` | 180 Y | 0.5 | 0.0 | 1.0 |
| `DEFAULT` | 20 X, -90 Y, 135 Y | 0.5 | 0.0 | 0.9 |
| `SUITS` | 20 X, -90 Y, 135 Y | 0.5 | 0.0 | 0.75 |
| `HAT` | 20 X, -90 Y, 135 Y | 0.5 | 0.4 | 1.35 |
| `CLOAK` | 20 X, 135 Y | 0.55 | -0.15 | 1.35 |
| `WING` | 20 X, 135 Y | 0.6 | 0.0 | 0.8 |
| `SHOES` | 20 X, -90 Y, 115 Y | 0.5 | -0.75 | 1.6 |
| `BELT` | 20 X, -90 Y, 115 Y | 0.5 | -0.275 | 1.75 |
| `NECK` | none | 0.5 | 0.0 | 1.0 |
| `BUST` | 20 X, -90 Y, 115 Y | 0.5 | 0.2 | 1.65 |
| `DUMMY` | 20 X, -180 Y, 145 Y | 0.5 | 0.0 | 0.9 |
| `WRIST` | 70.5 X | 0.65 | -0.25 | 2.0 |
| `ITEM` | 70.5 X | 0.35 | 0.0 | 0.9 |

**Interaction** `[LOCAL]` `Holograms2` (`driver/core/holograms/Holograms2.java`):

- Fields: `yaw field15`, `pitch field16`, `zoomOffset field17`, `panX/panY`, `dragOwner field18`, static `field1` = the single hologram that owns the drag.
- Left mouse down starts a rotate drag when `canRotateHorizontal || canRotateVertical`; right mouse down starts a pan when `canDragModel`; middle click (`button == 2`) resets pan, yaw, pitch and zoom to 0.
- While dragging: yaw/pitch are `-(start - currentMouse)`, pan is `start - currentMouse`; angles are wrapped with `MathUtils.wrapDegrees`.
- Only one model can own a drag at a time (`field1 == this`); releasing the button clears ownership.
- `getZoom() = baseZoom + zoomOffset`; the wheel handler adjusts `zoomOffset` only when `canManuallyZoom`.

**Render transform** `[LOCAL]` from doc 33's bytecode read of `hyfuphhdpcwrls` (kept as prior evidence): translate to widget centre + preset offsets + pan, `scale(-cameraScale, cameraScale, cameraScale)`, rotate 180 Z, apply each preset rotation in order, then widget pitch/yaw. `cameraScale = preset.zoom * widget.zoom`; `cameraHeight = viewportHeight / 1.9 * cameraScale`.

**Spin**: `CosmeticHologram` carries `@SerializedName("spin")` - the turntable flag used by the preview - and `cosmeticId` + `metadata` rebuild the displayed item (`method4()` -> `CosmeticManager.method48`).

### 3.7 Equip / unequip reconcile

`CosmeticsBridge.method22(CosmeticMetadata selected, List<CosmeticMetadata> equipped, boolean equip)` is the whole rule set `[LOCAL]`:

1. If the item is expired (`expireTime > 0 && expireTime < now`) do nothing.
2. If it is already equipped and this is an equip request, remove it (toggle off).
3. Linked emotes: an `EmoteModel`'s dependency group (by emote id) is equipped with it, and dependency groups of other emotes can conflict.
4. For every other equipped item:
   - both render as `HAT`: conflict **unless** both `HeightOffsetModuleType`s allow stacking (`a.method3(b,...)` or `b.method3(a,...)`);
   - `BACKPACK` vs `CLOAK` in either order: conflict;
   - same category: conflict, except a single `PET` that is already equipped (keep it) and held-item cosmetics with the same `ItemRenderMaterial`;
5. On equip, add to the list and seed every missing emote option with its default value.
6. If the selected item is a `PET` and exactly one pet was equipped, flip the shoulder arm state (`flipArm`).
7. Every evicted item raises the incompatible toast.

Then `Outfit.method3()` persists:

```java
ThreadModuleDump63.method4().method35().method87()
  .updateOutfit(null, UpdateOutfitRequest.newBuilder().setOutfit(this.method2()).build(), var0 -> {});
ThreadModuleDump63.method4().method55().method6();
```

`OutfitManager.method6()` republishes the outfit JSON to the UI.

### 3.8 Favourites, owned, locked, seen

- Favourites: `CosmeticManager.field19 Set<Integer>`, filled from `LoginResponse.favorite_cosmetic_ids`; toggled by `@CallbackJS("setCosmeticFavorite") method20(Integer, Boolean)` which calls `favoriteCosmetic` / `unfavoriteCosmetic` with `FavoriteCosmeticRequest{cosmetic_id}` / `UnfavoriteCosmeticRequest{cosmetic_id}` and then `method53()`.
- Owned: `CosmeticManager.method58() Map<Long, OwnedCosmetic>`, rebuilt from `LoginResponse.owned_cosmetics[]` and per-player `PlayerCosmeticsPushV2`. Expiry: `expires_at.seconds*1000`, `-1` = permanent; `has_all_cosmetics_flag` marks the whole registry owned.
- Locked: not in the owned map -> cell shows `owned:false`; the store CTA is `store.lunarclient.com` (`CosmeticPreviewBridge.openStore` -> `BrowserUtils.method7("https://store.lunarclient.com/", INITIATOR_STORE_PREVIEW)`). Lunar+ gating uses `LunarPlusManager` (`Client.method54()`): cloth-cloak-for-others and favourite display require it, otherwise the `purchase_lunar_plus` popup.
- Seen/new: `knownCosmetics` long set + `knownSprays` int set in `InternalSettings`; `@CallbackJS("markAsSeen") method14(Data{seen:[long]})` and `@CallbackJS("markAllAsSeen") method13()` update them and resync.

### 3.9 Compatibility rules

Two shipped schemas exist; they are not interchangeable.

**Old schema** `[LOCAL]` `assets/lunar-metadata/reversal-2.22.35/cosmetics/compat.json` (1,397 B, 7 presets): each preset has `name`, optional `parent`, `compatible[]`, `incompatible[]` where entries are matcher strings `type:<category>`, `cosmetic:<id>`, `regex:<pattern>` (`CosmeticMatcher.method3`). Presets are compiled over a DAG (topological order, cycle-checked):

```java
var11.addAll(parent.method4()); var12.addAll(parent.method3());   // compatible / incompatible from parent
incompatible.forEach(s -> { var13.addAll(s); var12.removeAll(s); });
compatible.forEach(s   -> { var14.addAll(s); var11.removeAll(s); });
var14.addAll(var12); var13.addAll(var11);
... compiled = compatibleSet.removeAll(incompatibleSet)
```

Presets: `allow_all` (14 categories), `disallow_headwear`, `disallow_backwear`, `suits_full_coverage`, `suits_use_other`, `suits_upper_coverage`, `headwear_only`.

**New schema** `[LOCAL]` `%USERPROFILE%\.lunarclient\textures\assets\lunar\cosmetics\compat.json` (3,036 B):

- `slots`: 24 entries `{description, limit?}` - `head, halo, eyes, face, neck, chest, body_upper, body_lower, waist, feet, wrist, back, cloak, wings, shield, aura, companion, pet (limit 2), held_sword_{material}, held_pickaxe_{material}, held_axe_{material}, held_shovel_{material}, held_hoe_{material}, held_hand_{material}, gadget (limit 2)`.
- `default_slots`: category -> slot list, e.g. `hat->[head]`, `glasses->[eyes]`, `mask->[face]`, `suits->[body_upper, body_lower]`, `dragon_wings->[wings]`, `sword->[held_sword_{material}]`.
- `presets`: `{name, slots[]}` - `suits_full_coverage` (head, face, chest, body_upper, body_lower, feet), `suits_boots`, `suits_top`, `suits_bottom`, `headwear_halo`, `headwear_eyes`, `headwear_face`, `headwear_head_eyes`, `headwear_head_face`, `headwear_full`.

Per-item `slots[]` and `compatibilityPreset` live in the newer `cosmetics.json`, not in the repo snapshot (see section 10).

### 3.10 Colours and icons

Native panel palette `[LOCAL]` `CosmeticsBrowserWidget` (ARGB):

| Constant | Hex | Use |
|---|---|---|
| outer border | `0x601E1E1E` | rounded rect radius 4.0 |
| panel fill | `0x401E1E1E` | radius 3.25 |
| inner overlay | `0xB21A1818` | radius 5.0 |
| left rail fill | `0x36000000` | radius 5.0 |
| divider | `0x20FFFFFF` | 0.5 px |
| search text | `0x20FFFFFF` | `IconTextButton` |
| search background | `0x36000000` | `IconTextButton` |

Icons `[LOCAL]` `java/ojbs-helper/assets/lunar-gui/icons/cosmetics` (35 files): 40x40 category glyphs (`hat, cloak, pet, companion, backpack, bodywear, belts, shoes, wings, shields, auras, suits, item, wristwear, glasses, devCosmetics`), 32x32 (`cloak, hat, bodywear, wing, cart`), 28x28 (`bandana, mask`), 20x20 (`stopwatch`), 16x16 (`padlock`), 64x64 (`necklace`). Also `icons/add-64x64.png`, `icons/cosmetics/back-40x40.png`, `icons/mainmenu/cosmetics-20x20.png|svg`, `icons/assets/{cosmetic,emote}-28x28.png`, `icons/assets/spray-32x32.png`.

---

## 4. Outfits ("Fits") / wardrobe

**Model** `[LOCAL]` (`Outfit` + `cosmetic/v2.Outfit` proto):

| Field | Type |
|---|---|
| `id` | UUID |
| `name` | string |
| `cosmetics` | repeated `EquippedCosmetic{cosmetic_id, geckolib_metadata(Struct), cloth_cloak, show_over_skin_layer, show_over_helmet, show_over_chestplate, show_over_leggings, show_over_boots, hat_height_offset(float), flip_arm}` |
| `favorite` | bool |
| `created_at`, `updated_at` | Timestamp |
| `skin_hash` | string |
| `badge_id` | int |

`Outfit.provide()` emits `{id, name, favorite, createdAt, updatedAt, skin, badge, cosmetics[]}`; `Outfit.method2()` converts back to the proto.

**Manager** `OutfitManager` `[LOCAL]`:

- Holds `List<Outfit> field4`, default `ConditionalOutfitTree field3`, per-player `Map<UUID, ConditionalOutfitTree> field5`, and a `GuiIterator field2` that publishes `outfits` and `defaultOutfitId`.
- `method2(PlayerCosmeticsPushV2)` builds a synthetic per-player outfit.
- `method3(List<Outfit>, OutfitTree)` loads the account list and default.
- `method7(String name)` -> `CreateOutfitRequest{name}`; on `STATUS_OK` append + set as default if none + notify "Created Outfit: <name>".
- `method8(UUID)` -> `DeleteOutfitRequest{outfit_id}`; refuses to delete the default outfit ("Cannot delete the default outfit").
- `method9(UUID)` -> `SelectOutfitRequest{outfit_tree}`; on OK applies badge (`EquipBadgeRequest`), skin, and notifies "Applied <name> outfit".
- `method12(UUID, String)` rename -> `UpdateOutfitRequest`; `method13(UUID)` toggles favourite -> `UpdateOutfitRequest`.
- `method10/11` keep the per-player tree in sync for the 3D dummy.
- No client-side cap on outfit count exists in the Java or JS read; the limit is server-side `[INFERRED]`.

**UI** `[LOCAL]` `index5.js`: `OUTFITS_TAB` (single column, rows 198 px) + `SWITCH_OUTFIT_TAB`; header buttons Create/Delete; name editor `maxLength 32`, characters restricted to `/[^a-zA-Z0-9 !'"?]/`, placeholder `Enter outfit name...`; outfits sorted favourite-first then name; each row shows name, favourite star, equipped check, badge, and preview (`TEST_PLAYER_DUMMY_FIT`).

**Callbacks** `[LOCAL]` `@CallbackJS` on `OutfitBridge`: `add(String)`, `delete(UUID)`, `setDefault(UUID)`, `setFavorite(UUID)`, `rename(UUID, String)`.

---

## 5. Emotes

**Data** `[LOCAL]`:

- `emotes.json` (182 entries): `{id, name, duration (ticks), looping, author}`; optional `morph`, `stopOnMove`, `renderCloak`, `meshes[{name, show_at}]`; plus `props[]`, `actions[]` and a `meshes{}` table (visibility, normals, texture; optional `animated_texture`, `modern_texture`).
- Owned emotes come from the account login as `EmoteGift{id, expireTime, grantedAt, recommendedJams[], gifterInfo}`.
- `Emote.provide()`: `{id, name, resource ("emotes/icons/<id>.webp"), animator, expireTime, expiresIn, grantedAt, grantedAtReadable, gifter, recommendedJams, loops, duration}` - `loops`/`duration` are translated strings computed from the mchorse definition (`duration * 50 ms`).
- `EmoteManager.method21()` publishes `ownedEmotes[]` (each with `active` = equipped in any slot), `freeLunarPlusEmote`, `ownsLunarPlusEmote`.
- `EmoteManager.method22()` publishes `equippedEmotes[]` from `EmoteGiftProvider.provide()`: `{emoteId, slotId, jamId|null, expireTime, grantedAt}`.

**Slots** `[LOCAL]`: 8 (`emote1..8Keybind`; wheel renders 8 segments). `add(slot, newSlot, emoteId)` with `newSlot < 0` picks the first free slot (`while (used.contains(i)) i++`); adding to an occupied slot swaps.

**Wheel** `[LOCAL]` `emote-wheel-component.js`:

- 8 segments per page, page count `ceil(emotes/8)`, wheel-scroll changes page.
- SVG 480x480, centre (240,240), outer radius 240, hole radius 97, segment `s` spans `[s*45-112.5, (s+1)*45-112.5]`.
- Centre art 78x73 at `(201,203.5)` over `circle r=97 fill rgba(19,20,26,0.20)`.
- Per segment: number label radius 210 (tangential offset -60, 20 px, `rgba(255,255,255,0.15)`), music note at radius 125 (offset -28) when the emote has a jam, preview 90x90 at radius 75.
- Equipped mapping builds `maxSlot+1` entries: `slot -> equippedEmotes.find(slotId==i)`, `emote -> emotes.find(id==emoteId)`, `jam -> jams.find(id==jamId)`.
- Hover selects, click plays, release fires `emote-wheel-release` -> `emote.selectEmote(selectedIndex)`.
- Footer: page arrows + "Page N" (65 px), then a 199x36 sky-blue "Equip Emotes" button, 35x36 settings button and 35x36 mute button (`playJams` setting).

**Playback** `[LOCAL]` `EmotesBridge.method3` (`@CallbackJS("emote")`): 500 ms debounce (`field1`), resolve slot -> `EmoteManager.method20(slot)` -> `method14(emoteId, jamId)` -> `method3(emoteId, metadata, jamId)` -> `UseEmoteRequest{emote_id, emote_metadata, emote_jam_id, emote_soundtrack_url}`; on `STATUS_OK` the emote is applied locally and the screen closes (`bridge$displayScreen(null)`). Error statuses: `STATUS_EMOTE_NOT_OWNED` -> "You do not own that emote.", `STATUS_ILLEGAL_SOUNDTRACK` -> "Invalid emote soundtrack.", else "Unknown error."; a disabled `renderEmotes` option shows `popups.emotesDisabled`.

**Preview** `[LOCAL]`: `EmoteHologram` renders the player model with the emote (`emoteOnHover`, `canHoverCosmetics`, `renderContext`, `showCompanions`, companion offsets). `HologramModelBridge.playEmote(id)` / `stopEmote(id)` toggle `EmoteHologram.method28(boolean)`.

**Locked** `[LOCAL]`: not in `ownedEmotes` -> greyed cell; free Lunar+ emote and `ownsLunarPlusEmote` flags drive the store CTA.

**Keybinds** `[LOCAL]` `ControlsSettings`: `emoteWheelKeybind` default `KEY_B`, `emote1..8Keybind` (unbound by default), `sprayWheelKeybind` default `KEY_Y`, `spray1..8Keybind`, `spraySnapKeybind`, `removeSprayKeybind`. Note doc 22 saw `KEY_G` for the emote wheel on the installed build; the Reversal tree says `KEY_B` - both are just defaults, the value is a user setting.

---

## 6. Sprays

**Data** `[LOCAL]`: `sprays.json` entries `{id, name, resource, canCover, animated, glowing, particleColor, width, height, offsetX, offsetY, durationTicks, durationMilliseconds}`. `SprayEntry.provide()` adds `texture, particleColor, animated, emissive, canCover, duration, isFreeLunarPlus`.

**Slots**: 8 (`spray1..8Keybind`, `SprayManager.field6 = 8`, 8 wheel segments). `add(slot, newSlot, sprayId)` mirrors the emote swap logic on `Set<EquippedSpray>`.

**Wheel** `[LOCAL]` `spray-wheel-component.js`: identical geometry to the emote wheel; preview is the spray texture at 70% of the 90x90 cell; no music note, no mute button; footer "Equip Sprays" + settings; release event `spray-wheel-release` -> `spray.selectSpray(index)`.

**Placement preview** `[LOCAL]` `SprayPlacementImpl` + `SprayManager`:

- While placing, `method1(timerDelta)` raycasts each frame (`method16(false, true, extension, delta)`), stores hit face, hit position and rotation, then builds `Matrix4f method28(pos, face, rotation)`:
  - translate `pos - 0.995*faceOffset + 0.5`, rotate `180 - yRot` on Y for horizontal faces then `180 + rotation` on Z; for vertical faces `-90*dir` on X, `180` on Y, `rotation` on Z; finally translate `-0.5` in each axis.
- The quad corners come from `SprayEntry.width/height` half-extents around the hit face (`Data.method1()`); each covered block centre is tested, and the placement is **valid** only when `blockCount <= 8`, the raycast hit a valid surface, and every covered block accepts the spray.
- Mouse wheel while placing adjusts `rotationOffset` by `+-2` deg (`method8(method6() + (wheel < 0 ? -2 : 2))`).
- Rotation snapping `method23`: when the option is enabled (default `sprayAlwaysSnap = true`), snap to the nearest 90 deg if within 5% of a quarter turn.
- Position snapping `method25`: with snap enabled, coordinates snap to 0.5 block within 0.1 (`method36(value, 0.5f, 0.1f)`).
- `maxActiveSprays` (`getMaxActiveSprays`, default 1) bounds the per-player `LinkedList<SprayPlacementTracker>`; older entries are evicted (`while (list.size() >= max) removeFirst()`).
- On placement: `UseSprayRequest{spray_id, pos, facing, rotation}` and, when recording, `UseSprayPush`.

**Callbacks** `[LOCAL]`: `spray(Integer slot)`, `selectSpray(Integer)`, `unequipAll()`, `remove(Integer slot)`, `showSprayLocker()`, `add(Integer slot, Integer newSlot, Integer sprayId)`.

---

## 7. Cosmetics settings

Per-category show toggles `[LOCAL]` `CosmeticCategoryType`: one `ToggleOption` per enum value named `"show" + Capitalized(name)`, default true, type `TOGGLE`, icon from the category; `canShowCosmetic()` is `parent.canShowCosmetic() && get()`, so a child tab hides when its parent is off. Changing one calls `CosmeticManager.method53()` to republish.

General settings `[LOCAL]` `GeneralSettings`:

| Option | Default | Notes |
|---|---|---|
| `renderCosmeticParticles` | true | `PI_AI01_STROKE` |
| `renderSprays` | true | `PI_PAINT_BRUSH_STROKE`; gates the spray callback |
| `renderClothCloaks` | true | `PI_EYE_ON_STROKE` |
| `renderEmotes` | true | `PI_USER_DEFAULT_STROKE` |
| `renderEmoteParticles` | true | |
| `useSimpleEmoteModels` | true | |
| `showCloakOnElytra` | true | |
| `scaleHatWithSkinLayer` | true | |
| `cosmeticRenderMode` | `EVERYONE` | enum `EVERYONE / SELF_ONLY / FRIENDS` (ids `everyone`, `self_only`, `friends`) |
| `emoteRenderMode` | `EVERYONE` | same enum |
| `sprayRenderMode` | `EVERYONE` | same enum |
| `tabLogo`, `tabBadge`, `nametagLogo`, `nametagBadge` | true | profile chrome |
| `playJams` | true | emote music |
| `ingameUiTransparency` | - | UI only |

`CosmeticRenderFilter` turns those modes and the current context into render decisions: `RENDER_COSMETICS/EQUIPPED/ALL`, `RENDER_EMOTES/ALL`, `RENDER_SPRAYS/ALL`; a scope that is not present returns false (fail closed).

Per-item options (`CosmeticSettings`, serialized into `metadata`): `clothCloak`, `flipShoulder`, `hatHeightOffset` (float), `showHatsOverHelmet`, `showOverChestplate`, `showOverLeggings`, `showOverBoots`, `showHatsOverSkinlayer`. The hat height slider is built only when the item's module exposes a `heightOffsetRange` (open range), clamped by `ThreadModuleDump67.method3`.

Bug to avoid porting `[LOCAL]`: `CosmeticSettings.method2` writes `showHatsOverHelmet: true`, `showOverChestplate: true`, ... when the value is **false**, and removes them when true, so a disable/enable round-trip through JSON comes back as enabled (`method1` defaults absent to true).

---

## 8. Badges, capes, profile

**Badges** `[LOCAL]`:

- `badges.json` (42 repo / 46 current): `{id, name, description, resource, releasedAt, animated}`; animated badges load `<file>.gif` instead of `.webp` (`BadgeManager.method4`).
- `BadgeManager extends ItemMapHandler<Integer, Gui2Handler2>`; `ownedBadges` from login (`OwnedBadge{badge, grantedAt, expiresAt, expirationReason, isLunarPlus}`) is published as `ownedBadges[]` with `expiresAt/expiresIn`, `grantedAt/grantedAtReadable`, `expirationReason`, `isLunarPlus`.
- Equipping: `BadgeBridge.method2(Integer index)` -> `BadgeManager.method4(index)` -> `EquipBadgeRequest{badge_id}`; `index == -1` unequips.
- Badges render in the nametag/tab/profile chrome per `tabBadge` / `nametagBadge`; the badge also travels in `Outfit.badge_id`.

**Capes** `[LOCAL]` `VanillaCapeManager`: reads `vanilla_capes.json` asynchronously from the data dir (`[{hash, name, rarity}]`), keyed by the cape texture path segment (SHA-1 of the name on old MC versions), and renders a rarity-coloured tooltip name: `UNCOMMON` rgb(98,214,90), `RARE` rgb(56,194,224), `EPIC` rgb(179,0,224), `LEGENDARY` rgb(255,187,0), `MOJANG` rgb(224,41,43).

**Profile/account UI**: the Lunar+ logo/badge colours (`lunarPlusColor`, `lunarPlusLogoColor`, `logoAlwaysShow`) are part of the player cosmetic profile and are edited through the `v.lunarPlus.*` bridge (`setColor`, `setLogoColor`, `hidePlus`). The profile itself is the `profile.js` web bundle; the Java-side data is `BadgeManager` + `OutfitManager` + `CosmeticManager`.

---

## 9. Data flow

### 9.1 Metadata -> slot -> request -> renderer

```
assets/lunar/cosmetics.json
  -> CosmeticManager.method2()  (Gson TypeToken<List<CosmeticIndexEntry>>)
  -> Map<Integer,CosmeticIndexEntry> field10        // id -> entry (resource rewritten to lunar-jit:)
  -> CosmeticCategoryType.provide()                 // tab tree JSON, per-tab owned/new counts
  -> Locker JS grid (185x225 cells)                  // category + colors + tags + search + sort
  -> owned list (LoginResponse / PlayerCosmeticsPushV2)
  -> CosmeticManager.method58() Map<Long,OwnedCosmetic>
  -> CosmeticMetadata(owned, optionsJson)
  -> Outfit { cosmetics[], skin_hash, badge_id }
  -> CosmeticService.updateOutfit(UpdateOutfitRequest)   // websocket, optimistic; response body empty
  -> server -> PlayerCosmeticsPushV2 / RefreshCosmeticsPush / LoginResponse
  -> OutfitManager per-player ConditionalOutfitTree
  -> CosmeticLayerRenderer / EmoteRenderLayer / SprayManager render
```

Key detail: `CosmeticIndexEntry.Data` (a Gson `TypeAdapter<String>` on `resource`) strips the namespace and prefixes `lunar-jit:`, so every catalogue resource is a JIT asset path by the time the UI sees it.

### 9.2 Websocket service requests (self)

| Request | Trigger | Class |
|---|---|---|
| `UpdateOutfitRequest{outfit}` | equip/unequip, option change, rename, favourite | `CosmeticService` via `Outfit.method3()`; `OutfitManager.method12/13` |
| `CreateOutfitRequest{name}` | "Create new outfit" | `OutfitManager.method7` |
| `DeleteOutfitRequest{outfit_id}` | delete outfit | `OutfitManager.method8` |
| `SelectOutfitRequest{outfit_tree}` | set default / apply outfit | `OutfitManager.method9` |
| `FavoriteCosmeticRequest{cosmetic_id}` / `UnfavoriteCosmeticRequest` | star | `CosmeticsBridge.method20` |
| `UpdateEquippedEmotesRequest{equipped_emotes[]}` | emote slot add/remove/swap | `EmoteManager.method5` |
| `UseEmoteRequest{emote_id, emote_metadata, emote_jam_id, emote_soundtrack_url}` | play emote | `EmoteManager.method4` |
| `StopEmoteRequest` | stop | `EmoteManager.method11` |
| `UpdateEquippedSpraysRequest{equipped_sprays[]}` | spray slot add/remove/swap | `SprayManager.method2` |
| `UseSprayRequest{spray_id, pos, facing, rotation}` | place spray | `SprayManager.method2(UUID, tracker, max, true)` |
| `RemoveSprayRequest{pos}` | expire/remove | `SprayManager.method5` |
| `EquipBadgeRequest{badge_id}` | badge equip | `BadgeBridge` / `OutfitManager.method9` |

### 9.3 Apollo path (other players, NPCs)

`CosmeticApolloHandler extends ApolloModuleHandler("cosmetic","Cosmetic")` handles `[LOCAL]`:

`EquipNpcCosmeticsMessage`, `UnequipNpcCosmeticsMessage`, `ResetNpcCosmeticsMessage`, `DisplaySprayMessage`, `RemoveSprayMessage`, `ResetSpraysMessage`, `StartNpcEmoteMessage`, `StopNpcEmoteMessage`, `ResetNpcEmotesMessage`.

`EquipNpcCosmeticsMessage` carries `npc_uuid`, `copy_local_cosmetics`, `cosmetics[]` with per-item options (`HatOptions{show_over_helmet, show_over_skin_layer, height_offset}`, `CloakOptions{use_cloth_physics}`, `PetOptions{flip_shoulder}`, `BodyOptions{show_over_chestplate, show_over_leggings, show_over_boots}`). `DisplaySprayMessage` carries `{location, facing, rotation, duration, spray_id}`; the handler converts duration ms to ticks (`/50`) and registers a placement with a 100-spray server cap.

---

## 10. Delta vs our repo

### 10.1 What we already have `[LOCAL]`

| Area | File | State |
|---|---|---|
| Locker shell | `java/ojbs-helper/src/OjbsScreen.java` | 8 tabs: HUD, Mods, Cosmetics, Emotes, Apollo, Settings, Waypoints, Staff; palette, rail, rounded rects, scrollbars, chips, toggles |
| Cosmetics tab | same, `drawRailCosmetics()` / `drawCosmeticsContent()` | **text only**: one "Appearance" section and a `\n`-split text panel from `OjbsHelper.getCosmeticsPanel()` / `setCosmeticsPanel()`; nothing interactive |
| Emotes tab | same, `drawRailEmotes()` / `drawEmoteGrid()` / `drawEmoteFooterBar()` / `drawEmoteWheel()` | 5x4 grid, paging, play button, 8-sector radial wheel held on `V`, dead zone 10, radius `min(64, span/5)`, release emits `OjbsHelper.addModEdit("emote","wheel",id)` |
| Catalogue | `crates/ojbs-cosmetics/src/catalog.rs` | `CatalogQuery{category, geckolib, name, asset_present, sort, limit}`, `DEFAULT_QUERY_LIMIT = 200`, ASCII table printer |
| Catalogue entry | `crates/ojbs-core/src/cosmetics.rs` | id, name, resource, category, index_type, morph, geckolib, special, animated, colors, tags, **slots**, scalable |
| Wardrobe | `crates/ojbs-cosmetics/src/wardrobe.rs` | 24-slot `Slot` enum, `PET_LIMIT=2`, `GADGET_LIMIT=2`, `SLOT_LIMIT_DEFAULT=1`, outfits with atomic JSON persistence, `validate_equip/equip/unequip/save/load/rename/delete` |
| Emotes | `crates/ojbs-cosmetics/src/emotes.rs` + `clips.rs` | `EmoteSpec`, `MeshSpec`, `EmoteCatalog`, `EmoteClipIndex` |
| Sprays/badges | `crates/ojbs-cosmetics/src/sprays.rs` | `SpraySpec`, `BadgeSpec`, `facing_normal`, `spray_quad` geometry |
| Renderer | `crates/ojbs-render/src/*` | WebP decode, atlas, bobj/obj/gecko/molang, skin, display model, cloth, emote animation - the 3D ingredients already exist |

### 10.2 What is missing

1. **Preset/slot compat engine** - `Wardrobe::compat_rules()` only returns per-slot counts; no `compat.json` parsing, no `slots`/`default_slots`/`presets`, no matcher strings, no eviction result.
2. **Metadata schema parity** - the repo `cosmetics.json` snapshot lacks `slots[]` and `compatibilityPreset` (present on all 5,866 entries of the current textures copy), and its `compat.json` is the old 7-preset schema (1,397 B) while the current file is the 10-preset slot schema (3,036 B). Mixing the two snapshots leaves 8 of 9 referenced presets unresolved.
3. **Item-state flags** - `CatalogRow` has no `owned`, `active`, `isFavorite`, `isKnown`, `expireTime`, `grantedAt`, `isFreeLunarPlus`.
4. **Real Cosmetics tab** - category rail/tree, grid, search, sort, filter chips, selection panel, Equip/Favorite actions.
5. **3D preview + equipped emote/spray state** - camera presets, drag/rotate/zoom, dummy player, per-category display; `HologramCameraPresetLegacy` has no counterpart here. The emote wheel UI exists but there is no 8-slot equipped model, no `EmoteGiftProvider` equivalent, no per-slot add/remove/swap and no jam ids.
6. **Spray wheel + placement validation** - only `spray_quad` geometry exists; no rotation/snap/covered-block count, no max-active list.
7. **Settings surface** - no per-category show toggles, no render modes (`EVERYONE/SELF_ONLY/FRIENDS`), no `renderSprays/renderEmotes/renderClothCloaks/useSimpleEmoteModels` wiring.
8. **Badges/capes UI** - badge catalogue exists in Rust, but no equipped badge, no badge equip call, no cape rarity tooltip.

### 10.3 Top-8 build order

`S` <= half a day, `M` = 1-2 days, `L` = 3+ days. Each item is independently shippable.

| # | Size | Work | Exact file(s) |
|---|---|---|---|
| 1 | **S** | Port the compat engine: parse both schemas, compile presets (DAG + cycle check), `default_slots`, `slots` with limits; `equip(selected, equipped) -> (new, evicted)` returning the eviction reasons for the toast. | new `crates/ojbs-cosmetics/src/compat.rs`; export from `crates/ojbs-cosmetics/src/lib.rs`; tests beside it |
| 2 | **M** | Metadata parity: add `compatibility_preset`, `item_material`, `hide_on_profile_external`, `released_at` to the catalogue entry; refresh the bundled `cosmetics.json`/`compat.json` to the current 5,866/10-preset schema (or ship the old schema behind a version tag). | `crates/ojbs-core/src/cosmetics.rs`, `crates/ojbs-cosmetics/src/catalog.rs`, `assets/lunar-metadata/**` (new files only) |
| 3 | **M** | Item state + list modes: `owned/active/is_favorite/is_known/expire_time/granted_at/is_free_lunar_plus` on `CatalogRow`; `Owned / Filter / Search` modes; Animated/Scalable chips; 14 colours; tags; the 6 sort comparators with favourite-first; the tokenised fuzzy search. | `crates/ojbs-cosmetics/src/catalog.rs`, `crates/ojbs-core/src/cosmetics.rs` |
| 4 | **L** | Real Cosmetics tab: category rail from the 27-node tree (top-level 9), virtualised grid 185x225 gap 10 with 16 px scrollbar compensation, per-tab owned/new badges, Equip/Favorite action row, conflict toast. | `java/ojbs-helper/src/OjbsScreen.java` (+ `OjbsHelper.java` bridge strings) |
| 5 | **L** | 3D preview panel: 14 camera presets, `zoom 0.65`, DUMMY display, drag-rotate / right-drag pan / middle-click reset / wheel zoom, one drag owner; render through the existing skin/display/gecko pipeline. | new `crates/ojbs-cosmetics/src/preview.rs` (camera math) + `crates/ojbs-render/src/display_model.rs`; panel in `java/ojbs-helper/src/OjbsScreen.java` |
| 6 | **M** | Emote slots: `EquippedEmote{emoteId, slotId, jamId}` set with 8 slots, add/swap/remove, publish `ownedEmotes/equippedEmotes`, wire the existing wheel to real ids and pages (8/page), jam indicator, mute toggle. | `crates/ojbs-cosmetics/src/emotes.rs`, `java/ojbs-helper/src/OjbsScreen.java` |
| 7 | **M** | Spray slots + placement preview: 8-slot `EquippedSpray` set, wheel reusing the emote wheel geometry, rotation `+-2` deg per wheel notch, 90 deg snap within 5%, 0.5-block snap within 0.1, valid only when covered blocks `<= 8`, max-active list. | `crates/ojbs-cosmetics/src/sprays.rs`, `java/ojbs-helper/src/OjbsScreen.java` |
| 8 | **S-M** | Settings + badges: per-category show toggles, render modes enum, `renderSprays/renderEmotes/renderClothCloaks/useSimpleEmoteModels`, hat height offset slider; badge equip + cape rarity tooltip. | `java/ojbs-helper/src/OjbsScreen.java`, `crates/ojbs-cosmetics/src/sprays.rs`, `crates/ojbs-core/src/config.rs` |

Ordering rationale: 1-3 make the data honest (nothing in the UI can be correct before slots and state exist); 4-5 give the first screen with a preview; 6-7 reuse the wheel already in `OjbsScreen`; 8 polishes.

---

## 11. Limits and open questions

- The React tree is minified; exact flex widths of the locker columns are runtime layout, not literals. The numbers above are the ones the source actually states (cell sizes, wheel radii, modal size, preview zoom).
- Outfit-count limit is server policy; no client cap was found. `[INFERRED]`
- `Field6 = 8` in `SprayManager` is declared but not referenced in that file; the 8-slot reading rests on the 8 keybinds, the 8-segment wheel and the equipped-set swap code. `[LOCAL]` + `[INFERRED]`
- `CosmeticCategoryType` is 27 in the Reversal tree; doc 33 counted 28 on the installed jar (one newer category). `[LOCAL]` for 27, mismatch noted.
- Doc 33 read `l1 = 198` as a panel width; this pass proves it is the `OUTFITS_TAB` `itemHeight` (`itemHeight:l1` in `index5.js`). Correction, `[LOCAL]`.
- Doc 33 described `compat.json` with `compatible/incompatible` presets; the current textures copy uses `slots/default_slots/presets`. The repo snapshot still matches the old description. Both are documented in section 3.9.
- The exact mapping from `HologramCameraPresetLegacy` rotation list to the final matrix is from prior bytecode reading (doc 33 section 3), not re-disassembled in this pass.

---

## 12. Evidence index

Primary evidence read in this pass: `CosmeticsScreen`, `CosmeticsBrowserWidget`, `CosmeticsBridge`, `EmotesBridge`, `SpraysBridge`, `OutfitBridge`, `BadgeBridge`, `CosmeticPreviewBridge`, `HologramModelBridge`, `CosmeticHologram`, `EmoteHologram`, `Holograms2`, `HologramCameraPresetLegacy`, `CosmeticCategoryType`, `CosmeticIndexEntry`, `CosmeticMetadata`, `OwnedCosmetic`, `CosmeticSettings`, `CosmeticSlot`, `CosmeticType`, `CosmeticCompatibility`, `CosmeticCompatibilityPreset`, `CosmeticMatcher`, `CosmeticManager`, `CosmeticPreviewManager`, `Outfit`, `OutfitManager`, `EmoteManager`, `EmoteGiftProvider`, `EmoteGift`, `Emote`, `SprayManager`, `SprayEntry`, `SprayPlacementImpl`, `SprayPlacementTracker`, `BadgeManager`, `OwnedBadge`, `VanillaCapeManager`, `CosmeticApolloHandler`, `ControlsSettings`, `GeneralSettings`, `InternalSettings`, `Module2`, `AbstractCosmetic`, `HeightOffsetModuleType`, `CosmeticRenderFilter`, `RenderScope`, `LockerSection`, `LockerSectionLegacy`, `LockerContextLegacy`; the Locker bundles `index5.js`, `wheel.js`, `emote-wheel-component.js`, `spray-wheel-component.js`, `cosmetic-preview-modal.js`, `cosmetic-preview-escape-menu.js`, `locker-settings.js`, `responsive-modal.js`, `sort-popover.js`, `tab-filter-options.js`; the metadata files listed in the header; and this repo's `OjbsScreen.java`, `OjbsHelper.java`, `crates/ojbs-cosmetics/src/*`, `crates/ojbs-core/src/cosmetics.rs`, `crates/ojbs-render/src/lib.rs`.
