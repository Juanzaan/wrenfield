# 114 - Lunar cosmetic render categories: per-category render kind, anchor, texture rules, morph support

Read-only desk. This file classifies every cosmetic category by how it reaches the screen, which
body bone it hangs from, what its texture contract is, how its model files are named, and whether
it supports morphs. It ends with what our renderer does with each category today and a ranked
build list.

Tags: **[LOCAL]** = read on this machine (metadata JSON, Reversal source tree, installed jar,
local JIT descriptors); **[INFERRED]** = deduced from the cited facts. No Lunar code or asset bytes
are reproduced - only class/method names, constants, counts and dimensions.

Sources read for this pass:

| Source | Path |
|---|---|
| Catalogue metadata | `assets\lunar-metadata\reversal-2.22.35\cosmetics.json` (5,582), `emotes\emotes.json`, `sprays.json`, `badges.json` |
| Index metadata | `assets\lunar-metadata\reversal-2.22.35\cosmetics\indexes\{hats,bodywear,cosmetic_morphs,shader_textures}.json`, `cosmetics\compat.json` |
| Reversal tree | `%TEMP%\swarm\web\Lunar-Client-Reversal\src\{main,reference}\java\com\moonsworth\lunar\...` |
| Installed classes | `%TEMP%\lunar-re` (obfuscated names; readable names from the Reversal tree) |
| Local JIT descriptors | `%USERPROFILE%\.lunarclient\jit\assets\lunar-jit\cosmetics\models\gek\*\*\*.gek.json` / `*.geo.json` (85 + 84 files) - field aggregates only |
| Our code | `crates\ojbs-agent\src\render_scene.rs`, `java\ojbs-helper\src\OjbsWorld.java`, `crates\ojbs-cosmetics\src\*`, `crates\ojbs-render\src\*` |
| Prior docs | 20, 38, 51, 62, 78 |

---

## 0. Numbers at a glance

| Quantity | Value | Evidence |
|---|---:|---|
| Catalogue entries | 5,582 | [LOCAL] `cosmetics.json` |
| Distinct catalogue categories | 20 | [LOCAL] same |
| `CosmeticCategoryType` nodes / top-level | 27 / 9 | [LOCAL] enum |
| `CosmeticType` (renderAs) values | 5: `HAT, CLOAK, BODYWEAR, WINGS, GECKOLIB` | [LOCAL] `CosmeticType` |
| `CosmeticSlot` anchors | 6: `HEAD, BODY, RIGHT_ARM, LEFT_ARM, RIGHT_LEG, LEFT_LEG` | [LOCAL] `CosmeticSlot` |
| `AttachedBone` values | 7: `NONE, HEAD, SHOULDER, LEFT_ARM, RIGHT_ARM, LEFT_LEG, RIGHT_LEG` | [LOCAL] `AttachedBone` |
| `ModuleType` body parts | 6, same names as `CosmeticSlot` | [LOCAL] `ModuleType` |
| `ModuleType2` model indexes | 2: `HATS, BODYWEAR` -> `cosmetics/indexes/{hats,bodywear}.json` | [LOCAL] `ModuleType2` |
| GeckoLib catalogue entries | 1,342 (24.0%) | [LOCAL] `geckolibCosmetic` |
| Flat (WebP) catalogue entries | 4,240 | [LOCAL] same |
| Entries with a morph | 5 | [LOCAL] `morph` + `cosmetic_morphs.json` |
| Entries flagged `special` | 302 | [LOCAL] catalogue |
| Distinct `indexType` values used | 272, of which 269 resolve in `hats.json`/`bodywear.json` | [LOCAL] |
| `hats.json` / `bodywear.json` entries | 170 / 104 | [LOCAL] |
| Emotes / sprays / badges | 182 / 5 / 42 | [LOCAL] snapshot JSON |
| Player render layers | 6: `HOLOGRAMS, COSMETICS, EMOTES, CAPES, COMPANIONS, SELF_DUMMY` | [LOCAL] `EntityRenderLayer` |

---

## 1. Taxonomy: the three enums that decide everything

### 1.1 `CosmeticCategoryType` (27 nodes, 9 roots) [LOCAL]

Every node carries `(name, parent, renderAs, display, iconPath, storeLinkName)` and one
`ToggleOption` named `show<Category>` (default true; a child is hidden when its parent is off:
`canShowCosmetic()` = `parent.canShowCosmetic() && showCosmetic.get()`).

| Root | Children | renderAs |
|---|---|---|
| `CLOAK` | - | `CLOAK` |
| `HEADWEAR` | `HAT`, `BANDANNA`, `GLASSES`, `MASK` | `HAT` |
| `PET` | - | `GECKOLIB` |
| `COMPANION` | - | `GECKOLIB` |
| `BODYWEAR_UI` | `BACKPACK`, `BODYWEAR`, `NECKWEAR`, `WINGS`, `BELTS`, `SHOES` | `BODYWEAR` (WINGS: `WINGS`) |
| `BACKPACK`'s children | `WRISTWEAR`, `SHIELDS` | `GECKOLIB` |
| `AURAS` | - | `BODYWEAR` |
| `SUITS` | - | `BODYWEAR` |
| `ITEM` | `SWORD`, `PICKAXE`, `AXE`, `SHOVEL`, `HOE`, `HAND` | `GECKOLIB` |
| `DEV_COSMETICS` | - | `GECKOLIB` |

`from(String)` maps the catalogue string to the enum and treats `dragon_wings` as `WINGS`.
`HELD_ITEM_COSMETICS = {SHIELDS, ITEM, SWORD, PICKAXE, AXE, SHOVEL, HOE, HAND}`.

### 1.2 `CosmeticType` - the five render routes [LOCAL]

`HAT`, `CLOAK`, `BODYWEAR`, `WINGS`, `GECKOLIB`. This is the `renderAs` field above; it selects
which layer class claims the cosmetic in `CosmeticLayerExtension` / `CosmeticLayerRendererImpl` /
`EmoteRenderLayer` / the cloth updater.

### 1.3 `CosmeticSlot` / `AttachedBone` - the anchors [LOCAL]

`CosmeticSlot.translate(ModelBipedBridge)` returns a lambda that calls the matching
`ModelRenderer.bridge$postRender(0.0625F)`; `translateModern(ModelPlayerBridge)` returns the
matrix-stack twin. `AttachedBone` maps a descriptor bone name to the same slot:

| `AttachedBone` | bone name | slot | vanilla part |
|---|---|---|---|
| `NONE` | `""` | `HEAD` | `bipedHead` |
| `HEAD` (default) | `head` | `HEAD` | `bipedHead` |
| `SHOULDER` | `low_body` | `BODY` | `bipedBody` |
| `LEFT_ARM` / `RIGHT_ARM` | `left_arm` / `right_arm` | `LEFT_ARM` / `RIGHT_ARM` | `bipedLeftArm` / `bipedRightArm` |
| `LEFT_LEG` / `RIGHT_LEG` | `left_leg` / `right_leg` | `LEFT_LEG` / `RIGHT_LEG` | `bipedLeftLeg` / `bipedRightLeg` |

`AttachedBone` is read from the `.gek.json` `attached_bone` field (`PlayerModelPartMap.method12/13`
apply it). The flat `Cosmetic` classes also carry a `ModuleType` (= `CosmeticSlot` for flat models)
chosen from `hats.json`/`bodywear.json` `bodyPart`.

---

## 2. The render pipelines (one row per kind in section 6)

| Kind | Entry | What it draws | Key class/method |
|---|---|---|---|
| `flat-obj` | `CosmeticLayerExtension.method1/2` | a `.obj` + `.webp` cosmetic on one vanilla `ModelRenderer`, via a `ThreadModuleDump91` transform chain | `CosmeticModelRenderer.method1` (in-world), `method2` (GUI), `method3/4` (modern RenderLayer path) |
| `flat-box` | `EmoteRenderLayer.method1/2` | wings and cape as a textured box on the body/cloak part | `CosmeticManager.field5` (`Bridge.method8().method54()`) |
| `cloth-sim` | `ClothCloakUpdater` -> `hwybfswfvqhwls` | 5x8 cloth mesh with physics, optional shader cloak | `hwybfswfvqhwls.xlibpkvybvcueg`, `ClothCloakSolver`, `ShaderCloakRenderer` |
| `gecko` | `CosmeticLayerRendererImpl.method2/3/4` | a Bedrock `.gek.json` model split across the player's armor parts | `PlayerModelPartMap.method6`, `MolangResourceModel`, `ModelRenderConfig` |
| `gecko-pass` | `CosmeticLayerRendererImpl.method5/6` | one GeckoLib model through the RenderPass path (companions, held items, shields) | `PlayerModelPartMap.method6/37`, `RenderPass` |
| `entity-gecko` | `EntityRenderLayer.COMPANIONS` | a companion as an entity-like model that walks, looks and wanders | `MoveToOwnerTask`, `WanderPositionResolver`, `EmoteDefinition` |
| `bobj-emote` | `EntityRenderLayer.EMOTES` / `EmoteRenderLayer` | a BOBJ armature skinned to the player, with emote animations | `EmoteAnimator`, `BOBJMesh`, `EmoteModelRenderer` |
| `world-quad` | `SprayManager` / `SprayPlacementImpl` | a textured quad on a block face in the world | `SprayPlacementImpl.method28`, RenderType `lunar_sprays` |
| `hud-2d` | `BadgeManager` | a 2D badge in nametag/tab/profile chrome | `BadgeManager.method4`, `BadgeBridge` |

Layer order per `RenderPlayer` [LOCAL, doc 20]: `COSMETICS` (flat body/hat), `EMOTES`, `CAPES`
(cloth), `COMPANIONS`, then vanilla layers. `HOLOGRAMS` and `SELF_DUMMY` are preview-only.

---

## 3. How a category reaches a renderer

1. `CosmeticManager.method2()` loads `cosmetics.json` into `Map<Integer,CosmeticIndexEntry>`;
   the Gson adapter rewrites every `resource` to the `lunar-jit:` namespace
   (`CosmeticIndexEntry.Data.read`).
2. `CosmeticManager.method12(...)` builds an `OwnedCosmetic`, or an `EmoteModel` when the entry's
   `geckolibCosmetic` flag is true. GeckoLib entries are the ones that animate.
3. `CosmeticManager.method7(entry)` resolves the flat model class from `indexType`:
   `field28.apply(indexType)` looks in the `HATS` map (`HeightOffsetModuleType`), then the
   `BODYWEAR` map (`ModuleType3_2`) - both loaded from the two index JSONs.
4. Each layer asks `CosmeticManager.method16/17(player, CosmeticType)` or
   `getProvider(player, CosmeticCategoryType)` and draws according to `renderAs`.

---

## 4. Texture type and size rules

| Rule | Value | Evidence |
|---|---|---|
| Catalogue image format | WebP (`.webp`) for all 4,240 flat entries; `.gek.json` for 1,342 | [LOCAL] catalogue |
| Animation | `.mcmeta` companion; `JitAnimatedResource` reads frametime/frames; `animated_texture` descriptor flag; max frametime 1000 ticks in our reader | [LOCAL] `CosmeticModelRenderer.method1`, `JitAnimatedResource` |
| Flat model texture | Whatever the paired `.obj` UV space expects; no code-side resize. Per-item `resource` may override the default `{indexType}.webp` | [LOCAL] `AbstractCosmetic` |
| Flat cloak/wings box | `TexturedBoxRenderer` with a 64x32 UV layout (`CosmeticManager.field4`); wings use `field5` | [LOCAL] `CosmeticManager` fields, `EmoteRenderLayer` |
| Cloth cloak atlas | 22 x 17 cells, 8 px per cell (176 x 136). A 2:1 source (e.g. 64x32) is rescaled by `CloakTextureSlicer.method5` to `height*22/32 x width*17/32`-derived geometry | [LOCAL] `CloakTextureSlicer` (`field1 = 8`, `method7(value,17,32)`, `method7(value,22,64)`), `hwybfswfvqhwls` UV rects |
| GeckoLib texture | Declared per model by the `.geo.json` `description.texture_width/texture_height`; no fixed size and no power-of-two rule. Sampled local models range 6x15 to 188x128 | [LOCAL] 84 `.geo.json` files aggregated |
| GeckoLib texture ref | `texture` is a conditional Molang resource (`cvvikbfyzkneip.vtokfofbqeyqba`): string, or `{resource: condition}` list | [LOCAL] doc 38 |
| Shader cloak target | `shader_textures.json` per entry `renderWidth`/`renderHeight`: 176x136 base, plus 660x510, 814x629 and 1716x1326 variants; uniforms `TimeSeconds`, `OutSize`, `VelocitySmooth`, `LunarPlusColor`, `BiomeColor`; samplers `LunarLogo`, `EndPortal`, `Leaves` | [LOCAL] `shader_textures.json` (10 entries) |
| MINIME | The model is re-textured with the player's skin (`ElytraTextureLoaderLegacy` + `PlayerModelType.MINIME`) | [LOCAL] `CosmeticModelRenderer.method8`, `PlayerModelPartMap.method25` |
| Outline/translucency | `is_translucent`, `animated_texture`, and outline buffer selection are descriptor flags; RenderType per `ResourceLocation` (no cosmetic atlas) | [LOCAL] doc 20 sec 4 |

---

## 5. Model file naming

| Family | Template | Example |
|---|---|---|
| Flat hat/mask/bandanna/glasses/bodywear/neck/belt | `lunar-jit:cosmetics/models/{hats\|bodywear}/{indexType}/{indexType}.obj` + `{indexType}.webp` | `models/bodywear/bowtie/bowtie.obj` |
| Flat item texture override | the entry's `resource` (`models/hats/mask/textures/target_landscape_mask.webp`) | per-item variant |
| Cloak | `lunar-jit:cosmetics/cloaks/{name}.webp` (shader cloaks: `cloaks/{name}/{name}.webp` + `.fsh/.vsh`) | `cloaks/swordmc_gold.webp` |
| Flat wings | `lunar-jit:cosmetics/wings/{name}.webp` | `wings/powersurgeredwings.webp` |
| GeckoLib | `lunar-jit:cosmetics/models/gek/{family}/{model}/{variant}.gek.json` (family is the folder, not the category) | `gek/pets/general/galaxy_fox/textures/ultraviolet.gek.json` |
| GeckoLib geometry/animation | sibling `*.geo.json` / `*.anim.json` referenced from the descriptor | - |
| Emote | `lunar:emotes/models/entity/{default,slim,legacy,default_simple,slim_simple}.json` + BOBJ meshes from `emotes.json` | - |
| Spray | the `resource` in `sprays.json` | - |
| Badge | the `resource` in `badges.json` | - |

GeckoLib family folders observed in the catalogue: `auras, backpacks, companions, hats, pets,
shields, shoes, suits, wings, wristwear, items`. Note that `suits` is the shared family for
`neckwear`, `belts` and `bodywear` GeckoLib models, `hats` is shared by `glasses`, and the
descriptor `type` field is a model-family hint (`pet` for auras/wings/wristwear, `backpack` for
shoes, `suits` for shoes) that does **not** equal the catalogue category [LOCAL].

---

## 6. Category -> render kind, anchor, texture, morph

Counts are catalogue entries in this snapshot. "Gecko" = `geckolibCosmetic: true`.

| Category | n | Render kind | Anchor / bone | Texture | Morph | Lunar class / method |
|---|---:|---|---|---|---|---|
| `cloak` | 2,660 | `cloth-sim` + `flat-box`; shader variant | `bipedCloak` / cloth `T(0.08,0.635,0.14)` | 2:1 WebP -> 22x17 cloth atlas; shader target 176x136 base | no catalogue morph | `hwybfswfvqhwls.xlibpkvybvcueg`, `CloakTextureSlicer.method1`, `ShaderCloakRenderer` |
| `hat` | 491 | `flat-obj` on HEAD (345) or `gecko` HEAD (146) | `HEAD` (`bipedHead`) | flat `.webp`; gecko `.geo` WH | no | `HeightOffsetModuleType` via `CosmeticModelRenderer.method1`; `PlayerModelPartMap.method6` for gecko |
| `bandanna` | 449 | `flat-obj` HEAD | `HEAD` | flat `.webp` | no | same hat path, `indexType` `bandanna`/`facebandanna` |
| `mask` | 255 | `flat-obj` HEAD | `HEAD` | flat `.webp` | no | same hat path, `indexType` `mask`/`halloween_mask` |
| `glasses` | 39 | `flat-obj` HEAD (32) or `gecko` (7) | `HEAD` | flat / `.geo` | no | same hat path |
| `dragon_wings` (= `WINGS`) | 415 | `flat-box` wings (209) or `gecko` (206) | flat: BODY; gecko: `SHOULDER` (9/10 sampled) | 64x32 box / `.geo` WH | no | `EmoteRenderLayer.method1/2`; `CosmeticLayerRendererImpl` for gecko |
| `backpack` | 159 | `flat-obj` BODY (106) or `gecko` (53) | flat: BODY; gecko `attached_bone` varies (`NONE`/`SHOULDER`) | flat / `.geo` | 2 (`jetpack_fire`) | `ModuleType3_2` -> `CosmeticModelRenderer`; `MorphTracker` |
| `bodywear` | 101 | `flat-obj` BODY (95) or `gecko` (6) | BODY | flat / `.geo` | no | `ModuleType3_2` |
| `neckwear` | 61 | `flat-obj` BODY (54) or `gecko` (7) | BODY | flat / `.geo` | no | `ModuleType3_2` |
| `belts` | 40 | `flat-obj` BODY (35) or `gecko` (5) | BODY | flat / `.geo` | no | `ModuleType3_2` |
| `shoes` | 97 | `gecko` | `NONE` in descriptors; split across leg parts | `.geo` WH | no | `PlayerModelPartMap.method6` five-slot split |
| `suits` | 210 | `gecko` | `NONE`; split across all parts; `render_first_person` `DOUBLE_ARM` | `.geo` WH | no | `PlayerModelPartMap.method6`, `FirstPersonArmMode` |
| `auras` | 66 | `gecko` (world-aura model) | `SHOULDER` (15/15 sampled) | `.geo` WH | 3 (`easter_petals`, `heart_aura`, `sparkleaura`) | `PlayerModelPartMap.method35` skips the AABB when the model id contains `aura`; `MorphTracker` |
| `pet` | 449 | `gecko` attached to owner | `SHOULDER` (32/32 sampled); `AttachToOwnerTask` default | `.geo` WH | no | `CosmeticLayerRendererImpl.method2/4`, `AttachToOwnerTask`, `MoveToOwnerTask` |
| `companion` | 31 | `entity-gecko` (separate entity) | none in descriptors; entity position | `.geo` WH | no | `EntityRenderLayer.COMPANIONS` -> `CosmeticLayerRendererImpl.method5`, `WanderPositionResolver`, `CompanionDebug` |
| `wristwear` | 10 | `gecko` | `SHOULDER`/`NONE` in samples; arm parts | `.geo` WH | no | `PlayerModelPartMap.method6` |
| `shields` | 43 | `gecko-pass` (held item) | `NONE`; arm part; `render_first_person` `SINGLE_ARM` | `.geo` WH | no | `CosmeticLayerRendererImpl.method5/6`, `PlayerModelPartMap.method39` |
| held items: `sword`/`shovel`/`hand` (+ `pickaxe`/`axe`/`hoe`) | 2/3/1 | `gecko-pass` | arm parts | `.geo` WH | no | `LayerHeldItemGeckoLibMixin` cancels vanilla held item when `PlayerModelPartMap.method39` matches; `ItemRenderMaterial` |
| emotes | 182 | `bobj-emote` | BOBJ armature (`anchor`, `body`, `low_body`, `head`, arms/legs) | per-mesh texture in `emotes.json` | emote `morph` field | `EmoteRenderLayer`, `EmoteAnimator`, `EmoteModelRenderer`, `EmoteMorphAnimator` |
| sprays | 5 | `world-quad` | block face | `sprays.json` `resource` | no | `SprayManager`, `SprayPlacementImpl`, RenderType `lunar_sprays` |
| badges | 42 | `hud-2d` | nametag/tab/profile | `badges.json` `resource` | no | `BadgeManager.method4`, `BadgeBridge`, `VanillaCapeManager` for capes |
| `gadget` | 0 | - | - | - | - | Not a category in this build: no `GADGET` string exists in the Reversal tree. Newer `compat.json` has a `gadget` slot (limit 2) per doc 78. |

Compatibility groups (`compat.json`, old 7-preset schema) confirm the same bucket split:
`allow_all` covers 14 types; `suits_full_coverage`, `suits_upper_coverage`, `headwear_only`,
`disallow_headwear`, `disallow_backwear` carve it up [LOCAL].

---

## 7. Per-pipeline notes that matter for each row

### 7.1 Flat model cosmetics (hat, bandanna, mask, glasses, bodywear, neckwear, belts, backpack)

- `CosmeticModelRenderer.method1` is the in-world path. For `CosmeticType.HAT` it calls
  `bipedHead().bridge$postRender(0.0625F)` and then rotates 90 degrees about Y; for other types it
  calls `ModuleType.translate(model).transform(...)` on the cosmetic's own slot.
- Hat height offset: `CosmeticMetadata.method6().getHatHeightOffset()` translates
  `-0.1 * offset` on Y (`CosmeticModelRenderer.method1`). `HeightOffsetModuleType.method8()`
  exposes the slider range from `heightOffsetRange` in `hats.json` [LOCAL].
- Every transform in the index JSON (translate/rotate/scale with `gui`/`player` variants) is
  compiled by `CosmeticManager.method32` into `ThreadModuleDump91` objects and applied in order.
- The same model is drawn twice per frame in the modern path: `method1` for the player model and
  `method3` for the RenderLayer variant.

### 7.2 Cloth cloak

- Two paths share one mesh: `hwybfswfvqhwls` simulates the 5x8 cloth (doc 51 sec 1) and draws six
  triangle strips; the shader variant (`ShaderCloakRenderer`) renders the same strips into an FBO
  with the `.fsh/.vsh` pair named in `shader_textures.json`.
- The cloth atlas contract is 22x17. `CloakTextureSlicer` is what turns the shipped 2:1 cloak WebP
  into that geometry: if the source ratio is 2:1 it redraws it into `h*22/32` by `w*17/32`.
- Flat (non-cloth) cloaks use the vanilla cape box (`ModelPlayer.bipedCloak`, 64x32), which is what
  `OwnedCosmetic.method2` renders in the locker.

### 7.3 Wings

- Flat wings never go through `CosmeticModelRenderer`: `EmoteRenderLayer.method1/2` finds the
  `WINGS` provider, anchors at `ModuleType.BODY`, adds the crouch `+0.2`, and draws
  `CosmeticManager.field5` as a box. In the emote pose it first applies the `low_body` bone matrix.
- GeckoLib wings are ordinary `GECKOLIB` entries and are drawn by `CosmeticLayerRendererImpl`;
  the `WINGS` category is skipped in `OwnedCosmetic.method2` because the layer handles it.

### 7.4 Pet vs companion (the split that matters)

- Both are GeckoLib models with `attached_bone: SHOULDER` in the pet descriptors. A pet is an
  attachment: `AttachToOwnerTask` (default `SHOULDER`) plus optional `MoveToOwnerTask`,
  `LookAtOwnerTask`, `LookAtBlockTask`, `LookAtTargetTask`, `WanderPositionResolver` and
  `FishingHandler` drive it; it is drawn per-player in `CosmeticLayerRendererImpl`.
- A companion is a real entity-like model with its own position, velocity, target path and ground
  state (`CompanionDebug` reads all of them from `EmoteDefinition`), rendered through
  `EntityRenderLayer.COMPANIONS` -> `CosmeticLayerRendererImpl.method5`. `TurboEntityManager`
  tracks it.
- `PET` is special-cased in the elytra check (`CosmeticLayerRendererImpl.method3`): a flying
  player still renders the pet.

### 7.5 Auras

- Catalogue `auras` are all GeckoLib (66). Local descriptors are `type: pet`, `attached_bone:
  SHOULDER`, state machine `molang` (13/15) or `single` (2/15). They are rendered as a player
  model, not as a particle entity.
- `PlayerModelPartMap.method35` deliberately skips the AABB debug box when the model identifier
  contains `aura`.
- Three auras have a morph (`cosmetic_morphs.json`: `heart_aura`, `sparkleaura`, `easter_petals`,
  `cycleTimeTicks: 60`), rendered through `MorphTracker`/`MorphTimeline` with
  `MorphRenderType.PARTICLE` or `.BLOCK`.

### 7.6 Suits, shoes, wristwear, shields

- All are GeckoLib. `PlayerModelPartMap.method6` splits the model over five armor parts
  (`LEFT_PANTS_LEG`, `RIGHT_PANTS_LEG`, `LEFT_SLEEVE`, `RIGHT_SLEEVE`, `JACKET`) with per-part
  y offsets `HEAD 0, BODY 0.6, LEGS -0.2, ARMS 0.4` and x scale `0.998`/`0.499` (slim) - doc 38
  sec 5. Shoes target the leg parts, wristwear the sleeves, suits all five.
- `render_first_person` is `SINGLE_ARM` for shields and `DOUBLE_ARM` for suits
  (`FirstPersonArmMode`).

### 7.7 Held items

- `PlayerModelPartMap.method39(player, itemStack)` returns true when an equipped GeckoLib held-item
  cosmetic matches the held stack; `LayerHeldItemGeckoLibMixin` then cancels vanilla held-item
  rendering. The cosmetic is drawn on the arm part with `ItemRenderMaterial` selecting the item
  transform.

### 7.8 Emotes

- Not in `cosmetics.json`: `emotes.json` lists 182 emotes plus meshes/actions and BOBJ armature
  files under `emotes/models/entity`. `EmoteModelRenderer` is the render interface;
  `EmoteAnimator` plays tracks; morph support is a separate `morph` field with
  `EmoteMorphAnimator`. Emotes can suppress cloak/wings/bodywear (`renderCloak`, `renderWings`,
  `renderBodywear`).

### 7.9 Sprays and badges

- Spray: a world-space quad placed on a block face, validated against up to 8 covered blocks,
  drawn with the `lunar_sprays` RenderType (doc 51 sec 6, doc 78 sec 6).
- Badge: a 2D icon in nametag/tab/profile chrome; animated badges use `.gif` instead of `.webp`
  (`BadgeManager.method4`). Capes are vanilla capes plus a rarity tooltip (`VanillaCapeManager`).

---

## 8. Morph, MINIME and `special`

- **Morph** is a catalogue-level feature of 5 entries only: 3 auras + 2 backpacks, all with
  `morphDuration: 60`. `cosmetic_morphs.json` maps id -> `{morph, cycleTimeTicks}`;
  `MorphTracker.update` builds a `MorphTimeline` per owned cosmetic and `MorphRenderer` /
  `BlockMorphRenderer` / `BipedModelRenderer` draw it. Emotes carry their own `morph` field.
- **MINIME** is not a morph. `PlayerModelType {NONE, MINIME}` and `special_cosmetic_type` in the
  `.gek.json`; the model renders player-shaped with the player's own skin
  (`CosmeticModelRenderer.method8`, `PlayerModelPartMap.method25`).
- **`special`** (302 catalogue entries: 225 cloaks, 42 pets, 9 shields, ...) is carried in
  `CosmeticIndexEntry` but `isSpecial()` has no render-path consumer in the Reversal tree - it is
  metadata (shader/dynamic/unique items are over-represented: 81 animated, 64 GeckoLib). Treat it
  as informational; the descriptor-level `special_cosmetic_type` is the one that changes the
  draw.

---

## 9. Our current support

Routing today: `render_scene.rs::render_kind_for` (line 1928) maps a catalogue category to
`RenderKind {Cloak, Wings, Head, Model}`; `anchor_y` (line 600) adds the per-bone nudge from
`attached_bone`; `descriptor_is_cloth` (line 564) decides the cloth path;
`collect_model_candidates` (line 2041) sends `geckolibCosmetic` entries with a `.gek.json` to the
posed-model path. `OjbsWorld.addAttachment` (line 782) and `normalizeAttachmentKind` (line 813)
draw `cloak`/`wings`/`head` flat quads and `model` posed models.

| Category | Render kind | Our support | Missing pieces |
|---|---|---|---|
| `cloak` | `cloth-sim`/`flat-box` | `RenderKind::Cloak` flat quad + cloth path (`cloth.rs`, `descriptor_is_cloth`) | 2:1 -> 22x17 slicer; shader cloak FBO/pipeline; per-tick cloth input is live but no shader path |
| `hat` | `flat-obj`/`gecko` | `RenderKind::Head` flat + `Model` for GeckoLib | five-slot split; hat height offset; per-part bone matrix |
| `bandanna` | `flat-obj` | `Head` | same |
| `mask` | `flat-obj` | `Head` | same |
| `glasses` | `flat-obj`/`gecko` | `Head` + `Model` | same |
| `dragon_wings` / `WINGS` | `flat-box`/`gecko` | `RenderKind::Wings` flat + `Model` | shoulder-bone anchor for gecko wings; emote pose interaction |
| `backpack` | `flat-obj`/`gecko` | `Cloak` fallback + `Model` | body-slot transform chain; morph (`jetpack_fire`) |
| `bodywear` | `flat-obj`/`gecko` | `Cloak` + `Model` | same |
| `neckwear` | `flat-obj`/`gecko` | **`Head`** (render_scene.rs:1947) + `Model` | route is wrong: neckwear is a BODY cosmetic; needs body anchor |
| `belts` | `flat-obj`/`gecko` | `Cloak` + `Model` | body-slot transform chain |
| `shoes` | `gecko` | `Cloak` fallback for flat; `Model` for gecko | five-slot split on legs |
| `suits` | `gecko` | `Cloak` fallback; `Model` | five-slot split; first-person arm modes |
| `auras` | `gecko` | flat dropped; gecko -> `Model` | morph timeline; aura AABB rule; world-aura pass |
| `pet` | `gecko` (attached) | gecko -> `Model` on the player | owner-attach task state; pet vs companion distinction |
| `companion` | `entity-gecko` | gecko -> `Model` on the player | separate entity render + pathing (`WanderPositionResolver`, `MoveToOwnerTask`) |
| `wristwear` | `gecko` | `Model` | arm-slot split |
| `shields` | `gecko-pass` | `Model` | held-item pass; first-person `SINGLE_ARM` |
| held items | `gecko-pass` | flat dropped; gecko -> `Model` | held-item replacement (cancel vanilla), item material transforms, first person |
| emotes | `bobj-emote` | separate emote subsystem (`emote_anim.rs`, `emote_playback.rs`); not in `render_scene` routing | in-world per-entity emote render; morph; emote body-pose matrix |
| sprays | `world-quad` | `sprays.rs` geometry only | world render pass, placement validation, max-active list |
| badges | `hud-2d` | `BadgeSpec` only | HUD/tab/nametag render and equip flow |
| `gadget` | - | dropped (`render_kind_for` -> `None`) | no category in this build; newer metadata only has the slot |

---

## 10. Top-8 priorities

`S` <= half a day, `M` = 1-2 days, `L` = 3+ days. Each is independently shippable.

| # | Size | Work | Exact file(s) |
|---|---|---|---|
| 1 | **S** | Fix category routing: `neckwear` is BODY, not Head; stop dropping `shields`/held items as flat quads - route them to a new `Held` kind or the model path. Add a unit test that every catalogue category returns a named kind or is in an explicit drop set. | `crates/ojbs-agent/src/render_scene.rs` (`render_kind_for`, line 1928) |
| 2 | **S** | Port `CloakTextureSlicer`: 2:1 source -> 22x17 atlas (ceil scaling `value*17/32`, `value*22/64`), used by the cloth path before UV assignment. | `crates/ojbs-render/src/cloth.rs`, `crates/ojbs-agent/src/render_scene.rs` (`descriptor_is_cloth`) |
| 3 | **M** | Replace `anchor_y` nudges with Lunar's five-slot split (`LEFT/RIGHT_PANTS_LEG`, `LEFT/RIGHT_SLEEVE`, `JACKET`, per-part y offsets and slim x scale) so suits, shoes, wristwear and shields follow the live bone matrices. | `crates/ojbs-render/src/model_parts.rs`, `crates/ojbs-agent/src/render_scene.rs` |
| 4 | **M** | Held-item pass: when a GeckoLib held-item cosmetic matches the held stack, cancel the vanilla held item and draw the cosmetic on the arm with `ItemRenderMaterial` transforms; add the first-person arm modes (`SINGLE_ARM`, `DOUBLE_ARM`). | `java/ojbs-helper/src/OjbsWorld.java`, `crates/ojbs-agent/src/render_scene.rs`, `crates/ojbs-render/src/display_model.rs` |
| 5 | **M** | Pet vs companion: keep `pet` as an owner-attached model; render `companion` as a separate entity with position/velocity/path tasks. Start with the COMPANIONS layer and a tick that follows the owner. | `java/ojbs-helper/src/OjbsWorld.java`, `crates/ojbs-agent/src/render_scene.rs`, new `crates/ojbs-render/src/companion.rs` |
| 6 | **M** | Morph timeline: parse `cosmetic_morphs.json`, cycle at `cycleTimeTicks`, render `PARTICLE`/`BLOCK` morphs on the player model (`MorphTracker`/`MorphTimeline` equivalent), wire the 3 aura morphs and 2 jetpack morphs. | `crates/ojbs-cosmetics/src/emotes.rs`, `crates/ojbs-render/src/emote_anim.rs`, `crates/ojbs-agent/src/render_scene.rs` |
| 7 | **L** | In-world emote playback: per-entity emote render layer, BOBJ armature plus skinning (doc 51 sec 5), morph support, and the body-pose matrix that cosmetics use while emoting. | `crates/ojbs-render/src/emote_anim.rs`, `crates/ojbs-render/src/bobj.rs`, `crates/ojbs-agent/src/render_scene.rs` |
| 8 | **L** | Spray and badge render passes: spray world quad with placement validation (8-block cap, 90-degree/0.5-block snap) and badge HUD rendering (animated `.gif`/`.webp`). | `crates/ojbs-cosmetics/src/sprays.rs`, `java/ojbs-helper/src/OjbsWorld.java`, `java/ojbs-helper/src/OjbsScreen.java` |

Ordering: 1-2 make the existing flat path honest; 3-5 make the GeckoLib path match Lunar's anchors
and entity split; 6-8 add the missing cosmetic families.

---

## 11. Evidence index and limits

Class -> package (short name used above):

- `CosmeticCategoryType, CosmeticType, CosmeticSlot, AbstractCosmetic, Cosmetic, BodywearCosmetic,
  OwnedCosmetic, CosmeticMetadata, CosmeticIndexEntry, CosmeticManager, CosmeticModelRenderer,
  CosmeticLayerExtension, CosmeticLayerRenderer(Impl), PlayerModelPartMap, CloakTextureSlicer,
  EmoteRenderLayer, EntityRenderLayer` -> `com.moonsworth.lunar.client.cosmetics[...]` [LOCAL]
- `AttachedBone, RenderPass, PlayerModelType, FirstPersonArmMode, InactiveTask, AttachToOwnerTask,
  MoveToOwnerTask, WanderPositionResolver` -> `...cosmetics.gecko` [LOCAL]
- `HeightOffsetModuleType, ModuleType, ModuleType2` -> `...client.feature` [LOCAL]
- `MorphTracker, MorphTimeline, MorphRenderer, MorphRenderType, EmoteModel, EmoteModelRenderer,
  EmoteAnimator` -> `...cosmetics.emote` [LOCAL]
- `CompanionDebug` -> `...client.mod.misc.debug` [LOCAL]
- `ClothCloakUpdater, ClothCloakSolver, ShaderCloakRenderer, SprayManager, SprayPlacementImpl,
  BadgeBridge` -> `...client.cosmetics` / `...driver.bridge` [LOCAL]

Limits:

- The Reversal tree is a deobfuscated reconstruction, not the shipped jar; method bodies exist for
  most classes but a few are stubs. Where a class was unreadable I cited the prior doc instead.
- `indexType` -> flat model resolution is read from `CosmeticManager.method7` and the two index
  files; 3 of 272 index types (`pet`, `basketbunny`, `clover.png`) have no index entry in this
  snapshot [LOCAL].
- The JIT descriptor aggregates (attached bone, `type`, geo texture dimensions) come from the 85
  descriptors installed on this machine, not from all 1,342 GeckoLib catalogue entries; they are
  [LOCAL] samples, and the per-family distributions are stated with their sample counts.
- `special` semantics are [INFERRED] from its distribution because `isSpecial()` has no consumer
  in the Reversal tree.
- Our-support claims are read from `render_scene.rs` / `OjbsWorld.java` at the cited lines;
  `crates/ojbs-cosmetics` capabilities come from the module file list and prior doc 78 sec 10.
- All Lunar assets are local-only per `ASSETS-LOCAL-ONLY.md`; this doc contains no asset bytes.
