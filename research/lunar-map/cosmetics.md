# Lunar cosmetics area map

Corpus: lunar.jar 2.23.41 extracted under `%TEMP%\lunar-re` (20,892 class files).
Readable reference: `%TEMP%\swarm\web\Lunar-Client-Reversal` (2.22.35, 215 classes under `client/cosmetics`).
Dossiers: research/10, 20, 22, 33, 38, 51, 62, 78, 92, 114.

## How this area was found

1. String-constant needles first. `rg -a` over the whole corpus for `AttachedBone`, `CosmeticSlot`, `bodywear`, `bandanna`, `lunar:cosmetics`, `.gek.json` and `moonsworth/lunar/client/*/cosmetic` hit only a handful of files because the jar obfuscates string constants too. The survivors were the real anchors: `pculonbxhqvryb` (category enum, contains `bandana-28x28`, `lunarbandannas`, `hat-40x40`, `lunarhats`, `headwearui`), `jmkmslxjuxulpd` (CosmeticManager, `cosmetics.json`, `dev_cosmetics.json`), `jwvhdmskbvfjaa` (legacy dragon wings JIT definition) and `bcphmverwqzrse` (catalogue entry fields `morph`, `morphDuration`, `geckolibCosmetic`).
2. Superclass and interface chains from those anchors. `pculonbxhqvryb implements ruqozytktnspky` pulled in the whole cosmetic-type registry; `wybdbbojwkneor implements ruqozytktnspky` pulled in the owned-cosmetic catalogue; `doeygxlykfrdsb` (the cosmetic render-layer interface) pulled in `aqxbpdlpqagmrz`, `hwybfswfvqhwls` and `pkpvmtlcquxhvn`.
3. Package clustering. The three real cosmetic packages are `ssmpdelqclmntm.ygkraympifupqu` (69 class files: catalogue, types, 3D skins, cloth cloak, shader cloak, equip conditions), `szqtukmelnhzeu.nfqkzzifmvsonp.umanghcbdcrnco` (32: 3D-skin voxel pipeline and GeckoLib layers) and the GeckoLib/model engine `szqtukmelnhzeu.nfqkzzifmvsonp` (2,702 class files, 108 subpackages). The manager side is `fezrnkshcocqyz.ptqluowbnpxkso` (423 class files, ~20 cosmetic-related).
4. Call-graph confirmation. Every class in the core packages was decompiled (Vineflower, into `%TEMP%\swarm\map-cosmetics`) and read at header/constant-pool level. Classes that only reference cosmetics from the outside (render mixins, GUI screens, settings enums) were classified from their constant pool and not decompiled.

Bounded reads: 143 Java source files decompiled from 221 class files; the remaining ~2,800 classes in the area are rolled up by package family below and were classified from package position plus the references of the anchors, not read individually.

## 1. Cosmetic core - `com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| bcphmverwqzrse | Catalogue entry for one cosmetic (`lunar:cosmetics.json`) | fields `id name resource category indexType morph morphDuration geckolibCosmetic special animated item_material hideOnProfileExternal colors tags` | cosmetics/CosmeticIndexEntry | LOCAL |
| bcphmverwqzrse$rvlwaopymumjnz | Catalogue entry builder/companion | inner class of the entry | cosmetics/CosmeticIndexEntry | INFERRED |
| pculonbxhqvryb | Cosmetic category/type enum (28 values) | `CLOAK WINGS HAT PET SUITS ...`; resource dirs `lunar hat-40x40 lunarhats bandana-28x28 lunarbandannas mask-28x28`; `implements ruqozytktnspky` | cosmetics/CosmeticCategoryType | LOCAL |
| rdiyotmqvscfkd | Cosmetic display type enum | values `HAT CLOAK BODYWEAR WINGS GECKOLIB`; referenced by `pculonbxhqvryb.WINGS(..., rdiyotmqvscfkd.WINGS, ...)` | cosmetics/CosmeticSlot | LOCAL |
| wybdbbojwkneor | Owned cosmetic record | fields `id name resourceLocation display itemType animated gifter itemMaterial tags colors desiredSkin isFreeLunarPlus isFavorite isKnown` | cosmetics/OwnedCosmetic | LOCAL |
| wybdbbojwkneor$1 | Owned cosmetic companion | inner class | cosmetics/OwnedCosmetic | INFERRED |
| ualxlqyeaowwql | Equipped-cosmetic JSON serializer | `implements ruqozytktnspky`; `metadata`; `provide() JsonElement`; wraps `wybdbbojwkneor` + `qhzjyhgujtvgxf` | cosmetics/CosmeticMetadata | LOCAL |
| dehugaukenpiaw | Per-player cosmetic profile JSON | fields `uuid username message`, ctor `(@Nullable UUID, String, String, boolean)`; `provide()` | none exact (player profile payload in CosmeticManager) | LOCAL |
| tbxgecfuqsjxjb | Cosmetic registry interface | `static bkojljwzziipec()`, iterates `dogbhumbirxbig.tarlorrxqmglui` services and calls `isPlaying` | framework service interface (no counterpart) | INFERRED |

### 1a. 3D skins / render context - `...ygkraympifupqu.eewewowkwyiwud`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| fsusbidguwqkat | Render context enum | fields `usesPlayer inGui`; methods `isInWorld isOnPreviewModel isFirstPerson isUsesPlayer isInGui` | cosmetics/emote/RenderContext | LOCAL |
| szktvavjjhwwaw | Cosmetics render style enum | values `NORMAL EMISSIVE NORMAL_GLINT` | none exact (RenderPass enum in ours) | LOCAL |
| sitmekyesonadl | 3D-skin layer voxel renderer | maps `yitouotbpsmnsf` to renderers in a WeakHashMap; `ByteBuffer`; `ispuovednnbzxd(ljopaihualioln, znkhewomfyfuty)` | cosmetics/skin/BodyOverlayLayerRenderer | INFERRED |
| soyuujkumkiogj | First-person cosmetic renderer | message `Error while rendering first-person cosmetic`; `implements ekiqxbyrbiftqh` | cosmetics/CosmeticLayerExtension (closest) | LOCAL |
| xdpcgxacqbjlct | Matrix stack (push/pop, 32 deep) | field `igxtmgbnnkgwvu[]`, `push() pop()`, Vector3f/Quaternionf entries | cosmetics/gecko/ModelMatrixStack | LOCAL |
| ivzwmotmqsfdfm | Enchanted-glint colour helper | `textures/misc/enchanted_item_glint.png`; `bqierzxhqsnnbr()` returns Color | none exact (render util) | LOCAL |

### 1b. Cloth cloak - `...ygkraympifupqu.ezlxzxbksgqxwi`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| hwybfswfvqhwls | Cloth cloak render layer | `implements doeygxlykfrdsb<drtxtfpvhofzco, hntxjibqojzetv>`; `UVSection(minU, maxU, minV, maxV)`; `low_body`; six UV sections; static `ydiaerigoioaux = 22` | cosmetics/ClothCloakUpdater + CosmeticLayerRenderer | LOCAL |
| hwybfswfvqhwls$lybylcqzfifcik | UV section record | inner record of the layer | cosmetics/CloakTextureSlicer | LOCAL |
| hwybfswfvqhwls$aafgbcbzyxutjb | Cloth mesh strip | inner class | cosmetics/ClothCloakSolver | INFERRED |
| hwybfswfvqhwls$pwpncbvkqloran | Cloth render pass | inner class | cosmetics/ClothCloakSolver | INFERRED |
| hwybfswfvqhwls$ktqifqpvfxvizs | Cloth vertex emitter | inner class | cosmetics/ClothCloakSolver | INFERRED |
| dxswfevpirskyu | Cloth node (position, normal, lock) | fields `Vector3f dtzabrldjykdxv feoioxxvgipfbd uehxvgvpccztjc`, `boolean locked`, `xjyrnewppvufky` owner; `onhnhpfttzmnpn(Vector3f)`, `abvjmkxegysfsm(float)` | cosmetics/ClothCloakSolver | LOCAL |
| aukrimxvselmhq | Cloth strip (two nodes + rest length) | fields `dxswfevpirskyu mltqmenjqdrqyt flsaqtirxlmrgr`, `float zurxrxnagphlyj`; `tzvdmadjfjjqwh()` | cosmetics/ClothCloakSolver | LOCAL |
| kvvgvhmycbyuql | 2D grid direction enum | fields `i j`; `getAdjacent getOpposite getI getJ` | none exact | INFERRED |
| xjyrnewppvufky | Cloth simulation grid + physics thread | string `Cloth Cloak Physics Thread`; owns node grid | cosmetics/ClothCloakSolver (thread) | LOCAL |

### 1c. Shader cloak - `...ygkraympifupqu.oxuuwxdlwcakrq(.kwzukuxgegywxv)`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| gfsnlszyfoigqk | Shader-cloak controller (FBO, shaders, screenshot) | `Unable to fetch VSH shader!`, `shader_cloak_`, `Failed to generate shader cloak FBO!`, `Lunar Shader Cloak #`, `lunar_shader_cloak`, `screenshots`, `PNG` | cosmetics/ShaderCloakRenderer | LOCAL |
| gfsnlszyfoigqk$tbngwhkrkdaavb | Cloth node list entry | inner class | cosmetics/ShaderCloakRenderer | INFERRED |
| gfsnlszyfoigqk$1 | Controller companion | inner class | cosmetics/ShaderCloakRenderer | INFERRED |
| znbpisyorthfil | Shader-cloak program wrapper | ctor `(gfsnlszyfoigqk)`; `implements awodjopfeatidn`; `ltqdcybihuidoc(BiConsumer<String, xjmmanzqbzlkbh>)` | cosmetics/ShaderCloakRenderer | LOCAL |
| bggcgulzufcgfv | Cloth force registry | `Map<feqptvlhehciyd, BiConsumer<gfsnlszyfoigqk, rjabclwhrdhrtb>>` and `Map<..., Consumer<...>>`; `0.05F` | cosmetics/ClothCloakSolver | LOCAL |
| lraouvgxnhwvxm | Render-target size state | static `width height`, `stwcjpgcgoklcu`; setter/getter pairs | none exact (render state) | LOCAL |
| mthedipqvswffv | Shader uniform matrices | `LunarModelViewMat LunarNormalMat LunarProjectionMat LunarLegacyUISize`; Matrix4f fields | render/shader/ShaderUniformUpdater | LOCAL |
| meukjricqsyler | Shader source string helper | `gmhcmzdonhxgde()`, `wqthtloxcirfho(String, int)` | none exact | INFERRED |
| ngqihoyhykhtpt | Sliding-window smoothing buffer | `int gpppeovafemgur = 20`, three `double[20]` rings, `ytghsrowlkxasz(double,double,double)`, `pxvfdqlhrrvzhh()` | cosmetics/ClothCloakSolver (damping) | INFERRED |
| wrwrylnwbxvomo | Vertex-format factory facade | nested `okytcmpghrnvyn qtnpzeypqaiumk zalwbnnmuzjonh yrlsqwehwmdbnc`; `bridge$getBuffer`, `orElseThrow` | none exact | LOCAL |
| tazwhfgbaqrkxa | Shader program descriptor interface | `dgytkpzydqtynr(String,String)`, `wuycgauiehyczn() int`, `@Nullable` return | cosmetics/ShaderCloakRenderer | INFERRED |
| eyqxftpisseelx | Shader pipeline interface | methods referencing `feqptvlhehciyd`, `dgmobtxzaqumbq`, returns `tazwhfgbaqrkxa` | cosmetics/ShaderCloakRenderer | INFERRED |
| anjidaqrrbvgyu | Cloak model features interface | string `No cloak model for this Minecraft version`; `G(II)gfnjcmbvrmrntc` | cosmetics/EntityRenderLayer | INFERRED |
| anjidaqrrbvgyu$frsqhvrnqejtqw | Feature flag record | inner class | cosmetics/EntityRenderLayer | INFERRED |

### 1d. JIT descriptor - `...ygkraympifupqu.ihqepwskouehfl`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| zateqjmzjxlitn | `.gek.json` descriptor with height offset range | `extends dwhctlwxlxhyor`; field/reader `heightOffsetRange` | cosmetics/CosmeticModelRenderer + gecko/FormatVersion | LOCAL |

### 1e. Equip conditions and player profile - `...ygkraympifupqu.wospsvkpidfirw(.pzhgimkmgmmcdy)`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| fxtykuhrhzgdox | Player cosmetic profile | fields `id name favorite createdAt updatedAt skin badge cosmetics` | none exact (CosmeticManager per-UUID profile) | LOCAL |
| mbypwgkprkpvsp | Equip-condition base | `abstract class mbypwgkprkpvsp<T>`; string `Unknown EquipCondition: ` | cosmetics/emote/EquipConditionPredicate | LOCAL |
| pjbodaukxgrytt | Outfit tree | `List<bcdmalrfiknonv> oszxieuqnwrryd`, `fxtykuhrhzgdox ivburzlabulzps`, `antmsfamhelgkl(): OutfitTree` | cosmetics/emote/ConditionalOutfitTree | LOCAL |
| bxubovddqjbeta | Biome-temperature condition | `extends mbypwgkprkpvsp<BiomeTemperatureCondition>` | cosmetics/emote/TemperatureEquipCondition | LOCAL |
| ciolmlmtstctte | Movement-state condition | `extends mbypwgkprkpvsp<MovementStateCondition>` | cosmetics/emote/StateEquipCondition | LOCAL |
| cxmtelzaulribr | Radio-playing condition | `extends mbypwgkprkpvsp<RadioPlayingCondition>` | cosmetics/emote/BooleanEquipCondition (closest) | INFERRED |
| djuukagxtstngp | Dimension condition | `extends mbypwgkprkpvsp<DimensionCondition>` | cosmetics/emote/NamedEquipCondition | INFERRED |
| gvjgoefcctqhmi | In-liquid condition | `extends mbypwgkprkpvsp<InLiquidCondition>` | cosmetics/emote/LiquidEquipCondition | LOCAL |
| kegemydenznsiq | Passenger-of-entity condition | `extends mbypwgkprkpvsp<PassengerOfEntityCondition>` | cosmetics/emote/ConditionEquipCondition | INFERRED |
| lwgpknofnlcqgq | On-fire condition | `extends mbypwgkprkpvsp<OnFireCondition>` | cosmetics/emote/BooleanEquipCondition | LOCAL |
| whupaaejfbraiw | Server condition | `extends mbypwgkprkpvsp<ServerCondition>` | cosmetics/emote/PatternEquipCondition | INFERRED |
| yeggpexivcemuh | Weather condition | `extends mbypwgkprkpvsp<WeatherCondition>` | cosmetics/emote/NamedEquipCondition | INFERRED |
| yxutshyewqiicl | Time condition | `extends mbypwgkprkpvsp<TimeCondition>` | cosmetics/emote/TimeEquipCondition | LOCAL |

## 2. 3D-skin voxel pipeline - `com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.umanghcbdcrnco`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| scxzhnqayqoxhe | 3D-skins render config | `extends rryjgwqvmdohei`; keys `enableHat enableJacket enableLeftSleeve enableRightSleeve enableLeftPants enableRightPants baseVoxelSize bodyVoxelWidthSize headVoxelSize firstPersonVoxelSize renderDistanceLod enableSkulls enableSkullsItems skullVoxelSize` | cosmetics/PlayerModelPartVisibility | LOCAL |
| ieuxcfcdmzodik | Skin-model factory | `cjhbrodiabcypg[] wjvtuoytjkwphv(mofwscrogaxrqc, boolean)`, `cbnkcuiqckexxo`, `nmeqhrnqnkxbfc`, `wtumjqldkdrnlg(..., vndarwenoddhgh.zhflywcfsavcfx)` | cosmetics/skin/SkinLayerFactory | LOCAL |
| ozquyzugkfxrav | Skin-model render dispatch | `rspdtcijrioqiw(yoppwxfbekiprb, boolean, hntxjibqojzetv, ...)`, `ojzrqjzujdlkai(...)` | cosmetics/skin/SkinLayerRenderer | LOCAL |
| njuiuubedtsoir | Skin-layer cache manager | caches `lihjestptfyoqx<cjhbrodiabcypg>`, `...[]`, `byekuiddjkdeyx`; WeakHashMaps keyed by `dawbbjvqsuzoaf`, `fdmepplwzpevoi`; `ttgjdplnfkiznb(hntxjibqojzetv)` | cosmetics/skin/SkinLayerCache | LOCAL |
| njuiuubedtsoir$cvsakunudacukt | Cache entry | inner class | cosmetics/skin/SkinLayerCache | INFERRED |
| njuiuubedtsoir$yaauhizpscjaxm | Cache entry | inner class | cosmetics/skin/SkinLayerCache | INFERRED |
| byekuiddjkdeyx | Skin texture data record | fields `int brhrfgczsintau wfacivundziqcn`, `long[] adcialxcwnrmgv bxkdeolfovrcdc`; `bridge$getWidth/Height`, `kkinbyoxemerkk`, `cvzbytldcrfpso` | cosmetics/skin/SkinDataCache | LOCAL |
| lihjestptfyoqx | Bounded cache | generic `lihjestptfyoqx<T>` with two ints (64, 64 at call sites) | cosmetics/skin/SkinDataCache (cache core) | LOCAL |
| vndarwenoddhgh | Solid skin-pixel to voxel wrapper | `SolidPixelWrapper.Dimensions(width, height, depth)`, `VoxelPosition(x,y,z)`, `Position(x)`, `UV(u,v)`; `SkinLayers3D: `; nested `glocjczdwznadl kmndtoxdrinkxr msafcsuldsvyir suqujuanwndwye zhflywcfsavcfx` | cosmetics/skin/SolidPixelWrapper | LOCAL |
| bmweeukemikebb | Voxel cube (faces + positions) | fields `ezgqqpohqzuati[]`, `qnwswhdsiwihey[]`; nested face entries | cosmetics/gecko/ModelCube | LOCAL |
| cjhbrodiabcypg | Skin part model group | fields `float x y z xRot yRot zRot`, `boolean visible`, `List<bmweeukemikebb>`, `knfjkwvjllcapz iabdvsroflwhcm`; `rscnoajzlvrtam(yoppwxfbekiprb)`; string `lunar_3d_skins` | cosmetics/skin/SkinPartEntry | LOCAL |
| tjugabfjwhbfxr | Voxel cube builder | `List<bmweeukemikebb> cubes`, `gjzkqlhjjyimfs(int,int)`, `dfxjxwfgojalut(int,int)`, `leurstafeigdcd(boolean)`, `jmnbczyocirbqy(..., ezgqqpohqzuati[], ezgqqpohqzuati[][])` | cosmetics/skin/CubeListBuilder | LOCAL |
| ezgqqpohqzuati | 3D axis direction enum | fields `axis axisDirection`; `getOpposite getStepX getStepY getStepZ getAxis getAxisDirection` | cosmetics/gecko/ArmorSlot (closest; no exact) | INFERRED |
| aiupailndtgwhu | Skin overlay draw helper | `sfgynowogorciw(dawbbjvqsuzoaf, roawjtmznsdcew)`, `hdchpznhaywqny(dzosuptqmkgobt, roawjtmznsdcew)` | cosmetics/skin/LegacySkinLayerRenderer | INFERRED |
| ebgohtubofavfl | Head-skin layer feature renderer | `hasHeadSkinLayer(hntxjibqojzetv)`, `init()`, `close()`; `implements cmbhqgabmlqper, bxubileqfwcvqz` | cosmetics/skin/HatLayerRenderer | INFERRED |
| gtnzubzngpyqiw | Head-skin layer cache | `lihjestptfyoqx<Boolean>` (64,64); `hasHeadSkinLayer(hntxjibqojzetv)`, `iuzxnkfxlghfdu(mofwscrogaxrqc)` | cosmetics/skin/SkinOverlayDetector | LOCAL |
| ilpmyncwbxvbhy | `mod-skinlayers3d` module | string `mod-skinlayers3d`; `implements gwuendbwixmdtt` | framework mod module (no Reversal counterpart) | LOCAL |

### 2a. GeckoLib cosmetic layers - `...umanghcbdcrnco.kietwdojtkfyeo`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| aqxbpdlpqagmrz | Body-wear GeckoLib layer across five skin slots | `implements doeygxlykfrdsb<drtxtfpvhofzco, hntxjibqojzetv>`; `BodyLayerFeatureRenderer.Layer(layer=, mirrored=, part=, shape=, vanillaGetter=, configGetter=)`; nested `bsoddohrbcanah oqdiiaquyjdpzv rvivwuouwocqds` | cosmetics/BodywearCosmetic + CosmeticModelRenderer | LOCAL |
| aqxbpdlpqagmrz$bsoddohrbcanah | Skin-slot descriptor | inner class | cosmetics/BodywearCosmetic | INFERRED |
| aqxbpdlpqagmrz$oqdiiaquyjdpzv | Layer part entry | inner class | cosmetics/BodywearCosmetic | INFERRED |
| aqxbpdlpqagmrz$rvivwuouwocqds | Layer part entry | inner class | cosmetics/BodywearCosmetic | INFERRED |
| aqxbpdlpqagmrz$1 | Layer companion | inner class | cosmetics/BodywearCosmetic | INFERRED |
| pkpvmtlcquxhvn | Head/hat GeckoLib layer (two passes) | `implements doeygxlykfrdsb<...>`; nested `etogopfsrnuubw` | cosmetics/skin/HatLayerRenderer | LOCAL |
| pkpvmtlcquxhvn$etogopfsrnuubw | Secondary helmet-copy pass | inner class | cosmetics/skin/HatLayerRenderer | INFERRED |
| yrfzjwkssvmnsc | Cosmetic layer registry singleton | static `aqxbpdlpqagmrz qmyspoyeqhpscr`, `pkpvmtlcquxhvn yejckcdlxcpoct`; `pdofkxseqsfvfx(drtxtfpvhofzco, gajihljuhutnjb, float)` | cosmetics/CosmeticLayerRendererImpl | LOCAL |

## 3. Cosmetic manager and services - `com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| jmkmslxjuxulpd | Cosmetic manager | `extends tniyyjpzorocqt<wybdbbojwkneor>`; `lunar cosmetics.json`, `dev_cosmetics.json`, `Could not find cosmetics index file: `, `Cosmetics reloaded.`, `CosmeticManager`, `Error while creating frame snapshot!` | cosmetics/CosmeticManager | LOCAL |
| jmkmslxjuxulpd$1 | Manager companion | inner class | cosmetics/CosmeticManager | INFERRED |
| jdqsdivcadrhqo | Emote manager | `Couldn't perform emote (%s) as you do not own it`, `active ownedEmotes equippedEmotes freeLunarPlusEmote`, `emoteJoinAlreadyTaken emoteJoinNotNearby`, `Invalid emote soundtrack.` | cosmetics/emote/EmoteManager | LOCAL |
| uamwahtjxsovzt | Outfit manager | `outfits defaultOutfitId`, `Created Outfit`, `Cannot delete the default outfit`, `Applied %s outfit`, `classic default Default Outfit` | cosmetics/OutfitManager | LOCAL |
| rhwcgqgjthjkep | Badge manager | `extends lswegndsayogmp<Integer, bbftfvdgqbswhg>`; `lunar badges.json`, `reloadBadges reloadTextures`, `BadgeManager`, `Loaded %d badges` | none in Reversal cosmetics | LOCAL |
| xydcqjzbovxjgc | Store-preview session manager | `extends tniyyjpzorocqt<Void>`; `Received start store preview session push`, `Cosmetic Preview World`, `https://store.lunarclient.com/checkout/instant?package=` | cosmetics/CosmeticPreviewManager | LOCAL |
| uxibiwmefcuctj | Cosmetic compatibility registry | `lunar cosmetics/compat.json`, `allow_all`, `{material}`, `dragon_wings`, `slots limit default_slots presets name`, `Could not load the cosmetic compatibility json file` | cosmetics/CosmeticCompatibility | LOCAL |
| haamebaziapbfq | Cosmetic ownership/matcher service | `implements qbsxjukwdoujty`; maps UUID to `ikfbwltpmehfgn`, checks `jtoidjfrtotruf(pculonbxhqvryb)`, returns `ualxlqyeaowwql` -> `wybdbbojwkneor` | cosmetics/CosmeticMatcher | INFERRED |
| dxktbwzgbadhdt | Gadget projectile handler | `Error while ticking gadget projectile`, `Error while moving gadget projectile trails` | none exact | LOCAL |
| sgoqurayaastem | Client settings enum (cosmetic-relevant entries) | `advancedMode borderlessFullscreen ... transparentBackground packPreviews friendsMenu friendOnlineStatus` | none (settings registry) | LOCAL |
| isabrxzubkzdsf | Cosmetic settings enum | `renderCosmeticParticles renderSprays renderClothCloaks renderEmotes ... showCloakOnElytra scaleHatWithSkinLayer` | none (config keys) | LOCAL |
| atejjiwmmqsslz | Cosmetic service base | `implements nkduuhipfowbcr, jxiwshadsbitmp, Iterable<wlqmpowqqreyyo>`; holds `ymcojylhbgyccw` | framework service (no counterpart) | INFERRED |
| jfsfavtqueierb | Cosmetic service registrar (AutoService) | registers ~100 `puvcbrhkvfoofp` condition/module factories; constants `MC_VERSION` | framework service registration | LOCAL |
| ifiqmacytguycl | Dev shader descriptor | `Unable to find dev shader '%s'!`, `fragment vertex type value renderOnTick renderWidth renderHeight uniforms samplers`, `Shader Editor` | cosmetics/gecko/GlResources (closest) | LOCAL |
| fzpabuphiduemu | Shader injection into `lunar-shaders` | `lunar-shaders`, `lunar/shader-inject/`, `#define LUNAR_HUD_SHADER_COMPAT`, `blit SourceRect DestinationRect`, `vsh/ .json .vsh .fsh` | render/shader pipeline (not cosmetics) | LOCAL |
| gelzkvhhmpzrtm | Shader/resource marker interface | `extends wlqmpowqqreyyo` | none | INFERRED |

## 4. Cosmetic definitions - `com.moonsworth.lunar.client.zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| rbjbkaihdxlgml | `.gek.json` definition base (Gson) | factory `xmzeobtyygzdfs(ResourceLocation, String)`; `!geckolib-cosmetic-definition.json`; `cosmetic_options` | cosmetics/gecko/FormatVersion + BedrockGeometryFile | LOCAL |
| gzpmovxzkcxrlh | Definition field holder | `show_during_emote special_cosmetic_type cosmetic_options attached_bone` | cosmetics/gecko/FormatVersion | LOCAL |
| wvedduiyyhxyir | Definition field holder (extended) | `show_during_emote special_cosmetic_type cosmetic_options attached_bone` | cosmetics/gecko/FormatVersion | LOCAL |
| oxzvcdwbjggbyk | Definition field holder | `show_during_emote special_cosmetic_type cosmetic_options` | cosmetics/gecko/FormatVersion | LOCAL |
| vjcazrswsczqgr | Attached-bone enum/interface | `boneName`, `getBoneName` | cosmetics/gecko/AttachedBone | LOCAL |
| jetbmbffqokedr | Molang query name registry | `molang_query`, long name list `hatmbjxxdilrbtz;gqliupvtxlygcj;...` | cosmetics/gecko/MolangFunctionRegistry | LOCAL |

## 5. Cosmetic debug overlays - `...nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| eesrocrnckwlcj | Debug render category enum | `CLOAKS BODYWEAR SPRAYS`, `FROM_COSMETIC_TYPE`, `renderCloaks categoryCloaks renderBodywear ...`; inner `$1` has `CLOAK`, `BODYWEAR_UI` | mod/misc/debug (no exact) | LOCAL |
| zxnbdatjbqhvau | Cosmetics debug mod | `COSMETICS_DEBUG_MOD`, `Cosmetics Debug`, `statTotalCosmetics`, `statLoadedCosmetics` | mod/misc/debug/ShaderDebugMod (pattern) | LOCAL |
| yihdodfljzgili | Cosmetic selection debug widget | `selectCosmeticPrev/Next`, `bridge$getCosmetics`, `cosmetic loadingCosmetic`, `COSMETICS_DEBUG_SELECTION` | none exact | LOCAL |
| ckvfvzarbdywmd | Molang-values debug controller | `molangDisplayMode molangValueFilter molangHighlightChanges molangOverrides forcedMolangState` | none exact | LOCAL |
| mglpzdwuqrskmw | Molang eval / reload debug actions | `molangEvalExpression`, `reloadAllCosmetics`, `Cosmetic: none`, `Molang values:`, `Reloaded cosmetic JIT resources.` | none exact | LOCAL |
| ieapbgzajrjczi | Debug highlight render layer | `Lunar Cosmetic Debug Highlight`, `lunar_cosmetic_debug_highlight`, `cosmetic_highlight_normal_z`, `CosmeticDepth` | none exact | LOCAL |
| ieapbgzajrjczi$rlrmjjzclwvbnr | Highlight vertex emitter | inner class | none | INFERRED |
| lltdruwjqahfvi | Bounding-box debug toggle | `COSMETICS_DEBUG_OVERLAYS`, `cosmeticsDebugBoundingBoxes` | none exact | LOCAL |
| ppbbbbyjscnerb | Render-stats debug controller | `COSMETICS_DEBUG_RENDER_STATS`; inner `$urhnhwthfjathd` has `CLOAK SPRAY pathCloak pathSpray` | none exact | LOCAL |
| qrgphonbvmvmbj | Playback debug controller | `COSMETICS_DEBUG_PLAYBACK` | none exact | LOCAL |
| vupvrxtgpidhkn | Toggles debug controller | `COSMETICS_DEBUG_TOGGLES` | none exact | LOCAL |
| wajmdvbxtajtwy | Molang display mode enum | `molangDisplayUsed molangDisplayAll molangDisplayOff` | none | LOCAL |
| xmzwcjipovlsbt | Controllers debug view | `COSMETICS_DEBUG_CONTROLLERS`, `animatingBones` | none exact | LOCAL |
| zvkvqcjpcsejuq | Skin-map bridge debug | `bridge$getSkinMap`, `bridge$getSkinType` | none exact | LOCAL |
| qrueqhzsgdhgnc | Debug cosmetic path enum | `SPRAYS SPRAY CLOAKS CLOAK` | none | LOCAL |
| chhyhqmhewbmjz | Keyframe-event debug toggle | `COSMETICS_DEBUG_KEYFRAME_EVENTS` | none exact | LOCAL |
| auifyuomnayymr | Waïla debug companion | `vjcrmnggivhatf`, `COSMETICS_DEBUG_WAILA` | none exact | LOCAL |
| antbutfmesplcz | Companion debug toggle | `COSMETICS_DEBUG_COMPANIONS` | none exact | LOCAL |

## 6. GeckoLib / model engine - `...nfqkzzifmvsonp` (family roll-up)

| obf class / package | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| hqqfknkxowrwov (1,185 class files) | GeckoLib engine: geometry, bones, animation controllers, Molang bindings, render tasks | anchor classes `aqxbpdlpqagmrz`/`pkpvmtlcquxhvn` implement `doeygxlykfrdsb` and call `hqqfknkxowrwov/wornklrrxfmabw`, `buqogevcmrccvx`; `jfsfavtqueierb` registers every subpackage as an equip-condition module | cosmetics/gecko (57 named classes) | INFERRED |
| criahtmvtyfpbk (315) | Model/animation data types used by the layers | referenced from the layer descriptors (`zarazvuw... irfgnxnpdjslmk`, `qhztlvhersqjsg`) | cosmetics/gecko (AnimationFileLoader, BedrockGeometry) | INFERRED |
| vjmlmvvwvmyuts (161) | Cosmetic render layers and debug UI (see section 5) | `fonbvtttpykhdh/pjucfkgpjectwg` builds cloak shader textures; `ohfpycadpwrbrt` is the debug package | cosmetics/emote + mod/misc/debug | INFERRED |
| ~100 condition subpackages | Equip-condition modules, one package per condition (e.g. `pcbqcabpmiaudm`, `ilsmdzftggkrtu`, `synckasigeeemw`) | each referenced by `jfsfavtqueierb` as a `puvcbrhkvfoofp` service; base shape is the `mbypwgkprkpvsp` condition contract | cosmetics/emote/*EquipCondition | INFERRED |
| yunjccnjbtnaoa | Cosmetic show-filter helpers | `showCosmetics showSprays bridge$hasCosmetics bridge$getCosmetics canShowCosmetic CLOAK` | cosmetics/CosmeticRenderFilter | LOCAL |

## 7. Molang runtime - `com.eliotlash.molang`

Third-party Molang evaluator bundled into the jar (104 class files, 81 decompiled sources in this pass).

| obf class / package | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| Molang, Parser, Lexer, Evaluator, Expr, Stmt, Token, TokenType, Operator, Keyword | Core Molang language | class names and declarations in the corpus | cosmetics/molang (49 classes) | LOCAL |
| functions (+ classic, limit, rounding, strings, utility) | Builtin function set | `Abs Acos Atan2 Clamp CosDegrees DiceRoll LerpRotate MinAngle StrEquals ...` | cosmetics/molang/MolangBuiltinFunctions | LOCAL |
| ast | AST nodes | `Accessible Assignable ASTTransformation` | cosmetics/molang/MolangExprCompiler | LOCAL |
| variables, utils | Runtime variables and helpers | `RuntimeVariable`, `MathUtils`, `JsonUtils`, `Interpolation` | cosmetics/molang/MolangAnimationState | LOCAL |

## Counts

- **Class files belonging to the area (inventory):** 69 (cosmetic core) + 32 (3D-skin pipeline) + 104 (Molang) + 16 (manager subset) + ~21 (debug overlays) + ~10 (definition/JIT descriptor) + 2,702 (GeckoLib/model engine) ≈ **2,954**. The engine package is the bulk and is mapped by family, not individually.
- **Classes mapped individually (rows in the table and JSON index):** 106 entries; each carries one obf class or one package family.
- **High / medium / low confidence:** 84 high (`LOCAL`), 22 medium (`INFERRED`), 0 low.
- **Decompiled:** 143 Java source files from 221 class files (Vineflower, JDK 21, into `%TEMP%\swarm\map-cosmetics`; nothing written to the repo). `lunar-full-src` was present but partial (3,526 files, protobuf classes only, no cosmetic sources), so the needed classes were decompiled here.

## JSON index

```json
[
{"obf":"ssmpdelqclmntm.ygkraympifupqu.bcphmverwqzrse","role":"cosmetic catalogue entry","evidence":"fields id name resource category indexType morph morphDuration geckolibCosmetic","reversal":"cosmetics/CosmeticIndexEntry","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.pculonbxhqvryb","role":"cosmetic category enum (28 values)","evidence":"CLOAK WINGS HAT PET SUITS; hat-40x40; lunarbandannas; mask-28x28","reversal":"cosmetics/CosmeticCategoryType","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.rdiyotmqvscfkd","role":"cosmetic display type enum","evidence":"HAT CLOAK BODYWEAR WINGS GECKOLIB","reversal":"cosmetics/CosmeticSlot","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wybdbbojwkneor","role":"owned cosmetic record","evidence":"id name resourceLocation display itemType animated gifter itemMaterial","reversal":"cosmetics/OwnedCosmetic","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ualxlqyeaowwql","role":"equipped cosmetic JSON serializer","evidence":"implements ruqozytktnspky; metadata; provide()","reversal":"cosmetics/CosmeticMetadata","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.dehugaukenpiaw","role":"per-player cosmetic profile JSON","evidence":"uuid username message; provide()","reversal":"none exact","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.tbxgecfuqsjxjb","role":"cosmetic registry interface","evidence":"iterates dogbhumbirxbig.tarlorrxqmglui and calls isPlaying","reversal":"none","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.fsusbidguwqkat","role":"render context enum","evidence":"usesPlayer inGui; isInWorld isOnPreviewModel isFirstPerson","reversal":"cosmetics/emote/RenderContext","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.szktvavjjhwwaw","role":"render style enum","evidence":"NORMAL EMISSIVE NORMAL_GLINT","reversal":"none exact","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.sitmekyesonadl","role":"3D-skin voxel renderer","evidence":"WeakHashMap of renderers; ByteBuffer; ispuovednnbzxd","reversal":"cosmetics/skin/BodyOverlayLayerRenderer","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.soyuujkumkiogj","role":"first-person cosmetic renderer","evidence":"Error while rendering first-person cosmetic; implements ekiqxbyrbiftqh","reversal":"cosmetics/CosmeticLayerExtension","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.xdpcgxacqbjlct","role":"matrix stack","evidence":"32-deep transform array; push/pop; Vector3f + Quaternionf","reversal":"cosmetics/gecko/ModelMatrixStack","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.ivzwmotmqsfdfm","role":"enchanted-glint colour helper","evidence":"textures/misc/enchanted_item_glint.png; bqierzxhqsnnbr(): Color","reversal":"none exact","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.hwybfswfvqhwls","role":"cloth cloak render layer","evidence":"implements doeygxlykfrdsb; UVSection(minU,maxU,minV,maxV); six UV sections; low_body","reversal":"cosmetics/ClothCloakUpdater","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.hwybfswfvqhwls$lybylcqzfifcik","role":"cloak UV section record","evidence":"inner UVSection","reversal":"cosmetics/CloakTextureSlicer","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.dxswfevpirskyu","role":"cloth simulation node","evidence":"Vector3f position/normal; boolean locked; owner grid","reversal":"cosmetics/ClothCloakSolver","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.aukrimxvselmhq","role":"cloth structural strip","evidence":"two nodes + rest length float; tzvdmadjfjjqwh()","reversal":"cosmetics/ClothCloakSolver","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.kvvgvhmycbyuql","role":"2D grid direction enum","evidence":"fields i j; getAdjacent getOpposite","reversal":"none exact","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.xjyrnewppvufky","role":"cloth grid and physics thread","evidence":"string Cloth Cloak Physics Thread","reversal":"cosmetics/ClothCloakSolver","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.gfsnlszyfoigqk","role":"shader cloak controller (FBO, shaders, screenshot)","evidence":"shader_cloak_; lunar_shader_cloak; Failed to generate shader cloak FBO!; screenshots PNG","reversal":"cosmetics/ShaderCloakRenderer","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.znbpisyorthfil","role":"shader cloak program wrapper","evidence":"ctor(gfsnlszyfoigqk); implements awodjopfeatidn","reversal":"cosmetics/ShaderCloakRenderer","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.bggcgulzufcgfv","role":"cloth force registry","evidence":"Map<feqptvlhehciyd, BiConsumer<gfsnlszyfoigqk, rjabclwhrdhrtb>>; 0.05F","reversal":"cosmetics/ClothCloakSolver","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.lraouvgxnhwvxm","role":"render-target size state","evidence":"static width height; stwcjpgcgoklcu; setter/getter","reversal":"none exact","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.mthedipqvswffv","role":"shader uniform matrices","evidence":"LunarModelViewMat LunarNormalMat LunarProjectionMat LunarLegacyUISize","reversal":"client/render/shader/ShaderUniformUpdater","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.meukjricqsyler","role":"shader source string helper","evidence":"gmhcmzdonhxgde(); wqthtloxcirfho(String,int)","reversal":"none exact","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.ngqihoyhykhtpt","role":"sliding-window smoothing buffer","evidence":"three double[20] rings; ytghsrowlkxasz; pxvfdqlhrrvzhh","reversal":"cosmetics/ClothCloakSolver","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.wrwrylnwbxvomo","role":"vertex-format factory facade","evidence":"nested formats; bridge$getBuffer; orElseThrow","reversal":"none exact","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.tazwhfgbaqrkxa","role":"shader program descriptor interface","evidence":"dgytkpzydqtynr(String,String); wuycgauiehyczn(): int","reversal":"cosmetics/ShaderCloakRenderer","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.eyqxftpisseelx","role":"shader pipeline interface","evidence":"methods on feqptvlhehciyd/dgmobtxzaqumbq; returns tazwhfgbaqrkxa","reversal":"cosmetics/ShaderCloakRenderer","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.anjidaqrrbvgyu","role":"cloak model features interface","evidence":"No cloak model for this Minecraft version; G(II)gfnjcmbvrmrntc","reversal":"cosmetics/EntityRenderLayer","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.ihqepwskouehfl.zateqjmzjxlitn","role":"gek.json descriptor with height offset range","evidence":"extends dwhctlwxlxhyor; heightOffsetRange","reversal":"cosmetics/CosmeticModelRenderer","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.fxtykuhrhzgdox","role":"player cosmetic profile","evidence":"id name favorite createdAt updatedAt skin badge cosmetics","reversal":"none exact","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.mbypwgkprkpvsp","role":"equip-condition base","evidence":"abstract mbypwgkprkpvsp<T>; Unknown EquipCondition: ","reversal":"cosmetics/emote/EquipConditionPredicate","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pjbodaukxgrytt","role":"outfit tree","evidence":"List<bcdmalrfiknonv>; fxtykuhrhzgdox; antmsfamhelgkl(): OutfitTree","reversal":"cosmetics/emote/ConditionalOutfitTree","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.bxubovddqjbeta","role":"biome-temperature condition","evidence":"extends mbypwgkprkpvsp<BiomeTemperatureCondition>","reversal":"cosmetics/emote/TemperatureEquipCondition","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.ciolmlmtstctte","role":"movement-state condition","evidence":"extends mbypwgkprkpvsp<MovementStateCondition>","reversal":"cosmetics/emote/StateEquipCondition","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.cxmtelzaulribr","role":"radio-playing condition","evidence":"extends mbypwgkprkpvsp<RadioPlayingCondition>","reversal":"cosmetics/emote/BooleanEquipCondition","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.djuukagxtstngp","role":"dimension condition","evidence":"extends mbypwgkprkpvsp<DimensionCondition>","reversal":"cosmetics/emote/NamedEquipCondition","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.gvjgoefcctqhmi","role":"in-liquid condition","evidence":"extends mbypwgkprkpvsp<InLiquidCondition>","reversal":"cosmetics/emote/LiquidEquipCondition","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.kegemydenznsiq","role":"passenger-of-entity condition","evidence":"extends mbypwgkprkpvsp<PassengerOfEntityCondition>","reversal":"cosmetics/emote/ConditionEquipCondition","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.lwgpknofnlcqgq","role":"on-fire condition","evidence":"extends mbypwgkprkpvsp<OnFireCondition>","reversal":"cosmetics/emote/BooleanEquipCondition","confidence":"LOCAL"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.whupaaejfbraiw","role":"server condition","evidence":"extends mbypwgkprkpvsp<ServerCondition>","reversal":"cosmetics/emote/PatternEquipCondition","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.yeggpexivcemuh","role":"weather condition","evidence":"extends mbypwgkprkpvsp<WeatherCondition>","reversal":"cosmetics/emote/NamedEquipCondition","confidence":"INFERRED"},
{"obf":"ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.pzhgimkmgmmcdy.yxutshyewqiicl","role":"time condition","evidence":"extends mbypwgkprkpvsp<TimeCondition>","reversal":"cosmetics/emote/TimeEquipCondition","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.scxzhnqayqoxhe","role":"3D-skins render config","evidence":"enableHat enableJacket enableLeftSleeve baseVoxelSize headVoxelSize renderDistanceLod enableSkulls","reversal":"cosmetics/PlayerModelPartVisibility","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.ieuxcfcdmzodik","role":"skin-model factory","evidence":"cjhbrodiabcypg[] wjvtuoytjkwphv; nmeqhrnqnkxbfc; wtumjqldkdrnlg","reversal":"cosmetics/skin/SkinLayerFactory","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.ozquyzugkfxrav","role":"skin-model render dispatch","evidence":"rspdtcijrioqiw(yoppwxfbekiprb,...); ojzrqjzujdlkai","reversal":"cosmetics/skin/SkinLayerRenderer","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.njuiuubedtsoir","role":"skin-layer cache manager","evidence":"lihjestptfyoqx caches; WeakHashMap; ttgjdplnfkiznb","reversal":"cosmetics/skin/SkinLayerCache","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.byekuiddjkdeyx","role":"skin texture data record","evidence":"int width height; long[] data; bridge$getWidth/Height","reversal":"cosmetics/skin/SkinDataCache","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.lihjestptfyoqx","role":"bounded cache","evidence":"generic cache with capacity 64,64 at call sites","reversal":"cosmetics/skin/SkinDataCache","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.vndarwenoddhgh","role":"solid skin-pixel to voxel wrapper","evidence":"SolidPixelWrapper.Dimensions/VoxelPosition/UV; SkinLayers3D: ; nested zhflywcfsavcfx","reversal":"cosmetics/skin/SolidPixelWrapper","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.bmweeukemikebb","role":"voxel cube","evidence":"face enum[] + positions[]; nested face entries","reversal":"cosmetics/gecko/ModelCube","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.cjhbrodiabcypg","role":"skin part model group","evidence":"float x y z xRot yRot zRot; List<bmweeukemikebb>; lunar_3d_skins","reversal":"cosmetics/skin/SkinPartEntry","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.tjugabfjwhbfxr","role":"voxel cube builder","evidence":"gjzkqlhjjyimfs; dfxjxwfgojalut; jmnbczyocirbqy(direction arrays)","reversal":"cosmetics/skin/CubeListBuilder","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.ezgqqpohqzuati","role":"3D axis direction enum","evidence":"axis axisDirection; getStepX getStepY getStepZ","reversal":"cosmetics/gecko/ArmorSlot","confidence":"INFERRED"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.aiupailndtgwhu","role":"skin overlay draw helper","evidence":"sfgynowogorciw(dawbbjvqsuzoaf, roawjtmznsdcew); hdchpznhaywqny","reversal":"cosmetics/skin/LegacySkinLayerRenderer","confidence":"INFERRED"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.ebgohtubofavfl","role":"head-skin layer feature renderer","evidence":"hasHeadSkinLayer; init(); close(); implements cmbhqgabmlqper","reversal":"cosmetics/skin/HatLayerRenderer","confidence":"INFERRED"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.gtnzubzngpyqiw","role":"head-skin layer cache","evidence":"lihjestptfyoqx<Boolean>; hasHeadSkinLayer; iuzxnkfxlghfdu","reversal":"cosmetics/skin/SkinOverlayDetector","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.ilpmyncwbxvbhy","role":"mod-skinlayers3d module","evidence":"mod-skinlayers3d; implements gwuendbwixmdtt","reversal":"none","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.kietwdojtkfyeo.aqxbpdlpqagmrz","role":"body-wear GeckoLib layer over five skin slots","evidence":"implements doeygxlykfrdsb; BodyLayerFeatureRenderer.Layer(layer,mirrored,part,shape,vanillaGetter,configGetter)","reversal":"cosmetics/BodywearCosmetic","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.kietwdojtkfyeo.pkpvmtlcquxhvn","role":"head/hat GeckoLib layer (two passes)","evidence":"implements doeygxlykfrdsb; secondary etogopfsrnuubw pass","reversal":"cosmetics/skin/HatLayerRenderer","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.umanghcbdcrnco.kietwdojtkfyeo.yrfzjwkssvmnsc","role":"cosmetic layer registry singleton","evidence":"static aqx/pkpv instances; pdofkxseqsfvfx(drtxtfpvhofzco, gajihljuhutnjb, float)","reversal":"cosmetics/CosmeticLayerRendererImpl","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.jmkmslxjuxulpd","role":"cosmetic manager","evidence":"lunar cosmetics.json; dev_cosmetics.json; Cosmetics reloaded.; Error while creating frame snapshot!","reversal":"cosmetics/CosmeticManager","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.jdqsdivcadrhqo","role":"emote manager","evidence":"active ownedEmotes equippedEmotes; Couldn't perform emote (%s) as you do not own it","reversal":"cosmetics/emote/EmoteManager","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.uamwahtjxsovzt","role":"outfit manager","evidence":"outfits defaultOutfitId; Cannot delete the default outfit; Applied %s outfit","reversal":"cosmetics/OutfitManager","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.rhwcgqgjthjkep","role":"badge manager","evidence":"lunar badges.json; reloadBadges; BadgeManager; Loaded %d badges","reversal":"none in Reversal cosmetics","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.xydcqjzbovxjgc","role":"store-preview session manager","evidence":"Cosmetic Preview World; store.lunarclient.com/checkout/instant?package=","reversal":"cosmetics/CosmeticPreviewManager","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.unlyjennzomsux.uxibiwmefcuctj","role":"cosmetic compatibility registry","evidence":"cosmetics/compat.json; allow_all; dragon_wings; slots limit default_slots presets","reversal":"cosmetics/CosmeticCompatibility","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.haamebaziapbfq","role":"cosmetic matcher/ownership service","evidence":"maps UUID to profile; jtoidjfrtotruf(pculonbxhqvryb); ualxlqyeaowwql to wybdbbojwkneor","reversal":"cosmetics/CosmeticMatcher","confidence":"INFERRED"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.dxktbwzgbadhdt","role":"gadget projectile handler","evidence":"Error while ticking gadget projectile; trails","reversal":"none exact","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.atejjiwmmqsslz","role":"cosmetic service base","evidence":"implements nkduuhipfowbcr, jxiwshadsbitmp, Iterable<wlqmpowqqreyyo>","reversal":"none","confidence":"INFERRED"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.jfsfavtqueierb","role":"cosmetic service registrar","evidence":"AutoService; registers ~100 condition factories; MC_VERSION","reversal":"none (service bootstrap)","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.ifiqmacytguycl","role":"dev shader descriptor","evidence":"Unable to find dev shader '%s'!; Shader Editor; samplers uniforms","reversal":"cosmetics/gecko/GlResources","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.fzpabuphiduemu","role":"shader injection into lunar-shaders","evidence":"lunar-shaders; lunar/shader-inject/; LUNAR_HUD_SHADER_COMPAT; blit","reversal":"client/render/shader (not cosmetics)","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.sgoqurayaastem","role":"client settings enum","evidence":"advancedMode borderlessFullscreen transparentBackground packPreviews friendsMenu","reversal":"none (settings registry)","confidence":"LOCAL"},
{"obf":"fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.isabrxzubkzdsf","role":"cosmetic settings enum","evidence":"renderCosmeticParticles renderSprays renderClothCloaks showCloakOnElytra scaleHatWithSkinLayer","reversal":"none (config keys)","confidence":"LOCAL"},
{"obf":"zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj.rbjbkaihdxlgml","role":"gek.json definition base (Gson)","evidence":"xmzeobtyygzdfs(ResourceLocation,String); geckolib-cosmetic-definition.json; cosmetic_options","reversal":"cosmetics/gecko/BedrockGeometryFile","confidence":"LOCAL"},
{"obf":"zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj.gzpmovxzkcxrlh","role":"definition field holder","evidence":"show_during_emote special_cosmetic_type cosmetic_options attached_bone","reversal":"cosmetics/gecko/FormatVersion","confidence":"LOCAL"},
{"obf":"zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj.wvedduiyyhxyir","role":"definition field holder (extended)","evidence":"show_during_emote special_cosmetic_type cosmetic_options attached_bone","reversal":"cosmetics/gecko/FormatVersion","confidence":"LOCAL"},
{"obf":"zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj.oxzvcdwbjggbyk","role":"definition field holder","evidence":"show_during_emote special_cosmetic_type cosmetic_options","reversal":"cosmetics/gecko/FormatVersion","confidence":"LOCAL"},
{"obf":"zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj.vjcazrswsczqgr","role":"attached bone descriptor","evidence":"boneName; getBoneName","reversal":"cosmetics/gecko/AttachedBone","confidence":"LOCAL"},
{"obf":"zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj.jetbmbffqokedr","role":"Molang query name registry","evidence":"molang_query; long obfuscated query name list","reversal":"cosmetics/gecko/MolangFunctionRegistry","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.eesrocrnckwlcj","role":"debug render category enum","evidence":"CLOAKS BODYWEAR SPRAYS; FROM_COSMETIC_TYPE; renderCloaks categoryCloaks","reversal":"mod/misc/debug","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.zxnbdatjbqhvau","role":"cosmetics debug mod","evidence":"COSMETICS_DEBUG_MOD; Cosmetics Debug; statTotalCosmetics; statLoadedCosmetics","reversal":"mod/misc/debug/ShaderDebugMod","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.yihdodfljzgili","role":"cosmetic selection debug widget","evidence":"selectCosmeticPrev/Next; bridge$getCosmetics; loadingCosmetic","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.ckvfvzarbdywmd","role":"Molang-values debug controller","evidence":"molangDisplayMode molangValueFilter molangHighlightChanges forcedMolangState","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.mglpzdwuqrskmw","role":"Molang eval / reload debug actions","evidence":"molangEvalExpression; reloadAllCosmetics; Reloaded cosmetic JIT resources.","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.ieapbgzajrjczi","role":"debug highlight render layer","evidence":"lunar_cosmetic_debug_highlight; cosmetic_highlight_normal_z; CosmeticDepth","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.lltdruwjqahfvi","role":"bounding-box debug toggle","evidence":"COSMETICS_DEBUG_OVERLAYS; cosmeticsDebugBoundingBoxes","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.ppbbbbyjscnerb","role":"render-stats debug controller","evidence":"COSMETICS_DEBUG_RENDER_STATS; inner CLOAK SPRAY pathCloak pathSpray","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.qrgphonbvmvmbj","role":"playback debug controller","evidence":"COSMETICS_DEBUG_PLAYBACK","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.vupvrxtgpidhkn","role":"toggles debug controller","evidence":"COSMETICS_DEBUG_TOGGLES","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.wajmdvbxtajtwy","role":"Molang display mode enum","evidence":"molangDisplayUsed molangDisplayAll molangDisplayOff","reversal":"none","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.xmzwcjipovlsbt","role":"controllers debug view","evidence":"COSMETICS_DEBUG_CONTROLLERS; animatingBones","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.zvkvqcjpcsejuq","role":"skin-map bridge debug","evidence":"bridge$getSkinMap; bridge$getSkinType","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.qrueqhzsgdhgnc","role":"debug cosmetic path enum","evidence":"SPRAYS SPRAY CLOAKS CLOAK","reversal":"none","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.chhyhqmhewbmjz","role":"keyframe-event debug toggle","evidence":"COSMETICS_DEBUG_KEYFRAME_EVENTS","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.auifyuomnayymr","role":"Waïla debug companion","evidence":"COSMETICS_DEBUG_WAILA","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.antbutfmesplcz","role":"companion debug toggle","evidence":"COSMETICS_DEBUG_COMPANIONS","reversal":"none exact","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.yunjccnjbtnaoa.gndpksscojhwor","role":"cosmetic show-filter helpers","evidence":"showCosmetics showSprays; bridge$hasCosmetics; canShowCosmetic; CLOAK","reversal":"cosmetics/CosmeticRenderFilter","confidence":"LOCAL"},
{"obf":"nfqkzzifmvsonp.hqqfknkxowrwov (1185 class files)","role":"GeckoLib engine: geometry, bones, animation controllers, Molang bindings, render tasks","evidence":"anchor layers call wornklrrxfmabw and buqogevcmrccvx; condition modules registered from jfsfavtqueierb","reversal":"cosmetics/gecko (57 named classes)","confidence":"INFERRED"},
{"obf":"nfqkzzifmvsonp.criahtmvtyfpbk (315 class files)","role":"model/animation data types used by cosmetic layers","evidence":"referenced by layer descriptors (irfgnxnpdjslmk, qhztlvhersqjsg)","reversal":"cosmetics/gecko (AnimationFileLoader, BedrockGeometry)","confidence":"INFERRED"},
{"obf":"nfqkzzifmvsonp.vjmlmvvwvmyuts (161 class files)","role":"cosmetic render layers and debug UI","evidence":"pjucfkgpjectwg builds cloak shader textures; ohfpycadpwrbrt debug package","reversal":"cosmetics/emote + mod/misc/debug","confidence":"INFERRED"},
{"obf":"nfqkzzifmvsonp condition subpackages (~100 packages)","role":"equip-condition modules","evidence":"each registered as puvcbrhkvfoofp from jfsfavtqueierb; contract mbypwgkprkpvsp","reversal":"cosmetics/emote/*EquipCondition","confidence":"INFERRED"},
{"obf":"com.eliotlash.molang (104 class files)","role":"Molang language runtime","evidence":"Molang Parser Lexer Evaluator Token Operator; functions ast variables utils","reversal":"cosmetics/molang (49 classes)","confidence":"LOCAL"},
{"obf":"com.eliotlash.molang.functions (+classic, limit, rounding, strings, utility)","role":"Molang builtin function set","evidence":"Abs Acos Atan2 Clamp CosDegrees DiceRoll LerpRotate MinAngle StrEquals","reversal":"cosmetics/molang/MolangBuiltinFunctions","confidence":"LOCAL"}
]
```
