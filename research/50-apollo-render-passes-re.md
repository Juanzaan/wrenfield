# 50 - Apollo in-world 3D render passes: implementation-grade RE

Read-only research desk, 2026-12-18/19. Sources mined offline: `%TEMP%\lunar-re` (19,499 classes extracted from
`%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar`), Vineflower decompiles under
`%TEMP%\swarm\apollo-render\`, `javap -p -constants` signatures, and the earlier maps
`research/02-render-ui-architecture.md`, `14-apollo-render-map.md`, `25-render-pipeline-bible.md`,
`34-lunar-apollo-rendering-re.md`, `46-lunar-gap-register.md`, `49-gap-verification.md`. Nothing under `crates/`,
`java/` or existing `research/*.md` was modified.

Tags: **[LOCAL]** = observed on this machine in the artifact (decompiled source or javap signature).
**[INFERRED]** = deduction from names/signatures/options, not observed running.

Method: javap over candidate classes, then string sweeps for constant-pool class references to locate event
consumers and fire sites, then Vineflower on whole packages (`store_hologram`, `render_hologram`, `marker`,
`render_nametag`, `apollo_handlers`, `events`, `glow`) into scratch. Obfuscated names are written as-is with a role
label.

## 0. The Lunar event architecture (what a hook actually is)

Lunar does not override vanilla renderers. It patches them at load time through **Ichor/Mixin** and fires typed
**events** from the patched code. The event classes live in
`com.moonsworth.lunar.client.bxsnzbdupcdlde.ivkaurthiagujx.*`; modules subscribe with
`handle(EventClass.class, consumer)` on the `rryjgwqvmdohei` base (HUD/mod framework). The vanilla side is
exposed through **bridge interfaces** in `com.moonsworth.lunar.dqzijtbjmcqnnv.*` with `bridge$` method names.
This is exactly the shape our JVMTI agent should imitate: one entry hook, one event object, modules as consumers.
[LOCAL]

## 1. Per-entity 3D hook

### 1.1 What Lunar uses [LOCAL]

Event family: `...ivkaurthiagujx.vxnamlsmmajwuk.iqtqytsurfdccs` (abstract) with two concrete passes:

| class | role | payload accessors |
|---|---|---|
| `iqtqytsurfdccs$kwlxfwneyrgeuh` | mutable model pass (can add hidden pieces) | `lwfqflyjpcnqpy()` -> `...upqgnflyzdcxvp.hntxjibqojzetv` (entity), `jkxxanddlsxtpo()` -> `...xumrekskailtal.lmducewtogpvpi` (model), `krepnljlkiaobr()` -> `float` partial ticks |
| `iqtqytsurfdccs$kgnssbvvriifuq` | read-only pass | same three accessors, no mutable sets |

`kwlxfwneyrgeuh` adds two mutable `EnumSet<n>eizeiwqqgntflx` sets (`xllxnuemmchmpt()` = hidden parts,
`yfvckqytptijly()` = second mask); the enum `eizeiwqqgntflx` = `HEAD, TORSO, LEFT_ARM, RIGHT_ARM, LEFT_LEG,
RIGHT_LEG` [LOCAL].

Bridge types (javap [LOCAL]):
- `hntxjibqojzetv` (entity): `bridge$getEntityId()`, `bridge$getUniqueID()`, `bridge$isSpectator()`,
  `bridge$isInvisible()`, `bridge$isUsingItem()`, `bridge$isRiding()`, `bridge$showHat/Jacket/Cape/...()`,
  `bridge$getSkinType()`, `bridge$getBoundingBox()`, plus Lunar-only cosmetic/cape/emote hooks.
- `djuzarehvapzhn` (living entity): `bridge$isInvisibleToPlayer()`, `bridge$isGlowing()`, `bridge$getScale()`,
  `bridge$setLunarScale(float)`, `bridge$hasRedOverlay()`, `bridge$getHurtTime()`, `bridge$getDeathTime()`,
  `bridge$isBaby()`, `bridge$isInWater/Lava()`, `bridge$getHeadItem()`.
- `lmducewtogpvpi` (humanoid model): `bridge$bipedHead/Headwear/Body/RightArm/LeftArm/RightLeg/LeftLeg()`,
  every one returning a `yoppwxfbekiprb` part wrapper.

Consumers found by constant-pool sweep [LOCAL]: `...cozxcfjlhatwtv.epcsgsgzhkcavy` (limb) and
`...fezrnkshcocqyz.ptqluowbnpxkso.jmkmslxjuxulpd` (cosmetics; reads the masks to add hidden armor pieces).

### 1.2 Vanilla mapping and hook point

The vanilla classes are not in this jar (Lunar's multiver jar ships only its own classes; vanilla is supplied by
the game jar), so hierarchy/overrides were confirmed against the repo's earlier javap desk
`research/02-render-ui-architecture.md` §1.4, §3 and `research/25-render-pipeline-bible.md` §4-5 [LOCAL there]:

- `biu` = **RenderManager** (`biu.a(pk,DDDFFZ)Z` = the per-entity dispatcher `renderEntityWithPosYaw`;
  `biu.o/p/q` = renderPosX/Y/Z; `biu.e/f` = playerViewY/X; `biu.h/i/j` = viewer pos).
  Note: the ticket's hint "biu = RendererLivingEntity" is wrong for 1.8.9; the repo evidence says RenderManager.
- `biv.a(pk,DDDFF)V` = `Render.doRender` (generic entity render).
- `bln.a(bet,DDDFF)V` = `RenderPlayer.doRender` (player render; sneaking offset `-0.125` inside).
- `bjl` = `RendererLivingEntity` (the model-render base that owns `ModelBase` parts).

What the event arguments give you at `biu.a` entry [LOCAL/INFERRED]: the entity `pk`, camera-relative
`double x, y, z` (already interpolated), `float yaw`, `float partialTicks`, `boolean` flag. The entity's
`ModelRenderer` transform happens *inside* the renderer, so entry is "before model", exit is "after model".

### 1.3 What our implementation should do

- Add a `HookKind::EntityRender` next to the existing Chat/PayloadIn/PayloadOut/Tick/Frame kinds
  (`crates/ojbs-agent/src/hooks.rs`), armed on `biu` method `a` descriptor `(Lpk;DDDFFZ)Z`, with an optional
  second arm on `bln.a(Lbet;DDDFF)V` for player-only work and `biv.a(Lpk;DDDFF)V` for generic entities.
- The callback payload should mirror Lunar's event: `entity_id: i32`, `uuid`, `model: Option<model handle>`,
  `partial_ticks: f32`, `x/y/z` camera-relative. Keep it lean (no disk I/O), cache JNI ids, clear exceptions,
  fail-safe disable - the same rules as the existing agent callbacks.
- `before`/`after` is entry/exit of `biu.a`; for per-part work use the model pass (`pskrcdgxkmuhtl` analogue,
  see §11) rather than re-walking the entity.
- Effort M. This is the register-46 top item and unblocks items 2-7 below.

## 2. Hologram billboard text

Class `com.moonsworth.lunar.client.szqtukmelnhzeu.pxxdmchpdogivc.hjluqvdfpijurq.pwqodmcustedio`
extends `rryjgwqvmdohei`, id `"SERVER_HOLOGRAMS"`. Data record
`...hjluqvdfpijurq.eckxdxkenottcy`. [LOCAL]

Subscriptions (`<init>`):
```java
this.handle(atmkqejldwehou.class, e -> this.fjgbmvzblbywws(e.mzxwoynjpwezxd(), false));
this.handle(ezvdycctocufau.class, e -> this.fjgbmvzblbywws(e.mzxwoynjpwezxd(), true));
```
`atmkqejldwehou` = post world render, `ezvdycctocufau` = pre world render [LOCAL names; pre/post semantics
carried from research/34]. `mzxwoynjpwezxd()` is the `MatrixStack` (`povizmdrmipxwd`).

Data record fields (private, Lombok getters) [LOCAL]:
```java
String olrlyhsisfsspr;          // getId()
Component[] wyigjnbsufgnuz;     // luspjydfzoxwug() lines
double phhnowozhlbguw, qseoykdbiwhbyu, gxvjrbyhtrawio; // getX/getY/getZ world pos
boolean ozndeysgmygugu;          // isShowThroughWalls()
boolean nkqaccsszrtpuk;         // obcntnoojawrcg() -> text shadow
boolean mvgtewcbvtnbco;          // isBackground()
boolean kzereccjndroqi;         // gxysttvrpiyoum() -> see-through text flag passed to drawString3D
```

Per-line placement (`ilhwwunisgrxbs`) [LOCAL]:
```java
for (int i = lines.length - 1; i >= 0; i--) {
   Component line = lines[lines.length - i - 1];       // line[0] is the TOP line
   float x = (float)(h.getX() - dispatcher.bridge$renderPosX());
   float y = (float)(h.getY() + 1.0 + i * 0.25F - dispatcher.bridge$renderPosY());
   float z = (float)(h.getZ() - dispatcher.bridge$renderPosZ());
   dnbpwawldosrnu(stack, line, x, y, z, h.obcntnoojawrcg(), h.isBackground(), throughWallsPass);
}
```
So: `y = loc.y + 1.0 + i*0.25` (0.25 blocks per line), first line highest, camera-relative by render pos.
Only entries with `isShowThroughWalls() == throughWallsPass` are drawn in a pass: through-walls holograms
render in the pre-world pass (empty depth buffer = visible through blocks), normal ones post-world.

Transform and scale (`dnbpwawldosrnu`) [LOCAL]:
```java
float s = 1.6F;
float f = 0.016666668F * s;            // 0.026666669
stack.push();
stack.translate(x, y, z);
stack.rotate(-playerViewY, 0,1,0);
stack.rotate(playerViewX, 1,0,0);
stack.scale(-f, -f, f);
font.bridge$drawString3D(stack, line, -font.bridge$getStringWidth(line)/2.0F, 0.0F, -1, shadow);
```
Background quad (same method, drawn in the first call only) [LOCAL]:
```java
int w = (int)(font.getStringWidth(line) / 2.0F);
BufferBuilder b = stack.begin(TRIANGLE_STRIP?); // aerykxgimdbxzo.evsymlgirpesxd
b.pos(-w-1, -1.0, 0.05).color(0,0,0,0.25F).end();
b.pos(-w-1,  8.0, 0.05).color(0,0,0,0.25F).end();
b.pos( w+1, -1.0, 0.05).color(0,0,0,0.25F).end();
b.pos( w+1,  8.0, 0.05).color(0,0,0,0.25F).end();
b.end(BATCHED);
```
Call order per pass: `ilhwwunisgrxbs(stack, throughWalls, false)` then `(..., true)`; the `false` call draws only
backgrounds (for entries with `isBackground()`), the `true` call draws only text. `stack.pop()` after the loop.

What our implementation should do: add `crates/ojbs-core/src/apollo/hologram.rs` decoding
`DisplayHologramMessage { id, Location, lines[], show_through_walls, background, shadow? }` and a
`HologramRenderer` that draws at `y + 1 + i*0.25`, scale `0.02666667`, centered
(`-fontWidth/2`), optional black `0.25` alpha background `x∈[-w/2-1,w/2+1] y∈[-1,8] z=0.05`, through-walls =
pre-world pass. Effort S; this is the cheapest world-space Apollo module.

## 3. Marker billboard + style

Renderer `...nfqkzzifmvsonp.vqfczgqwqhxwyp.dtjnlfykkcrtie` (33 KB), record
`...vqfczgqwqhxwyp.uehgkdhrbwnukv`, style `...vqfczgqwqhxwyp.lchmaljpxkimzb`, list store
`...vqfczgqwqhxwyp.crlwyxbtjdckbg`. [LOCAL]

Cap and constants (`crlwyxbtjdckbg`) [LOCAL]:
```java
private static final int bmdwrcqlausqfn = 12;              // marker list cap
public static final double peiwyckcncxffx = Math.sqrt(3.0); // 1.7320508
double range = mc.gameSettings.getRenderDistance() * 16.0 * peiwyckcncxffx; // world cull radius
```

World-scale computation (`dtjnlfykkcrtie.amnyhfxgshgoea`) [LOCAL]:
```java
double x = round(marker.x * guiScale) / guiScale;     // snap to GUI pixel
double y = round(marker.y * guiScale) / guiScale;
float hover = this.zsabgabmegnhgh.ciijxzrncwyzom();   // 0..1 eased
float s = (style.scale() + 0.05F) * (1.0F + hover * 0.25F);
s -= distance / 325.0F;                                // fixed falloff divisor, not a cull
s /= guiScale;
s *= 2.0F;
stack.scale(s, s, 1.0F);
```
So `325.0f` is a **distance scale falloff**, not the cull. The actual cull is chunk-based
(`fkoqxmoosrnhhe`) [LOCAL]:
```java
int dx = |floor(x/16) - floor(viewX/16)|; dy = ...; dz = ...;
return max(dx, dz) <= renderDistance && dy <= renderDistance;
```

Text and icon layout (`lrcimcskiygtfy`, `dgxjwhsyqwmfap`) [LOCAL]:
- Line width accumulator `w`; owner icon `8.0F` when the owner line is enabled; head/entity icon
  advances `9.5F`; description text width from `lchmaljpxkimzb.eclygaogzrxrsw(dist, COMPACT_WRAPPED|PLAIN)`.
- Text alpha: `int a = 186 + 69 * hover` -> `color = 16777215 | a << 24` (0.729 -> 1.0 alpha on hover).
- Icon: item/block drawn at `scale(0.5)` via `stack.renderItem`, player head drawn `8x8` at `0.8` scale from the
  skin texture, entity icon `8x8` from a cached entity render, fallback `"?"` glyph.
- Background: `hidzgdhqlmvsfi` draws a rounded rect `(x1, -1, x2, 8)` with the configured background color.
- Flag styles (`xeokcrkslznepw`, static): `NORMAL` = square rotated 45 deg; `DANGER` = triangle drawn from
  `sqrt(3)` geometry + `"!"`; `INFO` = 1.25-scaled diamond + `"!"`; `INTEREST` = diamond + `"?"`;
  alpha modulated by `dqxjfwslanjjcb(color, hover)` = `alpha += (1-alpha)*hover`.
- Hover animation: `lwfxeymofxeown(250L)` timer, mouse within ±5 px of center (scaled), starts/stops the timer;
  marker scale uses the eased value; hover state also gates per-field display conditions
  (`jaxnmbirgmjwkw`: `NEVER`, `ALWAYS`, or `HOVER_ONLY` via `rmqztxmrclbtxi`).

What our implementation should do: decode `DisplayMarkerMessage` (style struct kept whole), store `id -> Marker`
with a 12-entry cap, draw a camera-facing icon quad + owner/distance lines, apply
`scale = (styleScale + 0.05) * (1 + hover*0.25) - distance/325`, cull by chunk render distance, text alpha
`186 + 69*hover`. Effort M.

## 4. Nametag override

Renderer `...pxxdmchpdogivc.awfpdlasvsovvz.lulbodvwgaxcmm` extends `rryjgwqvmdohei`, id
`"SERVER_CUSTOM_NAMEPLATE"`. Store `...ptqluowbnpxkso.tthkwomipfaaff` = `Map<UUID, List<Component>>`. [LOCAL]
```java
this.handle(rxwokxqylhvcll.class, this::cyzvexmvojvshd);
private void cyzvexmvojvshd(rxwokxqylhvcll e) {
   if (!e.isCancelled() && djklbbocncmuba.active()) {
      if (e.umkcgdtfkiccyh() instanceof hntxjibqojzetv ent) {
         UUID id = ent.bridge$getUniqueID();
         List<Component> lines = store.get(id);
         if (lines != null) { e.getLines().clear(); e.getLines().addAll(lines); }
      }
   }
}
```
Event `rxwokxqylhvcll` fields/methods [LOCAL]: `getX/getY/getZ` (double), `getLines()` (List<Component>),
`vazumetsfuqkwu()` (a second Component), `umkcgdtfkiccyh()` (MatrixStack), `setX/setY/setZ(double)`,
`umzclpsulrpcsr(double)` (scale), `mgrtunqynbbght(List<Component>)`. It extends `kmmpqqxydzobql`
(cancellable event). There is **no visibility-override field in this build** - the proto has one but the 1.8.9
event only replaces lines [LOCAL]; research/34's "force shown/hidden" claim is not backed by this event.

What our implementation should do: `uuid -> Vec<Component>` in the Apollo bus, hook the nametag render event,
clear + addAll, reset clears the map. Effort M.

## 5. Glow entity outline

Handler `...cozxcfjlhatwtv.somapurnbyezcx` extends `omfzrcblxqmhyp`, name `"glow"`. [LOCAL]
```java
public static final int pnxquiqlybmdrb = Integer.MIN_VALUE;   // "no color" sentinel
private final Object2IntMap<UUID> kaviyxoagoeybm = new Object2IntOpenHashMap();
// OverrideGlowEffect: put(uuid, color) or put(uuid, MIN_VALUE) when hasColor()==false
// ResetGlowEffect: removeInt(uuid); ResetGlowEffects: clear()
public boolean rujwqnwweupsfc(khrvhptadvehie e) { return map.containsKey(e.bridge$getUniqueID()); }
public int vqexvslzngwlsj(khrvhptadvehie e) { return map.getInt(e.bridge$getUniqueID()); }
```
Exposure to the render path is a service interface
`com.moonsworth.lunar.client.piqhypuuolvwsw.ippryugngmnwlj.haxnhceqoucqtq`
(`rujwqnwweupsfc`, `vqexvslzngwlsj`, constant `kzirdvjvlqcmfl = Integer.MIN_VALUE`) implemented by
`...cozxcfjlhatwtv.dibnvjbanrdlyi`, which resolves the module through
`rcbefujmxdxvps...flatMap(m -> m.utkzhywpvnifdb(GlowModule.class))`. [LOCAL]

No outline shader/framebuffer class references these methods in this jar; the consumer is patched vanilla
render code (mixin) outside the extract, so **stencil vs shader path is not observable here** [INFERRED/unknown].
The repo's earlier guess (research/14 §3) was a stencil silhouette; that stays a guess.

What our implementation should do: `uuid -> i32 color` with `i32::MIN` sentinel in the bus; a stencil-based
player outline (draw entity silhouette to stencil, then a scaled outline quad in the color) as the MVP;
through-wall and soft edge later. Effort L.

## 6. Limb / body-part hide masks

Handler `...cozxcfjlhatwtv.epcsgsgzhkcavy` extends `omfzrcblxqmhyp`, name `"limb"` [LOCAL]:
```java
private final Map<UUID, Set<com.lunarclient.apollo.module.limb.ArmorPiece>> kkqkgumrqurjwb;
private final Map<UUID, Set<com.lunarclient.apollo.module.limb.BodyPart>>   jkekeychzrrkri;
this.handle(...vxnamlsmmajwuk.pskrcdgxkmuhtl.class, ...);                       // model/armor part pass
this.handle(...vxnamlsmmajwuk.iqtqytsurfdccs$kwlxfwneyrgeuh.class, ...);         // entity model pass
// onEnable/onDisable clear both maps
```
In the model pass it checks `xqjpvupnwspita.CURRENT` (a version gate constant `1835204608`) and
`bridge$isMainModel()`, then adds hidden parts to the event's sets. [LOCAL]

Model pass event `pskrcdgxkmuhtl` fields [LOCAL]: `scywopjjtlhiyr()` -> `ghqtkprcdbowtf.aokpawteptjxms`
(armor/equipment slot enum `MAINHAND, OFFHAND, FEET, LEGS, CHEST, HEAD`), `umkcgdtfkiccyh()` ->
`djuzarehvapzhn` (living entity wrapper) - wait, javap showed `...upqgnflyzdcxvp.djuzarehvapzhn` for the second
field, i.e. the same living-entity matrix/pose wrapper. (The constructor is
`pskrcdgxkmuhtl(aokpawteptjxms, djuzarehvapzhn)`.)

What our implementation should do: decode `HideBodyPartMessage { uuid, parts }` / `HideArmorPiecesMessage`
into `uuid -> bitmask`, then in the entity model callback skip the named `ModelRenderer`s (head/torso/arms/legs)
or armor layers. Effort M.

## 7. Coloured fire + entity overrides

Handlers [LOCAL names, decompiled package]: `...cozxcfjlhatwtv.dilncbhvotjklm` (colored fire) and
`...cozxcfjlhatwtv.jaerypggrlqaux` (rainbow sheep / flip entity). Both are `omfzrcblxqmhyp` modules that
subscribe to render events and keep per-uuid / per-entity-id state:
- colored fire: `sbnmvnvccaftky(UUID)` returns the stored `int` colour; the fire pass multiplies the fire quad
  colour by it [LOCAL method, INFERRED application].
- entity: `mfgkkrvgwzacmn(List, IntSet, Set, boolean)` is the apply method - an `IntSet` of entity ids
  (rainbow sheep) plus a `Set<UUID>` and a boolean (flip) [LOCAL signature, INFERRED semantics].

What our implementation should do: `uuid -> color` for fire, `IntSet` + `Set<UUID>` + flip flag for entity
overrides; apply at the entity hook (item 1) before the model render, tint the fire overlay, toggle the
180-degree pitch for flipped entities. Effort M.

## 8. Height limit, TNT countdown, vignette, inventory/chat buttons

Located, not yet decompiled in detail in this pass [LOCAL names from research/34 + our sweep]:
- height limit: handlers `ttzkihagbbooso` / `vllexrcsfwlhbg` -> HUD mod `plnlhmvjzbszyw.apylipmkzyomcv`
  (`ggkxoetiausxcb(limit, displayName)`), per-world `JsonObject` store, `int limit`, `mapName`.
- TNT countdown: `onlhvfujnfyrur` / `zabzeoywfnrpno` -> renderer `cfvgouqnicegfh.bmfritgxidonze`, fuse ticks
  per entity, text scale 0.5, default green `-16711936` (0xFF00FF00), clamp 0..80 (`tnt-ticks` default 80).
- vignette: `bcuhbnuygjvkpw` holds `Vignette` proto + `ResourceLocation` + boolean; fullscreen quad at opacity.
- inventory buttons: `blaqksqagslerc` with constants `176` (inventory width), `195`, `92`, `166`, `4`, `25`,
  `100`; chat buttons widget `...svaxwtalsguyuo.lzambnlpkbubhe` (24 px height, 16 px icon, 8 px padding,
  background alpha 0.15, two width clamps 400).

What our implementation should do: height limit = flat tinted quad at `y = limit` + HUD text box (Effort S);
TNT = billboard integer above the entity (Effort S, reuses the hologram billboard); vignette = fullscreen
textured quad at opacity (Effort S); inventory/chat buttons = widget map keyed by id around the 176x166
inventory (Effort M).

## 9. Cooldown HUD ring + notification toast

- cooldown handler `kbzzquhpbygmto`: HUD icon + radial arc + seconds per `CooldownStyle`; our side already has
  text-only `drawCooldowns` [LOCAL: our code, research/46 row]. Next: draw the icon quad and the arc from the
  style start/end colours, arc fraction = remaining/total. Effort S.
- notification handler `fakxpsidbyhmzo`: toast card upper right, icon + title + description, fade/slide over
  `display_time`; ours has `setNotification`/`drawNotifications` text only [LOCAL]. Next: card background,
  icon slot, fade in/out. Effort S.

## 10. Team HUD list + world markers

HUD panel `...nfqkzzifmvsonp.bjxfceymkxzugs.xlcokvfdwwrlbz.qdgrgmgyzirtly` over
`Map<UUID, fqyxmtwaasfwcn>` (name, server, Location, rank, online, avatar, duration) [LOCAL, research/34].
Options: `scale` (default 1.0, slider 0.5, x2), `teamColors`, `showHealth`, `dynamicHealthColor`,
`healthHighColor -11141291`, `healthMediumColor -171`, `lowHealthColor -43691`, `showDistance`,
`showInvisibilityPrefix "&b&o[I]"`, `showSneakingPrefix "&6&o[S]"`, `showTeamViewMarker`. Layout: 2 px padding,
white `16777215`, prefix slot `16`, distance factor `2.3`, marker lerps `0.5`/`0.25`. World marker draws on the
world event; the panel on the 2D event.

What our implementation should do: extend `setTeamMembers` to rows with prefix, distance, health colour; draw
the marker in world space via the billboard path. Effort M.

## 11. Bone-space cosmetic anchor

The model wrapper `yoppwxfbekiprb` exposes exactly the vanilla `ModelRenderer` state Lunar copies [LOCAL]:
```java
float bridge$getRotatePointX/Y/Z();  void bridge$setRotatePointX/Y/Z(float);
float bridge$getRotateAngleX/Y/Z();  void bridge$setRotateAngleX/Y/Z(float);
void bridge$setTextureOffsetX/Y(int);
boolean bridge$isVisible();          void bridge$setVisible(boolean);
Matrix4f bridge$applyTransformationsAndScale(Matrix4f);   // pivot + rotation -> matrix
void bridge$postRender(float);
void bridge$translateAndRotate(dsyiemeufrjqiy);
```
`lmducewtogpvpi` gives each part by name (`bridge$bipedHead()` etc.), so a cosmetic can be attached to
`head`, `body`, `rightArm`, ... by reading that part's pivot (`rotatePoint*`) and rotation (`rotateAngle*`),
composing them, and drawing the cosmetic quad in that space - instead of the fixed `anchor_y()` constants we
use today (research/46 row "Bone-space cosmetic anchor", partial).

What our implementation should do: in the entity model callback, read the target part's pivot+rotation through
the bridge (or directly off the `ModelRenderer` fields at our hook), build the 4x4, and place the cosmetic.
Effort M. This is the same hook as item 1.

## 12. Hook points for the JVMTI agent (concrete)

| purpose | vanilla target | descriptor | why |
|---|---|---|---|
| per-entity before/after | `biu` | `a(Lpk;DDDFFZ)Z` | one entry per entity, camera-relative coords, partial ticks |
| player-only | `bln` | `a(Lbet;DDDFF)V` | sneaking offset, player model |
| generic model | `biv` | `a(Lpk;DDDFF)V` | base renderer, all entities |
| nametag text | `biu` name render (`b`) or the Lunar nametag event consumer | `b(Lpk;F)V` [verify] | lines are mutable there |
| world 3D pass | `ave.h()` / world render events | - | billboard flush points |

Our agent today only has Chat/Payload/Tick/Frame hooks (`crates/ojbs-agent/src/hooks.rs`), and breakpoints arm
on `bcy` and `ave` only; adding an entity hook means a new `HookKind` plus arming on `biu`/`bln`/`biv`
(crates/ojbs-agent/src/lib.rs arming match). The transformer now supports method-body edits
(`crates/ojbs-agent/src/transformer.rs`), so both a breakpoint callback and an injected event call are possible.

## 13. Prioritized top-6

1. **Per-entity hook** (`biu.a(Lpk;DDDFFZ)Z`) - unblocks every other row. Effort M.
2. **Hologram billboard** - cheapest complete world-space module, geometry fully known
   (`y+1+i*0.25`, `0.02666667`, centered, bg quad). Effort S.
3. **Nametag override** - line replacement is a 20-line consumer once the hook exists. Effort M.
4. **Marker billboard** - richest Apollo renderer; scale/cull/alpha all read out. Effort M.
5. **Limb masks + bone-space anchor** - same model pass, two features. Effort M.
6. **Glow outline** - needs the stencil pass; the color store is already trivial. Effort L.

Coloured fire, entity overrides, height limit, TNT, vignette ride on 1-5 and are S each once the hook lands.

## 14. Evidence index

- `iqtqytsurfdccs`, `iqtqytsurfdccs$kwlxfwneyrgeuh`, `iqtqytsurfdccs$kgnssbvvriifuq` - event family and payload. [LOCAL]
- `pskrcdgxkmuhtl` - armor-slot model pass (`aokpawteptjxms` enum). [LOCAL]
- `rxwokxqylhvcll` - nametag event (`getLines`, `umkcgdtfkiccyh` MatrixStack, `umzclpsulrpcsr` scale). [LOCAL]
- `hntxjibqojzetv`, `djuzarehvapzhn`, `lmducewtogpvpi`, `yoppwxfbekiprb` - bridge interfaces. [LOCAL]
- `pwqodmcustedio`, `eckxdxkenottcy` - hologram renderer/record. [LOCAL]
- `dtjnlfykkcrtie`, `crlwyxbtjdckbg` (`bmdwrcqlausqfn = 12`, `peiwyckcncxffx = sqrt(3)`), `uehgkdhrbwnukv`, `lchmaljpxkimzb` - marker. [LOCAL]
- `lulbodvwgaxcmm`, `tthkwomipfaaff` - nametag renderer/store. [LOCAL]
- `somapurnbyezcx`, `haxnhceqoucqtq`, `dibnvjbanrdlyi` - glow store and service interface. [LOCAL]
- `epcsgsgzhkcavy`, `eizeiwqqgntflx` - limb masks. [LOCAL]
- `dilncbhvotjklm`, `jaerypggrlqaux` - coloured fire / entity overrides. [LOCAL signatures]
- `jmkmslxjuxulpd#ccobktjaumkcib` - consumer that merges hidden armor pieces into the model pass. [LOCAL]
- META-INF genesis configs `lunar_event-entity.json`, `lunar_event-render.json`, `lunar_feature-hologram.json` -
  the mixin architecture (`mixins.lunar_event-entity_legacy.json` for v1_7..v1_12). [LOCAL]
- Not observable in this jar: the mixin classes themselves and the glow outline pass; they are patched into the
  vanilla game jar at runtime. [INFERRED]
