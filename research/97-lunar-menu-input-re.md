# 97 - Lunar mod-menu input / interaction model

Read-only research. One new file only; `crates/`, `java/` and existing `research/*.md` untouched.
Scratch: `%TEMP%\swarm\menuinput\` (Vineflower output `vf`..`vf12`).

Sources:

- Readable Reversal tree `%TEMP%\swarm\web\Lunar-Client-Reversal\src` - `com/moonsworth/lunar/client/ui/**`
  (widget, menu, hud), `com/moonsworth/lunar/bridge/**`, and vanilla `net/minecraft/client/gui/GuiScreen.java`.
- Installed jar classes `%TEMP%\lunar-re` decompiled with
  `java -jar %TEMP%\lunar-tools\vineflower.jar` on JDK 21
  (`C:\Users\jpzan\tools\jdk-21.0.12.1+1`).
- Prior docs: 42 (mod menu), 52 (menu geometry/loader), 64 (pixels spike), 65 (chat), 87 (keybinds), 96 (render bridge).

Tags: **[LOCAL]** = read from the artifact in this session; **[INFERRED]** = deduced from bytecode
shape or call sites, not observed running.

---

## 1. Verdict

Lunar has **no drag event and no focus manager**. Input is a small event surface (press, click,
release, wheel, keyTyped) fanned out over a flat widget list, plus **frame-polled button state**
for every drag (sliders, colour picker, scrollbar thumbs, card reorder, HUD editor, panel moves).
Text editing lives in one class (`MenuButtonWidget`) that owns its own cursor, selection, scroll
offset, focus flag and blink counter. ESC is a cancellable screen event: it closes the screen only
when no widget reports `isEditing()`.

That model is what our menu must reproduce. Our current `OjbsScreen` is event-driven
(`mouseClickMove` for drags, single-phase clicks, fixed wheel steps, append-only text), so it is
structurally different from Lunar even where the pixels match.

---

## 2. Coordinate and scaling model

Three coordinate spaces, all wrappers around one scalar pair:

`hwlvbzukbwyzzc<T>` (`%TEMP%\swarm\menuinput\vf4\hwlvbzukbwyzzc.java`) stores raw `double`s and a
per-space scale:

```java
protected final double pzjhotwvnyqwho;   // raw x
protected final double akxyzzpmyytuqz;   // raw y
public double skxthusxbgyucf() { return this.pzjhotwvnyqwho / this.houoogkhqnodmq(); } // x
public double mzumvmagzfbsnq() { return this.akxyzzpmyytuqz / this.houoogkhqnodmq(); } // y
```

| Inner space | Type | `houoogkhqnodmq()` | Meaning |
|---|---|---|---|
| `xwaedvoezzaokd` | neutral | `1.0` | raw screen pixels |
| `jwrfjzbrxnwvrj` | GUI event | `dvrqlycmoiurbq.gutqvdtfsijoux() / dvrqlycmoiurbq.jijosnuxuhstuu()` | Lunar logical pixels |
| `seyehkvefyjkep` | mouse, implements `mzrgplpociobhm` | `qpasbndpcabich.qdagdgfxzijzhk() / dvrqlycmoiurbq.jijosnuxuhstuu()` | vanilla GUI pixels |
| `ahaawxrxgnocgw` | render | `pywhaiattuocdp().getAsDouble() / jijosnuxuhstuu()` | UI scale |
| `ywejlsakcyvtoo` | resolution | `1.0 / jijosnuxuhstuu()` | screen size |

`dvrqlycmoiurbq` (`vf5`):

- `jijosnuxuhstuu()` = `displayHeight / logicalHeight` (Windows DPI ratio, >= 1) **[LOCAL]**
- `gutqvdtfsijoux()` = `scaleFactor * getScale()` (vanilla GUI scale x Lunar UI scale) **[LOCAL]**
- `getScale()` is Lunar's own UI-scale setting.

`qpasbndpcabich` (`vf5`) is the resolution: physical `width/height`, `scaledWidth/scaledHeight`,
and `scaleFactor` (`qdagdgfxzijzhk()`).

The GuiScreen adapter receives vanilla GUI-pixel coordinates and wraps them:

```java
// yymypbqnkqzdbp
public void mouseClicked(int var1, int var2, int var3) {
   this.whowxsqyvbxytr.hevvrzlzoodiky(new seyehkvefyjkep(var1, var2), var3);
}
public void handleMouseInput() {
   super.handleMouseInput();
   int var1 = Mouse.getEventX() * this.width / this.mc.displayWidth;
   int var2 = this.height - Mouse.getEventY() * this.height / this.mc.displayHeight - 1;
   this.whowxsqyvbxytr.njsmnwasucjiom(Mouse.getEventDWheel(), new seyehkvefyjkep(var1, var2));
}
```

Live cursor for widgets that need it outside an event (`MousePosition.method1()`): on 1.8.9
`(Mouse.getX(), logicalHeight - Mouse.getY())`, otherwise `(Mouse.getX(), Mouse.getY())`
(bottom-left to top-left conversion) **[LOCAL]**.

**Our implementation should:** never pre-multiply coordinates before handing them to Lunar. Pass
the exact `mouseX, mouseY` that vanilla `GuiScreen` receives plus `displayWidth/displayHeight` and
let `seyehkvefyjkep`/`jwrfjzbrxnwvrj` normalise. If we port the model into `OjbsScreen`, keep the
same three spaces and the same `displayHeight / logicalHeight` DPI divisor.

---

## 3. Screen-level lifecycle

### 3.1 The three layers

1. `yymypbqnkqzdbp extends GuiScreen implements dzjznukuyxfrkr` - the 1.8.9 adapter
   (`%TEMP%\swarm\menuinput\vf\yymypbqnkqzdbp.java`).
2. `viyeftxhtqjajc` - the Lunar screen interface (`vf2\viyeftxhtqjajc.java`).
3. `zgwgfzqpddrsea` - Lunar's screen base implementing it (`vf2\zgwgfzqpddrsea.java`);
   `sexwudjluyhhpl` is the mod-menu host, `FeatureSettingsScreen` extends `LcuiScreen`
   (readable-tree name of the same base).

### 3.2 Exact GuiScreen adapter

| Vanilla / platform | Adapter body | Lunar target |
|---|---|---|
| `drawScreen(x,y,partial)` | `whowxsqyvbxytr.wytnfgrptmmvdc(new xtdubqtyfagkfe(povizmdrmipxwd.rrpxrsflakandh()), new seyehkvefyjkep(x,y), partial)` | `zgwgfzqpddrsea.wytnfgrptmmvdc` |
| `setWorldAndResolution(mc,w,h)` | `super` then `whowxsqyvbxytr.yysejbesprntim((kewlwgzrxblseh)mc, new seyehkvefyjkep(w,h))` | `zgwgfzqpddrsea.yysejbesprntim` |
| `updateScreen()` | `whowxsqyvbxytr.updateScreen()` | `zgwgfzqpddrsea.updateScreen` |
| `mouseClicked(x,y,b)` | `whowxsqyvbxytr.hevvrzlzoodiky(new seyehkvefyjkep(x,y), b)` | `zgwgfzqpddrsea.hevvrzlzoodiky` |
| `mouseReleased(x,y,b)` | `whowxsqyvbxytr.stpxspcvdgpofk(new seyehkvefyjkep(x,y), b)` | `zgwgfzqpddrsea.stpxspcvdgpofk` |
| `mouseClickMove(...)` | `this.mouseClickMove(...)` only - **not forwarded** | - |
| `keyTyped(c,k)` | ESC gate (§3.6), then `whowxsqyvbxytr.fvvafqncuuyyza(c, jregnsrewsbpfw.sbybucostqdwgy(k))` | `zgwgfzqpddrsea.fvvafqncuuyyza` |
| `handleMouseInput()` | `super`, then wheel + scaled mouse to `njsmnwasucjiom` | `zgwgfzqpddrsea.njsmnwasucjiom` |
| `onGuiClosed()` | `whowxsqyvbxytr.onGuiClosed()` | `zgwgfzqpddrsea.onGuiClosed` |
| `doesGuiPauseGame()` | delegated | `zgwgfzqpddrsea` returns `true` |
| `bridge$hasTextFieldFocused()` | `screen instanceof zgwgfzqpddrsea && dwggilfigqynlw()` | any child `isEditing()` |
| `bridge$close()` | `whowxsqyvbxytr.onGuiClosed()` | same |

`bridge$keyTyped(char,keyCode,scanCode,modifiers,isRepeat)` drops everything except
`(char,keyCode)`; `bridge$keyReleased`/`bridge$charTyped` are newer-version defaults and are not
implemented by the 1.8.9 adapter **[LOCAL]**.

### 3.3 Display, init, resize

`setWorldAndResolution` is the only init path:

```java
// zgwgfzqpddrsea.yysejbesprntim
this.width = (int) var2.skxthusxbgyucf();
this.height = (int) var2.mzumvmagzfbsnq();
if (!ailitlljkntvfu.plqgrxyvlfiovd()) dvrqlycmoiurbq.tcedmzyafwpokk(); // refresh resolution
float var3 = dvrqlycmoiurbq.getScale();
this.trvldgnfgpcsgw = (float)(dvrqlycmoiurbq.jilskpldzgnnuu().dnilcivniimlsq() / var3);
this.ylelyzavgcmfdk = (float)(dvrqlycmoiurbq.jilskpldzgnnuu().akiorblhdyrcty() / var3);
this.initGui();
```

`initGui()` calls `init()`, which only re-lays-out the existing widget list. The list itself is
built once at construction (`CopyOnWriteArrayList<>(this.vgavctkjatlxmv())` ->
`xjmcpodcmcqnze()`), so **resize keeps widget instances and their focus/cursor state** and only
re-runs layout **[LOCAL]**.

### 3.4 Render and hover

`wytnfgrptmmvdc`: pushes a scale pose (`var1.scale(scale, scale, scale)`), calls the page render,
then for each laid-out, visible widget draws it with

```java
boolean var17 = this.ldkoxfvjvzotzc(var9, var5);   // topmost at mouse?
var9.wfvqqugcswpwpd(var1, var5, var17);
if (var17 && var9.imxybwtqdgljij(var5)) {
   var15 = var9;                                  // hovered widget for tooltip
}
```

Z-order hit ownership is reverse-list: the last widget whose hit test succeeds wins
(`ldkoxfvjvzotzc`, same shape as `LcuiScreen.method16` and `WidgetContainer.method6`). Tooltip is
rendered for the hovered widget after the list.

### 3.5 Mouse dispatch - three phases

`hevvrzlzoodiky(pos, button)`:

1. **Press broadcast** to every laid-out widget, no hit test:
   `for (w : list) if (w.jcnpawgbrkdhpp()) w.vtrbfxxcdbitmd(pos, button);`
2. **Click**, topmost hit only:
   `if (w.jcnpawgbrkdhpp() && w.imxybwtqdgljij(pos) && ldkoxfvjvzotzc(w,pos) && w.civhephjkkjtdy(pos,button)) { play sound; return; }`
3. Fall through to the page's `kslxwdgpttripu(pos, button)`.

`stpxspcvdgpofk(pos, button)` (release) only calls the topmost hit widget's
`msyktlnfelmavh(pos, button)`; there is no release broadcast.

[INFERRED] The press broadcast is how click-outside unfocuses a text field: every text field sees
the press and clears its own focus, then the hit widget's click re-focuses if the click was inside
it. (The phase mapping is [LOCAL]; which of `MenuButtonWidget`'s two handler lambdas is the press
one is the inferred part.)

### 3.6 Keyboard, ESC and key repeat

`fvvafqncuuyyza(c, key)` broadcasts keyTyped to every laid-out widget (no focus test); widgets
ignore it unless they own focus/capture:

```java
for (jukwqtmphkkkou var4 : this.mcghabcnadxkzb)
   if (var4.jcnpawgbrkdhpp()) var4.fvvafqncuuyyza(var1, var2);
```

The ESC gate runs in the adapter **before** the Lunar screen sees the key:

```java
// yymypbqnkqzdbp.keyTyped
if (var2 == 1) {
   kndynztiajaorl var3 = eventBus.reddmqzvdobatb(kndynztiajaorl.class, () -> new kndynztiajaorl(screen));
   if ((var3 == null || !var3.isCancelled()) && screen.shouldCloseOnEsc())
      super.keyTyped(var1, var2);          // vanilla closes the screen
} else {
   super.keyTyped(var1, var2);
}
screen.fvvafqncuuyyza(var1, KeyCodeFromLwjgl(var2));  // always forwarded
```

`kndynztiajaorl` is cancelled by `icletnwlgsjcec.ubzddxjfnwwmxu` when any widget in the screen is
`wtfcqomvgtalgw` and `isEditing()`:

```java
private boolean vhjcagwwyevobm(zgwgfzqpddrsea s) {
   return s.jrrapfutpbddnl().stream().filter(w -> w instanceof wtfcqomvgtalgw)
      .anyMatch(w -> ((wtfcqomvgtalgw) w).isEditing());
}
```

So: **editing widget -> ESC does not close; ESC reaches the widget and unfocuses it. Nothing
editing -> screen closes immediately and the key is still forwarded afterwards** **[LOCAL]**.

Key repeat is not implemented by Lunar. The mods page turns Minecraft's repeat events on during
render and off on close:

```java
// rdlpmogbrpgzma render -> fahpcbegjwhcpj.uzgmdvedemlzrd().sqrmsirxjaugxx(true);
// rdlpmogbrpgzma close  -> ...sqrmsirxjaugxx(false);
// fjhwqdwpadgqzi close  -> ...sqrmsirxjaugxx(false);
```

`sqrmsirxjaugxx` is `Keyboard.enableRepeatEvents` (`vf6\jregnsrewsbpfw.java`), so held keys
repeat into `keyTyped` exactly as the OS repeats them; `isRepeat` is discarded.

### 3.7 Wheel

`njsmnwasucjiom(wheel, pos)` calls the page's `eanbnholrrdvzl(wheel,pos)` then broadcasts
`jfxcotaauqpqzo(wheel)` to every laid-out widget. Each container accumulates and consumes:

```java
// DropdownWidget.method5(int)
} else if (var1 != 0 && this.field24 && this.field19 >= this.height) {
   this.field17 += var1 / 3.0F;      // delta accumulator
   return true;
}
// ... next frame
double var4 = Math.round(this.field17 / 5.0);
this.field17 -= var4;
if (this.field17 != 0.0) this.field18 = (float)(this.field18 + var4);  // pixel offset
```

One notch (120) = 40 px, quantised in 5 px steps, clamped to `[-content+height, 0]`. There is no
kinetic/inertial scrolling.

### 3.8 update / close / pause

- `updateScreen()` -> `update()` plus every widget `update()` once per tick. This is where the
  text cursor blink counter and slider smoothing advance.
- `onGuiClosed()` -> page `close()` then every widget `close()`.
- `doesGuiPauseGame()` = true; `shouldCloseOnEsc()` = true by default; `mjvqzernianxrv()` returns
  the debug screen name (`"LCUI " + language path`).
- `cyrzxugmgwnsjk()` returns false for the base; the keybind dispatcher uses it to suppress
  movement binds and unpress keys while a Lunar screen owns input.

---

## 4. Widget contract

`jukwqtmphkkkou` (`vf3`) is the interface; `acxpejxooarfcg` (`vf10`) is the base implementation.

| Interface method | Base field | Semantics |
|---|---|---|
| `imxybwtqdgljij(pos)` | - | hit test, strict `>`/`<`, offset by `oqkcsuridixasw/ajboqbxssamftv` |
| `wfvqqugcswpwpd(ctx,pos,hover)` | - | render |
| `fvvafqncuuyyza(c,key)` | - | keyTyped |
| `jfxcotaauqpqzo(int)` | - | wheel, boolean consumed |
| `vtrbfxxcdbitmd(pos,btn)` | `jrrmggoxydwvdi` (set `ejlecfobudeaip`) | **press** (broadcast) |
| `civhephjkkjtdy(pos,btn)` | `imkdkshfbkwrzo` (set `syylqlutawtyoq`) | **click** (targeted) |
| `msyktlnfelmavh(pos,btn)` | `vuagpygorefaxn` (set `eobckgwbckyhtg`) | **release** (targeted) |
| `muoemhyeumymon(ctx,pos,hover)` | - | tooltip render (not drag) |
| `pztvnmxqzijtum` / `jvzmqmosnepvhm` | - | tag icon |
| `jcnpawgbrkdhpp()` | `hucosfdcnxztqi` | laid out/initialised flag |
| `dpmbmfqbifbvbw()` | `rxkjxsfvhlhpxr` | enabled supplier |
| `pdtascpqsxosir(x,y,w,h)` | - | set bounds |

There is **no drag callback** anywhere in the interface. Every drag in the client is a render-loop
poll of `Bridge.method20().method1(0)` (`Mouse.isButtonDown(0)`) against the live mouse position.

Hover is computed twice: the screen passes `hover` for z-order, and each widget's own
`imxybwtqdgljij(pos)` decides its visual state. Widgets request a cursor
(`CursorManager.Type`: `HIDDEN, CROSSHAIR, IBEAM, HAND, HRESIZE, VRESIZE` with hotspots
`(0,0) (12,12) (3,8) (8,22) (11,4) (4,11)`); `CursorManager.tick()` applies the lowest-ordinal
request once per frame and clears the request.

Nested containers (`WidgetContainer`, `WidgetPanel`) repeat the same three phases on their own
children and on an `AttachedPanel` (dropdown popup) that is drawn on top and dismissed when the
mouse leaves it.

---

## 5. Widget-by-widget

### 5.1 Tabs, chips, labels, buttons

- `EditableLabelWidget` (tab/chip/button label): click handler sets the active tab via the callback
  in `ModMenuWidget`; render uses `active || (hover && hit)` for text colour. No keyboard
  activation, no focus ring, no tab traversal **[LOCAL]**.
- `ModMenuWidget` keeps `field16` (tab list) and `field23` (active page); clicking a tab calls
  `method2(page)` and `method3(index)`; the close `X` (`field25`, 16x16 at `x+w-24, y+8`) calls
  `bridge$displayScreen(field29.method12())` - restore the previous screen, not `close()`.
- Category chips in the mods page are single-select; sort icon left click = next, right click =
  previous (doc 52 §3.3).
- Buttons/toggles only have click handlers; disabled state is a supplier checked before the
  handler runs (`acxpejxooarfcg.rxkjxsfvhlhpxr`).

### 5.2 Toggles

`ToggleButtonWidget`: no key handling; click handler flips the option; hover drives a 125 ms fade
and the tooltip. Option rows (`OptionWidget` subclasses) expose `isHidden()` and are skipped in
layout/render/input when hidden.

### 5.3 Sliders (`NumberSliderWidget`, doc 52 §3.9)

Drag is armed on click and polled while the left button is down:

```java
// ctor: this.method4((m, b) -> { this.field21 = true; return true; });
public boolean method15() { return Bridge.method20().method1(0) && this.field21; }
// render:
if (!var4) this.field21 = false;
else {
   float var8 = var2.method12() - this.x - var5;   // pad
   float var9 = var8 / this.method10();            // track width
   double var10 = 0.01;
   if (var9 <= 0.01) var12 = min;
   else if (var9 >= 0.99) var12 = max;
   else {
      var12 = min + var9 * (max - min);
      if (Bridge.method18().method1(KEY_LSHIFT) || Bridge.method18().method1(KEY_RSHIFT)) {
         double var13 = Math.log10(max - min) + 0.001;
         if (var13 < 0) var13 = 0;
         var10 = Math.pow(10, (int)var13) / 10.0;
      }
   }
   this.field22.method10(this.field23.method5(Math.round(var12 / var10) * var10));
}
```

- end snaps at <= 0.01 / >= 0.99, otherwise linear interpolation;
- Shift precision step = `10^floor(log10(range))/10` (range 1 -> 0.1, 10 -> 1, 100 -> 10);
- display value interpolates 500 ms then 250 ms (`ColorAnimation`);
- slider has no keyboard handling at all (`method4(char,KeyCode)` empty).

### 5.4 Dropdowns (`DropdownWidget`, `EnumDropdownWidget`)

- Click arms the scrollbar thumb when the click is inside the 4 px track.
- While held, thumb position = `(mouseY - y - thumb/2) / (height - thumb)` clamped 0..1, content
  offset = `-t * (content - height)`.
- Wheel accumulates `delta / 3`, applied in 5 px steps (§3.7).
- Opening/closing a dropdown is handled by the owning list (`WidgetPanel.field18` attached panel);
  an outside press clears it.

### 5.5 Scroll containers

- `ScrollListWidget`: 4 px scrollbar at `x+w-6`; wheel forwarded to the dropdown; thumb
  `max(min(h*h/content, h), min(16, h/2))`; dragging the thumb jumps proportionally; rows outside
  the viewport are clipped by scissor but still laid out.
- Mods list (`rdlpmogbrpgzma`): same dropdown scrollbar at `x+w-6, y+20, 4, h-20`; wheel goes to
  it; while card-dragging near top/bottom edges it auto-scrolls by 10 px per frame.
- Search grid (`ModSearchWidget`): same scrollbar and the same 350 ms hold-to-drag rule.

No kinetic/inertial scrolling in any container read (the only motion is the 5 px wheel quantiser
and edge auto-scroll while dragging).

### 5.6 Text fields (`MenuButtonWidget`) - cursor, selection, clipboard

One class for search, option search, command, hex and profile rename fields.

State: `text`, `field20` max length (default 256), `field21` cursor, `field22` selection anchor,
`field23` first visible char, `field24` blink counter, `field31` focused/editing, `field29`
password (`*`), `field30` formatter, `field33` onEnter, `field35` icon.

Key handling (`method13(char, KeyCode)`), exact behaviours:

| Key | Behaviour |
|---|---|
| `Ctrl+A` / `\u0001` | select all (`field22=0, field21=len`) |
| `Ctrl+C` / `\u0003` | copy selection to `SystemClipboardBridge` |
| `Ctrl+V` / `\u0016` | paste through the formatter, bounded by max length |
| `Ctrl+X` / `\u0018` | cut selection |
| `Backspace` | delete char; `Ctrl+Backspace` deletes previous word |
| `Delete` | delete forward; `Ctrl+Delete` deletes next word |
| `Home` / `End` | line start/end; with Shift moves the selection anchor |
| `Left` / `Right` | cursor; Shift extends selection; Ctrl jumps a word; Ctrl+Shift extends by word |
| `Enter` | runs `field33` |
| `Esc` | `method17(false)` (unfocus) is done before `method13` |

Any other printable char is appended through the formatter (`method3(String)`), which drops
control chars and enforces the max length. There is **no tab-complete** and no history in the mod
menu.

Cursor drawing:

```java
boolean var6 = this.field31 && this.field24 / 6 % 2 == 0 && var5;
...
if (var6) { draw cursor bar or "_" }
```

`field24` increments once per `update()` tick, so the blink is 6 ticks on / 6 off (300 ms each at
20 TPS). Focusing resets it to 0.

Selection is drawn as a blue quad (`-16776961`) between the anchor and cursor columns, clamped to
the field width. The visible window (`field23`) scrolls so the cursor stays inside
`method19()` (width minus padding/icon).

Click positioning: `mouseX - x - (4 if padded) - (12 if icon)` -> trim the visible substring ->
set cursor to `trimmed.length() + field23`. Clicking does not start a selection drag; selection is
keyboard-only **[LOCAL]**.

### 5.7 Colour picker (`ColorPickerOptionWidget`, doc 52 §3.8)

Expanded drags are polled with a was-down latch:

```java
boolean var20 = Bridge.method20().method1(0);
if (!this.field32 && var20 && var19) this.field33 = true;      // press inside SV square
if (this.field33) {
   var17 = clamp(var17, 0, 1); var18 = clamp(var18, 0, 1);
   this.option.OROIROOOOOORHCOHCOHCCRHOOOCOIC(var17);           // saturation
   this.option.HCRCHORRHRRIHICOIIHCHRRHCICCRI(var18);           // brightness
}
...
if (!var20) { this.field33 = this.field34 = this.field35 = false; }
this.field32 = var20;
```

- SV square `(x+118, y+14, 114, h-20)`: `u=(mouseX-svX)/(114-2)`, `v=1-(mouseY-svY)/(h-20-2)`.
- Hue column `(x+238, y+14, 9, h-20)`: `v=(mouseY-(y+15))/(h-22)`.
- Alpha column `(x+252, ...)` only when the option supports alpha:
  `a=1-(mouseY-(y+15))/(h-22)`.
- On release after any drag, the resulting colour is pushed into the recent deque (cap 6).
- Hex field is the shared text field with max length 8, `[^0-9A-F]` stripped, uppercased,
  zero-padded, alpha forced to `FF` when unsupported.

### 5.8 Keybind capture (`KeybindCaptureWidget`, also doc 87 §3.3)

- Click the chip toggles armed (`field17`), text becomes `?`; click again disarms.
- While armed:
  - `Esc` -> `KEY_NONE`;
  - left click -> `KEY_NONE`;
  - mouse buttons 2..5 -> `KeyCode.valueOf("KEY_MOUSE" + (button + 1))`;
  - `keyTyped` builds `new KeyCombo(alt, shift, ctrl, key)` from live `Bridge.method18().method1(...)`
    state, ignoring a lone `LSHIFT/LCONTROL/LMENU`;
  - a lone modifier is remembered in `field18` and applied from `update()` once the key is no
    longer held (`if (field18 != null && field17 && !method5(field18))`). This is the only
    "key release" path in 1.8.9, because there is no keyReleased event.

### 5.9 Mod cards and drag reorder (`rdlpmogbrpgzma`)

- Click handler records the card under the mouse (`jnwqxhsklukofa`) and the press time
  (`mjcocqfqzjlxpv`), plus grab offsets `cardPos - mouse`.
- In render, after **350 ms** held, the card becomes dragged (`eoekuzuuityvxq`) and follows the
  mouse clamped to the panel; crossing another card swaps `panelIndex` live and saves `mods.json`.
- Release commits the order.
- Type-to-search: `fvvafqncuuyyza` - if the search field is focused and ESC, clear + unfocus and
  return; otherwise forward; if it was not focused, focus it and forward the same char.
- Search results grid uses the same 350 ms rule with a different card size.

### 5.10 Profile rail (`ModMenuWidget`)

Rows are laid out at `y+43`, pitch 16, height 14, full 105 width. Each row is a text-field-like
clickable with a pencil hitbox `x+95..x+104` inside the row. Clicking the pencil opens the profile
editor; clicking elsewhere switches the active profile and re-inits the screen. **There is no drag
on the profile rail** - the task brief's "profile rail drag" does not exist in this build
**[LOCAL]**. Footer buttons (`editHudLayout`, `saveNewProfile`, `profileSharingMenu`,
`importProfile`) are plain click targets.

### 5.11 HUD editor (`HudEditorOverlay`, doc 52 §4)

- Click handler (`method3(pos, button)`) records pressed element/offsets; render polls the button and moves.
- Scale handle drag: `HudEditor.Data3` stores the element centre and per-axis delta
  `(corner - centre) / scale`; scale = `max((mouseX-cx)/dx, (mouseY-cy)/dy)`, rounded to **0.01**,
  clamped to the element min/max.
- `Ctrl+LMB` toggles multi-select; group drag moves every selected element.
- Arrow nudge is frame-polled from `Bridge.method18().method1(KEY_*)`: first **10 frames ignored**,
  then 1 unit/frame, after **20 frames doubled**.
- RMB press/release within **250 ms** resets offsets to the nearest anchor (Shift skips it).
- Undo entries are grouped by timestamp stepId, cap **50**; `Ctrl+Z` / `Ctrl+Y` / `Ctrl+X`.
- Hit test is reverse z-order with 8 px padding; hover draws an outline and two 8x8 handles
  (gear = settings, X = hide).

---

## 6. Keyboard model summary

| Concern | Lunar behaviour |
|---|---|
| Event source | vanilla `handleKeyboardInput` -> adapter `keyTyped(char, lwjglCode)` -> `KeyCode` enum |
| Key identity | `KeyCode` enum stores Windows VK values; `jregnsrewsbpfw.qqjwavhjcqvtvu` maps Lunar KeyCode -> LWJGL code, `sbybucostqdwgy(int)` maps LWJGL -> KeyCode |
| Mouse keys | `KEY_MOUSE1..16`; `fromMouseButton(n)` -> `KEY_MOUSE(n+1)`; 1.8.9 mouse pseudo-codes are `-100 + button` |
| Repeat | `Keyboard.enableRepeatEvents(true)` while the mods page is open; OS repeat forwarded as more keyTyped events |
| Modifiers | live polls: `LcuiScreen.isCtrlKeyDown/isShiftKeyDown`, `Bridge.method18().method1(KEY_LMENU/RMENU)` |
| Focus traversal | **none** - no Tab/Shift+Tab cycle, no focus ring |
| Tab-complete | **none** in the mod menu (chat has it separately, doc 65) |
| Global shortcuts | mod-menu keybind opens the screen (doc 87); ESC close (with edit gate); Ctrl+A/C/V/X; type-to-search in mods; HUD Ctrl+Z/Y/X and arrows |

---

## 7. What the bridge/platform must provide

Minimum input surface for the Lunar menu to behave exactly:

1. `bridge$drawScreen(ctx, mouseX, mouseY, partialTicks)` every frame with current cursor.
2. `bridge$setWorldAndResolution(width, height)` on display and on resize (re-runs initGui).
3. `bridge$mouseClicked/Released(x, y, button)` in vanilla GUI pixels; **no drag is needed**.
4. `bridge$handleMouseInput` path for wheel (or `bridge$mouseScrolled` only on versions that
   implement it - on 1.8.9 the default throws, so vanilla `handleMouseInput` must be used).
5. `bridge$keyTyped(char, keyCode, scanCode, modifiers, isRepeat)` - only char + keyCode used.
6. `bridge$isShiftKeyDown`, `bridge$isCtrlKeyDown`, and `Bridge.method18().method1(KeyCode)`
   (`Keyboard.isKeyDown`), `Bridge.method20().method1(button)` (`Mouse.isButtonDown`),
   `getX/getY`.
7. Clipboard bridge (`Bridge.method47()` -> `GuiScreen.getClipboardString/setClipboardString`).
8. Cursor bridge (`MouseHelperBridge.method3/4/5`) for `CursorManager`.
9. `bridge$hasTextFieldFocused` and a cancellable ESC event before vanilla closes the screen.

Version gates to respect: `bridge$keyReleased`, `bridge$charTyped`, `bridge$added/removed` are
`min = 1835204614`; `bridge$mouseScrolled`'s default is `max = 1835204613` (throws on 1.8.9).

---

## 8. Our implementation

### 8.1 `java/ojbs-helper/src/ojbs/ingame/Boot.java`

| Line | Current | Problem | Our implementation should |
|---|---|---|---|
| 841-845 | `wrapLunarScreen` then `bridge$displayScreen(shown)` then `screenClass.getMethod("init")` | `bridge$displayScreen` already calls `setWorldAndResolution` -> `initGui()` -> `init()`; the extra `init()` lays out twice and can reset transient state | drop the extra `init()` call (or make it idempotent); the wrapper owns lifecycle |
| 864-881 | `afasfiixlowaxu(screen)` | correct wrapper for 1.8.9 | keep; the wrapper is what receives every mouse/key event |
| 804-855 | no `allowUserInput` / repeat handling | Lunar's page toggles repeat itself on render, so nothing needed; do not set `allowUserInput` | keep default; never synthesise wheel through `bridge$mouseScrolled` on 1.8.9 |
| 945-965 | native raw input (`registerRawInput`, `rawDX/rawDY`) | Lunar menu reads LWJGL `Mouse`/`Keyboard`, not raw deltas; enabling raw input while the menu is open would desync the cursor from what the menu sees | ensure raw input stays off (or is restored) while a Lunar `GuiScreen` is displayed |
| - | no hook on `mouseClickMove` | adapter deliberately does not forward drags; nothing to add | do not add a drag forward path |

### 8.2 `java/ojbs-helper/src/OjbsScreen.java`

Our screen is a vanilla `GuiScreen` with its own model:

| Concern | Ours (line) | Lunar | Our implementation should |
|---|---|---|---|
| Click | `a(int,int,int)` 11017 - single-phase | press broadcast + targeted click | split into press (all widgets) then click (topmost) |
| Release | `b(int,int,int)` 11530 | targeted release | keep, but route through the same topmost/z-order test |
| Drag | `a(int,int,int,long)` 11562 - event-driven via `mouseClickMove` | never receives drag; polls `Mouse.isButtonDown(0)` in render | poll the button in render/update for sliders, picker, scrollbar, HUD, cards; keep the event path only as a fallback |
| Wheel | `k()` 11603 - fixed `step = ±3` rows | `delta/3` accumulator, 5 px quantisation | accumulate and quantise; route to the hovered container only |
| Text | `textEditKey` 8742 - append/backspace, max 48 | cursor + anchor + scroll + Home/End/arrows + Ctrl word + clipboard + max 256 | port the `MenuButtonWidget` state machine (§5.6) |
| Repeat | never calls `enableRepeatEvents` | enabled while mods page open | call `Keyboard.enableRepeatEvents(true)` on open and `false` on close |
| Clipboard | none in text fields | `Ctrl+A/C/V/X` via clipboard bridge | add `getClipboardString`/`setClipboardString` handlers |
| ESC | per-widget branches | screen-level cancellable event, edit gate first | unfocus the editing widget first; close only when nothing is editing |
| Keybind | `capturingKey`, 200 ms modifier hold, string names | KeyCode enum, polled modifier release | align capture semantics with §5.8 (keep our string persistence at the edge) |
| Cursor | none | `CursorManager` IBEAM/HAND/etc. | at least request IBEAM over text fields and HAND over buttons if the helper can set cursors |
| Profile rail | click-only | click-only | no drag to add |
| HUD editor | event-driven drag | polled drag, 0.01 scale rounding, arrow ramp, 250 ms RMB reset, undo cap 50 | port the poll + ramp + rounding rules |
| Blink | no text cursor | `field24 / 6 % 2` per tick | same 6-tick blink |

### 8.3 Parity checklist

- [ ] press/click/release phases with z-order ownership
- [ ] polled drag for every draggable
- [ ] wheel accumulator and per-container consumption
- [ ] text field: cursor, selection, scroll window, clipboard, word jump, blink, max length
- [ ] key repeat toggle
- [ ] ESC edit gate (cancellable close)
- [ ] keybind capture with held-modifier release
- [ ] HUD editor: 0.01 scale rounding, arrow ramp (10/20 frames), 250 ms RMB reset, undo cap 50
- [ ] cursor feedback over text/buttons

---

## 9. Evidence index and limits

Scratch decompiles (all in `%TEMP%\swarm\menuinput\`): `vf\yymypbqnkqzdbp.java` (GuiScreen
adapter), `vf2\{viyeftxhtqjajc,dzjznukuyxfrkr,sexwudjluyhhpl,zgwgfzqpddrsea,kewlwgzrxblseh}.java`,
`vf3\{jukwqtmphkkkou,qpfgpgrqdtskzu,mzrgplpociobhm}.java`, `vf4\hwlvbzukbwyzzc.java`,
`vf5\{dvrqlycmoiurbq,qpasbndpcabich}.java`, `vf6\jregnsrewsbpfw.java`,
`vf9\{ryivuivwmkclpb,ugoswekobgqeod}.java`, `vf10\acxpejxooarfcg.java`,
`vf11\fahpcbegjwhcpj.java`, `vf12\hbwgcpbdbsaxut.java`.

Readable-tree inputs: `LcuiScreen.java`, `ScreenStack.java`, `CursorManager.java`,
`MousePosition.java`, `widget\{GuiWidget,WidgetContainer,SelectionContainer,WidgetPanel,
MenuButtonWidget,NumberSliderWidget,ScrollListWidget,DropdownWidget,ColorPickerOptionWidget,
KeybindCaptureWidget}.java`, `menu\{ModMenuWidget,ModListWidget,ModSearchWidget,FeatureSettingsScreen,
FeatureSettingsWidget,EditableLabelWidget}.java`, `hud\{HudEditor,HudEditorOverlay}.java`,
`framework/feature/markers/MarkerModel.java`, `bridge\{Bridge,Bridge7_8,Bridge_65,KeyCode,
MouseHelperBridge,KeyboardBridge}.java`, and vanilla `net/minecraft/client/gui/GuiScreen.java`.

Limits:

- No live session; every behavioural claim is bytecode/source reading.
- The readable tree's `methodN` names are decompiler-renumbered and are not stable identifiers;
  where they were ambiguous this doc uses the real obfuscated names from the decompiled jar.
- The platform implementation of `bridge$mouseScrolled` on 1.8.9 lives in the platform-mappings
  jar and was not decompiled; the version annotation is the evidence that 1.8.9 does not use it.
- Profile-rail drag was specifically searched and does not exist in this build.
