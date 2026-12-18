# 25 - Render pipeline bible: Minecraft 1.8.9 client loop + OptiFine M6_pre2

Date: 2026-12-18. Research desk, read-only. Companion to `02-render-ui-architecture.md`; this file goes
method-level and does not repeat 02's class map. Three 02 findings are corrected in §0.

**Tagging.** `[LOCAL]` = read from an artifact on this machine (javap bytecode, mapping CSV/SRG, jar entry,
research note). `[INFERRED]` = reasoned consequence of local facts, not directly observed. Every row carries
the class+method it comes from. `@n` is the `javap -c` bytecode offset.

**Names.** `C.m(args)` is the obfuscated JVM signature; the MCP name follows in parentheses. Obf->MCP comes
from `research/mcp/1.8.9/joined.srg` plus `mcp_stable-22-1.8.9/{methods,fields}.csv` (abbreviated `M:` below).

## 0. Corrections to 02

| 02 said | Verified now | Evidence |
|---|---|---|
| `bhc` = ActiveRenderInfo; `bhc.b/c/d` = camera x/y/z doubles | `bhc` = TileEntityRendererDispatcher. ActiveRenderInfo is `auz`; `auz.b/c/d` are MODELVIEW/PROJECTION/OBJECTCOORDS FloatBuffers, `auz.e` is a near-plane unprojected point | [LOCAL] `joined.srg` CL bhc/auz; `javap -p auz` fields |
| `bfk.b(FJ)V` = setupCameraTransform | `bfk.b(FJ)V` = renderWorld. setupCameraTransform is `bfk.a(FI)V` | [LOCAL] M: func_78471_a vs func_78479_a; `bfk.a(FI)` bytecode |
| 02 §4.1 world-to-screen uses bhc camera fields | Use `biu.h/i/j` viewer pos + `wn.bI()` eye height, yaw/pitch `biu.e/f`, FOV `bfk.a(FZ)` | [LOCAL] M: RenderManager viewerPosX/Y/Z, playerViewY/X; `biu.a(adm,avn,pk,pk,avh,F)` writes h/i/j from interpolated `pk.P/Q/R` |

## 1. Frame spine (one `ave.av()` iteration)

`ave.av()` is `Minecraft.runGameLoop`. There is no `Minecraft.updateCameraAndRender`; the renderer method is
`bfk.a(FJ)` (`EntityRenderer.updateCameraAndRender`).

| # | Site | What runs, in order | Evidence |
|---|---|---|---|
| 1 | `ave.av` @0 | `Display.isCreated()` / `isCloseRequested()`; if closing, `ave.m()` shutdown | [LOCAL] `ave.av` bytecode |
| 2 | `ave.av` @30 | Timer: read `avl.c`, `avl.a()`, write `avl.c` | [LOCAL] `ave.av`; M: Timer.renderPartialTicks |
| 3 | `ave.av` @87 | Drain scheduled `FutureTask` queue `ave.aM` | [LOCAL] `ave.av` |
| 4 | `ave.av` @151 | `for i < avl.b: ave.s()` - `runTick`, 20 TPS, drains Mouse/Keyboard, ticks world/player, calls `avh.b()` twice | [LOCAL] `ave.av`, `ave.s` |
| 5 | `ave.av` @210 | `ave.aH.a(ave.h, avl.c)` - sound engine listener update | [LOCAL] `ave.av` |
| 6 | `ave.av` @245 | `bfl.E()` push; `bfl.m(16640)` clear color+depth; `bfw.a(true)` bind MC framebuffer; `bfl.w()` enable texture 2D | [LOCAL] `ave.av`; M: GlStateManager.clear/pushMatrix, Framebuffer.bindFramebuffer |
| 7 | `ave.av` @317 | if `!ave.r` (`skipRenderWorld`): `bfk.a(avl.c, System.nanoTime())` | [LOCAL] `ave.av`; M: Minecraft.skipRenderWorld |
| 8 | `bfk.a(FJ)` @0-370 | mouse grab/focus, cursor recenter, sensitivity smoothing into fields s/t/u/v/w | [LOCAL] `bfk.a(FJ)` |
| 9 | `bfk.a(FJ)` @371 | if `ave.r` return; nothing world/HUD is drawn this frame | [LOCAL] `bfk.a(FJ)` |
| 10 | `bfk.a(FJ)` @395 | `new avr(mc)` ScaledResolution; scaled mouse x/y | [LOCAL] `bfk.a(FJ)`; `avr.<init>` |
| 11 | `bfk.a(FJ)` @471 | if `ave.f != null` (WorldClient): compute render tick/limit, `bfk.b(pt, finishNano)` renderWorld | [LOCAL] `bfk.a(FJ)` @538-546 |
| 12 | `bfk.b(FJ)` @2-46 | updateLightmap; ensure renderViewEntity; getMouseOver; `enableDepth`; `enableAlpha`; alphaFunc(GL_GREATER,0.5) | [LOCAL] `bfk.b(FJ)` |
| 13 | `bfk.b(FJ)` @62-125 | normal (anaglyph false): `renderWorldPass(2, pt, finish)`. Anaglyph true: pass 0 then pass 1 with color masks | [LOCAL] `bfk.b(FJ)`; `avh.e` anaglyph |
| 14 | `bfk.a(IFJ)` | the world pass: camera, terrain, entities, outline, particles, weather, hand (§2.4) | [LOCAL] `bfk.a(IFJ)` |
| 15 | `bfk.a(FJ)` @549-610 | if `bqs.O` (`OpenGlHelper.shadersSupported`): `bfr.c()` entity-outline framebuffer + optional shader group. Then bind MC framebuffer | [LOCAL] `bfk.a(FJ)`; M: OpenGlHelper.shadersSupported |
| 16 | `bfk.a(FJ)` @620-673 | profiler "gui"; alphaFunc(GL_GREATER,0.1); if `!hideGUI || currentScreen != null`: `avo.a(pt)` GuiIngame.renderGameOverlay | [LOCAL] `bfk.a(FJ)`; M: GameSettings.hideGUI |
| 17 | `bfk.a(FJ)` @737-765 | if `ave.m != null`: `bfl.m(256)` clear depth; `axu.a(mouseX,mouseY,pt)` current screen drawScreen | [LOCAL] `bfk.a(FJ)`; M: GuiScreen.drawScreen |
| 18 | `bfk.a(FJ)` @992-996 | OptiFine only: `frameFinish()`; `waitForServerThread()` | [LOCAL] OF `bfk.a(FJ)` |
| 19 | `ave.av` @442 | `ayd.a()` GuiAchievement.updateAchievementWindow (achievement toast) | [LOCAL] `ave.av`; M: GuiAchievement.updateAchievementWindow |
| 20 | `ave.av` @449-477 | `bfw.e()` unbind; pop; push; `bfw.c(d,e)` framebufferRender to screen; pop | [LOCAL] `ave.av`; M: Framebuffer.unbind/framebufferRender |
| 21 | `ave.av` @480-497 | push; `bfk.b(pt)` renderStreamIndicator = `bfk.j()` + `avo.c(new avr)`; pop | [LOCAL] `ave.av`, `bfk.b(F)` |
| 22 | `ave.av` @510 | **`ave.h()` updateDisplay**: @10 `Display.update()` (buffer swap), @20 `ave.i()` resize check | [LOCAL] `ave.h` bytecode |
| 23 | `ave.av` @514-957 | Thread.yield; stream update/submit; FPS string; `Display.sync(limit)`; next iteration | [LOCAL] `ave.av` |

**What is / is not drawn at `ave.h()` entry.** Drawn: world + hand (if world), GuiIngame HUD, current screen, achievement toast, framebuffer blit, stream indicator. Not yet done: the swap in `Display.update`, `ave.i()` resize handling, stream submit, FPS accounting, frame limiter. If `skipRenderWorld`, only the toast and stream indicator exist in the back buffer.

## 2. Method-level detail

### 2.1 `ave.av()` - runGameLoop

Covered in §1. Two details matter for hooks: the profiler brackets sections (`nt.a("root")` at entry, `nt.b()` after the tick block at @190), and `bfk.a(FJ)` is the only world/HUD call before `Display.update`. `[LOCAL] ave.av`

### 2.2 `bfk.a(FJ)` - updateCameraAndRender

Order after the mouse block: `[LOCAL] bfk.a(FJ)`

1. `ave.r` guard -> `new avr` -> scaled mouse.
2. If world: `bfk.b(pt, finish)`; optional outline/shader; bind framebuffer.
3. `alphaFunc(516,0.1)`; `avo.a(pt)` if HUD visible; `clear(256)` + `axu.a(...)` if a screen is open.
4. OptiFine: `Config.renderPartialTicks = pt` and `frameInit()` at entry; `frameFinish()` + `waitForServerThread()` after the screen.

### 2.3 `bfk.b(FJ)` - renderWorld

`[LOCAL] bfk.b(FJ)`

1. `g(F)` updateLightmap; if renderViewEntity null, set it to `thePlayer`.
2. `a(F)` getMouseOver.
3. `bfl.j()` enableDepth, `bfl.d()` enableAlpha, `bfl.a(516,0.5)` alphaFunc.
4. `if (anaglyph)`: colorMask(false,true,true,false), `b=0`, `renderWorldPass(0)`; colorMask(true,false,false,false), `b=1`, `renderWorldPass(1)`; colorMask(true,true,true,false). Else `renderWorldPass(2)`.
5. OptiFine: if shaders, `Shaders.beginRender(mc, pt, finish)` before the clear/alpha block.

Normal gameplay is pass 2. Pass 0/1 exist only for anaglyph.

### 2.4 `bfk.a(IFJ)` - renderWorldPass (vanilla order)

One row per call, in bytecode order. `[LOCAL] bfk.a(IFJ)` unless marked.

| @ | Call | MCP / meaning |
|---|---|---|
| 0 | `Shaders.beginRenderPass(pass,pt,finish)` | OptiFine only [LOCAL] OF |
| 18 | `n()` | isDrawBlockOutline -> local flag |
| 24 | `bfl.o()` | enableCull |
| 40 | `bfl.b(0,0,ave.d,ave.e)` | viewport |
| 59 | `i(F)` | updateFovModifierHand |
| 64 | `bfl.m(16640)` | clear color+depth |
| 83 | `a(FI)` | **setupCameraTransform** (1st) |
| 89 | `auz.a(ave.h, thirdPersonView==2)` | ActiveRenderInfo.updateRenderInfo |
| 131 | `bib.a()` | ClippingHelperImpl.getInstance |
| 148 | `new bic()` | new Frustum |
| 157-240 | `renderViewEntity`, interpolated P/Q/R, `bia.a(d,d,d)` | frustum.setPosition |
| 245 | if `avh.c >= 4`: `a(FI)` setupCameraTransform; matrixMode projection; loadIdentity; `a(FZ)` FOV; gluPerspective; `bfr.a(FI)` **renderSky**; matrixMode projection; loadIdentity; gluPerspective again | sky render, restores projection |
| 387 | `a(IF)` setupFog(0) | terrain fog |
| 393 | `bfl.j(7425)` | shadeModel GL_SMOOTH |
| 399 | if below clouds: `a(bfr,F,I)` renderCloudsCheck | clouds |
| 439 | `a(FI)` | **setupCameraTransform** (2nd) |
| 445 | `ave.P().a(bmh.g)` | bind blocks texture atlas |
| 458 | `avc.a()` | Tessellator setup |
| 503 | `bfr.a(pk,D,bia,I,Z)` | setupTerrain |
| 515 | if pass 0 or 2: `bfr.a(J)` | updateChunks |
| 552-561 | matrixMode MODELVIEW; push; `bfl.c()` disableAlpha | terrain state |
| 564 | `bfr.a(adf.a,D,I,pk)` | renderBlockLayer SOLID |
| 581 | `bfr.a(adf.b,D,I,pk)` | renderBlockLayer CUTOUT_MIPPED |
| 595-610 | bind blocks atlas; `bmk.b(false,false)` setBlurMipmap; `bfr.a(adf.c,D,I,pk)` | renderBlockLayer CUTOUT |
| 647-659 | shadeModel GL_FLAT; alphaFunc(0.1) | |
| 662-678 | if !debugView: matrixMode; pop; push | |
| 681 | `avc.b()` | Tessellator draw |
| 697 | `bfr.a(pk,bia,F)` | **renderEntities** |
| 707-723 | Tessellator; disableLightmap; matrixMode; pop; push | |
| 726-791 | if pointed block + drawBlockOutline: `bfr.a(wn,auh,IF)` | **drawSelectionBox** |
| 794-803 | matrixMode; pop | |
| 803-868 | second outline branch (same call) | |
| 871-951 | damaged-block icons: `bfl.l()`, blendFunc(770,1,1,0), bind texture, `bfr.a(bfx,bfd,pk,F)`; `bfl.k()` |
| 951-1017 | disableBlend; if !debugView: enableLightmap; `bec.b(pk,F)` lit particles; setupFog(0); `bec.a(pk,F)` particles; disableLightmap |
| 1020-1049 | depthMask(false); enableCull; `c(F)` renderRainSnow; depthMask(true); `bfr.a(pk,F)` world border |
| 1057-1092 | disableBlend; enableCull; blendFunc(770,771,1,0); alphaFunc(0.1); setupFog(0); enableBlend; depthMask(false) |
| 1096-1155 | bind blocks texture; shadeModel SMOOTH; `bfr.a(adf.d,D,I,pk)` **TRANSLUCENT**; shadeModel FLAT; depthMask(true); enableCull; disableBlend |
| 1161-1198 | if above clouds: renderCloudsCheck |
| 1214-1235 | if `renderHand`: `bfl.m(256)` clear depth; `b(FI)` **renderHand**; `h(F)` renderWorldDirections |
| 2031 | `Shaders.endRender()` | OptiFine only [LOCAL] OF |

### 2.5 Camera setup

`bfk.a(FI)` setupCameraTransform `[LOCAL]`:
- `k = avh.c (renderDistanceChunks) * 16`; `matrixMode(GL_PROJECTION)`; `loadIdentity`.
- Anaglyph eye offset; `gluPerspective(getFOVModifier(pt,true), aspect, 0.05F, k * ns.a)` where `ns.a` = MathHelper.SQRT_2.
- `matrixMode(GL_MODELVIEW)`; `loadIdentity`; anaglyph offset.
- `d(F)` hurtCameraEffect; if `avh.d` (viewBobbing) `e(F)` setupViewBobbing.
- Nausea/portal warp from interpolated eye height; `f(F)` **orientCamera**.
- If `bfk.W` (debugView): extra 90/180 rotations by `V` view mode.

`bfk.f(F)` orientCamera `[LOCAL]`:
- entity = renderViewEntity; eye height; interpolated cam pos.
- Sleeping: eye+1, translate(0,0.3,0), rotate 180+yaw, pitch, flip.
- Third person (`avh.aB > 0`): collision ray, back up distance, rotate by player yaw/pitch; view mode 2 adds 180 to pitch.
- Finally: `rotate(pitch,1,0,0)`; `rotate(yaw+180,0,1,0)`; `translate(0,-eye,0)`; `translate(-camX,-camY,-camZ)`.
- `bfr.a(camX,camY,camZ,pt)` stores `bfk.B` = RenderGlobal.hasCloudFog.

Camera data for projection is therefore: eye = renderViewEntity interpolated pos + eye height; yaw/pitch from `biu.e/f` (set when `bfr.a(pk,bia,F)` calls `biu.cacheActiveRenderInfo`). `auz.e` is not the eye - it is the near-plane unprojected point. `[LOCAL] auz.a(wn,Z)` uses `GLU.gluUnProject(...,0.0F,...)`.

### 2.6 Hand

`bfk.b(FI)` renderHand `[LOCAL]`:
1. if `bfk.W` debugView return.
2. PROJECTION: gluPerspective(getFOVModifier(pt,false), aspect, 0.05F, k*2).
3. MODELVIEW: loadIdentity; anaglyph offset; `bfl.E()` pushMatrix; hurtCameraEffect; bob.
4. If not sleeping and thirdPersonView==0 and not hideGUI and not spectator: enableLightmap; `bfn.a(pt)` renderItemInFirstPerson; disableLightmap.
5. pop; if first person: `bfn.b(pt)` renderOverlays; hurt/bob again.

OptiFine adds a public `renderHand(float,int,boolean,boolean,boolean)` wrapper plus `ShadersRender.renderHand0/renderHand1/renderFPOverlay` and `Shaders.applyHandDepth`; the private `b(FI)` still exists. `[LOCAL] OF bfk`.

### 2.7 GUI

`avo.a(F)` renderGameOverlay `[LOCAL] avo.a(F)`:
- `new avr(mc)`; `mc.o.j()` **setupOverlayRendering** @30; `enableBlend` @33.
- Fancy graphics: vignette `a(F,avr)`; else blendFunc(770,771,1,0).
- `e(avr)` pumpkin overlay @122; `b(F,avr)` portal @188; `awm.a(avr,F)` spectator tooltip @210; `a(avr,F)` item tooltip @219.
- Crosshair (binds icons texture, `b()` showCrosshair); boss health `j()` @314; player stats `d(avr)` @342; armor; horse jump `a(avr,I)` @496; exp `b(avr,I)` @519; selected item `a(avr)` @550.
- `awm.a(avr)` spectator selected item @574; demo `b(avr)` @589; tab list `avv.a(avr)` @610; titles/record overlay; chat `avt.a(I)` @1234; tooltip last.
- Ends with color/blend state set by the last layer; it does not restore a canonical state. `[INFERRED]` from the call order.

`bfk.j()` setupOverlayRendering `[LOCAL]`: `clear(256)`; matrixMode PROJECTION; loadIdentity; `ortho(0, avr.c(), avr.d(), 0, 1000, 3000)`; matrixMode MODELVIEW; loadIdentity; `translate(0,0,-2000)`.

`avr.<init>(Lave;)V` `[LOCAL]`: scale=1; guiScale (`avh.aL`, 0 -> 1000); while scale<guiScale and `w/(scale+1)>=320` and `h/(scale+1)>=240`: scale++; if fullscreen and scale odd and scale!=1: scale--; `a=w/scale`, `b=h/scale`, `c=ceil(a)`, `d=ceil(b)`, `e=scale`.

## 3. GL state by stage

Only states directly visible in bytecode are listed; "not set" means the stage does not touch it and the previous value survives. `[LOCAL]` for each named call; `[INFERRED]` for the composed state.

| Stage | Matrix (mode / stack) | Caps / blend / texture | Depth | Color |
|---|---|---|---|---|
| `ave.av` before `bfk.a` | leftover from last frame's HUD: PROJECTION ortho, MODELVIEW translate -2000 [INFERRED] | texture2D enabled @272; no blend/cull set here | clear(16640) at @258; depth test state inherited | inherited |
| `renderWorldPass` entry | same as above | `enableCull` @24; viewport @40 | clear(16640) @64 | inherited |
| after 1st `setupCameraTransform` | PROJECTION = perspective; MODELVIEW = camera view; both depth 1 | cull on; alpha test on (func 0.5 from `renderWorld`); texture2D on | depth test on (default; not disabled) | inherited |
| sky | PROJECTION reset to perspective again; MODELVIEW still camera | blend per `renderSky` | depth test on | sky sets its own |
| terrain layers | MODELVIEW push @555 -> depth 2; pop @675 | lightmap enabled by `bfk.i()`; texture = blocks atlas @445; blend per layer in RenderGlobal | depthMask true (not changed here) | per layer |
| entities | push @678 -> depth 2; pop @720 | lighting enabled by RenderGlobal; per-entity texture; shaders wrap begin/end entities | depth test on | per entity |
| block outline | push @723 -> depth 2; pop @800 | `bfr.a(wn,auh,IF)` sets its own blend/line state | depth test on | outline color |
| particles / weather | no push | blend on; depthMask(false) @1020; then true @1045; blendFunc(770,771,1,0) @1063 | depthMask false then true | particle color |
| translucent layer | no push | blendFunc set @1063; shadeModel SMOOTH @1109; texture blocks @1096 | depthMask(true) @1148 | per layer |
| hand | PROJECTION = hand perspective; MODELVIEW = identity (loadIdentity @89); push @120, pop @242 | item/overlay owns lighting/blend; depth cleared @1221 | clear(256) @1221 | item/overlay |
| HUD (`avo.a`) | PROJECTION = ortho(0,w,h,0,1000,3000); MODELVIEW = translate(0,0,-2000) via `bfk.j()` | `enableBlend` @33; blendFunc set by layers; texture2D for icons/font | clear(256) in `bfk.j()` @12; depth test still on | layers set `bfl.c(FFFF)` |
| current screen | same ortho/modelview | screen owns blend/texture | clear(256) before `axu.a` [LOCAL] `bfk.a(FJ)` @747 | screen owns |
| after screen / `bfk.b(F)` | `bfk.j()` again: ortho + translate -2000 | stream indicator owns | clear(256) again | stream indicator |
| `ave.h()` entry | ortho + translate -2000 (unless screen left another state; `bfk.b(F)` re-set it) | blend likely disabled by stream indicator [INFERRED] | depth buffer cleared by `bfk.j()` | last draw's color |

Matrix stack depths are 1 at stage boundaries; pushes inside terrain/entities/outline/Gui layers raise them to 2 and every observed push has a matching pop. `[INFERRED]` from the push/pop pairs in `bfk.a(IFJ)` and `avo.a(F)`.

## 4. Hook point catalogue

`Timing` is relative to the method. `OF` = OptiFine M6_pre2 consequence.

| Hook (signature) | Timing | Safe to draw | Feeds | OF consequence |
|---|---|---|---|---|
| `ave.h()V` | entry, before `Display.update` | 2D only with own ortho; or read state. This is after every vanilla/OF draw | HUD 2D, 2D waypoints, notifications, overlays above screens | **survives**; `ave` is not xdelta-patched [LOCAL] |
| `ave.h()V` | after `Display.update` | nothing; buffer already swapped | none | survives but useless |
| `bfk.a(FJ)V` | entry | state read only; before OF `frameInit` | frame counters | patched; hook by name/desc, not offset |
| `bfk.a(FJ)V` | return | 2D if you set it; after screen and OF `frameFinish` | last-chance 2D before `ave.h` | survives |
| `bfk.b(FJ)V` (renderWorld) | entry | **unsafe**: the world clear happens after this | pass bookkeeping | OF inserts `Shaders.beginRender` at entry |
| `bfk.a(IFJ)V` (renderWorldPass) | entry | **unsafe**: no camera/projection yet | pass bookkeeping | OF inserts `Shaders.beginRenderPass` at entry |
| `bfk.a(FI)V` (setupCameraTransform) | return | 3D in world-camera space; depth test available. Camera pos fields not yet refreshed | in-world 3D, block overlays | patched for fog; **public** in OF [LOCAL]; called twice per pass |
| `auz.a(wn,Z)V` | return | projection math only | world-to-screen camera cache | `auz` unpatched [LOCAL] |
| `bfr.a(pk,bia,F)V` (renderEntities) | exit | 3D over entities; depth buffer filled | in-world 3D, ESP, tracers | OF wraps `Shaders.beginEntities/endEntities`; exit is after end |
| `biu.a(pk,DDDFFZ)Z` | entry | entity-attached 3D; args are camera-relative; OF `Shaders.nextEntity` already ran | entity 3D, nametag billboards | `biu` patched, method survives [LOCAL] |
| `biv.a(pk,DDDFF)V` (Render.doRender) | entry / exit | entry = world-camera; exit = restored. Subclass translates inside | per-renderer cosmetics | `biv` patched |
| `bln.a(bet,DDDFF)V` (RenderPlayer.doRender) | entry | player-attached 3D; vanilla `bln` unpatched | player cosmetics, capes, nametags | survives OptiFine |
| `avo.a(F)V` (renderGameOverlay) | entry | **2D unsafe unless you set ortho**: `bfk.j()` runs at @30, after entry | under-HUD layer | `avo` patched only for vignette gating [LOCAL] |
| `avo.a(F)V` | exit | 2D safe (ortho from `bfk.j`); under the current screen | over-HUD / under-screen | survives; HUD caching may capture it [INFERRED] |
| `avo` layer methods (`j()`, `d(avr)`, `b(avr,I)`, ...) | entry/exit | 2D layer-specific | ordering around bossbar/chat/hotbar | exp-bar color patched; others survive |
| `axu.a(IIF)V` (drawScreen) | entry / exit | 2D in scaled GUI coords; depth cleared by caller | screen overlays, mod menu | `axu` unpatched [LOCAL] |
| `avr.<init>(Lave;)V` | return | no draw; snapshot scale/viewport | coordinate conversion | unpatched [LOCAL] |
| `bfr.a(adf,D,I,pk)I` (renderBlockLayer) | entry / exit per layer | block ESP/outline; lightmap is enabled inside | block highlighting | OF adds shader pre/post layer; hook by method |
| `bfr.a(wn,auh,IF)V` (drawSelectionBox) | entry / exit | 3D lines; depth buffer filled | block outline replacement | OF Forge hook inside |

## 5. Decision table

| Need | Recommended hook | Why |
|---|---|---|
| HUD 2D (watermark, FPS, coords, keystrokes) | `ave.h()V` entry | Topmost 2D point before swap; after HUD/screen/OF overlays; survives OptiFine; outside HUD caching [INFERRED] |
| In-world 3D (ESP boxes, tracers, waypoint beams) | `bfk.a(FI)V` return (2nd call) or `bfr.a(pk,bia,F)` exit | Projection+camera are set; depth buffer available; entity pass done at the exit variant |
| Entity-attached 3D (hats, wings, player tags) | `biu.a(pk,DDDFFZ)Z` entry | x/y/z are camera-relative; entity yaw/pt available; shader entity uniform already set |
| Nametags | `ave.h()V` + world-to-screen (2D), or `biu.a` entry for 3D billboards | 2D avoids fighting vanilla name render and depth; 3D needs per-entity transform |
| World-to-screen markers | `ave.h()V` (read `biu.h/i/j` + `wn.bI()`, `biu.e/f`, `bfk.a(FZ)`) | All camera data is current after the pass; no extra hook needed |
| Screen overlays / mod menu | `axu.a(IIF)V` (per screen) or `ave.h()V` (above all screens) | `axu` gets mouse coords and cleared depth; `ave.h` is topmost |
| Block outlines | `bfr.a(wn,auh,IF)V` entry/exit | Vanilla outline point, camera+perspective active, depth buffer filled |

World-to-screen input correction (extends 02 §4.1): use `biu.h/i/j` (interpolated viewer feet) + `((wn)ave.ac()).bI()` for eye height, `biu.e` yaw, `biu.f` pitch, `bfk.a(pt,true)` FOV, `Display.getWidth()/Height()` or `ave.d/e` viewport. `[LOCAL] biu.a(adm,avn,pk,pk,avh,F)` writes h/i/j and e/f; `bfk.a(FZ)` returns FOV. Keep 02's projection formula.

## 6. Failure table

| Wrong hook | What breaks | Evidence |
|---|---|---|
| Draw 3D at `bfk.a(IFJ)` entry | No camera matrix yet; leftover HUD ortho (near/far 1000..3000) clips world coords; geometry appears screen-space | [LOCAL] `bfk.a(FJ)` HUD `bfk.j()`; `bfk.a(IFJ)` calls setupCameraTransform later @83 |
| Draw at `bfk.b(FJ)` entry | `clear(16640)` in the first pass wipes it | [LOCAL] `bfk.a(IFJ)` @64 |
| Draw 3D at `ave.h()` | Ortho projection + translate -2000; world coords map to GUI, z clipped | [LOCAL] `bfk.j()` |
| Draw 2D at `avo.a(F)` entry | `bfk.j()` has not run yet; world matrices are current | [LOCAL] `avo.a(F)` @30 |
| Draw after `Display.update` | Goes to the front buffer / gets discarded; also double input poll if you call it | [LOCAL] `ave.h` @10 |
| Hook `biu.a` and assume entity-local matrix at entry | Matrix is camera view; entity translate happens inside the renderer | [LOCAL] `biu.a(pk,DDDFFZ)` calls `biv.a(pk,DDDFF)`; `bln.a` translates |
| Draw between `Shaders.beginEntities` and `endEntities` with arbitrary GL state | Shader program/uniforms expect entity geometry; wrong normals/lighting | [INFERRED] from OF `bfr.a(pk,bia,F)` shader begin/end [LOCAL] |
| Draw during shaders shadow pass | Geometry lands in the shadow map; doubles shadows or disappears | [INFERRED] `Shaders.isShadowPass` gates OF `bfk.a(IFJ)` [LOCAL] |
| Draw in both anaglyph passes | Twice, with red/cyan color masks | [LOCAL] `bfk.b(FJ)` anaglyph branch |
| Alter matrices at `avo` and not restore | Later HUD layers and screen draw skewed | [INFERRED] `avo.a(F)` keeps using the same matrices for all layers [LOCAL] |
| Assume blend is off at `ave.h` | Stream indicator/last HUD layer may leave blend on; text can vanish or tint | [INFERRED] last state is not canonical [LOCAL] |
| `new avr(mc)` when `ave.d/e` is 0 during resize | Zero-size ortho and zero-scaled coordinates; nothing draws | [LOCAL] `avr.<init>` computes `a=w/scale`, `c=ceil(a)` from `ave.d/e` |
| Hook per-chunk under Fast Render | Fast Render changes chunk visibility/iteration; per-chunk hook sees a different set | [INFERRED] OF `RenderGlobal` ChunkVisibility/Config.isFastRender [LOCAL] |

## 7. OptiFine M6_pre2 deltas

Build: `OptiFine_1.8.9_HD_U_M6_pre2` (`[LOCAL] Config.class` version string in `OptiFine_v1_8.jar`). It is applied as xdelta patches to vanilla classes, not a merged jar. `[LOCAL] research/15; this desk applied all 218 class patches with the javaxdelta/GDiff decoder; bfk.class output md5 matches patch/bfk.class.md5 = ab986430b485a22c517172dff6bebc0d`.

**Patched vs unpatched (relevant classes):**

| Patched | Unpatched |
|---|---|
| `bfk`, `avo`, `bfr`, `biu`, `biv`, `avh`, `avn`, `bfl`, `bhc`, `bet`, `bfd` | `ave`, `avr`, `axu`, `avp`, `bfw`, `auz`, `bln`, `pk`, `wn` |

`[LOCAL]` class presence in the reconstructed OptiFine tree (218 patched classes).

**`bfk` changes `[LOCAL] OF bfk`:**

- New: `frameInit()V`, `frameFinish()V`, `waitForServerThread()V`, `updateMainMenu(aya)`, `setFxaaShader(I)Z`, `checkLoadVisibleChunks(pk,F,bia,Z)`, `loadAllVisibleChunks(pk,D,bia,Z)`.
- Visibility: `setupCameraTransform(FI)` private -> public; `getNightVisionBrightness(pr,F)` private -> public.
- New public `renderHand(F,I,Z,Z,Z)` wrapper; old private `b(FI)` remains.
- `a(FJ)`: `Config.renderPartialTicks = pt`; `frameInit()` at entry; `frameFinish()`/`waitForServerThread()` at exit.
- `b(FJ)`: `Shaders.beginRender(mc,pt,finish)` when shaders are on.
- `a(IFJ)`: `Shaders.beginRenderPass`; `Shaders.setViewport`; `Shaders.clearRenderBuffer`; `Shaders.setCamera(pt)` after the first setupCameraTransform; `ShadersRender.setFrustrumPosition`; sky gated by `Config.isSkyEnabled/isSunMoonEnabled/isStarsEnabled`; `ShadersRender.setupTerrain`; `ShadersRender.beginTerrainSolid/CutoutMipped/Cutout/endTerrain`; `Shaders.beginLitParticles/beginParticles/endParticles`; `Shaders.beginWeather/endWeather`; `ShadersRender.renderHand0/renderHand1`; `Shaders.preWater/beginWater/endWater`; `Shaders.renderCompositeFinal`; `ShadersRender.renderFPOverlay`; `Shaders.endRender`.
- `renderHand`: `Shaders.applyHandDepth`; `ShadersRender.renderItemFP`; `renderHand0/1`, `renderFPOverlay`.
- `h()/i()`: lightmap disable/enable routed through `Shaders.disableLightmap/enableLightmap`.

**`bfr` changes `[LOCAL] OF bfr`:** `ChunkVisibility` reset/isFinished/getMaxChunkY/getFacingsNotOpposite; `RenderEnv`; `CloudRenderer`; `Shaders.beginEntities/endEntities/nextEntity/nextBlockEntity/beginBlockEntities/endBlockEntities`; `ShadersRender.preRenderChunkLayer/postRenderChunkLayer`; `Shaders.beginClouds/endClouds`; `Shaders.beginSky/endSky`. `bfr.d()` (isRenderEntityOutlines) calls `Config.isFastRender()`, `Config.isShaders()`, `Config.isAntialiasing()`.

**`avo` changes `[LOCAL] OF avo`:** `a(F)` gates vignette on `Config.isVignetteEnabled()`; `b(avr,I)` exp-bar text color via `CustomColors.getExpBarTextColor`. Nothing else in the HUD order changed.

**Fast Render / HUD caching.** `[LOCAL]` `research/15-web-intel-sweep.md` records Lunar's own support docs: Fast Render ON disables 1.7-1.12 shaders (Motion Blur, Menu Blur, Color Saturation) and HUD Caching requires Fast Render OFF. `[LOCAL]` `lunar_feature-hud-caching.json` is a Genesis feature with a legacy Mixin for v1_7-v1_12. `[INFERRED]` HUD caching captures GuiIngame's output, so a hook inside `avo.a(F)` can be cached/stale; `ave.h()` is outside it and always fresh. `[INFERRED]` Fast Render changes chunk visibility/order, so per-chunk hooks must not assume every chunk passes through the normal loop; method-level hooks (`renderBlockLayer`, `renderEntities`) survive.

**Shaders and hook survival, summarised:**

| Hook | Under OptiFine shaders |
|---|---|
| `ave.h` | survives; after `Shaders.endRender` and framebuffer blit |
| `bfk.a(FI)` setupCameraTransform | survives; still before `Shaders.setCamera` |
| `bfr.a(pk,bia,F)` exit | survives; after `Shaders.endEntities` |
| `biu.a(pk,DDDFFZ)` entry | survives; entity shader uniform already set |
| `bfk.a(IFJ)` entry/exit | must hook elsewhere: entry before `beginRenderPass`, exit after `endRender` |
| `avo.a(F)` | survives, but inside HUD cache [INFERRED] |

## 8. One-line reference

Normal pass is 2 (`bfk.b(FJ)` anaglyph=false). Projection is created in `bfk.a(FI)` (setupCameraTransform), not in `renderWorld`. Camera position for math is `biu.h/i/j` + eye height, not `auz.e`. The last safe 2D point is `ave.h()` entry, immediately before `Display.update()`. The last safe world-space 3D point is `bfr.a(pk,bia,F)` exit or `bfk.a(IFJ)` after the entity pass. `[LOCAL]` for all four statements unless noted.
