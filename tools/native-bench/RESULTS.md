# native-bench results

Measured on this machine, 2026-12-18. Standalone crate `tools/native-bench`
(bench kernels + JNI cdylib) and `tools/native-bench/java/NativeBench.java`
(Java 8 baseline). Every kernel is verified before it is timed: the Java
implementation and the Rust implementation run on identical data and their
outputs are compared.

## Environment

| item | value |
|---|---|
| OS | Windows, x86_64 |
| Rust | rustc 1.100.1 (20ddd0171 2026-11-25), release profile (opt-level 3, thin LTO) |
| Java | OpenJDK 21.0.12.1 (Temurin), harness compiled with `--release 8` |
| JNI fixed cost | 24-32 ns per empty native call (measured with `nop()`) |

The machine's timings are noisy (other processes, power management): absolute
numbers swing up to 3x between runs. Every table below is a **median over 4
full harness runs**; the per-kernel range is shown so the spread is visible.
Relative speedup inside one run (same process, same data) is far more stable
than the absolute numbers.

## Commands

```powershell
# everything: Rust table, then the Java-vs-native harness (needs a JDK)
cargo build -p native-bench --release --offline
cargo run -p native-bench --release --offline

# Rust table only
cargo run -p native-bench --release --offline -- --rust-only
```

`cargo run` finds the harness DLL next to the binary and invokes `javac`/`java`
from `JAVA_HOME` (or `PATH`). A JDK is required only for the Java half.

## Correctness

All seven kernels verify in every run (`RESULT: all kernels verified`):
collision, frustum, transform, mesh, light, hash, deflate. Float outputs are
compared with a 1e-5 relative tolerance; int/byte outputs bit-exactly;
compressed buffers by decompressing and comparing to the input.

## Rust kernels, measured natively (median of 3 runs)

| kernel | size | ns/call | Melem/s |
|---|---:|---:|---:|
| collision | 64 | 441.1 | 145.1 |
| collision | 256 | 1588.5 | 161.2 |
| collision | 1024 | 6507.2 | 157.4 |
| collision | 4096 | 128370.5 | 31.9 |
| collision | 16384 | 724335.7 | 22.6 |
| frustum | 64 | 1222.6 | 52.3 |
| frustum | 256 | 5209.1 | 49.1 |
| frustum | 1024 | 19309.0 | 53.0 |
| frustum | 4096 | 111659.0 | 36.7 |
| frustum | 8192 | 249186.5 | 32.9 |
| transform | 16 | 62.0 | 258.1 |
| transform | 64 | 123.9 | 516.5 |
| transform | 256 | 538.0 | 475.8 |
| transform | 1024 | 2296.4 | 445.9 |
| transform | 4096 | 11015.5 | 371.8 |
| mesh | 1 | 70340.6 | — |
| mesh | 2 | 275271.0 | — |
| mesh | 4 | 644700.0 | — |
| mesh | 8 | 1445325.0 | — |
| mesh | 16 | 2060650.0 | — |
| light | 1 | 165287.7 | — |
| light | 2 | 318200.0 | — |
| light | 4 | 654080.0 | — |
| light | 8 | 1261283.3 | — |
| light | 16 | 1929020.0 | — |
| hash | 1024 | 2870.5 | 356.7 |
| hash | 4096 | 12679.0 | 323.1 |
| hash | 16384 | 45884.6 | 357.1 |
| hash | 65536 | 195450.8 | 335.3 |
| hash | 262144 | 727027.3 | 360.6 |
| deflate | 4096 | 252733.3 | 16.2 |
| deflate | 16384 | 1167166.7 | 14.0 |
| deflate | 65536 | 5079225.0 | 12.9 |
| deflate | 262144 | 14862050.0 | 17.6 |

`mesh` and `light` sizes are sections / volumes per call, not elements, so
Melem/s is not meaningful for them.

## Java 8 vs Rust through JNI (game-realistic sizes, median of 4 runs)

| kernel | size | Java ns/call | Rust ns/call | Java ops/s | Rust ops/s | speedup (median) | speedup range |
|---|---:|---:|---:|---:|---:|---:|---|
| collision | 4096 boxes | 153218.3 | 142302.3 | 6,527 | 7,027 | **1.05x** | 1.02x-1.09x |
| frustum | 4096 boxes | 157660.8 | 142845.4 | 6,343 | 7,001 | **1.00x** | 0.77x-1.18x |
| transform | 4096 points | 35616.0 | 9841.4 | 28,077 | 101,612 | **3.70x** | 2.35x-5.50x |
| mesh | 8 sections | 1110054.3 | 802502.4 | 901 | 1,246 | **1.25x** | 0.99x-1.60x |
| light | 8 volumes | 619254.8 | 967615.7 | 1,615 | 1,033 | **0.72x** | 0.49x-4.81x |
| hash | 65536 bytes | 164553.1 | 137617.7 | 6,077 | 7,267 | **1.20x** | 0.98x-1.26x |
| deflate | 65536 bytes | 3344313.8 | 4424082.2 | 299 | 226 | **0.82x** | 0.62x-0.93x |

`ops/s` here is whole kernel calls per second (one call = one JNI crossing
plus the work for that size). The crossover table below is what matters for
choosing a call granularity.

## Crossover: smallest work size where native wins

| kernel | per-run crossover (4 runs) | median |
|---|---|---:|
| collision | 128, 64, 64, 64 | 64 boxes |
| frustum | 512, 128, 256, 1024 | 384 boxes |
| transform | 256, 256, 256, 128 | 256 points |
| mesh | 1, 1, 1, 1 | 1 section |
| light | 1, 1, 1, never | 1 volume (unstable) |
| hash | 512, 1024, 128, 8192 | 768 bytes |
| deflate | 4096, never, 4096, never | never at the median |

## Reading

- **transform is the one clear win** (3.7x median, never below 2.35x). A JNI
  call costs tens of nanoseconds; 4096 transformed points cost ~10 µs native
  vs ~36 µs of Java, so the crossing is amortised many times over.
- **mesh and hash are modest wins** (1.25x / 1.20x). Mesh already wins for a
  single 16³ section, which is the granularity the game actually uses.
- **collision and frustum are at parity.** Crossing JNI buys nothing; the JIT
  produces code as good as the scalar Rust loop. Leave them in Java.
- **light is unstable and loses at the median.** Its Java baseline was bimodal
  across runs (JIT inlining decisions), and Rust was never clearly ahead.
- **deflate loses.** The Java baseline is `java.util.zip.Deflater`, which is
  native zlib in C, not Java bytecode. `flate2`/miniz_oxide at level 6 is
  slower than zlib; do not move chunk compression native.

## Raw output (one full run)

```
# Rust kernels (native-bench, release)

| kernel | size | calls/sec | ns/call | Melem/s |
|---|---:|---:|---:|---:|
| collision | 64 |      4282600 |      233.5 |      274.1 |
| collision | 256 |      1008667 |      991.4 |      258.2 |
| collision | 1024 |       220409 |     4537.0 |      225.7 |
| collision | 4096 |        16500 |    60604.5 |       67.6 |
| collision | 16384 |         2231 |   448159.1 |       36.6 |
| frustum | 64 |      1610005 |      621.1 |      103.0 |
| frustum | 256 |       378084 |     2644.9 |       96.8 |
| frustum | 1024 |        90768 |    11017.1 |       92.9 |
| frustum | 4096 |        13727 |    72850.0 |       56.2 |
| frustum | 8192 |         5780 |   173009.7 |       47.3 |
| transform | 16 |     25213258 |       39.7 |      403.4 |
| transform | 64 |     10923112 |       91.5 |      699.1 |
| transform | 256 |      3650867 |      273.9 |      934.6 |
| transform | 1024 |       690727 |     1447.8 |      707.3 |
| transform | 4096 |       230642 |     4335.7 |      944.7 |
| mesh | 1 |        18239 |    54828.7 |        0.0 |
| mesh | 2 |         9999 |   100014.4 |        0.0 |
| mesh | 4 |         2998 |   333540.7 |        0.0 |
| mesh | 8 |         1243 |   804644.4 |        0.0 |
| mesh | 16 |          632 |  1581950.0 |        0.0 |
| light | 1 |         7031 |   142228.3 |        0.0 |
| light | 2 |         7058 |   141676.5 |        0.0 |
| light | 4 |         4134 |   241916.4 |        0.0 |
| light | 8 |         2093 |   477695.0 |        0.0 |
| light | 16 |          678 |  1475383.3 |        0.0 |
| hash | 1024 |       557921 |     1792.4 |      571.3 |
| hash | 4096 |       143295 |     6978.6 |      586.9 |
| hash | 16384 |        35681 |    28025.9 |      584.6 |
| hash | 65536 |         9178 |   108952.1 |      601.5 |
| hash | 262144 |         1980 |   505133.3 |      519.0 |
| deflate | 4096 |         7325 |   136520.3 |       30.0 |
| deflate | 16384 |         1187 |   842628.6 |       19.4 |
| deflate | 65536 |          342 |  2927250.0 |       22.4 |
| deflate | 262144 |           79 | 12645550.0 |       20.7 |
JNI fixed cost (nop call): 31.3 ns

## Correctness
verify collision    OK
  collision out java=[0.39280242, -0.08, 0.25] native=[0.39280242, -0.08, 0.25] raw=661dc93e0ad7a3bd0000803e order=LITTLE_ENDIAN
verify frustum      OK
verify transform    OK
  transform jx[0..3]=-7.3085036,10.965869,24.109339 nx[0..3]=-7.3085036,10.965869,24.109339
verify mesh         OK
  mesh quads java=16384 native=16384 first java=4 native=4 raw=04000000050004000504080004040c00 order=LITTLE_ENDIAN
verify light        OK
verify hash         OK
verify deflate      OK
  deflate len java=9669 native=9528 native roundtrip=true java roundtrip=true

## Java 8 vs Rust native (game-realistic sizes)
| kernel | size | Java ns/call | Rust ns/call | speedup |
|---|---:|---:|---:|---:|
| collision | 4096 | 123986.0 | 121307.2 | 1.02x |
| frustum | 4096 | 72770.5 | 94739.6 | 0.77x |
| transform | 4096 | 22810.2 | 9686.3 | 2.35x |
| mesh | 8 | 609438.5 | 485305.3 | 1.26x |
| light | 8 | 275372.7 | 346132.7 | 0.80x |
| hash | 65536 | 91571.6 | 93627.1 | 0.98x |
| deflate | 65536 | 2261933.3 | 3631414.3 | 0.62x |

## Crossover (smallest size where native wins)
| kernel | min elements per JNI call |
|---|---:|
| collision | 64 |
| frustum | 1024 |
| transform | 128 |
| mesh | 1 |
| light | never |
| hash | 8192 |
| deflate | never |

RESULT: all kernels verified
```
