import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;
import java.util.zip.Deflater;
import java.util.zip.Inflater;

/**
 * Java 8 baseline vs Rust native kernels through JNI.
 *
 * Usage: java NativeBench <path-to-native_bench.dll>
 *
 * The Rust library is loaded with System.load, then bind() installs the kernel
 * table with RegisterNatives. Every kernel is verified (Java output vs native
 * output on identical data), benchmarked at game-realistic sizes, and scanned
 * upward for the smallest work size where crossing JNI wins.
 */
public final class NativeBench {
    // =====================================================================
    // Native table (bound by bind() -> RegisterNatives in Rust)
    // =====================================================================
    static native void bind();
    static native int nop();
    static native int collision(ByteBuffer boxes, int count,
                                float ex0, float ey0, float ez0,
                                float ex1, float ey1, float ez1,
                                float dx, float dy, float dz, ByteBuffer out);
    static native int frustum(ByteBuffer planes, ByteBuffer boxes, int count, int[] mask);
    static native void transform(ByteBuffer matA, ByteBuffer matB,
                                 ByteBuffer xs, ByteBuffer ys, ByteBuffer zs, ByteBuffer ws,
                                 ByteBuffer ox, ByteBuffer oy, ByteBuffer oz, ByteBuffer ow,
                                 int n);
    static native int mesh(ByteBuffer ids, int sections, ByteBuffer out);
    static native int light(ByteBuffer opacity, ByteBuffer seeds, int seedCount, int reps,
                            ByteBuffer outLight);
    static native long hash(byte[] data);
    static native int deflate(byte[] data, ByteBuffer out, int level);

    // =====================================================================
    // Deterministic RNG (must match tools/native-bench/src/rng.rs)
    // =====================================================================
    static final class Rng {
        long state;
        Rng(long seed) { state = seed; }
        long nextU64() {
            state = state * 6364136223846793005L + 1442695040888963407L;
            long x = state;
            x ^= x >>> 33;
            x *= 0xff51afd7ed558ccdL;
            x ^= x >>> 33;
            return x;
        }
        int nextU32() { return (int) (nextU64() >>> 32); }
        float nextF32() { return (nextU32() >>> 8) / (float) (1 << 24); }
        int below(int n) {
            return n == 0 ? 0 : (int) ((nextU32() & 0xffffffffL) % n);
        }
    }

    // =====================================================================
    // Measurement: calibrate to a target, warm up, median of N rounds
    // =====================================================================
    interface Body { long run(); }
    static final int ROUNDS = 9;
    static final int WARMUP = 3;

    static final class M {
        final double nsPerCall;
        final double callsPerSec;
        final long checksum;
        M(double ns, long checksum) {
            this.nsPerCall = ns;
            this.callsPerSec = 1e9 / Math.max(ns, 1e-9);
            this.checksum = checksum;
        }
    }

    static M measure(Body body, long targetNanos) {
        long checksum = 0;
        // Warm the call site, then calibrate on a batch: a single cold call
        // (first JNI entry, first page-in) would size the rounds wrong.
        for (int i = 0; i < 16; i++) checksum ^= body.run();
        long t0 = System.nanoTime();
        for (int i = 0; i < 16; i++) checksum ^= body.run();
        long batch = Math.max(1, System.nanoTime() - t0);
        long iters = Math.max(4, Math.min(10_000_000L, targetNanos * 16 / batch));
        for (int w = 0; w < WARMUP; w++) {
            for (long i = 0; i < iters; i++) checksum ^= body.run();
        }
        long[] samples = new long[ROUNDS];
        for (int r = 0; r < ROUNDS; r++) {
            long s = System.nanoTime();
            for (long i = 0; i < iters; i++) checksum ^= body.run();
            samples[r] = System.nanoTime() - s;
        }
        Arrays.sort(samples);
        double nsPerCall = (double) samples[ROUNDS / 2] / iters;
        return new M(nsPerCall, checksum);
    }

    static final long TARGET = 20_000_000L;
    static final long CROSS_TARGET = 5_000_000L;

    // =====================================================================
    // Buffer helpers
    // =====================================================================
    // Every direct buffer crosses JNI as a ByteBuffer: GetDirectBufferCapacity
    // is then unambiguously bytes, and the Rust side slices by element size.
    static ByteBuffer directFloats(float[] src) {
        ByteBuffer b = ByteBuffer.allocateDirect(src.length * 4).order(ByteOrder.nativeOrder());
        b.asFloatBuffer().put(src);
        return b;
    }
    static ByteBuffer directFloatSpace(int count) {
        return ByteBuffer.allocateDirect(count * 4).order(ByteOrder.nativeOrder());
    }
    static ByteBuffer directInts(int[] src) {
        ByteBuffer b = ByteBuffer.allocateDirect(src.length * 4).order(ByteOrder.nativeOrder());
        b.asIntBuffer().put(src);
        return b;
    }
    static ByteBuffer directIntSpace(int count) {
        return ByteBuffer.allocateDirect(count * 4).order(ByteOrder.nativeOrder());
    }
    static ByteBuffer directShorts(short[] src) {
        ByteBuffer b = ByteBuffer.allocateDirect(src.length * 2).order(ByteOrder.nativeOrder());
        b.asShortBuffer().put(src);
        return b;
    }
    static ByteBuffer directBytes(byte[] src) {
        ByteBuffer b = ByteBuffer.allocateDirect(src.length).order(ByteOrder.nativeOrder());
        b.put(src).flip();
        return b;
    }
    static ByteBuffer directBytes(int count) {
        return ByteBuffer.allocateDirect(count).order(ByteOrder.nativeOrder());
    }
    static float getFloat(ByteBuffer b, int i) {
        return b.getFloat(i * 4);
    }
    static int getInt(ByteBuffer b, int i) {
        return b.getInt(i * 4);
    }
    static byte getByte(ByteBuffer b, int i) {
        return b.get(i);
    }
    static float[] readFloats(ByteBuffer b, int count) {
        float[] out = new float[count];
        b.asFloatBuffer().get(out);
        return out;
    }
    static int[] readInts(ByteBuffer b, int count) {
        int[] out = new int[count];
        b.asIntBuffer().get(out);
        return out;
    }
    static byte[] readBytes(ByteBuffer b, int count) {
        byte[] out = new byte[count];
        ByteBuffer d = b.duplicate();
        d.position(0);
        d.get(out);
        return out;
    }
    // =====================================================================
    // Java kernel implementations (mirror the Rust ones exactly)
    // =====================================================================
    static int sweep(float[] boxes, int count, float ex0, float ey0, float ez0,
                     float ex1, float ey1, float ez1, float dx, float dy, float dz,
                     float[] out) {
        float minX = ex0, minY = ey0, minZ = ez0, maxX = ex1, maxY = ey1, maxZ = ez1;
        float clipX = dx, clipY = dy, clipZ = dz;
        float ex0e = minX + Math.min(dx, 0f), ey0e = minY + Math.min(dy, 0f), ez0e = minZ + Math.min(dz, 0f);
        float ex1e = maxX + Math.max(dx, 0f), ey1e = maxY + Math.max(dy, 0f), ez1e = maxZ + Math.max(dz, 0f);
        int overlaps = 0;
        for (int i = 0; i < count; i++) {
            int o = i * 6;
            if (ex1e > boxes[o] && ex0e < boxes[o + 3]
                    && ey1e > boxes[o + 1] && ey0e < boxes[o + 4]
                    && ez1e > boxes[o + 2] && ez0e < boxes[o + 5]) {
                overlaps++;
            }
        }
        for (int i = 0; i < count; i++) {
            int o = i * 6;
            if (maxY > boxes[o + 1] && minY < boxes[o + 4] && maxZ > boxes[o + 2] && minZ < boxes[o + 5]) {
                if (clipX > 0f && maxX <= boxes[o]) {
                    float d = boxes[o] - maxX;
                    if (d < clipX) clipX = d;
                } else if (clipX < 0f && minX >= boxes[o + 3]) {
                    float d = boxes[o + 3] - minX;
                    if (d > clipX) clipX = d;
                }
            }
        }
        for (int i = 0; i < count; i++) {
            int o = i * 6;
            if (maxX > boxes[o] && minX < boxes[o + 3] && maxZ > boxes[o + 2] && minZ < boxes[o + 5]) {
                if (clipY > 0f && maxY <= boxes[o + 1]) {
                    float d = boxes[o + 1] - maxY;
                    if (d < clipY) clipY = d;
                } else if (clipY < 0f && minY >= boxes[o + 4]) {
                    float d = boxes[o + 4] - minY;
                    if (d > clipY) clipY = d;
                }
            }
        }
        for (int i = 0; i < count; i++) {
            int o = i * 6;
            if (maxX > boxes[o] && minX < boxes[o + 3] && maxY > boxes[o + 1] && minY < boxes[o + 4]) {
                if (clipZ > 0f && maxZ <= boxes[o + 2]) {
                    float d = boxes[o + 2] - maxZ;
                    if (d < clipZ) clipZ = d;
                } else if (clipZ < 0f && minZ >= boxes[o + 5]) {
                    float d = boxes[o + 5] - minZ;
                    if (d > clipZ) clipZ = d;
                }
            }
        }
        out[0] = clipX;
        out[1] = clipY;
        out[2] = clipZ;
        return overlaps;
    }

    static int cull(float[] planes, float[] boxes, int count, int[] mask) {
        Arrays.fill(mask, 0);
        int visible = 0;
        for (int i = 0; i < count; i++) {
            int o = i * 6;
            boolean inside = true;
            for (int p = 0; p < 6; p++) {
                int q = p * 4;
                float px = planes[q] > 0f ? boxes[o + 3] : boxes[o];
                float py = planes[q + 1] > 0f ? boxes[o + 4] : boxes[o + 1];
                float pz = planes[q + 2] > 0f ? boxes[o + 5] : boxes[o + 2];
                if (planes[q] * px + planes[q + 1] * py + planes[q + 2] * pz + planes[q + 3] < 0f) {
                    inside = false;
                    break;
                }
            }
            if (inside) {
                visible++;
                mask[i >> 5] |= 1 << (i & 31);
            }
        }
        return visible;
    }

    static void mul4(float[] a, float[] b, float[] out) {
        for (int col = 0; col < 4; col++) {
            for (int row = 0; row < 4; row++) {
                float sum = 0f;
                for (int k = 0; k < 4; k++) sum += a[k * 4 + row] * b[col * 4 + k];
                out[col * 4 + row] = sum;
            }
        }
    }

    static void transformSoa(float[] m, float[] xs, float[] ys, float[] zs, float[] ws,
                             float[] ox, float[] oy, float[] oz, float[] ow, int n) {
        for (int i = 0; i < n; i++) {
            float x = xs[i], y = ys[i], z = zs[i], w = ws[i];
            ox[i] = m[0] * x + m[4] * y + m[8] * z + m[12] * w;
            oy[i] = m[1] * x + m[5] * y + m[9] * z + m[13] * w;
            oz[i] = m[2] * x + m[6] * y + m[10] * z + m[14] * w;
            ow[i] = m[3] * x + m[7] * y + m[11] * z + m[15] * w;
        }
    }

    static final int VOLUME = 16 * 16 * 16;
    static final int QUEUE_LEN = VOLUME * 16;

    static final int[][][] CORNERS = {
        {{0, 0, 0}, {1, 0, 0}, {1, 0, 1}, {0, 0, 1}}, // DOWN
        {{0, 1, 0}, {0, 1, 1}, {1, 1, 1}, {1, 1, 0}}, // UP
        {{0, 0, 0}, {0, 1, 0}, {1, 1, 0}, {1, 0, 0}}, // NORTH
        {{0, 0, 1}, {1, 0, 1}, {1, 1, 1}, {0, 1, 1}}, // SOUTH
        {{0, 0, 0}, {0, 0, 1}, {0, 1, 1}, {0, 1, 0}}, // WEST
        {{1, 0, 0}, {1, 1, 0}, {1, 1, 1}, {1, 0, 1}}, // EAST
    };

    static int meshSections(short[] ids, int sections, int[] out) {
        int quads = 0, cursor = 0;
        for (int s = 0; s < sections; s++) {
            int base = s * VOLUME;
            for (int y = 0; y < 16; y++) {
                for (int z = 0; z < 16; z++) {
                    for (int x = 0; x < 16; x++) {
                        int idx = (y << 8) | (z << 4) | x;
                        if (ids[base + idx] == 0) continue;
                        for (int face = 0; face < 6; face++) {
                            int nx = x, ny = y, nz = z;
                            switch (face) {
                                case 0: ny = y - 1; break;
                                case 1: ny = y + 1; break;
                                case 2: nz = z - 1; break;
                                case 3: nz = z + 1; break;
                                case 4: nx = x - 1; break;
                                default: nx = x + 1; break;
                            }
                            if (nx >= 0 && nx < 16 && ny >= 0 && ny < 16 && nz >= 0 && nz < 16) {
                                int nidx = (ny << 8) | (nz << 4) | nx;
                                if (ids[base + nidx] != 0) continue;
                            }
                            if (cursor + 4 > out.length) return quads;
                            for (int c = 0; c < 4; c++) {
                                out[cursor++] = (x + CORNERS[face][c][0])
                                        | ((y + CORNERS[face][c][1]) << 5)
                                        | ((z + CORNERS[face][c][2]) << 10)
                                        | (face << 15)
                                        | (c << 18);
                            }
                            quads++;
                        }
                    }
                }
            }
        }
        return quads;
    }

    static int visit(int n, int level, byte[] opacity, byte[] light, int[] queue, int tail) {
        int drop = 1 + (opacity[n] & 0xff);
        if (level <= drop) return tail;
        int next = level - drop;
        if (next > (light[n] & 0xff)) {
            light[n] = (byte) next;
            if (tail < queue.length) queue[tail++] = (n << 4) | next;
        }
        return tail;
    }

    static int propagate(byte[] opacity, int[] seeds, int seedCount, byte[] light, int[] queue) {
        int head = 0, tail = 0, updates = 0;
        for (int s = 0; s < seedCount; s++) {
            int seed = seeds[s];
            int idx = seed >>> 4;
            int level = seed & 15;
            if (idx >= VOLUME || level == 0) continue;
            if (level > (light[idx] & 0xff)) {
                light[idx] = (byte) level;
                if (tail < queue.length) queue[tail++] = seed;
            }
        }
        while (head < tail) {
            int entry = queue[head++];
            int idx = entry >>> 4;
            int level = entry & 15;
            if (level <= 1) continue;
            int x = idx & 15, z = (idx >>> 4) & 15, y = idx >>> 8;
            if (x > 0) tail = visit(idx - 1, level, opacity, light, queue, tail);
            if (x < 15) tail = visit(idx + 1, level, opacity, light, queue, tail);
            if (z > 0) tail = visit(idx - 16, level, opacity, light, queue, tail);
            if (z < 15) tail = visit(idx + 16, level, opacity, light, queue, tail);
            if (y > 0) tail = visit(idx - 256, level, opacity, light, queue, tail);
            if (y < 15) tail = visit(idx + 256, level, opacity, light, queue, tail);
            updates++;
        }
        return updates;
    }

    static long fnv1a64(byte[] data) {
        long hash = 0xcbf29ce484222325L;
        for (byte b : data) {
            hash ^= (b & 0xff);
            hash *= 0x100000001b3L;
        }
        return hash;
    }

    static int deflate(Deflater d, byte[] data, byte[] out) {
        d.reset();
        d.setInput(data);
        d.finish();
        int total = 0;
        while (!d.finished()) {
            int n = d.deflate(out, total, out.length - total);
            if (n == 0) break;
            total += n;
        }
        return total;
    }

    // =====================================================================
    // Data generation (same streams as the Rust side)
    // =====================================================================
    static float[] genBoxes(Rng rng, int count) {
        float[] boxes = new float[count * 6];
        for (int i = 0; i < count; i++) {
            float x = rng.nextF32() * 32f - 16f;
            float y = rng.nextF32() * 4f;
            float z = rng.nextF32() * 32f - 16f;
            boxes[i * 6] = x;
            boxes[i * 6 + 1] = y;
            boxes[i * 6 + 2] = z;
            boxes[i * 6 + 3] = x + 0.5f + rng.nextF32();
            boxes[i * 6 + 4] = y + 0.5f + rng.nextF32();
            boxes[i * 6 + 5] = z + 0.5f + rng.nextF32();
        }
        return boxes;
    }

    static float[] genPlanes(Rng rng) {
        float[] planes = new float[24];
        for (int p = 0; p < 6; p++) {
            int q = p * 4;
            float x = rng.nextF32() - 0.5f, y = rng.nextF32() - 0.5f, z = rng.nextF32() - 0.5f;
            float len = Math.max(1e-3f, (float) Math.sqrt(x * x + y * y + z * z));
            planes[q] = x / len;
            planes[q + 1] = y / len;
            planes[q + 2] = z / len;
            planes[q + 3] = 1f + rng.nextF32() * 64f;
        }
        return planes;
    }

    static float[] genSections(Rng rng, int count) {
        float[] boxes = new float[count * 6];
        for (int i = 0; i < count; i++) {
            float x = rng.nextF32() * 256f - 128f;
            float y = rng.nextF32() * 64f;
            float z = rng.nextF32() * 256f - 128f;
            boxes[i * 6] = x;
            boxes[i * 6 + 1] = y;
            boxes[i * 6 + 2] = z;
            boxes[i * 6 + 3] = x + 16f;
            boxes[i * 6 + 4] = y + 16f;
            boxes[i * 6 + 5] = z + 16f;
        }
        return boxes;
    }

    static void fillSection(short[] ids, int offset, int seed, int fillPercent) {
        int state = seed | 1;
        for (int i = 0; i < VOLUME; i++) {
            state = state * 1664525 + 1013904223;
            boolean solid = ((state >>> 16) & 0xffff) % 100 < fillPercent;
            ids[offset + i] = solid ? (short) (1 + (i & 0xff)) : 0;
        }
    }

    static byte[] chunkPayload(int len) {
        byte[] out = new byte[len];
        Rng rng = new Rng(0x5eed_1234L);
        int at = 0;
        while (at < len) {
            int run = 1 + rng.below(24);
            byte value = (byte) (rng.nextU32() & 0x0f);
            int end = Math.min(len, at + run);
            while (at < end) out[at++] = value;
            if (rng.below(8) == 0 && at < len) out[at++] = (byte) (rng.nextU32() & 0xff);
        }
        return out;
    }

    // =====================================================================
    // Reporting
    // =====================================================================
    static final StringBuilder CROSSOVER = new StringBuilder();

    static void row(String kernel, int size, M java, M rust) {
        double speedup = rust.nsPerCall > 0 ? java.nsPerCall / rust.nsPerCall : 0;
        System.out.printf("| %s | %d | %.1f | %.1f | %.2fx |%n",
                kernel, size, java.nsPerCall, rust.nsPerCall, speedup);
    }

    static boolean crossover(String kernel, int size, M java, M rust) {
        boolean wins = rust.nsPerCall < java.nsPerCall;
        if (wins) CROSSOVER.append(String.format("| %s | %d |%n", kernel, size));
        return wins;
    }

    static boolean closeEnough(float[] a, float[] b) {
        if (a.length != b.length) return false;
        for (int i = 0; i < a.length; i++) {
            float d = Math.abs(a[i] - b[i]);
            if (d > 1e-5f * Math.max(1f, Math.max(Math.abs(a[i]), Math.abs(b[i])))) return false;
        }
        return true;
    }

    static boolean closeEnough3(float[] a, float[] b, int n) {
        for (int i = 0; i < n; i++) {
            float d = Math.abs(a[i] - b[i]);
            if (d > 1e-5f * Math.max(1f, Math.max(Math.abs(a[i]), Math.abs(b[i])))) return false;
        }
        return true;
    }

    static String hex(byte[] bytes) {
        StringBuilder sb = new StringBuilder(bytes.length * 2);
        for (byte b : bytes) sb.append(String.format("%02x", b & 0xff));
        return sb.toString();
    }

    static void check(String name, boolean ok) {
        System.out.printf("verify %-12s %s%n", name, ok ? "OK" : "MISMATCH");
        if (!ok) FAILED = true;
    }

    static boolean FAILED = false;

    // =====================================================================
    // Main
    // =====================================================================
    public static void main(String[] args) throws Exception {
        java.util.Locale.setDefault(java.util.Locale.ROOT);
        if (args.length < 1) {
            System.err.println("usage: java NativeBench <native_bench.dll>");
            System.exit(2);
        }
        System.load(args[0]);
        bind();

        M nopM = measure(() -> nop(), 5_000_000L);
        System.out.printf("JNI fixed cost (nop call): %.1f ns%n%n", nopM.nsPerCall);

        System.out.println("## Correctness");
        verifyAll();
        System.out.println();

        System.out.println("## Java 8 vs Rust native (game-realistic sizes)");
        System.out.println("| kernel | size | Java ns/call | Rust ns/call | speedup |");
        System.out.println("|---|---:|---:|---:|---:|");
        benchCollision(4096);
        benchFrustum(4096);
        benchTransform(4096);
        benchMesh(8);
        benchLight(8);
        benchHash(65536);
        benchDeflate(65536);
        System.out.println();

        System.out.println("## Crossover (smallest size where native wins)");
        System.out.println("| kernel | min elements per JNI call |");
        System.out.println("|---|---:|");
        scanCollision();
        scanFrustum();
        scanTransform();
        scanMesh();
        scanLight();
        scanHash();
        scanDeflate();
        System.out.print(CROSSOVER);
        System.out.println();
        System.out.println(FAILED ? "RESULT: FAILED verification" : "RESULT: all kernels verified");
        if (FAILED) System.exit(1);
    }

    // =====================================================================
    // Verification
    // =====================================================================
    static void verifyAll() {
        Rng rng = new Rng(0xC0111DEL);
        int count = 1024;
        float[] boxes = genBoxes(rng, count);
        float entity[] = {-0.3f, 0f, -0.3f, 0.3f, 1.8f, 0.3f};
        float motion[] = {0.4f, -0.08f, 0.25f};
        float[] javaOut = new float[3];
        int javaHits = sweep(boxes, count, entity[0], entity[1], entity[2], entity[3], entity[4], entity[5],
                motion[0], motion[1], motion[2], javaOut);
        ByteBuffer nativeOut = directFloatSpace(3);
        int nativeHits = collision(directFloats(boxes), count, entity[0], entity[1], entity[2],
                entity[3], entity[4], entity[5], motion[0], motion[1], motion[2], nativeOut);
        check("collision", javaHits == nativeHits && closeEnough(javaOut, readFloats(nativeOut, 3)));
        if (javaHits != nativeHits) System.out.println("  collision hits java=" + javaHits + " native=" + nativeHits);
        System.out.println("  collision out java=" + Arrays.toString(javaOut) + " native=" + Arrays.toString(readFloats(nativeOut, 3))
                + " raw=" + hex(readBytes(nativeOut, 12)) + " order=" + nativeOut.order());

        float[] planes = genPlanes(rng);
        float[] sections = genSections(rng, 2048);
        int[] javaMask = new int[2048 / 32 + 1];
        int javaVisible = cull(planes, sections, 2048, javaMask);
        int[] nativeMask = new int[2048 / 32 + 1];
        int nativeVisible = frustum(directFloats(planes), directFloats(sections), 2048, nativeMask);
        check("frustum", javaVisible == nativeVisible && Arrays.equals(javaMask, nativeMask));

        float[] a = new float[16], b = new float[16];
        for (int i = 0; i < 16; i++) { a[i] = rng.nextF32() * 2f - 1f; b[i] = rng.nextF32() * 2f - 1f; }
        int n = 512;
        float[] xs = new float[n], ys = new float[n], zs = new float[n], ws = new float[n];
        for (int i = 0; i < n; i++) {
            xs[i] = rng.nextF32() * 64f; ys[i] = rng.nextF32() * 32f;
            zs[i] = rng.nextF32() * 64f; ws[i] = 1f;
        }
        float[] m = new float[16];
        mul4(a, b, m);
        float[] jx = new float[n], jy = new float[n], jz = new float[n], jw = new float[n];
        transformSoa(m, xs, ys, zs, ws, jx, jy, jz, jw, n);
        ByteBuffer nx = directFloatSpace(n), ny = directFloatSpace(n), nz = directFloatSpace(n), nw = directFloatSpace(n);
        transform(directFloats(a), directFloats(b), directFloats(xs), directFloats(ys),
                directFloats(zs), directFloats(ws), nx, ny, nz, nw, n);
        check("transform", closeEnough3(jx, readFloats(nx, n), n)
                && closeEnough3(jy, readFloats(ny, n), n)
                && closeEnough3(jz, readFloats(nz, n), n)
                && closeEnough3(jw, readFloats(nw, n), n));
        System.out.println("  transform jx[0..3]=" + jx[0] + "," + jx[1] + "," + jx[2]
                + " nx[0..3]=" + getFloat(nx, 0) + "," + getFloat(nx, 1) + "," + getFloat(nx, 2));

        int meshSections = 4;
        short[] ids = new short[meshSections * VOLUME];
        for (int s = 0; s < meshSections; s++) fillSection(ids, s * VOLUME, 0x1234 + s, 35);
        int[] javaQuadsOut = new int[meshSections * 4096 * 4];
        int javaQuads = meshSections(ids, meshSections, javaQuadsOut);
        ByteBuffer nativeQuadsOut = directIntSpace(meshSections * 4096 * 4);
        int nativeQuads = mesh( directShorts(ids), meshSections, nativeQuadsOut);
        int[] nativeQuadsArr = readInts(nativeQuadsOut, javaQuads * 4);
        check("mesh", javaQuads == nativeQuads
                && Arrays.equals(Arrays.copyOf(javaQuadsOut, javaQuads * 4), nativeQuadsArr));
        System.out.println("  mesh quads java=" + javaQuads + " native=" + nativeQuads
                + " first java=" + javaQuadsOut[0] + " native=" + nativeQuadsArr[0]
                + " raw=" + hex(readBytes(nativeQuadsOut, 16)) + " order=" + nativeQuadsOut.order());

        byte[] opacity = new byte[VOLUME];
        for (int i = 0; i < VOLUME; i++) {
            int r = rng.below(100);
            opacity[i] = (byte) (r < 8 ? 15 : r < 12 ? rng.below(15) : 0);
        }
        int[] seeds = new int[32];
        for (int i = 0; i < seeds.length; i++) seeds[i] = (rng.below(VOLUME) << 4) | 15;
        byte[] javaLight = new byte[VOLUME];
        int[] queue = new int[QUEUE_LEN];
        int javaUpdates = propagate(opacity, seeds, seeds.length, javaLight, queue);
        ByteBuffer nativeLight = directBytes(VOLUME);
        int nativeUpdates = light(directBytes(opacity), directInts(seeds), seeds.length, 1, nativeLight);
        check("light", javaUpdates == nativeUpdates
                && Arrays.equals(javaLight, readBytes(nativeLight, VOLUME)));

        byte[] payload = chunkPayload(65536);
        long javaHash = fnv1a64(payload);
        long nativeHash = hash(payload);
        check("hash", javaHash == nativeHash);

        Deflater deflater = new Deflater(6);
        byte[] javaPacked = new byte[payload.length + 1024];
        int javaPackedLen = deflate(deflater, payload, javaPacked);
        ByteBuffer nativePacked = directBytes(payload.length + 1024);
        int nativePackedLen = deflate(payload, nativePacked, 6);
        check("deflate", inflateEquals(nativePacked, nativePackedLen, payload)
                && inflateEquals(ByteBuffer.wrap(javaPacked), javaPackedLen, payload)
                && javaPackedLen > 0 && nativePackedLen > 0);
        System.out.println("  deflate len java=" + javaPackedLen + " native=" + nativePackedLen
                + " native roundtrip=" + inflateEquals(nativePacked, nativePackedLen, payload)
                + " java roundtrip=" + inflateEquals(ByteBuffer.wrap(javaPacked), javaPackedLen, payload));
    }

    static boolean inflateEquals(ByteBuffer packed, int packedLen, byte[] expected) {
        try {
            Inflater inf = new Inflater();
            byte[] in = readBytes(packed, packedLen);
            inf.setInput(in);
            byte[] out = new byte[expected.length + 16];
            int total = 0;
            while (!inf.finished()) {
                int n = inf.inflate(out, total, out.length - total);
                if (n == 0 && inf.needsInput()) break;
                total += n;
            }
            inf.end();
            return total == expected.length && Arrays.equals(Arrays.copyOf(out, total), expected);
        } catch (Exception e) {
            return false;
        }
    }

    // =====================================================================
    // Benchmark at realistic sizes
    // =====================================================================
    static void benchCollision(int count) {
        Rng rng = new Rng(0xC0111DEL);
        float[] boxes = genBoxes(rng, count);
        float[] entity = {-0.3f, 0f, -0.3f, 0.3f, 1.8f, 0.3f};
        float[] motion = {0.4f, -0.08f, 0.25f};
        float[] out = new float[3];
        ByteBuffer boxesBuf = directFloats(boxes);
        ByteBuffer outBuf = directFloatSpace(3);
        M java = measure(() -> {
            int h = sweep(boxes, count, entity[0], entity[1], entity[2], entity[3], entity[4], entity[5],
                    motion[0], motion[1], motion[2], out);
            return h ^ (Float.floatToRawIntBits(out[2]) & 0xffffffffL);
        }, TARGET);
        M rust = measure(() -> {
            int h = collision(boxesBuf, count, entity[0], entity[1], entity[2], entity[3], entity[4],
                    entity[5], motion[0], motion[1], motion[2], outBuf);
            return h ^ (Float.floatToRawIntBits(getFloat(outBuf, 2)) & 0xffffffffL);
        }, TARGET);
        row("collision", count, java, rust);
    }

    static void benchFrustum(int count) {
        Rng rng = new Rng(0xF2057L);
        float[] planes = genPlanes(rng);
        float[] boxes = genSections(rng, count);
        int[] mask = new int[count / 32 + 1];
        ByteBuffer planesBuf = directFloats(planes);
        ByteBuffer boxesBuf = directFloats(boxes);
        M java = measure(() -> cull(planes, boxes, count, mask) ^ mask[0], TARGET);
        M rust = measure(() -> frustum(planesBuf, boxesBuf, count, mask) ^ mask[0], TARGET);
        row("frustum", count, java, rust);
    }

    static void benchTransform(int n) {
        Rng rng = new Rng(0x7A11L);
        float[] a = new float[16], b = new float[16];
        for (int i = 0; i < 16; i++) { a[i] = rng.nextF32() * 2f - 1f; b[i] = rng.nextF32() * 2f - 1f; }
        float[] xs = new float[n], ys = new float[n], zs = new float[n], ws = new float[n];
        for (int i = 0; i < n; i++) {
            xs[i] = rng.nextF32() * 64f; ys[i] = rng.nextF32() * 32f;
            zs[i] = rng.nextF32() * 64f; ws[i] = 1f;
        }
        float[] ox = new float[n], oy = new float[n], oz = new float[n], ow = new float[n];
        float[] m = new float[16];
        ByteBuffer aB = directFloats(a), bB = directFloats(b);
        ByteBuffer xsB = directFloats(xs), ysB = directFloats(ys), zsB = directFloats(zs), wsB = directFloats(ws);
        ByteBuffer oxB = directFloatSpace(n), oyB = directFloatSpace(n), ozB = directFloatSpace(n), owB = directFloatSpace(n);
        M java = measure(() -> {
            mul4(a, b, m);
            transformSoa(m, xs, ys, zs, ws, ox, oy, oz, ow, n);
            return Float.floatToRawIntBits(ox[n - 1]) ^ Float.floatToRawIntBits(ow[n - 1]);
        }, TARGET);
        M rust = measure(() -> {
            transform(aB, bB, xsB, ysB, zsB, wsB, oxB, oyB, ozB, owB, n);
            return Float.floatToRawIntBits(getFloat(oxB, n - 1)) ^ Float.floatToRawIntBits(getFloat(owB, n - 1));
        }, TARGET);
        row("transform", n, java, rust);
    }

    static void benchMesh(int sections) {
        short[] ids = new short[sections * VOLUME];
        for (int s = 0; s < sections; s++) fillSection(ids, s * VOLUME, 0x1234 + s, 35);
        int[] out = new int[sections * 4096 * 4];
        ByteBuffer idsBuf = directShorts(ids);
        ByteBuffer outBuf = directIntSpace(sections * 4096 * 4);
        M java = measure(() -> meshSections(ids, sections, out), TARGET);
        M rust = measure(() -> mesh(idsBuf, sections, outBuf), TARGET);
        row("mesh", sections, java, rust);
    }

    static void benchLight(int reps) {
        Rng rng = new Rng(0x1157L);
        byte[] opacity = new byte[VOLUME];
        for (int i = 0; i < VOLUME; i++) {
            int r = rng.below(100);
            opacity[i] = (byte) (r < 8 ? 15 : r < 12 ? rng.below(15) : 0);
        }
        int[] seeds = new int[32];
        for (int i = 0; i < seeds.length; i++) seeds[i] = (rng.below(VOLUME) << 4) | 15;
        byte[] out = new byte[VOLUME];
        int[] queue = new int[QUEUE_LEN];
        ByteBuffer opacityBuf = directBytes(opacity);
        ByteBuffer seedsBuf = directInts(seeds);
        ByteBuffer outBuf = directBytes(VOLUME);
        M java = measure(() -> {
            int updates = 0;
            for (int r = 0; r < reps; r++) {
                Arrays.fill(out, (byte) 0);
                updates += propagate(opacity, seeds, seeds.length, out, queue);
            }
            return updates ^ (out[300] & 0xff);
        }, TARGET);
        M rust = measure(() -> light(opacityBuf, seedsBuf, seeds.length, reps, outBuf) ^ (getByte(outBuf, 300) & 0xff), TARGET);
        row("light", reps, java, rust);
    }

    static void benchHash(int len) {
        byte[] data = chunkPayload(len);
        M java = measure(() -> fnv1a64(data), TARGET);
        M rust = measure(() -> hash(data), TARGET);
        row("hash", len, java, rust);
    }

    static void benchDeflate(int len) {
        byte[] data = chunkPayload(len);
        byte[] out = new byte[len + 1024];
        Deflater deflater = new Deflater(6);
        ByteBuffer outBuf = directBytes(len + 1024);
        M java = measure(() -> deflate(deflater, data, out), TARGET);
        M rust = measure(() -> deflate(data, outBuf, 6), TARGET);
        row("deflate", len, java, rust);
    }

    // =====================================================================
    // Crossover scans
    // =====================================================================
    static void scanCollision() {
        for (int size = 1; size <= 4096; size <<= 1) {
            final int count = size;
            Rng rng = new Rng(0xC0111DEL);
            float[] boxes = genBoxes(rng, count);
            float[] entity = {-0.3f, 0f, -0.3f, 0.3f, 1.8f, 0.3f};
            float[] motion = {0.4f, -0.08f, 0.25f};
            float[] out = new float[3];
            ByteBuffer boxesBuf = directFloats(boxes);
            ByteBuffer outBuf = directFloatSpace(3);
            M java = measure(() -> sweep(boxes, count, entity[0], entity[1], entity[2], entity[3],
                    entity[4], entity[5], motion[0], motion[1], motion[2], out), CROSS_TARGET);
            M rust = measure(() -> collision(boxesBuf, count, entity[0], entity[1], entity[2],
                    entity[3], entity[4], entity[5], motion[0], motion[1], motion[2], outBuf), CROSS_TARGET);
            if (crossover("collision", count, java, rust)) return;
        }
        CROSSOVER.append("| collision | never |\n");
    }

    static void scanFrustum() {
        for (int size = 1; size <= 4096; size <<= 1) {
            final int count = size;
            Rng rng = new Rng(0xF2057L);
            float[] planes = genPlanes(rng);
            float[] boxes = genSections(rng, count);
            int[] mask = new int[count / 32 + 1];
            ByteBuffer planesBuf = directFloats(planes);
            ByteBuffer boxesBuf = directFloats(boxes);
            M java = measure(() -> cull(planes, boxes, count, mask), CROSS_TARGET);
            M rust = measure(() -> frustum(planesBuf, boxesBuf, count, mask), CROSS_TARGET);
            if (crossover("frustum", count, java, rust)) return;
        }
        CROSSOVER.append("| frustum | never |\n");
    }

    static void scanTransform() {
        for (int size = 1; size <= 1024; size <<= 1) {
            final int n = size;
            Rng rng = new Rng(0x7A11L);
            float[] a = new float[16], b = new float[16];
            for (int i = 0; i < 16; i++) { a[i] = rng.nextF32(); b[i] = rng.nextF32(); }
            float[] xs = new float[n], ys = new float[n], zs = new float[n], ws = new float[n];
            for (int i = 0; i < n; i++) { xs[i] = rng.nextF32(); ys[i] = rng.nextF32(); zs[i] = rng.nextF32(); ws[i] = 1f; }
            float[] ox = new float[n], oy = new float[n], oz = new float[n], ow = new float[n];
            float[] m = new float[16];
            ByteBuffer aB = directFloats(a), bB = directFloats(b);
            ByteBuffer xsB = directFloats(xs), ysB = directFloats(ys), zsB = directFloats(zs), wsB = directFloats(ws);
            ByteBuffer oxB = directFloatSpace(n), oyB = directFloatSpace(n), ozB = directFloatSpace(n), owB = directFloatSpace(n);
            M java = measure(() -> {
                mul4(a, b, m);
                transformSoa(m, xs, ys, zs, ws, ox, oy, oz, ow, n);
                return Float.floatToRawIntBits(ox[n - 1]);
            }, CROSS_TARGET);
            M rust = measure(() -> {
                transform(aB, bB, xsB, ysB, zsB, wsB, oxB, oyB, ozB, owB, n);
                return Float.floatToRawIntBits(getFloat(oxB, n - 1));
            }, CROSS_TARGET);
            if (crossover("transform", n, java, rust)) return;
        }
        CROSSOVER.append("| transform | never |\n");
    }

    static void scanMesh() {
        for (int size = 1; size <= 8; size <<= 1) {
            final int sections = size;
            short[] ids = new short[sections * VOLUME];
            for (int s = 0; s < sections; s++) fillSection(ids, s * VOLUME, 0x1234 + s, 35);
            int[] out = new int[sections * 4096 * 4];
            ByteBuffer idsBuf = directShorts(ids);
            ByteBuffer outBuf = directIntSpace(sections * 4096 * 4);
            M java = measure(() -> meshSections(ids, sections, out), CROSS_TARGET);
            M rust = measure(() -> mesh(idsBuf, sections, outBuf), CROSS_TARGET);
            if (crossover("mesh", sections, java, rust)) return;
        }
        CROSSOVER.append("| mesh | never |\n");
    }

    static void scanLight() {
        Rng rng = new Rng(0x1157L);
        byte[] opacity = new byte[VOLUME];
        for (int i = 0; i < VOLUME; i++) {
            int r = rng.below(100);
            opacity[i] = (byte) (r < 8 ? 15 : r < 12 ? rng.below(15) : 0);
        }
        int[] seeds = new int[32];
        for (int i = 0; i < seeds.length; i++) seeds[i] = (rng.below(VOLUME) << 4) | 15;
        byte[] out = new byte[VOLUME];
        int[] queue = new int[QUEUE_LEN];
        ByteBuffer opacityBuf = directBytes(opacity);
        ByteBuffer seedsBuf = directInts(seeds);
        ByteBuffer outBuf = directBytes(VOLUME);
        for (int size = 1; size <= 16; size <<= 1) {
            final int reps = size;
            M java = measure(() -> {
                int updates = 0;
                for (int r = 0; r < reps; r++) {
                    Arrays.fill(out, (byte) 0);
                    updates += propagate(opacity, seeds, seeds.length, out, queue);
                }
                return updates;
            }, CROSS_TARGET);
            M rust = measure(() -> light(opacityBuf, seedsBuf, seeds.length, reps, outBuf), CROSS_TARGET);
            if (crossover("light", reps, java, rust)) return;
        }
        CROSSOVER.append("| light | never |\n");
    }

    static void scanHash() {
        for (int len = 8; len <= 65536; len <<= 1) {
            byte[] data = chunkPayload(len);
            M java = measure(() -> fnv1a64(data), CROSS_TARGET);
            M rust = measure(() -> hash(data), CROSS_TARGET);
            if (crossover("hash", len, java, rust)) return;
        }
        CROSSOVER.append("| hash | never |\n");
    }

    static void scanDeflate() {
        for (int len = 64; len <= 65536; len <<= 1) {
            byte[] data = chunkPayload(len);
            byte[] out = new byte[len + 1024];
            Deflater deflater = new Deflater(6);
            ByteBuffer outBuf = directBytes(len + 1024);
            M java = measure(() -> deflate(deflater, data, out), CROSS_TARGET);
            M rust = measure(() -> deflate(data, outBuf, 6), CROSS_TARGET);
            if (crossover("deflate", len, java, rust)) return;
        }
        CROSSOVER.append("| deflate | never |\n");
    }
}
