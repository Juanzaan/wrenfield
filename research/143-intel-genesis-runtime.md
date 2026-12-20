# 143 - Genesis runtime: entry, Ichor pipeline, mappings, platform, game launch

Read-only research. One new file created; nothing under `crates/`, `java/` or existing
`research/*.md` was modified. Working artifacts were copied to
`%TEMP%\swarm\genesis-intel\` (scratch): the Genesis jar extracted to `genesis/`, a
Vineflower output of `com.moonsworth.lunar.genesis` + `com.moonsworth.lunar.ichor` to
`src/`, and `javap` dumps next to them.

Tags: `[LOCAL]` = read directly from a local artifact (class, bytecode, JSON, log);
`[INFERRED]` = deduced from names, call sites or surrounding context; `[WEB]` = public
documentation or a third-party write-up.

## 0. Inputs

| Input | Detail | Tag |
|---|---|---|
| `genesis-0.1.0-SNAPSHOT-all.jar` (11,245,094 bytes) | `META-INF/MANIFEST.MF`: `Main-Class: com.moonsworth.lunar.genesis.Genesis`, `Implementation-Version: 9.10.1`, `Multi-Release: true` | [LOCAL] |
| `lunar.jar` (64,877,623 bytes, same `offline/multiver` set) | Lunar's own classes, libs and 131+ `META-INF/lunar/genesis/*.json` module descriptors | [LOCAL] |
| `lunar-platform-mappings-v1_8.jar` | `lunar/lunar_named_b5_1.8.9.kin`, `v1_8_inflight_vanilla.kin`, `..._forge.kin`, `..._optifine.kin`, `..._optiforge.kin` | [LOCAL] |
| Live boot log | `%USERPROFILE%\.lunarclient\profiles\1.8\logs\ichor-boot.log` (3,824 bytes) | [LOCAL] |
| `versions.conf` (195,696 bytes) | HOCON version matrix shipped inside the Genesis jar | [LOCAL] |
| Public write-ups | gaoyu.dev "Minecraft客户端Lunar的启动机制" (2026-01-10); uku3lig "Making my mods compatible with Lunar Client" (2024-08-20); Scherso launch gist; ReverseEngineeringEnthusiasts/Lunar-Client-Reversal | [WEB] |

The classes in this jar carry a per-build obfuscation mapping, so simple names differ
between builds and between research files. Every claim below is tied to the class or
method path in *this* build.

## 1. Genesis main flow

`com.moonsworth.lunar.genesis.Genesis` is the JVM entry point.

`Genesis.main(String[])` [LOCAL]:

1. `Locale.setDefault(Locale.ROOT)`.
2. Replaces `System.out` and `System.err` with `ichor.util.HICHRCOHCCRHOHCICOOCHOIHCCHIRI`
   tee writers over the file named by `ichor.logsFile` (default `logs/ichor-boot.log`),
   the error stream in error mode.
3. `genesis.RRCRRCORICCHOHHIRCHIROOHIIOHCO.init()` - only does anything when the build
   is a production build: it calls `Sentry.init` with DSN selected by branch
   (`master` vs other), release `branch@fullGitHash`, environment, ProGuard UUID,
   sample rates 0.1 (master) / 1.0 (other), uncaught handler disabled. Build fields come
   from `genesis.HHCCIRHCCCIIRHCROHIORHIRHHIORH`, parsed from `lunarBuildData.txt`.
4. `Genesis.run(args)`.
5. On any `Throwable`: unwrap `InvocationTargetException`, print
   `An error occurred while launching Lunar Client.`, print the stack, exit **58** when a
   message in the cause chain contains `lcqt`, else exit **1**. Sentry is sent only for
   exit 1 and only when the message does not match `ichor.filteredGenesisSentries`
   (default `.*lcqt.*`); otherwise the log says it is skipped.

`Genesis.run(String[])` [LOCAL]:

1. `joptsimple.OptionParser` with `allowsUnrecognizedOptions()`; accepts the options in
   section 2.
2. Parses the OptionSet, resolves `--classpathDir` to a `Path`, `--workingDirectory` to a
   `Path`, appends `overrides` to the working directory and creates it.
3. Sets the Sentry user to `--installationId`.
4. Reads `./dump-whitelist.txt` when `--dumpClasses` is present.
5. Resolves `--partialJar` when present.
6. Splits `--ichorClassPath` and `--ichorExternalFiles` on commas.
7. `getClasspath()` = `System.getProperty("java.class.path").split(File.pathSeparator)`.
   When `--installationId` is not `not supplied`, each classpath entry is logged with a
   checksum.
8. Creates an `ichor.IRCIIHHICIHRCOCRROCOICRIHHCCHH` named `Prelaunch` over those URLs
   with the Genesis loader as parent.
9. Runs `PreLaunchLibraryBootstrap.apply(...)` through that loader (section 4), appends
   the returned library paths to the game classpath.
10. Creates a second `IRCIIHHICIHRCOCRROCOICRIHHCCHH` named `Game`, sets it as the thread
    context class loader, and runs `ClientGameBootstrap.apply(...)` through it
    (section 5).

Observed in the live log: `Bootstrap#Prelaunch` and `Bootstrap#Game` each build a
classpath resource index (30,223 entries over 7 URLs), then `Game` builds 33,290 entries
over 103 URLs after pre-launch libraries are appended. [LOCAL]

## 2. Command-line arguments

Genesis parses these with jopt-simple (`Genesis.run`) [LOCAL]:

| Argument | Required | Consumed as |
|---|---|---|
| `--version <subversion>` | in practice yes | Minecraft sub-version string (`1.8` in the live log, `1.8.9` in the descriptor). Resolved by `IHH...$IRC...get(String)`; the log prints `Launching Minecraft 1.8.9 v1_8 (parsed from 1.8)`. Absent -> `valueOf` null and the version lookup fails. |
| `--classpathDir <dir>` | in practice yes | Base directory for every jar/file key in the descriptors and for `--ichorClassPath` entries. Real launch: `C:\Users\<u>\.lunarclient\offline\multiver`. |
| `--workingDirectory <dir>` | in practice yes | Working directory; `overrides` is created under it and passed to the transform context. Real launch passes `.`. |
| `--integrationTest` | no | Boolean. Sets `ichor.testing=true` in the pipeline options and calls the Mixin audit (`HICHRCOHCCRHOHCICOOCHOIHCCHIRI...RHOCHHIRRCHHHOHOIRROIROHHHIHIO`) after pipeline construction. |
| `--ichorClassPath <a,b,...>` | no | Comma list of jar names relative to `--classpathDir`. **Does not load anything.** It is only used to build the bake-cache config hash (together with the module set and cache level) and for logging. Loading uses `-cp`. |
| `--ichorExternalFiles <a,b,...>` | no | Comma list of external files (OptiFine delta jar). Logged, passed to the context as `ichorExternalFiles`, used for file lookup in `ichor.HHCCIRH...` and for the cache hash (only entries ending `.jar`). |
| `--dumpClasses` | no | Boolean. Dumps transformed classes to `.ichor/dump/...` but only for prefixes listed in `./dump-whitelist.txt` (read by `Genesis.run`; checked by `ichor.RRCRRCORICCHOHHIRCHIROOHIIOHCO.CCCIOOHOCOCHCRIRHIIORCRIOOIRHO`). |
| `--partialJar <path>` | no | Adds an `EXTERNAL_REMAP` class source for that jar, filtered to `net.minecraft.*` and `com.mojang.*` (`ClientGameBootstrap.apply`). |
| `--installationId <id>` | no, default `not supplied` | Sentry user; also enables classpath checksum logging. No effect on class loading. |

Every argument is also forwarded to the game's `main` (section 8). That is why the live
log ends with:

```
Completely ignored arguments: [--xuid, not specified, --versionType, release,
--ichorExternalFiles, OptiFine_v1_8.jar, --ichorClassPath, ...,
--workingDirectory, ., --classpathDir, C:\Users\...\offline\multiver]
```

The game's jopt parser rejects the Genesis-only flags, and Genesis ignores that.

### 2.1 `-Dichor.*` / `-Dlunar.*` system properties

Read in Genesis and Ichor code [LOCAL]:

| Property | Default | Read by | Effect |
|---|---|---|---|
| `lunar.dataDir` | `~/.lunarclient` | `Genesis.LUNARCLIENT_DATA`, `ClientGameBootstrap.LUNARCLIENT_DATA` | Data root for `mx-cache`, textures, UI, JIT dirs. |
| `ichor.logsFile` | `logs/ichor-boot.log` | `Genesis.logs` | Tee target of stdout/stderr. |
| `ichor.prelaunchLibDir` | `./.ichor/ichormodule-libs` | `Genesis.PRELAUNCH_LIB_DIR` | Output dir for transformed pre-launch libraries. |
| `ichor.filteredGenesisSentries` | `.*lcqt.*` | `Genesis.FILTERED_ERRORS_REGEX` | Sentry suppression regex. |
| `ichor.launch.libraries` | none | `PreLaunchLibraryBootstrap.apply` | Comma list `key=value` overriding requested library versions. |
| `ichor.fabricLoaderVersion` | none | `PreLaunchLibraryBootstrap.apply` | Adds `FABRIC_LOADER` to that override map. |
| `ichor.fabric.localModPath` | `./mods/` | `ClientGameBootstrap.apply` | Passed in pipeline options. |
| `ichor.testing` | `false` | `ClientGameBootstrap.apply` | Passed in pipeline options from `--integrationTest`. |
| `ichor.debug.bakerhash` | `false` | `ClientGameBootstrap.apply` | Logs every file that enters the baker hash. |
| `ichor.debugPipelineTimings` | `false` | `ichor.OOROOCCIRCCRHOIOIORIHCHHOOCCOR` static field | Prints per-class/package/remap/nectar timings. |
| `ichor.failOnMixinError` | `true` | `ichor.RRCRRCORICCHOHHIRCHIROOHIIOHCO` static field | Mixin errors become fatal. |
| `ichor.dumpClasses` | empty | same | Semicolon list of class prefixes to dump. |
| `ichor.markClasses` | `false` | same | Adds a `@RHOCHHIRRCHHHOHOIRROIROHHHIHIO(stage, time)` annotation to transformed classes. |
| `ichor.testWriteNodesToBytes` | `false` | same | Round-trips a node to bytes before writing. |
| `ichor.prebakeClasses` | `true` | `ichor.api.IchorAPI` static field | Enables the bake cache. |
| `ichor.debug.remapper` | null | `ichor.RRCRRCORICCHOHHIRCHIROOHIIOHCO$...` | Remapper debug. |
| `ichor.fabric.intermediary` | null | `ichor.IRCIIHHICIHRCOCRROCOICRIHHCCHH` static field | Fabric intermediary flag. |
| `ichor.debugBakedClasses` / `ichor.debugPrebakedClasses` | `false` | `genesis.RCIRRO...` (Baker) | Verbose cache logging. |
| `ichor.usingIsolatedProfiles` | none | not read in Genesis/Ichor sources | Set by the launcher; consumed by Lunar lib code [INFERRED]. |

## 3. The Ichor pipeline

`ichor.OOROOCCIRCCRHOIOIORIHCHHOOCCOR` is the pipeline object.

Constructor `OOROOCCIRCCRHOIOIORIHCHHOOCCOR(List<stage>, context, ClassLoader)` [LOCAL]:

1. Rejects an empty stage list (`Must provide at least one InjectStage`).
2. Creates `stage -> CopyOnWriteArrayList<transformer>` (`IOIRRROORIHCRORHHCIHHCOOCOHHCR`)
   plus registries for mixin proxies, entry points, external files and a
   string remap table.
3. `ServiceLoader.load(ichor.HRCHROOHRIHCRCRHRIIROCIRHOIRHH.class, loader)`, collects the
   IchorModules and **sorts them** (`Collections.sort`).
4. For each module: records its id, calls `module.HHCCIRHCCCIIRHCROHIORHIRHHIORH(pipeline)` for
   the module's loaders, and `module.IRCIIHHICIHRCOCRROCOICRIHHCCHH(pipeline)` for the
   module's external-file index (`moduleId -> fileKey -> path`).
5. Calls `loader.loadIchor(pipeline)` on every loader.
6. `IOCHHHHCCOOHCROOIHHCCCHCORHHHC()` scans loader-supplied JSON for a `"mappings"`
   object and fills a `namespace -> from -> to` table (`HICRHIIIOCRIIHOOCCHIRCCOHHHORC`).

`OOROO...RCIRROCCCIIHCIHCCRHHCCHOHHHCHH(String name, byte[] bytes, ClassLoader, stage from, stage to)`
is the per-class transform entry point [LOCAL]:

1. Builds the candidate-name closure by un-mapping the requested name backwards across
   the stage list, then re-mapping each candidate forwards through every stage.
2. Looks for a cached intermediate result at some stage (`ICRRO...OHIIIOH...`); when hit,
   it resumes after that stage with the cached name and bytes.
3. Otherwise reads `.class` bytes from the running loader (or `ClassProvider` in the
   module loaders), then transforms each stage from the resume index to the end
   (`IIHHOHHIHOCRHCIOCRHIRIRROOOHCR.RCIRROCCCIIHCIHCCRHHCCHOHHHCHH(stages, loader, ...)`).
4. Returns the final class name and bytes.

Mapping direction is explicit: `IRCIIHHICIHRCOCRROCOICRIHHCCHH(stage, name)` remaps
forward; `HHCCIRHCCCIIRHCROHIORHIRHHIORH(stage, name)` un-maps backwards; `RRCR...` maps
from the start of the pipeline to a stage; `HRIOC...` maps through every stage. [LOCAL]

`ichor.IRCIIHHICIHRCOCRROCOICRIHHCCHH` (the class loader) is a parent-delegating
`URLClassLoader` [LOCAL]:

- `loadClass`: if the name is transformable (`IRCII...IRC...(name, pipeline)`), not
  excluded by the running platform, and the current stage has no mixin runtime, try
  `findClass` first; otherwise delegate to the parent.
- `findClass`: runs the pipeline, computes a `ProtectionDomain` from the source jar, and
  `defineClass`s the result.
- Implements `ichi.api.IRC...` (pipeline accessor) and
  `ichi.api.RCIR...` (`IRCRRHRCIRHIHIHROHCRRHIIHHHHCH(Set<String>)`, `isExcluded(String)`),
  plus Bombe `InheritanceProvider` and `ClassProvider`.

## 4. Pre-launch library bootstrap

`genesis.PreLaunchLibraryBootstrap.apply(record)` [LOCAL]:

1. Resets and resolves the version descriptor: `IHH...$IRC....OOCCRCRCOHIIORCCORCRCIRRROIOOR(null)`
   then `.get(mcVersionName)`; invalid name -> `IllegalArgumentException("Invalid Minecraft version: ...")`.
2. Builds the Lombok version config `HRCHROOHRIHCRCRHRIIROCIRHOIRHH` with `mcVer` and `mcId`.
3. Creates a pipeline over `(classpathDir, classpathDir, overridesDir, versionConfig,
   null, null, null, {mcVer, computeFrames})`.
4. Reads `ichor.launch.libraries` (`k=v,k=v`) and `ichor.fabricLoaderVersion` into an
   override map.
5. `download(pipeline, overrides, extraLibsDir)`: finds every
   `PreLaunchLibraryRequests` implementation with `ServiceLoader`, downloads each
   requested Maven coordinate into `<lunar.dataDir>/libraries`, then runs it through the
   pipeline and writes `<id with :.- replaced by _>-lunar-<transformerVersion>.jar` into
   the extra libs dir unless it already exists.

Those jars are appended to the game classpath by `Genesis.run`.

## 5. Game bootstrap

`genesis.ClientGameBootstrap.apply(record)` [LOCAL]:

1. Resolves the version descriptor and logs `Launching Minecraft <exact-version> <id> (parsed from <name>)`.
2. Builds the version config (`HRCHRO...`) with `mcVer` and `mcId`.
3. If `--partialJar` is set, adds an `EXTERNAL_REMAP` source filtered to
   `net.minecraft.*` / `com.mojang.*`.
4. Creates the main pipeline:
   `OOROOCCIRCCRHOIOIORIHCHHOOCCOR(List.of(stage.values()), context, gameLoader)` with
   context `ichor.HHCCIRHCCCIIRHCROHIORHIRHHIORH(classpathDir, workingDirectory,
   overridesDir, versionConfig, sources, classesToDump, ichorExternalFiles,
   {ichor.fabric.localModPath, ichor.testing, mcVer, computeFrames})`.
5. Optional Mixin audit for `--integrationTest`.
6. Builds the game classpath URLs: version game jar, version libraries, then every
   module jar from `pipeline.ICHCRHCIRCHCRIIHHCICIROCOOCHRC()`.
7. Creates the game `IchorClassLoader` (`genesis.CRRRICCRROCOHHOHIICIHORCOORRRH`), sets it
   as the thread context loader.
8. Bake cache (only when `IchorAPI.canCacheClasses()`): config hash from
   `{version descriptor, sorted module ids, classCacheLevel}`, file hash from the SHA of
   every classpath file plus overrides and external jars. Cache path
   `<classpathDir>/cache/<configHash>/<fileHash>/bake.zip`.
   `genesis.RCIRROCCCIIHCIHCCRHHCCHOHHHCHH.RCIRROCCCIIHCIHCCRHHCCHOHHHCHH(pipeline, loader, bakeZip, bakedMap, cacheLevel)`
   loads the zip if present, otherwise bakes every candidate on all cores and writes it.
9. Logs `LUNARCLIENT_STATUS_PREINIT`, `Starting game!`, branch and commit hash, then
   invokes the game main (section 8).

Live log numbers: `Config hash: 72c13d03  File hash: ff9abe7b`, `Loaded 21787 baked
classes` in ~1.1 s on a warm cache. [LOCAL]

## 6. Stages and ordering

`com.moonsworth.lunar.CRICCOOHHHCHOORCICOCOHIHOIRHOO$RCIRROCCCIIHCIHCCRHHCCHOHHHCHH` is the
stage enum implementing `ichor.CORCOCICIRIOHROHROIIOOHICCHCRR`
(`name()`, `hasMixinRuntime()`, `shouldUseParentAsMixinRuntime()`, `shouldUseClassBytes()`).
Declaration order [LOCAL]:

```
PRE_INIT, PRE_FORGE_PATCH, PRE_OPTIFINE_PATCH, FORGE_PATCH, OPTIFINE_PATCH,
POST_FORGE_PATCH, POST_OPTIFINE_PATCH, INIT, INITIAL_REMAP, POST_REMAP,
OMNIMIXIN_PROCESSING, EXTERNAL_REMAP, ACCESS_WIDEN,
PRE_META_MIXIN, META_MIXIN, POST_META_MIXIN, PRE_MIXIN, MIXIN, POST_MIXIN, FINAL
```

`javap -c` of the enum's `<clinit>` shows only two constants use the two-argument
constructor: `META_MIXIN` with `(true, true)` and `MIXIN` with `(true, false)`; every
other constant uses the no-arg constructor (mixin runtime false). [LOCAL]

Within a stage, transformers run in registration order (a `CopyOnWriteArrayList`), and
the stage list order defines the overall class transform order. [LOCAL]

## 7. Mixin and transformer discovery

- **Modules**: `ServiceLoader` over `ichor.HRCHROOHRIHCRCRHRIIROCIRHOIRHH`, then
  `Collections.sort`. Priority is `HRCHRO...HRCHRO...()`'s enum
  `PRE_INIT < INIT < NORMAL < LATE < LAST` compared through `compareTo` [LOCAL].
  The Genesis jar ships two module service files (one for `com.moonsworth.lunar.CRIC...
  .IRC...`, one for lunar-lib classes).
- **Loaders**: each module returns `List<ichor.RIOOCHICIHRHOHCCCCCHOCCCOHCRHI>`; each loader
  is registered and `loadIchor` is called. The Mixin-capable loaders add a
  `RIOO...RRCRRCORICCHOHHIRCHIROOHIIOHCO` to `CCOICROHIIHCCRRRRCCICIRCCHCHRO()`.
- **Mixin runtime setup**: `RRCR...OOROOCCIRCCRHOIOIORIHCHHOOCCOR` creates one
  `IchorClassLoader`-backed mixin runtime per mixin-capable stage/loader pair
  (`hasMixinRuntime()`), initialises it (`MixinBootstrap.init`), then calls
  `registerMixins(List<String>)` and `setMixinDecorations(List<String>, Map)` for the
  configs the module supplies, and finally `gotoDefaultPhase()`. [LOCAL]
- **Mixin config names** come from the module's `lunar_*.json` descriptor:
  `mixins[].config` values such as `mixins.lunar_lib-core_legacy.json`, with
  `runtime: MIXIN | META_MIXIN`, `platform: all | fabric | forge | neoforge | optifine`,
  and a `versions: {min,max}` range. [LOCAL] The descriptor schema was already catalogued
  in `research/24-lunar-genesis-feature-map.md`; the runtime fields here match.
- **Config ordering**: the descriptor list order is preserved into
  `registerMixins(List)` [INFERRED: list is passed unchanged by
  `IRC...RCIR...RCIRRO...`], and Mixin processes configs in registration order. Stages
  separate meta-mixins (earlier) from normal mixins.
- **Transformer ordering inside a mixin transformer**: `CRRRICCRROCOHHOHIICIHORCOORRRH`
  reflects injector methods, walks the class hierarchy from the module class up, reverses
  the classes, and orders handlers by the declaration index of each method
  (`RIOOCHI...`), i.e. source declaration order of the mixin, not alphabetical. [LOCAL]

## 8. Mapping application

The platform mappings jar is a first-class classpath entry and sits immediately after
`common` in the real classpath (`... common-0.1.0-SNAPSHOT-all-nomappings.jar,
lunar-platform-mappings-v1_8.jar, optifine..., legacy..., lunar-lang.jar, genesis...,
lunar.jar`) [LOCAL log].

- The version descriptor reads mapping resources through the game loader:
  `ichor.CRRRICCRROCOHHOHIICIHORCOORRRH.RCIRROCCCIIHCIHCCRHHCCHOHHHCHH(versionFile, Function<Reader, MappingsReader>)`
  and `IRCII...` (Lorenz `MappingsReader`). [LOCAL]
- `.kin` is Lunar's mapping container; the jar holds a named set
  (`lunar_named_b5_1.8.9.kin`) plus per-platform inflight corrections
  (`v1_8_inflight_vanilla|forge|optifine|optiforge.kin`). [LOCAL files; INFERRED format/reader]
- The base and inflight MappingSets are merged with Lorenz
  `MappingSetMerger.create(...).merge()`; the handler deliberately keeps only selected
  classes/members (it names `com/mojang/blaze3d/`, `LayeredDraw$Layer`,
  `PackSelectionModel$Entry`, and filters `newInstance`, `close`, `open`, `mode`,
  and `getBuffer$v1_16_1` below a version threshold). [LOCAL]
- The merged MappingSet is handed to Mixin as a remapper
  (`...HRCHRO...IRCII...` constructor with `MappingSet` and a class-name filter that
  excludes `com/moonsworth/lunar/bridge/`). [LOCAL]
- Stage remap is bidirectional: forward `IRCII...`, reverse `HHCCIR...`. The pipeline
  computes a closure of names across stages before looking up bytes, so a class is found
  under its obfuscated, intermediate or named name. [LOCAL]
- Refmaps: module JSON `"mappings"` entries are loaded into
  `namespace -> from -> to` and used by `HHIOCIRHCHIRHHRIRCHOIRORHCRCRI(namespace, value)`.
  [LOCAL]
- `.kin` files are exposed through Lorenz's `MappingFormat` service. The Genesis jar's
  service file lists the standard SRG/CSRG/TSRG/XSRG formats; the `.kin` format itself is
  registered from Lunar's lib code in `lunar.jar`. [LOCAL service file; INFERRED .kin reader]

## 9. Platform handle installation

The "platform" is the resolved Minecraft version descriptor plus the module set.

1. **`versions.conf`** (inside the Genesis jar) is HOCON. `version { ... }` holds
   defaults: `launch-class: "net.minecraft.client.main.Main"`, `core-opengl: false`,
   `optifine: null`, `deobfuscated: false`, etc. Each version block inherits a base
   (`legacy`, `modern`, ...) and overrides fields. `v1_8` is `${legacy}` with
   `ordinal: 1`, `major-version: "1.8"`, `exact-version: "1.8.9"`, `asset-index: "1.8"`,
   `optifine: "HD_U_M6_pre2"`, a dependency list, and a `modules` matrix
   (`lunar`, `lunar-noOF`, `forge` combinations). [LOCAL]
2. **Registry install**: `IHH...$IRC...` static init reads `versions.conf` once from its
   own class loader (`ClassLoader.getResourceAsStream("versions.conf")`), parses it with
   Typesafe Config, and builds the static version constants and `id -> descriptor` map.
   `OOCCRCRCOHIIORCCORCRCIRRROIOOR(Path)` resets/initialises the registry; `get(String)`
   resolves a name (`1.8` -> `v1_8`). Missing resource message: `The question is, why is
   versions.conf missing from the jar?`. [LOCAL javap]
3. **Descriptor into the pipeline**: `ClientGameBootstrap.apply` puts the descriptor's
   `mcVer` and `computeFrames` into the context options and passes the descriptor as the
   `HRCHRO...` version config. Module gating uses `pipeline.hasModule(id)` over the
   `ServiceLoader`-discovered module ids (e.g. `fabric`, `forge`, `optifine`), which is
   what selects platform-specific mixin entries (`hasModule("fabric")` also triggers
   Fabric pre-launch). [LOCAL]
4. **Class-loader handle**: `OOROO...CORCOCICIRIOHROHROIIOOHICCHCRR(ClassLoader)` is
   called on every transform; when the running loader changes it calls
   `api.RCIR...IRCRRHRCIRHIHIHROHCRRHIIHHHHCH(Set<String>)` with the set of module and
   loader class names. `isExcluded(String)` is consulted by the loader's `loadClass`.
   [LOCAL]
5. **Mixin platform handle**: `RIOO...IRC...CRRRICCRROCOHHOHIICIHORCOORRRH` extends
   Mixin's `MixinServiceAbstract`; `getName()` = `Ichor`; `getInitialPhase()` = `PREINIT`;
   `getPrimaryContainer()` = `ContainerHandleURI` of the service jar; `getPlatformAgents()`
   returns an empty list; `getMin/MaxCompatibilityLevel()` = `JAVA_21`; `init()` registers
   the error handler, installs a `MixinProxyImpl` into the loader and initialises
   MixinExtras. `prepare()` forces side `CLIENT`. [LOCAL]
6. **Mixin runtime stage**: only `META_MIXIN` (sandboxed) and `MIXIN` (parent runtime)
   report a mixin runtime; `gotoDefaultPhase()` is called after configs are registered.
   [LOCAL]

## 10. Game main invocation

In `genesis.ClientGameBootstrap.apply` [LOCAL]:

```java
Class<?> mainClass = Class.forName(version.ORIRIIOCIHRHIHHICHIRIRHICRICRC(), true, gameLoader);
Method main = mainClass.getMethod("main", String[].class);
HashMap<String,String> launch = getLaunchArguments(version);
...
main.invoke(null, flatArgs);
```

`getLaunchArguments` supplies defaults: `--version "Lunar Client"`, `--accessToken 0`,
`--assetIndex <descriptor asset index>`, `--userProperties {}`, `--gameDir <version data dir>`,
`--assetsDir <data dir>/assets`, `--texturesDir <lunar.dataDir>/textures`,
`--uiDir <lunar.dataDir>/ui`, `--jitDir <lunar.dataDir>/jit`, and
`--webosrDir <last java.library.path entry>/web`. [LOCAL]

Then the original Genesis argv is scanned: a token starting with `--` is kept standalone
when it is last or followed by another `--`; otherwise the next token becomes its value in
the map. `--gameDir <x>` additionally sets `--assetsDir <x>/assets/`. Finally the map is
flattened (flag, value, flag, value, ...) followed by the standalone flags and passed to
`main`. This is why launcher-supplied `--gameDir`, `--width`, `--server`, etc. override
Genesis defaults, and why Genesis-only flags reach the game and are ignored.

The launch class is `net.minecraft.client.main.Main` by default in `versions.conf`
(v1_8 does not override it). [LOCAL]

## 11. Where an external agent (`-agentpath`) fits

- Genesis and Ichor contain **no** handling of `-agentpath`, `-javaagent`, `premain`,
  `agentmain` or `Instrumentation`. A full scan of the decompiled `com.moonsworth.lunar.genesis`
  and `com.moonsworth.lunar.ichor` sources finds only an unrelated `User-Agent` HTTP
  header. [LOCAL negative finding]
- Ichor explicitly does **not** support Mixin agent classes:
  `RIOO...IRC...HHCCIR...findAgentClass` throws
  `ClassNotFoundException("Ichor doesn't support Mixin Agent Classes. Tried to find ...")`,
  and the mixin service returns no platform agents. [LOCAL]
- A `-agentpath` is a JVM option, processed before `Genesis.main`. Its `Agent_OnLoad`
  runs first and its `ClassFileLoadHook` sees every class definition, including classes
  defined by `IchorClassLoader.defineClass`. It is not a Genesis extension point and
  does not need one.
- Dynamic attach is blocked: the launcher passes `-XX:+DisableAttachMechanism`
  (`crates/ojbs-launch/src/genesis.rs`). The agent must be on the command line.
- Our launcher places `-agentpath:<dll>[=<options>]` after the fixed `-D` properties and
  before `-cp` / the main class (`crates/ojbs-launch/src/genesis.rs`, `build_plan`).
  [LOCAL]
- The public launch gist does the same with `-javaagent:<jar>` before the main class.
  [WEB]

## 12. Launcher provides vs Genesis does itself

| Launcher must provide | Genesis does itself |
|---|---|
| A Java runtime (17+ for legacy; this jar targets Java 21 bytecode compat) | Logging tee, Sentry init, error exit codes |
| Full `-cp` in the order the descriptors expect (platform mappings early, `lunar.jar` last) | Parses its own CLI options |
| `--classpathDir` pointing at `offline/multiver` | Resolves the Minecraft version from `versions.conf` |
| `--workingDirectory` (`.`; `overrides` is created under it) | Downloads and transforms pre-launch libraries via Maven |
| `--version <subversion>` (`1.8`) | Builds the Ichor pipeline, modules, stages, mappings and mixins |
| `--ichorClassPath` / `--ichorExternalFiles` (cache key and OptiFine delta) | Creates the game class loader and transforms classes |
| Natives dir (`-Djava.library.path`), UI dir, textures/jit dirs | Bakes or loads the class cache |
| `--gameDir`, `--assetsDir`, `--assetIndex`, account args, width/height | Supplies default game args and invokes `net.minecraft.client.main.Main` |
| `--installationId`, optional `--launchId`, `--ipcPort` | Forwards all argv to the game main |
| JVM flags/properties (WebOSR URL, `-Dichor.*`, module opens/exports, `-XX:+DisableAttachMechanism`) | GameIPC identity values are consumed by Lunar libs, not by Genesis |
| `-agentpath` if an external agent is wanted | - |
| `accounts.json` offline entry when token is `0` (launcher-side swap) | - |

## 13. Version drift notes

- An older public decompile (gaoyu.dev, Jan 2026) shows the same `Genesis.main`/`run`
  shape with different obfuscated names and an extra `--launcherVersion` option; this
  9.10.1 build does not parse that option but accepts it as unrecognized. [WEB vs LOCAL]
- `research/41-lunar-ichor-patching-re.md` recorded an older build whose stage enum was
  `com.moonsworth.lunar.hhiwqtlrnkghlk.tgsatnbfwjekep`; this build's equivalent is
  `com.moonsworth.lunar.CRICCOOHHHCHOORCICOCOHIHOIRHOO.RCIRROCCCIIHCIHCCRHHCCHOHHHCHH`.
  The stage list and order match. [LOCAL]
- `research/41` also records the Genesis entry line from an older log that mentioned
  `lunar.platform=genesis` and a classpath file; this 9.10.1 `Genesis.run` reads
  `java.class.path` directly and has no such line. Treat older notes as build-specific.

## 14. Top 10 facts for the hosted path and the Genesis launch mode

1. **Genesis is the JVM main class; the game is a reflective call inside the same JVM.**
   There is no second process and no relaunch. A hosted/launch-mode path must own the
   Genesis process, not a Minecraft process.
2. **`-cp` is the only source of loaded classes.** `--ichorClassPath` only feeds the bake
   cache hash. Getting the classpath order right (platform mappings early, `lunar.jar`
   last) is the whole game.
3. **`--classpathDir` is the root of every descriptor file key.** A jar that is on `-cp`
   but not under `--classpathDir` can still load, but module/mixin/external-file lookups
   fail.
4. **The platform mappings jar must be on the classpath for v1_8.** It carries the named
   and inflight `.kin` sets that the version descriptor merges before Mixin sees them.
5. **The platform handle is `versions.conf`.** It defines the launch class, libraries,
   OptiFine version, asset index and the module matrix; everything else keys off the
   resolved descriptor.
6. **Mixin runtimes exist only at `META_MIXIN` and `MIXIN`.** All other stages are plain
   ASM transformers; ordering is stage order, then registration order.
7. **The bake cache is content-addressed.** `<configHash>/<fileHash>/bake.zip`; a warm
   cache turns a ~22k-class bake into a ~1 s load. Hosted runs should persist or pre-seed
   the cache per install.
8. **`-XX:+DisableAttachMechanism` is set by the launcher.** Any external agent must be
   `-agentpath` on the command line; dynamic attach will not work.
9. **Genesis has no agent hooks and Ichor rejects Mixin agent classes.**
   Our agent rides at JVMTI level, before Genesis, and sees Ichor-defined classes through
   `ClassFileLoadHook`.
10. **Genesis forwards all argv to the game main and then merges them over its own
    defaults.** Launcher args win; `--gameDir` also rewrites `--assetsDir`. The trailing
    "Completely ignored arguments" line is expected, not an error.
