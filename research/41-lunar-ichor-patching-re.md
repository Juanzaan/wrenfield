# 41 - Lunar Ichor patching: loader, ASM transformers, Mixin

Read-only research. Inputs: `%TEMP%\lunar-re` (19,499 classes from `lunar.jar`), the genesis
and common jars extracted to `%TEMP%\lunar-genesis-all` / `%TEMP%\lunar-common-all`, the legacy
jar extracted to `%TEMP%\lunar-legacy-all`, the OptiFine helper extracted to
`%TEMP%\lunar-optifine-all`, and the live `%USERPROFILE%\.lunarclient\profiles\1.8\logs\ichor-boot.log`.
Tags: **[LOCAL]** = read from the artifact or log in this session; **[INFERRED]** = deduced from
shape/names. Every claim names its class + method.

## 1. Loader chain

`[LOCAL]` **Entry is `Genesis`, not launchwrapper.** `com.moonsworth.lunar.genesis.Genesis.main(String[])`
sets `lunar.platform=genesis`, calls `loadClasspathFile()` + `expandPathingJars()`, installs
`FileLogger`, calls `iiodzpxvbzkreh.init()`, then `run(String[])`. `run` parses `--version`,
`--classpathDir`, `--workingDirectory`, `--launchServer`, `--ichorClassPath`, `--ichorExternalFiles`,
`--dumpClasses`, `--partialJar` (jopt-simple). `Genesis.getClasspath()` reads the classpath file.

`[LOCAL]` The 1.8 profile boot (`ichor-boot.log`) then does:

1. `Bootstrap#Prelaunch` / `Bootstrap#Game` build a classpath resource index (30,258 entries over
   7 URLs). The 7 URLs are `common-...jar`, `lunar-platform-mappings-v1_8.jar`,
   `optifine-...jar`, `genesis-...jar`, `legacy-...jar`, `lunar-lang.jar`, `lunar.jar`.
2. `Genesis/GameBootstrap` logs `Launching Minecraft 1.8.9 v1_8 (parsed from 1.8.9)` and builds a
   larger index (33,290 entries over 103 URLs).
3. `ClientGameBootstrap.apply(...)` constructs the Ichor registry `ozbjvlnyoblrrj` with a
   `qcdxctslrjvnxz` config record (classpathDir, overridesDir, platform, external files, dump list),
   then `njgzenhnekiwpr.ytsbkqeipgyhdr.zsvwxncdojpctj(pipeline)` bootstraps Ichor.
4. `IchorPipeline` loads the Mixin runtimes (`META_MIXIN` first, then `MIXIN`), registers configs,
   runs the class pipeline, then `Genesis/Baker` (`mgjltytcbqcwue.cyzwydjgmwtavs`) bakes classes into
   a cache before the game thread starts.
5. `Genesis/GameBootstrap` logs `Starting game!`; the game runs (`Client thread`, LWJGL 2.9.4,
   OptiFine `1.8.9_HD_U_M6_pre2`) on **Zulu Java 17.0.21.1**.

`[LOCAL]` No launchwrapper `Tweaker` exists for 1.8. `net.minecraft.launchwrapper.*`,
`org.spongepowered.asm.launch.*` and `cpw.mods.modlauncher` classes are shaded inside
`genesis-...jar` for the Forge/modlauncher compatibility path, not used by the 1.8 Ichor boot.
`[LOCAL]` `Mixin 0.8.7`, `MixinExtras 0.5.5` (`Initializing MixinExtras ... version=0.5.5`).

`[LOCAL]` **Transform pipeline order** comes from `com.moonsworth.lunar.hhiwqtlrnkghlk.tgsatnbfwjekep`
(the enum implementing `com.moonsworth.lunar.ichor.csfsynqghozliz`), declaration order:

```
PRE_INIT, PRE_FORGE_PATCH, PRE_OPTIFINE_PATCH, FORGE_PATCH, OPTIFINE_PATCH,
POST_FORGE_PATCH, POST_OPTIFINE_PATCH, INIT, INITIAL_REMAP, POST_INITIAL_REMAP,
OMNIMIXIN_PROCESSING, EXTERNAL_REMAP, ACCESS_WIDEN, POST_REMAP,
PRE_META_MIXIN, META_MIXIN, POST_META_MIXIN, PRE_MIXIN, MIXIN, POST_MIXIN, FINAL
```

So the real order is **mappings -> Forge patch -> OptiFine xdelta -> remap -> mixins -> FINAL**, not
"mixin configs then ASM". Lunar's ASM transformers sit at `INIT`, `OMNIMIXIN_PROCESSING`,
`POST_MIXIN` and `FINAL`, i.e. interleaved around the Mixin stages. `[LOCAL]`
`rfbscrbaucfubk.sapwodhunrgbwd` logs its own method order as
`[nectarOrder] verified [...(source order [preRemapTransform, inflightCorrectionMappings, postRemapTransform])]`.

`[LOCAL]` **Class matching**: every transform unit gets a
`mpgvxiormjqlfa$gcshfkejobkrhe` record (`csfsynqghozliz stage`, `String className`,
`cvqktiihlnufgu`, `wnebroemqemtsu`) and answers `shouldApply(context)`. `lspkjfnqlckgoq` matches
`className.startsWith(prefix)` over a varargs prefix list; others use exact equality or
`dtpttvpyvhmxjz.tyydpmjphotulb(String)`.

`[LOCAL]` **Bake cache**: `[Genesis/Baker] Baking classes...` -> `Baked 20101 classes in 102667ms`,
cache miss path `...\offline\multiver\cache\72c13d03\142852ca\bake.zip` (`Config hash` / `File hash`),
and `IchorAPI.canCacheClasses()` / `getClassCacheLevel()` in `ClientGameBootstrap`. Transforms are
computed once, in parallel, and cached; they are not re-run per class load.

## 2. Ichor's transformer API

`[LOCAL]` Ichor ships **separately** from `lunar.jar`: 0 of 19,499 lunar classes are
`com.moonsworth.lunar.ichor.*`; the genesis jar has 196 Ichor classes and the common jar 40.

| type | role | evidence |
|---|---|---|
| `ichor.fjyljeclemkjiq` | transform-unit interface: `shouldApply(gcshfkejobkrhe)`, `mzohqghbynboex(gcshfkejobkrhe)` (default false), `stages()` | `javap -p` |
| `ichor.util.lspkjfnqlckgoq` | base unit: holds `String[]` prefixes, implements `shouldApply` by `startsWith` | `shouldApply` bytecode |
| `ichor.oyucqbscwycwgv` | per-unit wrapper: reflects the unit's methods, pairs each with its Ichor annotation handler, sorts them; `lawkzqwjucodtq(context)` runs a stage, `udirqtocdysysc(result, loader)` emits | `javap -p`, `jwbmocvkecmwov` |
| `ichor.mpgvxiormjqlfa` | pipeline engine: stage -> `List<oyucqbscwycwgv>`, per-stage `ClassNode` maps, counters, Mixin engine, `ozwmxmrzdcrbzo(fjyljeclemkjiq)` registration | `javap -p` |
| `ichor.wnebroemqemtsu` | transforming `URLClassLoader` (also Bombe `ClassProvider` + `InheritanceProvider`), `getAsNode`, `diqcqndsmvpcsk`, `knsffxykzrvbgy` | `javap -p` |
| `ichor.ozbjvlnyoblrrj` | bootstrap/registry: class sources `srngpohlsyganr`, `yaoidgzkemfwok` services, stage list, `rwljhmcadgrrgc(name, bytes, loader)` -> `qlxsxgyzytqpsr(className, bytes)` | `javap -p` |
| `ichor.srngpohlsyganr` | class source: one method `loadIchor(mpgvxiormjqlfa)` | `javap -p` |
| `ichor.yaoidgzkemfwok` | service base (`getId`, `init(pipeline)`, `getRequiredFiles`, `handleFileConsumer`, `getPriority`) | `javap -p` |
| `ichor.aculiqvawctqin.wcxxnhzporcsgi` | mutable class-bytes holder (`resourcePath`, `byte[]`) | `javap -p` |

`[LOCAL]` **The shape is not `transform(String name, String transformedName, byte[] bytes)`.** That is
launchwrapper's `IClassTransformer`; Ichor's unit contract is `ClassNode`-based. A unit's patch
methods are ordinary methods discovered by reflection and annotated with Lunar's own annotation set
in `com.moonsworth.lunar.ichor.spwquykvtfghvw` (e.g. `eovileienemtnz` = inject with `int[] value`,
`min`, `max`, `id`, `onReturn`; `mczuwgwmlfzshi` = `@At`-like `Class value`, `available`, `on`;
`nosjoeetvqavnv` = boolean switches; `mvcfunlkxxhnxd` = shadow/smuggle/remove). `oyucqbscwycwgv`
pairs these with handlers such as `tizyhbwmbzukby` and sorts them via `llreopuazhzlifz`.

`[LOCAL]` ASM usage: **tree** (`org.objectweb.asm.tree.ClassNode/MethodNode/InsnList`) for all
transformers; **visitor** (`ClassReader`/`ClassWriter`/`ClassVisitor`) in the Mixin engine
(`eullmbjypngvyi$1`, `$zfyiydyjldelsh$1`) and in `tafavghktkkbqg.uuhbxwusscdnxr extends ClassWriter`.
Remapping uses `org.objectweb.asm.commons.Remapper` + `org.cadixdev.bombe` inheritance.

## 3. ASM transformer catalogue

`[LOCAL]` `mksjajrovaxcwz.loadIchor` is the only Lunar `srngpohlsyganr` registered by
`govuzevysmnwiq` (id `lunar`); it registers these units on `mpgvxiormjqlfa`:

| unit | stage | target match | patch (from bytecode) |
|---|---|---|---|
| `gqwdqjhazvgdtj.pyfuxaiyslhtqy` | FINAL | prefix `net/minecraft/client/` | rewrites `Math.random()D` -> `ThreadLocalRandom.current().nextDouble()`; rewrites `new java/util/Random` + `<init>()V` -> `new com.moonsworth.lunar.client.util.kwcspmpecjumuf` |
| `gqwdqjhazvgdtj.aoyiwoqayvvvwi` | INIT | prefix `com/moonsworth/` | for every call owned by `org/lwjgl/opengl/GL*`: pops its arguments (`POP`/`POP2`) and replaces the call with `throw new RuntimeException("Tried to use an opengl function despite no opengl context present!")` |
| `gqwdqjhazvgdtj.hlyiienpmojqtp` (x2) | OMNIMIXIN_PROCESSING | `com/moonsworth/` via `sapwodhunrgbwd` | descriptor/field/method mapping fixer over Lunar code; handles `Ref.MC_VERSION`, `MC.CURRENT`, `hasModule`, lambda deserialisation, `lunar.libDescriptorAliases`; platform switch `forge/optifine/optiforge/neoforge/fabric/vanilla` |
| `gqwdqjhazvgdtj.dntqhfbsogozcc` | POST_MIXIN | `org/lwjgl/nanovg/`, `org/lwjgl/util/tinyfd/`, `org/lwjgl/stb/`, `org/lwjgl/system/`, `org/lwjgl/util/opus/` | remaps `org/lwjgl/{BufferUtils,PointerBuffer,CLongBuffer}` -> `org/lwjgl/actually3/*`; clears `NanoVGGLConfig.configGL` and writes `NanoVGGLConfig.config(0L, new jqmkppkvemsciq())` (a `FunctionProvider`) |
| `gqwdqjhazvgdtj.kqjcunyzfrxxyf` | INIT | exact `com/google/gson/stream/JsonReader` | in `readEscapeCharacter`, on the `"Invalid escape sequence"` throw path, inserts `return this.buffer[this.pos - 1]` and removes the throw |
| `gqwdqjhazvgdtj.eullmbjypngvyi` | FINAL | Mixin output | post-Mixin repair/metadata pass (`Mixin`/`MixinMerged` annotations, synthetic-accessor renumbering: `[RefCheck] %d synthetic accessors another mod's patch renumbered were tolerated`) |
| `qgnojzxihvzndy.wyfgfnhsfyvkvi.cuenjxzrnlnzgs` | PRE_OPTIFINE_PATCH | OptiFine class set | pre-patch mapping/byte fixup |
| `qgnojzxihvzndy.wyfgfnhsfyvkvi.jmllnsaoyaebpf` | OPTIFINE_PATCH | `dtpttvpyvhmxjz.tyydpmjphotulb` | applies the OptiFine xdelta patches (`at.spardat.xma.xdelta.JarPatcher`); `shouldApply`, `tyydpmjphotulb`, `tsodycpkexdqgs(String, byte[], loader)` |
| `qgnojzxihvzndy.wyfgfnhsfyvkvi.vjyxhjuldtwpcx` | POST_OPTIFINE_PATCH | patched classes | post-patch mapping fixup (`Can't find mappings`) |
| `qgnojzxihvzndy.wyfgfnhsfyvkvi.nzidkvzzukjgps` | EXTERNAL_REMAP | prefix `com/moonsworth/` | external-name remap (`Can't find mappings`) |

`[INFERRED]` The GL guard is for environments where Lunar classes are linked before a GL context
exists (bake/prelaunch, or headless/server classloading); it is registered unconditionally at INIT.
The remaining `gqwdqjhazvgdtj` classes are helpers: `eullmbjypngvyi`'s records/visitors, the
`jqmkppkvemsciq` FunctionProvider, and `xmdysyfbegjgmt` (a Lunar utility interface).

## 4. Mixin usage

`[LOCAL]` The Mixin configs live in `legacy-...jar` (64 JSONs). Across them: **933 mixin entries**.
For 1.8 (`versions.min=v1_7`, `max=v1_12`) 55 configs are active and name **779 mixin classes**.
Every config read sets `priority: 100`, `mixinPriority: 200`, `compatibilityLevel: "JAVA_17"`,
`target: "CLIENT"`, `required: true`, `injectors.defaultRequire: 1`.

`[LOCAL]` Largest 1.8 configs: `mixins.lunar_lib-bridge-impl_legacy.json` (327 mixins, package
`com.moonsworth.lunar.dqzijtbjmcqnnv.vxwmnjvpojdyrf.utdoyijeinvghf.wskutwotsaqtsc`),
`mixins.legacy_lunar_combined.json` (107), `mixins.lunar_ext-optifine_legacy_optifine.json` (56),
`mixins.lunar_lib-core_legacy.json` (34), `mixins.lunar_event-render_legacy.json` (28),
`mixins.lunar_lib-render_legacy.json` (22), `mixins.lunar_feature-optimizations_legacy.json` (17).

`[LOCAL]` Most-targeted vanilla classes across the 779 (parsed from each mixin's `@Mixin` annotation):

| hits | target | hits | target |
|---:|---|---:|---|
| 31 | `net/minecraft/client/Minecraft` | 8 | `net/minecraft/entity/Entity` |
| 23 | `net/minecraft/client/renderer/EntityRenderer` | 8 | `net/minecraft/client/audio/SoundManager` |
| 19 | `net/minecraft/client/network/NetHandlerPlayClient` | 7 | `net/minecraft/client/renderer/RenderItem` |
| 14 | `net/minecraft/client/gui/GuiScreen` | 6 | `net/minecraft/client/entity/AbstractClientPlayer` |
| 12 | `net/minecraft/client/gui/GuiIngame` | 6 | `net/minecraft/client/renderer/entity/RendererLivingEntity` |
| 11 | `net/minecraft/client/renderer/RenderGlobal` | 6 | `net/minecraft/client/gui/FontRenderer` |
| 10 | `net/minecraft/client/entity/EntityPlayerSP` | 6 | `net/minecraft/client/renderer/texture/TextureMap` |
| 9 | `net/minecraft/client/renderer/entity/RenderLivingBase` | 9 | `net/minecraft/world/chunk/Chunk` |
| 9 | `net/minecraft/client/multiplayer/PlayerControllerMP` | 9 | `net/minecraft/world/World` |

Representative `@Mixin` examples `[LOCAL]`:
`core.legacy.mixin.xkosxomcacksjk` -> `net/minecraft/client/Minecraft` (injects in
`displayGuiScreen` at the `Minecraft.setIngameNotInFocus()V` call, shift AFTER, and references
`net/minecraft/client/settings/KeyBinding_v1_8`);
`lunar_lib-core_legacy.rajyvlxnperwez` -> `com/mojang/text2speech/Narrator`;
`lunar_ext-optifine_legacy_optifine.almbzzbtsxgvwv` -> `AbstractClientPlayer`;
`lunar_event-render_legacy.drvzreewcdckzm.exbummckekogmz` -> `EntityRenderer`.

`[LOCAL]` **Versioned target aliases**: mixins name classes like `..._v1_7`, `..._v1_8`, `_v1_12`
(e.g. `RenderPlayer_v1_7`, `KeyBinding_v1_8`). They do not exist on disk; `Ichor`'s mapping stage
(`OMNIMIXIN_PROCESSING`, `hlyiienpmojqtp`/`sapwodhunrgbwd`) rewrites them to the real class for the
running version. `[INFERRED]` This is Lunar's answer to multi-version Mixin sources.

`[LOCAL]` **Config plugin** `dogbhumbirxbig.tmdsibppaochox implements IMixinConfigPlugin` (abstract):
- `onLoad(String configName)` stores `mixinPackage = configName + "."`, reads the JSON resource named
  by its second constructor arg, and fills `Map<String,String>` from its `lunarRequirements` object.
- `shouldApplyMixin(String cfg, String mixinClass)` strips the package prefix, looks up the
  requirement (default = first constructor arg), and returns
  `tarlorrxqmglui.mooqvjunvutfad(requirement) && ubqpkzzdgylols(mixinClass)`.
- `ubqpkzzdgylols` parses the mixin class with ASM: missing class -> true; `@Pseudo` -> no target
  check; otherwise it extracts `@Mixin.value/targets` and returns false (with a log line) if a
  non-`net/minecraft`, non-`com/mojang` target is absent; it also validates MixinSquared
  `@TargetHandler(mixin=...)` targets.
No legacy 1.8 config sets a `plugin` key, so the plugin is not active on this profile.

`[LOCAL]` Lunar injects with both SpongePowered annotations and its own
`com.moonsworth.lunar.ichor.spwquykvtfghvw.eovileienemtnz` (opcode/int-id arrays such as
`1835204613`), which Ichor resolves against the mapping set.

## 5. OptiFine xdelta vs Ichor

`[LOCAL]` OptiFine is a separate Ichor module (`qgnojzxihvzndy`, provider id `optifine`) with four
transformers across four stages: `PRE_OPTIFINE_PATCH` -> `OPTIFINE_PATCH` (xdelta) ->
`POST_OPTIFINE_PATCH` -> `EXTERNAL_REMAP`. `ifnqijvxuoitad` has modes `NONE/NOTCH/SRG/PATCH` chosen by
`from(platform, forgePresent)`; `OptiFine_v1_8.jar` holds 2,100 `patch/` entries (1,050 xdelta +
1,050 md5) and 218 of the patches target vanilla classes (research 19/32).

`[INFERRED]` Because OptiFine patches run at stage 5 and Mixins at stages 18-20, every Lunar mixin
targets the **OptiFine-patched** shape, not vanilla. This is visible in the warnings in
`ichor-boot.log`: `Injection warning: LVT in net/minecraft/client/renderer/texture/TextureMap::
loadTextureAtlas(...) has incompatible changes ... Expected [I, Stitcher; ...] Found [I, Stitcher; I, I, I, I, I, ...]`
- the found LVT has extra locals from OptiFine's patch. Conflicts are resolved by Mixin's
`require`/`expect` counts and by the `lunar_ext-optifine` config set, which patches OptiFine's own
classes (56 mixins) after the xdelta has been applied.

## 6. What this means for `crates/ojbs-agent/src/transformer.rs`

`[LOCAL]` Ours today is constant-pool-only: `TransformRule { name, matches(ClassInfo), transform(&[u8]) }`,
`RuleRegistry` (64 rules), `StringConstantRule` (retarget/rewrite/append Utf8, re-parse before return),
`MethodEdit::find` (locates one `Code` attribute, no writer), hard caps (`MAX_CLASS_BYTES`,
`MAX_OUT_BYTES`, `MAX_TRANSFORMS_PER_CLASS = 4`), fail-closed `transform()` -> `None`, once-per-key
logging. The module docs already name the missing piece: body patches need lengths, branch offsets,
exception table, debug tables and `StackMapTable` handling.

Lunar/Ichor has, and we lack:

1. Instruction-level edit on a full ASM-tree IR (`InsnList.insert/remove/insertBefore`) instead of raw bytes.
2. Automatic `max_stack` / `max_locals` / `StackMapTable` recomputation (`ClassWriter` with frame computation and a real `getCommonSuperClass` over the game classloader).
3. Injection points: find a call/field/return/constant, with ordinal, shift BEFORE/AFTER, and slice bounds.
4. Redirects and wrappers: replace a call target, wrap a call (`WrapOperation`), redirect a field.
5. Local-variable awareness: capture locals at an injection point (`@Local`-style), modify args/vars.
6. A multi-stage pipeline with named stages and per-stage ordering instead of one flat registry.
7. Class-level remapping (ASM `Remapper`, Bombe inheritance) and version-alias resolution (`_v1_8` names).
8. Transformer-discovered handlers: reflection over annotated methods, priority ordering, `require`/`expect` counts.
9. Mixin integration and post-Mixin repair (merging Lunar metadata, synthetic accessors).
10. Offline bake + content-addressed cache (config hash + input hash) instead of transforming synchronously on every load.

`[INFERRED]` Ten-item roadmap, in dependency order: (1) adopt ASM tree as the in-memory form;
(2) implement a `ClassWriter` round-trip with computed frames and a classloader-backed hierarchy;
(3) add a method-body editor anchored on `MethodEdit`; (4) add injection-point matchers
(INVOKE/FIELD/RETURN/CONSTANT + ordinal + shift); (5) add redirect/wrap operations; (6) add local and
argument variable access; (7) replace the flat registry with ordered stages; (8) add annotation-driven
handler discovery with require/expect; (9) add remapping + version aliases; (10) add a content-addressed
bake cache keyed by config and input hashes. Keep the existing caps and fail-closed contract at every step.

## 7. Exact commands used

```powershell
# corpus already present
(Get-ChildItem "$env:TEMP\lunar-re" -Recurse -Filter *.class | Measure-Object).Count   # 19499

# locate Ichor: it is not in lunar.jar
$jar = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\jar.exe"
& $jar tf "$env:USERPROFILE\.lunarclient\offline\multiver\genesis-0.1.0-SNAPSHOT-all.jar" | Select-String 'ichor'

# extract the module jars to %TEMP%
New-Item -ItemType Directory -Force "$env:TEMP\lunar-genesis-all"; Push-Location "$env:TEMP\lunar-genesis-all"
& $jar xf "$env:USERPROFILE\.lunarclient\offline\multiver\genesis-0.1.0-SNAPSHOT-all.jar"; Pop-Location
# same for common-..., legacy-...-nomappings.jar and optifine-...jar

# class hierarchy / API
$javap = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\javap.exe"
& $javap -p -classpath "$env:TEMP\lunar-genesis-all" com.moonsworth.lunar.ichor.fjyljeclemkjiq
& $javap -p -c -classpath "$env:TEMP\lunar-re;$env:TEMP\lunar-genesis-all" `
    com.moonsworth.lunar.client.gqwdqjhazvgdtj.mksjajrovaxcwz   # registration list

# transformer bodies
& $javap -p -c -constants -classpath "$env:TEMP\lunar-re" `
    com.moonsworth.lunar.client.gqwdqjhazvgdtj.pyfuxaiyslhtqy
& $javap -p -c -constants -classpath "$env:TEMP\lunar-re" `
    com.moonsworth.lunar.client.gqwdqjhazvgdtj.dntqhfbsogozcc

# which lunar classes reference Ichor base types (binary constant-pool scan)
Get-ChildItem "$env:TEMP\lunar-re" -Recurse -Filter *.class |
  Select-String -Pattern 'lspkjfnqlckgoq' -List |
  ForEach-Object { $_.Path.Substring("$env:TEMP\lunar-re\".Length) -replace '\\','.' -replace '\.class$','' }

# mixin config statistics + targets (parse @Mixin annotations from javap -v)
$cfgs = Get-ChildItem "$env:TEMP\lunar-legacy-all" -Filter "mixins*.json"
# (full script inline in the session: gather package+mixins, batch javap -v, keep value=[class Lnet/minecraft/...])

# stage order
& $javap -p -classpath "$env:TEMP\lunar-genesis-all" com.moonsworth.lunar.hhiwqtlrnkghlk.tgsatnbfwjekep

# live logs
Get-Content "$env:USERPROFILE\.lunarclient\profiles\1.8\logs\ichor-boot.log" -TotalCount 140
Get-Content "$env:USERPROFILE\.lunarclient\profiles\1.8\logs\latest.log" -TotalCount 60
```
