# 33 - Lunar in-game cosmetics UI (Locker / wardrobe) on 1.8.9, reverse-engineered

Research desk, read-only. `[LOCAL]` = read from this machine (class bytecode, asset JSON, launcher JS, repo file); `[INFERRED]` = deduced from cited facts. No Lunar code or asset bytes are reproduced here - only class/method names, callback names, constants and behaviour.

Sources actually read: `%TEMP%\lunar-re` (19,499 classes from `lunar.jar`), `%TEMP%\lunar-src`, `lunar-lang.jar`, `%USERPROFILE%\.lunarclient\textures\assets\lunar\cosmetics.json` (5,866 entries) + `cosmetics\compat.json`, `%USERPROFILE%\.lunarclient\ui\3e187ab1...\static\{index5.js, locker-settings.js, locker-exit-button.js}`, plus docs 08/16/20/22.

Bytecode was read with a local class-file disassembler (constant pool, code, `BootstrapMethods`, `RuntimeVisibleAnnotations`) because only a JRE is installed on this machine - no `javap`.

---

## 1. Class map

The Locker is a **web (React) overlay** rendered by the Rewind driver on route `/locker`; the Java classes below are the data providers and bridge callbacks behind it. Short names expand to `com.moonsworth.lunar...` package paths.

| Role | Class | Evidence |
|---|---|---|
| Locker entry point (keybind) | `ui.osr.vvalhkxczivprj` | strings `lunar.key.openCosmeticsLocker`, `lunar.key.categories.cosmetics`; implements `rldhlferwdznsa/mkkxfypljxnvgv` `[LOCAL]` |
| Settings-section registry | `ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.ggiklkyijfxfej` | `xkfugjdyhxvvuk(section)` maps ids: `cosmetics`, `outfits`, `lunarPlus`, `emotes`, `badges`, `savedSkins`, `sprays` `[LOCAL]` |
| Cosmetics page bridge | `...rcdsqcxfgdihkj.fexhfnhqvgltkl` | `@CallbackJS` methods: `getCosmeticData`, `updateCosmeticOption`, `sync`, `updateContext`, `requestData`, `markAllAsSeen`, `markAsSeen`, `unequipAll`, `showCosmeticLocker`, `toggleCosmetic`, `previewCosmetics`, `setCosmeticFavorite` `[LOCAL]` annotations |
| Outfits page ("Fits") | `...rcdsqcxfgdihkj.hvrejofnrtsnoa` | registered for section `outfits` `[LOCAL]` |
| Lunar+ page | `...rcdsqcxfgdihkj.ubeoiuascmkwdh` | section `lunarPlus` `[LOCAL]` |
| Emotes page | `...rcdsqcxfgdihkj.gowssjewlooojy` | `@CallbackJS`: `emote`, `selectEmote`, `showEmoteLocker`, `unequipAll`, `remove`, `add` `[LOCAL]` |
| Badges page | `...rcdsqcxfgdihkj.elqjugcomphhae` | section `badges` `[LOCAL]` |
| Saved skins page | `...rcdsqcxfgdihkj.gqltuanwwlhfez` | section `savedSkins` `[LOCAL]` |
| Sprays page | `...rcdsqcxfgdihkj.dhrwkhyrrhuloy` | `@CallbackJS`: `spray`, `selectSpray`, `unequipAll`, `remove`, `showSprayLocker`, `add` `[LOCAL]` |
| JS data provider (JSON sink) | `ui.osr.ofrhfjxikaotcn.xjjsgzogutwdlq` | `bjxijvrvbzcptu(String, Object)`, `clear()`, class-value provider map `[LOCAL]` |
| Category list enum | `...ygkraympifupqu.pculonbxhqvryb` | 28 values (§5), fields `name`, `parent`, `renderAs`, `display`, `iconPath`, `storeLinkName`, `children` `[LOCAL]` |
| Catalog entry (source JSON) | `...ygkraympifupqu.bcphmverwqzrse` | `getId`, `getName`, `getCategory`, `getColors`, `fmnonxpatzbavx`, `wsgguwzyxivswf` `[LOCAL]` |
| Cosmetic item | `...ygkraympifupqu.wybdbbojwkneor` | `getId` (long), `lsdichcwpbgdvl()` -> type enum, `isExpired`, `zawoezhajuvkuk()` -> JSON `[LOCAL]` |
| Selected instance | `...ygkraympifupqu.ualxlqyeaowwql` | wraps item + option `JsonObject`; `wkgrmgdzgbgcjh()` -> geckolib metadata `Struct` `[LOCAL]` |
| Locker model (3D preview) | `ui.osr.dkciindzhpdjsx.pumwaeauzhhggw.yabcsvbtwbaapn` | extends `vnqszagfspnlax`; fields `uuid`, `ikfbwltpmehfgn`, skin source, `display`, `bhuwqbnlxxpedr[]`, display type `fsusbidguwqkat` `[LOCAL]` |
| Preview display presets | `...pumwaeauzhhggw.yvaaraequvksns` | 14 enum values, each `(id, scaleFactor, List<Vector4f> rotation, xOffset, yOffset, zoom)` `[LOCAL]` |
| Preview skin source | `...pumwaeauzhhggw.kvlqxgwcxhetgc` | `SELF`, `ASTRONAUT`, `ASTRONAUT_DARK`, `WHITE` + `skinLocation`, `skinType` `[LOCAL]` |
| Preview item entry | `...pumwaeauzhhggw.bhuwqbnlxxpedr` | `name`, `type`, `JsonObject`; `id()` int `[LOCAL]` |
| Display-type enum | `...ygkraympifupqu.eewewowkwyiwud.fsusbidguwqkat` | `IN_WORLD`, `IN_WORLD_PLAYER_MODEL`, `IN_COSMETIC_PLAYER_MODEL`, `IN_COSMETIC_PLAYER_GUI_MODEL`, `IN_COSMETIC_PLAYER_GUI`, `IN_FIRST_PERSON` `[LOCAL]` |
| Preview renderer | `ui.osr.dkciindzhpdjsx.dvwenmbrkyshsa.hyfuphhdpcwrls` | `svfsbisggsjdbc(widget, Consumer)`, camera setup, model draw `[LOCAL]` |
| GL target for preview | `ui.osr.fsfekafjmddjkw.pcysfyjgodzmpn` | framebuffer/texture wrapper used by `vnqszagfspnlax.zkmfumcbtntndx(matrix)` `[LOCAL]` |
| Preview entry record | `...dqgeqmpvarvflu.rcvryiijbzpaos` | `cosmeticId`, `gxtnrxvlliunbz` handle, two `pvcieuomwxdgdf` poses, `jdohhdhopzjyph$ljopaihualioln` animation `[LOCAL]` |
| Pose record | `...dqgeqmpvarvflu.pvcieuomwxdgdf` | float accessors (6 floats) per bone transform `[LOCAL]` |
| Cosmetic store / manager | `fezrnkshcocqyz.ptqluowbnpxkso.jmkmslxjuxulpd` | owned/equipped/expiry maps, `ujfuhzbbysdbzq(LoginResponse)`, `arcnnxviresmpi(item)` -> `EquippedCosmetic` `[LOCAL]` |
| Player cosmetic profile | `...ptqluowbnpxkso.uamwahtjxsovzt` | per-UUID `fxtykuhrhzgdox` + `pjbodaukxgrytt` tree; `szbixbangmasev(item)Z` "is equipped" `[LOCAL]` |
| One outfit / profile | `...ygkraympifupqu.wospsvkpidfirw.fxtykuhrhzgdox` | `sync()`, `tgypykhpcgsjei(Outfit)`, `smolobnnukcaav(EquippedCosmetic)`, `phbenedodzjbpa(item)` `[LOCAL]` |
| Outfit tree | `...wospsvkpidfirw.pjbodaukxgrytt` | conditional outfits + default; `ohurehwdewptbj(OutfitTree)` `[LOCAL]` |
| Compat / slot table | `...unlyjennzomsux.uxibiwmefcuctj` | loads `compat.json` (`"Loading cosmetic compatibility json"`), `mrmvyparodnvrl(item)` -> `Set<String>`, `kqdifdslcqnwee(slot)` -> priority int, `{material}` template, `dragon_wings` alias, `any` `[LOCAL]` |
| Wire service | `ydptiubsdwnvdh.bwpwajiczcwmzt` | `ursheptzmoabby()` -> `CosmeticService$Interface` `[LOCAL]` |

`[INFERRED]` The Java "Locker" pages listed above are the data/bridge half only; the visual tree lives in `index5.js` (React). Nothing in the jar draws the Locker grid.

---

## 2. Layout

`[LOCAL]` from `index5.js` and the small locker chunks unless tagged.

- **Tabs** (`N` enum, `index5.js`): `COSMETICS, EMOTES, OUTFITS, SPRAYS, NAMETAG, SKIN_CHANGER, JAMS`. Dispatch: `COSMETICS -> el`, `EMOTES|JAMS -> dl`, `NAMETAG -> wl`, `SPRAYS -> Kl`, `SKIN_CHANGER -> Zl`, `OUTFITS -> Ml`.
- **Cosmetic list state** (`dt` enum): `OWNED=0`, `FILTER=1`, `SEARCH=2` - the list has exactly three modes, not a combined query.
- **Settings modal**: 900 x 600 px (`responsive-modal` width/height in `locker-settings.js`), option scopes whitelisted to `interfaceOptions, cosmeticOptions, emoteOptions, sprayOptions`.
- **Exit button**: square 36/38/40 px (`sm`/`md`/`lg`), radius `var(--spacings-radii-2)`, background `--colors-neutrals-space-3`, hover tint `redstone-red-alpha-5`, glyph colour `#B1B3C0` -> `redstone-red-11`; 20x20 SVG cross.
- **Virtualised item grid** (`index5.js`): absolutely positioned inner grid, `transform: translateY(startRowIndex * rowHeight)`, `gridTemplateColumns: repeat(cols, minmax(minItemWidth, 1fr))`, dynamic `gap`, `bufferSize` overscan rows. Column count is derived from the viewport width, `[INFERRED]` so the wardrobe reflows.
- **Option columns**: a 2-column option grid `repeat(2, 1fr)`, `minWidth: 240px`, `maxHeight: 260px` with `overflowY: auto`; second variant wraps with the same 2 columns.
- **Item cell**: no fixed pixel size in the Java or JS source read - width comes from `minItemWidth` and the row height from content; `[LOCAL]` the preview thumbnail is the 3D viewport, not a sprite.
- **Item icon sizes** (category glyphs, doc 16 §1.3): cosmetic category icons are 40x40 (18 files), 32x32 (6), 28x28 (2), plus 20x20/16x16 for back/cart/padlock.
- **Search field**: present in the cosmetics page chrome (`searchPlaceholder`); `OjbsScreen` uses `SEARCH_H = 16` for the same row.
- **Tooltips / toasts**: equip conflicts surface as a toast string `"<x> was unequipped as it is incompatible with <y>"` (bridge message, doc 08), plus `purchase_lunar_plus` popups.
- **Equip button states** come from the per-item payload `{id, name, type, metadata, seen, active, owned, options, cosmetics, preview}`: `owned` gates the button, `active` switches Equip/Unequip, `seen` drives the "new" bubble. `[LOCAL]` field names; `[INFERRED]` exact button labels from the tour copy "Equip the Cosmetic by clicking on the 'Equip' button."
- **Tour copy** (`index5.js`): "Browse Cosmetics", "Select a Cosmetic", "Equip the Cosmetic"; footer entries "Unequip All Sprays", "How to equip Cosmetics/Emotes/Sprays".
- **Preview viewport**: sized by the widget bounds; camera height = `viewportHeight / 1.9 * scale` (§3).

`[LOCAL]` `l1 = 198` sits next to the tab enum in `index5.js`; `pt = 16`, `J = 8` are spacing constants in the same module. `[INFERRED]` 198 is a panel/nav width.

---

## 3. Preview renderer

**Widget stack.** `yabcsvbtwbaapn` extends `vnqszagfspnlax` (drag/zoom state, GL target, visible/tick), which owns a `pcysfyjgodzmpn` offscreen target and delegates model drawing to `hyfuphhdpcwrls`.

**Camera transform** - `[LOCAL]` bytecode in `hyfuphhdpcwrls` (matrix method taking `povizmdrmipxwd` + widget), in emission order:

1. `translate(w.centerX + display.xOffset * width + widget.panX, -w.centerY + height/2 + widget.panY + display.yOffset * height, 0)`
2. `scale(-cameraScale, cameraScale, cameraScale)` - X is negated (mirror), Y/Z positive
3. `rotate(180 deg about Z)` - `xvwwixxaycqrau(0,0,180)`
4. `rotate(displayPreset[i])` for each `Vector4f(angle, x, y, z)` in order - `DEFAULT` = 20 deg about X, then -90 deg about Y, then 135 deg about Y
5. `rotateX(pitch)` and `rotateY(yaw)` from the widget, each only when non-zero and when the widget allows that axis
6. static view accumulators: `playerViewY = 180 + yaw`, `playerViewX = pitch`; per preset `playerViewX += angle * x`, `playerViewY += angle * z`

`cameraScale = display.zoom * widget.zoom`, and `cameraHeight = viewportHeight / 1.9 * cameraScale` `[LOCAL]`. Zoom is clamped against `1.5` (HiDPI branch: when the GPU backend is OpenGL and GUI scale < 1.5 the icon scale is doubled, else 1) `[LOCAL]` `iapcoodrpeccyg`.

**Display presets** - `[LOCAL]` `yvaaraequvksns.<clinit>` (scaleFactor is the same `3.8333333` for every preset):

| Preset | rotation list (deg, axis) | xOffset | yOffset | zoom |
|---|---|---:|---:|---:|
| `FRONT` | identity | 0.5 | 0.0 | 1.0 |
| `BACK` | 180 Y | 0.5 | 0.0 | 1.0 |
| `DEFAULT` | 20 X, -90 Y, 135 Y | 0.5 | 0.0 | 0.9 |
| `SUITS` | 20 X, -90 Y, 135 Y | 0.5 | 0.0 | 0.75 |
| `HAT` | 20 X, 135 Y | 0.5 | 0.4 | 1.35 |
| `CLOAK` | 20 X, 135 Y | 0.55 | -0.15 | 1.35 |
| `WING` | 20 X, 135 Y | 0.6 | 0.0 | 0.8 |
| `SHOES` | 20 X, -90 Y, 115 Y | 0.5 | -0.75 | 1.6 |
| `BELT` | 20 X, -90 Y, 115 Y | 0.5 | -0.275 | 1.75 |
| `NECK` | none | 0.5 | 0.0 | 1.0 |
| `BUST` | 20 X, -90 Y, 115 Y | 0.5 | 0.2 | 1.65 |
| `DUMMY` | 20 X, -180 Y, 145 Y | 0.5 | 0.0 | 0.9 |
| `WRIST` | 70.5 X | 0.65 | -0.25 | 2.0 |
| `ITEM` | 70.5 X | 0.35 | 0.0 | 0.9 |

**Input** - `[LOCAL]` `vnqszagfspnlax`:
- Left-drag: `yaw = -(mouseX - dragStartX)`, `pitch = -(mouseY - dragStartY)` (radians via `mlrchuglmitnky.egltjvsrerfccw`), each gated by a per-widget allow flag.
- Right-drag: pan (`posX/posY`); middle-click (`button == 2`) or `reset()` zeroes pan, yaw, pitch and the zoom offset.
- Only one widget in the screen owns a drag at a time (static `ydfxvrfihwruif`), and dragging is suppressed while another screen consumes input.

**Posing** - the preview reuses the same GeckoLib layer/state machine as the world render (doc 20 §3), driven by the display type enum, with skin source `SELF` (the player's own skin) or `ASTRONAUT`/`ASTRONAUT_DARK`/`WHITE` placeholder skins. Emote previews set the emote id/metadata (`getEmoteId`, `getEmoteMetadata`), which routes into the emote animator (doc 22 §2).

**How it differs from the in-world render** - `[LOCAL]` enum `fsusbidguwqkat` separates the contexts by predicate: `isInWorld()` (`IN_WORLD`, `IN_WORLD_PLAYER_MODEL`), `isOnPreviewModel()` (`IN_COSMETIC_PLAYER_MODEL`, `IN_COSMETIC_PLAYER_GUI_MODEL`), `isInGui()` (`IN_COSMETIC_PLAYER_GUI`), `isFirstPerson()`, `isUsesPlayer()`. `[INFERRED]` The world path applies the player's live bone matrices and world pose; the GUI path applies the fixed preset rotation, camera constants and offscreen target above, so a cosmetic can look different only through transform/context - the model, texture and animation pipeline is shared. `[LOCAL]` Lighting: the GUI path sets a flat white `svxdvokzgagbyi(1,1,1,1)` colour and no world lightmap; the preview depth is pushed to `-5.0` on newer client versions (`xqjpvupnwspita.CURRENT >= 1835204615`).

Numbers `18352046xx` in the bytecode are version-gate constants compared against `xqjpvupnwspita.CURRENT`; they are not colours or sizes.

---

## 4. Equip flow

`[LOCAL]` proven end to end by bytecode + `BootstrapMethods` resolution:

1. **JS calls** `toggleCosmetic(id)` (`@CallbackJS` on `fexhfnhqvgltkl.hpirqzidhngnqz(I)`).
2. **Resolve the item**: `uamwahtjxsovzt` (the profile manager) is looked up, and the callback runs `dhfhkxuistphtn(id, pjbodaukxgrytt)` (bootstrap 13).
3. **Resolve the instance**: from the local player's `fxtykuhrhzgdox.khznllajptwxas()` (equipped list) by id, else from the global registry `jmkmslxjuxulpd.ctxslevslcpeci()` (`Map<Long, item>`), wrapped as `ualxlqyeaowwql(item, new JsonObject())`.
4. **Reconcile**: `mwgjanwxwbijbp(selected, equippedList, true)` returns the new list - it removes every equipped item whose slot set collides with the selected item's slots (unless already kept), honours per-slot limits, de-duplicates the same type, and expands a GeckoLib definition's extra slots. A conflicting item is reported by the toast in §2.
5. **Mutate + sync**: the profile's list is replaced and `fxtykuhrhzgdox.sync()` runs.
6. **Network**: `sync()` calls `qwamsgckoxbbgc(bwpwajiczcwmzt)` which builds `UpdateOutfitRequest.newBuilder().setOutfit(exmzxjnqzyfseo()).build()` and invokes `CosmeticService$Interface.updateOutfit(controller, request, callback)`.
7. **Response**: `dsvliqdxeirocx(UpdateOutfitResponse)` has an **empty body** - the client does not reconcile or roll back from the response.
8. **Appearance update**: the server is the authority; other players receive `PlayerCosmeticsPushV2{player_uuid, logo_color, plus_color, logo_always_show, conditional_cosmetics[], default_cosmetics[], badge_id, outfit_uuid}`, and the equipping client receives `RefreshCosmeticsPush` / a fresh `LoginResponse`. `[LOCAL]` message shapes; `[INFERRED]` which push targets whom (server policy).

**Optimistic UI**: `[LOCAL]` local list mutation precedes the RPC and the response handler is a no-op, so the UI shows the new state immediately and a rejected request is only corrected when the server refreshes. `[INFERRED]` from steps 5-7.

**Other mutations from the same page**: `FavoriteCosmeticRequest{cosmetic_id}` / `UnfavoriteCosmeticRequest{cosmetic_id}` (the only other `CosmeticService` calls in `fexhfnhqvgltkl`); `unequipAll` clears the profile list and syncs the same way.

**Local broadcast/telemetry**: `jmkmslxjuxulpd.klqylauvtaiffp()` rebuilds a `PlayerCosmeticsPushV2` for every tracked UUID and, only while `ailitlljkntvfu.isRecording()` is true, hands it to the recorder (`...$qazlyburmmkmbk.nmuwwzerkmimwv(Message)`). The equipped list itself is `gwigffoojklvpc(uuid)`, mapped through `arcnnxviresmpi(item)`.

---

## 5. Ownership and state model

**Owned** `[LOCAL]` `jmkmslxjuxulpd.ujfuhzbbysdbzq(LoginResponse)`:
- `owned_cosmetics[]` -> `OwnedCosmetic{cosmetic_id, granted_at, expires_at, expiration_reason, gift_info}`.
- Expiry is stored as `expires_at.seconds * 1000` ms; no `expires_at` means `-1` (permanent).
- `has_all_cosmetics_flag` grants everything (tester/artist accounts) - the code then walks the whole registry and marks each entry owned.
- `favorite_cosmetic_ids[]` -> favourite set (`uorkghujdaekgu`).
- `lunar_plus_free_cosmetic_ids[]` -> the free Lunar+ list (`wcrnxflgmbejtv`).
- `discord_rewards`, `discord_tag_rewards` -> separate lists (`rryelqtjbvbmup`, `elfgjysgggfuek`).
- Equipped state per player is a `kgczzohdqblkxd` record (logo colour, plus colour, logo-always-show, badge, cosmetic list), keyed by UUID.

**Equipped vs owned** `[LOCAL]`: ownership is `Set<item>` + `Map<Long,item>`; equipped is the profile's `List<item>` (`fxtykuhrhzgdox`), and a per-type equipped check is `uamwahtjxsovzt.szbixbangmasev(item)` (contains in that list).

**Locked / gated**:
- Not owned -> the item still appears in the catalogue with `owned:false` (the JS payload carries both flags) and the Equip button is gated `[INFERRED from payload fields]`.
- Lunar+ gating: the JS reads `v.lunarPlus` and shows `purchase_lunar_plus`; the Java side exposes the free Lunar+ list. `[LOCAL]`
- Rank / badge gating: `rank_name` and `badge_id` come from the login/push; badges are a separate manager (doc 22 §5). `[LOCAL]`

**Compat rules** `[LOCAL]` `compat.json` + `uxibiwmefcuctj` + `mwgjanwxwbijbp`:
- 24 slot ids: `head, halo, eyes, face, neck, chest, body_upper, body_lower, waist, feet, wrist, back, cloak, wings, shield, aura, companion, pet(limit 2), held_*_{material}, gadget(limit 2)`.
- Category -> default slots: `hat->head`, `glasses->eyes`, `mask->face`, `suits->body_upper+body_lower`, `dragon_wings->wings`, `gadget->gadget`, etc.
- 10 compatibility presets: `suits_full_coverage`, `suits_boots`, `suits_top`, `suits_bottom`, `headwear_halo`, `headwear_eyes`, `headwear_face`, `headwear_head_eyes`, `headwear_head_face`, `headwear_full`.
- Limits are per slot from the same table (`pet` and `gadget` = 2); the equip loop keeps `limit - 1` existing items of a type and evicts the rest.
- Held-item slots are templated `held_sword_{material}` and resolved per item material.
- `cosmetics.json` (5,866 entries) fields: `id, name, resource, category, indexType, morph, morphDuration, geckolibCosmetic, special, animated, hideOnProfileExternal, colors[], tags[], releasedAt, compatibilityPreset, scalable, slots[]`.

---

## 6. Outfits ("Fits") and saved looks

`[LOCAL]` protobuf message `Outfit` (`cosmetic/v2`):

| field | type |
|---|---|
| `id` | `Uuid` |
| `name` | string |
| `cosmetics` | repeated `EquippedCosmetic` |
| `favorite` | bool |
| `created_at`, `updated_at` | `Timestamp` |
| `skin_hash` | string |
| `badge_id` | int |

`EquippedCosmetic` carries `cosmetic_id`, `geckolib_metadata` (`Struct`), `cloth_cloak`, `show_over_skin_layer`, `show_over_helmet`, `show_over_chestplate`, `show_over_leggings`, `show_over_boots`, `hat_height_offset` (float), `flip_arm`.

- `OutfitTree{conditional_outfits[], default_outfit_id}` lets a look be selected by condition; `ConditionalOutfit` pairs an `EquipCondition` with an outfit id. Conditions exist as messages: `ServerCondition`, `DimensionCondition`, `BiomeTemperatureCondition`, `WeatherCondition`, `TimeCondition`, `MovementStateCondition`, `InLiquidCondition`, `OnFireCondition`, `RadioPlayingCondition`, `PassengerOfEntityCondition`. `[LOCAL]`
- **Save/load** `[LOCAL]`: `fxtykuhrhzgdox` wraps one `Outfit` (`tgypykhpcgsjei(Outfit)` loads it), edits are local, `sync()` -> `UpdateOutfitRequest`; the tree is `pjbodaukxgrytt` (`ohurehwdewptbj(OutfitTree)`).
- CRUD RPCs: `CreateOutfitRequest/Response`, `UpdateOutfitRequest/Response`, `DeleteOutfitRequest/Response`, `SelectOutfitRequest/Response`. Selecting an outfit swaps the whole equipped list server-side; the client matches it with `jmkmslxjuxulpd.edfotyxrdvkoah(Uuid, Outfit)`. `[LOCAL]`
- In the JS, `OUTFITS` is its own tab (`Ml`) with "Create new Fit" / "Delete Outfit" copy (doc 09).

---

## 7. Match-it list for our client (10 items)

Mapped to `java/ojbs-helper/src/OjbsScreen.java` (`S`), `OjbsHelper.java` (`H`), `crates/ojbs-cosmetics/src/{catalog,clips,emotes,sprays}.rs` (`C`), and `lib.rs` (`L`).

1. **Tab rail parity** - keep `S.TABS` but align the vocabulary with the 7 Locker tabs (`COSMETICS, EMOTES, OUTFITS, SPRAYS, NAMETAG, SKIN_CHANGER, JAMS`); `S` already has `RAIL_W = 105`, matching the mod-menu rail width Lunar uses. Evidence: `N` enum `[LOCAL]`.
2. **Three-mode list (OWNED / FILTER / SEARCH)** - map onto `C::CatalogQuery` (`query`, `sort`, `limit`, `MAX_QUERY_ROWS = 200`) and `S`'s search row (`SEARCH_H = 16`). Evidence: `dt` enum `[LOCAL]`.
3. **Owned/equipped badges** - add `owned`/`active`/`seen` to `CatalogRow` and render them; source appearance from `L::appearance_url` / `parse_success` (already fetches equipped ids). Evidence: JS payload shape `[LOCAL]`, `catalog.rs` `[LOCAL]`.
4. **Preview turntable** - port `vnqszagfspnlax`: drag yaw/pitch, right-drag pan, middle-click reset, wheel zoom, one owner of the drag; render to an offscreen target like `pcysfyjgodzmpn` so the UI can composite. Evidence: `[LOCAL]` bytecode.
5. **Per-category display presets** - port the 14-row `yvaaraequvksns` table (rotation list, x/y offset, zoom) and pick it from `pculonbxhqvryb.display`. Evidence: `[LOCAL]` constants.
6. **Compat engine** - new `compat.rs` in `C`: slot table + category defaults + presets + per-slot limits, with `equip(selected, equipped) -> (new_list, evicted)` returning evictions so `S` can toast "X was unequipped as it is incompatible with Y". Evidence: `mwgjanwxwbijbp`, `uxibiwmefcuctj` `[LOCAL]`.
7. **Optimistic equip + sync** - update the local list, redraw, then send; do not wait for a reply to update the UI, and keep `H`'s notification queue for failures. Evidence: §4 steps 4-8.
8. **Fits (outfits)** - `Outfit{id,name,cosmetics,favorite,skin_hash,badge_id}` serialised through `C`'s snapshot helpers (`default_snapshot_path_in`); CRUD plus "select outfit". Evidence: `Outfit` proto, `fxtykuhrhzgdox` `[LOCAL]`.
9. **Emote locker page** - mirror `gowssjewlooojy`'s six callbacks (`emote`, `selectEmote`, `showEmoteLocker`, `unequipAll`, `remove`, `add`) on top of `C::clips` (`EmoteClipIndex`) and `C::emotes`. Evidence: `[LOCAL]` annotations.
10. **Spray locker page** - mirror `dhrwkhyrrhuloy`'s six callbacks on top of `C::sprays`, with the max-active-8 list and expiry from doc 22 §4. Evidence: `[LOCAL]` annotations.

---

## 8. Evidence index and limits

Primary evidence (read on this machine): `fexhfnhqvgltkl` (`@CallbackJS` annotations, `hpirqzidhngnqz`, `dhfhkxuistphtn`, `mwgjanwxwbijbp`, `jfwhfxoqjsmhfu`, `mjnpzhnongnude`), `fxtykuhrhzgdox` (`sync`, `qwamsgckoxbbgc`, `phbenedodzjbpa`, `tgypykhpcgsjei`), `jmkmslxjuxulpd` (`ujfuhzbbysdbzq`, `arcnnxviresmpi`, `klqylauvtaiffp`, `jejluxmdxhesac`), `yabcsvbtwbaapn` / `vnqszagfspnlax` / `hyfuphhdpcwrls` (preview), `yvaaraequvksns` (presets), `pculonbxhqvryb`, `uxibiwmefcuctj`, `fsusbidguwqkat`, `ggiklkyijfxfej`; `cosmetic/v2` protobuf classes (`CosmeticService$Interface`, `EquippedCosmetic`, `Outfit`, `OutfitTree`, `PlayerCosmeticsPushV2`, `LoginResponse`); `cosmetics.json`, `cosmetics\compat.json`; `index5.js`, `locker-settings.js`, `locker-exit-button.js`.

Limits of this pass:
- `[INFERRED]` Exact stacking of the JS layout (px widths of the rail, item cells, preview pane) - the React tree is minified and the widths come from runtime layout, not literals.
- `[INFERRED]` Which push (`PlayerCosmeticsPushV2` vs `RefreshCosmeticsPush`) reaches the equipping client: that is server policy.
- The emote/spray/badge/nametag Java pages were mapped by section id and callback names, not fully disassembled.
- `SUITS`, `FRONT` and the other presets are read from `<clinit>`; the `[INFERRED]` part is only how the renderer consumes the rotation list order (it iterates the list in order, which the bytecode shows directly).
