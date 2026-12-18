# NATIVE-ACCEL - Rust kernels behind JNI in the 1.8.9 + OptiFine stack

Status: architecture + measured candidates. `crates/ojbs-agent/src/native.rs`
ships the JNI skeleton for the three winning kernels, **registered but inert**
(`ENABLED` is false and nothing calls `register_natives` yet). No game hook is
wired in this pass. Results come from `tools/native-bench` (`RESULTS.md` there
is the raw record).

## 1. Where this sits

The agent already runs in-process as `ojbs_agent.dll` (JVMTI). Native
acceleration is a second door into the same DLL: ordinary JNI native methods
bound with `RegisterNatives`, called from Java hot paths. Nothing new is loaded
into the process and no new Java class is needed - the helper build embeds a
fixed class list, so the declarations must live in a class that already exists.

```
Java hot path ──invokestatic──▶ native method (RegisterNatives table)
                                     │
                                     ├─ direct ByteBuffer  → GetDirectBufferAddress
                                     ├─ primitive array    → GetPrimitiveArrayCritical
                                     └─ Rust kernel (same code as tools/native-bench)
```

## 2. Binding: RegisterNatives

- `native::register_natives(env, class)` installs the table; the class must
  already declare methods with the exact names and descriptors in `native.rs`.
- The table in `native.rs` is the single source of truth. Java declarations and
  descriptors are the contract; a mismatch makes `RegisterNatives` fail with
  `NoSuchMethodError` (logged, kernel simply unavailable, game keeps running).
- Where the declarations come from, in preference order:
  1. An existing helper class (e.g. `Boot`) - adding methods does not add
     classes, so the embedded class list stays valid. Java-side edit, owned by
     the helper worker.
  2. A transformed vanilla class, if a rule can add native declarations.
- Registration happens after the target class is prepared (post OptiFine /
  Lunar transform), never from `Agent_OnLoad` before the class exists.
- Class identity is loader-sensitive: register against the `jclass` from the
  `ClassPrepare` event, never a `FindClass` from another loader.

## 3. Crossing data

### Direct ByteBuffers (`GetDirectBufferAddress`)

Used for bulk numeric arrays that Java owns for a long time (particle batch,
section block ids, mesh output). Rules:

- Allocate once at init, reuse every call; never allocate per frame.
- Java must hold a strong reference for as long as native uses the address.
  The address is valid only for the duration of the call; it is never stored.
- Capacity is bytes (`GetDirectBufferCapacity`); the element count is
  `capacity / size_of::<T>()`. Verify it against the requested count before use.
- Two buffers passed to one call must not alias; JNI cannot detect it.

### `GetPrimitiveArrayCritical`

Used for arrays Java already owns (`byte[]` chunk data, `int[]` masks).

Rules, enforced by review:

1. Hold the lease for the arithmetic only - no JNI call, no allocation, no
   file/network I/O, no blocking lock inside it.
2. Never nest critical sections.
3. Always release: writeback (mode 0) for output arrays, `JNI_ABORT` only when
   the changes are known to be discarded.
4. The VM may hand back a copy (`is_copy`); writes are only guaranteed after
   release, so do not rely on the array's contents mid-lease from Java.
5. Prefer direct buffers for anything long-running: a held critical section can
   stop the world for GC.

`native::with_direct_buffer` and `native::with_critical_array` wrap both
patterns, and `direct_span` covers multi-buffer kernels.

## 4. Threads

- Kernel calls arrive on VM threads already attached: render thread, chunk
  rebuild workers, integrated server thread. Never detach those.
- A Rust-owned thread (e.g. a future worker) that needs JNI must attach as a
  daemon and detach when done - `native::AttachedThread` is the guard.
- Background workers in the agent (`ojbs-cosmetics`, `ojbs-state`, ...) do not
  call JNI; the render thread pushes their results. Keep it that way.

## 5. When NOT to cross JNI

Measured on this machine (median of 4 harness runs): an empty native call costs
24-32 ns. A kernel only wins if its work per call is much larger than that.
Measured crossover (minimum work per call where native beats Java):

| kernel | crossover | verdict |
|---|---:|---|
| transform | ~256 points | **wire it** |
| mesh | 1 section | **wire it** |
| hash | ~768 bytes | **wire it** (large buffers only) |
| collision | ~64 boxes | parity, leave in Java |
| frustum | ~384 boxes | parity, leave in Java |
| light | 1 volume (unstable) | leave in Java |
| deflate | never at the median | leave in Java (baseline is zlib in C) |

Below the crossover the JNI transition costs more than the loop it replaces.
In the game this matters even more: a native call per particle would lose to
plain Java; a call per 4096-point batch wins.

## 6. Results (full tables in `tools/native-bench/RESULTS.md`)

Median speedup through JNI, Java 8 baseline vs Rust:

| kernel | size | speedup (median) | range |
|---|---:|---:|---|
| transform | 4096 points | **3.70x** | 2.35x-5.50x |
| mesh | 8 sections | **1.25x** | 0.99x-1.60x |
| hash | 65536 bytes | **1.20x** | 0.98x-1.26x |
| collision | 4096 boxes | 1.05x | 1.02x-1.09x |
| frustum | 4096 boxes | 1.00x | 0.77x-1.18x |
| light | 8 volumes | 0.72x | 0.49x-4.81x |
| deflate | 65536 bytes | 0.82x | 0.62x-0.93x |

The machine is noisy (3x swings on absolute times), so the decision rule is:
only wire a kernel whose speedup stays above 1 across runs. That is transform,
mesh and hash - exactly the three in `native.rs`.

## 7. Integration plan

### 7.1 `ojbsTransformPoints` - matrix transform (winner)

- **Replaces:** per-quad vertex transforms in particle rendering
  (`EffectRenderer.renderParticles`, 1.8.9 `bec.a(Lpk;F)V`, through each
  `EntityFX.renderParticle`), and batched model-matrix point transforms in the
  entity render path (`RenderManager` / `RendererLivingEntity`). These are the
  `org.lwjgl.util.vector.Matrix4f.transform(Vector4f, Vector4f, Vector4f)` call
  sites (and `net.minecraft.util.Matrix4f` where used).
- **Transformer rule needed:** a batched `inject=` rule (head/tail) that opens a
  direct-buffer batch before the particle loop and flushes it after, or a
  `redirect=` of the per-point `Matrix4f.transform` call into a collector with
  the same descriptor. The existing `redirect=` rule retargets one invocation
  inside one class with an unchanged descriptor, so the collector method must
  live on an existing helper class with the identical signature.
  A per-point redirect alone is below the crossover - the batch is the point.
- **Expected FPS impact:** small. Particles are usually well under 1 ms per
  frame; at 2000 particles the transform step shrinks by ~3.7x, which is maybe
  0.2-0.3 ms saved on a 10 ms frame (2-3%) in particle-heavy scenes and under
  0.5% normally. Worth it because the risk is low and the batch also removes
  per-particle object churn on the Java side.

### 7.2 `ojbsMeshSection` - section face culling / quad packing (winner)

- **Replaces:** the inner 16³ block loop that decides visible faces and packs
  vertices when a `RenderChunk` rebuilds (1.8.9 `RenderChunk` /
  `WorldRenderer` / `ChunkRenderDispatcher`; OptiFine rewrites the same path).
- **Transformer rule needed:** inject a call at the head of the section rebuild
  that reads the section's block-id array (`Chunk.getBlockStorageArray`, a
  `char[]`/`byte[]` in 1.8.9 - copy once, 8 KiB), meshes natively, and either
  replaces the loop (needs a rule that can skip code) or runs side by side and
  verifies counts. Start with verify-only (inert) until the counts match on
  real worlds.
- **Expected FPS impact:** chunk rebuilds run on the chunk-build workers, so
  this improves chunk-update latency and 1% lows, not average FPS. On world
  load / teleports / heavy build battles, ~1.25x on the meshing step is a
  visible reduction in rebuild backlog. Steady state: near zero.

### 7.3 `ojbsHashBytes` - buffer hashing (winner)

- **Replaces:** cache signatures - the HUD cache revision and render-section
  dirty checks - plus optional payload fingerprints for region/NBT writes and
  packet de-dup. Not a vanilla hot loop.
- **Transformer rule needed:** none; it is called from our own helper.
- **Expected FPS impact:** zero directly. It enables skipping work (a GL
  upload, a JSON write, a network send) when the payload is unchanged. The win
  is the skipped work, not the hash.

### 7.4 Not wired

- **collision** (parity): per-move calls are often small; the crossing eats the
  gain. Revisit only if the kernel is batched across entities.
- **frustum** (parity): same.
- **light** (loses, unstable): keep `Chunk.checkLight` in Java.
- **deflate** (loses to zlib): keep `Deflater` for chunk/region compression.

## 8. Risks

- **The JIT can beat native.** Three of seven kernels show it. Never wire a
  kernel without a measured multi-run win; re-measure under the actual game
  runtime (Java 8 `jre-legacy`), not just JDK 21.
- **Critical sections block GC.** Long pins can stall the VM. Keep kernels
  short, prefer direct buffers, never block inside a lease.
- **Pointer lifetime.** A direct buffer address retained past the call is a
  use-after-free. The wrappers scope every borrow to the call; no pointer is
  stored in agent state.
- **Class identity / loader.** Under OptiFine the game runs through
  launchwrapper; register natives against the prepared `jclass`, never a
  `FindClass` from a different loader.
- **Transform ordering.** OptiFine patches classes before our hook sees them.
  Target the post-transform shape, and arm after `ClassPrepare`.
- **Marshalling can eat the win.** Mesh needs an 8 KiB copy per section; the
  1.25x is the kernel only. Measure end-to-end (copy + call + upload) before
  claiming a chunk-time win.
- **Crash surface.** A segfault in native code kills the game. Every entry point
  null-checks handles, checks capacities, and is wrapped in `catch_unwind`.
- **No unload story.** The DLL stays loaded for the JVM's life; never detach the
  game thread, never free buffers the VM still owns.
