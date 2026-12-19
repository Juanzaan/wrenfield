# Render engine - Lunar corpus map

Area: render-engine. Corpus: `%TEMP%\lunar-re` (19,499 class files, lunar.jar 2.23.41) and the full
decompile `%TEMP%\lunar-full-src` (12,226 flat root files + 3,526 package-tree files; every class has a
`package` declaration even when the file is dumped flat). Readable twin: Reversal 2.22.35 at
`%TEMP%\swarm\web\Lunar-Client-Reversal` (`src\main\java` + `src\reference\java`).

How the set was found:

1. Constant-pool and source needles: `GL11/13/14/15/20/30`, `Framebuffer`, `Shader`, `Tessellator`,
   `BufferBuilder`, `VertexFormat`, `Matrix4f`, `MatrixStack`, `Frustum`, `FontRenderer`, `RenderType`,
   `RenderPipeline`, `GlStateManager`, `glBind*`, `glTex*`, `glBlend*`.
2. Known names from the dossiers (`research/20`, `25`, `36`, `56`, `60`, `62`, `72`, `77`, `96`, `114`) as seeds.
3. Superclass/interface and field-type expansion from those seeds (`ShaderPipeline`, `ShaderPass`,
   `RenderSubmission`, `RenderStage`, `PoseStack`, `Framebuffer`, `ShaderProgram`, `ShaderUniform`, ...).
4. Reversal matching: every string literal of 6+ chars from the Reversal render/bridge classes was searched
   against the obf tree; a match is only recorded when the obf class was then read and its declared shape
   agreed with the Reversal class. Literal-only matches that disagreed on inspection (for example
   `wlyizrobmjjeup` vs `ShaderKey`) were rejected, not recorded.

Bounded coverage: the `com.moonsworth.lunar.dqzijtbjmcqnnv` bridge alone is 781 classes; this map covers the
render-framework modules and the bridge surface that the shader/submission code actually touches. Rows below
are classes I read (header, fields, methods, or whole body), not guesses from a package name.

## Package legend

| Alias | Package |
|---|---|
| C | com.moonsworth.lunar.client |
| Q | C.fezrnkshcocqyz.ptqluowbnpxkso |
| S | Q.zusfvipnmzsibl |
| SP | S.utqezvonmidoct |
| SR | S.yrlbgpsumunrbh |
| TX | Q.xmjzrzyuupldxn |
| T | Q.frvqqgjarzsqdw |
| TB | Q.jlkohsdiqsrhla |
| P | C.piqhypuuolvwsw |
| F | C.bhpewoijxhvutg.jerkmdnjhrjkte |
| M | C.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja |
| L | C.ssmpdelqclmntm.ygkraympifupqu |
| CL | L.oxuuwxdlwcakrq.kwzukuxgegywxv |
| W | C.szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.czamdtodqdzjvr.wglfcfrleakjom |
| H | C.szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.hwyuleicqwysku |
| K | C.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv |
| B | com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl |
| O | C.wbvnhxkiiwxoue |

## Map

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| S.fxchmpepbmegaj | ShaderKey (abstract key: static / dev / jit variants) | abstract class with key field; factories `hjkxlopovjrezo`, `cmlzhgryppmrjl`, `cldwaxsonhprdj`, `varpsawhiqdins`; `toString` = "CloakShaderKey(...)"; strings "Invalid Cloak Shader key", "Unknown Cloak Shader key type" | render/shader/ShaderKey.java | HIGH |
| S.jquyrzmrlyguyb | ShaderSource template constants | static GLSL strings `lfzljjvljcjcnr`, `ftyelcabuftkot`, `qtxjvmarudhsgo`, `nbdoqeyllrpabe`, all prefixed LUNAR-SHADER-DEFINITION-MARKER | render/shader/ShaderSource.java | HIGH |
| S.lqtpoqiqeoxump | ShaderCatalog (built-in key to source maps) | static maps `eholgvflegswrn`/`uywreoiezuezxp`; constants `wnxyhlptvkjgos`("simple"), `tmdwqziqmsgpde`("positioned"), `tiwknsidejxwld`("positioned_proj"), `obpbtyhozmolgf`("debug"), `dfxnfpozadgwbf`("template") | render/shader/ShaderCatalog.java | HIGH |
| S.feqptvlhehciyd | GlslBuiltin enum (built-in uniform names and types) | constants OUT_SIZE("OutSize",VEC2), TIME_SECONDS, GAME_TIME, VELOCITY, VELOCITY_SMOOTH, LUNAR_PLUS_COLOR, CAMERA_ROTATION, BIOME_COLOR; flags differentPerPlayer / needsFrameRender | render/shader/GlslBuiltin.java | HIGH |
| S.dgmobtxzaqumbq | ShaderStage enum (FRAGMENT / VERTEX) | values FRAGMENT, VERTEX; `fromString` maps vsh/vertex and fsh/fragment | render/shader/ShaderStageType.java | HIGH |
| S.gkyexjzgalwemp | HudShaderTarget enum | BOSSBAR_MOD("BOSSBAR"), ACTION_BAR_MOD("ACTIONBAR"), SCOREBOARD_MOD("SCOREBOARD"); `getDefineSuffix` prepends "_" | render/shader/HudShaderTarget.java | HIGH |
| S.vrdxjevioexyvq | HudShaderTarget to feature lookup | static `tabpmoweycvllk(gkyexjzgalwemp)` backed by EnumMap `zfzawoclvjsauw` | render/shader/HudShaderTarget.java (helper) | MEDIUM |
| S.ifiqmacytguycl | Shader program loader/manager and dev-shader source editor | implements `nkduuhipfowbcr`; maps ResourceLocation to source; compiled regex patterns; `reload()`, `init()`, `close()`; "Unable to find dev shader '%s'!" | render/shader/DevShaderEditor.java (partial) | MEDIUM |
| S.fzpabuphiduemu | ShaderInjectRegistry (named injected pipelines and HUD targets) | implements `iwafezflajhikl`, `xbovcoomfiused`, `gtopnmhznvsvlj`; maps `fqdfmzespimhyp` to `wtyeznlenvtwcj` and String to `uoxprikwesvzav`; `knmcgsmaohpwfz(name,pipeline)`, `ijjjfnennlghff(name,program)`, `fgneyxzngviqwx(name)`; EnumSet of HUD targets | render/shader/ShaderInjectRegistry.java | HIGH |
| SR.uoxprikwesvzav | ShaderInjectedPipeline (one named shader pass) | implements `gsokouxnbzexag`; fields name, `awodjopfeatidn`, `ffsypedrydjumu`; builds a RenderPipelineBuilder from vertex/fragment sources; "Tried to access RenderPipeline from a ShaderInjectedPipeline after it has been destroyed! (ID: ...)" | render/shader/ShaderInjectedPipeline.java | HIGH |
| S.xjbzkctwzagwnx | ShaderProgramDefinition JSON model (uniforms and defines) | JsonArrays `apmpjcasnzfdqs`, `esjpmdbbwuvfcv`, `enqrjrfyggpxct`; `wfndmwcbgafxel(name,type)` writes {"name","type","count","values"}; `fhyfzsezfczayw(name)` | render/shader/ShaderProgramDefinition.java | MEDIUM |
| SR.awodjopfeatidn | ShaderPipeline interface | `ujydlafquvwsyf` (vertex source), `xwngbnfuaeyytc` (fragment source), `yjklpdkraprnjl` (RenderPipelineBuilder), `bkzylxncchbkeg` (json), `ltqdcybihuidoc` (uniforms), `jjhcgqhffnuuep` (defines) | render/shader/ShaderPipeline.java | HIGH |
| SR.gsokouxnbzexag | ShaderPipelineHandle / injected-pass interface | `lbmefddkbreewz`, `dwufqgmkzapsep(): ffsypedrydjumu`, `destroy()`; implemented by `uoxprikwesvzav` | render/shader/ShaderInjectedPipeline.java (abstract part) | MEDIUM |
| SP.gmvoqnbpkmjqox | BundledShaderLoader interface (bundled GLSL sources) | extends `awodjopfeatidn`; String `mgoxkfqstciaep` = LUNAR-SHADER-DEFINITION-MARKER screenquad VS; default `ujydlafquvwsyf`; literals "minecraft", "core/screentriangle", "core/screenquad" | render/shader/BundledShaderLoader.java | HIGH |
| SP.rzmjjlkhrzuuzf | BlitPostEffect (fullscreen copy pass) | implements `gmvoqnbpkmjqox`; `cgqxqsrdkhymwd()` returns "blit"; uniforms SourceRect/DestinationRect VEC4 | render/shader/BlitPostEffect.java | HIGH |
| SP.fbmieohxaujorl | LunarPostEffect (renders a pipeline into an FBO) | fields name, `gsokouxnbzexag`, `stwcjpgcgoklcu`, Map of framebuffer to render layer; `vsvgwonbhdbrpj(fb)` lazily creates/updates the bind framebuffer; "Tried to process LunarPostEffect but the underlying Shader was destroyed!" | render/shader/LunarPostEffect.java | HIGH |
| SR.wtyeznlenvtwcj | ShaderResource interface (vertex/fragment source pair) | static `otunnubjgtpjxk(String)`; `ujydlafquvwsyf` / `xwngbnfuaeyytc` | render/shader/ShaderResource.java | HIGH |
| SR.jskqqzdujgrwfn | Shader resource key record | record of (String, `fqdfmzespimhyp`) with `ceayhascstkwqd` / `xymzgmclsmuubz` accessors | render/shader/ShaderResource.java (key part) | LOW |
| S.nqddsgajpzfqer | ShaderKeyType enum (STATIC key factory) | STATIC(`fxchmpepbmegaj::hjkxlopovjrezo`); `createKey(String[,boolean])`; `fromId` | render/shader/ShaderKeyFactory.java | MEDIUM |
| S.gelzkvhhmpzrtm | HUD-shader feature extension marker | interface extends `wlqmpowqqreyyo`; no members | - | LOW |
| S.gtopnmhznvsvlj | Shader injection provider interface | extends `nkduuhipfowbcr`; no extra members | - | LOW |
| SP.xbovcoomfiused | Shader source provider interface | extends `nkduuhipfowbcr` | - | LOW |
| W.ktugoufmpqiguy | Rewind render-option base | abstract extends `rryjgwqvmdohei`; constant REWIND_HANDLERS; subclasses toggle worldRendering, chromaKeying, sounds, freecam, rewindEffects | - | MEDIUM |
| W.vglvzqpjhtmaqm | Rewind depth-of-field settings | fields focusMode, blurStrength; sets uniforms BlurDir, OneTexel, DepthTransform, FocusDist, FocalLength, CocScale, MaxRadius, FirstPass | - | MEDIUM |
| W.tpfbicuzmkmuxh | Rewind DOF post effect | implements `gmvoqnbpkmjqox`; shader name "rewind_dof"; sampler DepthSampler | LunarPostEffect.java (consumer shape only) | HIGH |
| W.odqfnqqkvqkjwg | Rewind render option with framebuffer resize | calls `qfchyupkcnrxot().updateFramebufferSize()` | - | MEDIUM |
| P.suvdhzreqdhtem | RenderSubmissionManager | fields RenderStage and two RenderSubmission lists (opaque/translucent); "Invalid Opaque Submit Call" / "Invalid Translucent Submit Call"; drives COLLECTING to RENDERING to POST_RENDER | render/pipeline/RenderSubmissionManager.java | HIGH |
| P.gntnoyhdgpavlb | RenderStageException | extends RuntimeException; "RenderManager received a submit after COLLECTING stage! Stage:" | render/pipeline/RenderStageException.java | HIGH |
| P.vbycowqgofjqhv | RenderStage enum | COLLECTING, RENDERING_OFFSCREEN, RENDERING_OPAQUE, RENDERING_TRANSLUCENT, POST_RENDER; `isBefore`/`isAfter`/`isRenderingStage` | render/pipeline/RenderStage.java | HIGH |
| P.bmiqhwecqunjjp | RenderSubmission interface | `render(povizmdrmipxwd, boolean, int)`; defaults `translucent()`, `highlightEntry()`, `canBeOutlined()` | render/pipeline/RenderSubmission.java | HIGH |
| P.qttkxszkvdrekb | Render submission sink/dispatcher | @FunctionalInterface `submit(pose, submission, int)`; static get/set backed by `sboqfbdiorpwnk.zolcxdpjgxougv` | - | MEDIUM |
| P.syfbwuqoaztahu | Render submission source | `List<bmiqhwecqunjjp> bpyafpiumgxkeq()` | - | LOW |
| P.zqmgfspxqlxvtp | Drawable interface | `void draw(povizmdrmipxwd)` | - | LOW |
| P.zjszqeqvdsnboa | PoseMatrixProvider | `Matrix4f ombcbcryygvfrd()`; static body/part matrices from `gajihljuhutnjb` and `yoppwxfbekiprb` | render/pipeline/PoseMatrixProvider.java | MEDIUM |
| P.tqrsorzhhmmjxz | Model-part transform snapshot | `yoppwxfbekiprb[12]` (head through left pants); save/restore; constructor from `gajihljuhutnjb` | - | MEDIUM |
| P.tzdtfwwzplqywj | Render predicate interface | `gbmfbtkhirazrf(dzosuptqmkgobt)`; static `dtnaxdynoheqnv` queries registered services | - | LOW |
| P.uvxoahzrsdhvmh | Preview renderer service interface | `renderPreview(dvsphfomnrxlch, double, dsyiemeufrjqiy, gnwelopsgqapiv)` | - | LOW |
| P.yacjbwhdbyxqvb | AutoService registration for RenderSubmissionManager | @AutoService(`cmbhqgabmlqper`); registers `suvdhzreqdhtem` at priority 44500 | - | MEDIUM |
| T.utzzaawyvulqyh.jfdghqoxcsvmzz | CreeperJumpscareFilter | implements `nmsbypafztjwkw<khrvhptadvehie>`; literals "creeper.primed", "entity.creeper.primed", "event:lunar.jumpscare" | render/turbo/CreeperJumpscareFilter.java | HIGH |
| T.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.sqewilxjpacdrn.jwaphxdxwovbuv | PathNode | "Node{x=", " + this.x + ", " + this.y + ", " + this.z + | render/turbo/PathNode.java | HIGH |
| T.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.sqewilxjpacdrn.drzsgvqalgzjkk | Scored path node | extends `jwaphxdxwovbuv` (PathNode) | - | MEDIUM |
| T.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.rgywbftoutbbpw | NodeHeap (A-star open set) | "Failed to insert node because it is already in the heap" | render/turbo/NodeHeap.java | HIGH |
| T.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.rxrrufjvwrqqto.jxxvqsjzqnsnpp | TurboPath | `toString` "Path(length=" | render/turbo/TurboPath.java | HIGH |
| TB.iykcrwnistoosb.vwryidppgsrpid.vtdayxlyublvvt | TurboEntityRecorder | extends `qmalntzsufsfbq`; "[LC Turbo Entities] Affected Entities:", "Render Types:", "Affected Sections:" | render/turbo/TurboEntityRecorder.java | HIGH |
| TB.iykcrwnistoosb.pdcmbspquepcml.hsopvlbmhxmqcy | TurboBlockEntityRecorder | extends `qmalntzsufsfbq`; "[LC Turbo Block Entities] Affected Blocks/Sections/Render Types" | render/turbo/TurboBlockEntityRecorder.java | HIGH |
| TB.yxjmrbsnvjqqif.ntplhgafqtdszw | RenderGroup | "Already in a group" / "Not in a group" | render/turbo/RenderGroup.java | HIGH |
| K.jaerypggrlqaux | BatchEntityType | batch entity descriptor enum in the Turbo package | render/turbo/BatchEntityType.java | HIGH |
| TB.cbcnzmylycpbcy | TurboEngine entry/registry | implements `iejmqknsqkcnca`; literals "TurboEngine", "TurboEntities" | render/turbo/TurboEngineManager.java (partial) | MEDIUM |
| TB.emaxzzfkrpeuvd | Turbo engine loadable / event subscriber | implements `nkduuhipfowbcr`, `iqhqbbhellicit` | - | MEDIUM |
| TB.zeirmrubvoykfx.jtkntplnosnjhm | Abstract batch collector | implements `iqhqbbhellicit` | - | MEDIUM |
| TB.zeirmrubvoykfx.qmalntzsufsfbq | Abstract ID-indexed batch collector | extends `encbwdqqfcjwmt<ID,Context,xwmrupampembrb<ID>>` | - | MEDIUM |
| TB.zeirmrubvoykfx.encbwdqqfcjwmt | Abstract batch collector with sorter | extends `jtkntplnosnjhm`; generic Sorter extends `qpgxekjjpksqwt<ID>` | - | MEDIUM |
| TB.zeirmrubvoykfx.saaouwcbclirko | Sorted batch collector variant | extends `encbwdqqfcjwmt<ID,Context,rxdggzjrnwexse<ID>>` | - | LOW |
| TB.zeirmrubvoykfx.vmrwebvmyfbhns | Abstract context batch stage | extends `jtkntplnosnjhm` | - | LOW |
| H.iswjdncsvfalzc | ModelTextureUpdater / item texture variant map | static Map<String,String> and Map<String,List<record>>; "minecraft:stone", "minecraft:stone.1", "minecraft:granite"; `qdrposvatjpwhl(name)`, `zhayjdvribuaec(name,int)` | render/texture/ModelTextureUpdater.java | MEDIUM |
| TX.kunwxuztkcdukq | VanillaTextureIndex | implements `nkduuhipfowbcr`; Cache<String,...>; "textures/item/", "textures/items/", "textures/block/"; 12x12 constants | render/texture/VanillaTextureIndex.java | HIGH |
| TX.lblksijkgyapua.tdkdsajwduwrsw | ResourcePackSprite | extends `lbwraltfaiylwp`; fields resource, width, height, blur, filter; "Reading pack resource", " in pack", ", falling back to vanilla (" | render/texture/ResourcePackSprite.java | HIGH |
| Q.ouhvuxxouywikl | FontRegistry | extends `lswegndsayogmp<String,puvgbcstzksfxn>`; static font fields; "fonts/roboto-medium.ttf", "ROBOTO_10_MED" | render/font/FontRegistry.java | HIGH |
| F.yinisaxwlseqyh.puvgbcstzksfxn | CachedFontImpl | extends `nelvhugjtbeosi`; Pattern "(?i)A[0-9A-FR]"; three resource fields plus booleans; 32-entry colour-code table | render/font/CachedFontImpl.java | HIGH |
| F.yinisaxwlseqyh.nelvhugjtbeosi | CachedFont base | implements `sddkmtsiznmkev`; constants 1048 and 1048.0F; Map<ResourceLocation,Font> and Map<ResourceLocation,Data[]>; "Couldn't find the CFont resource file:" | render/font/CachedFont.java | MEDIUM |
| F.yinisaxwlseqyh.pyxwpjcioadmub | Font glyph rasterizer (AWT) | singleton; BufferedImage, ColorModel, Raster, FontRenderContext, LineMetrics, executor and semaphore | - | MEDIUM |
| F.ryivuivwmkclpb | ChromaTexture | static ResourceLocation; `vrcvwjriopdfvj(vertex,int)`, `yiulxxyfurketz(int)` HSV; "lunar_chroma_tex", "Unexpected sector:" | render/texture/ChromaTexture.java | HIGH |
| M.qxiykbqyzrewos.pxydlsfroxrpyq | Abstract VBO-backed model/texture renderer | abstract implements `fyvwegcdeldgan`; glBindBuffer/glBindTexture in the upload path; texture and vertex fields; per-atlas subclasses | - | MEDIUM |
| M.qxiykbqyzrewos.lstokuknpsflhm | Armour-trims atlas model renderer | extends `pxydlsfroxrpyq`; "armor_trims", "textures/atlas/armor_trims.png" | - | LOW |
| C.bhpewoijxhvutg.nlyfevfhpjbfgo.zukxqbcgtkwgft | FramebufferCapture | literal "framebuffer/" | render/texture/FramebufferCapture.java | MEDIUM |
| L.eewewowkwyiwud.ivzwmotmqsfdfm | GlintTexture | "textures/misc/enchanted_item_glint.png" | render/texture/GlintTexture.java | MEDIUM |
| C.gqwdqjhazvgdtj.mksjajrovaxcwz | Mod platform path resolver (OptiFine/Forge/Ichor) | implements `srngpohlsyganr`; `loadIchor`; list "optifine","forge","optiforge"; jar-path pattern | render/texture/TexturePathResolver.java (uncertain) | LOW |
| M.fzcuunqozkeujk | Emote model catalog / loader | "lunar:emotes/models/entity/default.bobj", "default"; references `pxydlsfroxrpyq` | - (literal match to ShaderCatalog rejected) | MEDIUM |
| M.qphqtvaxwsvcky.rdslbymowjmcla.fcjfnmaaspjyjw | Arm pose definition | fields "arm_name", "arm_action" | - | MEDIUM |
| M.enmoiqtgipotuw | Interpolation type enum | CONSTANT, BEZIER | - | MEDIUM |
| M.alqfhpggegqvmu | Texture JSON adapter | JsonDeserializer/JsonSerializer of `jdlnngfzhrvtrq`; "texture" property | - | MEDIUM |
| M.cvfgedzzhsgqxm | Model-part animation adapter | implements `inqmtnwxzozmvm` | - | LOW |
| M.icmqzsrhponccq | Camel-case name splitter | Pattern "([a-z])([A-Z])" | - | LOW |
| M.wzwgzdtacppmol | JSON deserializer | JsonDeserializer<icmqzsrhponccq> | - | LOW |
| CL.gfsnlszyfoigqk | Shader cloak renderer / cloth node state | fields `qvbrogzvhphwpz`, EnumSet<GlslBuiltin>, EnumMap<GlslBuiltin,float[]>, List<tbngwhkrkdaavb>, `znbpisyorthfil`, `mthedipqvswffv`, width/height; "Unable to fetch VSH shader!", "shader_cloak_" | cosmetics/ShaderCloakRenderer.java (dossier 20 lists this package as cloak state) | MEDIUM |
| CL.mthedipqvswffv | Uniform binder for cloak shader | static Matrix4f fields; sets "LunarModelViewMat", "LunarNormalMat", "LunarProjectionMat", "LunarLegacyUISize"; `ctsfurhyglvzpg()` | - | MEDIUM |
| CL.meukjricqsyler | ShaderPackHelper | regexes for "line:column" and "line(column)"; parses shader-pack diagnostics | render/shader/ShaderPackHelper.java | MEDIUM |
| L.ezlxzxbksgqxwi.hwybfswfvqhwls | ClothCloakLayer (cosmetic render layer) | implements `doeygxlykfrdsb`; "low_body"; "LayerClothCloak.UVSection(minU="; 22x17 UV atlas, anchor 0.08/0.635/0.14 | cosmetics/LayerClothCloak (dossier 20) | HIGH |
| L.ezlxzxbksgqxwi.xjyrnewppvufky | Cloth cloak physics thread | thread name "Cloth Cloak Physics Thread" | cosmetics/ClothCloakSolver (dossier 20) | HIGH |
| CL.znbpisyorthfil | Cloak shader pipeline | implements `awodjopfeatidn` (ShaderPipeline) | cosmetics/ShaderCloakRenderer pipeline (dossier 20) | HIGH |
| CL.eyqxftpisseelx | Cloak shader model/source interface | interface in the cloak shader package | - | LOW |
| CL.tazwhfgbaqrkxa | Cloak shader context interface | interface in the cloak shader package | - | LOW |
| CL.wrwrylnwbxvomo | Cloak shader provider interface | interface in the cloak shader package | - | LOW |
| L.eewewowkwyiwud.soyuujkumkiogj | First-person cosmetic renderer | implements `ekiqxbyrbiftqh`; "Error while rendering first-person cosmetic" | - | MEDIUM |
| L.eewewowkwyiwud.sitmekyesonadl | Vertex-array cache for model parts | static WeakHashMap and ByteBuffer; `ispuovednnbzxd(pose, framebuffer)`, `cdlsvjfbnkuvvj(pose, layer, int, bool, bool)` | - | MEDIUM |
| B.tlvrtqfpxbycdb.povizmdrmipxwd | PoseStack abstraction (legacy and modern) | abstract implements `fnnuizcdazwzwl`, `rgbdatvyderyzj`; fields `iruxwvimuputce`, `mwiwogzgluutxg`; isLegacy/isModern, push/pop/translate/scale/rotate | client/render/MatrixStack.java | HIGH |
| B.tlvrtqfpxbycdb.rfmbqftrcfzpta | Legacy PoseStack implementation | extends `povizmdrmipxwd`; Stack<Set<rmlrjopgeicwcm>>; lightmap max 15728880; shader `gnwelopsgqapiv` | - | HIGH |
| B.tlvrtqfpxbycdb.rmlrjopgeicwcm | RenderLayer / RenderType bridge | `bridge$sortOnUpload`, `bridge$bufferSize`, `bridge$setupRenderState`, `bridge$clearRenderState`, `bridge$applyLayering`, `bridge$getTransparencyType`, `bridge$getOutline`, `bridge$setRenderTarget` | bridge/RenderLayerBridge.java | HIGH |
| B.uqtstmopgpenpy.stwcjpgcgoklcu | Framebuffer bridge | `bridge$frameBufferRender`, `bridge$framebufferClear`, `bridge$isTopDown`, `uubhyiwratqekz(fb)` | bridge/Framebuffer bridge | HIGH |
| B.uqtstmopgpenpy.rooaznmcisgymc | Framebuffer descriptor | fields width, height, useDepth and flags; `ytgjnwwqdkrela ppjvtbirghwbwm` | - | HIGH |
| B.uqtstmopgpenpy.cxhazwwvsbxwtl | Shader program bridge | `bridge$bindSampler`, `bridge$getProgram`, `bridge$apply`, `bridge$clear`, `bridge$processPassData(JsonObject)`, `bridge$close` | bridge/ShaderInstanceBridge.java | HIGH |
| B.uqtstmopgpenpy.itwglkadrxcgup | Shader uniform bridge | `bridge$set(float...)` overloads including float[], float/float, float/float/float | bridge/ShaderUniformBinder | HIGH |
| B.tlvrtqfpxbycdb.oapieotijhbxve | Lightmap packing helper | constant 15728880; `crnydxcpjmyskf`, `tbcwyyzithmzkb`, `ukmbapqduhzayq` pack/unpack lightmap coords | bridge/LightTextureBridge.java | HIGH |
| O.lxyallclndismt | OpenGlInfo (GL capability dump) | imports GL11, BufferUtils, MemoryUtil; "Dumping OpenGL Info", "GL Analysis"; @TestOnly | render/OpenGlInfo.java | HIGH |

## Index

```json
[
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.fxchmpepbmegaj","role":"ShaderKey (abstract key: static/dev/jit variants)","evidence":"abstract class with key field; factories hjkxlopovjrezo, cmlzhgryppmrjl, cldwaxsonhprdj, varpsawhiqdins; toString CloakShaderKey(...); Invalid/Unknown Cloak Shader key","reversal":"ShaderKey.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.jquyrzmrlyguyb","role":"ShaderSource template constants","evidence":"static GLSL strings lfzljjvljcjcnr, ftyelcabuftkot, qtxjvmarudhsgo, nbdoqeyllrpabe prefixed LUNAR-SHADER-DEFINITION-MARKER","reversal":"ShaderSource.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.lqtpoqiqeoxump","role":"ShaderCatalog (built-in key to source maps)","evidence":"static maps eholgvflegswrn/uywreoiezuezxp; constants simple, positioned, positioned_proj, debug, template","reversal":"ShaderCatalog.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.feqptvlhehciyd","role":"GlslBuiltin enum (built-in uniform names and types)","evidence":"OUT_SIZE(OutSize,VEC2), TIME_SECONDS, GAME_TIME, VELOCITY, VELOCITY_SMOOTH, LUNAR_PLUS_COLOR, CAMERA_ROTATION, BIOME_COLOR; differentPerPlayer/needsFrameRender flags","reversal":"GlslBuiltin.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.dgmobtxzaqumbq","role":"ShaderStage enum (FRAGMENT/VERTEX)","evidence":"values FRAGMENT, VERTEX; fromString maps vsh/vertex and fsh/fragment","reversal":"ShaderStageType.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp","role":"HudShaderTarget enum","evidence":"BOSSBAR_MOD(BOSSBAR), ACTION_BAR_MOD(ACTIONBAR), SCOREBOARD_MOD(SCOREBOARD); getDefineSuffix prepends underscore","reversal":"HudShaderTarget.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.vrdxjevioexyvq","role":"HudShaderTarget to feature lookup","evidence":"static tabpmoweycvllk(gkyexjzgalwemp) backed by EnumMap zfzawoclvjsauw","reversal":"HudShaderTarget.java helper","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.ifiqmacytguycl","role":"Shader program loader/manager and dev-shader source editor","evidence":"implements nkduuhipfowbcr; maps ResourceLocation to source; compiled patterns; reload/init/close; Unable to find dev shader","reversal":"DevShaderEditor.java (partial)","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.fzpabuphiduemu","role":"ShaderInjectRegistry (named injected pipelines and HUD targets)","evidence":"implements iwafezflajhikl, xbovcoomfiused, gtopnmhznvsvlj; maps location to ShaderResource and String to ShaderInjectedPipeline; EnumSet of HUD targets","reversal":"ShaderInjectRegistry.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.yrlbgpsumunrbh.uoxprikwesvzav","role":"ShaderInjectedPipeline (one named shader pass)","evidence":"implements gsokouxnbzexag; fields name, pipeline, program; builds RenderPipelineBuilder; destroyed-access IllegalStateException with ID","reversal":"ShaderInjectedPipeline.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.xjbzkctwzagwnx","role":"ShaderProgramDefinition JSON model (uniforms and defines)","evidence":"JsonArrays apmpjcasnzfdqs/esjpmdbbwuvfcv/enqrjrfyggpxct; wfndmwcbgafxel writes name/type/count/values; fhyfzsezfczayw name","reversal":"ShaderProgramDefinition.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.yrlbgpsumunrbh.awodjopfeatidn","role":"ShaderPipeline interface","evidence":"ujydlafquvwsyf vertex source, xwngbnfuaeyytc fragment source, yjklpdkraprnjl builder, bkzylxncchbkeg json, ltqdcybihuidoc uniforms, jjhcgqhffnuuep defines","reversal":"ShaderPipeline.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.yrlbgpsumunrbh.gsokouxnbzexag","role":"ShaderPipelineHandle / injected-pass interface","evidence":"lbmefddkbreewz, dwufqgmkzapsep returns ffsypedrydjumu, destroy; implemented by uoxprikwesvzav","reversal":"ShaderInjectedPipeline.java abstract part","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.utqezvonmidoct.gmvoqnbpkmjqox","role":"BundledShaderLoader interface (bundled GLSL sources)","evidence":"extends awodjopfeatidn; String mgoxkfqstciaep screenquad VS marked LUNAR-SHADER-DEFINITION-MARKER; literals minecraft, core/screentriangle, core/screenquad","reversal":"BundledShaderLoader.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.utqezvonmidoct.rzmjjlkhrzuuzf","role":"BlitPostEffect (fullscreen copy pass)","evidence":"implements gmvoqnbpkmjqox; name blit; uniforms SourceRect/DestinationRect VEC4","reversal":"BlitPostEffect.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.utqezvonmidoct.fbmieohxaujorl","role":"LunarPostEffect (renders a pipeline into an FBO)","evidence":"fields name, gsokouxnbzexag, framebuffer, map; lazily creates/updates bind framebuffer; underlying Shader destroyed error","reversal":"LunarPostEffect.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.yrlbgpsumunrbh.wtyeznlenvtwcj","role":"ShaderResource interface (vertex/fragment source pair)","evidence":"static otunnubjgtpjxk(String); ujydlafquvwsyf/xwngbnfuaeyytc","reversal":"ShaderResource.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.yrlbgpsumunrbh.jskqqzdujgrwfn","role":"Shader resource key record","evidence":"record of (String, ResourceLocation) with ceayhascstkwqd/xymzgmclsmuubz","reversal":"ShaderResource.java key part","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.nqddsgajpzfqer","role":"ShaderKeyType enum (STATIC key factory)","evidence":"STATIC(fxchmpepbmegaj::hjkxlopovjrezo); createKey(String[,boolean]); fromId","reversal":"ShaderKeyFactory.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gelzkvhhmpzrtm","role":"HUD-shader feature extension marker","evidence":"interface extends wlqmpowqqreyyo; no members","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gtopnmhznvsvlj","role":"Shader injection provider interface","evidence":"extends nkduuhipfowbcr; no extra members","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.utqezvonmidoct.xbovcoomfiused","role":"Shader source provider interface","evidence":"extends nkduuhipfowbcr","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.czamdtodqdzjvr.wglfcfrleakjom.ktugoufmpqiguy","role":"Rewind render-option base","evidence":"abstract extends rryjgwqvmdohei; constant REWIND_HANDLERS; subclasses toggle worldRendering, chromaKeying, sounds, freecam, rewindEffects","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.czamdtodqdzjvr.wglfcfrleakjom.vglvzqpjhtmaqm","role":"Rewind depth-of-field settings","evidence":"fields focusMode, blurStrength; uniforms BlurDir, OneTexel, DepthTransform, FocusDist, FocalLength, CocScale, MaxRadius, FirstPass","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.czamdtodqdzjvr.wglfcfrleakjom.tpfbicuzmkmuxh","role":"Rewind DOF post effect","evidence":"implements gmvoqnbpkmjqox; shader name rewind_dof; sampler DepthSampler","reversal":"LunarPostEffect.java consumer shape","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.czamdtodqdzjvr.wglfcfrleakjom.odqfnqqkvqkjwg","role":"Rewind render option with framebuffer resize","evidence":"calls qfchyupkcnrxot().updateFramebufferSize()","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.suvdhzreqdhtem","role":"RenderSubmissionManager","evidence":"fields RenderStage and opaque/translucent RenderSubmission lists; Invalid Opaque/Translucent Submit Call; COLLECTING to RENDERING to POST_RENDER","reversal":"RenderSubmissionManager.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.gntnoyhdgpavlb","role":"RenderStageException","evidence":"extends RuntimeException; RenderManager received a submit after COLLECTING stage","reversal":"RenderStageException.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.vbycowqgofjqhv","role":"RenderStage enum","evidence":"COLLECTING, RENDERING_OFFSCREEN, RENDERING_OPAQUE, RENDERING_TRANSLUCENT, POST_RENDER; isBefore/isAfter/isRenderingStage","reversal":"RenderStage.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.bmiqhwecqunjjp","role":"RenderSubmission interface","evidence":"render(pose, boolean, int); defaults translucent, highlightEntry, canBeOutlined","reversal":"RenderSubmission.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.qttkxszkvdrekb","role":"Render submission sink/dispatcher","evidence":"functional submit(pose, submission, int); static get/set backed by sboqfbdiorpwnk.zolcxdpjgxougv","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.syfbwuqoaztahu","role":"Render submission source","evidence":"List<bmiqhwecqunjjp> bpyafpiumgxkeq()","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.zqmgfspxqlxvtp","role":"Drawable interface","evidence":"void draw(povizmdrmipxwd)","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.zjszqeqvdsnboa","role":"PoseMatrixProvider","evidence":"Matrix4f ombcbcryygvfrd(); static body/part matrices from gajihljuhutnjb and yoppwxfbekiprb","reversal":"PoseMatrixProvider.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.tqrsorzhhmmjxz","role":"Model-part transform snapshot","evidence":"yoppwxfbekiprb[12] head through left pants; save/restore; constructor from gajihljuhutnjb","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.tzdtfwwzplqywj","role":"Render predicate interface","evidence":"gbmfbtkhirazrf(dzosuptqmkgobt); static dtnaxdynoheqnv queries registered services","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.uvxoahzrsdhvmh","role":"Preview renderer service interface","evidence":"renderPreview(dvsphfomnrxlch, double, dsyiemeufrjqiy, gnwelopsgqapiv)","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.piqhypuuolvwsw.yacjbwhdbyxqvb","role":"AutoService registration for RenderSubmissionManager","evidence":"@AutoService(cmbhqgabmlqper); registers suvdhzreqdhtem at priority 44500","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.frvqqgjarzsqdw.utzzaawyvulqyh.jfdghqoxcsvmzz","role":"CreeperJumpscareFilter","evidence":"implements nmsbypafztjwkw<khrvhptadvehie>; creeper.primed, entity.creeper.primed, event:lunar.jumpscare","reversal":"CreeperJumpscareFilter.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.frvqqgjarzsqdw.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.sqewilxjpacdrn.jwaphxdxwovbuv","role":"PathNode","evidence":"Node{x=, + this.x + , + this.y + , + this.z +","reversal":"PathNode.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.frvqqgjarzsqdw.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.sqewilxjpacdrn.drzsgvqalgzjkk","role":"Scored path node","evidence":"extends jwaphxdxwovbuv (PathNode)","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.frvqqgjarzsqdw.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.rgywbftoutbbpw","role":"NodeHeap (A-star open set)","evidence":"Failed to insert node because it is already in the heap","reversal":"NodeHeap.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.frvqqgjarzsqdw.zkwarfwiuvzzdg.lbrzkdcxhtpqlf.rxrrufjvwrqqto.jxxvqsjzqnsnpp","role":"TurboPath","evidence":"toString Path(length=","reversal":"TurboPath.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.iykcrwnistoosb.vwryidppgsrpid.vtdayxlyublvvt","role":"TurboEntityRecorder","evidence":"extends qmalntzsufsfbq; [LC Turbo Entities] Affected Entities:, Render Types:, Affected Sections:","reversal":"TurboEntityRecorder.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.iykcrwnistoosb.pdcmbspquepcml.hsopvlbmhxmqcy","role":"TurboBlockEntityRecorder","evidence":"extends qmalntzsufsfbq; [LC Turbo Block Entities] Affected Blocks/Sections/Render Types","reversal":"TurboBlockEntityRecorder.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.yxjmrbsnvjqqif.ntplhgafqtdszw","role":"RenderGroup","evidence":"Already in a group / Not in a group","reversal":"RenderGroup.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv.jaerypggrlqaux","role":"BatchEntityType","evidence":"batch entity descriptor enum in the Turbo package","reversal":"BatchEntityType.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.cbcnzmylycpbcy","role":"TurboEngine entry/registry","evidence":"implements iejmqknsqkcnca; literals TurboEngine, TurboEntities","reversal":"TurboEngineManager.java partial","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.emaxzzfkrpeuvd","role":"Turbo engine loadable / event subscriber","evidence":"implements nkduuhipfowbcr, iqhqbbhellicit","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.zeirmrubvoykfx.jtkntplnosnjhm","role":"Abstract batch collector","evidence":"implements iqhqbbhellicit","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.zeirmrubvoykfx.qmalntzsufsfbq","role":"Abstract ID-indexed batch collector","evidence":"extends encbwdqqfcjwmt<ID,Context,xwmrupampembrb<ID>>","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.zeirmrubvoykfx.encbwdqqfcjwmt","role":"Abstract batch collector with sorter","evidence":"extends jtkntplnosnjhm; generic Sorter extends qpgxekjjpksqwt<ID>","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.zeirmrubvoykfx.saaouwcbclirko","role":"Sorted batch collector variant","evidence":"extends encbwdqqfcjwmt<ID,Context,rxdggzjrnwexse<ID>>","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.jlkohsdiqsrhla.zeirmrubvoykfx.vmrwebvmyfbhns","role":"Abstract context batch stage","evidence":"extends jtkntplnosnjhm","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.hwyuleicqwysku.iswjdncsvfalzc","role":"ModelTextureUpdater / item texture variant map","evidence":"static Map<String,String> and Map<String,List<record>>; minecraft:stone, minecraft:stone.1, minecraft:granite; qdrposvatjpwhl(name), zhayjdvribuaec(name,int)","reversal":"ModelTextureUpdater.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.xmjzrzyuupldxn.kunwxuztkcdukq","role":"VanillaTextureIndex","evidence":"implements nkduuhipfowbcr; Cache<String,...>; textures/item/, textures/items/, textures/block/; 12x12 constants","reversal":"VanillaTextureIndex.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.xmjzrzyuupldxn.lblksijkgyapua.tdkdsajwduwrsw","role":"ResourcePackSprite","evidence":"extends lbwraltfaiylwp; fields resource,width,height,blur,filter; Reading pack resource, in pack, falling back to vanilla","reversal":"ResourcePackSprite.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.ouhvuxxouywikl","role":"FontRegistry","evidence":"extends lswegndsayogmp<String,puvgbcstzksfxn>; static font fields; fonts/roboto-medium.ttf, ROBOTO_10_MED","reversal":"FontRegistry.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.bhpewoijxhvutg.jerkmdnjhrjkte.yinisaxwlseqyh.puvgbcstzksfxn","role":"CachedFontImpl","evidence":"extends nelvhugjtbeosi; Pattern A[0-9A-FR]; three resource fields plus booleans; 32-entry colour-code table","reversal":"CachedFontImpl.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.bhpewoijxhvutg.jerkmdnjhrjkte.yinisaxwlseqyh.nelvhugjtbeosi","role":"CachedFont base","evidence":"implements sddkmtsiznmkev; constants 1048 and 1048.0F; Map<ResourceLocation,Font> and Map<ResourceLocation,Data[]>; Couldn't find the CFont resource file","reversal":"CachedFont.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.bhpewoijxhvutg.jerkmdnjhrjkte.yinisaxwlseqyh.pyxwpjcioadmub","role":"Font glyph rasterizer (AWT)","evidence":"singleton; BufferedImage, ColorModel, Raster, FontRenderContext, LineMetrics, executor and semaphore","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.bhpewoijxhvutg.jerkmdnjhrjkte.ryivuivwmkclpb","role":"ChromaTexture","evidence":"static ResourceLocation; vrcvwjriopdfvj(vertex,int), yiulxxyfurketz(int) HSV; lunar_chroma_tex, Unexpected sector","reversal":"ChromaTexture.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.oapmkhdjhgwffe.avmlbhbuaxfhzg.sksopwhohcoueg.qxiykbqyzrewos.pxydlsfroxrpyq","role":"Abstract VBO-backed model/texture renderer","evidence":"abstract implements fyvwegcdeldgan; glBindBuffer/glBindTexture in upload path; texture and vertex fields; per-atlas subclasses","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.oapmkhdjhgwffe.avmlbhbuaxfhzg.sksopwhohcoueg.qxiykbqyzrewos.lstokuknpsflhm","role":"Armour-trims atlas model renderer","evidence":"extends pxydlsfroxrpyq; armor_trims, textures/atlas/armor_trims.png","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.bhpewoijxhvutg.nlyfevfhpjbfgo.zukxqbcgtkwgft","role":"FramebufferCapture","evidence":"literal framebuffer/","reversal":"FramebufferCapture.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.ivzwmotmqsfdfm","role":"GlintTexture","evidence":"textures/misc/enchanted_item_glint.png","reversal":"GlintTexture.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.gqwdqjhazvgdtj.mksjajrovaxcwz","role":"Mod platform path resolver (OptiFine/Forge/Ichor)","evidence":"implements srngpohlsyganr; loadIchor; list optifine,forge,optiforge; jar-path pattern","reversal":"TexturePathResolver.java (uncertain)","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.fzcuunqozkeujk","role":"Emote model catalog / loader","evidence":"lunar:emotes/models/entity/default.bobj, default; references pxydlsfroxrpyq","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.qphqtvaxwsvcky.rdslbymowjmcla.fcjfnmaaspjyjw","role":"Arm pose definition","evidence":"fields arm_name, arm_action","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.enmoiqtgipotuw","role":"Interpolation type enum","evidence":"CONSTANT, BEZIER","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.alqfhpggegqvmu","role":"Texture JSON adapter","evidence":"JsonDeserializer/JsonSerializer of jdlnngfzhrvtrq; texture property","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.cvfgedzzhsgqxm","role":"Model-part animation adapter","evidence":"implements inqmtnwxzozmvm","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.icmqzsrhponccq","role":"Camel-case name splitter","evidence":"Pattern ([a-z])([A-Z])","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja.wzwgzdtacppmol","role":"JSON deserializer","evidence":"JsonDeserializer<icmqzsrhponccq>","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.gfsnlszyfoigqk","role":"Shader cloak renderer / cloth node state","evidence":"fields qvbrogzvhphwpz, EnumSet<GlslBuiltin>, EnumMap<GlslBuiltin,float[]>, List<tbngwhkrkdaavb>, znbpisyorthfil, mthedipqvswffv, width/height; Unable to fetch VSH shader, shader_cloak_","reversal":"ShaderCloakRenderer.java (dossier 20 lists this package as cloak state)","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.mthedipqvswffv","role":"Uniform binder for cloak shader","evidence":"static Matrix4f fields; sets LunarModelViewMat, LunarNormalMat, LunarProjectionMat, LunarLegacyUISize; ctsfurhyglvzpg()","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.meukjricqsyler","role":"ShaderPackHelper","evidence":"regexes for line:column and line(column); parses shader-pack diagnostics","reversal":"ShaderPackHelper.java","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.hwybfswfvqhwls","role":"ClothCloakLayer (cosmetic render layer)","evidence":"implements doeygxlykfrdsb; low_body; LayerClothCloak.UVSection(minU=; 22x17 UV atlas, anchor 0.08/0.635/0.14","reversal":"LayerClothCloak (dossier 20)","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi.xjyrnewppvufky","role":"Cloth cloak physics thread","evidence":"thread name Cloth Cloak Physics Thread","reversal":"ClothCloakSolver (dossier 20)","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.znbpisyorthfil","role":"Cloak shader pipeline","evidence":"implements awodjopfeatidn (ShaderPipeline)","reversal":"ShaderCloakRenderer pipeline (dossier 20)","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.eyqxftpisseelx","role":"Cloak shader model/source interface","evidence":"interface in the cloak shader package","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.tazwhfgbaqrkxa","role":"Cloak shader context interface","evidence":"interface in the cloak shader package","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.wrwrylnwbxvomo","role":"Cloak shader provider interface","evidence":"interface in the cloak shader package","reversal":"-","confidence":"LOW"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.soyuujkumkiogj","role":"First-person cosmetic renderer","evidence":"implements ekiqxbyrbiftqh; Error while rendering first-person cosmetic","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.client.ssmpdelqclmntm.ygkraympifupqu.eewewowkwyiwud.sitmekyesonadl","role":"Vertex-array cache for model parts","evidence":"static WeakHashMap and ByteBuffer; ispuovednnbzxd(pose,framebuffer), cdlsvjfbnkuvvj(pose,layer,int,bool,bool)","reversal":"-","confidence":"MEDIUM"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.povizmdrmipxwd","role":"PoseStack abstraction (legacy and modern)","evidence":"abstract implements fnnuizcdazwzwl, rgbdatvyderyzj; fields iruxwvimuputce, mwiwogzgluutxg; isLegacy/isModern, push/pop/translate/scale/rotate","reversal":"client/render/MatrixStack.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.rfmbqftrcfzpta","role":"Legacy PoseStack implementation","evidence":"extends povizmdrmipxwd; Stack<Set<rmlrjopgeicwcm>>; lightmap max 15728880; shader gnwelopsgqapiv","reversal":"-","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.rmlrjopgeicwcm","role":"RenderLayer / RenderType bridge","evidence":"bridge$sortOnUpload, bridge$bufferSize, bridge$setupRenderState, bridge$clearRenderState, bridge$applyLayering, bridge$getTransparencyType, bridge$getOutline, bridge$setRenderTarget","reversal":"bridge/RenderLayerBridge.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.uqtstmopgpenpy.stwcjpgcgoklcu","role":"Framebuffer bridge","evidence":"bridge$frameBufferRender, bridge$framebufferClear, bridge$isTopDown, uubhyiwratqekz(fb)","reversal":"bridge/Framebuffer bridge","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.uqtstmopgpenpy.rooaznmcisgymc","role":"Framebuffer descriptor","evidence":"fields width, height, useDepth and flags; ytgjnwwqdkrela ppjvtbirghwbwm","reversal":"-","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.uqtstmopgpenpy.cxhazwwvsbxwtl","role":"Shader program bridge","evidence":"bridge$bindSampler, bridge$getProgram, bridge$apply, bridge$clear, bridge$processPassData(JsonObject), bridge$close","reversal":"bridge/ShaderInstanceBridge.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.uqtstmopgpenpy.itwglkadrxcgup","role":"Shader uniform bridge","evidence":"bridge$set(float...) overloads including float[], float/float, float/float/float","reversal":"bridge/ShaderUniformBinder","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.oapieotijhbxve","role":"Lightmap packing helper","evidence":"constant 15728880; crnydxcpjmyskf, tbcwyyzithmzkb, ukmbapqduhzayq pack/unpack lightmap coords","reversal":"bridge/LightTextureBridge.java","confidence":"HIGH"},
  {"obf":"com.moonsworth.lunar.client.wbvnhxkiiwxoue.lxyallclndismt","role":"OpenGlInfo (GL capability dump)","evidence":"imports GL11, BufferUtils, MemoryUtil; Dumping OpenGL Info, GL Analysis; @TestOnly","reversal":"render/OpenGlInfo.java","confidence":"HIGH"}
]
```

## Counts

- Classes mapped: 94 (77 in the client framework tree, 17 on the bridge surface).
- Confidence: 43 HIGH, 33 MEDIUM, 18 LOW.
- Newly decompiled this session: 0 - the full-src corpus already held every class, so classes were read from it (about 60 files opened; the rest classified from headers/fields/methods).
- Reversal matches recorded: 56 entries name a Reversal class (some partial or uncertain, as marked in the row); literal-only matches that disagreed on inspection were rejected and are not in the table.
