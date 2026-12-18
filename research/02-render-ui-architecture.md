# 02 — In-game render, HUD, mod-menu and world-marker architecture (Minecraft 1.8.9)

Date: 2026-12-17. Author: Render & Injection Architect (subagent).
Scope: replace/augment the external `ojbs-hud` overlay with rendering **inside the 1.8.9 window** from the
native JVMTI/JNI agent: 2D HUD, mod menu + HUD drag editor, in-world waypoints and (later) cosmetics.
No files under `crates/` were modified. Scratch work and probes: `%TEMP%\ojbs-render-research\`.

Method: `javap -p -c` against the real obfuscated jar
(`C:\Users\jpzan\AppData\Roaming\.minecraft\versions\1.8.9\1.8.9.jar`, signed, major 50),
`javap` against LWJGL 2.9.4 (`...\libraries\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar`),
a compile probe against both jars with `javac --release 8` (`%TEMP%\ojbs-render-research\probe\Probe.java`, compiled clean
to major 52), and a runtime class-loading probe on the bundled Zulu 17 JRE (details in §7).

---

## 1. Verified class / method / field map

All names below are copied from `javap -p` / `javap -p -c` output. `javap` prints obfuscated names for the
1.8.9 jar; the MCP-style role in the right column is inferred from the bytecode (call site + field writes) and
cross-checked with the compile probe (§7).

### 1.1 `ave` — `Minecraft` (implements `od, os`)

| Member | Signature / descriptor | Role / evidence |
|---|---|---|
| `A` | `public static ave A()` | `getMinecraft()` singleton (`getstatic S`). |
| `o` | `public bfk o` | `EntityRenderer` instance. |
| `t` | `public avh t` | `GameSettings` instance. |
| `k`, `l` | `public avn k`, `public avn l` | `FontRenderer` instances (`k` is the standard one; `avo.f()` returns `ave.k`; `ScaledResolution`/`GuiButton.drawButton` use `ave.k`). |
| `m` | `public axu m` | `currentScreen` (`GuiScreen`). Null in normal gameplay. Read/written by `ave.a(axu)`. |
| `q` | `public avo q` | `GuiIngame` instance (`avo`). |
| `Y` | `private avl Y` | `Timer`; `avl.c` is the `renderPartialTicks` float used as argument to `bfk.a(FJ)`. |
| `aa` + `af()` | `private biu aa`; `public biu af()` | `RenderManager` field + `getRenderManager()`. |
| `d`, `e` | `public int d, e` | Display width / height in pixels (read by `avr.<init>` and passed as `glViewport` bounds in `bfk`). |
| `f` | `public bdb f` | `WorldClient`. |
| `h` | `public bew h` | `EntityPlayerSP`. |
| `ad` + `ac()` | `private pk ad`; `public pk ac()` | `renderViewEntity` (`getRenderViewEntity()` returns `ad` — **not** `i`). |
| `i` | `public pk i` | `pointedEntity`-style public Entity field (passed as 4th entity arg to `biu.a(adm,avn,pk,pk,avh,float)`). |
| `g` | `public bfr g` | `RenderGlobal`. |
| `ab` + `ag()` | `public bjh ab`; `public bjh ag()` | ItemRenderer (`ItemRenderer`). |
| `aF` + `b()` | `private bfw aF`; `public bfw b()` | `Framebuffer` (`bindFramebuffer`, `unbindFramebuffer`, `framebufferRender`). |
| `ao` | `private static int ao` | FPS counter (already read by the state hook). |
| `a()` | `public void a()` | `run()`. |
| `s()` | `public void s()` | `runTick()` — 20 TPS tick (existing `Tick` breakpoint). |
| `av()` | `private void av()` | `runGameLoop()` — drives one frame (see §2). |
| `h()` | `public void h()` | `updateDisplay()`: body is `Display.update(); this.i();` — **the per-frame pre-swap hook point**. |
| `a(axu)` | `public void a(axu)` | `displayGuiScreen(GuiScreen)`: calls old screen `m()`, assigns `this.m`, calls `screen.a(this, d, e)` (setWorldAndResolution). |
| `g()` | `public void g()` | `shutdown()`. |
| `u()` | `public bcy u()` | `getNetHandler()` (existing hook target). |

### 1.2 `bfk` — `EntityRenderer` (implements `bnj`)

| Member | Signature | Role / evidence |
|---|---|---|
| `<init>` | `public bfk(ave, bni)` | Constructed with `Minecraft` + `IRenderHandler`. |
| `a` | `public void a(float, long)` | **`updateCameraAndRender(partialTicks, nanoTime)`** — does world + HUD + current screen in one method. Call sites in `ave.av()` pass `avl.c` + `System.nanoTime()`. |
| `b` | `public void b(float, long)` | `renderWorld(partialTicks, finishTimeNano)` — called from `a(FJ)`. |
| `a` | `private float a(float, boolean)` | **`getFOVModifier(partialTicks, useFOVSetting)`**. If boolean true it reads `avh.aI` (fov setting) and applies interpolation + speed/slowness modifiers; returns 70.0 otherwise; returns 90.0 if field `W` is set. Callable via JNI `GetMethodID` despite `private`. Descriptor `(FZ)F`. |
| `j()` | `public void j()` | Called at start of `avo.a(F)` (sets hand/render state; `GuiIngame` calls `mc.o.j()` at overlay start). |
| `b(float)` | `public void b(float)` | Called from `ave.av()` just before `ave.h()`; calls `j()` and `avo.c(new avr(mc))` (boss-bar style overlay pass). |
| `c` | `public final bfn c` | Item renderer / held-item field used by hand rendering. |
| fields | `h` = `ave`; `x, y` floats = previous/current FOV smoothing; `X,Y,Z` doubles = camera bob/debug offsets. | Verified by bytecode field references inside `a(float, boolean)`. |

### 1.3 `bhc` — `ActiveRenderInfo`

| Member | Signature | Role / evidence |
|---|---|---|
| `a` | `public static bhc a` | Singleton (`static {}` creates it). |
| `b,c,d` | `public static double b, c, d` | **Camera/render origin X, Y, Z** (interpolated `renderViewEntity` `P/Q/R` → `s/t/u`, set by `bfr` right after `bhc.a.a(...)`; used as tile-entity offset). These are **feet** position, not eye position — add `wn.bI()` eye height for projection. |
| `e` | `public bmj e` | TextureManager (passed in). |
| `f` | `public adm f` | World. |
| `g` | `public pk g` | `viewEntity` (passed as `ave.ac()`). |
| `h` | `public float h` | **Interpolated camera YAW** (`lerp(pk.A, pk.y)`; `pk.y` = yaw). |
| `i` | `public float i` | **Interpolated camera PITCH** (`lerp(pk.B, pk.z)`; `pk.z` = pitch). Note this is the reverse of MCP's `rotationX`/`rotationY` naming. |
| `j,k,l` | `public double j, k, l` | Interpolated view-entity X/Y/Z (`pk.P → pk.s`, etc.); equal to `b,c,d` at prepare time (without eye height). |
| `a(adm,bmj,avn,pk,float)` | `public void a(adm, bmj, avn, pk, float)` | `updateRenderInfo(world, textureManager, fontRenderer?, viewEntity, partialTicks)` — writes `e,f,g,h,i,j,k,l`. |
| `a()` | `public avn a()` | Returns field `n` (FontRenderer passed in). |

### 1.4 `biu` — `RenderManager`

| Member | Signature | Role / evidence |
|---|---|---|
| `h,i,j` | `public double h, i, j` | `viewerPosX/Y/Z` = interpolated view-entity pos (set in `a(adm,avn,pk,pk,avh,float)` from third arg `pk`). |
| `o,p,q` | `private double o, p, q` | `renderPosX/Y/Z`; `public void a(double,double,double)` stores args into `o,p,q` (RenderGlobal calls it with the same camera pos; `biu.b(pk,float)` subtracts `o,p,q`). |
| `e,f` | `public float e, f` | Camera yaw/pitch (updated in `a(adm,...)` from viewEntity; `avh.aB == 2` adds 180°). |
| `g` | `public avh g` | GameSettings. |
| `c()` | `public avn c()` | FontRenderer. |
| `a(Class)` / `a(pk)` | `public biv a(Class)`, `public biv a(pk)` | Renderer lookup from map `k`; `bet` (`EntityPlayer`) uses map `l` of `bln` (`RenderPlayer`) keyed by skin type. |
| `b(pk,float)` | `public void b(pk, float)` | `renderEntityStatic`-style path: interpolates entity pos, sets lightmap (`bqs.a`), calls `biv.a(pk, d, d, d)` (name/label path). |
| `a(pk,DDD,FF,Z)` | `public boolean a(pk, double, double, double, float, float, boolean)` | `renderEntityWithPosYaw`-style dispatcher: calls `biv.a(pk,DDDFF)` (`doRender`) and `biv.b(pk,DDDFF)` (`renderName`), with crash-report try/catch. |
| `a(pk,float)` | `public boolean a(pk, float)` | Delegates to `a(pk,float,false)`. |

### 1.5 Renderer hierarchy (`biv` / `bjo` / `bln`)

| Class | Verified signatures | Role |
|---|---|---|
| `biv<T extends pk>` | `public void a(T, double, double, double, float, float)` (erased `(Lpk;DDDFF)V`); `protected void a(T, double, double, double)`; `public void b(pk, double, double, double, float, float)` | Base `Render<T>`; 6-arg `a` = `doRender`, 4-arg `a` = `renderName` path (calls `pk.f_()` display name + `renderLivingLabel`). |
| `bjo<T extends ps> extends bjl<T>` | `public void a(T, double, double, double, float, float)` | `RendererLivingEntity`. |
| `bln extends bjl<bet>` | `public void a(bet, double, double, double, float, float)`; `public void a(bet, float, float, float)`; `protected void a(bet, double, double, double)` | **`RenderPlayer`** (constructed in `biu.<init>` for the player renderer map; body checks invisibility, sneaking offset `-0.125`, calls model render). Prime target for player-attached cosmetics. |
| `bjq extends bjo<ts>` | `protected void a(ts, float)`; `protected void a(pr, float)` | Renderer for `ts` (armor-stand / mob renderer; registered in `biu.<init>`). |

### 1.6 `avo` — `GuiIngame` (extends `avp` = `Gui`)

| Member | Signature | Role / evidence |
|---|---|---|
| `<init>` | `public avo(ave)` | Constructed in `Minecraft` init. |
| `a(float)` | `public void a(float)` | **`renderGameOverlay(partialTicks)`** — called from `bfk.a(FJ)` after world render (`new avr(mc)` at entry, then draws all HUD layers; finally `a(avr,float)` etc.). |
| `d()` | `public avt d()` | `getChatGUI()` → returns field `l` (`avt` = `GuiNewChat`). |
| `f()` | `public avn f()` | `getFontRenderer()` → returns `this.j.k` (`ave.k`). |
| `c(avr)` | `public void c(avr)` | Boss-overlay draw (calls field `m: Lawk` → `a(sr.a()-10, 10)`); invoked from `bfk.b(float)` just before `Display.update`. |
| `a(eu, boolean)` / `a(String)` / `a(String, boolean)` | public | `setRecordPlaying` / chat record helpers. |
| `e()` | `public int e()` | Returns field `n` (gui update counter). |
| `g()` | `public awm g()` | Chat/GuiNewChat helper field. |
| `t` field | `private final avv t` | Player list / tab overlay (`GuiPlayerTabOverlay`). |

### 1.7 `avr` — `ScaledResolution`

| Member | Signature | Role / evidence |
|---|---|---|
| `<init>` | `public avr(ave)` | Reads `ave.d/e` (display pixels), `ave.t.aL` (gui scale; 0 = auto), `ave.d()` (fullscreen flag); computes scale `e`, scaled size. |
| fields | `int c, d, e`; `double a, b` | `c,d` = scaled width/height ints; `e` = scale factor; `a,b` = scaled width/height doubles before floor. |
| `a()` / `b()` | `public int a()`, `public int b()` | `getScaledWidth()` / `getScaledHeight()`. |
| `c()` / `d()` | `public double c()`, `public double d()` | `getScaledWidth_double()` / `getScaledHeight_double()`. |
| `e()` | `public int e()` | `getScaleFactor()`. |

### 1.8 `avn` — `FontRenderer`

| Member | Signature | Role / evidence |
|---|---|---|
| `a` | `public int a` | `fontHeight` (read by `b(String,int)`). |
| `a(String)` | `public int a(String)` | `getStringWidth(String)` (loops chars using `a(char)`). |
| `a(char)` | `public int a(char)` | `getCharWidth(char)`. |
| `a(String,int,int,int)` | `public int a(java.lang.String, int, int, int)` | `drawString(text, x, y, color)` **without shadow** (passes `false` to 5-arg overload). Returns advance. |
| `a(String,float,float,int)` | `public int a(java.lang.String, float, float, int)` | `drawStringWithShadow(text, x, y, color)` (passes `true`). |
| `a(String,float,float,int,boolean)` | `public int a(java.lang.String, float, float, int, boolean)` | Full `drawString` with `dropShadow` flag. |
| `b(String,int)` | `public int b(java.lang.String, int)` | `getWordWrappedHeight(text, wrapWidth)` = `fontHeight * list.size()`. |
| `c(String,int)` | `public java.util.List<java.lang.String> c(java.lang.String, int)` | `listFormattedStringToWidth`. |
| `a(String,int)` / `a(String,int,boolean)` | public | `trimStringToWidth` variants. |

### 1.9 `avp` — `Gui` and `axu` — `GuiScreen`

`avp` (Gui) verified members:

| Member | Signature | Role |
|---|---|---|
| `a(IIII)` | `protected void a(int left, int top, int right, int bottom)` | `drawRect` (normalises coords, sets blend/color, draws). |
| `b(IIIIII)` | `public void b(int x, int y, int texX, int texY, int w, int h)` | `drawTexturedModalRect` (0.00390625 = 1/256 UV scale). |
| `a(avn,String,int,int,int)` | `public void a(avn, String, int, int, int)` | `drawCenteredString` (x - `font.a(str)/2`). |
| `c(avn,String,int,int,int)` | `public void c(avn, String, int, int, int)` | `drawString` with shadow (calls `avn.a(str, float x, float y, color)`). |
| `e` | `protected float e` | `zLevel`. |

`axu` (`GuiScreen extends avp implements awx`) verified members:

| Member | Signature | Role / evidence |
|---|---|---|
| fields | `protected ave j` (mc), `protected bjh k` (itemRenderer), `public int l` (width), `public int m` (height), `protected java.util.List<avs> n` (buttonList), `protected java.util.List<avy> o` (labelList), `public boolean p` (inGameHasFocus?), `protected avn q` (fontRenderer). | Set in `a(ave,int,int)` (`j`, `k = mc.ag()`, `q = mc.k`, `l`, `m`, then `b()`). |
| `a(ave,int,int)` | `public void a(ave, int, int)` | `setWorldAndResolution`. |
| `b()` | `public void b()` | `initGui` (empty default in `axu`). |
| `a(int,int,float)` | `public void a(int, int, float)` | **`drawScreen(mouseX, mouseY, partialTicks)`**. |
| `a(char,int)` | `protected void a(char, int)` | **`keyTyped(typedChar, keyCode)`**; default closes on keyCode 1 (ESC): `mc.a((axu)null)`, and calls `mc.n()` if no screen remains. |
| `a(int,int,int)` | `protected void a(int, int, int)` | `mouseClicked(mouseX, mouseY, mouseButton)`. |
| `b(int,int,int)` | `protected void b(int, int, int)` | `mouseReleased`. |
| `a(int,int,int,long)` | `protected void a(int, int, int, long)` | `mouseClickMove`. |
| `a(avs)` | `protected void a(avs)` | `actionPerformed(GuiButton)` (empty default). |
| `p()` | `public void p()` | `handleInput()`: drains `Mouse.next()` → `k()` then `Keyboard.next()` → `l()`. |
| `k()` | `public void k()` | `handleMouseInput()`: `Mouse.getEventX/Y`, `getEventButton`, `getEventButtonState`, `getEventDWheel`. |
| `l()` | `public void l()` | `handleKeyboardInput()`: `Keyboard.getEventKeyState/Character/Key`. |
| `e()` / `m()` | `public void e()`, `public void m()` | `updateScreen` / `onGuiClosed`. |
| `q()` / `r()` / `s()` | `public static boolean q()`, `r()`, `s()` | `isShiftKeyDown` / `isCtrlKeyDown` / `isAltKeyDown` via `Keyboard.isKeyDown`. |
| `a()` constructor | `public axu()` | Public, no-arg. |

`avs` (`GuiButton extends avp`) verified members:

| Member | Signature | Role |
|---|---|---|
| fields | `protected int f, g` (xPosition, yPosition), `public int h, i` (width, height), `public String j` (displayString), `public int k` (id), `public boolean l` (enabled), `public boolean m` (visible), `protected boolean n` (hovered). | Standard `GuiButton` shape. |
| `<init>` | `public avs(int id, int x, int y, int width, int height, String text)` | Also 8-arg icon variant. |
| `a(ave,int,int)` | `public void a(ave, int, int)` | `drawButton(mc, mouseX, mouseY)` (reads `m`, `ave.k`, `ave.P()` texture manager). |
| `c(ave,int,int)` | `public boolean c(ave, int, int)` | `mousePressed(mc, mouseX, mouseY)`: checks `l && m` and bounds, returns true if hit. |
| `a()` | `public boolean a()` | Returns `n` (hovered). |

### 1.10 `avh` — `GameSettings`, `avb` — `KeyBinding`, `avl` — `Timer`

| Class.member | Signature | Role / evidence |
|---|---|---|
| `avh.aL` | `int` | `guiScale` (read by `avr.<init>`; 0 = auto). |
| `avh.aI` | `float` | `fovSetting` (read by `bfk.a(FZ)` when boolean true; default base 70). |
| `avh.aB` | `int` | `ambientOcclusion`-style option read in `bfk` camera setup (`== 2` adds 180° in `biu`). |
| `avh.aw`, `avh.ax` | `public avb[]` | Key binding arrays. |
| `avh.a(avb,int)` | `public void a(avb, int)` | Set key code. |
| `avh.b()` | `public void b()` | `onTickKeyboard` / key tick (called twice in `ave.s()`). |
| `avh.a(avh$a)` / `b(avh$a)` / `a(avh$a,int)` | public | Option float/bool/int accessors (`avh$a` = `GameSettings.Options`). |
| `avb` fields | `d` String description, `e` int keyCode, `f` String category, `g` int default, `h` boolean pressed, `i` int pressTime. | Standard `KeyBinding`. |
| `avb.f()` | `public boolean f()` | `isKeyDown`. |
| `avb.d()` | `public boolean d()` | `isPressed` (returns `h`). |
| `avb.h()` / `i()` / `g()` / `e()` | `public int h()` (`e` keyCode), `public int i()` (`g` default), `String g()` (`d` description), `String e()` (`f` category). |
| `avl.c` | `public float c` | Timer `renderPartialTicks` (used by `ave.av()` when calling `bfk.a(FJ)`). |

### 1.11 `pk` / `wn` — Entity positions & eye height (correction to an earlier note)

| Field / method | Signature | Role / evidence |
|---|---|---|
| `pk.s, pk.t, pk.u` | `public double s, t, u` | **Current `posX/Y/Z`** — `pk.b(double,double,double)` (`setPosition`) writes these three. |
| `pk.p, pk.q, pk.r` | `public double p, q, r` | `prevPosX/Y/Z` copy (also updated by `setPositionAndRotation`-style method and onEntityUpdate). The existing `GameState` snapshot reads `p/q/r`, which is at best a 1-tick-old copy; the live position is `s/t/u` (or use `bhc.b/c/d`). |
| `pk.P, pk.Q, pk.R` | `public double P, Q, R` | Interpolation-start copy; `bhc`, `bfr` and `biu` compute `P + (s - P) * partialTicks`. |
| `pk.y, pk.z` | `float` | `rotationYaw`, `rotationPitch` (`pk.c(float,float)` modifies them). |
| `pk.A, pk.B` | `float` | Previous yaw / pitch used by `bhc` interpolation. |
| `wn.bI()` | `public float bI()` | **Eye height** (`getEyeHeight`; uses `vy.d` attribute map — 1.62 for standing player). Add to camera Y for projection. |
| `wn.bn()` | `public float bn()` | Health (already used by state hook). |

### 1.12 LWJGL 2 classes on the game classpath (verified in `lwjgl-2.9.4-nightly-20150209.jar`)

- `org.lwjgl.opengl.GL11` (public static): `glOrtho(double,double,double,double,double,double)`,
  `glMatrixMode(int)`, `glLoadIdentity()`, `glPushMatrix()`, `glPopMatrix()`, `glScalef(float,float,float)`,
  `glBegin(int)`, `glEnd()`, `glVertex2f(float,float)`, `glColor4f(float,float,float,float)`, `glLineWidth(float)`,
  `glEnable/glDisable(int)`, `glBlendFunc(int,int)`, `glBindTexture(int,int)`, `glTexImage2D(...)`, `glGetInteger(int)`.
- `GL12`, `GL13`, `GL14`, `GL15`, `GL20`, `GL30`, `ARBMultisample` all present.
- `org.lwjgl.opengl.Display`: `Display.update()`, `Display.getWidth()`, `Display.getHeight()`, `Display.sync(int)`.
- `org.lwjgl.input.Keyboard` / `Mouse`: `isKeyDown(int)`, `next()`, `getEventKey()`, `getEventKeyState()`,
  `getEventCharacter()`, `isButtonDown(int)`, `getEventX/Y`, `getEventButton`, `getEventButtonState`, `getEventDWheel`.
- `WindowsDisplay` is package-private; `Display.update()` is the swap wrapper. Scanning `lwjgl64.dll`
  strings shows imports/uses: `GDI32.dll`, `SwapBuffers`, `opengl32`, `wglGetProcAddress`, `wglCreateContext`,
  `wglMakeCurrent` — **`wglSwapBuffers` is not an import string**. So an Option-A swap hook would target
  `SwapBuffers` (GDI32, imported by `lwjgl64.dll`), not `wglSwapBuffers`.

---

## 2. Verified per-frame call order (from `ave.av()` bytecode)

`ave.av()` (`private void av()`, `runGameLoop`) in order:

1. `Display.isCreated()` / `Display.isCloseRequested()` checks; `Display.setTitle` on FPS change.
2. Timer update: reads `avl.c` → `avl.a()` → writes `avl.c`.
3. Drain scheduled `FutureTask` queue (`aM`).
4. Profiler `tick`: **`ave.s()`** (`runTick`, 20 TPS) — existing `Tick` breakpoint. Inside `s()`:
   - when `ave.m != null`: `mc.m.p()` (`handleInput`) and later `mc.m.k()` / `mc.m.l()` consuming `Mouse`/`Keyboard` events;
   - when `ave.m == null`: raw `Mouse.next()`/`Keyboard.next()` loops drive gameplay look/movement;
   - `avo.c()` / `avo.d()` (chat) / `bfk.a(float)` etc.; `avh.b()` twice.
5. `preRenderErrors`, `sound`: `ave.aH.a(ave.h, avl.c)`.
6. Profiler `render`: `bfl.E()`, `bfl.m(int)`, `bfw.a(true)` (bind framebuffer), `bfl.w()`, `avh.aB` clamp.
7. **`bfk.a(avl.c, System.nanoTime())`** = `EntityRenderer.updateCameraAndRender`:
   - `a(int, float, long)` → `bfk.b(FJ)` (`renderWorld`: clear, sky, camera `Project.gluPerspective`, entities,
     tile entities, particles, weather, hand);
   - `bfl.a(516, 0.1f)` then **`avo.a(partialTicks)`** = `GuiIngame.renderGameOverlay` (chat, hotbar, scoreboard,
     potion icons, boss bar, etc.);
   - if `ave.m != null`: `bfl.m(256)` then **`ave.m.a(mouseX, mouseY, partialTicks)`** = current screen `drawScreen` (locals 8/9 are scaled mouse coords);
   - crash-report try/catch around the screen call; unbound framebuffer cleanup.
8. Back in `av()`: framebuffer unbind/resize (`bfw.e()`, `bfw.c(d,e)`), `bfl.E()/F()`, **`bfk.b(avl.c)`**
   (calls `bfk.j()` + `avo.c(new avr(mc))` = boss-overlay pass), `A.a("root")`.
9. **`ave.h()`** = `updateDisplay()`: **`Display.update()`** (swaps buffers; `SwapBuffers` in `lwjgl64.dll`), then
   `ave.i()` (resize check / `Display.wasResized()`).
10. `Thread.yield()`, stream update/submit (`bqm.g()/h()`), post-render profiler, FPS string formation,
    `Display.sync(limitFramerate)`, loop.

Consequences for hook placement:

| Breakpoint target | Fires when | GL context current? | Use |
|---|---|---|---|
| `ave.h()V` entry | After world + GuiIngame HUD + current screen + boss overlay, **immediately before `Display.update()`/swap** | Yes, render thread | **Recommended single per-frame hook** for top-level 2D HUD, projected waypoint markers, mod-menu fallback if not using GuiScreen. |
| `avo.a(F)V` entry | After world render, before vanilla HUD | Yes | Under-HUD layering (e.g., watermark under chat) if ever wanted. |
| `bfk.a(FJ)V` entry | Before world render | Yes | Not useful for 2D; would need its own projection. |
| `ave.s()V` (tick) | 20 TPS, on client thread | Yes at tick time? (runTick is called from render loop thread before render; context is current) | Game logic only — keep rendering out of 20 Hz tick. |
| `biu.a(pk,DDDFFZ)V` / `biv.a(pk,DDDFF)V` / `bln.a(bet,DDDFF)V` | Per entity (Phase 3) | Yes | 3D entity attachments/cosmetics (requires transform or per-entity breakpoint). |

---

## 3. Rendering options compared

### (A) Native OpenGL overlay via `SwapBuffers` / `wglSwapBuffers` detour

Mechanism: agent DLL hooks `SwapBuffers` (gdi32, imported by `lwjgl64.dll`; verified in `lwjgl64.dll` strings)
or inline-detours the export/IAT, and draws in the hook while the GL context is current on the render thread.
Can render with Rust directly against `opengl32` (GL 1.1 immediate API: glOrtho/glBegin/glVertex2f/glColor4f are
exported by opengl32; no loader needed) or via `wglGetProcAddress` for GL 2+ shaders, or by `AttachCurrentThread`
+ JNI into LWJGL/Java helper.

| Pros | Cons |
|---|---|
| Independent of Minecraft class names/mappings; survives mapping changes. | Native detour engineering + hook maintenance; IAT/inline hook of a system DLL is an AV/anti-cheat flag surface. |
| Draws after everything, before swap, always on top in-process. | GL state save/restore must be exact against arbitrary Java GL state; no Minecraft objects/inputs without JNI. |
| No per-frame JVMTI event cost. | Needs own text pipeline (fontdue atlas + texture upload) or JNI into FontRenderer anyway; no imgui/gl/egui crates cached. |
| Can later host a real GL3/imgui-style renderer. | `wglSwapBuffers` is not imported by LWJGL (it uses `SwapBuffers`); hooks must cover `SwapBuffers` and any future WGL swap path. Harder to test headless. |

Verdict: viable fallback, not the first build. Keep in the drawer for a future high-perf 3D renderer.

### (B) JVMTI breakpoint on `ave.h()V` + JNI/LWJGL drawing (embedded Java helper) — **RECOMMENDED**

Mechanism: arm one more JVMTI breakpoint from the existing `ClassPrepare` path on `ave.h()V`
(agent already has `ClassPrepare` + `SetBreakpoint` working). Every frame, immediately after all vanilla
rendering and before `Display.update()`, the callback runs on the render thread with the GL context current.
The callback calls a small precompiled Java helper class (default package, `javac --release 8`) via JNI;
the helper does all GL11/Gui/FontRenderer drawing. Mod menu is a real `axu` (`GuiScreen`) subclass opened
with `ave.a(screen)` so vanilla handles mouse grab, cursor, event routing, and gameplay input suppression.
Input hotkey: `Keyboard.isKeyDown(Keyboard.KEY_RSHIFT)` in `onFrame` (or `GetAsyncKeyState(VK_RSHIFT)` in the agent).

| Pros | Cons |
|---|---|
| Zero bytecode transform, zero native detours; reuses proven agent breakpoint/ClassPrepare code. | Per-frame JVMTI breakpoint event: small suspend/event/callback cost at 60–240 FPS (measure; expect ~1–3% CPU; can be replaced by Option C entry transform later with the same helper API). |
| Full access to live game objects (`ave`, `bhc`, `biu`, `avh`, `avn`, `axu`), no JSON state bridge. | Callback must stay lean: no disk I/O, no blocking, cache JNI IDs, clear exceptions, local-ref hygiene, fail-safe disable after repeated exceptions. |
| Java helper gets GL11/LWJGL2, FontRenderer, Gui drawing, `ScaledResolution`, GuiButton for free; compiled `--release 8` verified against real jars. | Adding helper `.class` bytes to the DLL requires a build step (checked-in class assets + sources/script; see §7). |
| Mod menu/input is vanilla-native (`GuiScreen` gets events, cursor and grab state handled by MC). | 2D hook is post-world: waypoints drawn as projected 2D markers; true depth-tested 3D cosmetics need Phase 3 entity hook. |
| No state-file round trip for HUD; external `ojbs-hud` can remain for fallback/overlay-only mode. | Helper classes in default package need a dedicated ClassLoader (signed-jar fix, verified §7); only public/protected members accessible (all listed members are public or accessible via subclass). |

### (C) JVMTI `ClassFileLoadHook` bytecode transform injecting `invokestatic`

Mechanism: rewrite `ave.h()V` entry to `invokestatic OjbsHooks.onFrame()V` (and later
`biu.a(pk,DDDFFZ)` / `biv.a(pk,DDDFF)` / `bln.a(bet,DDDFF)` before/after, `ave.s()` for input
cancellation). Requires a classfile writer: `ojbs-decomp` parses classes but has no writer/patcher.
Major-50 classes in 1.8.9 **do carry `StackMapTable`** (verified in `ave`), so inserting 3 bytes at offset 0
requires: append constant-pool entries (Utf8/Class/NameAndType/Methodref, bump `constant_pool_count`),
recompute `Code` length and `max_stack` (unchanged for `()V`), shift every StackMapTable frame offset by +3
(first frame's `offset_delta +3`; subsequent deltas unchanged), shift exception table `start_pc/end_pc/handler_pc`,
LineNumberTable/LocalVariableTable `start_pc` by +3. `RetransformClasses` is not yet exercised in this agent
(only initial-load hook is proven).

| Pros | Cons |
|---|---|
| Near-zero per-frame overhead (direct invokestatic after JIT). | Highest development risk: patcher + verifier; a bad frame crashes the game with `VerifyError`. |
| Can inject before/after any method, including per-entity 3D render hooks with entity args on local/stack. | Needs constant-pool writer, StackMapTable/exception/line fixups; must cache transformed bytes; unforgiving of mistakes. |
| No JVMTI event storm when many entities are on screen. | More code than the entire Phase 1+2 breakpoint path; doesn't buy anything for HUD/mod menu that Option B lacks. |

Verdict: **Phase 3 only**, for entity-attached 3D rendering and if breakpoint overhead shows up in profiles.
The helper Java API (`OjbsRender.onFrame`) stays the same, so swapping the trigger from breakpoint to
transform is contained in the agent.

### Recommendation

**Option B now (breakpoint at `ave.h()V`, Java 8 helper via JNI, `GuiScreen` subclass for the menu), Option C
later for per-entity 3D cosmetics, Option A only as a fallback or for a future standalone GL renderer.**

---

## 4. In-world waypoints / 3D markers

### 4.1 World-to-screen from verified fields (Phase 1/2, 2D projection, no depth)

Inputs (all verified):
- Camera position (feet): `bhc.b`, `bhc.c`, `bhc.d` (static doubles; interpolated `renderViewEntity`).
- Eye height: `((wn) bhc.a.g).bI()` if `bhc.a.g instanceof wn` (1.62 standing; use `bhc.a.g` world entity).
  Camera eye = `(bhc.b, bhc.c + eye, bhc.d)`.
- Camera yaw: `bhc.a.h`; camera pitch: `bhc.a.i` (**note h=yaw, i=pitch** — verified from
  `bhc.a(adm,bmj,avn,pk,float)` bytecode: `h = lerp(pk.A, pk.y)`, `i = lerp(pk.B, pk.z)`).
- FOV: call `bfk.a(partialTicks, true)` via JNI (`GetMethodID(bfk_cls, "a", "(FZ)F")`; private is fine in JNI)
  or pass it from Rust into the helper. `partialTicks` = `avl.c` (Rust: read `ave.Y` then field `c`).
- Viewport: `Display.getWidth()`/`getHeight()` or `ave.d/e`; GUI scale from `new avr(mc)` (`a()`, `b()`, `e()`).

Formula (Minecraft convention: yaw 0 = +Z south, 90 = -X west; pitch + = down):

```java
float yaw = (float)Math.toRadians(camYaw);     // bhc.a.h
float pitch = (float)Math.toRadians(camPitch); // bhc.a.i
double fx = -Math.sin(yaw) * Math.cos(pitch);
double fy = -Math.sin(pitch);
double fz =  Math.cos(yaw) * Math.cos(pitch);
double rx = -Math.cos(yaw), ry = 0.0, rz = -Math.sin(yaw);   // right (yaw 0 -> -X)
// up = right x forward
double ux = ry * fz - rz * fy;
double uy = rz * fx - rx * fz;
double uz = rx * fy - ry * fx;
double dx = wp.x - camX, dy = wp.y - camY, dz = wp.z - camZ;
double xv = dx*rx + dy*ry + dz*rz;
double yv = dx*ux + dy*uy + dz*uz;
double zv = dx*fx + dy*fy + dz*fz;
if (zv <= 0.05) { /* behind camera: clamp to screen edge for arrow, or skip */ }
double tanHalf = Math.tan(Math.toRadians(fov) * 0.5);
double aspect  = (double)displayW / displayH;
double ndcX = xv / (zv * tanHalf * aspect);
double ndcY = yv / (zv * tanHalf);
double px = (ndcX * 0.5 + 0.5) * displayW;          // pixel coords
double py = (0.5 - ndcY * 0.5) * displayH;
// for ScaledResolution drawing: divide by scale factor, or use ortho 0..displayW/H with y down.
```

Sanity checks: yaw=0, pitch=0, waypoint at +Z → `xv=0, yv=0, zv=+d` → screen centre. Waypoint at -X
(west) while looking +Z → `rx=-1` → `xv=+d` → right half of screen (west is to the right when facing south). 
Waypoint above (+Y) → `yv>0` → `ndcY>0` → `py` smaller (top of screen). Matches `ActiveRenderInfo.projectView`.

Draw order in `onFrame`: all HUD/markers are drawn after vanilla screen; save/restore matrices and relevant
GL state, set `glOrtho(0, scaledW, scaledH, 0, 1000, 3000)` (top-left origin, same as vanilla GUI), disable
`GL_DEPTH_TEST`, `GL_LIGHTING`, `GL_FOG`, `GL_ALPHA_TEST`, enable `GL_BLEND` (`SRC_ALPHA, ONE_MINUS_SRC_ALPHA`),
draw quads/lines (`GL_QUADS`, `GL_LINES`) with `glColor4f`. Waypoint elements:
- icon/box at projected point + label (`fr.a(text, x, y, color)` with shadow),
- distance text `Math.hypot` / 3D distance,
- optional vertical beam: project `(wp.x, wp.y, wp.z)` and `(wp.x, wp.y + beamHeight, wp.z)` and draw a 2D
  line/quad between them (no depth test = visible through terrain, Lunar-style); color with alpha;
- skip/edge-clamp when `zv <= 0.05` or outside viewport; cap markers per frame (e.g. 64) to bound work.
- Waypoint store already exists in Rust (`WaypointStore`, `ApolloWaypoints`); expose current list to the helper
  via JNI (static fields/arrays refreshed by Rust on change) or helper native methods; no per-frame JSON read.
- Dimension filter: compare `GameState.dimension` (already extracted) with waypoint dimension.

### 4.2 True 3D / depth-tested / entity-attached cosmetics (Phase 3)

2D projection is enough for waypoint beams, boxes, tracers, 2D ESP-style overlays. For geometry that must
occlude correctly or attach to an entity (wings, halo, hats, 3D boxes with depth), hook per-entity render:
- `biu.a(pk, double,double,double,float,float,boolean)` (`renderEntityWithPosYaw` dispatcher) or
- `biv.a(T, double,double,double,float,float)` (`Render.doRender`, erased `(Lpk;DDDFF)V`), overridden by
  `bln.a(bet, double,double,double,float,float)` (`RenderPlayer.doRender`, verified body: invisibility check,
  sneaking `-0.125` Y offset, model setup).
At that point the GL modelview is already translated to camera-relative entity coordinates; our code can
push/pop matrix and draw with the entity's local transform, or simply issue GL geometry in world-camera space
after `glTranslatef(x - renderPosX, y - renderPosY, z - renderPosZ)`. Requires Option C transform (arguments
available as locals) or a per-entity breakpoint (read locals `entity`, `x,y,z,yaw,partialTicks` with
`GetLocalObject/GetLocalDouble/GetLocalFloat` — works today without transform, but fires per rendered entity).
Recommend transform injection at `bln.a` entry/exit for the player and `biv.a` for generic ESP boxes.

---

## 5. Input capture for in-game UI

### 5.1 How 1.8.9 reads input (verified)

- All raw input is polled in `ave.s()` (`runTick`) on the client thread:
  - `Mouse.next()` → `getEventButton()`, `getEventButtonState()`, `getEventDWheel()`, `getEventX/Y`;
  - `Keyboard.next()` → `getEventKey()`, `getEventCharacter()`, `getEventKeyState()`; `Keyboard.isKeyDown(int)` for held keys.
  - `avb.a(int, boolean)` static = `KeyBinding.setKeyBindState(keyCode, pressed)`; `avb.a(int)` = `KeyBinding.onTick`/press timing; `avb.f()` = `isKeyDown`; `avb.d()` = `isPressed`.
  - `avh.b()` called twice per tick (`onTickKeyboard`/`onTickMouse`).
- When `ave.m != null`, `ave.s()` calls `mc.m.p()` (`GuiScreen.handleInput`), which drains `Mouse.next()`→`axu.k()`
  (`handleMouseInput`) and `Keyboard.next()`→`axu.l()` (`handleKeyboardInput`); those call the screen's
  `a(III)V` (`mouseClicked`), `b(III)V` (`mouseReleased`), `a(IIIJ)V` (`mouseClickMove`), `a(CI)V` (`keyTyped`).
- In `bfk.a(FJ)`, vanilla calls `Mouse.setGrabbed(...)`/`setCursorPosition` based on `mc.m != null` and window focus;
  opening a `GuiScreen` via `ave.a(screen)` releases the cursor and stops player look/movement automatically.
- `ave.a(axu)` also calls old screen `m()` (`onGuiClosed`) and new screen `a(this, d, e)` (`setWorldAndResolution`,
  which sets `j,k,q,l,m` then calls `b()` `initGui`).

### 5.2 Options for our UI input

1. **Open a real `GuiScreen` subclass (recommended for mod menu / drag editor).**
   Our `OjbsScreen extends axu` (default package, loaded by our helper ClassLoader) overrides
   `b()` (`initGui`), `a(int,int,float)` (`drawScreen`), `a(char,int)` (`keyTyped`), `a(int,int,int)` (`mouseClicked`),
   `b(int,int,int)` (`mouseReleased`), `a(int,int,int,long)` (`mouseClickMove`), `a(avs)` (`actionPerformed`)
   and `m()` (`onGuiClosed`). Open with `mc.a(new OjbsScreen())`; close with `mc.a((axu)null)` or ESC (default
   `keyTyped` closes on keyCode 1 and calls `mc.n()` when no screen remains). Vanilla handles cursor grab,
   event routing, scaling (`l`,`m` = scaled width/height set from `ave.d/e` and gui scale), and blocking
   gameplay keys. Use `avs` (`GuiButton`) in `this.n` or draw custom widgets manually with `avp` primitives
   (`a(IIII)` drawRect, `b(IIIIII)` drawTexturedModalRect, `c(avn,...)` drawString).
   Hotkey RSHIFT (`Keyboard.KEY_RSHIFT == 0x36`) edge-detected in `onFrame`; while `mc.m != null` do not re-open;
   after closing wait for key release before arming again.
2. **Native WndProc subclass via `SetWindowLongPtrW(GWLP_WNDPROC)` / `SetWindowsHookEx` from the agent.**
   Intercept `WM_KEYDOWN/WM_CHAR`/mouse messages before LWJGL sees them, swallow keys for the menu (no player
   movement), and draw the menu in `onFrame`. Requires window-hook engineering, re-entrancy safety, focus handling,
   and re-implementing cursor/mouse look handling; also `Mouse.setGrabbed` is called by Minecraft every frame so
   showing a cursor requires also suppressing grab (set `mc.m` to a dummy screen or hook `Mouse.setGrabbed`).
   Mostly redundant with option 1. Useful only for a global hotkey when the game window isn't focused (not needed:
   external HUD already handles that).
3. **JNI polling of LWJGL `Keyboard`/`Mouse` in the render hook only** (no WndProc): good for hotkey toggle and
   reading held keys for keystrokes HUD; not sufficient to block gameplay input while a custom overlay is open
   (keys still reach `ave.s()`), unless combined with option 1.

**Recommendation:** option 1 for the menu/drag editor; option 3 for the RSHIFT toggle and keystroke display in
the HUD. Do not subclass WndProc.

---

## 6. Font / text rendering options

| Option | How | Pros | Cons |
|---|---|---|---|
| **Minecraft `avn` FontRenderer (recommended first)** | Java helper calls `mc.k.a(text, x, y, color)` (no shadow) / `a(text, float, float, color)` (shadow) / `a(text)` width, `b(text,width)` wrap; `avp.c(avn,...)` / `avp.a(avn,...)` centered. | Zero assets, pixel-perfect vanilla look, existing glyph atlas (resource-pack aware), works with GUI scale; verified signatures. | 8px bitmap font only; limited styling; FontRenderer changes GL state (tessellator) — call it outside our `glBegin/glEnd` blocks and restore state after. |
| **fontdue 0.9.5 in Rust → GL texture atlas** | Rasterize a system TTF in the agent DLL (`fontdue` is cached), upload RGBA atlas via helper/JNI (`GL11.glTexImage2D` with `ByteBuffer` or Java-side upload from `byte[]`), draw textured quads in helper. | Custom fonts (Inter/Consolas), antialiased, scale to any px, reuse existing `ojbs-hud` theme font choices; no Java font APIs. | More plumbing: atlas packing, texture lifecycle across GL context/resource reloads, UV quads, JNI byte array/ByteBuffer handling; `glTexImage2D` expects `ByteBuffer` (allocate via `jni::new_direct_byte_buffer` — check wrapper availability). |
| **Own bitmap font (5×7 etc.) in Java helper** | Hard-coded glyph bitmaps → quads. | Tiny, no dependencies, crisp. | Ugly for larger UI; not Lunar-like. |
| **Java2D / AWT fonts** | Not appropriate inside LWJGL GL context (extra pipeline/overhead). | — | Avoid. |

Recommendation: start with `avn` FontRenderer (guaranteed parity, zero assets). Add fontdue atlas only if the
design needs a non-Minecraft typeface; keep the atlas generated in Rust and uploaded once through the helper.

---

## 7. Helper-class loading and Java 8 compatibility

### 7.1 Why a helper class, and how to load it safely

- All obfuscated Minecraft classes are in the **default package**, and Java forbids importing default-package
  classes into a named package. A helper that directly references `ave`, `axu`, `avp`, `avn`, `avr`, `bhc`, `biu`,
  `bfk`, `avs`, `avh`, `avb` must itself be in the **default package** (verified: `javac --release 8` compiles it
  cleanly against `1.8.9.jar` + lwjgl when the source has no `package` line; a `package ojbsprobe;` version fails
  with "cannot find symbol ave").
- Loading our default-package classes through the system classpath/app classloader collides with the signed
  1.8.9 jar (`SecurityException: signer information does not match`, already noted in `ARCHITECT-CHECK.md`).
  **Verified workaround (runtime probe on Zulu 17):** define the helper bytes with a dedicated `ClassLoader`
  instance's `defineClass`. Probe: a `ojbs.loader.Loader$BytesLoader` (child of the app classloader) defined a
  default-package `Helper` compiled `--release 8` that referenced `ave` and `org.lwjgl.opengl.GL11`; run with
  `-cp 1.8.9.jar;lwjgl.jar;<probe-out>` on the bundled Zulu 17 JRE printed:
  `loaded Helper loader=ojbs.loader.Loader$BytesLoader@...`
  `result: helper-ok ave=ave lwjgl=org.lwjgl.opengl.GL11` — no signer error, parent delegation resolved the
  signed jar's `ave` and lwjgl's `GL11`. (Probe files: `%TEMP%\ojbs-render-research\loader\`.)
- From the agent: `jvmti-bindings 3.0.2` `jni_wrapper.rs` already exposes `define_class_cstr(name, loader, bytes)`,
  `system_class_loader()`, `new_object`, `call_static_void_method`, `call_static_object_method`, `new_byte_array`,
  `set_object_field`, `get_static_object_field` (verified by reading the crate source in the cargo cache).
  Concrete loading sequence:
  1. `JNI DefineClass("ojbs/ingame/Boot", systemLoader, bootClassBytes)` — also in a **named package**
     (`ojbs.ingame`), so it does not collide with the signed default package.
  2. `Boot` contains a tiny `public static class ByteLoader extends ClassLoader` and
     `public static Class<?> define(String name, byte[] bytes)`; call it via JNI with the default-package helper
     class bytes (`OjbsRender`, `OjbsScreen`, ...). Each helper class is defined by that loader (or by a new
     ByteLoader whose parent is the app loader).
  3. Cache the `jclass`/`jmethodID` of `OjbsRender.onFrame(FF)` globally (GlobalRef for the class, method IDs are
     stable). Call `CallStaticVoidMethod` with `(partialTicks, fov)` from the frame breakpoint.
  - Alternative if avoiding a Java boot class: pure JNI calls to `GL11`/`avp`/`avn` (cache `jmethodID`s) from the
    breakpoint callback. Workable for a Phase-0 spike (a few dozen JNI calls per frame), but every rect/vertex
    becomes a JNI call and mod-menu `GuiScreen` still needs a helper class. Not recommended past the spike.

### 7.2 Build/asset strategy

- Keep helper sources in the repo (e.g. `crates/ojbs-agent/java/src/OjbsRender.java`, `OjbsScreen.java`,
  `OjbsBoot.java`), compile with `javac --release 8 -cp <1.8.9.jar>;<lwjgl.jar>` and check in the resulting
  `.class` bytes under `crates/ojbs-agent/assets/` (or embed via `include_bytes!`). Cargo build stays JDK-free;
  a `scripts/build-helper.ps1` documents regeneration. (A build.rs that shells out to `javac` if present is fine
  too, with checked-in fallback.)
- Compile verification: the probe source (`%TEMP%\ojbs-render-research\probe\Probe.java`) is a default-package
  class covering every member in §1 and compiled with **exit 0** on `javac --release 8` (major 52) against the
  real 1.8.9 jar + lwjgl 2.9.4; `Probe.class` was produced (`3290` bytes). Note: only public/protected superclass
  members are reachable from a helper in a different runtime package; private pieces (`ave.Y`, `bfk.a(FZ)F`) are
  read/called by Rust via JNI (`GetFieldID`/`CallFloatMethod` ignore Java `private`), then passed as arguments.

### 7.3 Java 8 compatibility notes

- Minecraft class files are major 50 (Java 6); they verify on Zulu 17 and on Java 8. `StackMapTable` is present
  in `ave` (important for Option C): any transform must adjust frames.
- Helper classes compiled `--release 8` (major 52) run on both Zulu 17 (tested in the loader probe) and Mojang
  `jre-legacy` (Java 8). Avoid Java 9+ APIs (`var`, `List.of`, `Module`, records, etc.).
- Do not use `ClassLoader.defineClass` via reflection (blocked by modules on 17); a dedicated `ClassLoader`
  subclass method works on 8 and 17 without `--add-opens`.
- Existing agent verified on Zulu 17; Java 8 runtime testing of the agent (`jre-legacy`) is still open in
  `ROADMAP.md` — keep JNI/JVMTI calls to the Java 8 subset (all `jni_wrapper` calls used are classic JNI 1.1/1.2;
  `jvmtiEventCallbacks` size 280 holds for 8..17).
- LWJGL2 (`lwjgl-2.9.4-nightly-20150209`) ships with the 1.8.9 libraries and runs on both JREs; use
  `org.lwjgl.opengl.GL11` compatibility-profile immediate mode (valid in MC 1.8.9's GL 2.1 context).

---

## 8. Recommended concrete implementation (Option B) — step by step

### Phase 0 — agent/knowledge plumbing (small)

1. Extend `hooks.rs`: `HookFlags { render: bool }`, parse `hooks=render|frame`, add
   `HookKind::Frame`; arm on `ClassPrepare("ave")` when `hooks.render`: `self.arm(jvmti, jni, class, c"h", c"()V", HookKind::Frame)`.
   Keep `tick` independent (`state=` still arms tick).
2. Add helper loader in `ojbs-agent`:
   - assets: `OjbsBoot.class` (`ojbs.ingame.Boot`), `OjbsRender.class`, `OjbsScreen.class` (default package).
   - `ensure_helper(jni)`: `system_class_loader()` → `define_class_cstr("ojbs/ingame/Boot", loader, boot_bytes)` →
     `Boot.define` each helper byte array → global ref of `OjbsRender` + `onFrame(F F)V` method ID.
   - On first `Frame` breakpoint (or `VMInit`), define classes; on failure log once and disable render hook
     (`running degraded` style, matching existing agent conventions).
3. `on_frame(jni)`:
   - resolve `ave.A()` (static, cached jclass); if null return (startup);
   - read `partialTicks`: `mc.Y` (`avl`) → `avl.c` float (JNI private field read);
   - read `fov`: call `bfk.a(F, true)` via cached `jmethodID` `a` `(FZ)F` on `mc.o` (private OK via JNI);
   - call `OjbsRender.onFrame(pt, fov)`; if `exception_check()` → clear + log (rate-limited) + after N failures
     disable to protect the game loop; no local refs leaked; no file I/O or locks held across the call.
   - Optional: skip calls until `mc.f != null` (world loaded) and `Display.isCreated()`; helper also guards.

### Phase 1 — HUD inside the game (parity with `ojbs-hud`)

Java `OjbsRender` (default package), called from `onFrame(pt, fov)`:

```java
// sketch, not a final build — all names verified in §1
public static void onFrame(float pt, float fov) {
    ave mc = ave.A();
    if (mc == null || mc.m != null) return;             // hide HUD while any GuiScreen (incl. our menu) is open
    // hotkey: rising edge of RSHIFT
    boolean down = Keyboard.isKeyDown(Keyboard.KEY_RSHIFT);
    if (down && !rshiftHeld) { mc.a(new OjbsScreen()); rshiftHeld = true; return; }
    if (!down) rshiftHeld = false;

    avr sr = new avr(mc);
    int w = sr.a(), h = sr.b(); int scale = sr.e();
    GL11.glPushMatrix();
    GL11.glMatrixMode(GL11.GL_PROJECTION); GL11.glPushMatrix(); GL11.glLoadIdentity();
    GL11.glOrtho(0, w, h, 0, 1000, 3000);              // top-left origin, scaled pixels
    GL11.glMatrixMode(GL11.GL_MODELVIEW); GL11.glPushMatrix(); GL11.glLoadIdentity();
    GL11.glDisable(GL11.GL_DEPTH_TEST); GL11.glDisable(GL11.GL_LIGHTING); GL11.glDisable(GL11.GL_FOG);
    GL11.glEnable(GL11.GL_BLEND); GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
    GL11.glColor4f(1f, 1f, 1f, 1f);

    // quads: GL11.glBegin(GL11.GL_QUADS); glColor4f(...); glVertex2f(x,y)...; glEnd();
    // text:  mc.k.a("ojbs", x, y, 0xFFFFFFFF);        // or float overload for shadow
    // waypoints: project using bhc.b/c/d, bhc.a.h/i, eye height ((wn)bhc.a.g).bI(), fov, mc.d/mc.e, then draw

    GL11.glColor4f(1f, 1f, 1f, 1f);
    GL11.glPopMatrix(); GL11.glMatrixMode(GL11.GL_PROJECTION); GL11.glPopMatrix();
    GL11.glMatrixMode(GL11.GL_MODELVIEW); GL11.glPopMatrix();
    // restore depth/blend as vanilla expects (or rely on next frame's full state setup)
}
```

- Read live state directly via `ave` fields (player `mc.h`, position/old bug note: `pk.s/t/u`, yaw/pitch,
  effects, etc.) or reuse the agent's existing state extraction; no state.json needed for in-game HUD.
- Reuse `ojbs-core` config layout (anchors/dx/dy/theme/modules) by either reading `config.json` in helper or
  pushing config from Rust once on change. Draw modules in fixed order with the same `Canvas`-style rounded
  rects via triangle/quad fan or simple rects; text via `avn`.
- Keep external `ojbs-hud.exe` as-is until parity is confirmed.

### Phase 2 — mod menu + drag editor

- `OjbsScreen extends axu`:
  - `b()` (`initGui`): build tab list/buttons (`avs`, add to `this.n`).
  - `a(int mx,int my,float pt)` (`drawScreen`): call `this.a(0,0,this.l,this.m,0xC0101010)` dark backdrop; draw
    panels/tabs with `this.c(this.q, text, x, y, color)` / `this.a(this.q, text, cx, y, color)` and
    `this.a(x,y,x2,y2,color)`; update+draw buttons via `btn.a(this.j, mx, my)`.
  - `a(char c,int key)` (`keyTyped`): close on ESC (call `super.a(c,key)`), field input if needed.
  - `a(int mx,int my,int btn)` (`mouseClicked`): hit-test widgets, drag modules (store per-module anchor/dx/dy),
    call `super.a(mx,my,btn)` or `btn.c(this.j,mx,my)`.
  - `m()` (`onGuiClosed`): save config (atomic; reuse Rust writer via native call or Java file I/O off-thread).
- Toggle: RSHIFT edge in `onFrame`; vanilla releases mouse cursor when `mc.m != null`; while menu open, HUD
  `onFrame` may still draw behind/below (currently returns early if `mc.m != null`; alternatively draw HUD then
  let screen cover it).
- Optional client commands: not part of rendering; can be added later via chat hook `bcy.a(fy)`.

### Phase 3 — in-world markers, then 3D cosmetics

1. Waypoint markers: project in `onFrame` (§4.1) using live `bhc`/`bfk` data; draw icon + label + beam;
   colors/distance; per-dimension filter; cap count. No transform needed.
2. Entity-attached / 3D: add Option C transform (or per-entity breakpoint first) on
   `bln.a(bet,DDDFF)V` (player) and `biv.a(pk,DDDFF)V` (generic) to draw 3D boxes/wings/hats with GL matrix
   push/pop; use `biu.o/p/q` or `bhc.b/c/d` for camera-relative transforms; restore GL state; face culling/depth
   as desired.

### Phase 4 — optional native renderer (Option A)

Only if profiling shows breakpoint overhead too high or a GL3/imgui-style pipeline is needed: hook
`SwapBuffers` in `lwjgl64.dll` (IAT) and call the same Java helper or a Rust GL1.1 renderer linked against
`opengl32` (`windows` 0.58 `Win32_Graphics_OpenGL` feature also wraps wglGetProcAddress etc.).

---

## 9. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Per-frame JVMTI breakpoint overhead | Keep callback minimal; cache all IDs/jclasses; no allocations beyond JNI calls; measure FPS with/without `hooks=render`; fall back to Option C entry transform (same `OjbsRender.onFrame` API). |
| Helper exception kills/perturbs game loop | Wrap helper call in `exception_check` → `exception_clear`, log rate-limited, disable render hook after N failures; helper catches its own `Throwable` and disables drawing; never throw across breakpoint callback. |
| Signed-jar / default-package class loading | Use dedicated `ClassLoader` + named-package `ojbs.ingame.Boot` (verified probe); never add helper classes to system classpath or jar. |
| JNI local-ref overflow / GC | Delete local refs after every call; GetObjectClass results deleted; use GlobalRefs for cached jclasses; no object refs stored without GlobalRef. |
| GL state corruption (invisible vanilla GUI/HUD) | Push/pop matrices, restore `GL_COLOR`, matrix mode MODELVIEW, re-enable/disable states to vanilla's baseline; do text via `avn` between `glBegin/glEnd` blocks; restore blend/depth after drawing. |
| Waypoints behind camera / NaN | Guard `zv > 0.05`, finite coords, clamp/edge indicators; cap markers; check `fov` finite (70 default). |
| GUI scale mismatch (drag editor vs HUD) | Do all in-game UI in `ScaledResolution` units (`avr.a()/b()/e()`), same space `axu` uses (`l/m` = scaled dims); store module positions in scaled units; handle scale changes by re-resolving anchors. |
| Obtaining FOV | `bfk.a(FZ)F` private via JNI; fallback `mc.t.aI` (fov setting, default 70) if method lookup fails. |
| `ave`/`bfk`/`avo` class load order | Arm from `ClassPrepare` (already used); `bhc.a`/`ave.A()` null-guarded; `bfk`/`avo` constructed during `startGame()` before first frame; target `h()` only exists in `ave` (loaded early). |
| Java 8 vs 17 divergence | Helper compiled `--release 8`; test on both Zulu 17 and Mojang `jre-legacy`; avoid `MethodHandles`/module APIs; keep classfile transform path (major 50 StackMapTable) if/when used. |
| Lunar/OptiFine co-loaded agents also transform classes | Breakpoint path touches no bytecode; helper uses public/protected MC API only; if OptiFine changes `bfk`/`bhc` methods (it usually subclasses/replaces renderer), verify names on their classpath or fall back to Option A. |

---

## 10. Open items / not yet verified at runtime

- No live 1.8.9 window render test was run in this pass (no game launch); all class/member names are verified
  by `javap` and a compile probe against the real jars, and the class-loading mechanism is verified on Zulu 17.
- `bfk.a(FZ)F` call through JNI on a live `EntityRenderer` is untested (method exists private `(FZ)F`; JNI ignores
  `private`). `wn.bI()` eye height is verified as `public float bI()` but value 1.62 for the local player is from
  MC knowledge, not measured in-game here.
- Whether `ave.h()` breakpoint event overhead is acceptable at high FPS: measure in Phase 1.
- `jni_wrapper` direct `ByteBuffer` allocator for font atlas (`glTexImage2D`) not checked; needed only for the
  custom-font option.

---

## 11. Cargo offline crate inventory (relevant to GUI/render/winapi/gl/imgui)

Registry root: `C:\Users\jpzan\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\` and matching `cache`.
Full cached set is ~120 crate directories; what matters:

| Present | Version(s) | Notes |
|---|---|---|
| `windows` | 0.58.0 | Features include `Win32_Graphics_OpenGL` (ChoosePixelFormat, SwapBuffers, wglCreateContext, wglGetProcAddress, wglMakeCurrent etc. verified in source), `Win32_Graphics_Gdi`, `Win32_UI_WindowsAndMessaging`, `Win32_UI_Input_KeyboardAndMouse`, etc. |
| `windows-core`, `windows-implement`, `windows-interface`, `windows-result`, `windows-strings`, `windows-link` | 0.58.0 / 0.2.0 / 0.1.0 / 0.2.1 | Support crates for `windows 0.58`. |
| `windows-sys` | 0.61.2, 0.45.0 | Raw Win32 bindings. |
| `windows-targets`, `windows_*_{msvc,gnu,gnullvm}` | 0.42.2, 0.52.6 | Import libs for the `windows` crates. |
| `fontdue` | 0.9.5 | TTF rasterizer; used by `ojbs-hud`; usable for custom HUD font atlas. |
| `ttf-parser`, `core_maths`, `libm` | 0.25.1, 0.1.1, 0.2.16 | Font/parse transitive deps. |
| `jni` | 0.21.1 | Only if a crate wants the `jni` facade; agent currently uses `jvmti-bindings`'s own JNI wrapper. |
| `jni-sys` | 0.3.1, 0.4.1 (+ `jni-sys-macros` 0.4.1) | Raw JNI types. |
| `jvmti-bindings` | 3.0.2 | Agent's JVMTI/JNI wrapper; source has `define_class_cstr`, `system_class_loader`, `new_object`, `call_static_void_method`, etc. |
| `serde`, `serde_json`, `serde_core`, `serde_derive`, `itoa`, `zmij` | 1.0.230 / 1.0.157 / ... | State/config JSON already used. |
| `base64` | 0.22.1 | Already used by accounts/Apollo. |
| `thiserror`, `log`, `once_cell`, `smallvec`, `uuid`, `bytes`, `memchr` | current cached versions | General helpers. |
| `ureq`, `rustls`, `ring`, `url`, `flate2`, `walkdir`, `winapi-util` | cached | Networking/IO, unrelated to rendering. |
| `cesu8`, `combine`, `getrandom`, `hashbrown`, `foldhash`, `allocator-api2`, `zeroize`, `subtle`, `untrusted`, `webpki-roots`, ICU crates, `syn`, `quote`, `proc-macro2`, `cc`, `shlex`, `find-msvc-tools`, `cfg-if`, `libm`, `crc32fast`, `miniz_oxide`, `adler2`, `simd-adler32`, `zlib-rs`, `percent-encoding`, `form_urlencoded`, `idna`, `idna_adapter`, `litemap`, `tinystr`, `writeable`, `zerofrom`, `zerovec`, `yoke`, `zerotrie`, `potential_utf`, `utf8_iter`, `displaydoc`, `stable_deref_trait`, `synstructure`, `unicode-ident`, `getrandom`, `shlex` | cached | Transitive/tooling. |

**Not cached (cannot add offline):** `egui`, `eframe`, `egui-winit`, `egui-glow`, `winit`, `glow`, `gl`, `glutin`,
`imgui`, `imgui-sys`, `imgui-winit-support`, `skia-safe`, `softbuffer`, `ab_glyph`, `rusttype`, `directx`, `detour`,
`ilhook`, `minhook`, `libloading`, `opengl32` bindings crate. Implication: no third-party in-game UI toolkit or
native GL loader crate can be added without network; LWJGL2 via JNI (Option B) or direct `opengl32` FFI linked
from the Windows SDK (`#[link(name = "opengl32")]`, or `windows 0.58`'s `Win32_Graphics_OpenGL`) are the offline paths.

---

## 12. Quick reference — probe artifacts

- `%TEMP%\ojbs-render-research\*.txt` — raw `javap -p` / `javap -p -c` dumps (`ave`, `bfk`, `bhc`, `biu`, `bfl`,
  `axu`, `avp`, `avh`, `avb`, `avo`, `avr`, `avn`, `avs`, `biu`, `biv`, `bjo`, `bln`, `axu`, `pk`, `bfr`, ...).
- `%TEMP%\ojbs-render-research\probe\Probe.java` + `out2\Probe.class` — default-package compile probe; compiled
  clean with `javac --release 8` against the real 1.8.9 jar + lwjgl 2.9.4.
- `%TEMP%\ojbs-render-research\loader\` — `ojbs.loader.Loader` + default-package `Helper`; run on Zulu 17 with the
  signed 1.8.9 jar on the classpath: separate `ClassLoader.defineClass` loads the helper and resolves `ave`/`GL11`.
- LWJGL jar: `C:\Users\jpzan\AppData\Roaming\.minecraft\libraries\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar`.
