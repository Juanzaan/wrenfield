# 136 - Rust <-> JVM interop for the ojbs agent (jni-rs, jvmti-bindings, JNI safety)

**Date:** 2026-12-19. **Scope:** best practices for a Rust `cdylib` running inside the JVM, read against our own agent.
**Writes:** this file only. No `crates/`, `java/` or existing `research/*.md` was modified.

**Tag legend**

| Tag | Meaning |
|---|---|
| `[WEB Wn]` | read from the cited URL this pass (source table in section 1) |
| `[LOCAL Ln]` | read from this repository or from the pinned crate source on this machine |
| `[INFERRED]` | a consequence I reasoned out; not directly observed |

---

## 0. Headline

1. **There are two Rust JNI worlds in this repo's orbit.** `jni` (jni-rs) 0.22 is the general-purpose, lifetime-checked JNI crate `[WEB W4-W10]`; `jvmti-bindings` 3.0.2 is the agent-first crate we actually depend on, and it exposes a much thinner, `unsafe`-first `JniEnv` `[LOCAL L1, L13]`.
2. **jni 0.22 split `JNIEnv` into `EnvUnowned` (FFI-safe, the native-method argument) and `Env` (non-FFI, borrowed from an attach guard or `with_env`)** `[WEB W5]`. `Env` is `!Send + !Sync`, and a `&mut Env` represents the top JNI stack frame, with a runtime check that panics when violated `[WEB W6]`.
3. **`Global<T>` and `Auto<T>` are the 0.22 reference story** - generic, transparent wrappers; `Global` is `Send + Sync` and deletes on drop, `Auto` deletes a local reference early `[WEB W8, W9]`. `bind_java_type!` generates typed wrappers, a cached-ID API struct and native-method registration `[WEB W10]`.
4. **`JNI_OnLoad` is a `System.loadLibrary` concept, not a JVMTI-agent concept.** It must return a JNI version constant; `JNI_VERSION_1_8` is the floor for statically linked libraries and the right answer for a 1.8.9 target. Our agent is loaded with `-agentpath`, so its entry point is `Agent_OnLoad`, which returns `JNI_OK`, not a version `[WEB W1, W2; LOCAL L13]`.
5. **jvmti-bindings 3 gives us callback-scoped `JvmtiRef` / `JniEnvRef`, complete `Jvmti` wrappers, capability presets and a bounded class-file parser** `[LOCAL L13]`. Its `JniEnv` is deliberately not jni-rs: methods are `unsafe`, local references are raw `jobject`s, and MUTF-8 is validated explicitly.
6. **JVMTI never guarantees a `JNIEnv` in every callback.** `CallbackContext::jni()` returns `Option<&JniEnvRef>`; using an environment you did not receive is the classic wrong-thread crash `[LOCAL L13; WEB W3]`.
7. **Local references are frame-scoped and finite.** The VM guarantees 16 on native entry; HotSpot caps at 65536 by default; an attached native thread does not free them until it detaches `[WEB W1, W3]`. We currently use zero `PushLocalFrame` calls and rely on manual `delete_local_ref` `[LOCAL L2, L3, L4]`.
8. **Cached classes must be global references, cached method/field IDs must not.** IDs are opaque and valid until the class unloads; a `jclass` local dies at frame exit `[WEB W3]`. We cache the `Boot` class and several loaders as global refs, then store them as `usize` so the agent struct stays `Send + Sync` `[LOCAL L3]`.
9. **Exception checking is not optional.** Only a small set of JNI functions may run with a pending exception `[WEB W3]`. Our render and hook code checks after nearly every call, but `native::register_natives` returns an error code and leaves the `NoSuchMethodError` pending `[LOCAL L2]`.
10. **A JNI call costs tens of nanoseconds here:** 24-32 ns per empty native call measured by `tools/native-bench` `[LOCAL L8]`. Only batch-sized work wins; transform, mesh and hash are the three measured winners, collision/frustum are parity, light and deflate lose `[LOCAL L7, L8]`.
11. **Never unwind across the FFI boundary.** `extern "system"` is a non-unwinding ABI; unwinding through it is undefined behaviour `[WEB W12]`. We wrap native entry points in `catch_unwind` and `export_agent!` catches lifecycle panics, but `panic = "abort"` defeats both `[LOCAL L2, L13]`.
12. **Most `hs_err` files in an agent are JNI misuse before they are VM bugs.** Read `Problematic frame` first: a `C [ojbs_agent.dll+...]` frame points at us, a `V [jvm.dll+...]` frame with `_thread_in_native` often still means a pending exception, stale reference, unbalanced critical section or wrong thread `[LOCAL L10; INFERRED]`.

---

## 1. Sources

### Web

| # | Source | URL |
|---|---|---|
| W1 | JNI Specification (Java 17), Chapter 4 - JNI Functions (`PushLocalFrame`, `PopLocalFrame`, `GetPrimitiveArrayCritical`, `RegisterNatives`, `NewDirectByteBuffer`, `GetDirectBufferAddress/Capacity`, exception rules) | https://docs.oracle.com/en/java/javase/17/docs/specs/jni/functions.html |
| W2 | JNI Specification (Java 17), Chapter 5 - Invocation API (`AttachCurrentThread`, `AttachCurrentThreadAsDaemon`, `DetachCurrentThread`, `JNI_OnLoad`) | https://docs.oracle.com/en/java/javase/17/docs/specs/jni/invocation.html |
| W3 | Android NDK - JNI tips (threads, local/global refs, exceptions, arrays, direct buffers, `RegisterNatives`) | https://developer.android.com/ndk/guides/jni-tips |
| W4 | jni crate 0.22.5 documentation (docs.rs) | https://docs.rs/jni/latest/jni/ |
| W5 | jni-rs `CHANGELOG.md` (0.22.0 - 0.22.5, plus the 0.21.1 baseline) | https://github.com/jni-rs/jni-rs/blob/master/CHANGELOG.md |
| W6 | `jni::Env` 0.22.5 documentation | https://docs.rs/jni/latest/jni/struct.Env.html |
| W7 | `jni::EnvUnowned` 0.22.5 documentation | https://docs.rs/jni/latest/jni/struct.EnvUnowned.html |
| W8 | `jni::refs::Global` 0.22.5 documentation | https://docs.rs/jni/latest/jni/refs/struct.Global.html |
| W9 | `jni::refs::Auto` 0.22.5 documentation | https://docs.rs/jni/latest/jni/refs/struct.Auto.html |
| W10 | `jni::bind_java_type!` 0.22.5 documentation | https://docs.rs/jni/latest/jni/macro.bind_java_type.html |
| W11 | jni-rs issue #257 - `JNI_OnLoad` returning `JNI_VERSION_1_8` | https://github.com/jni-rs/jni-rs/issues/257 |
| W12 | The Rust Reference - Panic / unwinding across FFI boundaries | https://doc.rust-lang.org/reference/panic.html |

### Local

| # | Source | Path |
|---|---|---|
| L1 | Agent dependency manifest (`jvmti-bindings = "3"`, `crate-type = ["cdylib"]`) | `crates/ojbs-agent/Cargo.toml` |
| L2 | JNI bridge, native entry points, `RegisterNatives` table, `AttachedThread` | `crates/ojbs-agent/src/native.rs` |
| L3 | Java helper bridge, cached IDs, global refs, exception checks | `crates/ojbs-agent/src/render.rs` |
| L4 | Agent lifecycle, breakpoints, hooks, workers, JNI call sites | `crates/ojbs-agent/src/lib.rs` |
| L5 | Hook bookkeeping (`HookState`, breakpoints keyed by `jmethodID`) | `crates/ojbs-agent/src/hooks.rs` |
| L6 | Render-scene JNI calls | `crates/ojbs-agent/src/render_scene.rs` |
| L7 | Native acceleration architecture and measured crossover | `docs/NATIVE-ACCEL.md` |
| L8 | Native benchmark results (JNI fixed cost, crossover, speedups) | `tools/native-bench/RESULTS.md` |
| L9 | Native benchmark JNI entry points and `RegisterNatives` | `tools/native-bench/src/jni_exports.rs` |
| L10 | Java runtime/reflection/JNI pitfalls, `hs_err` triage | `research/110-intel-java-runtime-pitfalls.md` |
| L11 | 1.8.9 crash catalogue | `research/111-intel-1889-crash-book.md` |
| L12 | Locked dependency version (`jvmti-bindings 3.0.2`) | `Cargo.lock` |
| L13 | Pinned crate source and docs: `jvmti-bindings-3.0.2` in the cargo registry (`src/lib.rs`, `src/env.rs`, `src/jni_wrapper.rs`, `src/callbacks.rs`, `src/classfile.rs`, `docs/PUBLIC_API.md`, `docs/PITFALLS.md`, `docs/SAFETY.md`, `docs/EMBEDDING.md`, `docs/PERFORMANCE_REFERENCE_3_0.md`) | `%USERPROFILE%\.cargo\registry\src\index.crates.io-*\jvmti-bindings-3.0.2` |
| L14 | Our own class-file parser used by the transformer | `crates/ojbs-decomp/src/classfile.rs` |
| L15 | Bounded transform pipeline and its limits | `crates/ojbs-agent/src/transformer.rs` |

---

## 2. The `jni` crate 0.22 vs 0.21, and how our code uses `jvmti_bindings::JniEnv`

### 2.1 The 0.22 shape

The 0.22.0 release (2026-02-17) was a large, source-breaking redesign; 0.22.0 and 0.22.1 were yanked; 0.22.2 followed on 2026-03-01 and 0.22.5 (2026-12-15) is current `[WEB W5]` (`[INFERRED]`: the 0.22.2 line is the first one to depend on in practice, since the two earlier releases were withdrawn).

**`EnvUnowned` and `Env`.** `JNIEnv` is no longer a `#[repr(transparent)]` FFI pointer wrapper. It split in two `[WEB W5]`:

- `EnvUnowned<'local>` is FFI-safe. It captures the raw `JNIEnv*` that the JVM passes to a native method and associates it with the caller's JNI stack-frame lifetime. `with_env` upgrades it to `Env` for a closure, and wraps that closure in `catch_unwind` `[WEB W7]`.
- `Env<'local>` is the non-FFI handle. It is `!Send + !Sync`, and it can only be obtained from a thread attachment (`AttachGuard`), from `EnvUnowned::with_env`, or from `JavaVM` frame helpers `[WEB W6]`.

`Env` implements a runtime *top-frame* check: creating a local reference through a `&mut Env` that is not the top JNI frame panics. The documented rule of thumb is "keep only one `Env` in scope at a time" `[WEB W6]`.

The native-method shape in 0.22:

```rust
use jni::{Env, EnvUnowned, objects::JClass};

#[unsafe(no_mangle)]
pub extern "system" fn Java_example_Hello_hello<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jni::sys::jint {
    // with_env catches panics; resolve maps Err and Panic to an ErrorPolicy.
    unowned
        .with_env(|env: &mut Env| -> jni::errors::Result<_> {
            // Use env here.
            Ok(0)
        })
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}
```

`EnvOutcome::resolve::<ErrorPolicy>()` is where errors and panics become JNI exceptions or defaults. Built-in policies are `ThrowRuntimeExAndDefault`, `LogErrorAndDefault` and `LogContextErrorAndDefault` `[WEB W5]`.

**`Global`.** 0.21's `GlobalRef` (an `Arc` holding a reference and a VM pointer) became `Global<T>`, a generic transparent wrapper over a `'static` reference type such as `Global<JClass<'static>>`. It is `Send + Sync`, it is **not** `Clone` (creating a second global requires `env.new_global_ref`), and `Drop` deletes the reference. Dropping a `Global` on an unattached thread silently attaches that thread for the scope of the deletion, which the docs call a severe performance penalty and log a warning for `[WEB W8]`.

**`Auto`.** `AutoLocal` was renamed `Auto`. `Auto<'local, T>` deletes a local reference on drop, for loops that would otherwise accumulate locals until the frame unwinds. The docs explicitly prefer `with_local_frame` for bulk release and say `Auto` is often unnecessary in a native method `[WEB W9]`.

**`bind_java_type!`.** Added in 0.22.0. It generates a `Reference` wrapper type, an API struct that caches the class and every method/field ID, typed constructors/methods/fields, and native-method registration. Native methods get `catch_unwind` by default (`catch_unwind = false` aborts on panic), an error policy, and optional JNI symbol export `[WEB W10]`.

**`JNI_OnLoad`.** This is the `System.loadLibrary` lifecycle hook, not the JVMTI agent hook. The JNI spec says the VM calls `JNI_OnLoad` when the library is loaded, that the return value is the JNI version the library needs, and that an unrecognised version makes the VM unload the library `[WEB W2]`. For a 1.8.9 target the return is `JNI_VERSION_1_8` (jni-rs 0.22 itself requires at least JNI 1.4 and the conventional example returns `JNI_VERSION_1_8`) `[WEB W5, W11]`. A statically linked library's `JNI_OnLoad_L` is required to return `JNI_VERSION_1_8` or later `[WEB W2]`.

### 2.2 The 0.21 shape

0.21.1 (2023-03-08) is the last 0.21 release `[WEB W5]`. Its shape:

- `JNIEnv<'local>` is the environment itself: a pointer wrapper with a local-frame lifetime. Native methods receive it by value: `extern "system" fn Java_...(env: JNIEnv, class: JClass, ...)`.
- `GlobalRef` is an owning `Arc`-style guard. `AutoLocal<'local, T>` is the early-delete local guard.
- `JNIEnv::with_local_frame` exists (0.21.1 `src/wrapper/jnienv.rs:846`), as does `JavaVM::attach_current_thread`, `attach_current_thread_permanently`, `attach_current_thread_as_daemon` and `get_env` (0.21.1 `src/wrapper/java_vm/vm.rs:259-349`) `[LOCAL: jni-0.21.1 registry source]`.
- No `bind_java_type!`, no `native_method!`, no `jni_str!`/`jni_sig!` compile-time string and signature macros, no generic `Global<T>` `[WEB W5]`.

### 2.3 The migration-relevant changes

| 0.21 item | 0.22 replacement | Why it matters to us |
|---|---|---|
| `JNIEnv` by value in native methods | `EnvUnowned`, then `Env` via `with_env` | FFI safety and a named stack-frame lifetime `[WEB W5, W7]` |
| `GlobalRef` | `Global<T>` | no `Clone`; dropping attaches if needed `[WEB W8]` |
| `AutoLocal` | `Auto` | same job, renamed `[WEB W9]` |
| `attach_current_thread_as_daemon` | **removed** | daemon attach semantics were judged poorly defined `[WEB W5]` |
| `JavaVM::get_env` | `JavaVM::get_env_attachment` | returns an `AttachGuard` |
| `JavaStr` | `MUTF8Chars` | MUTF-8, not UTF-8 `[WEB W5]` |
| raw `&str` signatures | `MethodSignature` / `FieldSignature` | compile-time signature parsing `[WEB W5]` |

`jni` 0.22 removed daemon attachment because the state after `DestroyJavaVM` is undefined `[WEB W5]`. That is a jni-rs design decision, not a JNI rule: the JNI spec still defines `AttachCurrentThreadAsDaemon` and still says a daemon thread does not keep the VM from exiting `[WEB W2]`.

### 2.4 How our code uses `jvmti_bindings::JniEnv`

We do not depend on the `jni` crate at all: `crates/ojbs-agent/Cargo.toml` has `jvmti-bindings = "3"` and no `jni` entry `[LOCAL L1]`. `jvmti_bindings::JniEnv` is a much thinner wrapper than jni-rs:

```rust
// crates/ojbs-agent/src/native.rs:782
fn env_of(raw: *mut jni::JNIEnv) -> Option<JniEnv> {
    if raw.is_null() {
        None
    } else {
        Some(unsafe { JniEnv::from_raw(raw) })
    }
}
```

- `JniEnv` is `!Send + !Sync` (`PhantomData<Rc<()>>`) and holds a raw `*mut JNIEnv` `[LOCAL L13 jni_wrapper.rs]`.
- Every operation is an `unsafe fn`; the caller owns the JNI validity proof `[LOCAL L13]`.
- Inside JVMTI callbacks we receive `JniEnvRef<'callback>`, which derefs to `JniEnv` and is scoped to the callback `[LOCAL L13 callbacks.rs]`. The agent passes `&JniEnvRef` through `render.rs`, `render_scene.rs` and `lib.rs` rather than storing it `[LOCAL L3, L4, L6]`.
- In native methods we reconstruct `JniEnv` from the raw pointer on every call and never store it `[LOCAL L2]`.

There are no `Env`/`EnvUnowned`/`Global<T>`/`Auto<T>` types on our side; the equivalents are `JniEnv`, `JniEnvRef`, `GlobalRef` (a `!Send + !Sync` guard) and `LocalRef`/`LocalFrame` `[LOCAL L13]`.

---

## 3. `jvmti-bindings` 3 API surface relevant to us

Pinned at 3.0.2 `[LOCAL L12]`. The public surface is deliberately small: `env`, `sys`, `classfile`, `prelude`, `embed` (feature), `advanced` (feature), `agent`, `callbacks`, `version`, `mutf8` `[LOCAL L13 docs/PUBLIC_API.md]`.

### 3.1 `Jvmti`

`Jvmti` wraps a `jvmtiEnv*` and returns `Result<_, jvmtiError>` from almost everything `[LOCAL L13 src/jvmti_wrapper.rs]`. The methods our agent uses:

| Need | Method |
|---|---|
| obtain from the agent VM | `Jvmti::new(&JavaVmRef)` / `context.vm().jvmti()` |
| capabilities | `add_capabilities`, `add_capabilities_with(|caps| ...)`, `get_capabilities` |
| callback table | `set_default_agent_callbacks()` |
| events | `enable_events_global(&[...])`, `enable_class_file_load_hook_events()`, `enable_vm_lifecycle_events()`, `disable_events_global` |
| class/method inspection | `get_class_signature`, `get_method_name`, `get_class_methods`, `get_bytecodes`, `get_method_location` |
| breakpoints | `set_breakpoint`, `clear_breakpoint` |
| locals | `get_local_object`, `get_local_int`, ... |
| redefinition | `retransform_classes`, `redefine_classes` |
| allocation | `allocate` -> `JvmtiAllocation`, `deallocate_raw` |

`JvmtiAllocation` is an owning guard for memory the JVM allocated; it must be released with JVMTI `Deallocate`, never `free` `[LOCAL L13 docs/SAFETY.md]`.

### 3.2 `JniEnv`

Complete fixed-signature JNI coverage, including the typed `jvalue` (`A`) call families `[LOCAL L13 docs/PUBLIC_API.md]`. Functions we touch:

- `exception_check`, `exception_clear`, `exception_describe`, `exception_occurred`, `throw`, `throw_new`
- `new_global_ref`, `delete_global_ref`, `new_local_ref`, `delete_local_ref`
- `push_local_frame` -> `LocalFrame`, `pop_local_frame_raw`
- `get_array_length`, `new_byte_array`, `get/set_byte_array_region`, `new_float_array`, `set_float_array_region`
- `get_primitive_array_critical` -> `PrimitiveArrayCritical`
- `new_direct_byte_buffer`, `get_direct_buffer_address`, `get_direct_buffer_capacity`
- `get_method_id_cstr`, `get_static_method_id_cstr`, `get_field_id_cstr`, `get_static_field_id_cstr`
- `register_natives`

The allocation-free `&CStr` variants are the ones to use in callback hot paths; the `&str` versions allocate a `CString` and validate MUTF-8 `[LOCAL L13 docs/PUBLIC_API.md]`.

`PrimitiveArrayCritical` is an RAII lease: `element_count()`, `as_ptr()`, `is_copy()`, `close()` and `abort()`; drop releases with copy-back `[LOCAL L13 jni_wrapper.rs]`. `LocalFrame` pops on drop unless consumed by `pop(result)` or `close()` `[LOCAL L13 jni_wrapper.rs]`.

### 3.3 Callbacks and contexts

- `CallbackContext<'callback>` carries `JvmtiRef` (always present) and `Option<JniEnvRef>` `[LOCAL L13 callbacks.rs]`.
- `JniEnvRef` / `JvmtiRef` are borrowed, non-escaping views. `CallbackContext::jni()` returns `None` when the native callback has no `JNIEnv*`; the crate never manufactures one `[LOCAL L13 docs/MIGRATING_2_TO_3.md]`.
- Event payloads are typed (`ClassEvent`, `ClassFileLoadHookEvent`, `LocationEvent`, `ThreadEvent`, ...) and `#[non_exhaustive]` `[LOCAL L13]`.
- The `Agent` trait has one canonical method per event, e.g. `class_prepare`, `breakpoint`, `class_file_load_hook<'callback>(CallbackContext<'callback>, ClassFileLoadHookEvent<'callback>)`, `vm_init`, `vm_death`, `on_load`, `on_unload` `[LOCAL L13 src/lib.rs]`.
- `ClassFileLoadHookEvent::set_transformed_class(&context, &bytes)` is the only supported way to publish replacement bytes; writing the output pointers by hand can leak and can roll back on panic `[LOCAL L13 docs/PITFALLS.md]`.

Our implementation wires `on_load`, `vm_init`, `class_prepare`, `breakpoint`, `class_file_load_hook`, `vm_death` and `on_unload` in `crates/ojbs-agent/src/lib.rs:4315-4703`, then calls `export_agent!(OjbsAgent)` `[LOCAL L4]`.

### 3.4 Capabilities

Capabilities are requested as a bitfield and only take effect before the corresponding event is enabled. Our on-load block (`lib.rs:4400-4425`) requests:

```rust
jvmti.add_capabilities_with(|caps| {
    caps.set_can_generate_all_class_hook_events(true);
    if config.hooks.any() {
        caps.set_can_generate_breakpoint_events(true);
        caps.set_can_access_local_variables(true);
    }
})
```

`[LOCAL L4]`

`can_generate_all_class_hook_events` is the one that makes `ClassFileLoadHook` fire for classes loaded by any loader; `can_access_local_variables` is what makes `GetLocalObject` at a breakpoint legal. A rejected capability degrades the feature instead of failing VM startup - only a missing JVMTI environment is fatal `[LOCAL L4]`.

### 3.5 The class-file parser module

`jvmti_bindings::classfile` is a zero-dependency, resource-bounded parser `[LOCAL L13 src/classfile.rs]`:

- `ClassFile::parse(bytes)` / `parse_with_limits(bytes, ClassFileParseLimits)`.
- `ClassFileParseLimits` defaults: 256 MiB input, 256 MiB cumulative allocation, annotation nesting 256, attribute nesting 64.
- `ClassFile { minor_version, major_version, constant_pool, access_flags, this_class, super_class, interfaces, fields, methods, attributes }`, plus `FieldInfo`, `MethodInfo`, `ConstantPool`.
- `ConstantPool::get(index)` -> `&CpInfo`, `get_utf8` -> `&str`, `get_java_string` -> `&JavaString`.
- `JavaString` keeps exact MUTF-8 semantics: `as_str()`, `to_utf16()`, `to_modified_utf8()`, `to_string_lossy()`.
- Typed attributes through Java 28 (`CodeAttribute`, `StackMapTableAttribute`, annotations, `ModuleAttribute`, `RecordComponent`, ...), with unknown attributes preserved opaquely.
- `ClassFileError` for every failure.

**We do not use this module at present.** `crates/ojbs-agent/src/transformer.rs` and the class hook use `ojbs_decomp::classfile::ClassFile::parse` `[LOCAL L15, L14]`, which is the parser the transformer needs: it resolves constant-pool indices to names during parsing and decodes method bytecode, capped at 64 MiB and Java 21 (major 65) `[LOCAL L14]`. `jvmti_bindings::classfile` is the right tool for a read-only inspector that must accept a newer class file or preserve an unknown attribute - not for bytecode editing.

---

## 4. Safe JNI patterns

### 4.1 Local reference frames

Facts `[WEB W1]`:

- On entry to a native method the VM guarantees at least **16** local references.
- `PushLocalFrame(env, capacity)` creates a frame with at least `capacity` references; returns 0, or a negative value with `OutOfMemoryError` pending.
- `PopLocalFrame(env, result)` frees every local in the frame and returns a local in the previous frame for `result` (or `NULL`).
- Capacity is capped by the VM; HotSpot's `-XX:MaxJNILocalCapacity` defaults to 65536.
- Exceeding the ensured capacity is not an error until the VM cannot grow the frame: then it calls `FatalError`.

The Android guidance adds the detail that matters most for us: **on a native thread attached with `AttachCurrentThread`, local references are never freed automatically until the thread detaches** `[WEB W3]` (`[INFERRED]`: the same frame lifetime follows from the JNI spec's "freed after the native method returns" rule `[WEB W1]`, and an attached thread has no native-method return until it detaches). A long-lived attached worker that creates a local per work item leaks until it exits.

API shapes:

- jni 0.21: `env.with_local_frame(capacity, |env| ...)`.
- jni 0.22: `Env::with_local_frame`, plus `Auto<T>` for one-off locals `[WEB W5, W9]`.
- jvmti-bindings 3: `jni.push_local_frame(capacity)? -> LocalFrame`, then `frame.pop(result)` (unsafe) or `frame.close()`; dropping pops `[LOCAL L13]`.

Our code today: **no `PushLocalFrame` anywhere in `crates/ojbs-agent/src`**, and manual `delete_local_ref` counts of 36 in `render.rs`, 110 in `lib.rs`, 16 in `render_scene.rs` `[LOCAL L3, L4, L6]`. The manual discipline is real, but a frame around each callback body (16-64 slots) would make it structural. `[INFERRED]`: a `LocalFrame` at the top of `on_frame`, `on_chat`, `on_payload_in/out` and each entity-render callback removes the entire class of "forgot one delete on an early-return path" leaks.

### 4.2 Global references for cached classes and methods

- A `jclass` returned by `FindClass` is a local reference and **must** be protected with `NewGlobalRef` before being cached `[WEB W3]`.
- `jmethodID` and `jfieldID` are opaque IDs, not object references; never pass them to `NewGlobalRef` `[WEB W3]`.
- IDs stay valid until the class is unloaded; a global class reference keeps the class (and its loader) alive, which is why caching IDs for the game's lifetime is sound but leaks the loader at exit - acceptable in a game process `[WEB W3; INFERRED]`.
- Never compare references with `==`; use `IsSameObject` `[WEB W3]`.
- Dropping a `Global`/`GlobalRef` needs a JNI call; on an unattached thread that forces a temporary attach `[WEB W8; LOCAL L13]`.

Our code caches `Boot` (`render.rs:1206`) and callback loaders (`render.rs:782`, stored in `CALLBACK_LOADERS` at `render.rs:65`) as global refs, then holds everything in `usize` fields (`RenderHelper`, `WorldPushIds`, `ApolloPushIds`) so `OjbsAgent` remains `Send + Sync` `[LOCAL L3]`. Two consequences to keep documented:

1. The raw `usize` loses the guard's `Drop`; the references live to VM exit by design `[LOCAL L3]`.
2. `GlobalRef` in jvmti-bindings is itself `!Send + !Sync` (`PhantomData<Rc<()>>`) `[LOCAL L13]`, so the cast is what makes the state shareable - not a property of `GlobalRef`.

### 4.3 Keeping `jmethodID` valid across retransform

The JVMTI rules, as recorded in our own pitfall sweep `[LOCAL L10]`:

- After `RedefineClasses`, the original `jmethodID` refers to the **new** method version; the obsolete old version gets a new ID, testable with `IsMethodObsolete`.
- Breakpoints set in a class are cleared by redefinition.
- Retransformation cannot change the class schema: no added/removed fields or methods, no signature/modifier/hierarchy changes (errors 62-71, 79).

Practical rules for us `[INFERRED]` (from `[LOCAL L10, L4, L5]`):

- Our hook map is keyed by `jmethodID` (`HookState.breakpoints: HashMap<usize, HookKind>`, `hooks.rs:118-132`) `[LOCAL L5]`. After any retransform/redefine of a hooked class, that map must be cleared and the hooks re-armed, because the breakpoints were dropped by the VM and the stored IDs may now name the obsolete version.
- The cached `RenderHelper` IDs are IDs of helper methods (`Boot.*`), which are never retransformed by our pipeline; they stay valid while the `Boot` global ref lives `[LOCAL L3; INFERRED]`.
- `crates/ojbs-agent` does not call `retransform_classes` or `redefine_classes` anywhere today - the transform pipeline only changes bytes during the initial `ClassFileLoadHook` `[LOCAL L4, L15]`. So the invalidation path is latent, not active. The moment a `retransform=` option is added, the re-arm logic must land in the same change.

### 4.4 Exception check and clear after every JNI call

- Many JNI functions may throw. With a pending exception only a small set of functions is legal: `DeleteGlobalRef`, `DeleteLocalRef`, `DeleteWeakGlobalRef`, `ExceptionCheck`, `ExceptionClear`, `ExceptionDescribe`, `ExceptionOccurred`, `MonitorExit`, `PopLocalFrame`, `PushLocalFrame`, the array/string `Release*` functions `[WEB W3]`.
- `Call<Type>Method` returns an undefined value when the Java method threw; always check before using the result `[WEB W3]`.
- jni 0.22 maps internal JNI failures to `Err(Error::JavaException)` but **does not clear** the exception; the caller decides `[WEB W6]`.
- jvmti-bindings' high-level helpers likewise do not turn a pending Java exception into a `Result`; check, propagate or clear deliberately `[LOCAL L13 docs/PITFALLS.md #17]`.

Our code does this well in the callback paths - `exception_check` appears 32 times in `render.rs`, 31 in `lib.rs`, 9 in `render_scene.rs` `[LOCAL L3, L4, L6]`, with `clear_exception`/`clear_exc` helpers (`render.rs:630`, `lib.rs:3780`). The gap is `native::register_natives` `[LOCAL L2]`:

```rust
// crates/ojbs-agent/src/native.rs:1051
unsafe { env.register_natives(class, &methods) }
```

`RegisterNatives` throws `NoSuchMethodError` when a name/signature does not match a native declaration `[WEB W1]`. We return `Err(code)` and the caller logs it, but the pending exception stays on that thread and poisons the next JNI call there. Fix: on `Err`, `exception_describe()` (or log the class/message) and `exception_clear()` before returning.

### 4.5 `GetPrimitiveArrayCritical` rules

The JNI spec, verbatim in substance `[WEB W1]`:

> After `GetPrimitiveArrayCritical`, native code should not run for an extended period before calling `ReleasePrimitiveArrayCritical`. The code inside the pair runs in a "critical region". Inside a critical region, native code must not call other JNI functions, or any system call that may cause the current thread to block and wait for another Java thread.

Additional rules:

- Nested pairs are allowed; release in reverse order (LIFO) `[WEB W1]`.
- The returned pointer may be `NULL` on OOM (`OutOfMemoryError` pending) - always check `[WEB W1]`.
- The VM may disable GC while the lease is held, stalling every other thread `[WEB W1, W3]`.
- Release modes: `0` copy back and free, `JNI_COMMIT` copy back but keep, `JNI_ABORT` free without copy-back `[WEB W1]`.
- `-Xcheck:jni` warns: `Warning: Calling other JNI functions in the scope of Get/ReleasePrimitiveArrayCritical or Get/ReleaseStringCritical` `[LOCAL L10]`.
- jni 0.22 specifically fixed a bug where it called `ExceptionCheck` inside a critical section `[WEB W5]` - a reminder that even a "harmless" read is forbidden there.

Our wrapper `[LOCAL L2]`:

```rust
// crates/ojbs-agent/src/native.rs:123
pub unsafe fn with_critical_array<T, R>(env: &JniEnv, array: jni::jarray, f: impl FnOnce(&mut [T]) -> R) -> Option<R> {
    if array.is_null() { return None; }
    let guard = unsafe { env.get_primitive_array_critical(array) }?;
    let pointer = guard.as_ptr() as *mut T;
    if pointer.is_null() { return None; }
    let result = {
        let slice = unsafe { slice::from_raw_parts_mut(pointer, guard.element_count()) };
        f(slice)
    };
    drop(guard); // release (copy back) before returning
    Some(result)
}
```

Two invariants that are review-enforced, not type-enforced `[LOCAL L2, L7; INFERRED]`:

1. `f` must not call JNI, allocate Java objects, take a blocking lock or do I/O. The type system only sees a closure.
2. `T` must match the array's real element type; `element_count()` counts elements of the Java array type, not bytes.

`tools/native-bench` shows the good pattern for a critical lease around real work: take the compressor out of its slot *before* entering the critical region, then only run arithmetic inside `[LOCAL L9]`.

### 4.6 Direct `ByteBuffer` vs `byte[]` for large uploads

| | `byte[]` | direct `ByteBuffer` |
|---|---|---|
| Java access | fastest (managed heap) | can be slow (off-heap) |
| Native access | may copy or pin | always direct via `GetDirectBufferAddress` `[WEB W3]` |
| Lifetime | Java owns; array can move without a lease | address valid while the buffer object is reachable |
| Best for | data owned and processed in Java | large buffers crossing the boundary repeatedly `[WEB W3]` |

- `GetDirectBufferCapacity` is in **bytes** (for a typed buffer view it is elements), and returns `-1` when the object is not a supported direct buffer or the view is unaligned on a strict-alignment CPU `[WEB W1]`.
- `NewDirectByteBuffer(env, address, capacity)` wraps native memory for Java. The buffer is **big-endian** by default, and the native memory must stay valid and writable for as long as Java can reach the buffer `[WEB W1]`.
- Never store the address past the call: the Java buffer may become unreachable, and the memory may be freed while a raw pointer still exists `[LOCAL L7]`.

Our code uses direct buffers for bulk numeric arrays (`native.rs:76-117`, `with_direct_buffer`/`direct_span`), checking null address and negative capacity, with callers verifying element counts `[LOCAL L2]`.

The one large-upload path that does **not** use a direct buffer is the texture upload in `render.rs`: `new_byte_array` + `set_byte_array_region` for every texture (`render.rs:821-848`) `[LOCAL L3]`. That copies pixels from Rust into the Java heap and then Java hands them to GL. `[INFERRED]`: for large textures a direct buffer (`NewDirectByteBuffer` over a Rust-owned pixel buffer, or a reused `ByteBuffer.allocateDirect`) removes one full copy per upload. The Java side must keep a strong reference and treat the buffer as little-endian if it interprets texels as integers.

### 4.7 Attaching native threads

The JNI rules `[WEB W2, W3]`:

- `JNIEnv*` is valid only on the thread it came from. There is no sharing.
- A thread created outside the VM must `AttachCurrentThread` (or `AttachCurrentThreadAsDaemon`) before any JNI call, and `DetachCurrentThread` before it exits.
- `AttachCurrentThreadAsDaemon` has the same semantics except the new `java.lang.Thread` is a daemon, so it does not keep the VM alive.
- Attaching constructs a `java.lang.Thread` in the main thread group; calling attach on an already-attached thread is a no-op and does not change daemon status.
- When attached, the context class loader is the bootstrap loader. `FindClass` from an attached thread therefore uses the system loader, which usually cannot see application classes `[WEB W2, W3]`.
- A thread cannot detach while Java methods are on its stack `[WEB W2]`.

Our `AttachedThread` `[LOCAL L2]`:

```rust
// crates/ojbs-agent/src/native.rs:155-185 (condensed)
let vm = env.get_java_vm().ok()?;
let attach = unsafe { (**vm).AttachCurrentThread };
if unsafe { attach(vm, &mut raw_env, std::ptr::null_mut()) } != jni::JNI_OK { return None; }
let env = unsafe { JniEnv::from_raw(raw_env as *mut jni::JNIEnv) };
// Drop: DetachCurrentThread
```

Findings:

- It uses `AttachCurrentThread`, not `AttachCurrentThreadAsDaemon`. `[INFERRED]` for a Rust worker thread that can outlive the game's shutdown, daemon attach is strictly better: a non-daemon attachment keeps the VM from exiting. `jvmti-bindings`' `embed` feature already exposes `attach_current_thread_as_daemon_guard` and `with_attached_current_thread_as_daemon` `[LOCAL L13 docs/EMBEDDING.md]`, and the raw switch is `AttachCurrentThreadAsDaemon`.
- It is currently unused (`AttachedThread` is never constructed in the crate) `[LOCAL L2]`.
- Never wrap a VM-owned thread (render thread, Netty thread, server thread) in this guard: detaching it would corrupt the VM `[LOCAL L2, L7]`.
- Cache any class lookups before spawning the thread, or carry `GlobalRef`s into it; do not call `FindClass` from a freshly attached thread `[WEB W3]`.

---

## 5. `RegisterNatives` from Rust (`native.rs`)

### 5.1 Signature rules

`jint RegisterNatives(JNIEnv *env, jclass clazz, const JNINativeMethod *methods, jint nMethods);` `[WEB W1]`

```c
typedef struct {
    char *name;       /* modified UTF-8, NUL-terminated */
    char *signature;  /* modified UTF-8 descriptor, NUL-terminated */
    void *fnPtr;
} JNINativeMethod;
```

- `fnPtr` nominally has the shape `ReturnType (*)(JNIEnv*, jobject objectOrClass, ...)` `[WEB W1]`.
- Static native methods receive the `jclass`; instance methods receive `this` as a `jobject` `[WEB W1]`.
- Names and signatures are **Java Modified UTF-8**, not Rust UTF-8 `[WEB W1; LOCAL L13]`.
- `RegisterNatives` returns 0 on success, negative on failure, and throws `NoSuchMethodError` if a method is missing or is not declared `native` `[WEB W1]`.
- The method must already exist in the class: registration binds an existing `native` declaration; it does not create one.

Our Rust entry points are `unsafe extern "system"` functions with the raw `jni::JNIEnv`, `jni::jclass` and primitive/reference parameters, e.g. `jni_transform` at `native.rs:799`, matching the JNI ABI `[LOCAL L2]`.

### 5.2 Name mangling vs registration

| | Mangled export | `RegisterNatives` |
|---|---|---|
| Symbol | `Java_pkg_Class_method` (overloads suffixed, `_` -> `_1`, `$` -> `_00024`, Unicode escapes) | none required |
| Discovery | `dlsym` on first call | explicit table at load/prepare time |
| Errors | `UnsatisfiedLinkError` at first call | `NoSuchMethodError` at registration `[WEB W1]` |
| Works for | any method whose declared name maps to a unique mangled symbol (overloads add their signature) | any declaration, including private and overloaded |
| Extra exports | every native method | none - only the registration entry point |

Android's guidance is to prefer `RegisterNatives` from `JNI_OnLoad`: mistakes are caught early, and the only exported symbol is the registration hook `[WEB W3]`. `native-bench` does exactly this with a mangled `Java_NativeBench_bind` entry that installs the table `[LOCAL L9]`; `native.rs` exposes `register_natives` for the agent to call after the target class is prepared `[LOCAL L2]`.

### 5.3 Class-loader context

- `FindClass` in `JNI_OnLoad` resolves against the loader that loaded the library; from an attached native thread it uses the system loader `[WEB W3]`.
- Register against a `jclass` obtained from the right loader. Under OptiFine/launchwrapper that is the game loader, not a child helper loader `[LOCAL L7]`.
- Our `docs/NATIVE-ACCEL.md` rule: "register against the `jclass` from the `ClassPrepare` event, never a `FindClass` from another loader" `[LOCAL L7]`.

### 5.4 Our table

`native.rs` declares nine `JNINativeMethod`s: `ojbsTransformPoints`, `ojbsMeshSection`, `ojbsHashBytes`, `timeBeginPeriod`, `timeEndPeriod`, `timerResolution`, `registerRawInput`, `rawDX`, `rawDY` `[LOCAL L2]`. The descriptors are the single source of truth and must match the Java declarations exactly (`java/ojbs-helper/src/ojbs/ingame/Boot.java` for the low-latency bridge) `[LOCAL L2]`. A mismatch fails registration with `NoSuchMethodError`; today that exception is left pending (section 4.4).

---

## 6. Calling back into Java: Netty thread vs game thread

### 6.1 Rules that hold everywhere

- `JNIEnv` is thread-local. Store it nowhere; pass it down the call that owns it `[WEB W2, W3]`. In JVMTI code that means `CallbackContext::jni()` and nothing else `[LOCAL L13]`.
- A Java callback may run for a long time, may block, and may call back into Rust. Never hold a Rust lock across a JNI call that can re-enter Rust, and never wait on a JVM thread while holding a Java monitor `[INFERRED; LOCAL L13 docs/PITFALLS.md]`.
- Prefer JVM-aware synchronization in agent callbacks: jvmti-bindings exposes `RawMonitor`/`RawMonitorGuard` for that `[LOCAL L13]`.
- Do not allocate large Java objects in a hot callback; the allocation is attributed to whatever thread you run on `[LOCAL L13 docs/PITFALLS.md]`.

### 6.2 Netty thread

Netty I/O threads are ordinary attached Java threads. Calling Java from them is legal, but they are latency-critical event loops:

- Never block the event loop: no synchronous round-trip to the game thread, no long native computation, no file I/O.
- Only touch thread-safe Java state, or enqueue a task onto the game thread.
- Keep local references and global refs tidy: the Netty thread is long-lived, so local references do not disappear until its frame unwinds - use a local frame per packet.

Our inbound/outbound packet work happens in breakpoint callbacks on whichever thread executed the hooked method; the replay recorder is the model to copy: the game thread only pushes into a bounded ring, and a dedicated writer thread does the I/O `[LOCAL L4]`. For Apollo, the background appearance worker never calls JNI; the render thread pushes its results `[LOCAL L4, L3]`.

### 6.3 Game/render thread

The `ave.h()` frame breakpoint runs on the render thread every frame. Rules `[INFERRED]` (from `[LOCAL L3, L4, L7]`):

- Bounded work only: no network, no file I/O, no blocking channel receive.
- No unbounded loops over entity or texture lists; our code caps player collection at 32 and pushes only changed signatures `[LOCAL L4]`.
- Failure disables the hook after `MAX_CONSECUTIVE_ERRORS = 5` rather than throwing into the game `[LOCAL L4]`.

### 6.4 Thread-local environment

The JVM already stores the `JNIEnv*` per thread; you never need your own TLS copy. If you must remember something per thread, store data, not the environment: the env is only valid while attached. For Rust-owned threads, attach for the duration of a closure (`with_attached_current_thread`) rather than caching the env in a thread-local that outlives it `[LOCAL L13 docs/EMBEDDING.md; WEB W3]`.

---

## 7. Panics across FFI

- `extern "system"` (like `"C"`) is a non-unwinding ABI. Unwinding into a foreign frame from a non-unwinding declaration is undefined behaviour `[WEB W12]`.
- In practice a Rust panic that reaches the FFI boundary aborts the process, which from the JVM's point of view is a fatal native crash (an `hs_err` with a `C` frame in our DLL).
- `catch_unwind` at every entry point is the only defence; it only works with the `unwind` panic strategy. With `panic = "abort"` the panic terminates the process before anything can intercept it `[WEB W12; LOCAL L13 docs/SAFETY.md]`.
- Use `AssertUnwindSafe` deliberately: after a panic the captured state may be inconsistent, so return a neutral value and log once instead of continuing with half-updated state `[LOCAL L2]`.
- No `unwrap`, `expect`, `lock().unwrap()`, slice indexing or integer arithmetic that can panic in an FFI path. Prefer `let Ok(x) = ... else { return neutral }`, `saturating_*`, `get()`.

Our implementation:

- `guarded(default, f)` in `native.rs:791` wraps the low-latency entry points `[LOCAL L2]`.
- The three kernel entry points (`jni_transform`, `jni_mesh`, `jni_hash`) wrap their bodies in `catch_unwind(AssertUnwindSafe(...))` `[LOCAL L2]`.
- `jvmti-bindings`' `export_agent!` catches panics in `Agent_OnLoad`/`OnAttach` and reports through `Agent::callback_panicked`; event callbacks are similarly contained only when panicking unwinds `[LOCAL L13]`.
- The remaining risk is any panic in `render.rs`/`lib.rs` outside those guards, e.g. `Mutex::lock().unwrap()` or `CString::new(...).expect(...)` in `init_helper` (`render.rs:1186`) `[LOCAL L3]`. Inside a JVMTI callback that aborts the game.

---

## 8. Memory and performance

### 8.1 Measured overhead

| Measurement | Value | Source |
|---|---:|---|
| Empty native call, fixed JNI cost | 24-32 ns | `[LOCAL L8]` |
| Working range quoted in `native.rs` | ~25-150 ns | `[LOCAL L2]` (conservative envelope; the bench figure is the measured one) `[INFERRED]` |
| JVMTI no-op `MethodEntry`, Rust | 71.5 ns/callback | `[LOCAL L13 docs/PERFORMANCE_REFERENCE_3_0.md]` |
| JVMTI no-op `MethodEntry`, raw C | 71.3 ns/callback | `[LOCAL L13]` |
| Rust vs C callback overhead | ~0.23 ns (0.3%) | `[LOCAL L13]` |
| Java baseline, no event | 1.44 ns/call | `[LOCAL L13]` |

The ~50x gap between the Java baseline and a no-op callback is HotSpot's event machinery, not Rust `[LOCAL L13]`. Callback dispatch itself does no Rust allocation across 22M+ single-thread callbacks `[LOCAL L13]`.

### 8.2 Crossover (when a native kernel wins)

From `tools/native-bench`, median of four harness runs `[LOCAL L8, L7]`:

| kernel | crossover | verdict |
|---|---:|---|
| transform | ~256 points | wire it |
| mesh | 1 section | wire it |
| hash | ~768 bytes | wire it (large buffers) |
| collision | ~64 boxes | parity, leave in Java |
| frustum | ~384 boxes | parity, leave in Java |
| light | 1 volume (unstable) | leave in Java |
| deflate | never at the median | leave in Java (baseline is zlib in C) |

Median speedup through JNI at game sizes: transform 3.70x, mesh 1.25x, hash 1.20x, collision 1.05x, frustum 1.00x, light 0.72x, deflate 0.82x `[LOCAL L8]`.

### 8.3 Batching and call design

- One crossing per batch, not per element: a native call per particle loses; a call per 4096-point batch wins `[LOCAL L7]`.
- Cache the class and every method/field ID once. jni 0.22's `bind_java_type!` generates exactly that cache; jvmti-bindings exposes `*_cstr` lookups to make the initial lookup allocation-free `[WEB W10; LOCAL L13]`.
- Prefer region calls (`Get/Set<Type>ArrayRegion`) over `Get<Type>ArrayElements` + release: one JNI call instead of two, no pinning, no forgotten release `[WEB W3]`.
- Return primitives and fill caller-owned buffers; avoid creating one Java object per result.
- Keep the critical window to arithmetic only `[WEB W1]`.

### 8.4 Zero-copy options

- Direct `ByteBuffer` for data that crosses repeatedly and is large `[WEB W3]`.
- `NewDirectByteBuffer` to expose Rust-owned memory to Java - keep the owner alive for as long as Java can reach it; the buffer is big-endian by default `[WEB W1]`.
- `GetPrimitiveArrayCritical` for short pins of Java-owned arrays `[WEB W1]`.

### 8.5 Measuring with `native-bench`

```powershell
cargo build -p native-bench --release --offline
cargo run -p native-bench --release --offline            # Rust table + Java-vs-native
cargo run -p native-bench --release --offline -- --rust-only
```

The harness verifies every kernel against its Java implementation before timing it, and reports whole-kernel calls/s (one call = one JNI crossing plus work) `[LOCAL L8]`. The machine is noisy (absolute numbers swing up to 3x), so the decision rule is a median across runs and only wiring kernels that stay above 1x `[LOCAL L8, L7]`.

---

## 9. Common crash causes (`hs_err` signatures) and prevention

`hs_err_pid<pid>.log` lands in the working directory, or `%TMP%`, or wherever `-XX:ErrorFile` points `[LOCAL L10]`. On Windows the header is `EXCEPTION_ACCESS_VIOLATION (0xc0000005)` and `Problematic frame:` carries a one-letter frame type: `C` native C, `j` interpreted Java, `V` VM, `v` VM-generated stub, `J` other (including compiled Java) `[LOCAL L10]`.

| `hs_err` signature | Likely cause | Prevention |
|---|---|---|
| `C [ojbs_agent.dll+0x...]` | bad/null `jclass` or `jmethodID`, stale local ref, wrong-thread `JNIEnv`, critical-section violation, unwinding across FFI | check every handle, global refs for cached classes, never store env, `catch_unwind`, obey critical rules `[LOCAL L10; INFERRED]` |
| `V [jvm.dll+...]` + `_thread_in_native` | VM assertion or crash often caused by JNI misuse: pending exception across VM internals, unbalanced critical section, wrong thread | `-Xcheck:jni`, clear exceptions, balance every `Get/Release`, inspect the last `C` frame `[LOCAL L10; INFERRED]` |
| `j ...` + `StackOverflowError` nearby | unbounded recursion (e.g. the transformer recursing into its own agent classes) | bound recursion, never transform agent classes `[LOCAL L10]` |
| `J ...` compiled Java frame | a Java-level fatal error (NPE, array index) reported by the VM | read Java frames and the exception section `[LOCAL L10]` |
| no `hs_err` at all | process killed externally, OOM killer, fail-fast exit, crash before the handler | Windows Event Viewer / WER, launcher exit code map (`-1073740791`, `-1073741819`) `[LOCAL L10, L11]` |
| `FATAL ERROR in native method: Using JNIEnv in the wrong thread` | env shared across threads | pass the env down, attach the thread `[LOCAL L10]` |
| `WARNING: JNI local refs: N, exceeds capacity: M` | local references accumulated | `PushLocalFrame`/`PopLocalFrame`, `DeleteLocalRef` `[LOCAL L10]` |
| `WARNING in native method: JNI call made without checking exceptions` | pending exception ignored | `ExceptionCheck` after every throwing call `[LOCAL L10]` |
| `Warning: Calling other JNI functions in the scope of Get/ReleasePrimitiveArrayCritical` | JNI inside a critical region | copy out, release, then call JNI `[LOCAL L10]` |
| `UnsatisfiedLinkError: ...` | mangled symbol missing or `RegisterNatives` mismatch | exact descriptors, register post-prepare in the right loader `[WEB W1, W3]` |
| `NoSuchMethodError` at registration | `JNINativeMethod` name/signature does not match a `native` declaration | table and Java declarations generated/checked together `[WEB W1]` |

Useful diagnostics: `-Xcheck:jni`, `-verbose:jni`, `-XX:+ShowMessageBoxOnError`, `-XX:OnError="<cmd>"`, `-XX:+CreateCoredumpOnCrash`, `-XX:ErrorFile=<path>` `[LOCAL L10]`.

---

## 10. Top-12 checklist, mapped to `crates/ojbs-agent`

Legend: **Held** = the code follows it today; **Gap** = a concrete improvement; **Latent** = correct today only because a feature is not enabled.

| # | Rule | Where in our code | Status |
|---|---|---|---|
| 1 | `JNIEnv` is thread-local: borrow it for the call, never store or share it | `JniEnvRef` parameters throughout `render.rs`, `render_scene.rs`, `lib.rs`; `env_of` at `native.rs:782` | **Held**; `AttachedThread` stores an env struct, acceptable only inside its own guard `[LOCAL L2, L3, L4]` |
| 2 | Cache classes as global refs, IDs once; never `NewGlobalRef` a method ID | `RenderHelper` fields (`render.rs:104-137`), `CALLBACK_LOADERS` (`render.rs:65`), `new_global_ref` at `render.rs:782,1206` | **Held**, but globals live as `usize`; add a comment naming the owner and lifetime `[LOCAL L3]` |
| 3 | Bracket per-callback work in a local reference frame | no `PushLocalFrame` in the crate; manual `delete_local_ref` 36/110/16 in `render.rs`/`lib.rs`/`render_scene.rs` | **Gap**: wrap `on_frame`, `on_chat`, payload and entity callbacks in `LocalFrame(16-64)` `[LOCAL L3, L4, L6]` |
| 4 | `ExceptionCheck` + `ExceptionClear` after every JNI call that can throw | 32/31/9 `exception_check` sites; `clear_exception` (`render.rs:630`), `clear_exc` (`lib.rs:3780`) | **Mostly held**; **Gap** at `register_natives` (`native.rs:1051`): clear the `NoSuchMethodError` on failure `[LOCAL L2]` |
| 5 | No JNI, allocation, blocking or I/O inside a `GetPrimitiveArrayCritical` lease; release always | `with_critical_array` (`native.rs:123-146`), rules in `docs/NATIVE-ACCEL.md` section 3 | **Held by review**; the closure contract is not type-enforced `[LOCAL L2, L7]` |
| 6 | Bulk data crosses as a direct `ByteBuffer` with capacity checked against the element count | `with_direct_buffer`, `direct_span` (`native.rs:76-117`), used by transform/mesh | **Held**; texture upload still copies through `byte[]` (`render.rs:821-848`) - candidate for a direct buffer `[LOCAL L2, L3]` |
| 7 | `RegisterNatives` table mirrors the Java declarations exactly; register after `ClassPrepare` against that `jclass` | `method_table` + `register_natives` (`native.rs:998-1052`); `docs/NATIVE-ACCEL.md` section 2 | **Held structurally**, table is inert until armed `[LOCAL L2, L7]` |
| 8 | Rust-owned threads attach as daemon and detach themselves; never detach VM threads | `AttachedThread` (`native.rs:149-190`) | **Gap**: uses `AttachCurrentThread`, should be `AttachCurrentThreadAsDaemon` (or `jvmti-bindings`' daemon guard); currently unused `[LOCAL L2, L13]` |
| 9 | `catch_unwind` at every FFI entry; no `unwrap`/`expect` in FFI paths | `guarded` (`native.rs:791`), kernel guards (`native.rs:819,891,914`), `export_agent!` (`lib.rs:4703`) | **Held** for native entry points; **Gap** for panics in callback helpers (`render.rs:1186`) `[LOCAL L2, L3, L4]` |
| 10 | Never block the Netty/game thread; hand work to a bounded worker | appearance/cosmetics worker with `sync_channel(1)` (`lib.rs:1125`) and drop-when-busy, waypoint worker at `lib.rs:473`, replay ring + writer (`replay_recording.rs:1036-1039`), render thread pushes results `[LOCAL L4]` | **Held**; the rule is documented in `docs/NATIVE-ACCEL.md` section 4 `[LOCAL L7]` |
| 11 | Treat `jmethodID`s as versioned: re-resolve after any retransform/redefine, or check `IsMethodObsolete` | hook map keyed by ID (`hooks.rs:118-132`); `RenderHelper` IDs | **Latent**: no `retransform_classes`/`redefine_classes` call site exists today; adding one requires clearing and re-arming hooks `[LOCAL L4, L5]` |
| 12 | Measure before wiring a native kernel: multi-run median, verify correctness, only wire a stable >1x win | `tools/native-bench`, `RESULTS.md`, `docs/NATIVE-ACCEL.md` | **Held**: transform, mesh and hash are the only three wired `[LOCAL L7, L8]` |

---

## 11. What to do next

1. Add `LocalFrame` guards to the breakpoint callbacks (rule 3) and clear the exception at `register_natives` (rule 4) - both are small, self-contained patches in `crates/ojbs-agent`.
2. Switch `AttachedThread` to `AttachCurrentThreadAsDaemon`, or delete it until a Rust-owned JNI thread actually exists (rule 8).
3. When the native kernels are armed for real, re-run `native-bench` on the Java 8 `jre-legacy` runtime, not only JDK 21 - the JIT baseline is what the crossover was measured against `[LOCAL L7]`.
4. Add `-Xcheck:jni -verbose:jni` to the live test rig launch and triage any warning as a defect before it becomes an `hs_err` `[LOCAL L10]`.
5. If retransformation is ever added, clear `HookState.breakpoints` and re-arm from scratch (rule 11).

