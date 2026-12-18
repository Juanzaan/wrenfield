# 20 - Lunar cosmetic renderer (1.8.9), reverse-engineered

[LOCAL] Read from the local Lunar install on this machine, 2026-12-18:

- `%TEMP%\lunar-re` - extraction of `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (19,499 classes).
- `%TEMP%\lunar-legacy-re` - extraction of `legacy-0.1.0-SNAPSHOT-all-nomappings.jar`, the 1.8.9 implementation layer. Lunar ships its own code as multi-version abstractions in `lunar.jar` and the concrete 1.8.9 bridge in this legacy jar; the bridge classes are MCP-named (`net.minecraft.client.model.ModelRenderer` etc.), so `joined.srg` was not needed to resolve them.
- `%USERPROFILE%\.lunarclient\jit\assets\lunar-jit\cosmetics\models\gek\...` - shipped `.gek/.geo/.anim` assets.
- Repo files `java/ojbs-helper/src/OjbsWorld.java`, `crates/ojbs-agent/src/render_scene.rs` for section 6.

No Lunar code is reproduced here - only class and method names, signatures, constants and behavior. [LOCAL] unless a claim is tagged [INFERRED].

## 1. Class map

Short name -> full dotted name at first use. Lunar obfuscates every package name, so classes are identified by string constants and referenced types, not by package.

| Role | Class | Evidence |
|---|---|---|
| Cosmetic manager, owns the render pass and the layer list | `jmkmslxjuxulpd` = `com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jmkmslxjuxulpd` | loads `lunar:cosmetics.json` / `dev_cosmetics.json`; `String ".gek.json"`; fields `List<doeygxlykfrdsb> zwambvqrqudrls`, `hwybfswfvqhwls muygxexqadhklx`; `bbmruxgqgezxwr(...)` |
| Render-cosmetic event | `izppzupjxzavvv` = `com.moonsworth.lunar.client.bxsnzbdupcdlde.ivkaurthiagujx.nruqsjeekeasag.ooipbkmmecdeef.trrnlwaovzlzhu.izppzupjxzavvv` | fields of type `drtxtfpvhofzco`, `hntxjibqojzetv`, `gajihljuhutnjb`, `povizmdrmipxwd`, `Consumer<bmiqhwecqunjjp>`; `pbdlpxxmliawem(bmiqhwecqunjjp)` |
| Matrix/pose abstraction (legacy + modern) | `povizmdrmipxwd` = `com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.povizmdrmipxwd` | `isLegacy()`, `isModern()`, `push/pop/translate/scale/xvwwixxaycqrau` (rotate) |
| Player-model bridge | `gajihljuhutnjb` = `...kqsgbmqrcnszsl.xumrekskailtal.gajihljuhutnjb` | `bridge$cloak()`, `bridge$leftSleeve()`, `bridge$rightSleeve()`, `bridge$leftPants()`, `bridge$rightPants()`, `bridge$jacket()`, `bridge$isSlim()`, `bridge$isMainModel()` |
| Base model bridge | `lmducewtogpvpi` = `...xumrekskailtal.lmducewtogpvpi` | `bridge$bipedHead/Headwear/Body/RightArm/LeftArm/RightLeg/LeftLeg()`, `bridge$setSneak(boolean)` |
| ModelRenderer bridge | `yoppwxfbekiprb` = `...xumrekskailtal.yoppwxfbekiprb` | `bridge$get/setRotateAngle[XYZ]`, `bridge$get/setRotatePoint[XYZ]`, `bridge$isVisible/setVisible`, `bridge$render(float, ResourceLocation)`, `bridge$postRender(float)`, default `aepgzhdkuyjxql(Matrix4f)` |
| RenderPlayer abstraction | `zlzdzufvmzjacl` = `...tlvrtqfpxbycdb.aqcpomurybsblm.zlzdzufvmzjacl` | `bridge$addLayer(...)`, `getLayers()`, `bridge$getLayerCape()`, `bridge$setRenderOutlines(boolean)`; constant `100.0f` |
| Cosmetic definition (`.gek.json` base) | `rbjbkaihdxlgml` = `com.moonsworth.lunar.client.zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj.rbjbkaihdxlgml` | Gson factory `xmzeobtyygzdfs(ResourceLocation, String)`; `FAIL_ON_UNKNOWN_PROPERTIES=false`, `ACCEPT_CASE_INSENSITIVE_ENUMS=true` (`vlhzqbthbdptej()`) |
| Definition with bone/state machine | `gzpmovxzkcxrlh` = `...xnzbnlvyidwczj.gzpmovxzkcxrlh` | `@ffryshxmlacdul("attached_bone")`, `("state_machine")`, `("render_first_person")`, `("offset_with_chestplate")`; `tqrndwncdiczce()` returns attached bone |
| Extended definition (triggers/effects/arm pose) | `wvedduiyyhxyir` = `...xnzbnlvyidwczj.wvedduiyyhxyir` | `"triggers"`, `"effects"`, `"trigger_transition_ticks"`, `"arm_pose"`, `"item_render_type"` |
| Attached-bone enum | `vjcazrswsczqgr` = `...xnzbnlvyidwczj.xfhahudpasfsus.vjcazrswsczqgr` | `NONE("", HEAD)`, `HEAD("head")`, `SHOULDER("low_body", BODY)`, `LEFT_ARM("left_arm")`, `RIGHT_ARM("right_arm")`, `LEFT_LEG("left_leg")`, `RIGHT_LEG("right_leg")`, each with a `Function<gajihljuhutnjb, yoppwxfbekiprb>` |
| Molang context / function registry | `bfaobiyqryfuli` = `...ubzvoqyswzngpg.gjjnhxadaenfeh.bfaobiyqryfuli` | `ygcdedsbwyrcus()` registers 72 distinct `query.*` names; `poeiyadfcmymbl(String, ToDoubleFunction)` registers functions |
| Molang `c.*` context values | `tycaprtouiyshw` = `...gjjnhxadaenfeh.tycaprtouiyshw` | `bootstrap()` registers 80 distinct `c.*` names (`c.pi`, `c.tmul`, `c.ftmul`, ...) |
| Molang parser/AST | `qgrdmaeqhdtqun` = `...gjjnhxadaenfeh.qgrdmaeqhdtqun` | regexes for numeric/identifier tokens; `return`/`loop`/`break`/`continue`; `??` coalesce |
| Animation controller (GeckoLib port) | `xgrtzahdmqxsjl` = `...jlwjtrrmspauos.dtudxuzctlwvdn.xgrtzahdmqxsjl` | `fnsvqadbndeuns(...)`, `ceazgscdwrxhwl(String, ohxdstadfjthpo)`, `lqyzxmjbgijzxi()`, keyframe queue; string `"GeckoLib Animations"` |
| Animation timeline | `prhhlnlmfaagqm` = `...dtudxuzctlwvdn.vgrwgqcenvnbht.prhhlnlmfaagqm` | `keyframeStack(...)`, `keyframes(...)`, index clamp, sentinel `-2` |
| Per-frame animation state | `edaiwhjrbhogkc` = `...vgrwgqcenvnbht.edaiwhjrbhogkc` | record of definition, expression context, controller, animatable; `swyikywbllsgpd()` partial ticks |
| State machine interface + types | `aivoomjxwzijha` = `...owghpajxrqcnbg.zyqsmtkmczkiij.aivoomjxwzijha` | annotation lists `simple_movement`, `single`, `attacking`, `occasional_blended`, `layered`, `molang`; `int bqzraqpjhzqfnd = 10` |
| Molang state machine | `bbwploolahqjlx` = `...zyqsmtkmczkiij.bbwploolahqjlx` | `zratpeugezfpod(...)`: first state whose `plays_when` == 1.0 wins, else `STOP`; `transition_tick_length` default 10 |
| GeckoLib cosmetic layer | `aqxbpdlpqagmrz` = `com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.umanghcbdcrnco.kietwdojtkfyeo.aqxbpdlpqagmrz` | implements `doeygxlykfrdsb`; `kynzncigutgbew(...)`, `rvailontanacna(...)`, `rzxmiymtmvcacz(...)`; inner `bsoddohrbcanah` |
| Second model layer (first person / worn) | `pkpvmtlcquxhvn` = `...kietwdojtkfyeo.pkpvmtlcquxhvn` | `kynzncigutgbew(...)`, `wipkycpdliqyxr(...)` |
| Cloth cloak layer | `hwybfswfvqhwls` = `com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.hwybfswfvqhwls` | implements `doeygxlykfrdsb`; `ydiaerigoioaux = 22`; six `lybylcqzfifcik` UV rects; `xlibpkvybvcueg(...)` |
| Cloak cloth state | `gfsnlszyfoigqk` = `...ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.gfsnlszyfoigqk` | constructor `(qvbrogzvhphwpz, int w, int h)`; list `tbngwhkrkdaavb` nodes; `svnquxzylifjka(...)` render; `znjrksejcrarcz(...)` variable pass |
| Cosmetic descriptor (JIT paths) | `dwhctlwxlxhyor` = `com.moonsworth.lunar.client.zbyormkebtwscz.dwhctlwxlxhyor` | `cosmetics/models/%s/%s/%s`; `.webp` and `.obj` locations from `lunar-jit`; `bodyPart`, `showWithArmor`, `compat`, `scaleWithHelmet`, `skinLayerFit` |
| Body-part enum | `qxritajggojblc` = `com.moonsworth.lunar.client.zbyormkebtwscz.qxritajggojblc` | `HEAD, BODY, RIGHT_ARM, LEFT_ARM, RIGHT_LEG, LEFT_LEG`, each with an armor slot |
| Cosmetic type enum | `pculonbxhqvryb` = `...ygkraympifupqu.pculonbxhqvryb` | `CLOAK`, `WINGS("wings", ..., rdiyotmqvscfkd.WINGS, yvaaraequvksns.WING)`, `HAT`, `PET`, `SUITS`, ... (28 values) |
| Render-type factory | `aerykxgimdbxzo` = `...tlvrtqfpxbycdb.nybxyniccmstbj.mquwciiagbmeat.aerykxgimdbxzo` | `lunar_cloth_cloak`, `lunar_cloth_cloak_outline`, `lunar_cloak`, `lunar_gui_textured_premultiplied` |
| Image loader (webp) | `xltvaafwwcpnwa` = `com.moonsworth.lunar.client.util.xltvaafwwcpnwa` | `com.luciad.imageio.webp.WebPImageReaderSpi`, `"webp"`, `tifqwbhhustrav(ResourceLocation)` |
| JIT resource + cache | `hxbllxukwllzcn` = `...vpmousltlyczzw.qjragxqpzvubvz.hxbllxukwllzcn` | `lunar-jit` location, `.mcmeta` companion, retry/cooldown, `COOLDOWN_THEN_PERMANENT` |
| JIT domain helpers | `gkiykfrvtshqdy` = `...vpmousltlyczzw.wfgaltxrjzbwst.gkiykfrvtshqdy` | `ivexxafddhfeuw = "lunar-jit"`; `dev_cosmetics/` override predicate |
| Render handle | `bmiqhwecqunjjp` = `com.moonsworth.lunar.client.piqhypuuolvwsw.bmiqhwecqunjjp` | `render(povizmdrmipxwd, boolean, int)`, `translucent()`, `highlightEntry()` |
| RenderPlayer mixin (legacy) | `utuzcwluenceya` = `com.moonsworth.lunar.dqzijtbjmcqnnv.vxwmnjvpojdyrf.utdoyijeinvghf.wskutwotsaqtsc.reimsblmtiwyxu.gitzeqrweevipy.smxrvvpgirkvii.utuzcwluenceya` | `@Mixin(RenderPlayer_v1_7)`, `@Shadow ModelBiped modelBipedMain`, injects `renderEquippedItems(...)V` at `RETURN` |
| Lunar Render implementation | `mtcncmbjymizzn` = same package, `...smxrvvpgirkvii.mtcncmbjymizzn` | `bridge$addLayer(...)` constructs `ontnpmthuferzy`; `bridge$getLayerCape()` scans `LayerRenderer` list |
| LayerRenderer wrapper | `ontnpmthuferzy` = `com.moonsworth.lunar.legacy.wrapper.ontnpmthuferzy` | implements `net.minecraft.client.renderer.entity.layers.LayerRenderer`; `doRenderLayer(...)`, `knthbfvsorvblo(...)` casts `RenderPlayer_v1_8.getMainModel()` to `gajihljuhutnjb` |
| ModelBiped mixin | `dehenjsovtedty` = `...ufnvkvqzwkiuar.dehenjsovtedty` | extends `net.minecraft.client.model.ModelBiped`; implements all `bridge$biped*` |
| ModelBase mixin (cloak) | `exhwysbfxqlmvm` = `...ufnvkvqzwkiuar.exhwysbfxqlmvm` | extends `net.minecraft.client.model.ModelBase`; same bridge methods |
| ModelPlayer mixin | `jjsdwunsceqcks` = `...ufnvkvqzwkiuar.jjsdwunsceqcks` | field `bipedCloak$v1_7:ModelRenderer`; `bridge$cloak()`; `bridge$isSlim()` reads `ModelPlayer.smallArms` |
| ModelRenderer mixin | `hoamrnqdgqrwed` = `...ufnvkvqzwkiuar.hoamrnqdgqrwed` | `bridge$postRender(float)` uses `GlStateManager.translate/rotate`; `lunar$rotatef(...)` |

## 2. The 1.8.9 render call chain

### 2.1 Hook

[LOCAL] `utuzcwluenceya.lunar$renderHat(AbstractClientPlayer, float, CallbackInfo)` is injected at `@At("RETURN")` into `RenderPlayer.renderEquippedItems(Lnet/minecraft/client/entity/AbstractClientPlayer;F)V` (`@Inject(method = "renderEquippedItems(Lnet/minecraft/client/entity/AbstractClientPlayer;F)V")` in the constant pool). The mixin shadows `ModelBiped modelBipedMain` and a `List<doeygxlykfrdsb<drtxtfpvhofzco, hntxjibqojzetv>> layers` field.

[LOCAL] Inside `lunar$renderHat`:

1. `headYaw = prevRotationYawHead + (rotationYawHead - prevRotationYawHead) * partialTicks`; `headPitch` the same from `prevRotationPitch`/`rotationPitch`.
2. `scale = 0.0625f` (1/16).
3. For each layer: `if (layer.chozdawalpyyvo(player)) { GL11.glPushMatrix(); save(states); reset(states); layer.kynzncigutgbew(matrixStack, player, modelBipedMain, 0F, 0F, partialTicks, age, headYaw, headPitch, 0.0625F); GL11.glPopMatrix(); restore(states); }`.

[INFERRED] In vanilla 1.8.9 `RenderLivingEntity.doRender` calls `renderEquippedItems` after the vanilla `layerRenderers` loop, so this hook draws cosmetics after cape, armor and held items. The mixin target is [LOCAL]; the ordering consequence is [INFERRED] from vanilla structure.

### 2.2 Layer registration and order

- [LOCAL] `jmkmslxjuxulpd.init()` creates one `hwybfswfvqhwls` (cloth cloak). On `EntityRenderDispatcher.bridge$onPlayerRenderersReloaded`, for every `RenderPlayer` (`zlzdzufvmzjacl`) it clears `zwambvqrqudrls`, adds the cloak layer first, then registers `lugxrwnadjikal` whose factory appends each GeckoLib layer to the same list (`this.zwambvqrqudrls::add`). Older Lunar builds call `renderer.bridge$addLayer(layer)` directly.
- [LOCAL] Order is therefore: cloth cloak, then GeckoLib layers in registration order, then whichever layer was added last. Vanilla layers are in the separate vanilla list and are not reordered.
- [LOCAL] `mtcncmbjymizzn.bridge$addLayer(layer)` wraps a Lunar `doeygxlykfrdsb` in `ontnpmthuferzy` and calls `addLayer` on the `RenderPlayer_v1_8`; `bridge$getLayerCape()` scans the vanilla `LayerRenderer` list for a layer implementing `kbmuplnwmlnyby` (the cape bridge).

### 2.3 Bone discovery

- [LOCAL] `dehenjsovtedty` is a `ModelBiped` mixin implementing `lmducewtogpvpi`; each `bridge$bipedHead()` (etc.) returns the corresponding vanilla `ModelRenderer` field cast to `yoppwxfbekiprb`. `hoamrnqdgqrwed` is the `ModelRenderer` mixin that makes every `ModelRenderer` satisfy that interface.
- [LOCAL] `jjsdwunsceqcks` is the `ModelPlayer` mixin; it adds the `bipedCloak$v1_7` field and `bridge$cloak()`, plus sleeve/pants/jacket accessors and `bridge$isSlim()` (reads `ModelPlayer.smallArms`).
- [LOCAL] Attached bone to body part (`vjcazrswsczqgr`): `NONE`/`HEAD -> bipedHead`, `SHOULDER -> bipedBody`, `LEFT_ARM/RIGHT_ARM -> bipedLeftArm/RightArm`, `LEFT_LEG/RIGHT_LEG -> bipedLeftLeg/RightLeg`.

### 2.4 Transform math and constants

[LOCAL] `yoppwxfbekiprb.aepgzhdkuyjxql(Matrix4f)` (default method) builds, in this order:

1. `translate(rotationPointX * 0.0625, rotationPointY * 0.0625, rotationPointZ * 0.0625)`
2. `rotate(rotateAngleZ, 0, 0, 1)`
3. `rotate(rotateAngleY, 0, 1, 0)`
4. `rotate(rotateAngleX, 1, 0, 0)`

JOML angles are radians, matching vanilla `ModelRenderer.rotateAngle*`. [LOCAL] The fixed-function twin `hoamrnqdgqrwed.bridge$postRender(float)` does the same as `glTranslatef(rotationPoint * scale)` then `glRotatef(rotateAngle * 57.295776f, ...)` in Z, Y, X order; `57.295776f` is 180/pi.

[LOCAL] GeckoLib layer `aqxbpdlpqagmrz.rzxmiymtmvcacz(...)` composes per body part:

| Part (`bsoddohrbcanah`) | y offset | x scale mod |
|---|---:|---:|
| `HEAD` | 0.0 | 0 |
| `BODY` | 0.6 | 0 |
| `LEGS` | -0.2 | 0 |
| `ARMS` | 0.4 | 0.998 |
| `ARMS_SLIM` | 0.4 | 0.499 |

The y scale is fixed `1.035f`; one x scale can be negated (`* -1.0f`) for mirrored parts. Every emitted vertex divides by 16 (`0.0625f`) at the last step (`cjhbrodiabcypg.nmsihkkdpimann(...)`). [LOCAL] `jmkmslxjuxulpd.uxxpvvpmakxxhd(...)` adds `translate(0, 0.2, 0)` when crouching on legacy versions, then applies the attached bone's matrix (`getBodyPartSupplier().apply(model).aepgzhdkuyjxql(matrix)`), then `ckfpmtwsoxwzjb.hiktshnsgwojlq(matrix, definition, player, cosmetic, partialTicks)`.

### 2.5 Hiding vanilla parts

- [LOCAL] `rbjbkaihdxlgml` exposes six hide flags (`hide_head`, `hide_body`, `hide_right_arm`, `hide_left_arm`, `hide_right_leg`, `hide_left_leg`).
- [LOCAL] `aiyrpaiqbkteti.cybyfaalvjpvnt(definition, Set<eizeiwqqgntflx> out, boolean slim)` maps those flags to `HEAD`, `TORSO`, `LEFT_ARM`/`RIGHT_ARM`, `LEFT_LEG`/`RIGHT_LEG`, swapping left/right for the slim model. `jmkmslxjuxulpd.ccobktjaumkcib(...)` merges the set with `ikfbwltpmehfgn.sebvexowqmuchf(player).himvsvpjxvklgx` and calls `hltwtutvxkhjxp.lvyzxesekywuec(player, set)`.
- [LOCAL] The GeckoLib layer also skips a model part when the underlying `ModelRenderer.bridge$isVisible()` is false (`aqxbpdlpqagmrz.rzxmiymtmvcacz` / `sdsqmusvfxoxmh`).

## 3. GeckoLib integration

### 3.1 Definition load

[LOCAL] `rbjbkaihdxlgml.xmzeobtyygzdfs(ResourceLocation id, String json)` builds the definition with a Gson configured by `vlhzqbthbdptej()`: `FAIL_ON_UNKNOWN_PROPERTIES=false`, `ACCEPT_CASE_INSENSITIVE_ENUMS=true`, `AUTO_DETECT_*` on, custom adapters for `cvvikbfyzkneip`, `ohxdstadfjthpo`, `bxzcqrjgzaafil`, `fbqfyrubjhjgee`. `jmkmslxjuxulpd` reads `.gek.json` from `lunar-jit` and also `dev_cosmetics`.

Fields read (constructor annotations in `gzpmovxzkcxrlh` and `wvedduiyyhxyir`): `model`, `texture`, `animation`, `type`, `show_during_emote`, `animated_texture`, `is_translucent`, `hide_with`, `compat`, `special_cosmetic_type`, `transformations`, `cosmetic_options`, `state_machine`, `attached_bone`, `render_first_person`, `offset_with_chestplate`, plus the extended `triggers`, `effects`, `trigger_transition_ticks`, `arm_pose`, `item_transformation`, `item_render_type`, `item_render_material`.

### 3.2 `.geo` / `.anim` / `.gek`

- [LOCAL] `.gek.json` names `model` (`*.geo.json`), `animation` (`*.anim.json`) and `texture` as `cvvikbfyzkneip` resource references; `rbjbkaihdxlgml.ueptmkbjbuudpv()` resolves model, animation and optional item model through `suvrgtvygwxxvu(...)` and collects their Molang used-variables.
- [LOCAL] `.geo.json` is Bedrock 1.12 geometry (bones with pivot/rotation/cubes, texture width/height) loaded through the same `cvvikbfyzkneip` resource references into the model cache; the baked parts are `cjhbrodiabcypg` objects in `szqtukmelnhzeu...ipyxcsiyocgghw`. `.anim.json` is Bedrock animation data consumed by `xgrtzahdmqxsjl`; `prhhlnlmfaagqm` holds the per-bone/channel keyframe stacks and clamps indices into `[0, len-1]`, returning null for the `-2` sentinel.
- [LOCAL] `xgrtzahdmqxsjl` is a GeckoLib `AnimationController` port: `ceazgscdwrxhwl(name, molang)` registers keyframe expressions, `fnsvqadbndeuns(animatable, context, renderContext, state, ...)` advances the controller each frame, `lqyzxmjbgijzxi()` returns the current Molang expression. It logs when a sound/particle instruction keyframe has no handler (`"AnimationController %s for %s loaded animation %s with sound instruction keyframe markers, but no sound instruction handler has been set!"`).

### 3.3 State machine

- [LOCAL] `aivoomjxwzijha.thpdtwxxzuhfdn(context, controller)` is the contract. Dispatch by `"name"` via `@riuqeuxvhxmnej` mapping to `simple_movement`, `single`, `attacking`, `occasional_blended`, `layered`, `molang`; default transition is `int bqzraqpjhzqfnd = 10` ticks.
- [LOCAL] `bbwploolahqjlx.zratpeugezfpod(...)`: for each controller and each state, evaluate `plays_when` through the model's Molang expression context; the first state whose value equals `1.0` wins; otherwise return `STOP`. The chosen state sets the animation, transition length (`transition_tick_length`, default 10) and easing.

### 3.4 Molang context

- [LOCAL] `bfaobiyqryfuli.ygcdedsbwyrcus()` registers 72 distinct `query.*` names: `query.anim_time`, `query.life_time`, `query.body_y_rotation`, `query.head_x_rotation`, `query.head_y_rotation`, `query.left_arm_x_rotation` (and y/z, right arm/leg), `query.is_crouching`, `query.is_sprinting`, `query.is_slim_model`, `query.absolute_speed`, `query.ground_speed`, `query.local_x/y/z_velocity`, `query.world_x/y/z_pos`, `query.partial_ticks`, `query.tick`, camera and light queries.
- [LOCAL] `tycaprtouiyshw.bootstrap()` registers 80 distinct `c.*` context values: raw and smoothed velocities/ground speed, `c.is_crouching_smoothed`, `c.is_moving*`, `c.is_running_smoothed`, `c.is_flying_smoothed`, `c.is_swimming_smoothed`, head-rotation deltas, `c.tick_step0..10`, `c.toggle1..4`, `c.timer1/2`, `c.pi`, `c.tmul`, `c.ftmul`.
- [LOCAL] `lunar.*` functions (61 distinct, 30 of them easing): `lunar.sigmoid`, `lunar.smoothmin`, `lunar.smoothclamp`, `lunar.highfalloff`, `lunar.movewave[_sin/_cos]`, `lunar.sin/cos`, `lunar.easein*/easeout*`, `lunar.adapt_ampl`, `lunar.adapt_freq`, `lunar.speed_adapt_sin`, `lunar.swim_x_stabilize`, `lunar.get_light_level`, `lunar.is_jumping`, `lunar.random_integer`.
- [LOCAL] Namespaces are resolved by prefix in `brjcrllbhvvcgj`: `q.` query, `v.` variable, `c.` context, `t.` temp. [INFERRED] Unknown identifiers fail to 0 on render paths (the evaluator returns 0 for an unresolved variable rather than throwing).

### 3.5 How poses reach GL

[LOCAL] `aqxbpdlpqagmrz.rzxmiymtmvcacz(...)` loops the baked model parts (`rvivwuouwocqds`). For each visible part:

1. `cjhbrodiabcypg.rscnoajzlvrtam(modelPart)` copies the live vanilla `ModelRenderer` rotation point and angles into the baked part.
2. `matrixStack.push()`.
3. `cjhbrodiabcypg.fwztbmitbqkmmg(matrixStack, partialTicks, xScale, yOffset, zScale, 1.035f, extraScale, texture)` emits the part's quads with the packed ARGB vertex colour and `0.0625f`.
4. `matrixStack.pop()`.

[LOCAL] `xyrvwiaucxzalf` is an optional "Legacy GeckoLib compute" path: it compiles a compute shader (`"Failed to compile legacy GeckoLib compute shader: %s"`) and bakes bone matrices on the GPU (`uhcctlkzmpqbxd(...)`); the CPU path above is the fallback.

## 4. Texture pipeline

- [LOCAL] All cosmetic assets live in the `lunar-jit` resource domain (`gkiykfrvtshqdy.ivexxafddhfeuw = "lunar-jit"`). Dev cosmetics load from `lunar:dev_cosmetics/...` and are not allowed to override JIT assets (`"Dev cosmetics aren't allowed to override JIT assets! %s"` in `jmkmslxjuxulpd`).
- [LOCAL] `hxbllxukwllzcn` is the JIT resource handle: memoized `ResourceLocation`, async load future, error state with retry/cooldown (`COOLDOWN_THEN_PERMANENT`), and `kabnvzxzqqdrwb()` returns `[this, this.mcmeta]` when a `.mcmeta` companion exists. Missing files are distinguished from broken files (`geqctiowrkyber.MISSING_FILE` / `BROKEN_FILE` / `ABSENT_AT_STARTUP`).
- [LOCAL] `xltvaafwwcpnwa.kwhwyddisvleud(InputStream, File)` decodes images; WebP goes through `com.luciad.imageio.webp.WebPImageReaderSpi.createReaderInstance(...)` with format name `"webp"`. `tifqwbhhustrav(ResourceLocation)` loads by location; `bnkcdmijqdeocp(BufferedImage, ...)` extracts a sub-image; `jzlrdqlnumbfes(BufferedImage)` converts.
- [LOCAL] There is no cosmetic atlas: `aerykxgimdbxzo` builds one RenderType per `ResourceLocation` (`gsuqputarsztvh(ResourceLocation)`, `zoixycorgaeqzr(ResourceLocation)`). The player skin is bound separately through `gajihljuhutnjb`/`hntxjibqojzetv.bridge$getLocationSkin()`.
- [LOCAL] RenderType settings: `lunar_cloth_cloak` uses the OVERLAY texture state, `SMOOTH` filtering, 256 buffer size; `lunar_cloth_cloak_outline` adds `LIGHTMAP`; `lunar_cloak` enables the extra flag in `onoilxwenowdon(true)`; `lunar_gui_textured_premultiplied` for preview UI.
- [LOCAL] Alpha comes from the WebP alpha channel plus the packed ARGB vertex colour; `is_translucent` in the definition selects the translucent draw path. Animated textures are driven by the `.mcmeta` companion (`animated_texture` definition flag).
- [LOCAL] Cloak shader textures are generated at runtime by `pjucfkgpjectwg`: `cosmetics/cloaks/{name}/{name}.webp` in `lunar-jit`, with `.fsh`/`.vsh` sources, exported as a zip for dev use (`shader_textures_EXPORT.json`).

## 5. Cloak and wings specifics

### 5.1 Cloth cloak

| Property | Value | Citation |
|---|---|---|
| Mesh | 5 x 8 cloth node grid | `hwybfswfvqhwls` loops `[5][8]`; `gfsnlszyfoigqk` node list `tbngwhkrkdaavb` |
| UV atlas | 22 x 17 cells (`1/22 = 0.045454547`, `1/17 = 0.05882353`) | `hwybfswfvqhwls.ydiaerigoioaux = 22`; `lybylcqzfifcik` rects |
| Base texture size | 176 x 136 (`8 px` per cell) | [INFERRED] from `shader_textures.json` renderWidth/Height in the local harvest and the 22x17 UV grid |
| Anchor | `translate(0.08, 0.635, 0.14)` | `hwybfswfvqhwls.xlibpkvybvcueg` |
| Tilt | `rotateX(2.76 deg)` | same |
| Crouch | `rotateX(30 deg)` + `translate(0, 0.19, 0.21)` (or `(0, 0.02, 0.31)` on one version) | same |
| Scale | `1.5` on all axes | same |
| Legacy pre-transform | `rotate(0, 180, 0)`, `rotate(0, 0, 180)`, `translate(0, 0, -0.15)`; then inside the draw: `cloak().bridge$postRender(0.0625F)`, `rotate(0, 180, 180)`, `translate(0, -0.03, -0.15)` | `hwybfswfvqhwls.rvailontanacna`, `hwybfswfvqhwls.xlibpkvybvcueg` |
| Physics input | `(pos - lastTick) * 20`, rotated by body yaw, scaled `0.06` into the cloth state; crouch flag | `hwybfswfvqhwls.xlibpkvybvcueg` |
| Chest item | extra `translate(0, 0, 0.08)` | same |
| Shader/animation | cloth nodes are simulated per tick in `gfsnlszyfoigqk`; `svnquxzylifjka` writes the vertex normals | `gfsnlszyfoigqk` |

Cloak textures come from `lunar-jit:cosmetics/cloaks/{name}/{name}.webp` (`dwhctlwxlxhyor`, `pjucfkgpjectwg`). The cloak ModelRenderer is `ModelPlayer.bipedCloak$v1_7` (`jjsdwunsceqcks.bridge$cloak()`).

### 5.2 Wings

[LOCAL] `jwvhdmskbvfjaa` (`LegacyDragonWingsDefinitionJitResource`) loads `lunar-jit:cosmetics/models/gek/wings/legacy_dragon_wings/legacy_dragon_wings.gek.json` and injects the runtime texture (`texture` property overwritten with the item's texture).

`legacy_dragon_wings.gek.json` [LOCAL, read from the JIT asset]:

- `type: "pet"`, `attached_bone: "SHOULDER"`, `state_machine: {"name":"single","anim":"animation.dragon_wings.flap","transition_tick_length":0}`, `transformations: [translate y=0.01]`, texture dynamic.

`legacy_dragon_wings.geo.json` [LOCAL]:

- `identifier: geometry.lunar.dragon_wings_legacy`, `texture_width 188`, `texture_height 128`, visible bounds 4 x 4, offset `[0, 1.5, 0]`.
- Bones: `wings` (root, pivot 0,24,0), `right_wing` (pivot y=56, z=22.31), `right_wing_tip` (pivot y=84), `left_wing`, `left_wing_tip` (mirrored x); 2 cubes per wing bone.

`legacy_dragon_wings.anim.json` [LOCAL]:

- One animation `animation.dragon_wings.flap`, `animation_length 2`, `loop true`, rotation channels only.
- Flap is `query.anim_time * 180` through `math.sin`/`math.cos`, amplitudes 0.125/0.2/0.8, tip phase `+114.59155902616465` (2 rad), all multiplied by `57.29577951308232` (rad to deg); the left side mirrors the right with negated signs.

Second data point, `dragon_wings.geo.json` [LOCAL]: texture 41 x 41, 8 bones, root `dragonwings -> armorBody -> armorBodyt -> black_dragon_wings`, `wing_left`/`wing_right` 4 cubes each, `wing_2`/`wing_3` 24 cubes each. Wings render through the same GeckoLib layer `aqxbpdlpqagmrz` with `attached_bone` deciding the anchor; `pculonbxhqvryb.WINGS` uses display `yvaaraequvksns.WING` and the compat alias `dragon_wings` (`uxibiwmefcuctj.mrmvyparodnvrl` substitutes `"dragon_wings"` for the WINGS type).

## 6. What we should copy behaviorally

Mapped to `java/ojbs-helper/src/OjbsWorld.java` (OjbsWorld.java) and `crates/ojbs-agent/src/render_scene.rs` (render_scene.rs).

| # | Lunar behavior | Evidence | Where in ours |
|---|---|---|---|
| 1 | Anchor the model to the live bone matrix, not a height constant | `vjcazrswsczqgr.getBodyPartSupplier` + `yoppwxfbekiprb.aepgzhdkuyjxql` | `anchor_y()` render_scene.rs:288-295 |
| 2 | Compose with the vanilla pose after the model has rendered | `utuzcwluenceya.lunar$renderHat` at `renderEquippedItems` RETURN | draw pass is decoupled from the model: OjbsWorld.java:725-778 |
| 3 | Keep 1/16 model units through all bone composition, divide only at emit | `hoamrnqdgqrwed.bridge$postRender`, `cjhbrodiabcypg.nmsihkkdpimann` | gecko pose already divides at the end (doc 10); keep it |
| 4 | Per-part y offset and x scale: HEAD 0, BODY 0.6, LEGS -0.2, ARMS 0.4/slim 0.4, x 0.998/0.499, y 1.035 | `aqxbpdlpqagmrz$bsoddohrbcanah`, `rzxmiymtmvcacz` | `anchor_y()` |
| 5 | Crouch compensation: translate y 0.2, cloak rotate X 30 deg | `jmkmslxjuxulpd.uxxpvvpmakxxhd`, `hwybfswfvqhwls.xlibpkvybvcueg` | none; drawQuad uses only yaw (OjbsWorld.java:833-857) |
| 6 | Slim-model variant changes arm scale | `jjsdwunsceqcks.bridge$isSlim`, `aqxbpdlpqagmrz` ARMS_SLIM | none (no slim branch) |
| 7 | Respect part visibility and hide vanilla parts by mask | `yoppwxfbekiprb.bridge$isVisible`, `aiyrpaiqbkteti.cybyfaalvjpvnt` | none |
| 8 | Pass interpolated head yaw/pitch and partial ticks into the layer | `utuzcwluenceya.lunar$renderHat` | partial ticks only |
| 9 | Give Molang the full movement context (`query.*` 72, `c.*` 80) | `bfaobiyqryfuli.ygcdedsbwyrcus`, `tycaprtouiyshw.bootstrap` | `pose_model()` sets only life_time/is_in_gui: render_scene.rs:304-307 |
| 10 | Cloth velocity from positional delta (`*20`) rotated by body yaw (`*0.06`) | `hwybfswfvqhwls.xlibpkvybvcueg` | no cloth simulation |

### Top 3 things we do wrong now

1. **Fixed anchor heights instead of bone-space transforms.** `anchor_y()` maps `HEAD -> 1.62`, `SHOULDER/CHEST/BODY -> 1.25`, `LEGS -> 0.75`, default `1.0` (render_scene.rs:288-295). Lunar asks the actual `ModelRenderer` for its current rotation point and angles and multiplies the model through `T(pivot/16) · Rz · Ry · Rx` (`yoppwxfbekiprb.aepgzhdkuyjxql`). Consequence: our hats/wings do not follow head look, arm swing, sneak pose or leg movement, and sit at the wrong height for non-standard poses.
2. **The model is rendered as one rigid body rotated by yaw only.** `drawModel()` does `translate(px, py + anchor, pz)` then `rotate(-yaw, Y)` and draws the whole posed mesh (OjbsWorld.java:812-815). Lunar splits the model into body parts, applies each part's own `ModelRenderer` transform, and emits per part (`aqxbpdlpqagmrz.rzxmiymtmvcacz`). Consequence: our wings cannot flap around the shoulder pivot, and a hat cannot tilt with the head.
3. **Thin context and no pose coupling.** `pose_model()` creates a `MolangContext` with only `life_time` and `is_in_gui` (render_scene.rs:304-307); Lunar feeds 72 `query.*` and 80 `c.*` values (head/arm/leg rotations, smoothed velocities, crouch, flying, swimming, tick steps) and animates against the player state. Consequence: animation predicates such as crouch, flight, movement and wing physics evaluate to 0 in our client, so the cosmetic always plays its default pose.

## 7. Evidence index and limits

Citation convention: `shortClass.method` where the short class is expanded in section 1. Every claim above is either [LOCAL] (read from bytecode/decompiled source/asset on this machine) or [INFERRED] (deduced).

Primary artifacts:

- `lunar.jar` -> `%TEMP%\lunar-re`; class files read with `javap -p -c -constants` and Vineflower (`%TEMP%\lunar-src`, `%TEMP%\lunar-src-gecko`).
- `legacy-0.1.0-SNAPSHOT-all-nomappings.jar` -> `%TEMP%\lunar-legacy-re`; contains the 1.8.9 Mixin bridge in MCP namespace.
- `%USERPROFILE%\.lunarclient\jit\assets\lunar-jit\cosmetics\models\gek\...` for `.gek/.geo/.anim` facts.
- Repo: `research/mcp/1.8.9/joined.srg` (not needed for the legacy bridge, which is already MCP-named), `java/ojbs-helper/src/OjbsWorld.java`, `crates/ojbs-agent/src/render_scene.rs`.

Limits:

- `lunar.jar` does not contain vanilla Minecraft classes; the vanilla side of each hook is read from the legacy bridge's MCP-named references, not from a full game jar.
- Exact wiring from the hide mask to the final skip of a vanilla body part is [INFERRED]: the mask is built in [LOCAL] `aiyrpaiqbkteti.cybyfaalvjpvnt` and handed to [LOCAL] `hltwtutvxkhjxp.lvyzxesekywuec`, whose body was not decompiled.
- Cloak texture dimensions are [INFERRED] from the 22x17 UV grid and the 176x136 render sizes recorded in the local harvest; the UV constants themselves are [LOCAL].
- All Lunar assets are local-only per `ASSETS-LOCAL-ONLY.md`; this doc contains no Lunar code or asset bytes.
