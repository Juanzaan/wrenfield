# ojbs in-game Java helper (`java/ojbs-helper`)

Small, compiled, **Java 8 (classfile major 52)** helper called from `ojbs-agent` via JNI at the
`ave.h()V` (`updateDisplay`) entry breakpoint (Option B in `research/02-render-ui-architecture.md`).
At that point the render thread has the GL context current, world + `GuiIngame` + current screen +
boss overlay have already drawn, and `Display.update()` has not swapped yet.

```
java/ojbs-helper/
  src/OjbsHelper.java   HUD + hotkey + fail-safe entry (default package)
  src/OjbsScreen.java   mod-menu shell, extends axu (GuiScreen)
  build.ps1             javac --release 8 + major-52 verification
  out/OjbsHelper.class  compiled asset (major 52)
  out/OjbsScreen.class  compiled asset (major 52)
  README.md             this contract
```

## Build

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File java\ojbs-helper\build.ps1
# optional: -Signatures (prints javap -p of both classes)
```

The script runs (paths default to this machine, all overridable by parameter):

```
javac --release 8 -encoding UTF-8 -Xlint:-options ^
  -cp "<1.8.9.jar>;<lwjgl-2.9.4-nightly-20150209.jar>;<guava-17.0.jar>" ^
  -d out src\OjbsHelper.java src\OjbsScreen.java
```

and then reads bytes 6-7 of every `out/*.class` to assert major version 52. Last run: **0 errors,
0 warnings, 2 class files, both major 52**.

> Compile-only dependency quirk: `javac` also needs `guava-17.0.jar`
> (`%APPDATA%\.minecraft\libraries\com\google\guava\guava\17.0\guava-17.0.jar`) on the classpath
> because `ave` implements `od`/`os`, whose signatures reference
> `com.google.common.util.concurrent.ListenableFuture`. Without it javac fails with
> `cannot access ListenableFuture` at the `ave.a(axu)` call. The compiled helper has **zero**
> Guava references (verified with `javap -v`) and needs no Guava at runtime.

## Runtime probe (no Minecraft launched)

Both classes were defined through a dedicated `ClassLoader` (child of the app loader) on the real
Java 8 runtime shipped with the launcher (`runtime\jre-legacy\bin\java.exe`, 1.8.0_51) with the signed
`1.8.9.jar` + LWJGL on the classpath. Output: both classes loaded by the same custom loader,
`OjbsScreen` superclass resolved to `axu`, `onFrame(null)`, `onFrame("not-mc")`, `openMenu(null)` and
`setHudEnabled(false)` returned cleanly (`frameCount=0 hudEnabled=false disabled=false`). No signer
mismatch.

## JNI contract

All classes are in the **default package** (obfuscated MC classes live there; Java forbids
importing default-package classes into a named package). There are **no inner classes**: embed
exactly two files.

| Class | Name (binary) | Bytes to embed |
|---|---|---|
| `OjbsHelper` | `OjbsHelper` | `out/OjbsHelper.class` |
| `OjbsScreen` | `OjbsScreen` | `out/OjbsScreen.class` |

`OjbsHelper` static methods and fields:

| Member | JNI descriptor | Notes |
|---|---|---|
| `public static void onFrame(Object minecraftObj)` | `(Ljava/lang/Object;)V` | Pass `ave` `this` from the `ave.h()V` breakpoint. Never throws. |
| `public static void openMenu(Object minecraftObj)` | `(Ljava/lang/Object;)V` | Pass `ave`; no-op if `mc.m != null`. Constructs `new OjbsScreen()` and calls `mc.a((axu) screen)`. |
| `public static void setHudEnabled(boolean)` | `(Z)V` | Toggle HUD visibility. |
| `public static boolean isDisabled()` | `()Z` | True once `onFrame` tripped its fail-safe. |
| `public static int frameCount` | static field, `I` | Incremented each processed frame. |
| `public static boolean hudEnabled` | static field, `Z` | Default `true`. |

In JNI terms: `GetStaticMethodID(helperCls, "onFrame", "(Ljava/lang/Object;)V")`,
`CallStaticVoidMethod(helperCls, onFrameId, mcObj)`. Class is `OjbsHelper` (no package prefix, no
`L...;` wrapper in `FindClass`/`GetMethodID`). Method IDs are stable for the life of the ClassLoader;
cache them alongside a `NewGlobalRef` of the `jclass`.

## Loading flow (signed-jar fix, report 02 §7)

Loading helper classes from the system/app classloader collides with the signed 1.8.9 jar
(`SecurityException: signer information does not match`). Define them in a dedicated child loader:

1. Agent has a tiny boot class in a **named package** (e.g. `ojbs.ingame.Boot`, its own class file,
   not part of this helper) containing a `ClassLoader` subclass and a `define` helper:

   ```java
   package ojbs.ingame;
   public final class Boot {
       public static final class ByteLoader extends ClassLoader {
           public ByteLoader(ClassLoader parent) { super(parent); }
           public Class<?> define(String name, byte[] bytes) {
               return defineClass(name, bytes, 0, bytes.length);
           }
       }
       public static Class<?> define(ClassLoader loader, String name, byte[] bytes) {
           return ((ByteLoader) loader).define(name, bytes);
       }
   }
   ```
2. On `VMInit` / first `Frame` breakpoint: `system_class_loader()` →
   `DefineClass("ojbs/ingame/Boot", loader, bootBytes)` → global ref of `Boot`.
3. Create **one** `Boot$ByteLoader` instance (`NewObject`, parent = app loader) and call
   `define("OjbsHelper", helperBytes)` and `define("OjbsScreen", screenBytes)` on that **same**
   instance. Same loader matters: `OjbsHelper` references `OjbsScreen` and `ClassLoader.loadClass`
   only finds classes defined by that loader itself (via `findLoadedClass`) or its parents — the
   app loader cannot see default-package helper classes. Byte arrays can be passed as `jbyteArray`
   or via a `Boot.define` overload taking `byte[]` built with `new_byte_array`/`set_byte_array_region`.
4. Cache `NewGlobalRef(helperCls)` + `GetStaticMethodID` for `onFrame`/`openMenu` (and optionally
   `setHudEnabled`/field IDs). Delete local refs after setup; never keep a non-global ref across
   frames.

## Agent call flow (Option B)

1. On `ClassPrepare("ave")`: `arm(..., "h", "()V", HookKind::Frame)` → `SetBreakpoint` at
   `ave.h()V` entry (same pattern as the existing tick/chat breakpoints in `crates/ojbs-agent`).
2. On the `Breakpoint` event for that method ID:
   - `GetLocalObject(thread, 0, 0)` → `this` (`ave`). If null, skip.
   - `CallStaticVoidMethod(helperCls, onFrameId, this)`.
   - `ExceptionCheck` → `ExceptionClear` + rate-limited log (the helper already catches its own
     `Throwable`s, so this is belt-and-braces). Never let an exception escape the event callback.
     Disable the render hook after N consecutive exceptions, matching helper behaviour.
   - Delete the local ref of `this` before returning from the callback.
3. Do **not** call `onFrame` from the tick breakpoint or any non-render thread: it issues GL calls
   and must run with the GL context current on the render thread. `openMenu` must also be called on
   the render thread (it mutates `mc.m` and calls screen callbacks; safe from `onFrame`).

## Input (RSHIFT)

- The helper edge-detects RSHIFT itself inside `onFrame` via
  `org.lwjgl.input.Keyboard.isKeyDown(Keyboard.KEY_RSHIFT)` (rising edge, debounced until key
  release) and calls `openMenu(mc)` only when `mc.m == null`. After closing the menu with RSHIFT
  still held, it will not reopen until the key is released and pressed again.
- Agent-side alternative: poll `GetAsyncKeyState(VK_RSHIFT)` (`0x36`) and on a rising edge call
  `OjbsHelper.openMenu(mc)` via JNI. Both paths coexist; `openMenu` refuses to stack screens
  (`mc.m != null` → no-op).

## Menu (`OjbsScreen extends axu`)

- Dark backdrop + centred panel (fits small windows), title `ojbs` + version, three clickable tab
  labels (`HUD`, `Mods`, `Cosmetics`) with an accent underline, placeholder content line, footer
  `ESC to close`.
- Overrides `b()` (`initGui`), `a(IIF)` (`drawScreen`), `a(CI)` (`keyTyped`, ESC → `j.a((axu)null)`
  then `j.n()` if no screen took over), `a(III)` (`mouseClicked`, left-click tab hit-test), `m()`
  (`onGuiClosed`). Uses `avp.a(IIIII)` static `drawRect` for rects and `avn.a(String, float,
  float, int)` (shadowed) via protected `this.q`; both `q` (FontRenderer) and `j` (Minecraft) are
  `protected` on `axu` and verified accessible from the subclass (compile is the proof).
- Mouse coordinates in `drawScreen`/`mouseClicked` are already scaled GUI units matching `this.l` /
  `this.m` (set by `axu.a(ave,int,int)` from `avr`), so no manual scaling.

## HUD (`OjbsHelper.onFrame`)

- Skips everything when disabled; increments `frameCount`; computes smoothed FPS from
  `System.nanoTime()` (does **not** touch private `ave.ao`); handles RSHIFT; draws the HUD only
  when `hudEnabled && mc.m == null` (vanilla screens and our menu cover it, and we draw after them
  at `ave.h()` entry).
- Top-left 6 px inset: translucent dark panel (`GL_QUADS`, alpha 0.78) with a 2 px `#4E96FF`
  accent bar, `ojbs` in accent + `"<frameCount> | <fps> fps"` in light grey, both with drop shadow
  via `avn.a(String, float, float, int)`. Panel size derives from `fr.a(...)` widths and
  `fr.a` font height, so it stays readable at any GUI scale / auto scale.
- Per-frame allocations: one `avr`, one reused `StringBuilder`, one small `String` for the stats
  text, plus whatever LWJGL/FontRenderer does internally. Static state is bounded (two scratch
  `FloatBuffer`s, one `IntBuffer` for GL state save/restore, one `StringBuilder`).

### GL state save/restore

Before drawing: pushes `GL_PROJECTION` matrix, loads identity, `glOrtho(0, sw, sh, 0, 1000, 3000)`
(same shape as vanilla `bfk.j()` setupOverlayRendering, plus `glTranslatef(0, 0, -2000)` on the
modelview); pushes `GL_MODELVIEW` matrix, loads identity, translates. Saves/restores:
- matrix mode (`GL_MATRIX_MODE`), both matrices via `glPushMatrix`/`glPopMatrix`
- enable bits: `GL_BLEND`, `GL_DEPTH_TEST`, `GL_LIGHTING`, `GL_FOG`, `GL_ALPHA_TEST`,
  `GL_TEXTURE_2D`, `GL_CULL_FACE` (queried with `glIsEnabled`, restored to their prior value)
- blend func (`GL_BLEND_SRC`/`GL_BLEND_DST`), current color (`GL_CURRENT_COLOR`), line width
  (`GL_LINE_WIDTH`), bound texture (`GL_TEXTURE_BINDING_2D`, rebound when non-zero)
- pop/restore happens in a `finally` block, so an exception mid-draw cannot leave an extra matrix
  on the stack or the GL state modified.

While drawing quads: depth test, lighting, fog, alpha test, cull face and 2D texture are disabled;
blend is enabled with `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`. Text is drawn between `glBegin/glEnd`
blocks, never inside one, and FontRenderer manages its own texture/blend (our finally restores the
saved state afterwards).

## Exception safety / fail-safe

- `onFrame` wraps its entire body in `try { ... } catch (Throwable t)`: increments
  `consecutiveErrors`, resets to 0 on a clean frame, logs the first failure once to `System.err`,
  and after **5 consecutive failures** sets `disabled = true` (logs once) and returns immediately
  from every later call. `isDisabled()` exposes the flag.
- `openMenu` has its own `try/catch(Throwable)` and logs to `System.err`; it never throws.
- Neither entry point propagates an exception into the game loop or the JVMTI breakpoint callback.

## Verified names (javap against the real 1.8.9 jar)

- `ave`: `public static ave A()`, `public avn k`, `public axu m`, `public int d/e`,
  `public void a(axu)`, `public void n()`, `public void h()` (body: `Display.update(); this.i();`).
- `avr`: `public avr(ave)`, `public int a()`, `public int b()`. Vanilla `bfk.j()` sets the GUI ortho
  with `glOrtho(0, sr.c(), sr.d(), 0, 1000, 3000)` and `glTranslatef(0,0,-2000)` — our HUD uses the
  same transform with integer scaled sizes.
- `avn`: `public int a(String)` (width), `public int a(String, float, float, int)` (shadowed draw),
  `public int a` (font height). `avp`: `public static void a(int,int,int,int,int)` (`drawRect`).
- `axu`: `protected ave j`, `protected avn q`, `public int l/m`, `public void a(ave,int,int)`,
  `public void b()`, `public void a(int,int,float)`, `protected void a(char,int)`,
  `protected void a(int,int,int)`, `public void m()`, `public void n()` on `ave`.
- LWJGL 2.9.4: `GL11` constants/methods used (`glOrtho`, `glMatrixMode`, `glPushMatrix`,
  `glPopMatrix`, `glLoadIdentity`, `glTranslatef`, `glBegin/glEnd`, `glVertex2f`, `glColor4f`,
  `glEnable/glDisable/glIsEnabled`, `glBlendFunc`, `glLineWidth`, `glBindTexture`,
  `glGetInteger(int,IntBuffer)`, `glGetFloat(int,FloatBuffer)`), `BufferUtils.createFloatBuffer/
  createIntBuffer`, `Keyboard.KEY_RSHIFT` / `Keyboard.isKeyDown(int)`.

Class list: `out/OjbsHelper.class` (major 52), `out/OjbsScreen.class` (major 52). No other classes,
no inner classes, no new dependencies.
