# Intel: JVM internals for the Java adapter and agent (Java 8 / 17 / 21)

**Date:** 2026-12-19. **Worker:** web-intel agent 3.
**Mission:** document the JVM-internals surface the Java adapter and JVMTI agent will need across Java 8, 17 and 21 - class loading and the module system, JNI, MethodHandles/VarHandles, the `Unsafe` removal path, CDS/AppCDS, JVMTI retransform limits, bytecode verification and instrumentation pitfalls - with exact APIs, version availability and where our code would use each one.
**Scratch:** `%TEMP%\swarm\future3\` (spec pages and OpenJDK sources read as text only; nothing was executed).
**Writes:** this file only. No `crates/`, `java/` or existing `research/*.md` was modified.

**Tags.** `[WEB Sn]` = verified this pass against source Sn in §1. `[LOCAL]` = read from this repo or from the local JDK 21 installation (`C:\Users\jpzan\tools\jdk-21.0.12.1+1`). `[DOC 110]` / `[DOC 100]` / `[DOC 106]` = already established in that dossier and not re-verified here. `[INFERRED]` = reasoned consequence, not directly observed. `no-data` = searched, nothing authoritative found.
**Overlap note.** `research/110-intel-java-runtime-pitfalls.md` already covers `DefineClass` loader visibility, stack-map `VerifyError`s, JVMTI breakpoint overhead and JNI reference discipline. This file does not repeat its evidence; it adds the Java 8/17/21 version matrix, module-system mechanics, the `Unsafe` removal path, CDS/AppCDS, and the exact retransform/verification/instrumentation contracts, and points back at 110 where the detail already exists.

---

## 0. Headline

- **Three runtimes, three different worlds.** Java 8: no modules, no `VarHandle`, no hidden classes, `sun.misc.Unsafe` in `rt.jar`. Java 17: strong encapsulation by default, `VarHandle`, hidden classes, default CDS archive. Java 21: adds virtual threads and a JVMTI capability for them. Every modern API in this file needs a version gate in the helper because the helper must still load on Java 8 [WEB S2/S3/S14/S36][LOCAL].
- **Class file versions are 52 (Java 8), 61 (Java 17), 65 (Java 21)** [WEB S2, S3]. 1.8.9 Minecraft classes are major 52 and therefore must pass the type-checking verifier with `StackMapTable` [DOC 110 §7].
- **`JVMTI_VERSION_1_0` is the portable `GetEnv` request.** JDK 21's header defines `1_0=0x30010000`, `1_1=0x30010100`, `1_2=0x30010200`, `9=0x30090000`, `11=0x300B0000`, `19=0x30130000`, `21=0x30150000`; asking for 21 on a Java 8 VM fails, asking for 1.0 on 21 succeeds [LOCAL S10][INFERRED].
- **`RetransformClasses` is body-only.** It may change method bodies, the constant pool and attributes; it must not add/remove/rename fields or methods, change signatures, modifiers or inheritance, or change `NestHost`/`NestMembers`/`Record`/`PermittedSubclasses`. Violations return JVMTI errors 63-72 [WEB S8].
- **`ClassFileLoadHook` output must come from JVMTI `Allocate`.** The VM frees it with `Deallocate`; a Rust-owned buffer handed to the VM is a use-after-free [WEB S8]. Our `set_transformed_class` path is the place that owns this rule [LOCAL `crates/ojbs-agent/src/lib.rs:4545-4609`].
- **Module walls apply to named modules, not to the game.** Minecraft is on the class path, therefore in an unnamed module, and `Module.isOpen` always returns true for an unnamed module [WEB S14][DOC 110 §4]. `--add-opens` is needed for JDK internals (`java.base/java.lang`), not for `net.minecraft.*`.
- **`privateLookupIn` + `VarHandle` is the supported replacement for hot reflection on Java 9+**, but `privateLookupIn` still needs the target package to be open to the caller; game packages are, JDK packages are not [WEB S34/S35/S36].
- **`Unsafe` is not gone, but the memory-access half is on a removal path.** `Unsafe.defineClass` was removed in JDK 11, `defineAnonymousClass` in JDK 17; memory-access methods were terminally deprecated in JDK 23 (JEP 471) and warn by default in JDK 24 (JEP 498, `--sun-misc-unsafe-memory-access`) [WEB S26/S27/S54].
- **CDS and agents conflict.** Dumping a static archive with a Java agent needed `-XX:+AllowArchivingWithJavaAgent` (JDK 12-25, removed 26); a native JVMTI agent was not supported during CDS dumping before JDK 26; and an agent that appends to the bootstrap path limits sharing to boot-loader classes [WEB S47/S48/S50].
- **Virtual threads change thread assumptions.** On JDK 21, `GetAllThreads` returns only platform threads, several JVMTI functions return `JVMTI_ERROR_UNSUPPORTED_OPERATION` for virtual threads, and `SuspendAllVirtualThreads` (position 118) needs `can_support_virtual_threads` + `can_suspend` [WEB S9][LOCAL S10].
- **JNI native access starts warning in JDK 24.** JEP 472 warns for `System.loadLibrary`/`System.load`/`Runtime.load*` and for classes that declare native methods; `--enable-native-access=ALL-UNNAMED` (or a module list) opts in, and `--illegal-native-access=allow|warn|deny` controls the response (default `warn` in 24). JNI itself is not deprecated [WEB S29].
- **AutoCreateSharedArchive exists on 21.** `-XX:+AutoCreateSharedArchive -XX:SharedArchiveFile=app.jsa` (JDK 19+) creates or refreshes a dynamic archive at exit, but only with `-Xshare:auto`, never with `-Xshare:on` [WEB S46].

---

## 1. Sources

License note: OpenJDK source files are GPL-2.0 with the Classpath Exception; Oracle specifications and tool docs are Oracle documentation; JEP texts are public OpenJDK process documents. Secondary blogs are marked as such.

| # | Source | URL | Version / date | Tag |
|---|---|---|---|---|
| S1 | JVMS 8, chapter 4 (class file format, verification, Code attribute) | https://docs.oracle.com/javase/specs/jvms/se8/html/jvms-4.html | Java SE 8 | [WEB] |
| S2 | JVMS 17, chapter 4 | https://docs.oracle.com/javase/specs/jvms/se17/html/jvms-4.html | Java SE 17 | [WEB] |
| S3 | JVMS 21, chapter 4 | https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html | Java SE 21 | [WEB] |
| S4 | JNI Specification 17, functions (`DefineClass`, `FindClass`, refs, arrays, critical arrays, `GetModule`) | https://docs.oracle.com/en/java/javase/17/docs/specs/jni/functions.html | Java SE 17 | [WEB] |
| S5 | JNI Specification 17, design overview (exceptions, threads) | https://docs.oracle.com/en/java/javase/17/docs/specs/jni/design.html | Java SE 17 | [WEB] |
| S6 | OpenJDK 17u `jni.h` (`JNI_VERSION_*`, `JNI_COMMIT`, `JNI_ABORT`, ref types) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.base/share/native/include/jni.h | jdk17u | [WEB] |
| S7 | JVMTI 1.2.3 specification (Java 8) | https://docs.oracle.com/javase/8/docs/platform/jvmti/jvmti.html | JVMTI 1.2.3 | [WEB] |
| S8 | JVMTI 17 specification (`RetransformClasses`, `ClassFileLoadHook`, capabilities, module functions) | https://docs.oracle.com/en/java/javase/17/docs/specs/jvmti.html | JVMTI 17 | [WEB] |
| S9 | JVMTI 21 specification (same plus virtual-thread functions) | https://docs.oracle.com/en/java/javase/21/docs/specs/jvmti.html | JVMTI 21 | [WEB] |
| S10 | Local JDK 21 `include/jvmti.h` (version constants, error codes, capability bits, module function table) | `C:\Users\jpzan\tools\jdk-21.0.12.1+1\include\jvmti.h` | JDK 21.0.12.1+1 | [LOCAL] |
| S11 | JEP 261: Module System | https://openjdk.org/jeps/261 | JDK 9 | [WEB] |
| S12 | JEP 396: Strongly Encapsulate JDK Internals by Default | https://openjdk.org/jeps/396 | JDK 16 | [WEB] |
| S13 | JEP 403: Strongly Encapsulate JDK Internals | https://openjdk.org/jeps/403 | JDK 17 | [WEB] |
| S14 | OpenJDK 17u `Module.java` (`isOpen`, `addOpens`, `addExports`, `addReads`) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.base/share/classes/java/lang/Module.java | jdk17u | [WEB] |
| S15 | OpenJDK 17u `ClassLoader.java` (built-in loader hierarchy) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.base/share/classes/java/lang/ClassLoader.java | jdk17u | [WEB] |
| S16 | OpenJDK 8u `Launcher.java` (`AppClassLoader`/`ExtClassLoader` extend `URLClassLoader`) | https://raw.githubusercontent.com/openjdk/jdk8u/master/jdk/src/share/classes/sun/misc/Launcher.java | jdk8u | [WEB] |
| S17 | OpenJDK 17u `ClassLoaders.java` (`AppClassLoader`/`PlatformClassLoader` extend `BuiltinClassLoader`) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.base/share/classes/jdk/internal/loader/ClassLoaders.java | jdk17u | [WEB] |
| S18 | `java` launcher documentation 17 (`--add-opens`, `--add-exports`, `--add-reads`, `--patch-module`, `--illegal-access` obsolete) | https://docs.oracle.com/en/java/javase/17/docs/specs/man/java.html | Java SE 17 | [WEB] |
| S19 | JEP 310: Application Class-Data Sharing | https://openjdk.org/jeps/310 | JDK 10 | [WEB] |
| S20 | JEP 341: Default CDS Archives | https://openjdk.org/jeps/341 | JDK 12 | [WEB] |
| S21 | JEP 350: Dynamic CDS Archives | https://openjdk.org/jeps/350 | JDK 13 | [WEB] |
| S22 | Oracle JDK 17 Class Data Sharing guide | https://docs.oracle.com/en/java/javase/17/vm/class-data-sharing.html | Java SE 17 | [WEB] |
| S23 | Oracle JDK 8 Class Data Sharing guide | https://docs.oracle.com/javase/8/docs/technotes/guides/vm/class-data-sharing.html | Java SE 8 | [WEB] |
| S24 | JDK 11 `java` tool documentation (UseAppCDS obsolete, AppCDS enabled automatically) | https://docs.oracle.com/en/java/javase/11/tools/java.html | JDK 11 | [WEB] |
| S25 | Oracle JDK 8u40 release notes (AppCDS commercial/experimental) | https://www.oracle.com/java/technologies/javase/8u40-relnotes.html | 8u40 | [WEB] |
| S26 | JEP 471: Deprecate the Memory-Access Methods in `sun.misc.Unsafe` for Removal | https://openjdk.org/jeps/471 | JDK 23 | [WEB] |
| S27 | JEP 498: Warn upon Use of Memory-Access Methods in `sun.misc.Unsafe` | https://openjdk.org/jeps/498 | JDK 24 | [WEB] |
| S28 | JEP 454: Foreign Function & Memory API | https://openjdk.org/jeps/454 | JDK 22 | [WEB] |
| S29 | JEP 472: Prepare to Restrict the Use of JNI | https://openjdk.org/jeps/472 | JDK 24 | [WEB] |
| S30 | JEP 451: Prepare to Disallow the Dynamic Loading of Agents | https://openjdk.org/jeps/451 | JDK 21 | [WEB] |
| S31 | JEP 193: Variable Handles | https://openjdk.org/jeps/193 | JDK 9 | [WEB] |
| S32 | JEP 274: Enhanced Method Handles | https://openjdk.org/jeps/274 | JDK 9 | [WEB] |
| S33 | JEP 371: Hidden Classes | https://openjdk.org/jeps/371 | JDK 15 | [WEB] |
| S34 | `MethodHandles` javadoc 17 (`privateLookupIn`, `arrayElementVarHandle`, `byteArrayViewVarHandle`, `byteBufferViewVarHandle`, loop combinators) | https://docs.oracle.com/en/java/javase/17/docs/api/java.base/java/lang/invoke/MethodHandles.html | Java SE 17 | [WEB] |
| S35 | `MethodHandles.Lookup` javadoc 17 (`defineClass`, `defineHiddenClass`, `findVarHandle`, final-field rules) | https://docs.oracle.com/en/java/javase/17/docs/api/java.base/java/lang/invoke/MethodHandles.Lookup.html | Java SE 17 | [WEB] |
| S36 | `VarHandle` javadoc 17 (access modes, fences, read-only variables) | https://docs.oracle.com/en/java/javase/17/docs/api/java.base/java/lang/invoke/VarHandle.html | Java SE 17 | [WEB] |
| S37 | OpenJDK 17u `Instrumentation.java` (`redefineModule`, transformer registration, `retransformClasses`) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.instrument/share/classes/java/lang/instrument/Instrumentation.java | jdk17u | [WEB] |
| S38 | OpenJDK 17u `ClassFileTransformer.java` (ordering, `classfileBuffer` must not be modified, redefinition semantics) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.instrument/share/classes/java/lang/instrument/ClassFileTransformer.java | jdk17u | [WEB] |
| S39 | OpenJDK 17u `java.lang.instrument` package summary (manifest attributes, agent lifecycle) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.instrument/share/classes/java/lang/instrument/package-info.java | jdk17u | [WEB] |
| S40 | OpenJDK 8u `sun.misc.Unsafe.java` (`defineClass`, `defineAnonymousClass`) | https://raw.githubusercontent.com/openjdk/jdk8u/master/jdk/src/share/classes/sun/misc/Unsafe.java | jdk8u | [WEB] |
| S41 | OpenJDK 17u `sun.misc.Unsafe.java` | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/jdk.unsupported/share/classes/sun/misc/Unsafe.java | jdk17u | [WEB] |
| S42 | OpenJDK 21u `sun.misc.Unsafe.java` (`objectFieldOffset` deprecated since 18) | https://raw.githubusercontent.com/openjdk/jdk21u/master/src/jdk.unsupported/share/classes/sun/misc/Unsafe.java | jdk21u | [WEB] |
| S43 | OpenJDK 17u `jdk.unsupported/module-info.java` (exports and opens `sun.misc`, `sun.reflect`) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/jdk.unsupported/share/classes/module-info.java | jdk17u | [WEB] |
| S44 | JEP 444: Virtual Threads | https://openjdk.org/jeps/444 | JDK 21 | [WEB] |
| S45 | JEP 442: Foreign Function & Memory API (Third Preview) | https://openjdk.org/jeps/442 | JDK 21 | [WEB] |
| S46 | JDK-8261455: automatically generate the CDS archive (`-XX:+AutoCreateSharedArchive`) | https://bugs.openjdk.org/browse/JDK-8261455 | JDK 19 | [WEB] |
| S47 | Platform Notes - "The OpenTelemetry agent and JDK 25's AOT cache don't mix" (secondary; CDS + agent measurements) | https://platformnotes.dev/posts/aot-agents/ | 2026-11-04 | [WEB] secondary |
| S48 | leyden-dev mailing list reply on CDS/AOT dumping with JVMTI agents (secondary) | https://mail.openjdk.org/pipermail/leyden-dev/attachments/20260129/9be251b2/attachment.htm | 2026-01-29 | [WEB] secondary |
| S49 | JDK-8193213: make the `UseAppCDS` option obsolete | https://bugs.openjdk.org/browse/JDK-8193213 | JDK 11 | [WEB] |
| S50 | JDK-8362561: remove diagnostic option `AllowArchivingWithJavaAgent` | https://bugs.openjdk.org/browse/JDK-8362561 | JDK 26 | [WEB] |
| S51 | Oracle migration guide, JDK 8 to later releases (`--add-opens`/`--add-exports`) | https://docs.oracle.com/en/java/javase/17/migrate/migrating-jdk-8-later-jdk-releases.html | Java SE 17 | [WEB] |
| S52 | JEP 220: Modular Run-Time Images | https://openjdk.org/jeps/220 | JDK 9 | [WEB] |
| S53 | JEP 122: Remove the Permanent Generation | https://openjdk.org/jeps/122 | JDK 8 | [WEB] |
| S54 | JDK 17 release notes (removal of `Unsafe::defineAnonymousClass`) | https://www.oracle.com/java/technologies/javase/17-relnote-issues.html | JDK 17 | [WEB] |
| S55 | JDK-8297106: remove `-Xcheck:jni` local-reference capacity checking | https://bugs.openjdk.org/browse/JDK-8297106 | OpenJDK bug (post-8) | [WEB] |
| S56 | JDK-8046668: excessive `-Xcheck:jni` local-ref warnings | https://bugs.openjdk.org/browse/JDK-8046668 | OpenJDK bug (post-8) | [WEB] |
| S57 | OpenJDK 17u `java.base/module-info.java` (`jdk.internal.misc` export targets) | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/java.base/share/classes/module-info.java | jdk17u | [WEB] |
| S58 | JEP 412: Foreign Function & Memory API (Incubator) | https://openjdk.org/jeps/412 | JDK 17 | [WEB] |

---

## 2. Version matrix

| Surface | Java 8 | Java 17 | Java 21 | Source |
|---|---|---|---|---|
| Class file version | 52 | 61 | 65 | [WEB S2, S3] |
| Module system | none | JPMS (since 9) | JPMS | [WEB S11] |
| Built-in loaders | Bootstrap / Extension / System | Bootstrap / Platform / System | Bootstrap / Platform / System | [WEB S15, S16, S17] |
| System loader type | `sun.misc.Launcher$AppClassLoader extends URLClassLoader` | `jdk.internal.loader.ClassLoaders$AppClassLoader extends BuiltinClassLoader` | same as 17 | [WEB S16, S17] |
| `ClassLoader.getPlatformClassLoader()` | absent | present (since 9) | present | [WEB S15] |
| `Class.getModule()` / `Module` | absent | present (since 9) | present | [WEB S14] |
| `MethodHandles.privateLookupIn` | absent | present (since 9) | present | [WEB S34] |
| `Lookup.defineClass` | absent | present (since 9) | present | [WEB S35] |
| `Lookup.defineHiddenClass` | absent | present (since 15) | present | [WEB S35, S33] |
| `VarHandle` | absent | present (since 9) | present | [WEB S36, S31] |
| `sun.misc.Unsafe` location | `rt.jar` | `jdk.unsupported` module | `jdk.unsupported` module | [WEB S43] |
| `Unsafe.defineClass` | present | removed (JDK 11) | removed | [WEB S26, S54] |
| `Unsafe.defineAnonymousClass` | present | removed (JDK 17) | removed | [WEB S40, S54] |
| CDS default archive | no (manual dump) | yes (since 12) | yes | [WEB S22] |
| AppCDS | Oracle 8u40 commercial; OpenJDK 10 | open, automatic | open, automatic | [WEB S19, S25] |
| `-XX:ArchiveClassesAtExit` | absent | present (since 13) | present | [WEB S21] |
| `-XX:+AutoCreateSharedArchive` | absent | absent | present (since 19) | [WEB S46] |
| JVMTI version constants | 1.0, 1.1, 1.2 | release-specific (header) | 1.0, 1.1, 1.2, 9, 11, 19, 21 in the JDK 21 header | [LOCAL S10] |
| JNI max version constant | `JNI_VERSION_1_8` | `JNI_VERSION_10` (GetVersion returns it for 10+) | `JNI_VERSION_10` | [WEB S4, S6] |
| Virtual threads | absent | absent | final (JEP 444) | [WEB S44] |
| FFM API | absent | incubator (JEP 412) | third preview (JEP 442) | [WEB S58, S45, S28] |

**Practical reading.** A helper jar compiled once for Java 8 (`major 52`) loads on all three runtimes. It must not link Java 9+ types in a class that is loaded on Java 8 - a method that mentions `VarHandle` in its descriptor or body will fail at class load/verification with `NoClassDefFoundError: java/lang/invoke/VarHandle`, not at the call site [INFERRED from JVM resolution rules]. Put Java 9+ code in a separate class that is only loaded after a version check.

---

## 3. Class loading and the module system

### 3.1 Loader hierarchy: Java 8 vs Java 9+

**Java 8** [WEB S16]:

```
Bootstrap (null; rt.jar, i18n, charsets)
  -> Extension (sun.misc.Launcher$ExtClassLoader extends URLClassLoader; jre/lib/ext)
       -> System/App (sun.misc.Launcher$AppClassLoader extends URLClassLoader; -classpath)
```

- `ClassLoader.getSystemClassLoader()` returns the app loader.
- Casting it to `URLClassLoader` works on 8 and is a common way to add jars.
- `java.ext.dirs`, `-Djava.endorsed.dirs` and `-Xbootclasspath/p` are Java 8 mechanisms; they are removed in 9+ [WEB S52][INFERRED for the option names].

**Java 9+** [WEB S15, S17]:

```
Bootstrap (null; java.base and other system modules)
  -> Platform (jdk.internal.loader.ClassLoaders$PlatformClassLoader extends BuiltinClassLoader)
       -> System/App (jdk.internal.loader.ClassLoaders$AppClassLoader extends BuiltinClassLoader; -classpath)
```

- `ClassLoader.getPlatformClassLoader()` is the public way to reach the middle loader (since 9) [WEB S15].
- `getSystemClassLoader().getParent()` is the platform loader, not the extension loader [WEB S15].
- Casting the system loader to `URLClassLoader` throws `ClassCastException` on 9+ [INFERRED from S17: `AppClassLoader extends BuiltinClassLoader`, which does not extend `URLClassLoader`].
- `sun.misc.Launcher` is internal/encapsulated on 9+; do not reference it [INFERRED from JEP 261/403].
- `-Xbootclasspath/a:` still exists (append); `-Xbootclasspath/p:` (prepend) does not [WEB S18, S52].
- `ClassLoader.getUnnamedModule()` and `Class.getModule()` are the new introspection points (since 9) [WEB S14].

**Our code.** `java/ojbs-helper/src/ojbs/ingame/Boot.java:27-58` keeps a `ByteLoader extends ClassLoader` whose parent is `ClassLoader.getSystemClassLoader()` (line 224) and defines embedded helper classes with `defineClass(name, bytes, 0, bytes.length)`. That is the correct shape on both 8 and 17: the child loader sees the game classes through the app loader, and the helper classes are not polluted by the game's signed jar. `Boot.java:1932-1938` then builds a `URLClassLoader` for Lunar's jars with `Boot.class.getClassLoader()` as parent - that still works on 17 because `URLClassLoader` remains a public class even though the system loader is no longer one [WEB S15][LOCAL].

### 3.2 Modules: named vs unnamed, and what "opens" means

- Every class on the class path is in the **unnamed module** of its defining loader. An unnamed module reads every named module, and it exports/opens every package: `Module.isOpen(...)` always returns true when invoked on an unnamed module [WEB S14][DOC 110 §4].
- The game classes (`net.minecraft.*`) and the agent/helper jars are therefore in unnamed modules on 17/21. `setAccessible(true)` on a game field needs no flag [DOC 110 §4][INFERRED from S14].
- JDK classes are in **named modules** (`java.base`, `java.desktop`, ...). Deep reflection into them needs `--add-opens module/package=target`; static references to internal APIs need `--add-exports`. `--add-opens` implies `--add-exports` for the reflective case, but not the reverse [WEB S18, S51].
- `--add-reads module=target` adds a read edge; `--patch-module module=path` injects classes/resources into a module; `--add-modules` resolves additional root modules [WEB S18].
- `ALL-UNNAMED` is the target name for the class path [WEB S18].

**`--illegal-access` history** [WEB S11, S12, S13, S18]:

| JDK | Default | Behaviour |
|---|---|---|
| 9 | `permit` | Opens every package that existed in JDK 8 to unnamed modules; one warning on first reflective access |
| 9-15 | `permit` | Same; `warn` and `debug` add per-access warnings/stack traces; `deny` disables |
| 16 | `deny` | JEP 396: strong encapsulation by default; `permit` still accepted |
| 17 | n/a | JEP 403: option is obsolete and ignored; strong encapsulation is the only mode |

**Agent-facing module APIs.**

`java.lang.instrument.Instrumentation` (Java agent, since 9) [WEB S37]:

```java
void redefineModule(Module module,
                    Set<Module> extraReads,
                    Map<String, Set<Module>> extraExports,
                    Map<String, Set<Module>> extraOpens,
                    Set<Class<?>> extraUses,
                    Map<Class<?>, List<Class<?>>> extraProvides);
boolean isModifiableModule(Module module);
Set<Module> getAllLoadedModules();          // since 9
```

JVMTI (native agent, since 9) [WEB S8, LOCAL S10]:

```c
jvmtiError AddModuleReads(jvmtiEnv* env, jobject module, jobject to_module);
jvmtiError AddModuleExports(jvmtiEnv* env, jobject module, const char* pkg_name, jobject to_module);
jvmtiError AddModuleOpens(jvmtiEnv* env, jobject module, const char* pkg_name, jobject to_module);
jvmtiError AddModuleUses(jvmtiEnv* env, jobject module, jclass service);
jvmtiError AddModuleProvides(jvmtiEnv* env, jobject module, jclass service, jclass impl_class);
jvmtiError IsModifiableModule(jvmtiEnv* env, jobject module, jboolean* is_modifiable_module_ptr);
jvmtiError GetAllModules(jvmtiEnv* env, jint* module_count_ptr, jobject** modules_ptr);
jvmtiError GetNamedModule(jvmtiEnv* env, jobject class_loader, const char* package_name, jobject* module_ptr);
```

`AddModuleOpens` is function-table position 96, `Since 9`; it is a no-op when `module` is an unnamed module or an open module [WEB S8]. `AddModuleOpens` errors include `JVMTI_ERROR_INVALID_MODULE`, `JVMTI_ERROR_ILLEGAL_ARGUMENT` (package not in module), `JVMTI_ERROR_UNMODIFIABLE_MODULE` (80), `JVMTI_ERROR_NULL_POINTER` [WEB S8].

**Java-level `Module.addOpens` is not an agent escape hatch.** It is caller-sensitive: for a named module it throws `IllegalCallerException` unless the caller is in that module or the package is already open to the caller's module. `addExports` and `addReads` require the caller to be the module itself [WEB S14]. Agents must use `Instrumentation.redefineModule` or JVMTI `AddModuleOpens` instead.

**JNI module access.** `GetModule` is JNI function index 233, `Since JDK/JRE 9`:

```c
jobject GetModule(JNIEnv *env, jclass clazz);
```

It returns the class's module, the unnamed module of the class's loader for class-path classes, the element type's module for arrays, and `java.base` for primitives/void [WEB S4].

### 3.3 Initialization and class-loading rules the helper must respect

- `ClassLoader.loadClass(name)` loads but does not initialize. `Class.forName(name)` loads and initializes; `Class.forName(name, false, loader)` loads without initializing [INFERRED from JLS 12.4 and the javadoc contracts].
- `GetStaticMethodID` initializes the class; `GetMethodID` does not [DOC 110 §3][WEB S4].
- A failed `<clinit>` poisons the class in that loader: the first failure is `ExceptionInInitializerError`, later ones are `NoClassDefFoundError: Could not initialize class X` [DOC 110 §3].
- Parallel-capable loaders avoid the loader-lock deadlocks that otherwise happen during class loading; the built-ins register as parallel capable in both 8 and 17 [WEB S16, S17].
- Java 8 removed the permanent generation (JEP 122), so class metadata lives in Metaspace. A global `jclass` reference keeps the class loader and its metaspace alive across game reloads - a leak that shows up as `Metaspace` growth, not `PermGen` [WEB S53][INFERRED].

---

## 4. JNI tips

The full JNI function table is in [WEB S4]; this section keeps only what our native agent/helper will use.

### 4.1 Version constants and `JNI_OnLoad`

```c
#define JNI_VERSION_1_1 0x00010001
#define JNI_VERSION_1_2 0x00010002
#define JNI_VERSION_1_4 0x00010004
#define JNI_VERSION_1_6 0x00010006
#define JNI_VERSION_1_8 0x00010008
#define JNI_VERSION_9   0x00090000
#define JNI_VERSION_10  0x000a0000
```

`GetVersion` returns `JNI_VERSION_10` for Java SE 10 and later [WEB S4, S6].

**Rule for a jar/agent that must run on 8, 17 and 21: return `JNI_VERSION_1_8` from `JNI_OnLoad`.** Returning `JNI_VERSION_10` succeeds on 17/21 and fails on 8 with `JNI_EVERSION` (-3) [INFERRED from the version table in S4].

```c
JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    JNIEnv *env = NULL;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_8) != JNI_OK)
        return JNI_ERR;
    /* RegisterNatives, cache class refs, ... */
    return JNI_VERSION_1_8;
}
```

### 4.2 Local references and local frames

- Before a native method runs, the VM guarantees **at least 16** local references (`EnsureLocalCapacity` contract). HotSpot can grow beyond that; `-XX:MaxJNILocalCapacity` defaults to **65536** [WEB S4][DOC 110 §10.1].
- Local refs are valid for the duration of the native method call and are freed automatically when it returns. Every `FindClass`, `NewStringUTF`, `GetObjectClass`, `CallObjectMethod`, `GetObjectArrayElement` in a loop adds one until then [WEB S4].
- `-Xcheck:jni` warns `WARNING: JNI local refs: N, exceeds capacity: M`; JDK-8297106 removed the local-capacity accounting in newer JDKs, so the warning may be absent even when the pattern is wasteful [WEB S55, S56][DOC 110 §10.1].

Exact functions [WEB S4]:

```c
jint   EnsureLocalCapacity(JNIEnv *env, jint capacity); // capacity >= 0
jint   PushLocalFrame(JNIEnv *env, jint capacity);      // capacity > 0
jobject PopLocalFrame(JNIEnv *env, jobject result);     // result may be NULL
void   DeleteLocalRef(JNIEnv *env, jobject localRef);
jobject NewLocalRef(JNIEnv *env, jobject ref);
```

Pattern for a per-entity loop:

```c
static void print_strings(JNIEnv *env, jobjectArray arr, jsize n) {
    if ((*env)->PushLocalFrame(env, 32) != JNI_OK)
        return;                          /* OutOfMemoryError pending */
    for (jsize i = 0; i < n; ++i) {
        jstring s = (jstring)(*env)->GetObjectArrayElement(env, arr, i);
        if (s == NULL)
            break;                       /* exception pending */
        const char *utf = (*env)->GetStringUTFChars(env, s, NULL);
        if (utf != NULL) {
            printf("%s\n", utf);
            (*env)->ReleaseStringUTFChars(env, s, utf);
        }
        (*env)->DeleteLocalRef(env, s);   /* or let the frame do it */
    }
    (*env)->PopLocalFrame(env, NULL);
}
```

### 4.3 Global and weak global references

- `NewGlobalRef` / `DeleteGlobalRef`: a global ref is not freed automatically. A global `jclass` keeps the class and its loader alive; pair every one with a delete [WEB S4][DOC 110 §10.1].
- `NewWeakGlobalRef` / `DeleteWeakGlobalRef`: the object can be collected. Test it with `IsSameObject(weak, NULL)`; then acquire a strong `NewLocalRef`/`NewGlobalRef` before use (the weak ref can become null at any GC) [WEB S4].
- `GetObjectRefType` returns `JNIInvalidRefType=0`, `JNILocalRefType=1`, `JNIGlobalRefType=2`, `JNIWeakGlobalRefType=3`; it cannot be used on a deleted reference [WEB S4, S6].

### 4.4 Critical arrays (`GetPrimitiveArrayCritical` / `GetStringCritical`)

The exact rule [WEB S4]:

> "After calling `GetPrimitiveArrayCritical`, the native code should not run for an extended period of time before it calls `ReleasePrimitiveArrayCritical`. We must treat the code inside this pair of functions as running in a 'critical region.' Inside a critical region, native code must not call other JNI functions, or any system call that may cause the current thread to block and wait for another Java thread."

Additional facts [WEB S4][DOC 110 §10.3]:

- The VM may disable GC for the duration; other threads can stall.
- Critical sections may be nested; release in LIFO order.
- Always check the returned pointer for `NULL` (an `OutOfMemoryError` may be pending) and the `isCopy` out-parameter when it matters.
- `ReleasePrimitiveArrayCritical(env, array, carray, mode)` modes: `0` = copy back and free; `JNI_COMMIT` (1) = copy back but keep the buffer; `JNI_ABORT` (2) = free without copying back [WEB S4, S6].
- `GetStringCritical` / `ReleaseStringCritical` follow the same critical-region rules; no JNI calls between them except the release.
- `-Xcheck:jni` warns: `Warning: Calling other JNI functions in the scope of Get/ReleasePrimitiveArrayCritical or Get/ReleaseStringCritical` [DOC 110 §10.3].

Copy-shaped pattern (the only shape our kernels should use):

```c
static void copy_ints(JNIEnv *env, jintArray arr, jint *dst, jsize count) {
    jint *elems = (jint *)(*env)->GetPrimitiveArrayCritical(env, arr, NULL);
    if (elems == NULL)
        return;                              /* exception pending */
    memcpy(dst, elems, (size_t)count * sizeof(jint)); /* no JNI, no blocking */
    (*env)->ReleasePrimitiveArrayCritical(env, arr, elems, JNI_ABORT);
    /* do the real work here, outside the critical region */
}
```

For a write-back, copy into the pinned buffer and release with mode `0`; never call back into Java while the lease is held.

**Our code.** `crates/ojbs-agent/src/native.rs:1-41` already documents exactly this contract and has `with_critical_array` / `with_direct_buffer` helpers. Keep new kernels inside those guards; do not add a second nesting level, and never allocate Java objects inside.

### 4.5 Array element access vs critical access

`Get<Type>ArrayElements` may return a copy (check `isCopy`); release with `0`, `JNI_COMMIT` or `JNI_ABORT`. `Get<Type>ArrayRegion` / `Set<Type>ArrayRegion` copy a bounded slice into a native buffer with no pinning - prefer them for small or bounded copies, and reserve critical access for large buffers where the copy would dominate [WEB S4][INFERRED].

### 4.6 `DefineClass`

```c
jclass DefineClass(JNIEnv *env, const char *name, jobject loader,
                   const jbyte *buf, jsize bufLen);
```

- `name` is modified UTF-8 internal form (`ojbs/ingame/Boot`, `$` for nested), may be `NULL`, and must match the name in the class file [WEB S4].
- `loader == NULL` means the bootstrap loader, not "the caller's loader" [WEB S4][DOC 110 §2].
- `buf == NULL` causes `ClassFormatError`.
- Documented throws: `ClassFormatError`, `ClassCircularityError`, `OutOfMemoryError`, `SecurityException` (defining into the `java` package tree). `NoClassDefFoundError` for an invisible superclass appears at link time even though it is not in the THROWS list [WEB S4][DOC 110 §2].
- The VM does not keep a reference to `buf` after the call returns; the caller may free it [WEB S4].
- `FindClass` from a native method uses the loader of the declaring class; from `JNI_OnLoad` it uses the loader of the class that loaded the library; from `JNI_OnUnload` and the Invocation API it uses the system loader [WEB S4].

**Our code.** `crates/ojbs-agent/src/render.rs:749` defines classes through `jni.define_class_cstr(...)`; lines 1021-1023 define `ojbs/ingame/Boot$ByteLoader` and `ojbs/ingame/Boot` into the game loader. `Boot.ByteLoader` then defines the embedded helper classes. This is the correct split: the app-aware classes live in the app loader, not the bootstrap loader. See [DOC 110 §2.4] for the loader-constraint failure modes.

### 4.7 Threads

- A `JNIEnv*` belongs to one thread; using another thread's env gives `FATAL ERROR in native method: Using JNIEnv in the wrong thread` [DOC 110 §10.4].
- A native thread must attach before any JNI call and detach before exiting [WEB S5]:

```c
JavaVM *vm = NULL;
(*env)->GetJavaVM(env, &vm);
JNIEnv *thread_env = NULL;
if ((*vm)->AttachCurrentThread(vm, (void **)&thread_env, NULL) != JNI_OK)
    return;
/* ... */
(*vm)->DetachCurrentThread(vm);
```

- `AttachCurrentThreadAsDaemon` is the variant for a Rust-owned thread that must not keep the JVM alive. `crates/ojbs-agent/src/native.rs:19-23` documents this: VM-attached threads are never detached by us; Rust-owned threads attach as daemons and detach on drop [LOCAL].

### 4.8 JNI on 17/21 and native-access restrictions

JNI did not change shape between 8 and 21. What changed around it:

- JDK 24 (JEP 472): code that calls `System.loadLibrary`, `System.load`, `Runtime.loadLibrary`, `Runtime.load`, or declares a native method is subject to native-access warnings. `--enable-native-access=ALL-UNNAMED` (or a comma-separated module list) grants access; `--illegal-native-access=allow|warn|deny` controls the response (default `warn` in JDK 24) [WEB S29].
- JNI is **not** deprecated and is not being removed; the goal is integrity by default, not the removal of JNI [WEB S29].
- A class that merely calls a native method declared in another module does not need native access; the module that declares it does [WEB S29].
- `GetPrimitiveArrayCritical`/`GetStringCritical` misuse is explicitly named in JEP 472 as a source of GC misbehaviour [WEB S29].

**Forward risk for our helper:** the helper declares native methods for the Rust kernels and the agent DLL is loaded by `-agentpath`. On JDK 24+ that declaration may trigger a native-access warning for the unnamed module unless the launcher passes `--enable-native-access=ALL-UNNAMED` [INFERRED from S29].

---

## 5. MethodHandles and VarHandles

### 5.1 What exists when

| API | Java 8 | Java 17 | Java 21 | Source |
|---|---|---|---|---|
| `MethodHandle`, `MethodHandles`, `MethodHandles.Lookup`, `MethodType` | yes (7+) | yes | yes | [INFERRED from S34] |
| `LambdaMetafactory`, `findSpecial`, `publicLookup` | yes (8) | yes | yes | [INFERRED from S34] |
| `VarHandle` | no | yes (9) | yes | [WEB S36, S31] |
| `MethodHandles.privateLookupIn` | no | yes (9) | yes | [WEB S34] |
| `Lookup.defineClass` | no | yes (9) | yes | [WEB S35] |
| `Lookup.defineHiddenClass` + `ClassOption` | no | yes (15) | yes | [WEB S35, S33] |
| `MethodHandles.arrayElementVarHandle` | no | yes (9) | yes | [WEB S34] |
| `MethodHandles.byteArrayViewVarHandle` / `byteBufferViewVarHandle` | no | yes (9) | yes | [WEB S34] |
| `MethodHandles.loop` / `countedLoop` / `doWhileLoop` / `tryFinally` / `tableSwitch` | no | yes (9, JEP 274) | yes | [WEB S34, S32] |
| FFM `MemorySegment` + `MemoryLayout.varHandle` | no | incubator (JEP 412) | preview (JEP 442) | [WEB S58, S45, S28] |

### 5.2 Lookup powers and `privateLookupIn`

```java
// Java 9+
MethodHandles.Lookup lookup = MethodHandles.privateLookupIn(targetClass, MethodHandles.lookup());
VarHandle vh = lookup.findVarHandle(targetClass, "fieldName", int.class);
```

- `privateLookupIn(Class<?> targetClass, Lookup caller)` returns a lookup with full privilege access to `targetClass`, including private members. It throws `IllegalAccessException` if the target's package is not open to the caller's module [WEB S34].
- Game classes are in unnamed modules and are always open, so this works without flags [INFERRED from S14 + S34].
- JDK classes need `--add-opens` (or `Instrumentation.redefineModule` / JVMTI `AddModuleOpens`) [WEB S34, S51].
- `Lookup.defineClass(byte[])` (since 9) defines a class in the same package/loader/protection domain as the lookup class; it requires `PACKAGE` access [WEB S35].

### 5.3 Hidden classes (Java 15+)

```java
MethodHandles.Lookup lookup = MethodHandles.lookup();
MethodHandles.Lookup hidden = lookup.defineHiddenClass(
        bytes, true, MethodHandles.Lookup.ClassOption.NESTMATE);
Class<?> c = hidden.lookupClass();
```

- `defineHiddenClass(byte[] bytes, boolean initialize, ClassOption... options)` since 15. It requires full-privilege access [WEB S35].
- `ClassOption.NESTMATE` makes the hidden class a member of the lookup class's nest (private access); `ClassOption.STRONG` keeps it strongly reachable/unloadable with its loader. Without `STRONG`, it can unload independently [WEB S35, S33].
- `defineHiddenClassWithClassData(byte[], Object, boolean, ClassOption...)` (Java 16) attaches class data retrievable with `MethodHandles.classData(...)` [INFERRED from the javadoc in S35].
- Hidden classes are not named in other classes' constant pools; they are for frameworks (lambdas, proxies, our generated callbacks) [WEB S33].
- Hidden classes are **unmodifiable** by JVMTI retransformation on 15+ [DOC 110 §8][WEB S9].

### 5.4 `VarHandle` access modes and fences

`VarHandle` is a typed reference to a variable (instance field, static field, array element, byte-array view, ByteBuffer view, or FFM memory segment). Access modes are signature-polymorphic methods [WEB S36, S31]:

- Read: `get`, `getVolatile`, `getAcquire`, `getOpaque`.
- Write: `set`, `setVolatile`, `setRelease`, `setOpaque`.
- Atomic update: `compareAndSet`, `compareAndExchange`, `compareAndExchangeAcquire`, `compareAndExchangeRelease`, `weakCompareAndSetPlain`, `weakCompareAndSet`, `weakCompareAndSetAcquire`, `weakCompareAndSetRelease`, `getAndSet`, `getAndSetAcquire`, `getAndSetRelease`.
- Numeric atomic: `getAndAdd`, `getAndAddAcquire`, `getAndAddRelease`.
- Bitwise atomic: `getAndBitwiseOr`, `getAndBitwiseAnd`, `getAndBitwiseXor` (+ Acquire/Release variants).
- Fences: `VarHandle.fullFence()`, `acquireFence()`, `releaseFence()`, `loadLoadFence()`, `storeStoreFence()` [WEB S36].

**Final fields.** If a `VarHandle` references a read-only variable (for example a final field), the `get` access mode is supported but write, atomic-update, numeric-atomic and bitwise-atomic modes throw `UnsupportedOperationException` [WEB S36]. `Lookup.unreflectSetter` is the special case that can produce a setter for a final field [WEB S35]. `Field.setAccessible(true)` does not remove finality [DOC 110 §4.2].

**Array/ByteBuffer views** [WEB S34]:

```java
VarHandle ints = MethodHandles.arrayElementVarHandle(int[].class);
VarHandle le32 = MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.LITTLE_ENDIAN);
VarHandle be32 = MethodHandles.byteBufferViewVarHandle(int[].class, ByteOrder.BIG_ENDIAN);
```

These are the Java 9+ way to do the unaligned/typed reads our packet and render code does from Java. On Java 8 the alternatives are `ByteBuffer` order views or `Unsafe`.

### 5.5 Performance

`invokeExact` inlines when the handle is a `static final` constant and the call-site types match exactly; `invoke` inserts `asType` conversions and is slower; `invokeWithArguments` boxes everything and is an order of magnitude slower [WEB S16 in DOC 110 §5]. For hot per-frame/per-entity accessors prefer `LambdaMetafactory`-generated accessors or `VarHandle`; for once-per-hook setup plain reflection is fine [DOC 110 §5].

**Our code.** `java/ojbs-helper/src/Hooks.java` currently keeps reflection caches (field/method/ordinal triples, lines 67, 160) and calls `setAccessible(true)` at lines 1550 and 1624. The hot paths are the candidates for `privateLookupIn` + `VarHandle`; the discovery code should stay reflective because obfuscated names change per build [LOCAL][DOC 110 §4].

---

## 6. The `Unsafe` removal path

### 6.1 What is available

| JDK | Class | Location | Access |
|---|---|---|---|
| 8 | `sun.misc.Unsafe` | `rt.jar` | `getUnsafe()` caller check; `theUnsafe` via reflection |
| 17 | `sun.misc.Unsafe` | `jdk.unsupported` | module exports **and opens** `sun.misc` [WEB S43] |
| 21 | `sun.misc.Unsafe` | `jdk.unsupported` | same |
| 17/21 | `jdk.internal.misc.Unsafe` | `java.base` | exported only to specific modules, not `ALL-UNNAMED`; needs `--add-exports java.base/jdk.internal.misc=ALL-UNNAMED` [WEB S57] |

`Unsafe.getUnsafe()` throws `SecurityException("Unsafe")` unless the caller's loader is in the system domain; the usual workaround is reflecting on the private static final `theUnsafe` field (works because `jdk.unsupported` opens `sun.misc`) [WEB S41, S43][INFERRED].

### 6.2 Removed methods and their replacements

| Removed API | Removed in | Replacement | Source |
|---|---|---|---|
| `sun.misc.Unsafe.defineClass` | JDK 11 | `MethodHandles.Lookup.defineClass` (JDK 9) | [WEB S26, S54] |
| `sun.misc.Unsafe.defineAnonymousClass` | JDK 17 | `Lookup.defineHiddenClass` / `defineHiddenClassWithClassData` (JDK 15) | [WEB S26, S54] |
| `Unsafe.ensureClassInitialized` / `shouldBeInitialized` | JDK 22 | `Lookup.ensureInitialized` (JDK 15) | [WEB S26] |

On Java 8 these three are still present [WEB S40]. A helper that must run on 8 cannot call the Java 9 replacement directly; use the `DefineClass` JNI path (`Boot.ByteLoader`, already used) or a version-gated class [INFERRED].

### 6.3 Memory-access deprecation and removal

- **JDK 23, JEP 471:** the memory-access methods in `sun.misc.Unsafe` are terminally deprecated for removal. The class itself is not going away; a small number of non-memory methods will be handled separately [WEB S26].
- **JDK 24, JEP 498:** the VM warns once on the first use of any memory-access method. The control option is [WEB S27]:

```
--sun-misc-unsafe-memory-access={allow|warn|debug|deny}
  allow : no warnings (default in JDK 23)
  warn  : one warning (default in JDK 24)
  debug : one-line warning + stack trace on every occurrence
  deny  : disallows use (throws on every occurrence)
```

- Standard replacements: `VarHandle` (JDK 9, JEP 193) for fields/arrays/atomics, and the Foreign Function & Memory API (JDK 22, JEP 454) for off-heap memory [WEB S26, S27, S28].
- `jdk.internal.misc.Unsafe` is a separate, encapsulated class; the same removal direction applies to the `sun.misc` facade [WEB S26][INFERRED].

### 6.3.1 Replacement map for the calls we actually use

| `Unsafe` call | Use on 8 | Use on 17/21 | Notes |
|---|---|---|---|
| `objectFieldOffset(Field)` | keep | keep (deprecated since 18 in 21) | No public replacement for the offset itself; needed only for `Unsafe`-style access |
| `getInt`/`putInt`/`getObject`/`putObject`/`getLong`/... | keep | `VarHandle` (`get`/`set`/`getVolatile`/...) | Hot-path field access |
| `compareAndSwapInt`/`compareAndSwapObject` | keep | `VarHandle.compareAndSet` | |
| `getAndAddInt` | keep | `VarHandle.getAndAdd` | |
| `arrayBaseOffset`/`arrayIndexScale` | keep | keep | No direct public replacement; `arrayElementVarHandle` covers element access |
| `allocateMemory`/`freeMemory`/`reallocateMemory`/`setMemory`/`copyMemory` | keep | FFM `Arena` + `MemorySegment` (22 final, 21 preview) | Not on 17 |
| `invokeCleaner` | keep | `Cleaner` / `MemorySegment` | |
| `park`/`unpark` | `LockSupport` | `LockSupport` | No need for Unsafe |
| `throwException` | keep | keep | No public replacement |
| `defineClass` | keep or JNI DefineClass | `Lookup.defineClass` | |
| `defineAnonymousClass` | keep or bytecode loader | `Lookup.defineHiddenClass` | |

**Rule for this project:** do not introduce new `sun.misc.Unsafe` memory access. On Java 8, if a field cannot be reached with reflection, use `Unsafe.objectFieldOffset` + get/put in one small Java-8-only class. On 17/21 use `privateLookupIn` + `VarHandle`. The helper currently does not reference `Unsafe` at all [LOCAL grep], so the cheapest move is to keep it that way.

---

## 7. CDS and AppCDS

### 7.1 Timeline

| JDK | What happened | Source |
|---|---|---|
| 8 (and earlier) | CDS for bootstrap classes: `-Xshare:dump`, `-Xshare:on/auto/off`; archive in `jre/bin/[client|server]/classes.jsa` | [WEB S23] |
| 8u40 (Oracle JDK) | AppCDS as a commercial/experimental feature: `-XX:+UnlockCommercialFeatures -XX:+UseAppCDS` | [WEB S25] |
| 9 | Modules; CDS archive regenerated per image; `-Xshare:dump` still manual | [WEB S11][INFERRED] |
| 10 | JEP 310: AppCDS open-sourced in OpenJDK; `-XX:+UseAppCDS`, `-XX:SharedClassListFile`, `-XX:SharedArchiveFile` | [WEB S19] |
| 11 | `UseAppCDS` obsolete (ignored with a warning); `SharedArchiveFile` becomes a product flag | [WEB S24, S49] |
| 12 | JEP 341: default CDS archive shipped with the JDK; `UseAppCDS` removed | [WEB S20, S49] |
| 13 | JEP 350: dynamic archive `-XX:ArchiveClassesAtExit=app.jsa` | [WEB S21] |
| 17 | Default archive enabled at runtime; `-Xshare:auto` default; `-Xlog:cds` | [WEB S22] |
| 19 | `-XX:+AutoCreateSharedArchive` (with `-XX:SharedArchiveFile`, only `-Xshare:auto`) | [WEB S46] |
| 21 | Same CDS surface as 19/20 plus the 21 runtime | [WEB S9][INFERRED] |

### 7.2 Flags

| Flag | 8 | 17 | 21 | Notes |
|---|---|---|---|---|
| `-Xshare:off` | yes | yes | yes | Disable |
| `-Xshare:auto` | yes (default) | yes (default) | yes (default) | Use if possible, otherwise continue |
| `-Xshare:on` | yes | yes | yes | Require; exits on failure. Testing only |
| `-Xshare:dump` | yes | yes | yes | Generate the archive |
| `-XX:SharedArchiveFile=<path>` | yes (AppCDS) | yes (product) | yes | Archive path |
| `-XX:SharedClassListFile=<path>` | yes (AppCDS) | yes | yes | Class list for dump |
| `-XX:DumpLoadedClassList=<path>` | yes | yes | yes | Record loaded classes |
| `-XX:+UseAppCDS` | yes (8/10) | no | no | Obsolete 11, removed 12 |
| `-XX:ArchiveClassesAtExit=<path>` | no | yes (13+) | yes | Dynamic archive |
| `-XX:+AutoCreateSharedArchive` | no | no | yes (19+) | Needs `SharedArchiveFile` and `-Xshare:auto` |
| `-XX:+AllowArchivingWithJavaAgent` | no | yes (12-25) | yes (12-25) | Removed in 26 |
| `-Xlog:cds` | no (`-verbose:class`) | yes | yes | Diagnostics |

### 7.3 How CDS interacts with agents

- **Dumping a static archive with an agent.** On JDK 12-25, a Java agent during `-Xshare:dump` needs `-XX:+UnlockDiagnosticVMOptions -XX:+AllowArchivingWithJavaAgent`; the resulting archive is marked and the JDK warns it is for testing only. The flag was removed in JDK 26 [WEB S47, S50].
- **Native JVMTI agent during dumping.** Before JDK 26 the VM rejected a native JVMTI agent during CDS dumping ("CDS dumping does not support native JVMTI agent"). As of JDK 26, JVMTI agents are allowed on the command line: static CDS dump ignores them (agents are not loaded); dynamic CDS dump runs them and excludes modified classes from the archive; AOT training runs them and excludes modified classes; AOT cache assembly ignores them [WEB S48 secondary].
- **Using an archive with an agent.** If the agent appends to the bootstrap class path, the JVM prints `Sharing is only supported for boot loader classes because bootstrap classpath has been appended` and application classes are no longer shared [WEB S47 secondary].
- **`-Xshare:on` is a trap for production.** A changed class path, JDK version or VM flags make it exit at startup; `-Xshare:auto` falls back silently. Use `-Xlog:cds=info` and `-Xlog:class+load` to see what was actually shared [WEB S22][INFERRED].
- **What is archivable.** JAR classes only (not directories); array classes are not archived; custom loaders are supported in modern AppCDS but classes defined by our transformer at runtime are not in the archive [WEB S24][INFERRED].

### 7.4 What we should do

- Train the archive on the launcher's normal class path (JDK classes + Minecraft/Lunar jars), **without** the agent attached, then run with `-XX:SharedArchiveFile` [INFERRED from S47/S48].
- Never use `-Xshare:on` in the shipped launcher; use `-Xshare:auto` and log the outcome.
- Do not expect our transformed game classes to be shared: they are produced by `ClassFileLoadHook` at runtime, after the archive is mapped [INFERRED].
- If startup time matters, measure with and without the agent; the agent's own startup cost may dominate the CDS saving [WEB S47 secondary].

---

## 8. JVMTI retransform limits

### 8.1 Capabilities

From the JVMTI capability table [WEB S8, LOCAL S10]:

| Capability | Effect | Since |
|---|---|---|
| `can_redefine_classes` | Required for `RedefineClasses` | 1.0 |
| `can_retransform_classes` | Required for `RetransformClasses` | 1.1 |
| `can_redefine_any_class` | All classes (except primitive, array, implementation-defined) are modifiable with `RedefineClasses` | 1.0 |
| `can_retransform_any_class` | Same for `RetransformClasses` | 1.1 |
| `can_generate_all_class_hook_events` | `ClassFileLoadHook` for every loaded class | 1.0 |
| `can_generate_early_class_hook_events` | `ClassFileLoadHook` in the primordial phase | 9 |
| `can_generate_early_vmstart` | Agent can start in the early VM start phase | 11 |
| `can_set_native_method_prefix` | `SetNativeMethodPrefix` (native wrappers) | 1.0 |
| `can_support_virtual_threads` | Virtual-thread JVMTI functions | 21 |

`AddCapabilities` may fail if the VM cannot provide a capability; query `GetPotentialCapabilities` first. Acquiring some capabilities disables JIT fast paths (`UseFastEmptyMethods`, `UseFastAccessorMethods`) [DOC 110 §9][WEB S8].

### 8.2 What retransformation may and may not change

Exact spec text [WEB S8]:

> "The retransformation may change method bodies, the constant pool and attributes (unless explicitly prohibited). The retransformation must not add, remove or rename fields or methods, change the signatures of methods, change modifiers, or change inheritance. The retransformation must not change the NestHost, NestMembers, Record, or PermittedSubclasses attributes."

Consequences:

- No new fields. Put new state in a side table (`WeakHashMap<Class<?>, State>` or a native map keyed by weak `jclass`) and clean it on class unload [DOC 110 §8][INFERRED].
- No new methods. Call existing methods, or inject calls to existing helper methods.
- No signature/modifier/hierarchy changes. A method body only.
- `Record` classes cannot gain/lose components; sealed classes cannot change `PermittedSubclasses`; nestmates cannot change nest membership [WEB S8].

### 8.3 Error codes

From the JVMTI spec and the local JDK 21 header [WEB S8, LOCAL S10]:

| Code | Constant | Trigger |
|---|---|---|
| 60 | `JVMTI_ERROR_INVALID_CLASS_FORMAT` | Malformed class file |
| 61 | `JVMTI_ERROR_CIRCULAR_CLASS_DEFINITION` | Circular class definition |
| 62 | `JVMTI_ERROR_FAILS_VERIFICATION` | Bytecode/frames fail verification |
| 63 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_ADDED` | A method was added |
| 64 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_SCHEMA_CHANGED` | A field changed (added/removed/type) |
| 65 | `JVMTI_ERROR_INVALID_TYPESTATE` | Invalid type state |
| 66 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_HIERARCHY_CHANGED` | Superclass/interfaces changed |
| 67 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_DELETED` | A method was removed |
| 68 | `JVMTI_ERROR_UNSUPPORTED_VERSION` | Unsupported class file version |
| 69 | `JVMTI_ERROR_NAMES_DONT_MATCH` | Class name in the new file differs |
| 70 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_CLASS_MODIFIERS_CHANGED` | Class modifiers changed |
| 71 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_MODIFIERS_CHANGED` | Method modifiers changed |
| 72 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_CLASS_ATTRIBUTE_CHANGED` | NestHost/NestMembers/Record/PermittedSubclasses changed (JDK 11+ header) |
| 73 | `JVMTI_ERROR_UNSUPPORTED_OPERATION` | Operation not supported |
| 79 | `JVMTI_ERROR_UNMODIFIABLE_CLASS` | Primitive, array, hidden or implementation-defined class |
| 80 | `JVMTI_ERROR_UNMODIFIABLE_MODULE` | Module cannot be modified |
| 99 | `JVMTI_ERROR_MUST_POSSESS_CAPABILITY` | Missing capability |
| 101 | `JVMTI_ERROR_ABSENT_INFORMATION` | e.g. no local variable table |

Error 72 does not exist in the Java 8 header; it arrived with nestmates in JDK 11 [INFERRED from the JDK 11 feature and the local 21 header].

### 8.4 Semantics that bite

- **Atomic per call:** on any error other than `JVMTI_ERROR_NONE`, none of the classes in the call get a new definition; on success all do [WEB S8].
- **No initialization:** retransformation does not run `<clinit>`; static field values are preserved [WEB S8].
- **Old frames keep running:** active frames continue with the old method version; new invokes use the new one [WEB S8].
- **Breakpoints are cleared** in the class [WEB S8][DOC 110 §8].
- **Threads need not be suspended** [WEB S8].
- **Verification still runs:** HotSpot verifies the retransformed class before installing it; a bad frame is `JVMTI_ERROR_FAILS_VERIFICATION` (62) [DOC 110 §7.3][WEB S8].
- **Hidden classes are unmodifiable** on 15+ (`LambdaForm`, lambda proxies, `MethodHandles` hidden classes); primitive and array classes are always unmodifiable [DOC 110 §8][WEB S9].
- **`jmethodID` lifetime:** the original ID now refers to the new method version; the obsolete old version gets a new ID, testable with `IsMethodObsolete` [DOC 110 §3.2][WEB S8].

### 8.5 `ClassFileLoadHook` contract

```c
void JNICALL ClassFileLoadHook(jvmtiEnv *jvmti_env, JNIEnv *jni_env,
                              jclass class_being_redefined, jobject loader,
                              const char *name, jobject protection_domain,
                              jint class_data_len, const unsigned char *class_data,
                              jint *new_class_data_len, unsigned char **new_class_data);
```

Facts from the spec [WEB S8]:

- The event fires when the VM obtains class file data, before it builds the in-memory representation, and again for `RetransformClasses` / `RedefineClasses` in any JVMTI environment.
- If multiple agents enable it, results are chained: the output of one becomes the input of the next.
- During retransformation, `class_being_redefined` is non-NULL and only retransformation-capable environments receive the event.
- `new_class_data` must be allocated with JVMTI `Allocate`; the VM frees it with `Deallocate`.
- If no modification is wanted, leave `new_class_data` unset.
- The event is sent in the primordial, start and live phases; in the primordial phase the VM may not be able to load classes other than `java.base`, so `FindClass` is dangerous there. The `can_generate_early_class_hook_events` capability controls whether the event is posted in the primordial phase.

**Our code.** `crates/ojbs-agent/src/lib.rs:4530-4612` implements the callback; `event.set_transformed_class(&context, &bytes)` (line 4593) is the wrapper that must allocate through JVMTI. The hook currently does file I/O and takes the `transformed_names` mutex; both are legal but should stay short and must never load a class. `transformer.rs` is the body-only transform pipeline [LOCAL].

---

## 9. Bytecode verification rules

### 9.1 Which verifier runs

- Class file version **50 and above**: verification by type checking, using `StackMapTable` frames [WEB S2 §4.10.1].
- Class file version **below 50**: verification by type inference [WEB S2 §4.10].
- **Only version 50** may fall back to type inference if type checking fails. Version 51/52 (Java 7/8) and 61/65 get no second chance [WEB S2 §4.10.1][DOC 110 §7].
- 1.8.9 Minecraft is major 52: type checking with stack maps [DOC 110 §7][INFERRED from S2].

### 9.2 Structural limits

| Limit | Value | Source |
|---|---|---|
| `code_length` | > 0 and < 65536 | [WEB S2 §4.7.3] |
| `max_stack` | u2, so at most 65535 | [INFERRED from the `u2` in S2 §4.7.3] |
| `max_locals` | u2, so at most 65535 | [INFERRED from the `u2` in S2 §4.7.3] |
| Method parameters | total length <= 255, including `this` for instance/interface methods; long/double count 2 | [WEB S2 §4.3.3] |
| Array dimensions | <= 255 | [WEB S2 §4.3.2] |
| Constant pool entries | <= 65535 (`constant_pool_count` is u2, index 1..count-1) | [WEB S2 §4.1] |
| Fields/methods/interfaces | <= 65535 each (`u2` counts) | [WEB S2 §4.1] |

A method that grows past 65535 bytes of code during instrumentation must be split or rejected; a jump whose offset no longer fits in a `s2` must be rewritten (`goto_w`, or invert the branch). These are the two hard failures of a naive injector [INFERRED].

### 9.3 The type-checking model

Verification types [WEB S2 §4.10.1.2]:

```
top
├── oneWord ── int, float, reference
│                reference ── null, uninitializedThis, uninitialized(Offset), class types
└── twoWord ── long, double
```

- `int` also represents `boolean`, `byte`, `char` and `short` at the bytecode level.
- `null` is assignable to every reference type.
- `uninitialized(Offset)` is the type of a `new` object before its constructor runs; `uninitializedThis` is `this` in a constructor before `super()`/`this()` completes.
- `top` is the unusable slot type.

### 9.4 Instruction rules that bite

- **`invokespecial <init>`** is the only instruction that initializes an `uninitialized`/`uninitializedThis` value. After it, every copy of that value becomes the initialized class type [WEB S2 §4.10.1.9].
- **`putfield` on `uninitializedThis`** is allowed only for fields declared in the current class (the inner-class `this$0` pattern); other fields require the superclass constructor to have completed [INFERRED from S2 §4.10.1.9].
- **`uninitializedThis` cannot escape:** it must not be on the operand stack or in a local at `return`/`athrow`, and a handler that covers the `super()` call cannot catch it with `uninitializedThis` on the stack [INFERRED from the JVMS rules in S2 §4.10.1.9].
- **`new` + `dup` + `<init>`:** `new` pushes `uninitialized(offset)`; `invokespecial <init>` pops one copy and initializes the rest.
- **`athrow`** requires a `Throwable`; an exception handler's `catch_type` must be a `Throwable` subclass [WEB S2 §4.10.1.9].
- **`return` opcodes** must match the method's return descriptor.
- **Branch targets** must be the start of an instruction, never the middle of a multi-byte instruction [WEB S2 §4.9.1].
- **Exception table** entries must have `start_pc < end_pc`, a valid handler instruction, and a valid `catch_type` (0 for `finally`/any) [INFERRED from S2 §4.7.3].
- **`tableswitch`/`lookupswitch`** padding and offsets must be valid; **`wide`** operands must reference a legal opcode.
- **`jsr`/`jsr_w`/`ret` are forbidden in class file version 51.0 or above** [WEB S2 §4.9.1]. Legacy 1.8.9 classes that still contain them must be expanded before ASM `COMPUTE_FRAMES` [DOC 110 §7.2].

### 9.5 StackMapTable pitfalls

- In a class file version 50+, a missing `StackMapTable` is an implicit zero-entry attribute [WEB S2 §4.7.4].
- Frames must be present at every branch target, handler entry and after unconditional control transfer where the verifier expects one. The classic errors are `Expecting a stackmap frame at branch target N` and `Bad type on operand stack` [DOC 110 §7.1].
- ASM `ClassWriter.COMPUTE_MAXS` recomputes max stack/locals but **not** frames; use `COMPUTE_FRAMES` with a `getCommonSuperClass` that can load the game's classes [DOC 110 §7.2].
- Constructors are the hardest case: `uninitializedThis` frames must be correct around `super()` calls [DOC 110 §7.2].
- **Preview class files:** for major version 56+, `minor_version` must be 0 or 65535; 65535 marks a preview class file [WEB S2 §4.1]. A transformer that rewrites the version or minor to 0 can silently disable preview features or make the class fail to load on a runtime that expects the preview marker. Preserve both fields.

### 9.6 `ClassFormatError` vs `VerifyError`

- `ClassFormatError`: structurally invalid class file (bad magic, bad constant pool, truncated attribute, invalid descriptor). `UnsupportedClassVersionError` is a subclass for a too-new major version.
- `VerifyError`: structurally valid but semantically invalid bytecode or frames.
- JVMTI counterparts: `JVMTI_ERROR_INVALID_CLASS_FORMAT` (60) and `JVMTI_ERROR_UNSUPPORTED_VERSION` (68) [DOC 110 §7.4][WEB S8].

### 9.7 Disabling verification

`-noverify` / `-Xverify:none` were deprecated in JDK 13 and are removed in JDK 27 [DOC 110 S15/S40]. They are not a fix for a bad transform: the verifier is also what catches the corruption before it becomes an `hs_err` at runtime. Fix the frames.

---

## 10. Instrumentation pitfalls

### 10.1 Java agent mechanics (`java.lang.instrument`)

Manifest attributes [WEB S39]:

| Attribute | Meaning | Default |
|---|---|---|
| `Premain-Class` | Agent class for `-javaagent` at launch (required at launch) | none |
| `Agent-Class` | Agent class for dynamic attach | none |
| `Boot-Class-Path` | Paths appended to the bootstrap loader search | none |
| `Can-Redefine-Classes` | `true`/`false` | false |
| `Can-Retransform-Classes` | `true`/`false` | false |
| `Can-Set-Native-Method-Prefix` | `true`/`false` | false |

- The agent JAR is appended to the system class path; the agent class is loaded by the system class loader. If a custom system loader is configured, it must implement `appendToClassPathForInstrumentation` [WEB S39].
- `premain(String, Instrumentation)` or `premain(String)` runs before `main`; it must return for startup to proceed. `agentmain` is the attach variant [WEB S39].
- Supporting classes placed on the bootstrap search path by `appendToBootstrapClassLoaderSearch` or `Boot-Class-Path` must link only to bootstrap classes [WEB S39][DOC 110 §2].
- A non-daemon thread created in `premain` keeps the JVM alive after `main` returns [INFERRED].

### 10.2 Transformer contract

From [WEB S38, S37]:

- `addTransformer(transformer, canRetransform)` registers; `canRetransform=true` requires `isRetransformClassesSupported()`, otherwise `UnsupportedOperationException`.
- The transformer is called on class load, on redefine, and (if `canRetransform`) on retransform.
- Ordering: retransform-incapable Java transformers, retransform-incapable native transformers, retransform-capable Java transformers, retransform-capable native transformers; registration order within each group.
- On retransform, retransform-incapable transformers are **not** called; their previous output is reused.
- The input `classfileBuffer` **must not be modified**; return a new array with the transformation applied, or `null` for no change.
- Throwing an exception has the same effect as returning `null`; the next transformer still runs.
- A transformer must be thread-safe: class loading is multi-threaded.
- A transformer must support redefinition semantics: if it changed a class at definition time, a later retransform/redefine must produce a legal redefinition of that output.

### 10.3 Reentrancy and deadlocks

- Do not load classes, call `retransformClasses`/`redefineClasses`, or take a lock that another class-loading thread may hold, from inside `transform`. The JVM holds class-loading locks while calling the transformer; a nested load can deadlock or recurse [INFERRED from S37/S38][DOC 110 §8].
- `addTransformer` explicitly excludes "definitions of classes upon which any registered transformer is dependent" [WEB S37] - that is the same hazard in the spec's words.
- Filter first on the class name; return `null` for everything that is not ours. A transformer that parses every class pays for the whole JDK.
- The hook may see `className == null` for hidden/anonymous classes; use the `Module`/loader arguments rather than assuming a name [INFERRED from the Java 9 `transform` overload in S38].

### 10.4 Module and loader pitfalls

- Agent classes are in the unnamed module of the system loader; they can read all modules but cannot access non-exported packages without `--add-exports`/`--add-opens` [INFERRED from S11/S14].
- Use `Instrumentation.redefineModule` or JVMTI `AddModuleOpens` rather than asking the launcher for a pile of `--add-opens` [WEB S37, S8].
- `appendToBootstrapClassLoaderSearch` extends the search path; it does not move classes already loaded by the agent. Append before the first reference; a failed resolution is sticky [DOC 110 §2.4][WEB S37].
- Never define a class that is already visible: `LinkageError: loader constraint violation` [DOC 110 §2.4].

### 10.5 Attach and dynamic loading

- JDK 21 (JEP 451) warns when an agent is loaded into a running JVM:

```
WARNING: A {Java,JVM TI} agent has been loaded dynamically (...)
WARNING: If a serviceability tool is in use, please run with -XX:+EnableDynamicAgentLoading to hide this warning
WARNING: If a serviceability tool is not in use, please run with -Djdk.instrument.traceUsage for more information
WARNING: Dynamic loading of agents will be disallowed by default in a future release
```

  `-XX:+EnableDynamicAgentLoading` hides it; `-Djdk.instrument.traceUsage` prints a stack trace for each use [WEB S30].
- Agents loaded at startup are not affected by the warning [WEB S30].
- Attach mechanisms: the Attach API (`VirtualMachine.loadAgent`), `jcmd <pid> JVMTI.agent_load <path>` for a native agent, and the `com.sun.tools.attach` module (`jdk.attach`) [DOC 106 §4][INFERRED].
- Our native agent is loaded with `-agentpath:` at startup [LOCAL], so it is outside the JEP 451 warning path.

### 10.6 Native agent lifecycle

```c
JNIEXPORT jint JNICALL Agent_OnLoad(JavaVM *vm, char *options, void *reserved);
JNIEXPORT jint JNICALL Agent_OnAttach(JavaVM *vm, char *options, void *reserved);
JNIEXPORT void JNICALL Agent_OnUnload(JavaVM *vm);
```

- Get the JVMTI env with `(*vm)->GetEnv(vm, (void **)&jvmti, JVMTI_VERSION_1_0)`, then `AddCapabilities`, then `SetEventNotificationMode` for the events you need [LOCAL S10][WEB S8].
- `Agent_OnLoad` runs before the VM is fully initialized; creating a Java thread there requires `AttachCurrentThreadAsDaemon` [INFERRED].
- Return non-zero from `Agent_OnLoad` to abort startup.
- `Agent_OnAttach` runs in the live phase and has the same capability restrictions.
- Do not call JVMTI functions from a `ClassFileLoadHook` that are not callback-safe; the hook runs in the class-loading thread [WEB S8].

### 10.7 Instrumentation checklist

- [ ] Filter by class name before parsing.
- [ ] Never modify the input buffer; return a fresh array or `null`.
- [ ] Keep the transformer thread-safe; no shared mutable state without a lock.
- [ ] No class loads, no retransform, no blocking I/O inside `transform` (short file dumps are tolerable; network calls are not).
- [ ] Preserve class file version and preview minor.
- [ ] Recompute frames with a game-aware `getCommonSuperClass`.
- [ ] Log and return `null` on any internal failure; never let an exception escape.
- [ ] On retransform, produce a legal redefinition of the previous output.
- [ ] Handle `JVMTI_ERROR_FAILS_VERIFICATION` (62) and schema errors 63-72 explicitly.
- [ ] Do not transform agent/helper classes (`ojbs/` prefix).

---

## 11. Java 21-specific notes

- **Virtual threads (JEP 444, final in 21).** JVMTI 21 exposes `can_support_virtual_threads`; `GetAllThreads` returns only platform threads and excludes virtual threads; `SuspendAllVirtualThreads`/`ResumeAllVirtualThreads` are function-table positions 118/119, `Since 21`, and require `can_suspend` plus `can_support_virtual_threads` [WEB S9, S44][LOCAL S10]. Many JVMTI functions return `JVMTI_ERROR_UNSUPPORTED_OPERATION` when handed a virtual thread [WEB S9]. A `jthread` may be a platform or virtual thread in the APIs that accept both [WEB S9].
- **Agent rule:** never assume a callback thread is a platform thread, never cache a `JNIEnv*` across callbacks, and never call `AttachCurrentThread` from a virtual thread (it is already a Java thread, not a native thread) [INFERRED from S9/S44].
- **FFM (JEP 442, third preview in 21; final in 22 via JEP 454).** On 21 it needs `--enable-preview` at compile and run time; on 17 it is an incubator module (`jdk.incubator.foreign`, JEP 412); on 22+ it is `java.lang.foreign` [WEB S58, S45, S28].
- **Preview class files:** minor 65535 with major 65 for a Java 21 preview class [WEB S3 §4.1 for the 65535 rule; INFERRED for the 65 pairing]. If our transformer rewrites a class, preserve the minor. Do not transform preview classes unless the target runtime is launched with `--enable-preview` [INFERRED].
- **Strong encapsulation is already the 17 default; 21 adds no `--illegal-access` escape.** The module rules in §3 apply unchanged [WEB S12, S13].

---

## 12. Where this lands in the repo

| Topic | Repo location | What to do |
|---|---|---|
| Loader split / `DefineClass` | `java/ojbs-helper/src/ojbs/ingame/Boot.java:27-58, 224`; `crates/ojbs-agent/src/render.rs:749, 1021-1023` | Keep game-aware helper classes in the app loader; bootstrap only for dependency-free shims |
| JNI local refs / critical arrays | `crates/ojbs-agent/src/native.rs:1-41` | Keep kernels inside `with_critical_array` / `with_direct_buffer`; no nesting, no Java allocation |
| `ClassFileLoadHook` allocation | `crates/ojbs-agent/src/lib.rs:4530-4612` | `set_transformed_class` must allocate through JVMTI; add a regression test |
| Retransform schema guard | `crates/ojbs-agent/src/lib.rs` (transform install), `transformer.rs` | Diff class schema before `RetransformClasses`; map errors 63-72 |
| Verification/frames | `crates/ojbs-agent/src/transformer.rs` | `COMPUTE_FRAMES` + game-aware hierarchy; preserve version/minor |
| Reflection hot paths | `java/ojbs-helper/src/Hooks.java:67, 160, 1550, 1624` | `privateLookupIn` + `VarHandle` on 9+; reflection on 8 |
| Module opens | agent + helper | `Instrumentation.redefineModule` / JVMTI `AddModuleOpens` for JDK internals only |
| Unsafe | helper | Do not introduce; if unavoidable, Java-8-only isolated class |
| CDS | launcher | Train without the agent; `-Xshare:auto`; log |
| Attach | launcher | Prefer `-agentpath`/`-javaagent` at startup; JEP 451 warning on 21+ |

---

## 13. Ranked top-10 - what to adopt next

| # | Take | Why | Where | Effort |
|---:|---|---|---|---|
| 1 | **Add a JVM-version gate layer**: one `JvmCapabilities` class that detects 8 vs 9+ and loads version-specific implementations in separate classes | Every Java 9+ type in a class that loads on Java 8 is a `NoClassDefFoundError` waiting to happen | `java/ojbs-helper` | M |
| 2 | **Move hot reflective field access to `privateLookupIn` + `VarHandle` on 9+, keep reflection on 8** | Removes `setAccessible` checks from per-frame paths and follows the supported API; game classes need no opens | `Hooks.java:67,160,1550,1624` | M |
| 3 | **Ban new memory-access `Unsafe`**: one Java-8-only helper class at most, `VarHandle`/FFM everywhere else | JEP 471/498 removal path; warnings start in 24 and `deny` exists | helper | S |
| 4 | **Keep `ClassFileLoadHook` output JVMTI-allocated and add a test** | The VM frees with `Deallocate`; Rust-owned memory is a use-after-free | `lib.rs` / `set_transformed_class` | S |
| 5 | **Add a retransform schema-diff guard** (fields, methods, signatures, modifiers, hierarchy, NestHost, NestMembers, Record, PermittedSubclasses) | Turns error 63-72 from a runtime mystery into a clear log line before the call | agent | M |
| 6 | **Add a verifier oracle + version/preview preservation to the transformer** | Stack-map bugs are the dominant instrumentation failure; 52/61/65 and minor 65535 must survive | `transformer.rs` | M-L |
| 7 | **Use `redefineModule`/`AddModuleOpens` instead of launcher `--add-opens`** for JDK internals | The launcher flags leak into every launch; the agent can open exactly what it needs | agent + helper | S-M |
| 8 | **Handle Java 21 virtual threads**: request `can_support_virtual_threads` only when needed; never assume callback threads are platform threads | JVMTI 21 excludes virtual threads from `GetAllThreads` and rejects some operations on them | `crates/ojbs-agent` | M |
| 9 | **Never dump CDS with the agent; train without it, run with `-Xshare:auto`, log `-Xlog:cds`** | Agent-modified classes are excluded; bootstrap-path appends kill app sharing; `-Xshare:on` can exit | launcher | S |
| 10 | **Prefer startup agent loading; on 21+ if attach is needed, enable `-XX:+EnableDynamicAgentLoading` and use `-Djdk.instrument.traceUsage` for diagnosis** | JEP 451 already warns and will disallow by default later | launcher | S |

**Not on the list on purpose:** `-Xcheck:jni` is already #1 in [DOC 110 §13]; it stays mandatory in dev, but this file does not repeat it.

---

## 14. No-data / open questions

- **`VarHandle` vs `Unsafe` on Java 8** - `no-data`: Java 8 has no `VarHandle`, so the comparison is impossible; the 8 lane is reflection or `Unsafe`.
- **`MethodHandle` performance across 8/17/21** - no single benchmark covers all three; the ratios in [DOC 110 §5] are JDK 23/Hazelcast JMH numbers, not our runtimes.
- **JVMTI callback behaviour on virtual threads** - the 21 spec documents which functions reject virtual threads, but no source measures `ClassPrepare`/`ClassFileLoadHook` on a virtual thread; test on 21 before relying on it.
- **CDS sharing gains with our agent attached** - the secondary source [WEB S47] measures a Spring/OpenTelemetry app, not Minecraft; our numbers are unmeasured.
- **`-XX:+AllowArchivingWithJavaAgent` on the Java 17 lane** - available in 17/21 (removed 26), but no source tests our agent during a dump; we should simply not dump with the agent.
- **Exact `max_locals`/`max_stack` verifier failure messages** - the encoding ceiling is 65535 [INFERRED from u2], but I did not collect a per-message table; the transformer's verifier oracle will produce them.
- **`JVMTI_VERSION` constant history before 9** - the local JDK 21 header gives the full list; the Java 8 header was not read this pass. [WEB S7] documents JVMTI 1.2.3 as the Java 8 spec version.
