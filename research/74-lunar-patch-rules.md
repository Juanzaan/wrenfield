# 74 - Lunar patch rules: declarative rule set for ojbs-agent transformer

Date: 2026-12-18. New file only. Companion to `crates/ojbs-agent/patches/lunar-v1_8.rules`.

## 1. Rule syntax contract

Source of truth: `crates/ojbs-agent/src/transformer.rs` doc comments (section "Mixin-style rules")
and `research/59-lunar-vanilla-patches-re.md` section 10. Rules ride the agent `transform=` list,
`|` separated, or one per line in a rules file.

### 1.1 `mixin=` - one edit against one method

```
mixin=<class>#<method><desc>:<point>:<callback>[:<options>]
mixin=<class>:<method>:<desc>:<point>:<callback>[:<options>]
```

- `<class>` notch name (`ave`) or internal JVM name; normalized to internal form.
- `<method><desc>` notch method name + JVM descriptor (`av()V`).
- `<point>` `@At` equivalent (see 1.3).
- `<callback>` `ojbs.Hooks.<name>` or `ojbs/Hooks#<name>`; descriptor derived from target + mode.
- `<options>` comma-separated `key=value`, repeatable.

Callback descriptor derivation (transformer.rs):

| mode | descriptor |
|---|---|
| `inject` (default) | `(<target args>)V` |
| `inject` + `cancellable=true` (head only) | `(<target args>)Z` |
| `redirect` | full stack shape of the redirected site |
| `return` (ModifyReturnValue) | `(<target args><ret>)<ret>` |
| `arg` (ModifyArg) | `(<arg type>)<arg type>` |
| `constant` (ModifyConstant) | `(<constant type>)<constant type>` |
| `overwrite` | `(<target args>)<ret>` |

`this=true` prepends the receiver `L<target class>;` to callback args.

Options: `ordinal=<n>`, `mode=inject|redirect|return|arg|constant|overwrite`, `arg=<n>`,
`cancellable=true`, `this=true`.

### 1.2 `member=` - schema additions

```
member=<class>#field:<name>:<desc>[:static]
member=<class>#method:<name><desc>:<callback>[:static]
member=<class>#interface:<name>
```

Fields default to private instance, methods always static, `:static` makes a field static.
A generated method loads its args, calls the static callback, returns its result (callback
descriptor must equal the method descriptor).

### 1.3 Injection points (`<point>`)

| point | @At equivalent | transformer support |
|---|---|---|
| `head` | HEAD (offset 0) | yes (needs implicit-initial-frame extension for offset 0) |
| `tail` | TAIL (last return) | yes |
| `return` / `return:<n>` | RETURN (all or n-th, 0-based) | yes |
| `invoke:<owner>#<name><desc>` | INVOKE | yes |
| `field:<owner>#<name>:<desc>[:get\|put]` | FIELD | yes |
| `new:<type>` | NEW | yes (inject only, not redirectable) |
| `constant:"<text>"` / `constant:<int>` | CONSTANT | yes |

### 1.4 Callback binding caveats

- `inject` inserts `[load args][invokestatic callback]` at matched sites; stack-neutral, no local writes.
  Cancellable head inject returns a boolean and emits a forward branch + full frame; only sound at
  `head`, refused in constructors and when a branch already targets offset 0.
- `redirect` rewrites INVOKE/FIELD get/put/NEW sites to a static callback whose descriptor matches
  the site's stack shape. `new` is matched/injectable but NOT redirectable (verifier requires the
  `new` object to be initialized by its `<init>`).
- `return` runs `callback(args..., value)` before every return, leaves result on stack.
- `arg` parks higher args in fresh locals, callback replaces the arg, reloads.
- `constant` runs `callback(value)` right after the constant is pushed.
- `overwrite` replaces the whole method body with `[load args][invokestatic callback][return]`,
  dropping old code, exception table and stack map.

## 2. Rule -> Lunar mixin -> transformer primitive -> helper callback

Columns: `rule` (as written), `Lunar mixin / source` (research/59 ref), `primitive` (transformer.rs),
`helper` (callback that must exist or TODO).

| # | rule (abbreviated) | Lunar mixin / source | primitive | helper (TODO if not yet) |
|---:|---|---|---|---|
| 1 | `mixin=ave#av()V:head:...onFrame` | `vdxpdwrysclyhe`/frame loop HEAD (59 L571) | inject head | `ojbs.Hooks.onFrame` TODO |
| 2 | `mixin=ave#b()Lbfw;:head:...onGetFramebuffer:cancellable` | HUD caching framebuffer (59 L573) | inject head cancellable | `ojbs.Hooks.onGetFramebuffer` TODO |
| 3 | `mixin=ave#a(Laxu;)V:invoke:ave#o()V` | displayGuiScreen (59 L577) | inject invoke | `ojbs.Hooks.onDisplayGuiScreen` TODO |
| 4 | `mixin=ave#ax()V:head:...onClickMouse` | rightClickMouse (59 L587) | inject head | `ojbs.Hooks.onClickMouse` TODO |
| 5 | `mixin=ave#aw()V:head:...onClickMouse` | clickMouse (59 L587) | inject head | same |
| 6 | `mixin=ave#b(Z)V:head:...onSendClickBlock` | sendClickBlockToController (59 L587) | inject head | `ojbs.Hooks.onSendClickBlock` TODO |
| 7 | `mixin=ave#Z()V:head:...onDispatchKeypresses` | dispatchKeypresses (59 L590) | inject head | `ojbs.Hooks.onDispatchKeypresses` TODO |
| 8 | `mixin=ave#e()V:head:...onRefreshResources` | refreshResources (59 L592) | inject head | `ojbs.Hooks.onRefreshResources` TODO |
| 9 | `mixin=ave#a(Lbmj;)V:head:...onDrawSplash:cancellable` | drawSplashScreen (59 L593) | inject head cancellable | `ojbs.Hooks.onDrawSplash` TODO |
| 10 | `mixin=ave#g()V:head:...onShutdown` | shutdownMinecraftApplet (59 L594) | inject head | `ojbs.Hooks.onShutdown` TODO |
| 11 | `mixin=ave#J()J:head:...onGetSystemTime:mode=return` | getSystemTime (59 L595) | return/ModifyReturnValue | `ojbs.Hooks.onGetSystemTime` TODO |
| 12 | `member=ave#interface:ojbs/MinecraftBridge` | 3 Lunar bridge interfaces (59 L567) | interface merge | n/a (interface class) |
| 13 | `mixin=avo#a(F)V:head:...onRenderOverlay` | renderGameOverlay HEAD (59 L730) | inject head | `ojbs.Hooks.onRenderOverlay` TODO |
| 14 | `mixin=avo#a(F)V:return:...onRenderOverlayReturn` | renderGameOverlay RETURN (59 L730) | inject return | `ojbs.Hooks.onRenderOverlayReturn` TODO |
| 15 | `mixin=avo#c()V:head:...onHudTick` | updateTick (59 L735) | inject head | `ojbs.Hooks.onHudTick` TODO |
| 16 | `mixin=avo#d(Lavr;)V:head:...onRenderPlayerStats` | renderPlayerStats (59 L732) | inject head | `ojbs.Hooks.onRenderPlayerStats` TODO |
| 17 | `mixin=avo#a(Lavr;F)V:head:...onRenderTooltip` | renderTooltip (59 L732) | inject head | `ojbs.Hooks.onRenderTooltip` TODO |
| 18 | `mixin=avo#a(Lauk;Lavr;)V:head:...onRenderScoreboard` | renderScoreboard (59 L732) | inject head | `ojbs.Hooks.onRenderScoreboard` TODO |
| 19 | `member=avo#interface:ojbs/GuiIngameBridge` | 2 Lunar interfaces (59 L736) | interface merge | n/a |
| 20 | `mixin=axu#k()V:head:...onMouseInput` | handleMouseInput (59 L748) | inject head | `ojbs.Hooks.onMouseInput` TODO |
| 21 | `mixin=axu#a(CI)V:head:...onKeyTyped` | keyTyped (59 L748) | inject head | `ojbs.Hooks.onKeyTyped` TODO |
| 22 | `mixin=axu#a(III)V:head:...onMouseClicked` | mouseClicked (59 L744) | inject head | `ojbs.Hooks.onMouseClicked` TODO |
| 23 | `mixin=axu#l()V:head:...onKeyboardInput` | handleKeyboardInput (59 L744) | inject head | `ojbs.Hooks.onKeyboardInput` TODO |
| 24 | `mixin=axu#p()V:head:...onHandleInput` | handleInput (59 L744) | inject head | `ojbs.Hooks.onHandleInput` TODO |
| 25 | `mixin=axu#a(IIF)V:head:...onDrawScreen` | drawScreen (59 L741) | inject head | `ojbs.Hooks.onDrawScreen` TODO |
| 26 | `mixin=axu#a(Lave;II)V:head:...onSetWorldAndResolution` | setWorldAndResolution (59 L744) | inject head | `ojbs.Hooks.onSetWorldAndResolution` TODO |
| 27 | `member=axu#interface:ojbs/GuiScreenBridge` | interface merge (59 L745) | interface merge | n/a |
| 28 | `mixin=bcy#a(Lhu;)V:head:...onTimeUpdate` | handleTimeUpdate (59 L717) | inject head | `ojbs.Hooks.onTimeUpdate` TODO |
| 29 | `mixin=bcy#a(Lfy;)V:head:...onChat` | handleChat (59 L718) | inject head | `ojbs.Hooks.onChat` TODO |
| 30 | `mixin=bcy#a(Lgg;)V:head:...onCustomPayload` | handleCustomPayload (59 L718) | inject head | `ojbs.Hooks.onCustomPayload` TODO |
| 31 | `mixin=bcy#a(Lgf;)V:head:...onSetSlot` | handleSetSlot (59 L720) | inject head | `ojbs.Hooks.onSetSlot` TODO |
| 32 | `member=bcy#interface:ojbs/INetHandlerPlayClientBridge` | 2 interfaces (59 L721) | interface merge | n/a |
| 33 | `mixin=bfk#a(FJ)V:head:...onUpdateCameraAndRender` | updateCameraAndRender (59 L628) | inject head | `ojbs.Hooks.onUpdateCameraAndRender` TODO |
| 34 | `mixin=bfk#b(FJ)V:head:...onRenderWorld` | renderWorld (59 L630) | inject head | `ojbs.Hooks.onRenderWorld` TODO |
| 35 | `mixin=bfk#a(IF)V:head:...onSetupFog` | setupFog (59 L627) | inject head | `ojbs.Hooks.onSetupFog` TODO |
| 36 | `mixin=bfk#f(F)V:head:...onOrientCamera` | orientCamera (59 L631) | inject head | `ojbs.Hooks.onOrientCamera` TODO |
| 37 | `mixin=bfk#i(F)V:head:...onUpdateFogColor` | updateFogColor (59 L634) | inject head | `ojbs.Hooks.onUpdateFogColor` TODO |
| 38 | `mixin=bfk#a(FZ)F:head:...onGetFOV:mode=return` | getFOVModifier (59 L635) | return | `ojbs.Hooks.onGetFOV` TODO |
| 39 | `mixin=bfk#c(F)V:head:...onRenderRainSnow` | renderRainSnow (59 L637) | inject head | `ojbs.Hooks.onRenderRainSnow` TODO |
| 40 | `mixin=bfk#d(F)V:head:...onHurtCamera` | hurtCameraEffect (59 L638) | inject head | `ojbs.Hooks.onHurtCamera` TODO |
| 41 | `mixin=bfk#a(IFJ)V:head:...onRenderWorldPass` | renderWorldPass (59 L639) | inject head | `ojbs.Hooks.onRenderWorldPass` TODO |
| 42 | `member=bfk#interface:ojbs/EntityRendererBridge` | 1 interface (59 L624) | interface merge | n/a |
| 43 | `mixin=ek/channelActive(...):head:...onChannelActive` | channelActive (59 L790) | inject head | `ojbs.Hooks.onChannelActive` TODO |
| 44 | `mixin=ek/channelInactive(...):head:...onChannelInactive` | channelInactive (59 L790) | inject head | `ojbs.Hooks.onChannelInactive` TODO |
| 45 | `mixin=ek#a(Lff;)V:head:...onSendPacket` | sendPacket (59 L791) | inject head | `ojbs.Hooks.onSendPacket` TODO |
| 46 | `member=ek#interface:ojbs/NetworkManagerBridge` | 1 interface (59 L789) | interface merge | n/a |
| 47 | `mixin=bfr#a(J)V:head:...onUpdateChunks` | updateChunks (59 L648) | inject head | `ojbs.Hooks.onUpdateChunks` TODO |
| 48 | `mixin=bfr#a(Lpk;Lbia;F)V:head:...onRenderEntities` | renderEntities (59 L651) | inject head | `ojbs.Hooks.onRenderEntities` TODO |
| 49 | `mixin=bfr#a(FI)V:head:...onRenderSky` | renderSky (59 L653) | inject head | `ojbs.Hooks.onRenderSky` TODO |
| 50 | `mixin=bfr#a(Lpk;DLbia;IZ)V:head:...onSetupTerrain` | setupTerrain (59 L655) | inject head | `ojbs.Hooks.onSetupTerrain` TODO |
| 51 | `member=bfr#interface:ojbs/RenderGlobalBridge` | 1 interface (59 L645) | interface merge | n/a |
| 52 | `mixin=bjl#a(Lpr;DDDFF)V:head:...onRenderLiving` | doRender (59 L698) | inject head | `ojbs.Hooks.onRenderLiving` TODO |
| 53 | `mixin=bjl#a(Lpr;)Z:head:...onCanRenderName:mode=return` | canRenderName (59 L700) | return | `ojbs.Hooks.onCanRenderName` TODO |
| 54 | `mixin=bjl#a(Lpr;FFFFFFF)V:head:...onRenderLayers` | renderLayers (59 L702) | inject head | `ojbs.Hooks.onRenderLayers` TODO |
| 55 | `mixin=bjl#a(Lpr;FZ)Z:head:...onSetBrightness:mode=return` | setBrightness (59 L704) | return | `ojbs.Hooks.onSetBrightness` TODO |
| 56 | `member=bjl#interface:ojbs/RendererLivingBridge` | 2 interfaces (59 L695) | interface merge | n/a |
| 57 | `mixin=bln#a(Lbet;DDDFF)V:head:...onRenderPlayer` | doRender (59 L754) | inject head | `ojbs.Hooks.onRenderPlayer` TODO |
| 58 | `mixin=bln#b(Lbet;)V:head:...onRenderRightArm` | renderRightArm (59 L761) | inject head | `ojbs.Hooks.onRenderRightArm` TODO |
| 59 | `mixin=bln#c(Lbet;)V:head:...onRenderLeftArm` | renderLeftArm (59 L761) | inject head | `ojbs.Hooks.onRenderLeftArm` TODO |
| 60 | `mixin=bln#d(Lbet;)V:head:...onSetModelVisibilities` | setModelVisibilities (59 L758) | inject head | `ojbs.Hooks.onSetModelVisibilities` TODO |
| 61 | `mixin=bln#a(Lbet;F)V:head:...onPreRenderPlayer` | preRenderCallback (59 L759) | inject head | `ojbs.Hooks.onPreRenderPlayer` TODO |
| 62 | `member=bln#interface:ojbs/RenderPlayerBridge` | 2 interfaces (59 L751) | interface merge | n/a |
| 63 | `mixin=avn#a(CZ)F:head:...onRenderChar:mode=return` | renderChar (59 L768) | return | `ojbs.Hooks.onRenderChar` TODO |
| 64 | `mixin=avn#a(Ljava/lang/String;Z)V:head:...onRenderStringAtPos` | renderStringAtPos (59 L770) | inject head | `ojbs.Hooks.onRenderStringAtPos` TODO |
| 65 | `mixin=avn#b(CZ)F:head:...onRenderUnicodeChar:mode=return` | renderUnicodeChar (59 L770) | return | `ojbs.Hooks.onRenderUnicodeChar` TODO |
| 66 | `member=avn#interface:ojbs/FontRendererBridge` | 3 interfaces (59 L765) | interface merge | n/a |
| 67 | `mixin=bjh#a(Lpk;DDDFF)V:head:...onRenderItem` | RenderItem (59 #9) | inject head | `ojbs.Hooks.onRenderItem` TODO |
| 68 | `member=bjh#interface:ojbs/RenderItemBridge` | 1 interface (59 L115) | interface merge | n/a |
| 69 | `member=adm#interface:ojbs/WorldBridge` | 3 interfaces (59 L118) | interface merge | n/a |
| 70 | `member=amy#interface:ojbs/ChunkBridge` | 1 interface (59 L119) | interface merge | n/a |
| 71 | `member=bda#interface:ojbs/PlayerControllerBridge` | 1 interface (59 L121) | interface merge | n/a |
| 72 | `member=bew#interface:ojbs/EntityPlayerSPBridge` | 1 interface (59 L117) | interface merge | n/a |
| 73 | `member=bpx#interface:ojbs/SoundManagerBridge` | 1 interface (59 L124) | interface merge | n/a |

Coverage: 73 rules across 16 classes (10 from research/59 build order + 6 extras). All are HEAD/invoke/return/interface primitives.

## 3. Coverage count

- Classes touched: 16 (of 323 Lunar targets).
- Rules: 73 (58 mixin= inject/return + 15 member= interface).
- Helper callbacks required: 56 distinct `ojbs.Hooks.*` methods, all TODO (must be implemented in the hook class; none exist yet).
- Interface classes required: 16 `ojbs/*Bridge` interfaces (must be defined).

## 4. What cannot be expressed yet (gaps)

From research/59 section 10.1 and transformer.rs current state:

1. **Shift AFTER on INVOKE.** Lunar uses `shift=AFTER` (e.g. displayGuiScreen un-press keys after
   `setIngameNotInFocus`). The transformer `inject` has no `shift` option; only `ordinal`. The rule
   above targets the invoke with `ordinal=0` and injects BEFORE; an AFTER shift requires a new
   option or targeting the next instruction's frame.
2. **`@WrapOperation` / `@WrapWithCondition` / `@WrapMethod` (423 uses).** Requires a generated
   helper method in the target class plus a call-site rewrite. Not supported by `member=`/
   `mixin=`. Rules for wrap-heavy hooks (runGameLoop x4, setupFog x18) are omitted.
3. **`@ModifyExpressionValue` / `@ModifyVariable` / `@ModifyArg(s)` / `@ModifyConstant` (201 uses).**
   Operand modification primitives (`arg`/`constant` modes exist for single invoke/constant;
   expression-level modification does not).
4. **`@Overwrite` (38 on vanilla).** `overwrite` mode exists but replaces the whole method body
   with a single callback call + return; cannot carry the original body's side effects unless the
   callback re-implements the method. Full replacement (FontRenderer, handleTimeUpdate) not
   expressible as a faithful port.
5. **`@Unique` methods/fields (313/284).** `member=` can add a method/field, but the generated
   method is a thin trampoline to a static callback; cannot add stateful helpers or fields with
   initializers beyond the form. Multiple `@Unique` members per class need many rules (cap 64 rules
   total vs 323 classes).
6. **`@Accessor` / `@Invoker` (40).** No generated accessor/invoker primitive.
7. **`@Final` / `@Mutable` (348).** No access-flag edit primitive.
8. **Field redirects (`@Redirect FIELD`, 149 redirects).** `redirect_invocation` handles invokes only;
   no `redirect_field` rule. biu RenderManager field redirects omitted.
9. **Interface merge default methods.** `member=interface` adds the interface to `implements` but
   does not supply default method bodies; Lunar's bridge interfaces may require defaults.
10. **Cancellable inject frame at offset 0.** Most methods have no explicit StackMapTable frame at
    the first instruction; `insert_before_frame` refuses offset 0 unless a frame exists. Needs the
    implicit-initial-frame extension (research/59 L613).
11. **`@Redirect` on `new` (NEW).** Not redirectable by design (verifier); must redirect the
    constructor invoke instead. No rule emitted.
12. **Scale/caps.** 64 rules max vs 73 rules here already exceeds `MAX_RULES`; 4 transforms per
    class vs 32 mixins on `ave`; 4 KiB inserted per method. The rule table must become a compiled
    per-class patch program or caps must scale (research/59 L1203).
13. **Method-name resolution for OptiFine-suffixed methods** (`$v1_8`, `$optifine`). Rules target
    vanilla notch names; OptiFine-added methods cannot be referenced without OptiFine applied first.
14. **`@Inject` with `@Share`/`LocalRef` locals.** Callback binding cannot capture or write locals
    beyond the target method's parameters; `@Share("lazyAmt")` style injects omitted.

## 5. Notes

- All helper callbacks are named `ojbs.Hooks.<name>` and are assumed to be `public static` methods
  in `ojbs/Hooks` with descriptors derived per mode (section 1.1). They do not exist yet; each is
  a TODO for the hook-class worker.
- Rules are grouped by notch class name and sorted; one rule per line; `#` comments.
- No game was run; rules derived from research/59 and the transformer.rs documented syntax.