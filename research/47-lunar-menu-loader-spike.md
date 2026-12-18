# 47 - Lunar mod-menu loader spike

Read-only research. Inputs: `%TEMP%\lunar-re` (19,499 class files from the installed
`lunar.jar`), the class graph CLI in `target\debug\ojbs-decomp.exe`, `research/42` (menu map),
`research/28` (class skeleton), the 1.8.9 + LWJGL jars from the local recon tree, and the
Lunar install at `%USERPROFILE%\.lunarclient`. Scratch harness: `%TEMP%\lunar-menu-spike\`.
No repo code or other doc was modified.

Tags: **[LOCAL]** = measured or read from the artifact in this session; **[INFERRED]** = deduced
from call sites or graph shape, not observed at runtime. Obfuscated names are quoted as-is.

Roots (all `com.moonsworth.lunar.client.bhpewoijxhvutg.qzccivjzzflgzg.`):
`sexwudjluyhhpl` (screen), `vahllbxkllsmdw.fjhwqdwpadgqzi` (root), `...rdlpmogbrpgzma` (mods tab),
`...ipmwnevqkatseb` (detail), `...gylxqrnwptrvra` (settings tab).

---

## 1. Dependency closure

Method [LOCAL]: `ClassGraph::load_dir` over all 19,499 classes; every edge kind (`extends`,
`implements`, `references`, `calls`); BFS from the five roots over edges whose target is also in the
tree. Runner: `%TEMP%\lunar-menu-spike\closure` (throwaway crate, path dependency on
`crates/ojbs-decomp`, not added to the repo).

| Metric | Value |
|---|---:|
| Corpus classes | 19,499 |
| Corpus edges | 410,411 |
| Closure classes | **5,572** |
| Closure share of corpus | **28.58%** |
| Closure internal edges | 79,529 |
| - references | 50,751 |
| - calls | 23,147 |
| - implements | 3,232 |
| - extends | 2,399 |

Ownership split [LOCAL]:

| Group | Classes |
|---|---:|
| Lunar/vendor total (`com.moonsworth.*` 1,762 + `com.lunarclient.*` 2,995) | **4,757 (85.4%)** |
| `com.moonsworth.*` (Lunar client, multiver bridge, lib, webosr) | 1,762 |
| `com.lunarclient.*` (Apollo/websocket/DFU/common protobuf and support) | 2,995 |
| Third-party libraries | **815 (14.6%)** |
| - `com.google.protobuf` | 680 |
| - `org.java_websocket` | 65 |
| - `net.kyori` | 25 |
| - `javax.vecmath` | 23 |
| - `com.luciad` | 12 |
| - `org.jetbrains` | 10 |
| `net.minecraft.*` (vanilla) | **0** |

Adding the other four roots adds **0** classes: the screen alone already closes over all 5,572
[LOCAL] (incremental BFS per root: 5,572 after `sexwudjluyhhpl`, unchanged after each of the rest).
The screen's superclass chain is entirely Lunar's own: `sexwudjluyhhpl` -> `zgwgfzqpddrsea` ->
`guqxwzteavxnzn` -> `dvrqlycmoiurbq` -> `java.lang.Object` [LOCAL] `javap`/chain query. No vanilla
`axu`/`ave` type appears anywhere in the closure [LOCAL] (0 `net.minecraft` entries).

Class-file versions in the closure [LOCAL, first 8 bytes of each file]:

| Class-file major | JVM | Classes |
|---|---:|---:|
| 50 | Java 6 | 23 |
| 51 | Java 7 | 65 |
| 52 | Java 8 | 3,816 |
| 60 | Java 16 | 47 |
| 61 | Java 17 | 1,621 |

All five menu roots are major **61** (Java 17) [LOCAL]. The Lunar install ships
`jre\...\zulu17.70.201-ca-jre17.0.21.1-win_x64` [LOCAL], so the runtime is Java 17 even though the
helper's own class files are major 52.

Biggest hubs by in-closure referrers (protobuf dominates) [LOCAL]:

| Referrers | Class |
|---:|---|
| 1,902 | `com.google.protobuf.ExtensionRegistryLite` |
| 1,830 | `com.google.protobuf.MessageLite` |
| 1,803 | `com.google.protobuf.CodedInputStream` |
| 1,659 | `com.google.protobuf.Descriptors` |
| 1,441 | `com.google.protobuf.Descriptors$Descriptor` |
| 1,386 | `com.google.protobuf.Message` |
| 1,216 | `com.google.protobuf.Message$Builder` |
| 1,214 | `com.google.protobuf.InvalidProtocolBufferException` |
| 1,202 | `com.google.protobuf.MessageLite$Builder` |
| 1,191 | `com.google.protobuf.UnknownFieldSet` |

Lunar-owned hubs, same measure [LOCAL]: `muykmylajrcgzz.gzexorphvgcbmi` 141,
`dqzijtbjmcqnnv.fahpcbegjwhcpj` 126, `ghqtkprcdbowtf.fqdfmzespimhyp` 125,
`lib.adventure.text.Component` 120, `jerkmdnjhrjkte.jukwqtmphkkkou` 98, `rcbefujmxdxvps` 83.
Top out-degree in the closure is `ydptiubsdwnvdh.bwpwajiczcwmzt` (257 distinct targets) [LOCAL].

---

## 2. Feasibility harness

Setup [LOCAL]: copied all 5,572 class files with package paths into
`%TEMP%\lunar-menu-spike\classes` (26 MB); compiled a Java 8-source driver with JDK 21
(`--release 8`) and ran it on JDK 21 and on Lunar's own Zulu 17 JRE.

Classpath: closure classes; `joml-1.10.5`, `fastutil-8.5.12`, `netty-all-4.0.23.Final`,
`guava-17.0`, `gson-2.2.4`, `authlib-1.5.21`; 1.8.9 jar; `lwjgl-2.9.4-nightly`,
`lwjgl_util`, `jinput`, `jutils`, `commons-lang3`, `commons-io`, log4j; and the Lunar install's
`genesis-...-all.jar`, `common-...-all-nomappings.jar`, `lunar-lang.jar`. Resources: extracted
`lunarBuildData.txt` from `lunar.jar`; language strings come from `lunar-lang.jar`.

Result [LOCAL], reproduced on both JVMs:

```
LOADED (no init): ...sexwudjluyhhpl
  extends: ...jerkmdnjhrjkte.zgwgfzqpddrsea
STATIC INIT OK
CTOR OK: ...sexwudjluyhhpl@...
CALL getLanguagePath -> gui.settings
CALL initGui -> ok
CALL xjmcpodcmcqnze -> [...vahllbxkllsmdw.fjhwqdwpadgqzi@...]
GENERATED STUBS (0):
```

Constructed with `new sexwudjluyhhpl(bridgeStub, jfkrvxvhvxfjnp$cjjxjbcfxowpyd.MOD_MENU_KEYBIND)`;
`initGui()` built the root widget. Rendering (`wytnfgrptmmvdc` / `wfvqqugcswpwpd`) was not run: it
needs a current GL context, Lunar fonts and the texture/asset pack, so pixels remain unproven.

First-failure ladder [LOCAL], in the order each appeared:

| # | Exact first failure | What was needed |
|---|---|---|
| 1 | `dvrqlycmoiurbq.<clinit>` -> NPE in `fqdfmzespimhyp.kdsbczjknknprn` because `fahpcbegjwhcpj.dcimwkxwvahmke()` is null | Seed `fahpcbegjwhcpj.rzlksijbiueknt` with a `hgdaycbdwtbxyh` whose `nkudldddcacxfm(domain,path)` returns a `fqdfmzespimhyp` |
| 2 | Proxy of the screen bridge: `NoClassDefFoundError: org/joml/Vector3ic`, then `io/netty/buffer/ByteBuf`, then `com/moonsworth/lunar/dfnxgqdagtcvby/inbrlcbzrsvdpb` | Add joml, netty; the last class lives in `genesis-...-all.jar`, not `lunar.jar` |
| 3 | Constructor: `NoClassDefFoundError: it/unimi/dsi/fastutil/ints/Int2IntMap` | Add fastutil |
| 4 | `rcbefujmxdxvps.dcfaadmmtheqoa` -> "Managers map is null, cannot get: ...ouhvuxxouywikl" | Seed `rcbefujmxdxvps.qxwdgtchwwkcdx` with a `Map<Class, manager>` that fabricates a stub per class |
| 5 | `ouhvuxxouywikl.jgxuxmqdoweheb()` returns null | Its internal map is built by `jfrmjhzmxeoqhc()`; the real constructor must run, or collections must be filled |
| 6 | `srombggdcvsrrz` ctor -> NPE on `kewlwgzrxblseh.bridge$getLanguageManager()`; then translation `ldgisfbczyhyjs` NPE | Seed the Minecraft bridge and language manager; currently still Unsafe-allocated with empty collections |
| 7 | `fjhwqdwpadgqzi.uraisbjwwygcsx` -> `Collections.reverse(null)` from `vcgpckbrrqrisb.fveftxovwmtawq()` | Return a non-null (empty) profile list from the stubbed manager |
| 8 | `getHeight`/`initGui` -> NPE on `kvmcavphcxdgtk.xkrjjqfedpqkoe().odcfefknzpyxzy()` | Interface return values must be stubs, not null; enums return a constant |

The stub surface that made the constructor and `initGui` run [LOCAL]:

| Surface | Stub shape |
|---|---|
| `fahpcbegjwhcpj.rzlksijbiueknt` | `hgdaycbdwtbxyh` proxy; `nkudldddcacxfm` returns a `fqdfmzespimhyp` proxy (`domain=lunar`, `path=...png`) |
| `fahpcbegjwhcpj.fiswtfoxhqcgrc` | `kewlwgzrxblseh` proxy; `bridge$getCurrentScreen` returns a `unvfyvqjemomyl` proxy (854x480), collections empty, enums first constant |
| `rcbefujmxdxvps.qxwdgtchwwkcdx` | `Map<Class,Object>` that on `get` runs the real no-arg ctor when possible, else `Unsafe.allocateInstance`, then fills null `Map`/`List`/`Set` fields and enum fields |
| `srombggdcvsrrz` | Language manager still null; instantiated without ctor, maps filled empty |
| Missing class `...dfnxgqdagtcvby.inbrlcbzrsvdpb` | Fabricated as an empty interface by the loader when genesis is absent; 0 fabrications when genesis is present |

The driver's loader fabricates empty interfaces for missing `com.moonsworth.*`/`com.lunarclient.*`
types; at the final run it fabricated none because the genesis/common jars were on the classpath.

---

## 3. Verdict

**Load Lunar's real menu - feasible at construct/init level**, with these exact numbers:

- 5,572-class closure (28.58% of the 19,499-class corpus), of which 4,757 are Lunar's own code and
  815 are third-party libraries; zero vanilla classes.
- Requires a Java 17 JVM: 1,668 closure classes are major 60/61, and the five menu roots are major 61.
- Requires the Lunar install's `lunar.jar`, `genesis`, `common` and `lunar-lang` artifacts, plus
  joml, fastutil, netty, guava, gson, authlib, LWJGL and the 1.8.9 jar.
- In isolation, 3 core services must be stubbed (`hgdaycbdwtbxyh` resource locations, the manager
  registry map, the Minecraft bridge), plus collection/enum filling for managers whose constructors
  cannot complete (language manager remains the one known incomplete stub).

It is **not** "replicate" on size grounds: 28.58% is a large but bounded slice, and the screen's own
hierarchy never touches vanilla. In the real game running under Lunar, most of those services are
already initialized, so the in-game integration surface is far smaller than the harness surface.
Rendering fidelity is the remaining unknown, not class loading.

---

## 4. Integration plan for `java/ojbs-helper`

### 4.1 Loader strategy, in order

1. **Parent delegation first** [INFERRED from `ojbs/ingame/Boot.java`]: `Boot.ByteLoader`'s parent is
   `ClassLoader.getSystemClassLoader()`. In the game process Lunar's classes are already loaded by
   that loader (or an ancestor), so `Class.forName("...sexwudjluyhhpl", true, parent)` should
   resolve the real class with no bytes embedded. Try this before any directory loader.
2. **Reflected Lunar loader** [INFERRED]: if the parent cannot see it, derive the loader from a live
   object (`Ref.mc().getClass().getClassLoader()` or the `LunarClient` entry class) and load the
   menu through it. Same-loader identity is what makes casts to Lunar's manager/bridge objects work.
3. **Directory loader, last resort** [LOCAL: Boot defines exactly `OjbsHelper`, `OjbsScreen`,
   `OjbsWorld` via three `loader.define(...)` calls]: add a `findClass` override to `ByteLoader`
   that reads `com/moonsworth/...class` from a configured Lunar install directory. This creates
   duplicate `com.moonsworth` classes in a child loader, so every object crossing the boundary must
   be adapted through reflection (or the whole closure must run inside that loader). 5,572 classes,
   26 MB at class-file level, cannot be embedded through the JNI byte-array path.

### 4.2 Steps

1. Locate the Lunar classpath/install from the running process (system property or
   `Ref`/`fahpcbegjwhcpj`), and resolve `sexwudjluyhhpl` through the existing Lunar loader.
2. Obtain the bridge `unvfyvqjemomyl` from `kewlwgzrxblseh.bridge$getCurrentScreen()` (or another
   live screen) and the reason enum `jfkrvxvhvxfjnp$cjjxjbcfxowpyd.MOD_MENU_KEYBIND`.
3. Construct `new sexwudjluyhhpl(bridge, reason)` reflectively on the render thread; call `initGui()`
   after setting the real resolution (the width/height fields or the bridge's display size).
4. Show it with `kewlwgzrxblseh.bridge$displayScreen(screen)` (verified method [LOCAL]); keep the
   previous screen for restore.
5. Route input through the bridge's existing screen methods; do not add a second input path.
6. Close through the screen's `close()` and restore the previous screen.
7. Guard the whole path with `try/catch(Throwable)`, matching the existing helper fail-safe, and
   disable after N consecutive failures.
8. Never initialize the menu before `LunarClient` has finished wiring managers/bridge; gate on the
   manager registry being non-null (`rcbefujmxdxvps.isLoaded()`).

### 4.3 Stub services required in a standalone harness

Resource-location factory, manager registry, Minecraft bridge (current screen, font renderer,
texture manager, language manager, display size, GL), language data, event buses, mod settings and
`mods.json` managers, profile manager, option/settings objects, texture/font managers and a GL
context. In the game these are the real objects; only the loader boundary needs work.

### 4.4 Ten highest-risk items

1. **Loader identity**: a child-loader copy of `com.moonsworth` classes cannot be cast to objects from Lunar's loader. This alone can sink the directory-loader route. [INFERRED]
2. **Java 17 requirement**: the menu roots are major 61; a Java 8 JVM fails with `UnsupportedClassVersionError` on the first Lunar class. Lunar ships Zulu 17.0.21.1. [LOCAL]
3. **Boot embedding limit**: `Boot.init` defines exactly three named classes; 5,572 class bytes cannot be passed through the existing JNI contract. [LOCAL]
4. **Initialization order**: opening the menu before managers/bridge/config are ready reproduces the harness NPEs (manager map null, language manager null). [LOCAL]
5. **Screen lifecycle**: `bridge$displayScreen` replaces the current screen; re-entrancy, ESC/close, focus and keybind capture must not leak or stack screens. [INFERRED]
6. **Rendering/assets**: the menu draws with Lunar fonts and textures from its resource pack; missing assets give blank widgets or NPEs, and a GL context is required. [INFERRED]
7. **Resolution/scale**: height is derived from the GUI-scale setting, not the `height` field; a wrong setting gives zero-size layout. [LOCAL: `getHeight` NPE path in `enxycuywqsqozj`]
8. **Threading**: construction, `initGui`, render and input must stay on the render thread; the existing helper already runs at `ave.h()`. [LOCAL: helper README contract]
9. **Signed-jar/sealing**: defining Lunar classes in a child loader from a signed jar risks signer mismatch; delegating to the parent avoids it. [INFERRED]
10. **Version drift**: obfuscated names change every Lunar release; anchor on stable shapes (language path `gui.settings`, bridge interfaces, `492x303`) and fail soft when the obf names disappear. [LOCAL: `getLanguagePath` returns `gui.settings`; research/42 geometry]

---

## 5. Reproduction

```powershell
# closure (throwaway crate, repo crate as path dependency)
cargo build --offline --manifest-path "$env:TEMP\lunar-menu-spike\closure\Cargo.toml"
& "$env:TEMP\lunar-menu-spike\closure\target\debug\lunar-menu-closure.exe" "$env:TEMP\lunar-re" "$env:TEMP\lunar-menu-spike\closure"

# harness (JDK 21 compiles --release 8; runs on JDK 21 or Lunar's Zulu 17)
powershell -ExecutionPolicy Bypass -File "$env:TEMP\lunar-menu-spike\run.ps1"
```

Artifacts: `closure\closure-report.txt`, `closure\closure-classes.txt`,
`closure\closure-referrers.tsv`, `src\MenuSpike.java`, `run.ps1`, `classes\` (5,572 files),
`screen.javap.txt`, `root.javap.txt`.

## 6. Limits

- Pixels were not captured; no GL context was created, so every rendering claim is unproven.
- The harness ran with stubbed managers, not the Lunar bootstrap; behavior under real managers may
  differ, though the class-loading result is independent of their values.
- The manager inflation fills collections/enums heuristically; it proves the menu tolerates empty
  services, not that it works with real ones.
- Closure is from `lunar.jar` only; `genesis`/`common` classes (e.g. `inbrlcbzrsvdpb`) are outside
  the 19,499-class corpus and were supplied as jars at runtime instead.
- `srombggdcvsrrz` (language manager) remains the one service that could not be constructed; it was
  Unsafe-allocated with empty maps and did not block `initGui`.
