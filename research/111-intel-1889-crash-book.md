# 111 - Minecraft 1.8.9 client crash catalogue (web-intel agent 9)

**Date:** 2026-12-18. **Scope:** the crash classes a 1.8.9 modded/hooked client actually hits -
OptiFine x Forge conflicts, Mixin failures, LWJGL/OpenGL faults, OOM, screen/tick NPEs, entity
render crashes, linkage errors from modded classes, security-manager/thread-priority issues, Java
version incompatibilities, duplicate ASM, resource packs, GL context loss - each with the exact
exception text, cause, fix, and an early-detection assertion for our client.

**Writes:** this file only. No `crates/`, no `java/`, no existing `research/*.md` was touched.

**Method.** Web search plus page/API reads (GitHub REST API for individual Mixin issues). No binary
was downloaded or executed this pass, so `%TEMP%\swarm\intel9\` stayed empty; every source was read
over HTTP. Baseline docs read first to avoid duplication: `32-optifine-runtime`, `100-intel-jvm-tuning`,
`101-intel-1889-modding`, `106-intel-bytecode-tooling`, `77-minecraft-hot-render-sites`.

**Tags.** `[WEB]` = read from the cited URL/page this sweep. `[DOC xx]` = already established in
research file xx (not re-verified here). `[LOCAL]` = read from this repo. `[INFERRED]` = deduction,
not directly observed. `no-data` = searched, nothing usable found.

**Signature IDs.** `C-nn` is one crash signature; `A-nn` is one early-detection assertion. The two
are cross-referenced so a classifier can map a real log line to a test we should own.

---

## 0. Headline

1. **The top three 1.8.9 crash engines are OptiFine class replacement, Mixin injection mismatch, and
   memory exhaustion - in that order by how often they appear in public reports.** OptiFine replaces
   game classes wholesale, so the failure surfaces in *another* mod's stack frame
   (`AbstractMethodError`, `NoSuchMethodError`, `NoClassDefFoundError`) rather than in OptiFine's own
   code. `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair (OptiFine section),
   https://forums.minecraftforge.net/topic/35674-forge-crashes-with-optifine/
2. **Most "Ticking screen" crashes are not mod bugs at all** - they are a vanilla NPE in the server
   list pinger (`OldServerPinger` -> Netty `Bootstrap.checkAddress`) on a null address, fired when the
   server list holds an entry with no resolved address or while an offline server is refreshed. `[WEB]`
   https://pastebin.com/WB14M5tM , https://github.com/GTNewHorizons/GT-New-Horizons-Modpack/issues/8757
3. **`1281`/`1282` are not out-of-memory.** `1281 = GL_INVALID_VALUE`, `1282 =
   GL_INVALID_OPERATION`; the OOM code is `1285 = GL_OUT_OF_MEMORY`. Public "1281: out of memory"
   reports are misreading the code. `[WEB]` https://www.minecraftforum.net/forums/support/java-edition-support/3048261-1281-out-of-memory-opengl
   (TheMasterCaver correction), https://errors.astroworldmc.com/crash-opengl-error
4. **Mojang's `jre-legacy` is 8u51, and 8u51 has two confirmed defects that show up in 1.8.9 logs:**
   the `invokedynamic`/`newInvokeSpecial` wrapping bug (JDK-8051045, fixed after 8u51) and an old CA
   store that fails PKIX validation against modern HTTPS endpoints. `[WEB]` https://bugs.openjdk.org/browse/JDK-8051045 ,
   https://forums.minecraftforge.net/topic/150565-outdated-version-of-jre-for-forge-189-causes-issues-via-accessing-trusted-sites
   `[DOC 100]` §4.1/§6 already records the 8u51 pin.
5. **Duplicate ASM/Mixin versions are the silent killer in a hooked client.** The failure is either
   `NoSuchMethodError` on an ASM class, `ClassNotFoundException: org.objectweb.asm.commons.ClassRemapper`,
   or two Mixin generations (`0.7.11` vs `0.8.x`) loading in one launch. `[WEB]`
   https://github.com/LXGaming/MixinBootstrap/issues/38 ,
   https://hypixel.net/threads/forge-mixins-builds-successfully-but-doesnt-show-imports.4737807
6. **Crash reports are classified by their `Description:` line**, which names the phase, not the
   culprit: `Initializing game`, `Ticking screen`, `Rendering screen`, `Rendering entity in world`,
   `Exception ticking world`, `Unexpected error`. The `-- Head --` stack plus the deepest `Caused by`
   is the real signature. `[WEB]` observed across every crash report cited in §3.
7. **No controlled 1.8.9 crash-frequency study exists** - counts here are qualitative from the public
   report corpus, not a measured distribution. `no-data`

---

## 1. Our stack baseline (what these crashes land on)

| Fact | Value | Evidence |
|---|---|---|
| Launcher Java pin | Java 8, `jre-legacy` = **8u51** (with 2025 cert refresh) | `[DOC 100]` §4.1; `crates/ojbs-launch/src/jre.rs:48` |
| Lunar-side Java | **Zulu 17.0.21.1** for 1.8.9 (Lunar migrated legacy versions to Java 17, 2023-05-08) | `[DOC 100]` §3 |
| OptiFine | **HD U M6_pre2**, build `20211101-204933` | `[DOC 32]`, `[DOC 101]` |
| Forge (Forge lane) | **11.15.1.2318** (2017-06-07, last for 1.8.9) | `[DOC 101]` §3 |
| LWJGL | **2.9.4** | `[DOC 32]` §1 |
| Mixin (Lunar parity) | **0.8.7** + MixinExtras | `[DOC 106]` §3.2, `[DOC 100]` §4.1 |
| Agent class transformer | our own, `crates/ojbs-agent/src/transformer.rs`; caps `MAX_RULES=64`, `MAX_CLASS_BYTES=64 MiB`, `MAX_TRANSFORMS_PER_CLASS=16`, `MAX_PATCHES_PER_METHOD=32`, `MAX_INSERT_BYTES=4096` | `[DOC 106]` §1 |

Reading `[INFERRED]`: a 1.8.9 client that hooks bytecode sits in the intersection of all these
failure engines at once - Mixin/ASM linkage, OptiFine's replaced classes, LWJGL2 fixed-function GL,
and a 2015-era JVM. The catalogue below is ordered by that intersection.

---

## 2. How to read one entry

```
### C-nn - <name>
- Exact text:   the literal exception / log line
- Path/classes: exact class + method + line as seen
- Cause:        one paragraph
- Fix:          what resolves it
- Detect:       A-nn - the assertion or test we add
- Tag:          [WEB] url / [INFERRED]
```

---

## 3. Crash families

### 3.1 OptiFine x Forge

#### C-01 - ModelRotation signature mismatch during model bake
- **Exact text:** `java.lang.AbstractMethodError: net.minecraft.client.resources.model.ModelRotation.apply(Lcom/google/common/base/Optional;)Lcom/google/common/base/Optional;`
- **Path/classes:** `net.minecraftforge.client.model.IPerspectiveAwareModel$MapWrapper.getTransforms(IPerspectiveAwareModel.java:52)` -> `ModelLoader$VanillaModelWrapper.bake(ModelLoader.java:455)` -> `ModelManager.func_110549_a(ModelManager.java:28)` -> `Minecraft.func_71384_a(Minecraft.java:478)`.
- **Cause:** OptiFine replaces `ModelRotation` with its own copy; Forge's model code was compiled against the vanilla/Forge shape, so the JVM finds the method but with a different descriptor.
- **Fix:** match OptiFine to the exact Forge build (M6_pre1+ is documented "compatible with Forge #1902"), or drop one of them for that profile.
- **Detect:** `A-05` - OptiFine/Forge build coherence preflight; `A-16` - patched-class shape hash.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/35674-forge-crashes-with-optifine/ (1.8.9, Forge 1674 + OptiFine G9)

#### C-02 - OptiFine GUI class missing from the replaced tree
- **Exact text:** `java.lang.NoClassDefFoundError: net/optifine/gui/GuiMessage` ... `Caused by: java.lang.NoClassDefFoundError: net/optifine/gui/GuiScreenOF` ... `Caused by: java.lang.ClassNotFoundException: net.optifine.gui.GuiScreenOF`
- **Path/classes:** `net.minecraftforge.fml.client.FMLClientHandler.detectOptifine(FMLClientHandler.java:277)` -> `FMLClientHandler.beginMinecraftLoading(FMLClientHandler.java:191)`.
- **Cause:** Forge probes for OptiFine GUI classes by reflection; the installed OptiFine jar is a different version (or a mismatched 1.8.x build) whose GUI package does not contain the class Forge expects. Classic symptom of "right MC version, wrong OptiFine build".
- **Fix:** install the OptiFine build built for 1.8.9 and the running Forge line; do not mix a 1.8.0 OptiFine into 1.8.9.
- **Detect:** `A-05`.
- **Tag:** `[WEB]` https://www.minecraftforum.net/forums/support/java-edition-support/3046785-minecraft-1-8-9-optifine-forge-crashing-startup

#### C-03 - TextureMap constructor changed by OptiFine/shader mod
- **Exact text:** `java.lang.NoSuchMethodError: net.minecraft.client.renderer.texture.TextureMap.<init>(Ljava/lang/String;Z)V`
- **Path/classes:** `net.minecraft.client.Minecraft.func_71384_a(Minecraft.java:467)`.
- **Cause:** OptiFine (or a standalone ShadersMod) changes `TextureMap`'s constructor; a mod compiled against the unmodified shape calls the old descriptor.
- **Fix:** use the OptiFine build that matches the mod's expected shader API; on 1.8.9, ShadersMod is merged into OptiFine so only OptiFine should be present.
- **Detect:** `A-16`.
- **Tag:** `[WEB]` https://www.reddit.com/r/Minecraft/comments/3y3qb8/can_someone_explain_why_shaders_optifine_are/ ; `[DOC 101]` §2.1 (ShadersMod merged into OptiFine on 1.8.8/1.8.9)

#### C-04 - OptiFine tweaker named but not on the classpath
- **Exact text:** `java.lang.ClassNotFoundException: optifine.OptiFineTweaker` (Forge lane: `optifine.OptiFineForgeTweaker`)
- **Path/classes:** `net.minecraft.launchwrapper.Launch.launch(Launch.java:135)`.
- **Cause:** `--tweakClass` or the manifest names OptiFine, but the OptiFine jar is absent from the classpath (or the version JSON was edited by hand).
- **Fix:** add the OptiFine library jar to the classpath, or remove the tweak argument.
- **Detect:** `A-05` - if tweak class configured, assert the class resource is loadable.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/110345-this-crash-may-be-caused-by-an-invalid-java-runtime-configuration ; `[DOC 32]` §6 (same failure documented locally)

#### C-05 - OptiFine patch application fails on the wrong game jar
- **Exact text:** `optifine.xdelta.PatchException: truncated source file, aborting` at `optifine.xdelta.GDiffPatcher.copy(GDiffPatcher.java:181)` -> `GDiffPatcher.runPatch(GDiffPatcher.java:130)` -> `GDiffPatcher.<init>(GDiffPatcher.java:67)` -> `optifine.OptiFineClassTransformer.getOptiFineResourcePatched(OptiFineClassTransformer.java:223)`
- **Cause:** the OptiFine build's baked xdelta patches were made against a different game jar than the one being launched (wrong OptiFine/MC pairing, or a modified game jar).
- **Fix:** exact MC + OptiFine version pair; unmodified game jar.
- **Detect:** `A-16` - assert the expected OptiFine build string and game-jar hash before launch.
- **Tag:** `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair (OptiFine incompatible Minecraft version example)

#### C-06 - NoSuchMethodError on a game method while OptiFine is installed
- **Exact text:** `Caused by: java.lang.NoSuchMethodError: 'net.minecraft.resources.ResourceLocation net.minecraft.resources.ResourceLocation.fromNamespaceAndPath(java.lang.String, java.lang.String)'` (modern example; on 1.8.9 the sibling is `ITransformation.rotate(Direction)Direction`)
- **Cause:** the calling mod expects a vanilla method that OptiFine's replaced class copy does not have. The `at` frame points at the innocent caller.
- **Fix:** remove OptiFine, update the caller, or pin the OptiFine build that keeps the method.
- **Detect:** `A-16`; `A-04` (offline transform harness would see the replaced shape).
- **Tag:** `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair ; https://forums.minecraftforge.net/topic/75742-server-host-always-get-nosuchmethod-with-any-mod-installed

### 3.2 Mixin

#### C-07 - `@Inject` target not found (`startGame`)
- **Exact text:** `org.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException: @Inject annotation on handler$init$zza000 could not find 'startGame'`
- **Path/classes:** `InjectionInfo.findMethods(InjectionInfo.java:337)` -> `MixinTargetContext.prepareInjections(MixinTargetContext.java:1025)` -> `MixinTransformer.transform(MixinTransformer.java:527)` -> `LaunchClassLoader.runTransformers(LaunchClassLoader.java:267)`.
- **Cause:** the mixin was written against MCP names (`startGame`) but the runtime has Notch/SRG names, or no refmap was loaded. Log line above it says `Mixing MixinMinecraft from mixins.Hyperium.json into ave`.
- **Fix:** load the refmap, or use the runtime names for the environment; on Forge 1.8.9 the runtime is SRG, on a vanilla launchwrapper it is Notch.
- **Detect:** `A-03`, `A-04`.
- **Tag:** `[WEB]` https://github.com/SpongePowered/Mixin/issues/237 (Mixin 0.6.4, target 1.8.9)

#### C-08 - `@Inject` target not found with refmap named
- **Exact text:** `InvalidInjectionException: @Inject annotation on handler$getSession$zze000 could not find any targets matching 'getSession' in the target class net.minecraft.client.Minecraft. Using refmap mixins.jtools.refmap.json`
- **Path/classes:** `InjectionInfo.findMethods(InjectionInfo.java:421)` -> `MixinTransformer.transformClassBytes(MixinTransformer.java:509)` -> `Proxy.transform(Proxy.java:72)`.
- **Cause:** descriptor mismatch (`getSession` returns `Session`, but the handler was declared against a different descriptor), or the refmap mapping is stale.
- **Fix:** match the full descriptor (`getSession()Lnet/minecraft/client/util/Session;`), regenerate the refmap.
- **Detect:** `A-03`, `A-04`.
- **Tag:** `[WEB]` https://github.com/SpongePowered/Mixin/issues/401

#### C-09 - Notch class name used in a SRG runtime
- **Exact text:** `InvalidInjectionException @ModifyVariable annotation on localvar$displayGuiScreen$zzc000 specifies a target class 'bib', which is not supported`
- **Cause:** handler targets `bib` (Notch name for `GuiScreen`) while Forge runs SRG names. Same family: `@Inject ... specifies a target class 'aow'`, `@Redirect ... target class 'buq'`.
- **Fix:** use SRG/MCP names in the target descriptor, or `remap = false` only for non-MC targets.
- **Detect:** `A-04`.
- **Tag:** `[WEB]` https://github.com/SpongePowered/Mixin/issues/258 (maintainer answer: "`bib` is a notch name but in forge the searge names are in use at runtime")

#### C-10 - Accessor finds no candidate field
- **Exact text:** `InvalidAccessorException: No candidates were found matching bd:Z in net/minecraft/entity/EntityLivingBase for mixins.uzi.json:entity.MixinEntityLivingBase->@Accessor[FIELD_GETTER]::getIsJumping()Z`
- **Cause:** obfuscated field name/descriptor changed or the accessor was written against another mapping set.
- **Fix:** regenerate against the runtime mappings; prefer SRG.
- **Detect:** `A-04`.
- **Tag:** `[WEB]` https://github.com/SpongePowered/Mixin/issues/258

#### C-11 - Critical injection failure (redirector found 0 candidates)
- **Exact text:** `org.spongepowered.asm.mixin.injection.throwables.InjectionError: Critical injection failure: Redirector redirectGetFancyWeather()Z in magnesium.mixins.json:features.options.MixinWorldRenderer failed injection check, (0/1) succeeded. Scanned 1 target(s). Using refmap magnesium.refmap.json`
- **Cause:** target method body changed (game version or another transformer), so the `@At` anchor no longer matches.
- **Fix:** owner named in the message is the mod to update; if two transform the same method, remove one.
- **Detect:** `A-04`; `A-03`.
- **Tag:** `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair ; https://jaakoby.github.io/fix/mixin-failure.html

#### C-12 - Two mixins inject into the same target at the same priority
- **Exact text:** `InvalidInjectionException @At("INVOKE") on net/minecraft/client/entity/EntityPlayerSP::redirect$redirectOnUpdateWalkingPlayer$zcj000 with priority 1000 cannot inject into net/minecraft/client/entity/EntityPlayerSP::func_175161_p()V merged by net.ccbluex.liquidbounce.injection.forge.mixins.entity.MixinEntityPlayerSP with priority 1000`
- **Cause:** two mods (here ViaForge and LiquidBounce) transform the same method at the same priority; the second cannot find its anchor after the first merged.
- **Fix:** change one mod's `priority`, or disable one; or patch the second mod's target.
- **Detect:** `A-04` with a duplicate-target report (mixins.json target method set intersection).
- **Tag:** `[WEB]` https://forum.liquidbounce.net/topic/2928/cannot-run-viaforge-with-liquidbounce (1.8.9, Forge latest)

#### C-13 - Mixin APPLY failure surfaces as NoClassDefFoundError of the target
- **Exact text:** `MixinApplyError: Mixin [mixins.mkmod.json:MixinGuiMultiplayer] from phase [DEFAULT] in config [mixins.mkmod.json] FAILED during APPLY` ... `Caused by: InvalidInjectionException: @Inject annotation on handler$initGui$zza000 could not find 'initGui'` ... and the top line `java.lang.NoClassDefFoundError: net/minecraft/client/gui/GuiMultiplayer`
- **Path/classes:** `MixinTransformer.transform(MixinTransformer.java:604)` -> `LaunchClassLoader.runTransformers(LaunchClassLoader.java:279)` -> `Minecraft.func_71384_a(Minecraft.java:505)`.
- **Cause:** a transform error in a mixin for class X is reported as "class X could not be loaded" at the caller. The real cause is always the deepest `Caused by`.
- **Fix:** fix the mixin; do not chase the `NoClassDefFoundError` class.
- **Detect:** `A-17` (deepest-cause extraction); `A-04`.
- **Tag:** `[WEB]` https://forums.spongepowered.org/t/mixin-error-cant-find-inject-method/25057 (1.8.9 Forge)

#### C-14 - Two Mixin generations in one launch
- **Exact text:** `NoSuchMethodError` / `ClassCastException` from `org.spongepowered.asm.*` during `MixinBootstrap.init`, or the report `Durability101 loading in Mixin v0.7.11 but VanillaFix requires Mixin v0.8+`
- **Cause:** one mod bundles Mixin 0.7.11, another needs 0.8.x; the older one wins classpath order.
- **Fix:** MixinCompat/MixinBootstrap so the newest Mixin loads first; or remove one mod.
- **Detect:** `A-02` - exactly one `org/spongepowered/asm/launch/MixinBootstrap` resource, and its version string must match the declared Mixin version.
- **Tag:** `[WEB]` https://github.com/LXGaming/MixinBootstrap/issues/38

#### C-15 - Mixin remapper reflection fails during bootstrap
- **Exact text:** `at org.spongepowered.asm.launch.platform.MixinPlatformAgentFML.injectRemapper(MixinPlatformAgentFML.java:303)` -> `MixinPlatformManager.inject(MixinPlatformManager.java:196)` -> `MixinBootstrap.inject(MixinBootstrap.java:189)` -> `MixinTweaker.injectIntoClassLoader(MixinTweaker.java:62)` -> `Launch.launch(Launch.java:115)`
- **Observed context:** Java 8u51, Forge 1.8.9, a 1.20.4 mod left in `mods/`.
- **Cause:** the remapper reflection path breaks on a mismatched mod/runtime combination; the final `at` chain is the only reliable pointer.
- **Fix:** remove mods from the wrong game version; match Mixin/Forge versions.
- **Detect:** `A-19`, `A-02`.
- **Tag:** `[WEB]` https://www.minecraftforum.net/forums/support/java-edition-support/3207771-forge-1-8-9-class_not_found-error

#### C-16 - Implicit local-variable discriminator ambiguity
- **Exact text:** `InvalidImplicitDiscriminatorException: ... Found 2 candidate variables, but exactly 1 is required`
- **Cause:** `@ModifyVariable` bound a local by type only and two locals share that type.
- **Fix:** name the local explicitly (ordinal or `@Local`).
- **Detect:** `A-04`.
- **Tag:** `[WEB]` https://crash.9minecraft.net/e/mixin-invalid-implicit-discriminator

#### C-17 - Applied mixin produces unverifiable bytecode
- **Exact text:** `java.lang.VerifyError: Bad type on operand stack` ... `Location: Config.checkGlError(Ljava/lang/String;)V @102: invokevirtual`
- **Also seen 1.8.9:** `VerifyError: Bad type on operand stack` at `net/minecraftforge/client/GuiIngameForge.renderChat(II)V @1: getfield`; `VerifyError: Operand stack underflow`; `VerifyError: Expecting a stackmap frame at branch target 8`.
- **Cause:** the injected bytecode leaves the stack inconsistent or the StackMapTable is stale after insertion. In the `Config.checkGlError` case the class is OptiFine's.
- **Fix:** recompute frames (`COMPUTE_FRAMES`) and max stack/locals after every edit; verify the output before loading.
- **Detect:** `A-18` - run transformer output through an independent verifier in tests (`ristretto_classfile::verify`, `[DOC 106]` §7.1).
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/70757-forge-189-error-the-game-crashed-whilst-initializing-game-error-javalangverifyerror-bad-type-on-operand-stack ; https://forums.minecraftforge.net/topic/104302-the-game-crashed-whilst-initializing-game-error-javalangverifyerror-operand-stack-underflow

### 3.3 LWJGL / OpenGL

#### C-18 - No usable pixel format (GL context creation failed)
- **Exact text:** `org.lwjgl.LWJGLException: Pixel format not accelerated` at `org.lwjgl.opengl.WindowsPeerInfo.nChoosePixelFormat(Native Method)`; the crash report then prints `OpenGL: ~~ERROR~~ RuntimeException: No OpenGL context found in the current thread.`
- **Cause:** no hardware-accelerated OpenGL pixel format - usually a missing/broken GPU driver, a remote-desktop/VM session, or an Intel driver that dropped legacy OpenGL support.
- **Fix:** install the vendor driver (clean install), force the discrete GPU for `javaw.exe`, avoid RDP/headless sessions.
- **Detect:** `A-06` - probe `Display.getPixelFormat()`/`GLContext` at startup and report a clear message before the game renders anything.
- **Tag:** `[WEB]` https://learn.microsoft.com/en-us/answers/questions/2794933/minecraft-error-1-8-9-pixel-format-not-accelerated

#### C-19 - No current GL context on the calling thread
- **Exact text:** `java.lang.RuntimeException: No OpenGL context found in the current thread.` at `org.lwjgl.opengl.GLContext.getCapabilities(GLContext.java:124)`
- **Path/classes:** often `GL11.glGetError(GL11.java:1299)` -> `ave.b(SourceFile:832)` in 1.8.9 crash reports.
- **Cause:** a GL call (or a `glGetError` check) from a thread with no current context - a mod render thread, an async chunk builder, or a hook running before the context is made current.
- **Fix:** make the context current on that thread, or do not call GL from it. Our hooks must only touch GL on the render thread.
- **Detect:** `A-06`, `A-07`.
- **Tag:** `[WEB]` https://hypixel.net/threads/minecraft-crash.2539241 ; https://gaming.stackexchange.com/questions/379944/1-8-9-is-crashing

#### C-20 - GL function not available in this context
- **Exact text:** `java.lang.IllegalStateException: Function is not supported` at `org.lwjgl.BufferChecks.checkFunctionAddress(BufferChecks.java:64)` (or `:58`)
- **Path/classes:** e.g. `GL11.glMatrixMode(GL11.java:2065)`.
- **Cause:** a rendering mod calls a GL entry point the driver/context does not expose (old Intel driver, software GL, shader mod path on unsupported hardware).
- **Fix:** update driver; disable the mod feature; verify `GLContext.getCapabilities()` flags before calling.
- **Detect:** `A-07` - capability-check every non-core GL call we make.
- **Tag:** `[WEB]` https://www.reddit.com/r/Minecraft/comments/ffy4i/please_help_decipher_my_minecraft_crash ; https://bugs.mojang.com/browse/MC-30370

#### C-21 - Display mode switch fails (fullscreen / alt-tab)
- **Exact text:** `Couldn't toggle fullscreen` / `org.lwjgl.LWJGLException: Failed to set display mode (-2).` at `org.lwjgl.opengl.WindowsDisplay.nSwitchDisplayMode(Native Method)` -> `WindowsDisplay.switchDisplayMode` -> `Display.setFullscreen`
- **Cause:** the requested display mode is not supported by the output (multi-monitor, refresh rate, odd resolution), or another fullscreen app owns the display.
- **Fix:** run windowed, pick a native resolution/refresh rate, or use borderless instead of exclusive fullscreen. Our helper's `Display.setFullscreen(true)` path ([DOC 100] §2.5) is exactly this call.
- **Detect:** `A-06` - enumerate `Display.getAvailableDisplayModes()` and only request a mode in that list.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/70998-it-looks-like-you-are-using-an-unsupported-modified-version-of-the-game ; https://www.minecraftforum.net/forums/support/java-edition-support/2935232-crash-playing-older-version-1-8-9

#### C-22 - GL error spam (1281 / 1282)
- **Exact text:**
  ```
  ########## GL ERROR ##########
  @ Pre render
  1281: Invalid value
  ```
  or `OpenGL API ERROR: 1282 (GL_INVALID_OPERATION error generated. <program> has not been linked, or is not a program object.)`
  or `OpenGL API ERROR: 1281 (GL_INVALID_VALUE error generated. Invalid offset and/or size.)`
- **Cause:** invalid enum/value passed (1281), operation illegal in current state (1282), usually from an outdated/buggy OptiFine, shader, or a mod issuing GL calls in the wrong order. Often cosmetic-only spam; can black-screen when the invalid op is a program/buffer bind.
- **Fix:** drop/rotate the offending mod or shader; disable "Show GL Errors" in OptiFine once identified; fix the call site.
- **Detect:** `A-07` - symbolic-name drain with per-name dedupe and a one-shot stack capture of the first frame that produced it.
- **Tag:** `[WEB]` https://hypixel.net/threads/opengl-error-1282-not-using-shaders-1-8-9.3706027 ; https://www.reddit.com/r/Minecraft/comments/mowaec/my_minecraft_keeps_crashing_with_exit_code_0/ ; https://github.com/sp614x/optifine/issues/1950

#### C-23 - Driver/OpenAL native crash (hs_err, non-Java exit)
- **Exact text:** `# EXCEPTION_ACCESS_VIOLATION (0xc0000005)` ... `Problematic frame: # C [OpenAL64.dll+0x11066]`; process exit code `-1073740791`
- **Cause:** native fault in the audio/GL driver, not Java. Public thread attributes the exit code to an Nvidia driver install, and the OpenAL frame to a known LWJGL2/OpenAL bug on older versions.
- **Fix:** clean driver install, update/rollback audio drivers; do not chase Java stack traces.
- **Detect:** `A-22` - launcher maps the exit code and prints "native crash, check driver; hs_err file is ...", never a Java stack hint.
- **Tag:** `[WEB]` https://www.minecraftforum.net/forums/support/java-edition-support/3048261-1281-out-of-memory-opengl ; exit-code hex conversion `[INFERRED]` (`-1073740791` = `0xC0000409` as unsigned 32-bit)

### 3.4 Out of memory

#### C-24 - Heap exhaustion
- **Exact text:** `java.lang.OutOfMemoryError: Java heap space` (often `Exception in thread "Client thread"`).
- **Cause:** mods/resource packs/shader packs exceed `-Xmx`; a leaked chunk cache; a render allocation loop.
- **Fix:** raise `-Xmx` within system limits, remove mods/packs, look for a leak. Our default is Lunar's `allocatedMemory` or 2 GB `[DOC 100]` §2.4.
- **Detect:** `A-08` - `MemoryMXBean` heap headroom check at mod-load and world-load boundaries.
- **Tag:** `[WEB]` https://pastebin.com/0tY3PbhT ; https://docs.llaun.ch/en/troubleshooting/self-repair (OOM section)

#### C-25 - GC overhead limit exceeded during model bake
- **Exact text:** `java.lang.OutOfMemoryError: GC overhead limit exceeded` at `net.minecraftforge.client.model.pipeline.UnpackedBakedQuad$Builder` -> `ItemLayerModel.bake(ItemLayerModel.java:95)` -> `ModelLoader.func_177570_a(ModelLoader.java:144)`.
- **Cause:** the heap is full and the JVM spends >98% of time in GC reclaiming almost nothing - often a 144-mod 1.8.9 pack baking item models with 3 GB.
- **Fix:** more heap, fewer models/mods; the reporter's fix was restoring the `-XX:+UseConcMarkSweepGC` argument they had deleted.
- **Detect:** `A-08`; `A-22` (exit code 1 with OOM in log -> clear message).
- **Tag:** `[WEB]` https://www.minecraftforum.net/forums/support/java-edition-support/2637187-gc-overhaul-limit-exceeded-in-1-8-9-modpack-launch

#### C-26 - Metaspace exhaustion
- **Exact text:** `java.lang.OutOfMemoryError: Metaspace` (or `Compressed class space`).
- **Cause:** class metadata, not heap - large mod counts, hot-reload/classloader leaks, or a low `-XX:MaxMetaspaceSize`. Raising `-Xmx` does nothing.
- **Fix:** `-XX:MaxMetaspaceSize=512m` (or higher), update loader, remove class-redefining mods.
- **Detect:** `A-08` - check `MemoryPoolMXBean` named `Metaspace` and `Compressed Class Space`, warn at 80%.
- **Tag:** `[WEB]` https://nodecraft.com/support/games/minecraft/troubleshooting/diagnosing-outofmemoryerrors-for-minecraft ; https://www.craftmc.net/minecraft-crash-fix/outofmemory-metaspace

#### C-27 - Direct buffer exhaustion
- **Exact text:** `net.minecraftforge.fml.common.LoaderException: java.lang.OutOfMemoryError: Direct buffer memory` ... `Caused by: java.lang.OutOfMemoryError: Direct buffer memory` at `java.nio.Bits.reserveMemory` -> `ByteBuffer.allocateDirect` -> `net.minecraft.client.renderer.GLAllocation.createDirectByteBuffer(SourceFile:37)` -> `WorldRenderer.<init>(VertexBuffer.java:76)` -> `RegionRenderCacheBuilder.<init>(SourceFile:18)` -> `ChunkRenderDispatcher.<init>(ChunkRenderDispatcher.java:80)`.
- **Cause:** direct (off-heap) buffers exhausted - the chunk render dispatcher allocates N direct buffers per thread; a schematic/mod renderer or too many worker threads multiplies it; `-XX:MaxDirectMemorySize` may cap it.
- **Fix:** raise or unset `-XX:MaxDirectMemorySize`, reduce chunk builder threads, remove the offending renderer mod.
- **Detect:** `A-09` - track direct pool usage via `BufferPoolMXBean` named `direct`; warn before allocating a new render cache.
- **Tag:** `[WEB]` https://www.minecraftforum.net/forums/support/java-edition-support/3155890-crash-report-in-modded-1-8-9

#### C-28 - The VM cannot reserve the heap at all
- **Exact text:** `Error occurred during initialization of VM` / `Could not reserve enough space for 1048576KB object heap`
- **Cause:** `-Xmx` larger than free memory, 32-bit Java, or a too-small paging file.
- **Fix:** lower `-Xmx`, use 64-bit Java, fix the paging file.
- **Detect:** `A-08` at launcher level - clamp requested `-Xmx` to detected free physical memory and warn.
- **Tag:** `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair

### 3.5 Screen and tick NPEs

#### C-29 - "Ticking screen" from the server-list pinger (the most common one)
- **Exact text:**
  ```
  Description: Ticking screen
  java.lang.NullPointerException: Ticking screen
  at io.netty.bootstrap.Bootstrap.checkAddress(Bootstrap.java:255)
  at io.netty.bootstrap.Bootstrap.doConnect(Bootstrap.java:146)
  at io.netty.bootstrap.Bootstrap.connect(Bootstrap.java:128)
  at net.minecraft.client.network.OldServerPinger.func_147225_b(OldServerPinger.java:275)
  at net.minecraft.client.network.OldServerPinger$1.func_147231_a(OldServerPinger.java:173)
  at net.minecraft.network.NetworkManager.func_179293_l(NetworkManager.java:453)
  at net.minecraft.client.network.OldServerPinger.func_147223_a(OldServerPinger.java:295)
  at net.minecraft.client.gui.GuiMultiplayer.func_73876_c(GuiMultiplayer.java:108)
  at net.minecraft.client.Minecraft.func_71407_l(Minecraft.java:1694)
  ```
- **Cause:** pinging a server entry whose address is null/unresolved (offline server, malformed entry), or a launcher-provided Netty build mismatch. Vanilla bug, not a mod bug. A 1.7.10 GTNH thread reports the same and calls it "vanilla crash caused by bad packets"; another notes the code does not exist in 1.7.10's Netty 4.0.10.
- **Fix:** delete the bad server entry from `servers.dat`, or clear the list; or patch Netty. Note: the crash can fire on *refresh* while an offline server is listed.
- **Detect:** `A-11` - guard `GuiMultiplayer.func_73876_c` via a hook that null-checks the server entry address; and `A-17`.
- **Tag:** `[WEB]` https://pastebin.com/WB14M5tM (1.8.9, OptiFine L5, 8u51) ; https://github.com/GTNewHorizons/GT-New-Horizons-Modpack/issues/8757 ; https://forums.minecraftforge.net/topic/31121-18-forge-crash-by-raytheawesomeguy/

#### C-30 - "Ticking screen" IndexOutOfBounds in the server list
- **Exact text:** `Description: Ticking screen` / `java.lang.IndexOutOfBoundsException: 18496` at `java.nio.DirectIntBufferU.get(DirectIntBufferU.java:253)`
- **Cause:** buffer overrun in the server-list icon/ping path (n large index). Different root cause, same `Description`.
- **Fix:** clear `servers.dat`, reduce/refresh the list.
- **Detect:** `A-17` distinguishes by deepest `Caused by` (here `IndexOutOfBoundsException` vs C-29's `NullPointerException`).
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/59030-help-with-189-forge-keeps-crashing/

#### C-31 - "Rendering screen" NPE in item tooltip
- **Exact text:** `Description: Rendering screen` / `java.lang.NullPointerException: Rendering screen` at `net.minecraft.item.ItemStack.func_82840_a(ItemStack.java:786)` -> `net.minecraft.client.gui.GuiScreen.func_146285_a(GuiScreen.java:136)`
- **Cause:** a null field inside an ItemStack's NBT/tag while a tooltip is built (mod item with missing registry name or null damageable data).
- **Fix:** fix the mod item/NBT; remove the item.
- **Detect:** `A-11` - defensive tooltip wrapper.
- **Tag:** `[WEB]` https://pastebin.com/5mLUcunG

#### C-32 - "Rendering screen" NPE in the resource-pack GUI
- **Exact text:** `Description: Rendering screen` / `java.lang.NullPointerException: Rendering screen` at `bnm$a.f(SourceFile:313)` -> `azr.a(SourceFile:21)` -> `azp.a(SourceFile:46)` -> `awd.a(SourceFile:25)`
- **Cause:** vanilla bug when opening the Resource Packs GUI in some states (tracked as MC-96507).
- **Fix:** update/patch; avoid the GUI.
- **Detect:** `A-12` - validate pack list before showing the GUI.
- **Tag:** `[WEB]` https://mojira.dev/MC-96507

#### C-33 - "Exception ticking world"
- **Exact text:** `Description: Exception ticking world` / `java.lang.NullPointerException: Exception ticking world` at `net.minecraft.nbt.NBTTagCompound.func_74737_b(NBTTagCompound.java:361)`; siblings: `TileEntity.func_85027_a(TileEntity.java:269)`, `WorldEntitySpawner.func_77192_a(WorldEntitySpawner.java:229)`, `Chunk.func_76592_a(Chunk.java:702)`
- **Cause:** a mod block/tile entity/spawner returns null where vanilla expects an object; often a broken tile-entity NBT or a mob without a spawn entry.
- **Fix:** identify the mod entity/block from the `at` frames; remove/update it; restore a backup if the chunk is corrupt.
- **Detect:** `A-11` (tick guard with owning-mod attribution), `A-17`.
- **Tag:** `https://gist.github.com/JoeSchmo2840/edca7b1a191015f80039` ; `https://gist.github.com/agaricusb/5687403` ; `https://www.reddit.com/r/FeedTheBeastCrashes/comments/djtcwf/` `[WEB]`

### 3.6 Entity render crashes

#### C-34 - "Rendering entity in world" NPE in the living renderer
- **Exact text:** `Description: Rendering entity in world` / `java.lang.NullPointerException: Rendering entity in world` at `net.minecraft.client.renderer.entity.RendererLivingEntity.canRenderName(RendererLivingEntity.java:590)`
- **Cause:** entity has no renderer, or the renderer expects fields the entity never set (null bounding box / null skin / null team).
- **Fix:** register the renderer for the entity class (`RenderingRegistry.registerEntityRenderingHandler`), or fix the entity's init.
- **Detect:** `A-10` - registry completeness: every registered `Entity` class must have a renderer, asserted at startup and in a unit test.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/41904-189-forge-entity-spawn-and-game-crash

#### C-35 - "Rendering entity in world" NPE in a projectile renderer
- **Exact text:** `java.lang.NullPointerException: Rendering entity in world` at `net.minecraft.client.renderer.entity.RenderFireball.func_76986_a(SourceFile:36)`
- **Cause:** fireball's owner/position null.
- **Fix:** fix owner assignment; register correct renderer.
- **Detect:** `A-10`.
- **Tag:** `[WEB]` https://gist.github.com/kreezxil/060d1270dd760e1b11cb

#### C-36 - "Rendering entity in world" NPE in the render manager
- **Exact text:** `java.lang.NullPointerException: Rendering entity in world` at `net.minecraft.client.renderer.entity.RenderManager.doRenderEntity(RenderManager.java:380)`
- **Cause:** renderer returned null / entity list contained a null element.
- **Fix:** never add null entities to the world; validate the entity list.
- **Detect:** `A-10`.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/43431-entity-not-rendering-189

### 3.7 Linkage errors from modded classes

#### C-37 - Tweaker cast to IFMLLoadingPlugin
- **Exact text:** `java.lang.ClassCastException: net.reflxction.commandaliaser.launch.AliaserTweaker cannot be cast to net.minecraftforge.fml.relauncher.IFMLLoadingPlugin`
- **Cause:** a mod declares a tweaker class where Forge expects a loading plugin (manifest `FMLCorePlugin` vs `TweakClass` swapped).
- **Fix:** correct the manifest attributes; fix the mod.
- **Detect:** `A-19` - read every mod jar's manifest and validate that `FMLCorePlugin` classes implement `IFMLLoadingPlugin` and `TweakClass` classes implement `ITweaker`.
- **Tag:** `[WEB]` https://hypixel.net/threads/forge-1-8-9-commandaliaser.1875145/post-15114046

#### C-38 - Minecraft cast to Executor
- **Exact text:** `java.lang.ClassCastException: net.minecraft.client.Minecraft cannot be cast to java.util.concurrent.Executor`
- **Cause:** a coremod/mixin assumed `Minecraft` implements an interface it does not in this version, or a callback signature mismatch.
- **Fix:** fix the mod's target signature.
- **Detect:** `A-04` (transform dry-run) would fail at apply time, before the cast.
- **Tag:** `[WEB]` https://minecraft-inside.ru/forum/topic/221267-

#### C-39 - launchwrapper on Java 9+
- **Exact text:** `java.lang.ClassCastException: class jdk.internal.loader.ClassLoaders$AppClassLoader cannot be cast to class java.net.URLClassLoader (jdk.internal.loader.ClassLoaders$AppClassLoader and java.net.URLClassLoader are in module java.base of loader 'bootstrap')` at `net.minecraft.launchwrapper.Launch.<init>(Launch.java:33)` -> `Launch.main(Launch.java:27)`
- **Cause:** launchwrapper expects `URLClassLoader` as the system loader; Java 9+ uses the module-aware `AppClassLoader`.
- **Fix:** run Java 8, or apply a module compatibility patch (`lwjgl3ify-1.8.9` / Lazarus, `[DOC 100]` §4.1).
- **Detect:** `A-20` - assert `Launch.classLoader` is `LaunchClassLoader` and the system loader is `URLClassLoader` before launching.
- **Tag:** `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair (Old game version on newer Java)

#### C-40 - Duplicate method in a transformed class
- **Exact text:** `java.lang.ClassFormatError: Duplicate method name&signature in class file` (1.8.9 chunk-provider crash)
- **Cause:** two transformers (or a double-applied patch) insert the same method twice.
- **Fix:** ensure each patch applies once; check for two copies of the same mod/coremod.
- **Detect:** `A-01`, `A-18`.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/36195-189-crash-with-chunk-provider

#### C-41 - Duplicate mods
- **Exact text:** `[Client thread/FATAL] [FML]: Found a duplicate mod grapplemod at [mods\grapplemod_1.11.2_v10.jar, mods\Grappling-Hook-Mod-v13-for-1.12.2.jar]` ... `net.minecraftforge.fml.common.DuplicateModsFoundException`
- **Cause:** two jars of the same mod id in `mods/`.
- **Fix:** remove the wrong one.
- **Detect:** `A-19` - scan mod jars for `mcmod.info`/`MANIFEST` mod id and fail on duplicates before FML does.
- **Tag:** `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair

#### C-42 - `NoClassDefFoundError: Could not initialize class ...`
- **Exact text:** `java.lang.NoClassDefFoundError: Could not initialize class <class>` (second access after a static initializer threw)
- **Cause:** the first failure (`ExceptionInInitializerError`) was swallowed; the second access reports only "could not initialize".
- **Fix:** find the *first* exception in the log, not this one.
- **Detect:** `A-17` - deepest/first cause extraction, not last.
- **Tag:** `[INFERRED]` (standard JVM semantics; observed pattern in `[WEB]` https://gist.github.com/Keksuccino/6ff29f317962e7ac025bb386fe9119d8)

#### C-43 - VerifyError from a mod's own class
- **Exact text:** `java.lang.VerifyError: class com.ldtteam.structures.client.BlueprintBlockAccess overrides final method` / `VerifyError: Expecting a stackmap frame at branch target 8`
- **Cause:** the mod was compiled against a different library version (final method changed) or its bytecode is invalid for this JVM's verifier.
- **Fix:** update the mod; run the older Java 8 verifier-compatible build (`-XX:-UseSplitVerifier` does NOT exist on Java 8, so the fix is the mod, not a flag).
- **Detect:** `A-18` on mod class load (verify in a test).
- **Tag:** `[WEB]` https://gist.github.com/Fishreeee/ea74aa0c167fec8b88a5219d35a164c9 ; https://github.com/tom5454/CustomPlayerModels/files/11066115/crash-2023-03-24_20.41.09-client.txt

### 3.8 Security manager, thread priority, and JVM permissions

#### C-44 - FML cannot install its security manager
- **Exact text:** `java.lang.RuntimeException: FML was unable to install the security manager. The game will not start` ... `Caused by: java.lang.SecurityException: Cannot replace the FML security manager` at `net.minecraftforge.fml.relauncher.FMLSecurityManager.checkPermission(FMLSecurityManager.java:35)` -> `java.lang.System.setSecurityManager0(System.java:300)` -> `cpw.mods.fml.common.launcher.FMLTweaker.<init>(FMLTweaker.java:35)`
- **Cause:** something already installed a security manager before FML, or a mix of Forge versions (the example loads a 1.7.10 universal jar in a 1.8.9 runtime).
- **Fix:** remove the mismatched Forge/mod jar; never install a second SM ourselves.
- **Detect:** `A-14` - at helper startup, if `System.getSecurityManager()` is non-null, record its class and never call `System.setSecurityManager`.
- **Tag:** `[WEB]` https://bugs.mojang.com/browse/MCL-4440 ; https://forums.minecraftforge.net/topic/39873-crash-again

#### C-45 - Blocked `System.exit` (`ExitTrappedException`)
- **Exact text:** `net.minecraftforge.fml.relauncher.FMLSecurityManager$ExitTrappedException` at `FMLSecurityManager.checkPermission(FMLSecurityManager.java:30)` -> `java.lang.SecurityManager.checkExit(SecurityManager.java:761)` -> `java.lang.Runtime.exit(Runtime.java:107)` -> `java.lang.System.exit(System.java:973)`
- **Cause:** code called `System.exit`/`Runtime.exit`; FML traps it on purpose.
- **Fix:** find the caller (`at` frames below the trap) and stop it exiting; never call `System.exit` from a hook/helper.
- **Detect:** `A-14` - static check that our helper/agent code contains no `System.exit` call site; runtime guard wraps `shutdown` paths.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/114832-crashing-minecraft ; https://github.com/MinecraftForge/FML/issues/448

#### C-46 - Reflection permission denied after a Java 8 update
- **Exact text:** `java.security.AccessControlException: access denied ("java.lang.reflect.ReflectPermission" "suppressAccessChecks")`
- **Cause:** 8u25 -> 8u31 (example) tightened the default security policy for a codebase that relied on `setAccessible`; the stack shows `AccessibleObject.setAccessible(AccessibleObject.java:95)`.
- **Fix:** grant the permission in the policy, or avoid `setAccessible` on that path; newer 8u builds behave differently again.
- **Detect:** `A-13` - on 8u51, log the exact build and run a one-shot `setAccessible` self-test on a private field of our own class; if denied, disable the feature that needs it.
- **Tag:** `[WEB]` https://stackoverflow.com/questions/53618336/java-security-issue-after-update-from-1-8-0-25-to-1-8-0-31

#### C-46b - Property/temp-file denial (legacy example)
- **Exact text:** `java.security.AccessControlException: access denied (java.util.PropertyPermission user.home read)` ... `java.lang.SecurityException: Unable to create temporary file`
- **Cause:** the applet/SM context lacked property read and temp-file creation.
- **Fix:** grant `user.home` read and temp-file perms; or run outside the SM.
- **Detect:** `A-14`.
- **Tag:** `[WEB]` https://www.minecraftforum.net/forums/archive/legacy-support/1736566-game-crash-after-electrical-failur (legacy version; mechanism is version-independent)

#### C-47 - Thread priority under `ThreadPriorityPolicy`
- **Exact text (JVM warning, not an exception):** `VM warning: -XX:ThreadPriorityPolicy=1 may require system level permission, e.g., being the root user. If the necessary permission is not possessed, changes to priority will be silently ignored.`
- **Cause:** policy 1 maps the full Java priority range to native priorities; on Linux it needs root/CAP_SYS_NICE. On Windows priorities are honoured and the mapping changes (`[DOC 100]` §9: priority 10/11 -> `TIME_CRITICAL` under policy 1).
- **Fix:** leave the default `0` on clients unless A/B testing; do not set priority on the render thread.
- **Detect:** `A-15` - if `ThreadPriorityPolicy` is set, log the mapping table; assert our code never calls `Thread.setPriority` outside a named worker.
- **Tag:** `[WEB]` https://spigotmc.org/threads/running-java-17-on-a-1-16-5-server.574385 ; `[DOC 100]` §9

#### C-48 - Security manager on Java 18+
- **Exact text:** `java.lang.UnsupportedOperationException: The Security Manager is deprecated and will be removed in a future release` (when set without `-Djava.security.manager=allow`)
- **Cause:** Forge 1.8.9 / launchwrapper installs an SM; Java 18+ refuses by default.
- **Fix:** add `-Djava.security.manager=allow` (plus the `--add-opens` set for 17+), or run Java 8.
- **Detect:** `A-13` - runtime version gate: if Java >= 18 and an SM will be installed, require the flag or abort with a clear message.
- **Tag:** `[WEB]` https://github.com/Nume704/lwjgl3ify-1.8.9 (README via `[DOC 100]` S14)

### 3.9 Java version incompatibilities

#### C-49 - 8u51 `invokedynamic` + constructor method reference
- **Exact text:** `java.lang.BootstrapMethodError: java.lang.IllegalAccessError: no such constructor: <class>.<init>` (thrown while initialising a mod's registry class)
- **Cause:** HotSpot 8u51 mis-wraps/limits `newInvokeSpecial` bootstrap arguments for package-private or cross-class constructor references. Tracked as JDK-8051045 ("HotSpot fails to wrap Exceptions from invokedynamic in a BootstrapMethodError"); the Oracle 8u60 readme lists it as fixed (`152100-12`).
- **Fix:** use a newer Java 8 (8u202+ recommended), or rewrite the mod's `::new` reference.
- **Detect:** `A-13` - 8u51 gate: if a mod jar's constant pool contains `MethodHandle`/`InvokeDynamic` referencing `<init>`, warn and offer the newer JRE.
- **Tag:** `[WEB]` https://bugs.openjdk.org/browse/JDK-8051045 ; https://getupdates.oracle.com/readme/152100-12 ; https://crash.9minecraft.net/e/illegal-access-no-such-constructor (8u51 attribution; the "fixed in 8u60" version mapping is `[INFERRED]` from the readme number and JDK history)

#### C-50 - Old CA store: PKIX path building failed
- **Exact text:** `java.util.concurrent.ExecutionException: java.lang.RuntimeException: javax.net.ssl.SSLHandshakeException: sun.security.validator.ValidatorException: PKIX path building failed: sun.security.provider.certpath.SunCertPathBuilderException: unable to find valid certification path to requested target`
- **Cause:** Mojang `jre-legacy` 8u51's `cacerts` predates the endpoint's root CA (the reporter compared `jre1.8.0_202` vs `jre-legacy`).
- **Fix:** run on 8u202+ (or import the root CA into `cacerts`); do not pin 8u51 for HTTPS work.
- **Detect:** `A-13` - at startup, if Java < 8u202, run a one-shot HTTPS HEAD to our own endpoint with a 3 s timeout; on PKIX failure log "old CA store" and route the helper's HTTPS through a modern runtime or disable the feature.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/150565-outdated-version-of-jre-for-forge-189-causes-issues-via-accessing-trusted-sites

#### C-51 - `ByteBuffer.flip` covariant return on Java 9+
- **Exact text:** `java.lang.NoSuchMethodError: java.nio.ByteBuffer.flip()Ljava/nio/ByteBuffer;`
- **Cause:** LWJGL2 (and other code) compiled against Java 8 where `Buffer.flip()` returned `Buffer` after covariant override; on Java 9+ the signature resolution changes.
- **Fix:** run Java 8, or recompile the caller against the newer API.
- **Detect:** `A-20` - class file version + Java version gate for any component compiled for 8 running on 9+.
- **Tag:** `[WEB]` https://stackoverflow.com/questions/61267495

#### C-52 - Wrong Java for the class file
- **Exact text:** `java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main : Unsupported major.minor version 52.0`
- **Cause:** Java 8 class (major 52) on Java 7.
- **Fix:** run Java 8.
- **Detect:** `A-13` - assert runtime major >= highest class-file major in the classpath (scan headers, cheap).
- **Tag:** `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair

#### C-53 - Newer-JDK OptiFine crash
- **Exact text:** no-data (the changelog names the fix, not the text): OptiFine M6_pre1 "fixed MacOS crash when using newer JDK versions (#4824)".
- **Cause:** OptiFine build vs newer JDK on macOS.
- **Fix:** use M6_pre2+ (our build) or a matching JDK.
- **Detect:** `A-05` includes JDK version in the OptiFine coherence check.
- **Tag:** `[DOC 101]` §1.1 (changelog quote)

### 3.10 Duplicate ASM / shaded libraries

#### C-54 - Duplicate ASM classes on the classpath
- **Exact text:** `java.lang.IllegalStateException: duplicate ASM classes found on classpath: jar:file:/.../asm-9.8.jar!/org/objectweb/asm/ClassReader.class, jar:file:/.../asm-9.6.jar!/org/objectweb/asm/ClassReader.class`
- **Cause:** two ASM jars (Mixin shades one, the loader ships another, a mod shades a third).
- **Fix:** align on one ASM generation; remove the shaded copy from the mod or the older loader jar.
- **Detect:** `A-01`.
- **Tag:** `[WEB]` https://www.reddit.com/r/fabricmc/comments/1n0q5n7/asm_96_asm_98_crash ; https://github.com/CCBlueX/LiquidBounce/issues/5032 ; https://github.com/gorilla-devs/GDLauncher-Carbon/issues/385

#### C-55 - ASM API mismatch -> NoSuchMethodError
- **Exact text:** `java.lang.NoSuchMethodError: org.objectweb.asm.tree.MethodInsnNode.<init>(ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)V`
- **Cause:** code compiled against ASM 5.x, runtime has ASM 4.x (or the reverse).
- **Fix:** one ASM version.
- **Detect:** `A-01`.
- **Tag:** `[WEB]` https://forums.minecraftforge.net/topic/23792-bug-crash-on-1710-servers-using-plugin-for-lobbymultiple-servers (1.7.10 example; mechanism identical)

#### C-56 - Missing ASM commons class at mixin runtime
- **Exact text:** `Caused by: java.lang.ClassNotFoundException: org.objectweb.asm.commons.ClassRemapper` at `java.net.URLClassLoader.findClass(URLClassLoader.java:382) ~[?:1.8.0_261]`
- **Cause:** Mixin compiled against an ASM generation that has `ClassRemapper`, runtime classpath has an older ASM without it.
- **Fix:** ship the matching ASM.
- **Detect:** `A-01`, `A-02`.
- **Tag:** `[WEB]` https://hypixel.net/threads/forge-mixins-builds-successfully-but-doesnt-show-imports.4737807 (1.8.0_261)

#### C-57 - 1.8.9-specific ASM split
- **Exact text:** no-data for a 1.8.9 log naming both jars.
- **Cause `[INFERRED]`:** Forge 1.8.9 ships an ASM 5-era jar; Mixin 0.8.x is built against ASM 9-era APIs. Running Mixin 0.8.7 on a 1.8.9 Forge classpath therefore needs Mixin's shaded ASM to win over Forge's - which is exactly the C-54/C-55 shape.
- **Fix:** keep one ASM for the transformer chain (Mixin's), and never let Forge's ASM jar precede it.
- **Detect:** `A-01`, `A-02`.
- **Tag:** `[INFERRED]` from `[DOC 106]` §3.2 (Mixin 0.8.7) + `[WEB]` C-54/C-56 examples

### 3.11 Resource packs

#### C-58 - Malformed `pack.mcmeta`
- **Exact text:** `com.google.gson.JsonParseException: com.google.gson.stream.MalformedJsonException: Expected name at line 5 column 3 path $.pack.description` (modern message `Couldn't load pack metadata`)
- **Cause:** invalid JSON in `pack.mcmeta` (trailing comma, missing quote).
- **Fix:** validate/fix the JSON.
- **Detect:** `A-12`.
- **Tag:** `[WEB]` https://www.reddit.com/r/Minecraft/comments/si1epj/resource_pack_help_couldnt_load_pack_metadata/ ; https://bugs.mojang.com/browse/MC-123460 (parse exceptions from pack.mcmeta are not caught properly)

#### C-59 - Corrupt pack/mod zip (truncated download)
- **Exact text:** `java.util.zip.ZipException: invalid LOC header (bad signature)` wrapped as `java.lang.RuntimeException` during `Initializing game`
- **Cause:** truncated/corrupted jar or zip.
- **Fix:** re-download the pack/mod; verify size/hash.
- **Detect:** `A-12` - read every zip entry (CRC check) at pack scan; reject with the file name.
- **Tag:** `[WEB]` https://hypixel.net/threads/1-8-9-game-crashed-the-game-crashed-whilst-initializing-game-error-java-lang-runtimeexception-java-util-zip-zipexception-invalid-loc-header-bad.2872745 ; https://crash.9minecraft.net/e/zip-invalid-loc-header

#### C-60 - CRC mismatch on pack entry
- **Exact text:** `java.util.zip.ZipException: invalid entry CRC (expected 0xa81eea8c but got 0x4dca7b69)`
- **Cause:** pack zip bit-rot / partial write.
- **Fix:** re-download.
- **Detect:** `A-12`.
- **Tag:** `[WEB]` https://www.minecraftforum.net/forums/support/java-edition-support/3209264-rendering-overlay-crash

---

## 4. Constants worth pinning

### 4.1 OpenGL error codes (LWJGL2 `GL11`)

| Code | Constant | Meaning | Source |
|---:|---|---|---|
| 1280 | `GL_INVALID_ENUM` | bad enum | `[INFERRED]` (GL spec) |
| 1281 | `GL_INVALID_VALUE` | numeric argument out of range - **not** OOM | `[WEB]` https://errors.astroworldmc.com/crash-opengl-error ; correction in https://www.minecraftforum.net/forums/support/java-edition-support/3048261-1281-out-of-memory-opengl |
| 1282 | `GL_INVALID_OPERATION` | illegal in current state (unbound/unlinked object) | `[WEB]` https://errors.astroworldmc.com/crash-opengl-error |
| 1283 | `GL_STACK_OVERFLOW` | matrix stack overflow | `[INFERRED]` |
| 1284 | `GL_STACK_UNDERFLOW` | matrix stack underflow | `[INFERRED]` |
| 1285 | `GL_OUT_OF_MEMORY` | the real OOM code | `[WEB]` (TheMasterCaver, same Minecraft Forum thread) |
| 1286 | `GL_INVALID_FRAMEBUFFER_OPERATION` | incomplete FBO | `[INFERRED]` |

Log shape to match: `########## GL ERROR ##########` / `@ <phase>` / `<code>: <name>` in vanilla 1.8.9.

### 4.2 Class file major versions

| Major | Java | Source |
|---:|---|---|
| 51 | 7 | `[INFERRED]` (JVMS) |
| 52 | 8 | `[WEB]` https://docs.llaun.ch/en/troubleshooting/self-repair (UnsupportedClassVersionError example) |
| 61 | 17 | `[WEB]` same |
| 65 | 21 | `[WEB]` same |

### 4.3 Version pins that matter

| Item | Value | Why |
|---|---|---|
| Forge 1.8.9 last/recommended | `11.15.1.2318` | `[DOC 101]` §3 |
| OptiFine final | `HD U M5` | `[DOC 101]` §1.1 |
| OptiFine preview we ship | `HD U M6_pre2`, build `20211101-204933` | `[DOC 32]` §4 |
| OptiFine M6_pre1+ Forge compat | Forge `#1902` | `[DOC 101]` §1.1 |
| Java 8u51 defects | JDK-8051045 (invokedynamic), old `cacerts` | `[WEB]` §3.9 |
| Java 8u202 | CA store used by Modrinth/IntelliJ comparison | `[WEB]` https://forums.minecraftforge.net/topic/150565-outdated-version-of-jre-for-forge-189-causes-issues-via-accessing-trusted-sites |
| Mixin we match | `0.8.7` | `[DOC 106]` §3.2 |

### 4.4 Crash-report `Description:` values and what they own

| Description | Phase | Typical signature |
|---|---|---|
| `Initializing game` | startup, model/texture load | C-01, C-03, C-17, C-24, C-25, C-59 |
| `There was a severe problem during mod loading that has caused the game to fail` | FML mod load | C-27, C-41 |
| `Ticking screen` | a GUI's `updateScreen` | C-29, C-30 |
| `Rendering screen` | a GUI's draw | C-31, C-32 |
| `Rendering entity in world` | `RenderManager` | C-34, C-35, C-36 |
| `Exception ticking world` | world tick | C-33 |
| `Unexpected error` | main loop catch-all | C-19, C-20, C-23, C-43 |

`[WEB]` observed across the cited crash reports; the mapping is `[INFERRED]` from the stack shapes.

---

## 5. Early detection plan for our client

Each assertion is small, runs once, and fails closed into a *named* message instead of a player-facing crash.
Hook points: **Rust launcher preflight** (`crates/ojbs-launch`), **Java helper preflight**
(`java/ojbs-helper`, Java 8), **agent transform test** (`crates/ojbs-agent` + a JVM test harness), **CI**.

| ID | Check | Where | Catches | Action on failure |
|---|---|---|---|---|
| A-01 | Classpath uniqueness: walk every jar on the final classpath, index `org/objectweb/asm/ClassReader.class` and every `org/spongepowered/asm/**` package resource; exactly one owner per class | Rust preflight | C-54, C-55, C-56, C-57 | print owner jar list, refuse to launch |
| A-02 | Mixin coherence: exactly one `MixinBootstrap`, one `MixinService` impl, and the version string equals the declared Mixin version | Rust preflight | C-14, C-15, C-56 | refuse, name both jars |
| A-03 | Refmap: every `*.mixins.json` has a non-empty `refmap`, and every refmap entry resolves to an existing method descriptor in the runtime target class | Java preflight / test | C-07, C-08, C-11 | list unresolved entries |
| A-04 | Offline transform dry-run: apply all mixins in a throwaway JVM against the exact game jar + OptiFine jar, assert zero `FATAL` mixin lines and zero duplicate target methods | CI test | C-07..C-12, C-17, C-38 | fail the build with the log excerpt |
| A-05 | OptiFine coherence: if `net/optifine/Config` is loadable, then the tweak class is configured, and the `OptiFine_1.8.9_HD_U_*` version string equals the expected build; record the JDK and Forge versions | Java preflight | C-01, C-02, C-04, C-05, C-53 | warn + disable OptiFine-dependent hooks |
| A-06 | GL context guard: before our first GL call on any thread, assert `GLContext.getCapabilities()` succeeds and the thread is the render thread; enumerate `Display.getAvailableDisplayModes()` before fullscreen | Java helper | C-18, C-19, C-21 | degrade to windowed / skip hook |
| A-07 | GL error drain: after each of our GL-touching hooks, `glGetError()`, map to the §4.1 names, dedupe per name per frame, capture one stack on first sight, and capability-check every non-core call | Java helper | C-20, C-22 | disable the offending feature after N hits |
| A-08 | Memory headroom: read `MemoryMXBean` heap + `Metaspace` + `Compressed Class Space` pools before atlas load, shader load and world load; warn at 80%, disable optional features at 95% | Java helper | C-24, C-25, C-26, C-28 | named warning, no crash |
| A-09 | Direct buffer budget: track `BufferPoolMXBean("direct")` and our own `ByteBuffer.allocateDirect` sites; refuse an allocation that would exceed a configured cap | Java helper | C-27 | skip the render cache allocation |
| A-10 | Entity renderer completeness: every entity class we register has a renderer; every renderer returns non-null; assert at startup + a unit test that iterates the registry | Java helper / test | C-34, C-35, C-36 | log the missing pair, skip rendering that entity |
| A-11 | Screen/tick guard: wrap our screens' `updateScreen`/`drawScreen` and our world tick hook in a try/catch that names the screen, extracts the deepest cause, and disables the feature rather than propagates | Java helper | C-29, C-30, C-31, C-33 | one-line log + feature off |
| A-12 | Resource validation: strict JSON schema for `pack.mcmeta`, and read every zip entry to force CRC verification before a pack is added; reject by file name | Java helper | C-58, C-59, C-60, C-32 | skip the pack, name the file |
| A-13 | Java lane gate: record vendor + exact version; on 8u51 flag the two known defects (JDK-8051045, old CA store) and require an explicit override for `::new`-heavy mods and helper HTTPS; assert runtime major >= the highest class-file major in the classpath | Rust preflight | C-46, C-48, C-49, C-50, C-51, C-52 | warn with the exact build, or refuse in strict mode |
| A-14 | Security manager discipline: record `System.getSecurityManager()`'s class at startup; never call `System.setSecurityManager`; static check that our helper/agent has no `System.exit` call site | Java helper + CI | C-44, C-45, C-47 | refuse the action, not the game |
| A-15 | Thread priority: log `ThreadPriorityPolicy` and the Windows mapping (`[DOC 100]` §9); assert no `setPriority` on the render thread | Java helper | C-47 | warn only |
| A-16 | OptiFine patched-shape hash: after the tweaker runs, hash the transformed bytes of the classes we hook (`bfk`/`EntityRenderer` is xdelta-patched per `[DOC 32]` §5) and compare to a table keyed by OptiFine build | Java helper | C-01, C-03, C-06 | disable the hook in that class |
| A-17 | Crash signature classifier: parse `Description:` + the first `-- Head --` stack + the deepest `Caused by`; map to C-IDs in this book; write one human line and attach the C-ID to telemetry | Rust launcher (post-crash) | all of §3 | one-line summary |
| A-18 | Bytecode verify: run every transformed class through an independent verifier in tests (`ristretto_classfile::verify`, `[DOC 106]` §7.1) and assert max stack/locals recomputed | CI test | C-17, C-40, C-43 | fail the build |
| A-19 | Mod jar manifest audit: for each mod, `FMLCorePlugin` must implement `IFMLLoadingPlugin`, `TweakClass` must implement `ITweaker`, and no mod id appears twice | Rust preflight | C-15, C-37, C-41 | refuse, name the jar |
| A-20 | Launch wrapper sanity: system classloader is `URLClassLoader`, `Launch.classLoader` is `LaunchClassLoader`, runtime is Java 8 unless a module patch profile is active | Rust preflight | C-39, C-51 | refuse with the Java-8 hint |
| A-21 | Texture upload check: after atlas upload, texture id != 0 and `glIsTexture(id)` is true | Java helper | C-22 (black-screen variant) | fall back to no-atlas path |
| A-22 | Exit-code map in the launcher: `0` clean, `1`/`-1` Java crash (read the log), `-1073740791` native/driver fail-fast, `-1073741819` access violation | Rust launcher | C-23, all native crashes | print the mapped hint + hs_err path |

Minimum viable set if we only ship five: **A-01, A-02, A-04, A-17, A-18**.

---

## 6. no-data and unresolved

- No 1.8.9 log found that names two conflicting ASM jars explicitly (`no-data`); the 1.8.9 ASM split is `[INFERRED]` from the Mixin 0.8.7 requirement and the generic C-54/C-56 logs.
- No exact text for the OptiFine "newer JDK" macOS crash; only the changelog line `[DOC 101]`.
- No 1.8.9-specific "OpenGL context lost" message beyond "No OpenGL context found in the current thread" (`no-data` for a `GL_CONTEXT_LOST`-style message on LWJGL2 - LWJGL2 has no such constant; `[INFERRED]`).
- No published crash-frequency distribution for 1.8.9 (`no-data`); §0's ordering is qualitative.
- `Thread.setPriority` denial under a security manager produced no real 1.8.9 log this sweep; only the JVM warning and the `[DOC 100]` §9 mapping were verifiable.
- The exact Java 8 update that fixed JDK-8051045 is `[INFERRED]` (8u60) from the Oracle readme ID `152100-12`; the only `[WEB]`-confirmed fact is that 8u51 is affected.

---

## 7. Sources

**`[WEB]` - web pages / issues / APIs**
- https://forums.minecraftforge.net/topic/35674-forge-crashes-with-optifine/ - 1.8.9 Forge 1674 + OptiFine G9, `AbstractMethodError ModelRotation.apply(Optional)`
- https://www.minecraftforum.net/forums/support/java-edition-support/3046785-minecraft-1-8-9-optifine-forge-crashing-startup - `NoClassDefFoundError: net/optifine/gui/GuiMessage`
- https://www.reddit.com/r/Minecraft/comments/3y3qb8/can_someone_explain_why_shaders_optifine_are/ - `NoSuchMethodError TextureMap.<init>(String,Z)`
- https://forums.minecraftforge.net/topic/75742-server-host-always-get-nosuchmethod-with-any-mod-installed - `ITransformation.rotate`
- https://forums.minecraftforge.net/topic/110345-this-crash-may-be-caused-by-an-invalid-java-runtime-configuration - OptiFine tweaker crash
- https://docs.llaun.ch/en/troubleshooting/self-repair - OptiFine conflicts, launchwrapper on Java 9+, OOM, duplicate mods, resource-pack and module-conflict examples
- https://github.com/SpongePowered/Mixin/issues/237 - `InvalidInjectionException ... could not find 'startGame'`, Mixin 0.6.4, target 1.8.9
- https://github.com/SpongePowered/Mixin/issues/401 - `could not find any targets matching 'getSession' ... Using refmap`
- https://github.com/SpongePowered/Mixin/issues/258 - `target class 'bib', which is not supported`; `InvalidAccessorException`
- https://forum.liquidbounce.net/topic/2928/cannot-run-viaforge-with-liquidbounce - merged-by-another-mixin error, 1.8.9
- https://forums.spongepowered.org/t/mixin-error-cant-find-inject-method/25057 - 1.8.9 mixin APPLY failure surfacing as `NoClassDefFoundError: GuiMultiplayer`
- https://github.com/LXGaming/MixinBootstrap/issues/38 - Mixin 0.7.11 vs 0.8+ in one launch
- https://www.minecraftforum.net/forums/support/java-edition-support/3207771-forge-1-8-9-class_not_found-error - `MixinPlatformAgentFML.injectRemapper` on 8u51
- https://crash.9minecraft.net/e/mixin-invalid-implicit-discriminator - `InvalidImplicitDiscriminatorException`
- https://forums.minecraftforge.net/topic/70757-forge-189-error-the-game-crashed-whilst-initializing-game-error-javalangverifyerror-bad-type-on-operand-stack - `VerifyError` at `Config.checkGlError`
- https://forums.minecraftforge.net/topic/104302-the-game-crashed-whilst-initializing-game-error-javalangverifyerror-operand-stack-underflow - 8u51
- https://learn.microsoft.com/en-us/answers/questions/2794933/minecraft-error-1-8-9-pixel-format-not-accelerated - `Pixel format not accelerated` + no context
- https://hypixel.net/threads/minecraft-crash.2539241 - `GLContext.getCapabilities(124)` NPE path
- https://www.reddit.com/r/Minecraft/comments/ffy4i/please_help_decipher_my_minecraft_crash - `Function is not supported`
- https://forums.minecraftforge.net/topic/70998-it-looks-like-you-are-using-an-unsupported-modified-version-of-the-game - `Failed to set display mode (-2)`
- https://www.minecraftforum.net/forums/support/java-edition-support/2935232-crash-playing-older-version-1-8-9 - 1.8.9 display-mode crash
- https://hypixel.net/threads/opengl-error-1282-not-using-shaders-1-8-9.3706027 - 1282 spam on 1.8.9
- https://www.reddit.com/r/Minecraft/comments/mowaec/my_minecraft_keeps_crashing_with_exit_code_0/ - 1282 program-not-linked
- https://github.com/sp614x/optifine/issues/1950 - 1281 invalid offset/size
- https://www.minecraftforum.net/forums/support/java-edition-support/3048261-1281-out-of-memory-opengl - 1281 misread as OOM; 1285 is OOM; OpenAL/exit-code thread
- https://errors.astroworldmc.com/crash-opengl-error - 1281/1282 table
- https://www.minecraftforum.net/forums/support/java-edition-support/2637187-gc-overhaul-limit-exceeded-in-1-8-9-modpack-launch - `GC overhead limit exceeded` during model bake
- https://www.minecraftforum.net/forums/support/java-edition-support/3155890-crash-report-in-modded-1-8-9 - `Direct buffer memory` in `ChunkRenderDispatcher`
- https://nodecraft.com/support/games/minecraft/troubleshooting/diagnosing-outofmemoryerrors-for-minecraft - heap vs Metaspace
- https://www.craftmc.net/minecraft-crash-fix/outofmemory-metaspace - Metaspace vs heap
- https://pastebin.com/WB14M5tM - `Ticking screen` netty NPE, 1.8.9 + OptiFine L5 + 8u51
- https://github.com/GTNewHorizons/GT-New-Horizons-Modpack/issues/8757 - same NPE analysed as a vanilla bad-packet crash
- https://forums.minecraftforge.net/topic/31121-18-forge-crash-by-raytheawesomeguy/ - 1.8 `Ticking screen` in `NetworkManager$InboundHandlerTuplePacketListener`
- https://forums.minecraftforge.net/topic/59030-help-with-189-forge-keeps-crashing/ - `IndexOutOfBoundsException: 18496` at `DirectIntBufferU.get`
- https://pastebin.com/5mLUcunG - `Rendering screen` NPE at `ItemStack.func_82840_a(786)`
- https://mojira.dev/MC-96507 - `Rendering screen` on the Resource Pack GUI
- https://gist.github.com/JoeSchmo2840/edca7b1a191015f80039 - `Exception ticking world` at `NBTTagCompound.func_74737_b(361)`
- https://gist.github.com/agaricusb/5687403 - `Exception ticking world entities` at `TileEntity.func_85027_a(269)`
- https://forums.minecraftforge.net/topic/41904-189-forge-entity-spawn-and-game-crash - `Rendering entity in world` at `RendererLivingEntity.canRenderName(590)`
- https://gist.github.com/kreezxil/060d1270dd760e1b11cb - `RenderFireball.func_76986_a(SourceFile:36)`
- https://forums.minecraftforge.net/topic/43431-entity-not-rendering-189 - `RenderManager.doRenderEntity(380)`
- https://hypixel.net/threads/forge-1-8-9-commandaliaser.1875145/post-15114046 - `AliaserTweaker cannot be cast to IFMLLoadingPlugin`
- https://minecraft-inside.ru/forum/topic/221267- - `Minecraft cannot be cast to Executor`
- https://forums.minecraftforge.net/topic/36195-189-crash-with-chunk-provider - `ClassFormatError: Duplicate method name&signature`
- https://bugs.mojang.com/browse/MCL-4440 - FML security manager install failure (8u25)
- https://forums.minecraftforge.net/topic/39873-crash-again - `Cannot replace the FML security manager`
- https://forums.minecraftforge.net/topic/114832-crashing-minecraft - `ExitTrappedException`
- https://github.com/MinecraftForge/FML/issues/448 - 1.7.2 `ExitTrappedException`
- https://stackoverflow.com/questions/53618336/java-security-issue-after-update-from-1-8-0-25-to-1-8-0-31 - `ReflectPermission suppressAccessChecks`
- https://www.minecraftforum.net/forums/archive/legacy-support/1736566-game-crash-after-electrical-failur - property/temp-file denial (legacy)
- https://spigotmc.org/threads/running-java-17-on-a-1-16-5-server.574385 - `ThreadPriorityPolicy=1` warning
- https://bugs.openjdk.org/browse/JDK-8051045 - invokedynamic BootstrapMethodError bug
- https://getupdates.oracle.com/readme/152100-12 - 8u60 readme listing 8051045
- https://crash.9minecraft.net/e/illegal-access-no-such-constructor - 8u51 `newInvokeSpecial` attribution
- https://forums.minecraftforge.net/topic/150565-outdated-version-of-jre-for-forge-189-causes-issues-via-accessing-trusted-sites - 8u51 vs 8u202 CA store
- https://stackoverflow.com/questions/61267495 - `ByteBuffer.flip` NoSuchMethodError
- https://www.reddit.com/r/fabricmc/comments/1n0q5n7/asm_96_asm_98_crash - duplicate ASM
- https://github.com/CCBlueX/LiquidBounce/issues/5032 - duplicate ASM
- https://github.com/gorilla-devs/GDLauncher-Carbon/issues/385 - duplicate ASM
- https://hypixel.net/threads/forge-mixins-builds-successfully-but-doesnt-show-imports.4737807 - `ClassNotFoundException: org.objectweb.asm.commons.ClassRemapper`
- https://forums.minecraftforge.net/topic/23792-bug-crash-on-1710-servers-using-plugin-for-lobbymultiple-servers - `NoSuchMethodError MethodInsnNode.<init>(...)`
- https://www.reddit.com/r/Minecraft/comments/si1epj/resource_pack_help_couldnt_load_pack_metadata/ - malformed `pack.mcmeta`
- https://bugs.mojang.com/browse/MC-123460 - pack.mcmeta parse exceptions uncaught
- https://hypixel.net/threads/1-8-9-game-crashed-the-game-crashed-whilst-initializing-game-error-java-lang-runtimeexception-java-util-zip-zipexception-invalid-loc-header-bad.2872745 - 1.8.9 `invalid LOC header`
- https://www.minecraftforum.net/forums/support/java-edition-support/3209264-rendering-overlay-crash - `invalid entry CRC`
- https://jaakoby.github.io/fix/mixin-failure.html - Mixin failure triage
- https://gist.github.com/Fishreeee/ea74aa0c167fec8b88a5219d35a164c9 - `VerifyError` overriding final method
- https://github.com/tom5454/CustomPlayerModels/files/11066115/crash-2023-03-24_20.41.09-client.txt - `VerifyError: Expecting a stackmap frame`
- https://gaming.stackexchange.com/questions/379944/1-8-9-is-crashing - 1.8.9 GL error context

**`[LOCAL]` / `[DOC]` - this repo**
- `research/32-optifine-runtime.md` - our OptiFine runtime, Java 8u51, LWJGL 2.9.4, patched `bfk`
- `research/100-intel-jvm-tuning.md` - 8u51 pin, Lunar's Zulu 17, ThreadPriorityPolicy mapping, JVM flags
- `research/101-intel-1889-modding.md` - OptiFine M5/M6_pre2, Forge 2318, ShadersMod merge
- `research/106-intel-bytecode-tooling.md` - Mixin 0.8.7, ASM tree classes, `ristretto_classfile` verifier
- `research/77-minecraft-hot-render-sites.md` - render hook sites
- `crates/ojbs-launch/src/jre.rs`, `crates/ojbs-launch/src/launch.rs`, `java/ojbs-helper/src/OjbsHelper.java`, `crates/ojbs-agent/src/transformer.rs`

---

## 8. Ranked top-10 - what to take next

| # | Take | Why | Effort |
|---:|---|---|---|
| 1 | **A-04 offline Mixin dry-run harness** (apply all mixins to the exact game + OptiFine jars in a throwaway JVM; assert zero FATAL lines and no duplicate target methods) | Kills the whole C-07..C-12 family before a user ever sees it; the only test that exercises the real refmap + real obfuscated targets | M |
| 2 | **A-01/A-02 classpath uniqueness preflight** (ASM owners + one Mixin generation) | Duplicate ASM/Mixin is the silent killer; cheap to scan, names both jars when it fails | S |
| 3 | **A-17 crash signature classifier** on `Description:` + head stack + deepest `Caused by`, mapped to the C-IDs in this book | Turns every future crash report into a one-line C-ID + fix; makes this catalogue compound | S-M |
| 4 | **A-05/A-16 OptiFine coherence + patched-shape hash** | OptiFine replaces classes wholesale; a hash table keyed by build is the only honest way to know a hook target still exists | M |
| 5 | **A-18 bytecode verify in CI** using `ristretto_classfile::verify` (`[DOC 106]` §7.1) plus max-stack/locals recompute | Catches VerifyError/ClassFormatError before the JVM does; our transformer already re-encodes StackMapTable | S |
| 6 | **A-06/A-07 GL context + symbolic error drain** | 1.8.9 is LWJGL2 fixed-function GL; most "crashes" are a GL call on the wrong thread or an unsupported function | S-M |
| 7 | **A-08/A-09 memory headroom + direct-buffer budget** | Heap, Metaspace and direct memory are three different pools; `-Xmx` fixes only one, and the chunk render dispatcher eats direct buffers | S |
| 8 | **A-10 renderer-registry completeness + A-11 screen/tick guard** | The `Rendering entity in world` / `Ticking screen` families are all "a registry was incomplete"; assert it and degrade instead of crashing | S |
| 9 | **A-13/A-14 Java lane gate + security-manager discipline** | 8u51 has two confirmed defects (JDK-8051045, CA store) and FML owns the security manager; our helper must never fight either | S |
| 10 | **A-12 resource validation + A-19 mod manifest audit + A-22 exit-code map** | The long tail: corrupt packs, swapped manifests, native exit codes - each cheap, each removes a whole class of "it just crashed" reports | S |

*Do not do:* install a second security manager to "fix" FML's; raise `-Xmx` for a Metaspace OOM; treat `1281` as OOM; chase the `NoClassDefFoundError` class in a mixin crash instead of the deepest `Caused by`; add `-XX:+UseSplitVerifier` (not a Java 8 option).
