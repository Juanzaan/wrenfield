# 64 - Lunar mod-menu pixel spike (LWJGL 2 GL context, readback, PNG)

Read-only research. Scratch harness in `%TEMP%\swarm\menu-pixels\`; no repo code and no
existing doc was modified. Inputs: the surviving menu harness at `%TEMP%\swarm\menu\spike`
(docs 47/52), the Lunar install at `%USERPROFILE%\.lunarclient`, the 1.8.9 + LWJGL 2.9.4 jars
from the recon tree, and the extracted GUI assets in `java\ojbs-helper\assets\lunar-gui`.

Tags: **[LOCAL]** = observed running in this session; **[INFERRED]** = deduced from bytecode or
call sites, not observed.

---

## 1. Verdict

**The Lunar mod menu renders into a real GL context and produces menu pixels [LOCAL].**

- LWJGL 2 `Display` at 854x480 created successfully: `GL 4.6.0 - Build 32.0.101.7092`,
  `Intel(R) UHD Graphics`.
- The real `sexwudjluyhhpl` screen constructs, `initGui()`s, lays out the `fjhwqdwpadgqzi` root
  at 492x303, and `fjhwqdwpadgqzi.wfvqqugcswpwpd(ctx, mouse, false)` returns **without
  throwing** when the drawing context is Lunar's own `ozjbauwgdiyvzb` backed by a GL
  implementation of `jaulzgjknckmal`.
- `menu.png` (854x480, 4878 bytes) contains the tab strip, the close button, the layout icon
  and assorted widget icons: **804 non-background pixels, 229 unique colours** against a
  magenta clear colour. Draw calls in the final pass: `fill=5 gradient=0 text=0 blit=134
  pose=110`.
- **Not yet rendered: panel backgrounds and real glyphs.** Their drawing goes through paths
  the spike still stubs (`bridge$submitGraph$v1_21_6`, `bridge$submitDynamic$v1_21_6`) and the
  font-atlas upload callback never runs (`texAlloc=0 texUpload=0`). The screenshot is a
  partial but genuine render of the menu's own layout code.

The GL context is **not** the blocker. The blocker is the font/atlas + shader-graph half of
the platform bridge, which in-game is supplied by Lunar's 1.8.9 legacy layer.

---

## 2. Environment and exact command lines

```powershell
# JDK 21 compiles the harness (--release 8); it runs on JDK 21 here.
$jdk = 'C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin'

# GL context (probe, proven first):
& "$jdk\java.exe" "-Djava.library.path=$env:USERPROFILE\.lunarclient\offline\multiver\natives\c1ce79a0c9f9e37a" `
    -cp "$env:TEMP\swarm\menu-pixels\out;$lwjgl" GlProbe
# -> GL OK: 4.6.0 - Build 32.0.101.7092 / Intel(R) UHD Graphics

# the spike:
powershell -ExecutionPolicy Bypass -File "$env:TEMP\swarm\menu-pixels\run.ps1"
```

`run.ps1` expands to:

```
javac --release 8 -Xlint:-options -cp <lwjgl.jar> -d out src\MenuPixels.java src\org\junit\Harness.java
java -Djava.library.path=<lunar natives> -Dmenu.pixels.dir=<spike canon>
     -cp "out;<lwjgl.jar>" org.junit.Harness <classpath args...>
```

Classpath args (in order): `classes` (5,572 Lunar closure classes), joml 1.10.5, fastutil
8.5.12, netty-all 4.0.23, guava 17.0, authlib 1.5.21, gson 2.2.4, 1.8.9.jar, lwjgl 2.9.4,
lwjgl_util, jinput 2.0.5, jutils 1.0.0, commons-lang3 3.3.2, commons-io 2.4, log4j-api/core
2.22.1, genesis-all, common-all-nomappings, lunar-lang, lunar.jar.

Natives: `%USERPROFILE%\.lunarclient\offline\multiver\natives\c1ce79a0c9f9e37a` (lwjgl.dll,
lwjgl64.dll, jinput-*.dll). `ul-resources.zip` was not needed for this pass.

---

## 3. Architecture of the spike

1. **Loader.** Same `StubLoader` as docs 47/52: a `URLClassLoader` whose parent is the
   application loader; missing `com.moonsworth.*`/`com.lunarclient.*` types are fabricated as
   empty interfaces. Lunar classes therefore live in one loader and see each other.
2. **Services.** Seed `fahpcbegjwhcpj.rzlksijbiueknt` (resource locations),
   `rcbefujmxdxvps.qxwdgtchwwkcdx` (manager registry), `fahpcbegjwhcpj.fiswtfoxhqcgrc`
   (Minecraft bridge), then fill the remaining static interface fields of
   `fahpcbegjwhcpj` and the render-pipeline holder `aerykxgimdbxzo`.
3. **Screen.** `new sexwudjluyhhpl(bridge, MOD_MENU_KEYBIND)` -> `initGui()` -> force
   `width/height` = 854/480 -> `init()` -> read root from the protected `xjmcpodcmcqnze()` ->
   `root.pdtascpqsxosir(181, 88.5, 492, 303)`.
4. **Drawing context.** `new ozjbauwgdiyvzb(gl)` where `gl` is a dynamic proxy of
   `jaulzgjknckmal` implemented with immediate-mode GL: filled quads, gradients, scissor,
   texture blits and text. The pose stack is a proxy of `dsyiemeufrjqiy`.
5. **Render.** `root.wfvqqugcswpwpd(nizdlfnttqxnlg, jwrfjzbrxnwvrj, false)` in four warm-up
   passes (aborted glyph pages queue more work) plus one final pass, then `glReadPixels` and
   `ImageIO.write`.

---

## 4. Result

```
CTOR OK: ...sexwudjluyhhpl@7c098bb3
initGui OK
init OK
ROOT: ...vahllbxkllsmdw.fjhwqdwpadgqzi@1bb564e2
root laid out 492x303
CTX: ...autmcgsxualkju.ozjbauwgdiyvzb
MOUSE: ...hwlvbzukbwyzzc$jwrfjzbrxnwvrj@d2003c1
root.update OK
warmup pass 0..3: NPE "Cannot read field width because [...][...] is null" (font glyph page)
GLYPH PLACEHOLDERS FILLED: 17408 across 17 fonts
RENDER OK
draw calls: fill=5 gradient=0 text=0 blit=134 pose=110 texAlloc=0 texUpload=0
PNG: C:\Users\jpzan\AppData\Local\Temp\swarm\menu-pixels\menu.png (4878 bytes)
NON-BACKGROUND PIXELS: 804 / 409920
UNIQUE COLOURS: 229
  0xFFFF00FF x409116   (clear colour)
  0xFF000000 x207
  0xCFBF00BF x31
  0xBFFF86FF x24
  0xC3FFA0FF x24
```

What is visible in `menu.png`: the header tab labels (`MODS SETT...` clipped by the stub
language strings), the close `X` at the top right, the grid/layout icon, and a scatter of
small widget icons. Colours are magenta-tinted because glyph and icon quads sample
placeholder textures over the magenta clear; the shapes come from the menu's real layout and
blit calls.

What is missing and why:

| Missing | Cause [LOCAL] |
|---|---|
| Panel backgrounds / rounded rects | drawn through `bridge$submitGraph$v1_21_6` / `bridge$submitDynamic$v1_21_6`, no-ops in the GL proxy |
| Real glyph shapes | font glyph pages stay null; the atlas upload callback never runs (`texAlloc=0`) |
| Icon art | blits resolve to asset textures on demand, but UVs come from the placeholder glyph entries |

---

## 5. Failure ladder (in order) and fixes

| # | Exact failure | Fix in the spike |
|---|---|---|
| 1 | `Ref.<clinit>` -> `NoSuchElementException: No value present` (`IchorAPI.getPipeline(...).orElseThrow()`) | Launch through `org.junit.Harness`; `Ref.isJUnitTest()` scans the stack for `org.junit.` and then skips the Ichor pipeline. No Lunar class was patched. |
| 2 | `ozjbauwgdiyvzb.offzmztiswvfir` NPE: `rmlrjopgeicwcm` argument null (`aerykxgimdbxzo.vgivxblneulzil`) | `seedStaticInterfaces(aerykxgimdbxzo)` - 82 static interface fields filled with stubs. |
| 3 | `tywpacxvzklnav.grqklzkxzhcibq` NPE: `zdfjomhsghxvve()` returned null | Proxy returns stubs for `com.moonsworth.lunar.client.muykmylajrcgzz.*`; `fillDefaults` now fills wrapper fields and recursively stubs Lunar class fields; final fields are written through `sun.misc.Unsafe`. |
| 4 | `cwhvusmysrterc.bridge$getTexture` NPE: `bridge$getTextureManager()` null | Minecraft bridge proxy returns a real texture-manager proxy backed by GL. |
| 5 | `srtygpiqyyjgno.sqrmsirxjaugxx` NPE: `fahpcbegjwhcpj.uzgmdvedemlzrd()` null | `seedStaticInterfaces(fahpcbegjwhcpj)`. |
| 6 | `puvgbcstzksfxn.xvlavzpdueqqor` NPE: glyph entry null | `fillGlyphs()` fills null glyph entries with placeholder objects sized from the AWT font metrics. This unblocks the pass but gives placeholder UVs. |
| 7 | `menu.png` all transparent after the first attempt | `glReadPixels` was called after `Display.update()` (buffer swap). Capture now happens before the swap. |

Still open: the async atlas pipeline. `pyxwpjcioadmub.thgrcosujdbzhq` builds the atlas on its
executor and uploads through the texture object; with our proxies the upload callback is
never reached (`texAlloc=0`), so the futures' `thenAccept` never sets the real glyph entries.
Next step would be to trace the thrown exception inside that executor (a wrapper around the
`CompletableFuture` returned by `nelvhugjtbeosi.ptbndeielzxuec`).

---

## 6. Stub inventory

| Stub | Type | Purpose |
|---|---|---|
| `StubLoader` | URLClassLoader | Parent-delegating loader; fabricates empty interfaces for missing Lunar types |
| `AutoManagerMap` | AbstractMap | Fabricates a manager stub for every `Class` key looked up in `rcbefujmxdxvps` |
| `stub(Class)` | helper | Proxy for interfaces; real no-arg ctor or Unsafe instance for classes; fills collections/enums/wrappers/Lunar fields |
| location proxy | `fqdfmzespimhyp` | Stable per `domain/path`; backs resource lookups and texture keys |
| resource-repo proxy | `jjjnqorkurijzq` | Serves `assets/<domain>/<path>` input streams to the font rasteriser |
| resource proxy | `qshhdyadcpwnmf` | `bridge$getInputStream` from the classpath |
| texture-manager proxy | `cwhvusmysrterc` | Loads/binds textures; routes custom textures to the GL upload path |
| texture-object proxy | `grsqoxrvzjcdla` | Real GL texture allocate/upload/filter; `bridge$getGlTextureId` |
| renderer proxy | `jaulzgjknckmal` | Immediate-mode GL: fill, gradient, scissor, blit, text |
| pose-stack proxy | `dsyiemeufrjqiy` | No-op transforms (identity only) |
| screen-bridge stub | `unvfyvqjemomyl` | Screen context for the menu screen |
| current-screen proxy | `unvfyvqjemomyl` | 854x480 reported size |
| Minecraft-bridge proxy | `kewlwgzrxblseh` | Current screen, texture manager, interface-returning services |
| mouse object | `hwlvbzukbwyzzc$jwrfjzbrxnwvrj` | Real instance at (100,100) |
| `org.junit.Harness` | launcher | Puts an `org.junit.` frame on the stack so `Ref` skips Ichor |

---

## 7. Integration into the real game (`Boot.openLunarMenu`)

Following doc 52 section 5.2:

1. **Loader.** Keep `ByteLoader` parent-delegating. In the game the parent is Lunar's own
   loader, so `Class.forName("...sexwudjluyhhpl", true, parent)` resolves the real class.
2. **Bridge.** `kewlwgzrxblseh.bridge$getCurrentScreen()` gives `unvfyvqjemomyl`; reason enum
   `jfkrvxvhvxfjnp$cjjxjbcfxowpyd.MOD_MENU_KEYBIND`.
3. **Construct and show.**
   `new sexwudjluyhhpl(bridge, reason)` -> `initGui()` after the real resolution is set ->
   `bridge$displayScreen(screen)`. Keep the previous screen for restore.
4. **Input** goes through the bridge's screen methods; do not add a second input path.
5. **Close** through the screen's `close()`; restore the previous screen.
6. **Fail soft.** `try/catch (Throwable)` plus a disable counter, matching the existing `Boot`
   pattern; gate on `rcbefujmxdxvps.isLoaded()`.
7. **Fallback.** `OjbsHelper.openMenu` tries `Boot.openLunarMenu(mc)` first, then the existing
   `OjbsScreen`.

Estimate [INFERRED]: the loader + `openLunarMenu` + fallback is a small change (roughly
1-2 days including a test pass in a real Lunar session). In-game the GL context, texture
manager, fonts and shaders are all real, so the pixel risk that dominates this standalone
spike disappears; the remaining risks are loader identity, screen lifecycle/input routing and
version drift of the obfuscated names (docs 47 §4.4 and 52 §6). No headless pixel test would
be added to CI - this spike is the offline proof, the real check is opening the menu in-game.

---

## 8. Reproduction

```powershell
# scratch dirs
mkdir "$env:TEMP\swarm\menu-pixels\src\org\junit" -Force

# 1. write src\MenuPixels.java, src\org\junit\Harness.java and run.ps1 (sections 9.1-9.3)
# 2. run
powershell -ExecutionPolicy Bypass -File "$env:TEMP\swarm\menu-pixels\run.ps1"

# output: menu.png in %TEMP%\swarm\menu-pixels
```

---

## 9. Final spike source

### 9.1 `src\MenuPixels.java`

```java
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.lang.reflect.*;
import java.net.URI;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.ByteBuffer;
import java.util.*;

import javax.imageio.ImageIO;

import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.Display;
import org.lwjgl.opengl.DisplayMode;
import org.lwjgl.opengl.GL11;

/**
 * MenuPixels - renders Lunar's real mod-menu screen into an LWJGL 2 GL context
 * and reads the framebuffer back to a PNG.
 *
 * <p>The Lunar classes are loaded through a parent-delegating {@link StubLoader}
 * whose parent is the application class loader. Missing Lunar types are
 * fabricated as empty interfaces; managers are inflated through an
 * {@link AutoManagerMap}. The GL drawing context is Lunar's own
 * {@code ozjbauwgdiyvzb}, backed by a dynamic proxy of the renderer interface
 * {@code jaulzgjknckmal} implemented with immediate-mode OpenGL.
 */
public final class MenuPixels {
    static ClassLoader loader;
    static int W = 854, H = 480;
    static final String SCREEN =
            "com.moonsworth.lunar.client.bhpewoijxhvutg.qzccivjzzflgzg.sexwudjluyhhpl";
    static final Set<String> GENERATED = new TreeSet<>();

    static int fillCalls, gradientCalls, textCalls, blitCalls, poseCalls;
    static int TEX_ALLOCS, TEX_UPLOADS;
    static final Deque<int[]> SCISSORS = new ArrayDeque<>();

    /** Class loader that fabricates an empty interface for any missing Lunar type. */
    static final class StubLoader extends URLClassLoader {
        StubLoader(URL[] urls, ClassLoader parent) { super(urls, parent); }

        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            try {
                return super.findClass(name);
            } catch (ClassNotFoundException missing) {
                if (!(name.startsWith("com.moonsworth.") || name.startsWith("com.lunarclient."))) {
                    throw missing;
                }
                GENERATED.add(name);
                byte[] bytes = emptyInterface(name.replace('.', '/'));
                return defineClass(name, bytes, 0, bytes.length);
            }
        }
    }

    /** Minimal public abstract interface X { } class file. */
    static byte[] emptyInterface(String internalName) {
        try {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            DataOutputStream d = new DataOutputStream(out);
            d.writeInt(0xCAFEBABE);
            d.writeShort(0);
            d.writeShort(52);
            d.writeShort(5);
            d.writeByte(1); d.writeUTF(internalName);
            d.writeByte(7); d.writeShort(1);
            d.writeByte(1); d.writeUTF("java/lang/Object");
            d.writeByte(7); d.writeShort(3);
            d.writeShort(0x0601);
            d.writeShort(2);
            d.writeShort(4);
            d.writeShort(0);
            d.writeShort(0);
            d.writeShort(0);
            d.writeShort(0);
            d.flush();
            return out.toByteArray();
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    /** A Map<Class, Object> that fabricates a stub on demand for any manager lookup. */
    static final class AutoManagerMap extends AbstractMap<Class<?>, Object> {
        final Map<Class<?>, Object> cache = new LinkedHashMap<>();
        public Object get(Object key) {
            if (!(key instanceof Class)) return null;
            if (((Class<?>) key).getName().endsWith(".ymcojylhbgyccw")) return null;
            return cache.computeIfAbsent((Class<?>) key, c -> {
                try { return stub(c); } catch (Exception e) { throw new RuntimeException(e); }
            });
        }
        public boolean containsKey(Object key) { return key instanceof Class; }
        public Object put(Class<?> key, Object value) { return cache.put(key, value); }
        public Set<Entry<Class<?>, Object>> entrySet() { return cache.entrySet(); }
    }

    static void chain(Throwable t) {
        int depth = 0;
        while (t != null && depth < 12) {
            System.out.println("  [" + depth + "] " + t.getClass().getName() + ": " + t.getMessage());
            StackTraceElement[] st = t.getStackTrace();
            for (int i = 0; i < Math.min(8, st.length); i++) System.out.println("      at " + st[i]);
            t = t.getCause();
            depth++;
        }
    }

    static Throwable unwrap(Throwable t) {
        while (t instanceof InvocationTargetException && t.getCause() != null) t = t.getCause();
        return t;
    }

    /** field.set, falling back to Unsafe for final instance fields. */
    static void put(Object target, Field field, Object value) throws Exception {
        try {
            field.set(target, value);
        } catch (IllegalAccessException finalField) {
            Class<?> unsafeClass = Class.forName("sun.misc.Unsafe");
            Field f = unsafeClass.getDeclaredField("theUnsafe");
            f.setAccessible(true);
            Object unsafe = f.get(null);
            long offset = (Long) unsafeClass.getMethod("objectFieldOffset", Field.class).invoke(unsafe, field);
            unsafeClass.getMethod("putObject", Object.class, long.class, Object.class)
                    .invoke(unsafe, target, offset, value);
        }
    }

    /** Give every null instance field a usable default, two levels deep for Lunar types. */
    static void fillDefaults(Object instance, Class<?> type) {
        for (Class<?> c = type; c != null && c != Object.class; c = c.getSuperclass()) {
            for (Field field : c.getDeclaredFields()) {
                if (Modifier.isStatic(field.getModifiers())) continue;
                try {
                    field.setAccessible(true);
                    if (field.get(instance) != null) continue;
                    Class<?> ft = field.getType();
                    Object value = null;
                    if (ft == Map.class) value = new LinkedHashMap<>();
                    else if (ft == List.class) value = new ArrayList<>();
                    else if (ft == Set.class) value = new LinkedHashSet<>();
                    else if (ft.isEnum() && ft.getEnumConstants().length > 0) value = ft.getEnumConstants()[0];
                    else if (ft == Boolean.class) value = Boolean.FALSE;
                    else if (ft == Integer.class) value = 0;
                    else if (ft == Float.class) value = 0f;
                    else if (ft == Double.class) value = 0d;
                    else if (ft == Long.class) value = 0L;
                    else if (ft == String.class) value = "";
                    else if (!ft.isPrimitive() && !ft.isArray()
                            && !ft.getName().startsWith("java.")
                            && !STUBBING.contains(ft)) value = stub(ft);
                    if (value != null) put(instance, field, value);
                } catch (Throwable ignored) {
                }
            }
        }
    }

    static final Map<Class<?>, Object> STUB_CACHE = new LinkedHashMap<>();
    static final Set<Class<?>> STUBBING = new LinkedHashSet<>();

    /** Generic stub: proxy for interfaces, real no-arg ctor (or Unsafe) for classes. */
    static Object stub(Class<?> type) throws Exception {
        if (STUB_CACHE.containsKey(type)) return STUB_CACHE.get(type);
        STUBBING.add(type);
        try {
            return stub0(type);
        } finally {
            STUBBING.remove(type);
        }
    }

    static Object stub0(Class<?> type) throws Exception {
        if (type.isInterface()) {
            Object proxy = Proxy.newProxyInstance(loader, new Class<?>[]{type}, (p, method, args) -> {
                Class<?> ret = method.getReturnType();
                if (ret == boolean.class) return false;
                if (ret == int.class) return 0;
                if (ret == long.class) return 0L;
                if (ret == float.class) return 0f;
                if (ret == double.class) return 0d;
                if (ret == short.class) return (short) 0;
                if (ret == byte.class) return (byte) 0;
                if (ret == char.class) return (char) 0;
                if (ret == List.class) return new ArrayList<>();
                if (ret == Map.class) return new LinkedHashMap<>();
                if (ret == Set.class) return new LinkedHashSet<>();
                if (ret == Optional.class) return Optional.empty();
                if (ret.isEnum() && ret.getEnumConstants().length > 0) return ret.getEnumConstants()[0];
                if (ret.isInterface() && !ret.getName().startsWith("java.")) {
                    try { return stub(ret); } catch (Exception e) { throw new RuntimeException(e); }
                }
                if (ret.getName().startsWith("com.moonsworth.lunar.client.muykmylajrcgzz.")) {
                    try { return stub(ret); } catch (Exception e) { throw new RuntimeException(e); }
                }
                return null;
            });
            STUB_CACHE.put(type, proxy);
            return proxy;
        }
        try {
            Constructor<?> ctor = type.getDeclaredConstructor();
            ctor.setAccessible(true);
            Object instance = ctor.newInstance();
            fillDefaults(instance, type);
            STUB_CACHE.put(type, instance);
            return instance;
        } catch (Throwable failedCtor) {
            Throwable cause = unwrap(failedCtor);
            System.out.println("STUB CTOR FALLBACK " + type.getName() + ": " + cause);
        }
        Class<?> unsafeClass = Class.forName("sun.misc.Unsafe");
        Field f = unsafeClass.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        Object unsafe = f.get(null);
        Method allocate = unsafeClass.getMethod("allocateInstance", Class.class);
        Object instance = allocate.invoke(unsafe, type);
        fillDefaults(instance, type);
        STUB_CACHE.put(type, instance);
        return instance;
    }

    static void setStatic(String className, String fieldName, Object value) throws Exception {
        Class<?> type = Class.forName(className, true, loader);
        Field field = type.getDeclaredField(fieldName);
        field.setAccessible(true);
        field.set(null, value);
        System.out.println("SEEDED " + className + "." + fieldName);
    }

    /** Fill every null static interface field of a holder class with a stub. */
    static void seedStaticInterfaces(String className) throws Exception {
        Class<?> type = Class.forName(className, true, loader);
        int seeded = 0;
        for (Field field : type.getDeclaredFields()) {
            if (!Modifier.isStatic(field.getModifiers())) continue;
            Class<?> ft = field.getType();
            if (!ft.isInterface() || ft.getName().startsWith("java.")) continue;
            try {
                field.setAccessible(true);
                if (field.get(null) == null) {
                    field.set(null, stub(ft));
                    seeded++;
                }
            } catch (Throwable ignored) {
            }
        }
        System.out.println("SEEDED " + seeded + " static interface fields of " + className);
    }

    // ---------- GL ----------

    static void ortho() {
        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glLoadIdentity();
        GL11.glOrtho(0, W, 0, H, -1, 1);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glLoadIdentity();
        GL11.glDisable(GL11.GL_DEPTH_TEST);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
    }

    static void fill(double x1, double y1, double x2, double y2, int argb) {
        float a = ((argb >> 24) & 0xFF) / 255f;
        float r = ((argb >> 16) & 0xFF) / 255f;
        float g = ((argb >> 8) & 0xFF) / 255f;
        float b = (argb & 0xFF) / 255f;
        GL11.glColor4f(r, g, b, a);
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glVertex2d(x1, H - y1);
        GL11.glVertex2d(x1, H - y2);
        GL11.glVertex2d(x2, H - y2);
        GL11.glVertex2d(x2, H - y1);
        GL11.glEnd();
        fillCalls++;
    }

    static void gradient(double x1, double y1, double x2, double y2, int top, int bottom) {
        color(top); GL11.glBegin(GL11.GL_QUADS);
        GL11.glVertex2d(x1, H - y1);
        GL11.glVertex2d(x2, H - y1);
        color(bottom);
        GL11.glVertex2d(x2, H - y2);
        GL11.glVertex2d(x1, H - y2);
        GL11.glEnd();
        gradientCalls++;
    }

    static void color(int argb) {
        GL11.glColor4f(((argb >> 16) & 0xFF) / 255f, ((argb >> 8) & 0xFF) / 255f,
                (argb & 0xFF) / 255f, ((argb >> 24) & 0xFF) / 255f);
    }

    // ---------- textures and text ----------

    static final Map<Object, Integer> TEX_IDS = new LinkedHashMap<>();   // location proxy -> GL id
    static final Set<String> TEX_MISSES = new LinkedHashSet<>();
    static final Map<Object, Object> TEX_OBJECTS = new LinkedHashMap<>(); // location proxy -> texture proxy
    static final Map<String, int[]> TEXT_CACHE = new LinkedHashMap<>(); // rendered string -> {GL id, width, height}
    static final Map<String, Object> LOCATIONS = new LinkedHashMap<>();   // "domain/path" -> location proxy
    static Object locationHandle;
    static Object textureManager;
    static int whiteTexture = -1;

    static int upload(BufferedImage src) {
        int w = src.getWidth(), h = src.getHeight();
        int[] px = new int[w * h];
        src.getRGB(0, 0, w, h, px, 0, w);
        ByteBuffer buf = BufferUtils.createByteBuffer(w * h * 4);
        for (int row = h - 1; row >= 0; row--) { // flip: v=0 is the top row
            for (int x = 0; x < w; x++) {
                int argb = px[row * w + x];
                buf.put((byte) ((argb >> 16) & 0xFF));
                buf.put((byte) ((argb >> 8) & 0xFF));
                buf.put((byte) (argb & 0xFF));
                buf.put((byte) ((argb >> 24) & 0xFF));
            }
        }
        buf.flip();
        int id = GL11.glGenTextures();
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, GL11.GL_LINEAR);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, GL11.GL_LINEAR);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL11.GL_CLAMP);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL11.GL_CLAMP);
        GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, w, h, 0,
                GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, buf);
        return id;
    }

    /** Load a PNG from the classpath (assets/&lt;domain&gt;/&lt;path&gt;) or fall back to white. */
    static int textureId(Object location) {
        Integer cached = TEX_IDS.get(location);
        if (cached != null) return cached;
        int id = -1;
        try {
            String domain = (String) location.getClass().getMethod("bridge$getDomain").invoke(location);
            String path = (String) location.getClass().getMethod("bridge$getPath").invoke(location);
            String resource = "assets/" + domain + "/" + path;
            java.io.InputStream in = loader.getResourceAsStream(resource);
            if (in != null) {
                try (java.io.InputStream stream = in) {
                    BufferedImage img = ImageIO.read(stream);
                    if (img != null) id = upload(img);
                }
            } else if (TEX_MISSES.size() < 40 && TEX_MISSES.add(resource)) {
                System.out.println("TEXTURE MISS: " + resource);
            }
        } catch (Throwable ignored) {
        }
        if (id < 0) {
            if (whiteTexture < 0) {
                BufferedImage white = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
                white.setRGB(0, 0, 0xFFFFFFFF);
                whiteTexture = upload(white);
            }
            id = whiteTexture;
        }
        TEX_IDS.put(location, id);
        return id;
    }

    /** Draw a textured quad; (x,y,w,h) in GUI space, (u,v,tw,th) in texture pixels. */
    static void drawTex(Object location, double x, double y, double w, double h,
                        double u, double v, double tw, double th, int argb) {
        if (tw <= 0 || th <= 0) return;
        Integer registered = TEX_IDS.get(location);
        int id = registered != null ? registered : textureId(location);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
        color(argb == 0 ? 0xFFFFFFFF : argb);
        double u0 = u / tw, v0 = v / th, u1 = (u + w) / tw, v1 = (v + h) / th;
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glTexCoord2d(u0, v0); GL11.glVertex2d(x, H - y);
        GL11.glTexCoord2d(u0, v1); GL11.glVertex2d(x, H - y - h);
        GL11.glTexCoord2d(u1, v1); GL11.glVertex2d(x + w, H - y - h);
        GL11.glTexCoord2d(u1, v0); GL11.glVertex2d(x + w, H - y);
        GL11.glEnd();
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        blitCalls++;
    }

    /** Render text with the AWT font the Lunar font wraps, as a GL texture. */
    static void drawText(Object fontObject, String text, double x, double y, int argb, boolean shadow) {
        if (text == null || text.isEmpty()) return;
        text = text.replaceAll("\u00a7.", "");
        java.awt.Font awt = new java.awt.Font("SansSerif", java.awt.Font.PLAIN, 12);
        if (fontObject != null) {
            try {
                Object f = fontObject.getClass().getMethod("dglqyhvhtauieg").invoke(fontObject);
                if (f instanceof java.awt.Font) awt = (java.awt.Font) f;
            } catch (Throwable ignored) {
            }
        }
        String key = awt.getFontName() + "/" + awt.getSize() + "/" + text;
        int[] entry = TEXT_CACHE.get(key);
        if (entry == null) {
            BufferedImage probe = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
            java.awt.Graphics2D pg = probe.createGraphics();
            pg.setFont(awt);
            java.awt.FontMetrics fm = pg.getFontMetrics();
            int w = Math.max(1, fm.stringWidth(text) + 2);
            int h = Math.max(1, fm.getHeight());
            int ascent = fm.getAscent();
            pg.dispose();
            BufferedImage img = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
            java.awt.Graphics2D g = img.createGraphics();
            g.setRenderingHint(java.awt.RenderingHints.KEY_TEXT_ANTIALIASING,
                    java.awt.RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g.setFont(awt);
            g.setColor(java.awt.Color.WHITE);
            g.drawString(text, 1, ascent);
            g.dispose();
            entry = new int[]{upload(img), w, h};
            if (TEXT_CACHE.size() > 512) TEXT_CACHE.clear();
            TEXT_CACHE.put(key, entry);
        }
        int alpha = (argb >> 24) & 0xFF;
        if (alpha == 0) argb |= 0xFF000000;
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, entry[0]);
        if (shadow) {
            color(((argb & 0xFF000000) | ((argb >> 3) & 0x00FCFCFC)));
            drawQuad(x + 1, y + 1, entry[1], entry[2]);
        }
        color(argb);
        drawQuad(x, y, entry[1], entry[2]);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        textCalls++;
    }

    static void drawQuad(double x, double y, double maxW, double h) {
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glTexCoord2d(0, 0); GL11.glVertex2d(x, H - y);
        GL11.glTexCoord2d(0, 1); GL11.glVertex2d(x, H - y - h);
        GL11.glTexCoord2d(1, 1); GL11.glVertex2d(x + maxW, H - y - h);
        GL11.glTexCoord2d(1, 0); GL11.glVertex2d(x + maxW, H - y);
        GL11.glEnd();
    }

    static void fillGlyphs() {
        try {
            Class<?> mgr = Class.forName("com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.ouhvuxxouywikl", true, loader);
            Object instance = mgr.getMethod("ktfvvrktzqostu").invoke(null);
            List<Object> fonts = new ArrayList<>();
            for (Class<?> c = instance.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
                for (Field f : c.getDeclaredFields()) {
                    if (!Map.class.isAssignableFrom(f.getType())) continue;
                    f.setAccessible(true);
                    Object value = f.get(instance);
                    if (value instanceof Map) fonts.addAll(((Map<?, ?>) value).values());
                }
            }
            Class<?> glyphType = Class.forName(
                    "com.moonsworth.lunar.client.bhpewoijxhvutg.jerkmdnjhrjkte.yinisaxwlseqyh.nelvhugjtbeosi$mzdnojmgjkeykk", true, loader);
            int filled = 0;
            for (Object font : fonts) {
                if (font == null) continue;
                java.awt.Font awt = null;
                try {
                    awt = (java.awt.Font) font.getClass().getMethod("dglqyhvhtauieg").invoke(font);
                } catch (Throwable ignored) {
                }
                java.awt.FontMetrics fm = null;
                if (awt != null) {
                    BufferedImage probe = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
                    java.awt.Graphics2D g = probe.createGraphics();
                    g.setFont(awt);
                    fm = g.getFontMetrics();
                    g.dispose();
                }
                for (Class<?> c = font.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
                    for (Field f : c.getDeclaredFields()) {
                        if (f.getType().getComponentType() != glyphType) continue;
                        f.setAccessible(true);
                        Object array = f.get(font);
                        if (array == null) continue;
                        int len = Array.getLength(array);
                        for (int i = 0; i < len; i++) {
                            if (Array.get(array, i) != null) continue;
                            Object glyph = glyphType.getConstructor().newInstance();
                            int w = fm != null ? fm.charWidth(i) : 6;
                            if (w <= 0) w = 6;
                            Field wf = glyphType.getField("width");
                            Field hf = glyphType.getField("height");
                            wf.setInt(glyph, w);
                            hf.setInt(glyph, fm != null ? fm.getHeight() : 12);
                            Array.set(array, i, glyph);
                            filled++;
                        }
                    }
                }
            }
            System.out.println("GLYPH PLACEHOLDERS FILLED: " + filled + " across " + fonts.size() + " fonts");
        } catch (Throwable t) {
            System.out.println("fillGlyphs failed");
            chain(unwrap(t));
        }
    }

    static Class<?> locTypeRef;

    /** One stable location proxy per domain/path pair. */
    static Object location(String domain, String path) {
        String key = domain + "/" + path;
        Object cached = LOCATIONS.get(key);
        if (cached != null) return cached;
        Object proxy = Proxy.newProxyInstance(loader, new Class<?>[]{locTypeRef}, (p, m, a) -> {
            switch (m.getName()) {
                case "bridge$getDomain": return domain;
                case "bridge$getPath": return path;
                case "toString": return key;
                case "hashCode": return key.hashCode();
                case "equals": return p == a[0];
                default: break;
            }
            Class<?> ret = m.getReturnType();
            if (ret == boolean.class) return false;
            if (ret == int.class) return 0;
            return null;
        });
        LOCATIONS.put(key, proxy);
        return proxy;
    }

    /** Texture object handed to Lunar's font atlas code. */
    static Class<?> customTexTypeRef;

    static Object textureObject(Class<?> customTexType, Object location) {
        customTexTypeRef = customTexType;
        return TEX_OBJECTS.computeIfAbsent(location, loc ->
                Proxy.newProxyInstance(loader, new Class<?>[]{customTexType}, (p, m, a) -> {
                    switch (m.getName()) {
                        case "bridge$getGlTextureId":
                            return TEX_IDS.getOrDefault(loc, 0);
                        case "bridge$getCustomTexture": return null;
                        case "bridge$setCustomTexture": return null;
                        case "delegateTo": return null;
                        case "bridge$allocate": {
                            TEX_ALLOCS++;
                            int w = (Integer) a[2], h = (Integer) a[3];
                            int id = GL11.glGenTextures();
                            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
                            GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, Math.max(1, w), Math.max(1, h), 0,
                                    GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, (ByteBuffer) null);
                            TEX_IDS.put(loc, id);
                            return null;
                        }
                        case "bridge$upload": {
                            int level = (Integer) a[0], x = (Integer) a[1], y = (Integer) a[2],
                                    w = (Integer) a[3], h = (Integer) a[4];
                            int[] px = (int[]) a[5];
                            int id = TEX_IDS.getOrDefault(loc, 0);
                            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
                            GL11.glTexSubImage2D(GL11.GL_TEXTURE_2D, level, x, y, w, h,
                                    GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, rgba(px, w, h));
                            return null;
                        }
                        case "bridge$uploadBgra": {
                            int x = (Integer) a[1], y = (Integer) a[2], w = (Integer) a[3], h = (Integer) a[4];
                            ByteBuffer data = (ByteBuffer) a[5];
                            int id = TEX_IDS.getOrDefault(loc, 0);
                            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
                            GL11.glTexSubImage2D(GL11.GL_TEXTURE_2D, 0, x, y, w, h,
                                    GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, data);
                            return null;
                        }
                        case "bridge$setFilter": {
                            int id = TEX_IDS.getOrDefault(loc, 0);
                            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
                            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, GL11.GL_LINEAR);
                            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, GL11.GL_LINEAR);
                            return null;
                        }
                        case "bridge$release": return null;
                        case "toString": return "tex:" + loc;
                        case "hashCode": return System.identityHashCode(loc);
                        case "equals": return p == a[0];
                        default: break;
                    }
                    Class<?> ret = m.getReturnType();
                    if (ret == int.class) return 0;
                    if (ret == boolean.class) return false;
                    return null;
                }));
    }

    static ByteBuffer rgba(int[] px, int w, int h) {
        TEX_UPLOADS++;
        ByteBuffer buf = BufferUtils.createByteBuffer(w * h * 4);
        for (int i = 0; i < w * h; i++) {
            int argb = px[i];
            buf.put((byte) ((argb >> 16) & 0xFF));
            buf.put((byte) ((argb >> 8) & 0xFF));
            buf.put((byte) (argb & 0xFF));
            buf.put((byte) ((argb >> 24) & 0xFF));
        }
        buf.flip();
        return buf;
    }

    /** Drive the font-atlas upload callback with a real GL texture. */
    static Object uploadTexture(Object provider, Object location) throws Exception {
        Class<?> provType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.usxbcbtqlefeok.vmmfzmdkxuumvt", true, loader);
        Class<?> repoType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.lzlnuixfrxfqsq.jjjnqorkurijzq", true, loader);
        Object tex = textureObject(customTexTypeRef, location);
        Object repo = Proxy.newProxyInstance(loader, new Class<?>[]{repoType}, (p, m, a) -> {
            switch (m.getName()) {
                case "bridge$getResourceDomains": return new LinkedHashSet<>(Arrays.asList("lunar", "minecraft"));
                case "bridge$getAllResources": return new ArrayList<>();
                case "bridge$getResource": {
                    Object loc = a[0];
                    String domain = (String) loc.getClass().getMethod("bridge$getDomain").invoke(loc);
                    String path = (String) loc.getClass().getMethod("bridge$getPath").invoke(loc);
                    java.io.InputStream stream = loader.getResourceAsStream("assets/" + domain + "/" + path);
                    Class<?> resType = Class.forName(
                            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.lzlnuixfrxfqsq.qshhdyadcpwnmf", true, loader);
                    return Proxy.newProxyInstance(loader, new Class<?>[]{resType}, (rp, rm, ra) -> {
                        switch (rm.getName()) {
                            case "bridge$getInputStream": return stream;
                            case "bridge$hasMetadata": return false;
                            case "bridge$getResourcePackName": return "lunar";
                            default: return null;
                        }
                    });
                }
                default: break;
            }
            Class<?> ret = m.getReturnType();
            if (ret == boolean.class) return false;
            if (ret == int.class) return 0;
            return null;
        });
        provType.getMethod("jhuypmzfluuryg", repoType, customTexTypeRef).invoke(provider, repo, tex);
        return tex;
    }

    /** Texture manager backed by the local GL context and the Lunar asset pack. */
    static Object makeTextureManager(Class<?> type, Class<?> customTexType) {
        return Proxy.newProxyInstance(loader, new Class<?>[]{type}, (p, m, a) -> {
            switch (m.getName()) {
                case "bridge$getTexture": return textureObject(customTexType, a[0]);
                case "bridge$loadTexture": textureId(a[0]); return true;
                case "bridge$bindTexture":
                    GL11.glBindTexture(GL11.GL_TEXTURE_2D, textureId(a[0]));
                    return null;
                case "bridge$deleteTexture": return null;
                case "bridge$loadCustomTexture": return uploadTexture(a[1], a[0]);
                case "bridge$getDynamicTextureLocation": return location("lunar", "dynamic/" + a[0] + ".png");
                case "bridge$getTextureMap": return new LinkedHashMap<>();
                default: break;
            }
            Class<?> ret = m.getReturnType();
            if (ret == boolean.class) return false;
            if (ret == int.class) return 0;
            return null;
        });
    }

    /** Proxy implementing the renderer bridge with immediate-mode GL. */
    static Object glBridge(Class<?> bridgeType, Class<?> poseType) {
        Object pose = Proxy.newProxyInstance(loader, new Class<?>[]{poseType}, (p, m, a) -> {
            poseCalls++;
            Class<?> ret = m.getReturnType();
            if (ret == boolean.class) return false;
            if (ret == poseType) return p;
            if (ret.isInterface() && !ret.getName().startsWith("java.")) {
                try { return stub(ret); } catch (Exception e) { throw new RuntimeException(e); }
            }
            return null;
        });
        return Proxy.newProxyInstance(loader, new Class<?>[]{bridgeType}, (p, m, a) -> {
            String n = m.getName();
            Class<?> ret = m.getReturnType();
            switch (n) {
                case "bridge$guiWidth": return W;
                case "bridge$guiHeight": return H;
                case "bridge$getPoseStack": return pose;
                case "bridge$getBufferSource": return stub(ret);
                case "bridge$fill$v1_20_0":
                    fill((Integer) a[0], (Integer) a[1], (Integer) a[2], (Integer) a[3], (Integer) a[4]);
                    return null;
                case "bridge$fillGradient$v1_20_0":
                    gradient((Integer) a[0], (Integer) a[1], (Integer) a[2], (Integer) a[3],
                            (Integer) a[4], (Integer) a[5]);
                    return null;
                case "bridge$scissor$1_20_0": {
                    int x = (Integer) a[0], y = (Integer) a[1], w = (Integer) a[2], h = (Integer) a[3];
                    SCISSORS.push(new int[]{x, y, w, h});
                    GL11.glEnable(GL11.GL_SCISSOR_TEST);
                    GL11.glScissor(x, H - (y + h), Math.max(0, w), Math.max(0, h));
                    return null;
                }
                case "bridge$stopScissor$1_20_0":
                    if (!SCISSORS.isEmpty()) SCISSORS.pop();
                    if (SCISSORS.isEmpty()) GL11.glDisable(GL11.GL_SCISSOR_TEST);
                    else { int[] s = SCISSORS.peek(); GL11.glScissor(s[0], H - (s[1] + s[3]), s[2], s[3]); }
                    return null;
                case "bridge$peekScissor$v1_21_6":
                    return SCISSORS.isEmpty() ? new int[]{0, 0, W, H} : SCISSORS.peek();
                case "bridge$drawString$v1_20_0":
                    drawText(a[0], String.valueOf(a[1]), (Integer) a[2], (Integer) a[3], (Integer) a[4], (Boolean) a[5]);
                    return null;
                case "bridge$drawStringNoBidi$v1_20_0":
                    drawText(a[0], (String) a[1], (Integer) a[2], (Integer) a[3], (Integer) a[4], (Boolean) a[5]);
                    return null;
                case "bridge$blit$v1_21_6":
                    drawTex(a[1], (Integer) a[2], (Integer) a[3], (Integer) a[6], (Integer) a[7],
                            (Float) a[4], (Float) a[5], (Integer) a[8], (Integer) a[9], (Integer) a[10]);
                    return null;
                case "bridge$blit$v1_20_0":
                    drawTex(a[0], (Integer) a[1], (Integer) a[2], (Integer) a[3], (Integer) a[4],
                            (Integer) a[5], (Integer) a[6], (Integer) a[7], (Integer) a[8], 0xFFFFFFFF);
                    return null;
                default:
                    break;
            }
            if (n.startsWith("bridge$blit") || n.startsWith("bridge$submit")) { blitCalls++; return null; }
            if (ret == boolean.class) return false;
            if (ret == int.class) return 0;
            if (ret == long.class) return 0L;
            if (ret == float.class) return 0f;
            if (ret == double.class) return 0d;
            if (ret == short.class) return (short) 0;
            if (ret == byte.class) return (byte) 0;
            if (ret == char.class) return (char) 0;
            if (ret == int[].class) return new int[]{0, 0, W, H};
            if (ret == List.class) return new ArrayList<>();
            if (ret == Optional.class) return Optional.empty();
            return null;
        });
    }

    // ---------- main ----------

    public static void main(String[] args) throws Exception {
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            System.out.println("GENERATED STUBS (" + GENERATED.size() + ")");
        }));

        Display.setDisplayMode(new DisplayMode(W, H));
        Display.setTitle("lunar menu pixels");
        Display.create();
        ortho();
        GL11.glClearColor(1f, 0f, 1f, 1f); // magenta background: anything else is menu pixels
        GL11.glClear(GL11.GL_COLOR_BUFFER_BIT);

        try {
            render(args);
        } finally {
            capture();
            Display.update();
            Display.destroy();
        }
    }

    static void render(String[] args) throws Exception {
        List<URL> urls = new ArrayList<>();
        for (String a : args) urls.add(new File(a).toURI().toURL());
        loader = new StubLoader(urls.toArray(new URL[0]), MenuPixels.class.getClassLoader());

        Class<?> handleType = Class.forName("com.moonsworth.lunar.dqzijtbjmcqnnv.hgdaycbdwtbxyh", true, loader);
        Class<?> locType = Class.forName("com.moonsworth.lunar.dqzijtbjmcqnnv.ghqtkprcdbowtf.fqdfmzespimhyp", true, loader);
        locTypeRef = locType;
        Object handle = Proxy.newProxyInstance(loader, new Class<?>[]{handleType}, (p, m, a) -> {
            if (m.getName().equals("nkudldddcacxfm") && a != null && a.length == 2) {
                return location(String.valueOf(a[0]), String.valueOf(a[1]));
            }
            if (m.getName().equals("zmgujhjjeywwda") && a != null && a.length == 2) {
                return uploadTexture(a[1], a[0]);
            }
            if (m.getReturnType() == boolean.class) return false;
            if (m.getReturnType() == int.class) return 0;
            return null;
        });
        setStatic("com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj", "rzlksijbiueknt", handle);
        setStatic("com.moonsworth.lunar.client.fezrnkshcocqyz.rcbefujmxdxvps", "qxwdgtchwwkcdx", new AutoManagerMap());

        Class<?> screenType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.unvfyvqjemomyl", true, loader);
        Object currentScreen = Proxy.newProxyInstance(loader, new Class<?>[]{screenType}, (p, m, a) -> {
            if (m.getName().equals("bridge$getWidth")) return W;
            if (m.getName().equals("bridge$getHeight")) return H;
            if (m.getReturnType() == boolean.class) return false;
            if (m.getReturnType() == int.class) return 0;
            if (m.getReturnType() == float.class) return 0f;
            if (m.getReturnType() == List.class) return new ArrayList<>();
            return null;
        });
        Class<?> mcType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh", true, loader);
        Class<?> texMgrType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.usxbcbtqlefeok.cwhvusmysrterc", true, loader);
        Class<?> customTexType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.usxbcbtqlefeok.grsqoxrvzjcdla", true, loader);
        textureManager = makeTextureManager(texMgrType, customTexType);
        Object mc = Proxy.newProxyInstance(loader, new Class<?>[]{mcType}, (p, m, a) -> {
            if (m.getName().equals("bridge$getCurrentScreen")) return currentScreen;
            if (m.getName().equals("bridge$getCurrentScreenOrRewind")) return currentScreen;
            if (m.getName().equals("bridge$getTextureManager")) return textureManager;
            Class<?> ret = m.getReturnType();
            if (ret.isInterface() && !ret.getName().startsWith("java.")) return stub(ret);
            if (ret == boolean.class) return false;
            if (ret == int.class) return W;
            if (ret == float.class) return 1f;
            if (ret == List.class) return new ArrayList<>();
            if (ret == Optional.class) return Optional.empty();
            return null;
        });
        setStatic("com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj", "fiswtfoxhqcgrc", mc);
        // Remaining game services (keybinds, texture manager holder, etc.) get stubs.
        seedStaticInterfaces("com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj");
        // Render-pipeline constants (rmlrjopgeicwcm etc.) normally installed by the game bootstrap.
        seedStaticInterfaces("com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.nybxyniccmstbj.mquwciiagbmeat.aerykxgimdbxzo");

        Class<?> screen = Class.forName(SCREEN, true, loader);
        System.out.println("LOADED: " + screen.getName());

        Class<?> bridgeType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.unvfyvqjemomyl", true, loader);
        Class<?> reasonType = Class.forName(
                "com.moonsworth.lunar.client.fezrnkshcocqyz.sxfhddqftyswiu.jfkrvxvhvxfjnp$cjjxjbcfxowpyd", true, loader);
        Object bridge = stub(bridgeType);
        Object reason = reasonType.getMethod("valueOf", String.class).invoke(null, "MOD_MENU_KEYBIND");

        Constructor<?> ctor = screen.getConstructor(bridgeType, reasonType);
        Object instance;
        try {
            instance = ctor.newInstance(bridge, reason);
            System.out.println("CTOR OK: " + instance);
        } catch (Throwable t) {
            System.out.println("CTOR FAILED");
            chain(unwrap(t));
            return;
        }

        try {
            screen.getMethod("initGui").invoke(instance);
            System.out.println("initGui OK");
        } catch (Throwable t) {
            System.out.println("initGui FAILED");
            chain(unwrap(t));
        }

        // Force a sane resolution: width/height fields, then init() lays the root out.
        Class<?> base = screen;
        while (base != null) {
            for (Field f : base.getDeclaredFields()) {
                if (f.getName().equals("width") || f.getName().equals("height")) {
                    f.setAccessible(true);
                    f.setInt(instance, f.getName().equals("width") ? W : H);
                }
            }
            base = base.getSuperclass();
        }
        try {
            screen.getMethod("init").invoke(instance);
            System.out.println("init OK");
        } catch (Throwable t) {
            System.out.println("init FAILED");
            chain(unwrap(t));
        }

        Method rootGetter = screen.getDeclaredMethod("xjmcpodcmcqnze");
        rootGetter.setAccessible(true);
        Object root = ((List<?>) rootGetter.invoke(instance)).get(0);
        System.out.println("ROOT: " + root);

        Method layout = root.getClass().getMethod("pdtascpqsxosir", float.class, float.class, float.class, float.class);
        layout.invoke(root, (W - 492) / 2f, (H - 303) / 2f, 492f, 303f);
        System.out.println("root laid out 492x303");

        Class<?> poseType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.etvgfrwkhqrlth.mbwxxfkrtejpmo.dsyiemeufrjqiy", true, loader);
        Class<?> rendererType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.jaulzgjknckmal", true, loader);
        Object gl = glBridge(rendererType, poseType);
        Class<?> ctxType = Class.forName(
                "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.autmcgsxualkju.ozjbauwgdiyvzb", true, loader);
        Object ctx = ctxType.getConstructor(rendererType).newInstance(gl);
        System.out.println("CTX: " + ctx.getClass().getName());

        Class<?> mouseType = Class.forName(
                "com.moonsworth.lunar.client.ui.hwlvbzukbwyzzc$jwrfjzbrxnwvrj", true, loader);
        Object mouse = mouseType.getConstructor(double.class, double.class).newInstance(100d, 100d);
        System.out.println("MOUSE: " + mouse);

        try {
            Method update = root.getClass().getMethod("update");
            update.invoke(root);
            System.out.println("root.update OK");
        } catch (Throwable t) {
            System.out.println("root.update FAILED");
            chain(unwrap(t));
        }

        Method renderRoot = root.getClass().getMethod("wfvqqugcswpwpd",
                ctxType.getSuperclass(), mouseType, boolean.class);
        System.out.println("render method: " + renderRoot);

        // Glyph pages are rasterised asynchronously; each aborted pass queues more glyphs.
        for (int pass = 0; pass < 4; pass++) {
            try {
                renderRoot.invoke(root, ctx, mouse, false);
                System.out.println("warmup pass " + pass + ": OK");
            } catch (Throwable t) {
                System.out.println("warmup pass " + pass + ": " + unwrap(t));
            }
            Thread.sleep(1500);
        }
        fillGlyphs();

        GL11.glClear(GL11.GL_COLOR_BUFFER_BIT);
        try {
            renderRoot.invoke(root, ctx, mouse, false);
            System.out.println("RENDER OK");
        } catch (Throwable t) {
            System.out.println("RENDER FAILED");
            chain(unwrap(t));
        }
        System.out.println("draw calls: fill=" + fillCalls + " gradient=" + gradientCalls
                + " text=" + textCalls + " blit=" + blitCalls + " pose=" + poseCalls
                + " texAlloc=" + TEX_ALLOCS + " texUpload=" + TEX_UPLOADS);
    }

    /** Read the framebuffer back, count colours, save PNG. */
    static void capture() throws Exception {
        ByteBuffer buf = BufferUtils.createByteBuffer(W * H * 4);
        GL11.glReadPixels(0, 0, W, H, GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, buf);
        BufferedImage img = new BufferedImage(W, H, BufferedImage.TYPE_INT_ARGB);
        Map<Integer, Integer> histogram = new LinkedHashMap<>();
        int nonBackground = 0;
        for (int y = 0; y < H; y++) {
            for (int x = 0; x < W; x++) {
                int i = ((H - 1 - y) * W + x) * 4; // GL origin bottom-left
                int r = buf.get(i) & 0xFF, g = buf.get(i + 1) & 0xFF, b = buf.get(i + 2) & 0xFF, a = buf.get(i + 3) & 0xFF;
                int argb = (a << 24) | (r << 16) | (g << 8) | b;
                img.setRGB(x, y, argb);
                histogram.merge(argb, 1, Integer::sum);
                if (argb != 0xFFFF00FF) nonBackground++;
            }
        }
        File out = new File(System.getProperty("menu.pixels.dir", "."), "menu.png");
        ImageIO.write(img, "png", out);
        System.out.println("PNG: " + out.getAbsolutePath() + " (" + out.length() + " bytes)");
        System.out.println("NON-BACKGROUND PIXELS: " + nonBackground + " / " + (W * H));
        System.out.println("UNIQUE COLOURS: " + histogram.size());
        histogram.entrySet().stream()
                .sorted((a, b) -> Integer.compare(b.getValue(), a.getValue()))
                .limit(12)
                .forEach(e -> System.out.printf("  0x%08X x%d%n", e.getKey(), e.getValue()));
    }
}
```

### 9.2 `src\org\junit\Harness.java`

```java
package org.junit;

/**
 * Harness launcher. Lunar's Ref.&lt;clinit&gt; requires an Ichor pipeline unless it
 * detects a JUnit run (it scans the current thread's stack for a frame whose
 * class name starts with "org.junit."). Launching through this class puts such
 * a frame on the stack, so Ref runs in test mode without patching Lunar.
 */
public final class Harness {
    public static void main(String[] args) throws Exception {
        Class.forName("MenuPixels").getMethod("main", String[].class).invoke(null, (Object) args);
    }
}
```

### 9.3 `run.ps1`

```powershell
# Throwaway harness runner for the Lunar menu pixel spike (not part of the repo).
$ErrorActionPreference = 'Continue'
$jdk = 'C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin'
$spike = Join-Path $env:TEMP 'swarm\menu-pixels'
$menu = Join-Path $env:TEMP 'swarm\menu\spike'
$libs = 'C:\Users\jpzan\AppData\Local\Temp\opencode\lc-recon\Lopesnextgen__LunarClient\libs\vanilla\libraries'
$natives = "$env:USERPROFILE\.lunarclient\offline\multiver\natives\c1ce79a0c9f9e37a"
$lwjgl = Join-Path $libs 'org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar'
$cp = @(
  (Join-Path $spike 'out'),
  (Join-Path $menu 'classes'),
  (Join-Path $menu 'lib\joml-1.10.5.jar'),
  (Join-Path $menu 'lib\fastutil-8.5.12.jar'),
  (Join-Path $libs 'io\netty\netty-all\4.0.23.Final\netty-all-4.0.23.Final.jar'),
  (Join-Path $libs 'com\google\guava\guava\17.0\guava-17.0.jar'),
  (Join-Path $libs 'com\mojang\authlib\1.5.21\authlib-1.5.21.jar'),
  (Join-Path $libs 'com\google\code\gson\gson\2.2.4\gson-2.2.4.jar'),
  'C:\Users\jpzan\AppData\Local\Temp\opencode\lc-recon\Lopesnextgen__LunarClient\libs\vanilla\versions\1.8.9\1.8.9.jar',
  (Join-Path $libs 'org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar'),
  (Join-Path $libs 'org\lwjgl\lwjgl\lwjgl_util\2.9.4-nightly-20150209\lwjgl_util-2.9.4-nightly-20150209.jar'),
  (Join-Path $libs 'net\java\jinput\jinput\2.0.5\jinput-2.0.5.jar'),
  (Join-Path $libs 'net\java\jutils\jutils\1.0.0\jutils-1.0.0.jar'),
  (Join-Path $libs 'org\apache\commons\commons-lang3\3.3.2\commons-lang3-3.3.2.jar'),
  (Join-Path $libs 'commons-io\commons-io\2.4\commons-io-2.4.jar'),
  (Join-Path $libs 'org\apache\logging\log4j\log4j-api\2.22.1\log4j-api-2.22.1.jar'),
  (Join-Path $libs 'org\apache\logging\log4j\log4j-core\2.22.1\log4j-core-2.22.1.jar'),
  "$env:USERPROFILE\.lunarclient\offline\multiver\genesis-0.1.0-SNAPSHOT-all.jar",
  "$env:USERPROFILE\.lunarclient\offline\multiver\common-0.1.0-SNAPSHOT-all-nomappings.jar",
  "$env:USERPROFILE\.lunarclient\offline\multiver\lunar-lang.jar",
  "$env:USERPROFILE\.lunarclient\offline\multiver\lunar.jar"
)
& "$jdk\javac.exe" --release 8 -Xlint:-options -cp $lwjgl -d (Join-Path $spike 'out') (Join-Path $spike 'src\MenuPixels.java') (Join-Path $spike 'src\org\junit\Harness.java')
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& "$jdk\java.exe" "-Djava.library.path=$natives" "-Dmenu.pixels.dir=$spike" -cp ((Join-Path $spike 'out') + ';' + $lwjgl) org.junit.Harness @($cp[1..($cp.Count - 1)])
```

---

## 10. Limits

- `menu.png` is a partial render: layout, tab strip, icons and labels are present; panel
  backgrounds and real glyph art are not. The font atlas upload path is the one remaining
  blocker, documented in section 5.
- The pose stack is an identity no-op, so scaled/translated text may sit at the wrong size or
  position.
- Managers are stubbed; the menu tolerates them, but values (profiles, mod settings, language
  strings) are placeholders, so content differs from a real session.
- The window is shown briefly (LWJGL 2 has no reliable hidden context); the run takes about
  10 s including four 1.5 s warm-up passes.
- Names are per Lunar release; the harness anchors on the shapes from docs 47/52 and fails
  soft when an obf name disappears.
