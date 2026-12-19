# 116 - Real Lunar HUD offscreen spike (element render path in the menu bridge)

Date: 2026-12-19. Read-only research against the installed Lunar 2.23.41 jars; scratch in
`%TEMP%\swarm\hud-real\`; the only repo artifact is this file.

Tags: **[LOCAL]** = observed running in this session (log, pixels, decompiled source);
**[INFERRED]** = reasoned from bytecode/call sites, not directly observed.

---

## 1. Verdict

**Yes - Lunar's real HUD element render path can be driven offscreen, and it draws
[LOCAL].** Four HUD modules were instantiated from `lunar.jar`, their real element objects
were pulled out of Lunar's own option registry, and their element bodies were rendered into
the same offscreen LWJGL 2 context the mod-menu spike (docs 64 / 96) proved out.

Output: `%TEMP%\swarm\hud-real\hud-real.png` (854x480, 7,463 bytes, dark clear
`0xFF1E1E28`).

| Metric | Result |
|---|---:|
| HUD modules constructed | 4 / 4 (`hadjrtjisvdgqk`, `wjmcbencrjuuwo`, `lihnjxamuuxrmj`, `qbktdjeawytlvh`) |
| Elements drawn | 4 / 4 |
| Non-background pixels | 5,798 / 409,920 |
| Unique colours | 587 |
| Per element (region readback) | FPS 1,008 - CPS 1,008 - COORDINATES 3,782 - KEYSTROKES 0 |
| Draw calls | fill=6 text=26 pose=146 dynamic=0 |
| Element text legible | **yes** - `FPS 123`, `CPS 123`, `X: 0`, `Y: 0`, `Z: 0`, `C: 0/0`, biome row, at native size |

The visible result is Lunar's own FPS panel, CPS panel and the multi-line coordinates panel
(61x62 px) with the real panel background, border, text colour and anchor maths. Text is
rendered by the spike's AWT fallback font, not Minecraft's font; see section 6.

---

## 2. Reproduction

Scratch directory `%TEMP%\swarm\hud-real\`:

```
src\HudPixels.java      copy of the menu-bridge MenuPixels harness (class renamed), HUD driver appended
src\org\junit\Harness.java   unchanged launcher (JUnit stack frame so Lunar's Ref runs in test mode)
run.ps1                 menu-bridge runner pointed at hud-real with -Dhud.real=true
dec\                    CFR output for the HUD classes read this pass
run1..run9.log          the iteration ladder
hud-real.png            final capture
```

Run:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:TEMP\swarm\hud-real\run.ps1"
```

Classpath is the same set as doc 96: Lunar jars (`lunar.jar`, `genesis-...-all.jar`,
`common-...-all-nomappings.jar`, `lunar-lang.jar`), the 1.8.9 jar, LWJGL 2, JOML, fastutil,
Guava, Gson, authlib, Netty, log4j. Compiled with `javac --release 8` on JDK 21.

---

## 3. What was driven, and from where

### 3.1 The event and context classes [LOCAL]

Decompiled from `%TEMP%\lunar-re` with CFR:

| Class | Role | Evidence |
|---|---|---|
| `com.moonsworth.lunar.client.bxsnzbdupcdlde.ivkaurthiagujx.nmqvdnitcdvjmw.getssrglmerver` | the post-2D-render bus event the HUD subscribes to | ctor `(povizmdrmipxwd, nizdlfnttqxnlg, hwlvbzukbwyzzc.jwrfjzbrxnwvrj)`; extends `kxjubzidqipprk` |
| `...nmqvdnitcdvjmw.kxjubzidqipprk` | event base: `burtwshscomway()` -> `nizdlfnttqxnlg`, `rrsnqfjplqhzuz()` -> mouse, `kujfwxnrukukhb()` -> `new xtdubqtyfagkfe(poviz)` | decompiled |
| `...tlvrtqfpxbycdb.autmcgsxualkju.ozjbauwgdiyvzb` | menu/platform drawing context over `jaulzgjknckmal` | `extends nizdlfnttqxnlg` |
| `...autmcgsxualkju.xtdubqtyfagkfe` | second context that delegates every draw to `povizmdrmipxwd` | `extends nizdlfnttqxnlg` |
| `...tlvrtqfpxbycdb.mmsgztdcwgslzo` | concrete legacy (1.8.9) `povizmdrmipxwd`; `isModern() == false` | protected `(float)` ctor; constructed successfully |
| `...szqtukmelnhzeu.bxnpicdzzudabz.fffhzjqphggrtu` | HUD element base; static `<clinit>` subscribes `kgbmejgwxxfzyq` to `getssrglmerver` and `getssrglmerver$zpqewlibzfbwdw` | decompiled |
| `...bxnpicdzzudabz.zrdnggrxntpeoa` | typed text HUD renderer (panel, border, lines) | decompiled |
| `...bxnpicdzzudabz.pvwphlfjzuztll` | 10-anchor enum, `PAD = 2.0` | decompiled |
| `...nfqkzzifmvsonp.ilsmdzftggkrtu.hadjrtjisvdgqk` | FPS module (`getId() == "FPS"`) | constructed |
| `...nfqkzzifmvsonp.synckasigeeemw.wjmcbencrjuuwo` | CPS module (`getId() == "CPS"`) | constructed |
| `...nfqkzzifmvsonp.ejoyfeojgbrsmp.lihnjxamuuxrmj` | COORDINATES module (`getId() == "COORDINATES"`) | constructed |
| `...nfqkzzifmvsonp.mcbprrhorsyjvs.qbktdjeawytlvh` | KEYSTROKES module | constructed |

Element lookup: `rryjgwqvmdohei#eabkrsiqksurjn(vcpaphjctnfutn.lkslfrrzcsmmci)` - each mod
registers its HUD element under the `hud_renderer` option key in its constructor, so the
element object is Lunar's, not a reimplementation. The FPS element is the anonymous
`zrdnggrxntpeoa$1` created by `zrdnggrxntpeoa.ddidnvlcwnezdy(...)`; the CPS/coordinates/
keystrokes elements are the modules' inner `...$msevhooihvhnsd`, `...$orihotrmwehchv`,
`...$qmatvbxqjphxha` classes.

### 3.2 The render sequence [LOCAL]

`fffhzjqphggrtu#weuzcolpbkacmn` is private static; the spike reproduces its body rather than
calling it:

```
pose.push()
pose.scale(element.getScale(), element.getScale(), 1)
element.jklzfigwwdloko(mouseRect)          // anchor origin + x/scale, y/scale
element.medjksdegoufvr(event, x, y, false) // the element's own draw body
pose.pop()
```

Not invoked: `ervtdafitiwape.gzevfshyczmaxf` (occlusion) and `ijesvhwlvbtksz` (chroma
declaration) from the same method, and the `kvmcavphcxdgtk` background/chroma option reads.
They are gating/decoration around the body, not the body.

Each element is rendered twice: a sizing pass at (10000,10000) so `medjksdegoufvr` computes
`width/height` (Lunar positions with the previous frame's size), then `jklzfigwwdloko` and
the real pass at the resolved anchor position. The sizing pass lands outside the viewport and
contributes no pixels.

---

## 4. Bridge services needed beyond the menu spike

The menu spike's services (renderer proxy, pose stack, texture manager/uploader, pipelines,
resource repo, main-thread queue) are unchanged. The HUD path adds these:

| # | Service | Why the menu did not need it | Spike implementation |
|---|---|---|---|
| 1 | `kewlwgzrxblseh#bridge$getFontRenderer()` -> real `eomtonnmmiwwjc` | The menu draws with Lunar's own font/atlas system | Proxy: `bridge$getStringWidth*` from AWT `SansSerif 9` `FontMetrics`, `xxvygdirkgnrnc() = 9`, `bridge$wrapLines` single line; draw methods are inert because text goes through the context |
| 2 | `jaulzgjknckmal#cqpilmunqpdhjt(eomtonnmmiwwjc, Component, int, int, int, boolean)` | Menu text uses `offzmztiswvfir` glyph quads, not the MC-font bridge | AWT texture quad via the existing `drawText`; component text extracted with `alfbkdksdiguac.getTextContent` / `content()` |
| 3 | A real `povizmdrmipxwd` for the event | The menu never builds a `getssrglmerver` | `mmsgztdcwgslzo` (legacy, `isModern=false`) via its protected `(float)` ctor; its `iruxwvimuputce` comes from `fahpcbegjwhcpj.fqmoembdbvkmrk()` (stubbed) |
| 4 | `getssrglmerver(poviz, ctx, mouse)` construction | - | `ctx = new ozjbauwgdiyvzb(glBridge)`, `mouse = new hwlvbzukbwyzzc$jwrfjzbrxnwvrj(300,200)` |
| 5 | `kewlwgzrxblseh#bridge$getWorld()` / `getPlayer()` non-null | The menu screens do not read the world | Stub instances, so the coordinates suppliers (`Ref.player().bridge$getPosX()`, `bridge$getBoundingBox().bridge$getMinY()`, ...) return numbers |
| 6 | Stub-call defaults for `String` | Menu widgets tolerate null labels | Stub proxies now return `""` for `String` returns (fixed the `Component.text(null)` NPE) |
| 7 | `kipwevwasurnyo` option factory + `qaxkadxnznyfib` option registry | Both are self-contained statics/instances; the HUD elements build dozens of options in constructors | Used as-is; no seeding |
| 8 | Child-mod wake-up | HUD child elements default `enabled=false` | `rryjgwqvmdohei#updateEnabled()` per child + force the `enabled` field for the demo |

`dvrqlycmoiurbq#getScale()` resolves to 1.0 offscreen: `sxkiuvpuvpkhzn#getScale` returns 1.0
when `dvrqlycmoiurbq.jilskpldzgnnuu() == null` (no display handle) [LOCAL, decompiled]. So
element scale = option / 1.0 = 1.0 and the anchor origin is `2 + x` (TOP_LEFT).

---

## 5. NPE ladder and fixes

In discovery order, all reproduced in `run1..run9.log`:

| # | Symptom | Missing platform data | Fix in the spike |
|---|---|---|---|
| 1 | `NullPointerException ... criahtmvtyfpbk.owqkgmvrbajbuv.irfgnxnpdjslmk.plqgrxyvlfiovd() because "<local4>" is null` at `mukylkpaszyqwa.track` | `Ref.client().mdoxufjtviegxs().ljjrqfmlllhuhw()` is null: the client config service registry is not bootstrapped offscreen (same class of blocker as doc 96 §6.1's mod manager) | Inject the element's cached text (`wufqtxqwacoxjx`) and typed renderer (`azvhehgjqtnoyv` via private static `itlrqbomlzddmc(String.class)`) after `axqoekpmypkney` fails |
| 2 | `NoSuchMethodException ... medjksdegoufvr(getssrglmerver,float,float,boolean)` | `getMethod` requires the declared parameter type; the method is declared with `kxjubzidqipprk` | Look the method up by name + parameter count across the class hierarchy, `setAccessible(true)` |
| 3 | `IllegalAccessException ... $orihotrmwehchv with modifiers "public"` | Inner element classes are package-private, so a public method is not accessible from the harness package | Same hierarchy walk with `setAccessible(true)` |
| 4 | COORDINATES `axqoekpmypkney=false`, width/height 0 | Every child line mod is disabled (`isEnabled()==false`) | `updateEnabled()` on the six child mods, force `enabled=true` |
| 5 | `NullPointerException: Cannot invoke "String.isEmpty()" because "<parameter1>" is null` at `Component.text` | A stub supplier returned null for a biome/direction name | Stub proxies return `""` for `String` returns |
| 6 | KEYSTROKES width/height `-3.4028235E38`, 0 px | Editor bounds not initialised; keystroke renderer manager has no enabled key entries | Not fixed - documented gap (section 7) |

FPS and CPS keep their real panel geometry (56x18) and real anchor maths; only their text
content is injected at step 1.

---

## 6. Pixels, colours, legibility

Final capture (run 9) [LOCAL]:

```
NON-BACKGROUND PIXELS: 5798 / 409920
UNIQUE COLOURS: 587
  0xFF1E1E28 x407234   clear colour
  0xC0111117 x756      FPS/CPS panel background (0x6F000000 over the clear)
  0x9D0A0A0D x520      coordinates panel background
  0x89060607 x143
  0xFFFFFFFF x70       text
  0xFFFCFCFC x57
HUD ELEMENTS DRAWN: 4 / 4
draw calls: fill=6 gradient=0 text=26 blit=0 pose=146 dynamic=0 graph=0 texAlloc=0 texUpload=0
```

Readability check on `hud-real.png` at native size: the FPS and CPS strings are crisp, and
the coordinates panel's `X:/Y:/Z:/C:/Biome:` rows are readable. The coordinates rows sit
tight because the spike draws with a 9 px AWT font while Lunar's line advance is
`eomtonnmmiwwjc#xxvygdirkgnrnc() == 9` and the MC font's real ascent differs from AWT's -
a font-fidelity difference, not a layout bug. The panel itself is Lunar's (61x62 px,
background + border + per-row colours).

No dynamic vertex calls appear in the HUD pass: the text path here is the MC-font bridge
(`cqpilmunqpdhjt`), which the spike implements as AWT texture quads (`text=26`), while
`bridge$submitDynamic` is the path Lunar's own font/atlas system uses in the menu. This is
the one fidelity gap of the capture.

---

## 7. Gaps and negative findings

- **KEYSTROKES draws 0 px** [LOCAL]. The module constructs and `axqoekpmypkney` returns true,
  but `...$qmatvbxqjphxha.medjksdegoufvr` delegates to
  `qbktdjeawytlvh.this.ptohyquxmhrttz.ysaztgikjydwaj(ctx, ...)` and that keystroke renderer
  manager has no enabled key entries offscreen; the element's width/height are
  `-Float.MAX_VALUE` because they come from editor bounds that only a config-loaded session
  sets. No exception, no colours.
- **FPS/CPS text is injected, not computed** [LOCAL]. The real formatter path is
  `rryjgwqvmdohei#frxulywnsvnpgm` -> the config service, which is the ladder step 1 blocker.
  The panels, colours, anchor maths and text renderer are Lunar's.
- **Occlusion and chroma gating not exercised**: `ervtdafitiwape.gzevfshyczmaxf` and
  `ijesvhwlvbtksz` were skipped by driving the element body directly.
- **Font is a fallback**: `gfowfcpasbomxa.font()` is proxied; Minecraft's glyph renderer is
  not present offscreen. Text is legible but not pixel-identical to Lunar's.
- **`getssrglmerver$zpqewlibzfbwdw` (the post variant) was not driven**, only the main
  event; both route to the same `kgbmejgwxxfzyq`.
- Negative scan: no dedicated `GuiIngame` HUD manager class was needed - the per-element
  registry iteration lives in `fffhzjqphggrtu`'s static handler, and every HUD module is a
  `rryjgwqvmdohei` that registers one `qmxysybkamgmac` element under
  `vcpaphjctnfutn.lkslfrrzcsmmci`.

---

## 8. Integration plan (in-game, literally Lunar's HUD)

**Goal.** In a live session the real Lunar HUD renders itself: `fffhzjqphggrtu.<clinit>` is
already subscribed to `getssrglmerver` on Lunar's event bus, and the mod manager has already
constructed every HUD module. Nothing needs to be reimplemented - the event has to fire
while our client's 2D GUI pass is active.

**Java 17 through the existing Boot loader** (Boot already loads the Lunar menu):

1. **Post the event per frame.** After our in-game HUD/GUI 2D pass, resolve
   `hwmodfqoconedd.oxnfzcjnusvkdq()` (Lunar's event bus) and post
   `new getssrglmerver(poviz, ctx, mouse)`:
   - `poviz`: the live `povizmdrmipxwd`. In a 1.8.9 session the platform instance is the
     legacy `mmsgztdcwgslzo`; it can be constructed with the live partial tick
     (`fahpcbegjwhcpj.lymfpobcqipuaz().bridge$getTimer().bridge$partialTick()`) and picks up
     the live GL manager from `fahpcbegjwhcpj.fqmoembdbvkmrk()`. If the running client
     exposes the current pipeline instance, prefer that over constructing one [INFERRED].
   - `ctx`: `new ozjbauwgdiyvzb(renderer)` where `renderer` is the live
     `jaulzgjknckmal` already used by the Lunar menu screen in this runtime. Resolve it
     reflectively from the `fahpcbegjwhcpj` statics/getters rather than constructing a new
     one [INFERRED - exact accessor to confirm in a live session].
   - `mouse`: `hwlvbzukbwyzzc.ujouyxkehnajqo()` (display-sized) or the current mouse
     position, so anchor maths matches the live GUI scale.
2. **Do not gate it.** `fffhzjqphggrtu#kgbmejgwxxfzyq` already checks debug-screen override,
   vanilla-only server mode, mod-menu-open state and per-element enabled/version gates. A
   Boot-side toggle is enough; individual mods are toggled in Lunar's own mod menu (which
   Boot already opens).
3. **Boot/OjbsHelper changes.** All reflective, Java 8 source, in `Boot.java` only:
   a per-frame hook call after the HUD render, the three object constructions above, one
   boolean toggle, and a failure counter like the existing `MAX_LUNAR_MENU_FAILURES`.
   No new classes, no Lunar classes compiled against (they are loaded at runtime by
   `Boot$ByteLoader`).
4. **Order.** Vanilla/our HUD first, then Lunar's event, so Lunar elements draw on top and
   its occlusion engine sees the final frame. Lunar's own HUD editor positions elements via
   `mods.json`, read by the mod manager at startup.

**Fallback on Java 8.** The whole path is Java 8 bytecode (Lunar 1.8.9 is a Java 8 client);
the spike compiles `--release 8` and ran on JDK 21, and the driver uses no Java 9+ API, so
the same reflective code runs unchanged on Java 8. On Java 8 the legacy
`mmsgztdcwgslzo`/`ozjbauwgdiyvzb` pair is the native path (no modern `rfmbqftrcfzpta`
pipeline). If posting the event fails, Boot falls back to the current menu-only behaviour;
the offscreen harness (`HudPixels`) is a research tool and is never shipped.

---

## 9. Evidence index

- `%TEMP%\swarm\hud-real\src\HudPixels.java` - spike driver (`renderHud`, `injectElementText`,
  `wakeModTree`, `makeHudFont`, `glBridge#cqpilmunqpdhjt`).
- `%TEMP%\swarm\hud-real\run.ps1`, `run9.log`, `hud-real.png`.
- `%TEMP%\lunar-re\com\moonsworth\lunar\client\...` - installed Lunar 2.23.41 class tree:
  `bxsnzbdupcdlde\ivkaurthiagujx\nmqvdnitcdvjmw\{getssrglmerver,kxjubzidqipprk}.class`,
  `szqtukmelnhzeu\bxnpicdzzudabz\{fffhzjqphggrtu,zrdnggrxntpeoa,pvwphlfjzuztll}.class`,
  `dqzijtbjmcqnnv\kqsgbmqrcnszsl\...\{mmsgztdcwgslzo,povizmdrmipxwd}.class`.
- `%TEMP%\swarm\hud\src\...` - prior decompiled HUD modules used to pick the four modules and
  read `orihotrmwehchv`/`qmatvbxqjphxha`.
- Prior research: 27 (HUD rendering RE), 56 (HUD exact port), 82 (HUD editor parity),
  96 (menu render bridge), 104 (internal-name glossary).
