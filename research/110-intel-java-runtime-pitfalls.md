# 110 - Java runtime and reflection pitfalls when hooking obfuscated Minecraft

**Date:** 2026-12-18. **Worker:** web-intel agent 8.
**Mission:** documented issues and best practices for Java 8/17 runtime and reflection work against an
obfuscated Minecraft client - loader visibility, `DefineClass`, `GetStaticMethodID`, `setAccessible`,
`MethodHandle` vs `Method.invoke`, missing debug info, stack-map frames and `VerifyError`,
retransformation limits, JVMTI breakpoint overhead, JNI reference leaks, critical arrays, exception
handling, and reading `hs_err` logs.
**Scratch:** `%TEMP%\swarm\intel8\` (spec pages and OpenJDK sources downloaded as text only; nothing was
executed).
**Writes:** this file only. No `crates/`, `java/` or existing `research/*.md` was modified.

**Tags.** `[WEB Sn]` = verified this pass against the numbered source in §1 (spec text, source code,
published benchmark). `[LOCAL]` = read from this repo's `README.md`. `[DOC 100]` = established in
`research/100-intel-jvm-tuning.md` and not re-verified here. `[INFERRED]` = reasoned consequence, not
directly observed. `no-data` = searched, nothing authoritative found.

**Local context that shapes the answer.** Our launcher pins 1.8.9 to Mojang `jre-legacy` (Java 8), the
Rust JVMTI/JNI agent loads with `-agentpath:`, and the Java 8 helper (`major 52`) is defined by
`ojbs.ingame.Boot` in a dedicated child loader [LOCAL README]. Lunar itself runs 1.8.9 on Java 17
[DOC 100]. So both the Java 8 and the Java 17 rules below matter, depending on which lane is being tested.

---

## 0. Headline

- **JVMTI has no `DefineClass`.** The function named in the mission is JNI's `DefineClass` (JNIEnv index
  5); a grep of the JVMTI 1.2.3 and 21 specs for `DefineClass` only hits `RedefineClasses` as a substring
  [WEB S3, S4, S1]. The JVMTI-side loader levers are `AddToBootstrapClassLoaderSearch` /
  `AddToSystemClassLoaderSearch`, `ClassFileLoadHook`, `RetransformClasses` and `RedefineClasses`.
- **`DefineClass(env, name, NULL, ...)` means the bootstrap loader, not "the caller's loader"** [WEB S1].
  A helper defined there can only resolve classes the bootstrap loader can see; the first reference to a
  game class fails with `NoClassDefFoundError: <internal/name>` at resolution time [WEB S21, INFERRED].
- **Parent-first delegation is one-way.** Child loaders see parent classes; the bootstrap loader never
  sees the game's classpath. `appendToBootstrapClassLoaderSearch` adds a search path, it does not move
  already-loaded agent classes [WEB S6, S7, S26].
- **Never define a duplicate of a loaded class.** Two loaders defining the same name produces
  `LinkageError: loader constraint violation: loader (instance of A) previously initiated loading for a
  different type with name "X"` [WEB S23].
- **`GetStaticMethodID` initializes the class** (JLS 12.4.1), unlike `GetMethodID` [WEB S20]. A miss
  returns `NULL` with `NoSuchMethodError` pending; a failed `<clinit>` gives `ExceptionInInitializerError`
  the first time and `NoClassDefFoundError: Could not initialize class X` afterwards [WEB S1, S20].
- **`jmethodID`s survive retransformation in a non-obvious way:** the spec says the original ID now
  refers to the new method version and the obsolete old version gets a new ID, testable with
  `IsMethodObsolete` [WEB S3]. Breakpoints in the class are cleared on redefinition [WEB S3].
- **Java 17's module wall does not apply to Minecraft classes.** Minecraft is on the class path, so it is
  in an unnamed module, and `Module.isOpen` always returns true for an unnamed module [WEB S37]. The
  failures are for JDK internals: `--add-opens java.base/java.lang=ALL-UNNAMED`; `--illegal-access` is
  obsolete in 17 [WEB S9, S10].
- **`VerifyError` is the dominant instrumentation failure.** 1.8.9 classes are major 52, which requires
  `StackMapTable` type checking; fallback to type inference exists only for major 50 [WEB S5 §4.10.1].
  Exact messages: `Expecting a stackmap frame at branch target N`, `Bad type on operand stack` [WEB S24, S25].
- **Retransformation cannot change the schema.** No added/removed fields or methods, no signature,
  modifier or hierarchy changes; the VM returns numeric errors 62-71 and 79 [WEB S3].
- **Breakpoints deoptimize the containing method and block its JIT compilation while set** [WEB S28].
  A no-op `MethodEntry` callback costs ~71 ns versus a 1.44 ns baseline (~50x) [WEB S29], and
  `MethodEntry`/`MethodExit` can cost 7,696% geometric mean [WEB S30].
- **Stripped debug info is normal.** `GetLocalVariableTable` returns
  `JVMTI_ERROR_ABSENT_INFORMATION` (101) when the `LocalVariableTable` attribute is missing [WEB S3];
  `StackMapTable` is a verification attribute, not debug info, and is still mandatory [WEB S5, INFERRED].
- **On Windows an `hs_err` header reads `EXCEPTION_ACCESS_VIOLATION (0xc0000005)`**, then
  `Problematic frame:` with one of `C`, `j`, `V`, `v`, `J` [WEB S8, S40]. The first frame decides whether
  to debug our native code or the VM.

---

## 1. Sources

| # | Source | URL | Tag |
|---|---|---|---|
| S1 | JNI Specification (Java 17), JNI Functions - `DefineClass`, `FindClass`, `GetStaticMethodID`, `ExceptionDescribe`, `EnsureLocalCapacity`, `GetPrimitiveArrayCritical` | https://docs.oracle.com/en/java/javase/17/docs/specs/jni/functions.html | [WEB] |
| S2 | JNI Specification (Java 17), Design Overview - exceptions | https://docs.oracle.com/en/java/javase/17/docs/specs/jni/design.html | [WEB] |
| S3 | JVMTI 1.2.3 (Java 8) - `RedefineClasses`, `RetransformClasses`, `SetBreakpoint`, `GetLocalVariableTable`, `IsModifiableClass`, error codes | https://docs.oracle.com/javase/8/docs/platform/jvmti/jvmti.html | [WEB] |
| S4 | JVMTI 21 - same sections plus hidden-class notes | https://docs.oracle.com/en/java/javase/21/docs/specs/jvmti.html | [WEB] |
| S5 | JVMS 8, chapter 4 - `StackMapTable` (§4.7.4), verification (§4.10, §4.10.1) | https://docs.oracle.com/javase/specs/jvms/se8/html/jvms-4.html | [WEB] |
| S6 | `java.lang.instrument.Instrumentation` javadoc 17 - `appendToBootstrapClassLoaderSearch`, `retransformClasses`, `redefineClasses` | https://docs.oracle.com/en/java/javase/17/docs/api/java.instrument/java/lang/instrument/Instrumentation.html | [WEB] |
| S7 | `java.lang.instrument` package summary 17 - agent class visibility | https://docs.oracle.com/en/java/javase/17/docs/api/java.instrument/java/lang/instrument/package-summary.html | [WEB] |
| S8 | Oracle Java 17 Troubleshooting Guide - Fatal Error Log | https://docs.oracle.com/en/java/javase/17/troubleshoot/fatal-error-log.html | [WEB] |
| S9 | Oracle - Migrating from JDK 8 to Later Releases (`--add-opens`, `--add-exports`) | https://docs.oracle.com/en/java/javase/17/migrate/migrating-jdk-8-later-jdk-releases.html | [WEB] |
| S10 | JEP 403: Strongly Encapsulate JDK Internals | https://openjdk.org/jeps/403 | [WEB] |
| S11 | OpenJDK `src/hotspot/share/prims/jni.cpp` - `jni_DefineClass`, `jni_FindClass` | https://github.com/openjdk/jdk/blob/master/src/hotspot/share/prims/jni.cpp | [WEB] |
| S12 | OpenJDK `src/hotspot/share/prims/jvmtiRedefineClasses.cpp` - `Verifier::verify` on redefined classes | https://github.com/openjdk/jdk/blob/master/src/hotspot/share/prims/jvmtiRedefineClasses.cpp | [WEB] |
| S13 | JDK-8046668 - excessive `-Xcheck:jni` warnings, exact `WARNING: JNI local refs: N, exceeds capacity: M` | https://bugs.openjdk.org/browse/JDK-8046668 | [WEB] |
| S14 | JDK-8297106 - remove `-Xcheck:jni` local reference capacity checking | https://bugs.openjdk.org/browse/JDK-8297106 | [WEB] |
| S15 | Inside.java - removal of `-Xverify:none` / `-noverify` in JDK 27 | https://inside.java/2026/05/13/quality-heads-up/ | [WEB] |
| S16 | PVS-Studio - Method Handles are faster than reflection (sometimes), JMH on JDK 23 | https://pvs-studio.com/en/blog/posts/java/1266/ | [WEB] |
| S17 | Hazelcast - Turbocharging Java Reflection Performance with MethodHandle, JMH | https://hazelcast.com/blog/turbocharging-java-reflection-performance-with-methodhandle/ | [WEB] |
| S18 | Stack Overflow - MethodHandle performance (old JVM 7 numbers) | https://stackoverflow.com/questions/15621434/methodhandle-performance | [WEB] |
| S19 | Stack Overflow - MethodHandle slower than Reflection when accessing Object | https://stackoverflow.com/questions/77137831/methodhandle-slower-than-reflection-when-accessing-object | [WEB] |
| S20 | Stack Overflow - JNI + DefineClass + class cross reference (`GetStaticMethodID` initializes; `<clinit>` failure chain) | https://stackoverflow.com/questions/76011468/jni-defineclass-class-cross-reference | [WEB] |
| S21 | Stack Overflow - Java SE-8 injecting class with JNI DefineClass resulting in NoClassDefFound | https://stackoverflow.com/questions/30622474/java-se-8-injecting-class-with-jni-defineclass-resulting-in-noclassdeffound | [WEB] |
| S22 | Stack Overflow - Resolving Dependencies in JNI DefineClass | https://stackoverflow.com/questions/45316832/resolving-dependencies-in-jni-defineclass | [WEB] |
| S23 | Frank Kieviet - `java.lang.LinkageError: loader constraint violation` demystified | http://frankkieviet.blogspot.com/2009/03/javalanglinkageerror-loader-constraint.html | [WEB] |
| S24 | Stack Overflow - `VerifyError: Expecting a stackmap frame at branch target` | https://stackoverflow.com/questions/26733946/java-lang-verifyerror-expecting-a-stackmap-frame-at-branch-target | [WEB] |
| S25 | Stack Overflow - `VerifyError: Expecting a stackmap frame` with ASM-generated bytecode | https://stackoverflow.com/questions/32904113/java-lang-verifyerror-expecting-a-stackmap-frame-occuring-with-asm-generated-by | [WEB] |
| S26 | Foojay - Class Loader Hierarchies (agents and bootstrap search path) | https://foojay.io/today/class-loader-hierarchies/ | [WEB] |
| S27 | hsmemo - JVMTI `interp_only_mode` (which events force the interpreter) | https://hsmemo.github.io/articles/no3059eFS.html | [WEB] |
| S28 | hsmemo - JVMTI `SetBreakpoint` / `ClearBreakpoint` internals (bytecode rewrite + deopt) | https://hsmemo.github.io/articles/no3718uV0.html | [WEB] |
| S29 | JavaPerformance/jvmti - PERFORMANCE_REFERENCE_3_0 (no-op `MethodEntry` ~71 ns/callback) | https://github.com/JavaPerformance/jvmti/blob/main/docs/PERFORMANCE_REFERENCE_3_0.md | [WEB] |
| S30 | A Quantitative Evaluation of the Contribution of Native Code to Java Workloads (SPA overhead table) | https://doi.org/10.1109/iiswc.2006.302745 | [WEB] |
| S31 | Wizard: Flexible Non-intrusive Dynamic Instrumentation for WebAssembly (JVMTI `MethodEntry` 50-100x on Richards) | https://arxiv.org/abs/2403.07973 | [WEB] |
| S32 | JetBrains Support - Java slow when starting debugger and stepping (method breakpoints) | https://intellij-support.jetbrains.com/hc/en-us/articles/206544799 | [WEB] |
| S33 | Stack Overflow - JVMTI Exception event causes deoptimization on every exception | https://stackoverflow.com/questions/64468923 | [WEB] |
| S34 | Hexplained - LocalVariableTable attribute (absent by default; `-g` controls it) | https://hexplained.dev/java/attributes/localvariabletable | [WEB] |
| S35 | Java Atoll - `InaccessibleObjectException` and `--add-opens` troubleshooting | https://javaatoll.com/en/cheats/inaccessible-object-exception-add-opens | [WEB] |
| S36 | dev.to - Moving reflection-based code from Java 8 to 11 and 17 | https://dev.to/semernitskaya/moving-reflection-based-code-from-java-8-to-11-and-17-1n8e | [WEB] |
| S37 | `java.lang.Module` javadoc 17 - `isOpen` always true for an unnamed module | https://docs.oracle.com/en/java/javase/17/docs/api/java.base/java/lang/Module.html | [WEB] |
| S38 | `ClassFileTransformer` javadoc 17 - thrown exceptions have the same effect as returning null | https://docs.oracle.com/en/java/javase/17/docs/api/java.instrument/java/lang/instrument/ClassFileTransformer.html | [WEB] |
| S39 | Atlassian KB - Windows `hs_err` with `EXCEPTION_ACCESS_VIOLATION (0xc0000005)` and `V [jvm.dll+...]` | https://support.atlassian.com/jira/kb/windows-error-0xc0000005-when-running-jira | [WEB] |
| S40 | OpenJDK JDK-8373481 - launcher removal of `-noverify`, `-Xverify:none`, `-verifyremote` (JDK 27) | https://bugs.openjdk.org/browse/JDK-8373481 | [WEB] |
| S41 | Gopi Gorantala - Java VerifyError and bytecode verification (version table; secondary) | https://www.ggorantala.dev/jvm-bytecode-verification/ | [WEB] |
| S42 | Stack Overflow - why Java code slows down in a debugger (deopt of methods with breakpoints) | https://stackoverflow.com/questions/2195720/why-does-java-code-slow-down-in-debugger | [WEB] |
| S43 | freeCodeCamp - Avoiding JNI crashes: local/global references | https://www.freecodecamp.org/news/how-to-avoid-jni-crashes-by-managing-local-and-global-references-correctly/ | [WEB] |
| S44 | Android NDK - JNI tips (pending exceptions, array release modes) | https://developer.android.com/ndk/guides/jni-tips | [WEB] |
| S45 | JLS 12.4.1 - when initialization occurs (static method invocation) | https://docs.oracle.com/javase/specs/jls/se8/html/jls-12.html | [WEB] |
| S46 | JetBrains/skija issue 70 - real `-Xcheck:jni` output including `FATAL ERROR in native method: Using JNIEnv in the wrong thread` | https://github.com/JetBrains/skija/issues/70 | [WEB] |

---

## 2. Class-loader visibility and `DefineClass`

### 2.1 The correction: there is no JVMTI `DefineClass`

The JVMTI function table has class *inspection* and class *redefinition* functions, but no function
that defines a new class from bytes. `grep DefineClass` on the JVMTI 1.2.3 and 21 specs matches only
`RedefineClasses` as a substring [WEB S3, S4]. Agents that need a new class either:

1. call JNI `DefineClass` from a native agent, passing a loader;
2. use a Java-side class loader (`ClassLoader.defineClass`) through JNI/`CallStaticObjectMethod`;
3. append a JAR to the bootstrap or system search path with `Instrumentation` (JVMTI has the equivalent
   `AddToBootstrapClassLoaderSearch` / `AddToSystemClassLoaderSearch`).

The mission's parent/child visibility question is real regardless - it applies to (1) and (2).

### 2.2 JNI `DefineClass` contract

From [WEB S1]:

```
jclass DefineClass(JNIEnv *env, const char *name, jobject loader,
                   const jbyte *buf, jsize bufLen);
```

- `name` may be `NULL`, or must match the name encoded inside the class file. Modified UTF-8, internal
  form (`com/foo/Bar`, `$` for nested).
- `loader` may be `NULL`, "indicating the null class loader (or bootstrap class loader)".
- `buf == NULL` causes `ClassFormatError`.
- Returns a class object, or `NULL` with one of `ClassFormatError`, `ClassCircularityError`,
  `OutOfMemoryError`, `SecurityException` (attempt to define into the `java` package tree) pending.
- `NoClassDefFoundError` is not in the documented THROWS list, but appears while resolving the
  superclass/interfaces during definition [WEB S21, S20, INFERRED].

HotSpot implements it as `jni_DefineClass` -> `SystemDictionary::resolve_from_stream(&st, class_name,
class_loader, cl_info, CHECK_NULL)`, where `class_loader` is just `JNIHandles::resolve(loaderRef)`
[WEB S11]. There is no module argument, so the class lands in the unnamed module of that loader
[INFERRED from the signature and Java 9 module rules].

### 2.3 Why `NoClassDefFoundError` shows up at link time

The defining loader of a class is the loader used to resolve every symbolic reference in its constant
pool. Parent-first delegation means the search goes up the parent chain, never down. So:

- helper defined by bootstrap, references `net/minecraft/client/Minecraft` on the app class path
  -> bootstrap cannot see it -> `NoClassDefFoundError: net/minecraft/client/Minecraft`;
- helper defined by the app/system loader -> it can see both the JDK and the game [INFERRED, WEB S26].

The message shape tells you which failure it is:

| Message | Meaning | Source |
|---|---|---|
| `java.lang.NoClassDefFoundError: com/foo/Bar` | Definition not visible to the defining loader (often with `Caused by: ClassNotFoundException`) | [WEB S21] |
| `java.lang.NoClassDefFoundError: Could not initialize class com.foo.Bar` | Class was found, but a previous `<clinit>` failed; find the first `ExceptionInInitializerError` | [WEB S20, S45] |
| `java.lang.NoClassDefFoundError: com/foo/Greeter (wrong name: com/foo/Formatter)` | `DefineClass` name does not match the class file's internal name | [WEB S1, S20] |
| `java.lang.LinkageError: loader constraint violation: loader (instance of A) previously initiated loading for a different type with name "X"` | Same class name defined by two loaders and both used in one link | [WEB S23] |
| `java.lang.NoClassDefFoundError: Base` inside `defineClass` | Superclass/interface of the class being defined is not visible | [WEB S20, S21] |

### 2.4 Practical rules for the agent

- Audit every `DefineClass` call for a `NULL` loader. Pass an explicit loader unless bootstrap-only
  dependencies are intended [WEB S1, S11].
- Split bootstrap-safe shims from app-aware code. A bootstrap class must link only to bootstrap classes
  [WEB S7]. Keep the payload in the game loader and put only a dependency-free shim on the boot search.
  Our helper is already defined in a dedicated child loader by `ojbs.ingame.Boot` [LOCAL README], which
  is the correct shape for seeing game classes.
- `appendToBootstrapClassLoaderSearch` does not change the loader of classes already loaded by the
  agent; it only extends what the bootstrap loader searches [WEB S6, S7, S26].
- Once a symbolic reference fails to resolve, later attempts fail with the same error even if the class
  is added afterwards: "subsequent attempts to resolve that reference will fail with the same error as
  the initial attempt" [WEB S6]. Append the JAR before the first reference.
- Use a unique package name for instrumentation classes; a class accidentally defined by bootstrap can
  shadow a same-named app class and cause `IllegalAccessError` [WEB S6].
- Do not define a class that is already visible. Transform the existing class with `ClassFileLoadHook`
  instead; duplicate definitions poison the shared type with loader constraints [WEB S23].
- Keep the `JarFile` passed to the append methods open for the life of the JVM; the VM reads entries on
  demand [INFERRED from the on-demand search description in S6].

---

## 3. Method and field lookup on obfuscated classes

### 3.1 `GetStaticMethodID` failure modes

From [WEB S1] and [WEB S45, S20]:

- Returns `NULL` and throws `NoSuchMethodError` if the method is not found.
- Throws `ExceptionInInitializerError` if the class initializer fails, because **`GetStaticMethodID`
  triggers class initialization** (JLS 12.4.1: invoking a static method initializes the class).
  `GetMethodID` does not initialize.
- Throws `OutOfMemoryError` if allocation fails.
- First failure of `<clinit>` is reported as `ExceptionInInitializerError`; every later use of the class
  in that loader reports `NoClassDefFoundError: Could not initialize class X` [WEB S20, S45].

Concrete consequences:

- If a static lookup runs too early (before the game window/GL context exists), a Minecraft
  `<clinit>` that touches `Display`, LWJGL or settings can fail. Then the class is permanently erroneous
  in that JVM - restart required [WEB S45, INFERRED].
- Obfuscated names change every build: `GetStaticMethodID(cls, "a", "()V")` may hit a different
  overload in the next jar. The descriptor must be exact, including the return type (`()V`, `(I)V`,
  `()Lave;`, `([I)Ljava/lang/Object;`).
- `GetFieldID` / `GetStaticFieldID` follow the same pattern (`NoSuchFieldError`, `NULL` return).

### 3.2 `jmethodID` lifetime across redefinition

The JVMTI spec is explicit [WEB S3]:

> "An original method version which is not equivalent to the new method version is called obsolete and
> is assigned a new method ID; the original method ID now refers to the new method version. A method ID
> can be tested for obsolescence with `IsMethodObsolete`."

So a cached ID is not automatically invalid after retransformation - it is re-pointed at the new version.
Do not hold an ID across a class unload, and do not assume the ID identifies a specific body. If the code
cares, call `IsMethodObsolete` [WEB S3].

### 3.3 Check every lookup

```cpp
jmethodID mid = env->GetStaticMethodID(cls, "h", "()V");
if (mid == nullptr) {
    env->ExceptionDescribe();   // prints AND clears the pending exception (JNI 17 spec)
    env->ExceptionClear();      // no-op if ExceptionDescribe already cleared it
    return false;
}
```

`ExceptionDescribe` clears the exception as a side effect in the Java 17 spec [WEB S1]. Always check
`ExceptionCheck` after a lookup or call, in release builds as well as debug builds.

---

## 4. Reflection on obfuscated fields: Java 8 vs Java 17

### 4.1 What `setAccessible` actually checks

- **Java 8:** access check only (plus `SecurityManager.checkPermission(new
  ReflectPermission("suppressAccessChecks"))` if a manager is installed). No module system.
- **Java 9-16:** module access check; `--illegal-access=permit` allowed reflection into JDK internals
  with a warning (default through 15), `deny` became default in 16 [WEB S10].
- **Java 17:** strong encapsulation. `--illegal-access` is obsolete and ignored [WEB S9, S10].

Exact failure on JDK internals [WEB S35, S36, S10]:

```
java.lang.reflect.InaccessibleObjectException: Unable to make field private final
java.lang.ClassLoader java.lang.ClassLoader.parent accessible: module java.base
does not "opens java.lang" to unnamed module @1b6d3586
```

Fix, one package at a time [WEB S9]:

```
--add-opens java.base/java.lang=ALL-UNNAMED
--add-opens java.base/java.lang.reflect=ALL-UNNAMED
--add-opens java.base/java.util=ALL-UNNAMED
```

Or the `Add-Opens` JAR manifest attribute. `--add-exports` is for access to internal *APIs*, `--add-opens`
for reflective access to non-public members [WEB S9].

**Minecraft classes do not need opens.** They are on the class path, in the unnamed module of the app
loader, and `Module.isOpen(...)` always returns true when invoked on an unnamed module [WEB S37].
`setAccessible(true)` on an obfuscated game field works on Java 17 without flags [INFERRED from S37 +
the module access rules]. The flags are needed for `java.*`/`sun.*` internals.

### 4.2 Obfuscated-field specifics

- `Class.getDeclaredField("b")` throws `NoSuchFieldException` after every remap. Prefer descriptor/type
  matching, declaration order, or the project's mapping table [LOCAL: research/19, 28].
- `getDeclaredField` does not search superclasses - walk `getSuperclass()` yourself [INFERRED].
- Fields can be shadowed in the hierarchy; matching by name alone can pick the wrong one [INFERRED].
- `setAccessible(true)` does not remove `final`. Writing a `static final` field still needs
  `Unsafe`/`VarHandle`; `setAccessible` only suppresses access control [INFERRED].
- Java 17 still ships `sun.misc.Unsafe` through `jdk.unsupported` (exported and open) [WEB S10], and
  `Unsafe.objectFieldOffset(Field)` still needs the `Field` object first.
- `MethodHandles.privateLookupIn(clazz, lookup).findVarHandle(clazz, name, type)` is the supported fast
  path, but it still needs the field name; the package must be open to the caller, which the unnamed
  game module is [WEB S37, S16].
- `trySetAccessible()` (Java 9+) returns false instead of throwing `InaccessibleObjectException` - useful
  for probing which members are reachable [INFERRED from the javadoc API].

---

## 5. `MethodHandle` vs `Method.invoke`

Measured numbers, same benchmark shape, different JDKs - read the ratio, not the absolute value:

| Access type | PVS-Studio, JDK 23 [WEB S16] | Hazelcast, JMH [WEB S17] |
|---|---|---|
| Direct call | 1 ns (1.0x) | 0.5 ns |
| `MethodHandle.invokeExact` | 2 ns (7.4x slower than direct) | 2.7 ns (primitive, 0 B alloc) |
| `MethodHandle.invoke` | 2 ns (7.4x) | 4.1 ns (24 B alloc) |
| `Method.invoke` | 5 ns (15.9x) | 6.5 ns (24 B alloc) |
| `MethodHandle.invokeWithArguments` | 88 ns (281x) | - |
| `LambdaMetafactory` | - | 2.2 ns (matches direct) |

Key rules:

- `invokeExact` requires the static types at the call site to match the handle type exactly; otherwise
  `WrongMethodTypeException` [WEB S16]. `invoke` inserts `asType` conversions and is slower.
- `invokeWithArguments` boxes and re-checks everything - it is the slowest option by an order of
  magnitude [WEB S16].
- A handle stored in a `static final` field can be inlined and constant-folded by the JIT; a handle read
  from an instance field can be megamorphic. In one benchmark `MethodHandle.invokeExact` was *slower*
  than reflection for an object accessor (2.359 ns vs 2.017 ns) [WEB S19].
- For hot paths (per-frame, per-entity), prefer `LambdaMetafactory`-generated accessors or `VarHandle`;
  for once-per-hook setup, plain reflection is fine [WEB S17, S16].
- Old JVM 7 numbers (`invoke` ~195 ns, `invokeExact` ~10 ns, direct 1.266 ns) are in [WEB S18] - do not
  use them to predict Java 8/17 behaviour.

---

## 6. Missing debug info: `LocalVariableTable`, `LineNumberTable`, `SourceFile`

- `javac` default is `-g:source,lines`: `SourceFile` and `LineNumberTable`, **no**
  `LocalVariableTable`. `-g` adds `vars`; `-g:none` removes all three; `-g:vars` adds only the LVT
  [WEB S34].
- Parameter names for reflection come from the separate `MethodParameters` attribute, emitted only
  with `javac -parameters`; they are not in the LVT and not enabled by `-g` [WEB S34].
- JVMTI `GetLocalVariableTable` returns `JVMTI_ERROR_ABSENT_INFORMATION` (101) when the class has no
  local variable information [WEB S3]. The `GetLocal<Type>` / `SetLocal<Type>` functions identify
  variables by slot, and the slot map comes from that table [WEB S3].
- Obfuscators strip attributes (ProGuard `-keepattributes` decides). A jar without `LineNumberTable`
  produces stack traces with `Unknown Source` and no line numbers; a jar without LVT makes debuggers
  show `arg0`, `arg1`, `slot1`, etc. [WEB S34, INFERRED].
- `StackMapTable` is not debug info. It is a `Code` attribute required for verification of major 51+
  classes and is unaffected by `-g` [WEB S5, INFERRED].
- Practical: never depend on LVT at runtime. Use the method descriptor and `GetArgumentsSize` for
  parameter slots; use `javap -v -p` to check what attributes a class actually has; keep a mapping file
  for names.

---

## 7. Stack map frames and `VerifyError`

### 7.1 Concrete messages

```
java.lang.VerifyError: Expecting a stackmap frame at branch target 72
Exception Details:
  Location:
    com/example/Foo.bar()V @46: lookupswitch
  Reason:
    Expected stackmap frame at this location.
```
[WEB S24]

```
java.lang.VerifyError: Bad type on operand stack
Exception Details:
  Location:
    com/example/Foo.bar()V @12: invokestatic
  Reason:
    Type 'java/lang/String' (current frame, stack[0]) is not assignable to 'java/lang/Integer'
```
[WEB S25, INFERRED for the reason line shape]

### 7.2 Why it happens

- Major 50 (Java 6) and above *must* be verified by type checking. Only for exactly major 50 may a VM
  fall back to type inference if type checking fails. Major 51/52 (Java 7/8) get no second chance
  [WEB S5 §4.10.1].
- 1.8.9 Minecraft classes are major 52. Any instrumentation that adds a branch, handler or new locals
  without updating `StackMapTable` fails verification [INFERRED from S5].
- ASM `ClassWriter.COMPUTE_MAXS` recomputes max stack/locals but **not** frames; use
  `COMPUTE_FRAMES`. `getCommonSuperClass` must be able to load the classes - override it to use the
  game's class loader or a hierarchy map, or frame computation throws `TypeNotPresentException` /
  `ClassNotFoundException` [INFERRED from ASM's default implementation].
- Constructors are the classic trap: `uninitializedThis` frames must be correct around `super()` calls
  [INFERRED].
- Legacy `JSR`/`RET` bytecode breaks `COMPUTE_FRAMES`; obfuscated jars targeting older class versions
  can contain it. Expand JSR before instrumenting [INFERRED].
- Do not "fix" it with `-noverify`. It was deprecated in JDK 13 and is removed in JDK 27 [WEB S15, S40].

### 7.3 Retransformation verifies too

HotSpot's redefinition path calls `Verifier::verify(scratch_class, true, THREAD)` before installing
[WEB S12]. A bad frame during `RetransformClasses` comes back as `JVMTI_ERROR_FAILS_VERIFICATION` (62)
[WEB S3]. A recent report also notes that verifying retransformed JDK classes started failing on JDK 24
[WEB S41] - treat that as a version-sensitive area and test on the exact runtime.

### 7.4 `ClassFormatError` vs `VerifyError`

- `ClassFormatError` - the bytes are not a structurally valid class file (bad magic, bad constant pool,
  truncated attribute, unsupported major version is `UnsupportedClassVersionError`).
- `VerifyError` - structurally valid but semantically invalid bytecode/frames.
- `JVMTI_ERROR_INVALID_CLASS_FORMAT` (60) and `JVMTI_ERROR_UNSUPPORTED_VERSION` (68) are the JVMTI
  counterparts [WEB S3].

---

## 8. Retransformation and redefinition limits

The spec sentence, identical in Java 8 and Java 21 [WEB S3, S4]:

> "The retransformation may change method bodies, the constant pool and attributes. The
> retransformation must not add, remove or rename fields or methods, change the signatures of methods,
> change modifiers, or change inheritance."

Numbers from `jvmti.h` / the spec error list [WEB S3]:

| Code | Error | Trigger |
|---|---|---|
| 60 | `JVMTI_ERROR_INVALID_CLASS_FORMAT` | malformed class file (`ClassFormatError`) |
| 62 | `JVMTI_ERROR_FAILS_VERIFICATION` | bad frames/bytecode, `VerifyError` |
| 63 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_ADDED` | a method was added |
| 64 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_SCHEMA_CHANGED` | a field changed (added/removed/type) |
| 66 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_HIERARCHY_CHANGED` | superclass or interfaces changed |
| 67 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_DELETED` | a method was removed |
| 68 | `JVMTI_ERROR_UNSUPPORTED_VERSION` | class file version not supported |
| 70 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_CLASS_MODIFIERS_CHANGED` | class modifiers changed |
| 71 | `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_MODIFIERS_CHANGED` | method modifiers changed |
| 79 | `JVMTI_ERROR_UNMODIFIABLE_CLASS` | primitive, array, or implementation-defined class |
| 101 | `JVMTI_ERROR_ABSENT_INFORMATION` | e.g. no local variable table |

Other facts that bite:

- **Atomic per call:** on any error other than `JVMTI_ERROR_NONE`, none of the classes in the call get a
  new definition; on success all do [WEB S3].
- **No initialization:** redefinition does not run `<clinit>`; static field values are preserved [WEB S3].
- **Old frames keep running:** active stack frames continue executing the old method version; new
  invokes use the new version [WEB S3].
- **Breakpoints are cleared:** "All breakpoints in the class are cleared" [WEB S3].
- **Threads need not be suspended** [WEB S3].
- **Hidden classes are unmodifiable** on Java 15+ (`LambdaForm`, lambda proxies, `MethodHandles` hidden
  classes); primitive and array classes are always unmodifiable [WEB S4].
- **The Java-level `Instrumentation` API** surfaces the same restrictions:
  `UnsupportedOperationException` if the retransformation attempted unsupported changes,
  `UnmodifiableClassException` if the class cannot be modified, plus `ClassFormatError`,
  `NoClassDefFoundError` (name mismatch), `UnsupportedClassVersionError`, `ClassCircularityError`,
  `LinkageError` [WEB S6].
- **Transformer exceptions are swallowed:** "throwing an exception has the same effect as returning
  null" - the next transformer still runs and the load/redefine proceeds [WEB S38]. Log inside the
  transformer; never rely on the exception reaching the caller.
- **Cannot add fields.** Put added state in a side table (`WeakHashMap<Class<?>, State>` or a native
  map keyed by weak `jclass`) and clean it up on class unload, or the loader leaks [INFERRED].

---

## 9. JVMTI breakpoints and event overhead

### 9.1 Mechanism

- `SetBreakpoint` requires the `can_generate_breakpoint_events` capability and the live phase [WEB S3].
- HotSpot rewrites the bytecode at that location to the `_breakpoint` opcode and deoptimizes the method
  [WEB S28].
- C2 refuses to compile a method containing `_breakpoint`
  (`record_failure("breakpoint in method")`); C1 bails out
  (`BAILOUT_("concurrent setting of breakpoint")`) [WEB S28]. While a breakpoint is set, that method
  runs in the interpreter.
- On each hit the interpreter posts a `Breakpoint` event to the agent; a JDWP debugger then typically
  suspends all threads [WEB S42].

### 9.2 Measured overhead

| Configuration | Cost | Source |
|---|---|---|
| No-op `MethodEntry` callback (JDK 21) | 71.3 ns/callback vs 1.44 ns baseline (~50x) | [WEB S29] |
| `MethodEntry` + `MethodExit` (SPEC JVM98, JBB2005) | 7,696% geometric mean; 1,500%-42,000% range | [WEB S30] |
| `MethodEntry` on Richards | 50-100x | [WEB S31] |
| Debugger with method breakpoints | "slows the whole program", including startup | [WEB S32] |
| Exception events enabled | every exception in compiled code deoptimizes | [WEB S33] |

`MethodEntry`, `MethodExit`, `FramePop`, `SingleStep`, `FieldAccess` and `FieldModification` force
HotSpot into `interp_only_mode` (the `INTERP_EVENT_BITS` mask) [WEB S27]. Even acquiring the related
capabilities disables some fast paths (`UseFastEmptyMethods`, `UseFastAccessorMethods`) [WEB S27].

Breakpoints are narrower than method-entry events - only the methods that contain them are affected -
but the same deopt rule applies [WEB S28, S42]. Practical rule: use breakpoints for debugging, clear
them when done; in production use a bytecode-instrumented cheap guard (`if (flag) callback()`) instead,
and never enable `MethodEntry`/`MethodExit` for long-running play [WEB S27, S29, S31].

---

## 10. JNI discipline: references, exceptions, critical arrays

### 10.1 Local and global reference leaks

- Before entering a native method the VM guarantees at least **16** local references
  (`EnsureLocalCapacity` contract) [WEB S1].
- HotSpot grows beyond that (the spec names `-XX:MaxJNILocalCapacity`, default **65536**) but
  `-Xcheck:jni` warns first:
  `WARNING: JNI local refs: 35, exceeds capacity: 34` [WEB S1, S13].
- JDK-8297106 removed the `-Xcheck:jni` local-capacity accounting, so newer JDKs may no longer print
  that exact warning even when the pattern is wasteful [WEB S14].
- Local refs are freed only when the native method returns. Any loop that calls `FindClass`,
  `GetObjectClass`, `NewStringUTF`, `CallObjectMethod`, `GetObjectArrayElement` accumulates refs until
  then. Per iteration: `DeleteLocalRef`, or wrap the body in `PushLocalFrame(env, N)` /
  `PopLocalFrame(env, NULL)` [WEB S1, S43].
- Global refs (`NewGlobalRef`) are not freed automatically. A global ref to a `jclass` keeps the class
  and its loader alive - a metaspace/class-loader leak across reloads. Pair every `NewGlobalRef` with
  `DeleteGlobalRef` [WEB S43].
- Other platforms are stricter: older Android/ART aborted at 512 entries with
  `JNI ERROR (app bug): local reference table overflow (max=512)` [WEB S43, S44]. HotSpot's default is
  much larger, but the code pattern is the same bug.

### 10.2 Pending exceptions

After a JNI call raises an exception, only these functions are safe to call [WEB S2]:

```
ExceptionOccurred   ExceptionDescribe   ExceptionClear   ExceptionCheck
ReleaseStringChars ReleaseStringUTFChars ReleaseStringCritical
Release<Type>ArrayElements ReleasePrimitiveArrayCritical
DeleteLocalRef DeleteGlobalRef DeleteWeakGlobalRef
MonitorExit PushLocalFrame PopLocalFrame
```

- `ExceptionDescribe` prints a backtrace **and clears the exception** [WEB S1]. `ExceptionClear`
  explicitly clears; `ExceptionCheck` only tests.
- Calling anything else with a pending exception is undefined. `-Xcheck:jni` prints
  `WARNING in native method: JNI call made without checking exceptions when required to from ...`
  [WEB S13, S46].
- `Call<Type>Method` returns an undefined value when the Java method threw. Always `ExceptionCheck`
  before using the result [WEB S2, S44].
- If a native method returns with a pending exception, it propagates into Java - which is sometimes
  exactly what you want, and sometimes silently kills the caller.
- In a JVMTI callback, clear or return before touching other JNI/JVMTI functions; leaving an exception
  pending across VM internals is a common cause of `hs_err` with a `V` frame [INFERRED].

### 10.3 `GetPrimitiveArrayCritical`

The exact rules [WEB S1]:

> "After calling `GetPrimitiveArrayCritical`, the native code should not run for an extended period of
> time before it calls `ReleasePrimitiveArrayCritical`. We must treat the code inside this pair of
> functions as running in a 'critical region.' Inside a critical region, native code must not call other
> JNI functions, or any system call that may cause the current thread to block and wait for another Java
> thread. (For example, the current thread must not call `read` on a stream being written by another
> Java thread.)"

Also:

- The VM may disable GC during the critical section, so other threads can stall [WEB S1, S44].
- Multiple pairs may be nested; release in reverse order (LIFO) [WEB S1].
- Always check the returned pointer for `NULL` (`OutOfMemoryError` pending) and, when it matters, the
  `isCopy` out-flag [WEB S1].
- `ReleasePrimitiveArrayCritical(..., mode)`:
  - `0` - copy back and free;
  - `JNI_COMMIT` - copy back but keep the buffer;
  - `JNI_ABORT` - free without copying back (discard writes).
  [WEB S1, S44]
- `-Xcheck:jni` warns exactly: `Warning: Calling other JNI functions in the scope of
  Get/ReleasePrimitiveArrayCritical or Get/ReleaseStringCritical` [WEB S8 command-line options].
- Correct pattern: copy in, release quickly, then do the long work on a native buffer; or keep the
  critical window to a `memcpy`.

### 10.4 Threads

- `JNIEnv*` is valid only on the thread that owns it. Reusing another thread's env produces
  `FATAL ERROR in native method: Using JNIEnv in the wrong thread` [WEB S46].
- Native threads must `AttachCurrentThread` (or `AttachCurrentThreadAsDaemon`) before any JNI call,
  and `DetachCurrentThread` before exiting; attached threads keep the JVM alive if not detached
  [INFERRED from JNI invocation semantics].

---

## 11. Reading `hs_err_pid` files

### 11.1 Where it goes

By default `hs_err_pid<pid>.log` in the process working directory, falling back to `%TMP%`/`%TEMP%` on
Windows. `-XX:ErrorFile=<path>%%p.log` overrides (the `%p` placeholder becomes the PID) [WEB S8].

### 11.2 Anatomy (Windows example, Java 8 shape)

```
# A fatal error has been detected by the Java Runtime Environment:
#
#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x000000005b3191b7, pid=15012, tid=0x2924
#
# JRE version: Java(TM) SE Runtime Environment (8.0_202-b08) (build 1.8.0_202-b08)
# Java VM: Java HotSpot(TM) 64-Bit Server VM (25.202-b08 mixed mode windows-amd64 compressed oops)
# Problematic frame:
# V  [jvm.dll+0x691b7]
```

[WEB S39] - then:

- `Current thread (0x...): JavaThread "..." daemon [_thread_in_native, id=..., stack(...)]` [WEB S8]
- `siginfo: ExceptionCode=0xc0000005, reading address 0x...` [WEB S8]
- `Registers:`, `Top of Stack:`, `Stack:`, `Native frames:`, `Java frames:` [WEB S8]
- threads list, VM state, heap summary, dynamic libraries, VM Arguments, environment variables [WEB S8]

Frame letters [WEB S8]:

| Letter | Meaning |
|---|---|
| `C` | native C frame |
| `j` | interpreted Java frame |
| `V` | VM frame |
| `v` | VM-generated stub frame |
| `J` | other frame types, including compiled Java frames |

### 11.3 Triage order

1. Read `Problematic frame` first. `C [your_agent.dll+0x...]` -> our native code. `J`/`j` ->
   Java-level frames. `V`/`v [jvm.dll+...]` -> VM internals; still often caused by JNI misuse.
2. Read `Current thread` state. `_thread_in_native` + a `C` frame in our DLL means a JNI call
   returned something bad (null `jclass`/`jmethodID`, stale local ref, wrong thread, critical-section
   violation) [WEB S8, INFERRED].
3. Read `siginfo` address. `0x0`, `0x8`, `0xffffffffffffffff` are typical of a null/near-null
   dereference [INFERRED].
4. Read `Java frames` to see which of our methods was executing, and `Native frames` to see the last
   known library.
5. Read `VM Arguments` - is `-Xcheck:jni` on? Is the runtime the one you think?
6. Search for `Internal exceptions` - exceptions thrown in compiled code that the application may have
   swallowed.
7. On Windows, `module+0xoffset` is module-relative. Use the matching PDB (WinDbg/cdb), or
   `dumpbin`/`llvm-symbolizer` on the DLL, to turn the offset into a function [INFERRED].

### 11.4 Pattern table

| Symptom | Likely cause | Next step |
|---|---|---|
| `C [ojbs_agent.dll+...]` | bad `jclass`/`jmethodID`, stale local ref, wrong `JNIEnv`, critical-array violation | run with `-Xcheck:jni`; audit the last JNI calls |
| `V [jvm.dll+...]` + `Internal Error ... guarantee(...)` | VM assertion, often triggered by JNI misuse (pending exception, unbalanced critical, wrong thread) | get the VM frame symbol; check your last native call |
| `j ...` + `StackOverflowError` nearby | deep recursion, often in the transformer | bound recursion, do not transform your own agent classes |
| `J ...` compiled Java frame | Java-level bug (NPE, array index) that the VM reported fatally | read the Java frames and the exception section |
| No `hs_err` at all | process killed, OOM killer, `TerminateProcess`, or crash before the handler | check Windows Event Viewer/WER, launcher logs [INFERRED] |

Useful flags: `-XX:+ShowMessageBoxOnError` (attach a debugger before the crash),
`-XX:OnError="<cmd>"`, `-XX:+CreateCoredumpOnCrash`, `-XX:ErrorFile=...`, plus `-Xcheck:jni` and
`-verbose:jni` for JNI-level evidence [WEB S8, S1].

---

## 12. Concrete failure table (message -> cause -> fix)

| Message | Cause | Fix | Source |
|---|---|---|---|
| `NoClassDefFoundError: com/foo/Bar` after `DefineClass` | defining loader cannot see `Bar` (often bootstrap loader passed) | pass the app loader or split a bootstrap-safe shim | [WEB S21, S1] |
| `NoClassDefFoundError: Could not initialize class X` | earlier `<clinit>` failure | find the first `ExceptionInInitializerError`, fix the init, restart | [WEB S20, S45] |
| `NoClassDefFoundError: X (wrong name: Y)` | `DefineClass` name argument != class file name | pass `NULL` or the exact internal name | [WEB S1, S20] |
| `LinkageError: loader constraint violation ...` | duplicate definition by two loaders | never define a class that is already visible; transform instead | [WEB S23] |
| `NULL` from `GetStaticMethodID`, `NoSuchMethodError` pending | wrong name or descriptor | exact descriptor, obfuscation mapping, clear exception | [WEB S1] |
| `ExceptionInInitializerError` from `GetStaticMethodID` | class init failed (too early, missing GL context, bad static) | defer lookup until after game init; log `ExceptionDescribe` | [WEB S20, S45] |
| `InaccessibleObjectException: ... module java.base does not "opens ..."` | Java 17 strong encapsulation | `--add-opens <module>/<pkg>=ALL-UNNAMED` | [WEB S35, S10] |
| `NoSuchFieldException: b` | obfuscated field renamed | resolver by type/descriptor + mapping, not name | [LOCAL 19/28, INFERRED] |
| `VerifyError: Expecting a stackmap frame at branch target N` | stale/missing `StackMapTable` after ASM edit | `ClassWriter.COMPUTE_FRAMES` + correct `getCommonSuperClass` | [WEB S24, S5] |
| `VerifyError: Bad type on operand stack` | wrong frame types | same | [WEB S25] |
| `JVMTI_ERROR_FAILS_VERIFICATION` (62) | retransformed bytes fail verification | recompute frames, test on the target JDK | [WEB S3, S12] |
| `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_SCHEMA_CHANGED` (64) | field added/removed/changed | move state to a side table | [WEB S3] |
| `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_ADDED` (63) | new method in retransform | call existing methods only | [WEB S3] |
| `WARNING: JNI local refs: N, exceeds capacity: M` | local refs accumulated | `PushLocalFrame`/`PopLocalFrame`, `DeleteLocalRef` | [WEB S13, S1] |
| `WARNING in native method: JNI call made without checking exceptions ...` | pending exception ignored | `ExceptionCheck` after every throwing call | [WEB S13, S2] |
| `Warning: Calling other JNI functions in the scope of Get/ReleasePrimitiveArrayCritical` | JNI call inside a critical section | copy out, release, then call JNI | [WEB S8, S1] |
| `FATAL ERROR in native method: Using JNIEnv in the wrong thread` | env used off its thread | attach the thread / pass env correctly | [WEB S46] |
| `hs_err` with `V [jvm.dll+...]` and `_thread_in_native` | VM bug or JNI misuse | reproduce with `-Xcheck:jni`, inspect the last `C` frame | [WEB S8, INFERRED] |

---

## 13. Ranked top-10 what to take next

1. **Run every dev launch of the agent with `-Xcheck:jni` (and `-verbose:jni` when chasing refs).**
   It catches pending-exception misuse, wrong-thread envs, invalid IDs and critical-section
   violations before they become `hs_err` files. Highest information per minute.
2. **Write down one loader rule and enforce it: game-aware helper code lives in the game/app loader;
   only a dependency-free shim goes on the bootstrap search path.** Audit every `DefineClass` for a
   `NULL` loader. This prevents the entire `NoClassDefFoundError` class of failure [WEB S1, S7].
3. **Defer `GetStaticMethodID` until the game is initialized, and check the pending exception on every
   lookup.** The class-init side effect is the difference between `NoSuchMethodError` and a permanently
   erroneous class [WEB S20, S45].
4. **Build an obfuscation-tolerant member resolver:** match fields/methods by descriptor, declaring
   class walk and declaration order, backed by a mapping file; cache `Field`/`MethodHandle`, never
   names [LOCAL 19/28, INFERRED].
5. **Standardize on ASM `COMPUTE_FRAMES` with a game-aware `getCommonSuperClass`, and add a pre-install
   verification step.** `COMPUTE_MAXS` alone is the direct cause of the most common `VerifyError`
   [WEB S24, S5].
6. **Keep retransformation body-only.** No new fields or methods; state goes into a weak side table.
   Handle the exact error codes 62-71/79 and log them with class name.
7. **Replace production breakpoints with instrumented guards, and clear breakpoints after debugging.**
   Breakpoints deopt and block JIT for the method; `MethodEntry`/`MethodExit` are far worse
   [WEB S28, S29, S30].
8. **Wrap per-class/per-entity native loops in `PushLocalFrame`/`PopLocalFrame`, and pair every global
   ref.** Add a debug counter for live refs if the loop is long-running [WEB S1, S43].
9. **Keep critical sections copy-shaped:** `GetPrimitiveArrayCritical` -> `memcpy` -> release -> do the
   real work outside. Never call JNI or block inside [WEB S1].
10. **Add an `hs_err` triage checklist to the repo docs:** grep the signal, problematic frame, current
    thread, native frames and VM arguments; keep PDBs for `ojbs_agent.dll` and the exact JDK symbol
    path. Most crash reports become one-line diagnoses once the frame type is read [WEB S8, S39].

---

## 14. No-data / open questions

- No authoritative, version-current benchmark of JVMTI **`Breakpoint`** events alone (as opposed to
  `MethodEntry`/`MethodExit`) was found. The mechanism (deopt + interpreter + per-hit event) is
  documented [WEB S28]; the cost is workload-dependent. `no-data` for a single overhead number.
- No source was found that precisely states the local-ref capacity of HotSpot for a *specific* JDK 8
  update beyond the documented `MaxJNILocalCapacity` default (65536) and the guaranteed 16 [WEB S1].
- The JDK 24 retransform-verification change is reported in a secondary source [WEB S41] and was not
  reproduced here; verify on the exact runtime `[INFERRED]`.
