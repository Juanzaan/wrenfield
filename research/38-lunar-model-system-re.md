# 38 - Lunar cosmetic model system (1.8.9 GeckoLib port), reverse-engineered

Read-only desk. Artifacts: `%TEMP%\lunar-re` (extracted `lunar.jar`), `%TEMP%\lunar-src-gecko` and
`%TEMP%\lunar-src` (Vineflower output), `%TEMP%\lunar-legacy-re` (1.8.9 bridge jar), Lunar's bundled
Zulu JRE (used to run Vineflower on the remaining classes), local `lunar-jit` assets,
`%USERPROFILE%\.lunarclient\textures\assets\lunar\cosmetics\{constants,functions}.molang`, and
`crates/ojbs-render/src/{gecko.rs,molang.rs}`. Tags: **[LOCAL]** read on this machine,
**[INFERRED]** deduced. No Lunar code or asset bytes are reproduced.

## 1. Model loading and animation selection

### 1.1 `.gek.json`

[LOCAL] `rbjbkaihdxlgml.xmzeobtyygzdfs(ResourceLocation, String)` parses with Gson:
`FAIL_ON_UNKNOWN_PROPERTIES=false`, `ACCEPT_CASE_INSENSITIVE_ENUMS=true`, all four `AUTO_DETECT_*`
on, adapters for `cvvikbfyzkneip`, `ohxdstadfjthpo`, `bxzcqrjgzaafil`, `fbqfyrubjhjgee`.
`gzpmovxzkcxrlh` is the concrete subtype for bone/state-machine cosmetics; the base is abstract.

[LOCAL] Keys: `id, animation, model, texture, type, show_during_emote, animated_texture,
is_translucent, hide_with` (`HELMET/CHESTPLATE/LEGGINGS/BOOTS`), `compat` (default `allow_all`),
`special_cosmetic_type` (`NONE/MINIME`), `transformations, cosmetic_options, hide_head/body/
right_arm/left_arm/right_leg/left_leg, state_machine, attached_bone` (default `HEAD`),
`render_first_person` (`NONE/SINGLE_ARM/DOUBLE_ARM`; `DOUBLE_ARM` forced for `SUITS`),
`offset_with_chestplate`.

[LOCAL] **Resource refs are conditional Molang.** `cvvikbfyzkneip.vtokfofbqeyqba(context)` returns the
first `(resource, condition)` entry whose condition is non-zero, else the last entry; JSON may be a
string or an object/array of `{resource: condition}`. Applies to `model`, `texture`, `animation`, item
model.

[LOCAL] `cosmetic_options` (`jetbmbffqokedr`): `id, type` (`INT/FLOAT/BOOLEAN/ENUM`),
`molang_query, default, min` (0), `max` (100), `enum_values`. `rbjbkaihdxlgml.owizmqzvuoditq()`
registers each `molang_query` name as a Molang function reading the current setting (4.4).

### 1.2 `.geo.json`

[LOCAL] `qdoywmgxtznlzm` reads `format_version`, optional `debug`, `minecraft:geometry`; **only the
first entry is used**. Geometry `bwwpxtwwsexyos` = `description` + optional `cape` + `bones`.
`wrmnexpdkgbeym` (description): `identifier, visible_bounds_width/height/offset, texture_width,
texture_height` (both default 16; missing values log "does not have texture dimensions specified").

[LOCAL] `koprtwnyxexbnr` (bone): `name, parent, pivot, rotation, debug, mirror, inflate,
render_group_id, cubes, binding, locators, poly_mesh, texture_meshes`. Parent validation
(`qdoywmgxtznlzm.gmqumwjvozgooo.xirrllvlvmixkh`) throws on self-parent and undefined parent.

[LOCAL] Bone render space (`pnbmgpqiftfztm`): `pivot = (-x, y, z)`, Euler
`(radians(-rot.x), radians(-rot.y), radians(+rot.z))`; missing pivot/rotation is identity.

[LOCAL] `zeyyipykrxcnuk` (cube): `origin, size, rotation, pivot, inflate, mirror, uv`. Rotation
scaled `(-pi/180, -pi/180, +pi/180)`; pivot X negated; UV pivot `origin + (size.x,0,0)`, UV origin
`(0,1,1)` scaled and shifted by `-size.x`; inflate grows all axes; a face whose size axis is 0 is
skipped; `mirror` reverses winding (combined with bone `mirror`). UV forms: box `[u,v]` unwrap plus
per-face `{uv, uv_size}` overrides. `poly_mesh`/`texture_meshes` are a separate mesh path.
`wrmnexpdkgbeym.jhrlwmxmvacjxw(skin)` builds texture metadata `wgmieulfldodqb`.

### 1.3 Animation chain and the 6 state machines

[LOCAL] `ohxdstadfjthpo` is a chain of `pvjzalpnktagae(name, loopMode, waitTicks)`. `.gek.json`
`animation` may be a string (looped), an array of `{name, loop}`, or an object; builders add
`internal.wait` segments (`brsfvnboedguxj(ticks)`), `PLAY_ONCE`, `HOLD_ON_LAST_FRAME`, repeats.

[LOCAL] `aivoomjxwzijha` dispatches on `state_machine.name`; all default `transition_tick_length` to
**10 ticks**:

| `name` | JSON keys | Behaviour |
|---|---|---|
| `single` (`jnucrqfggmfrun`) | `anim` | one controller, always `anim` |
| `simple_movement` (`fggcjnfzoircou`) | `idle_anim, move_anim` | `move_anim` when `abs(player speed) > 0.01` |
| `attacking` (`gmgvrhbazegugl`) | `idle_anim, entering_attack_anim, leaving_attack_anim, attack_anim_length` (s) | entering for the length, then leaving, else idle |
| `occasional_blended` (`xsqhrhekdcajoj`) | `idle_anim, occasional_anim, anim_delay, occasional_anim_length` | second controller `OccasionalAnim` over the idle controller |
| `layered` (`oalukzeemslptd`) | `anims[]` | one controller per anim, `Layer0..n`, stacked |
| `molang` (`bbwploolahqjlx`) | `controllers[]` (`name, states[]`), `default_transition_ticks` (10) | first state whose `plays_when == 1.0` wins; none -> `STOP` |

[LOCAL] A molang state is `{plays_when, animation_speed, anim, transition_ticks, transition_args,
transition_easing}`; the first three are Molang expressions, easing defaults `LINEAR`, args are
`Double[]`.

## 2. Armature and skinning

### 2.1 Bones, rest pose, per-frame matrices

[LOCAL] Emote armature (`lunar:emotes/models/entity/*.bobj`) = **22 bones** (doc 22 s6): `anchor;
body; low_body; head; left_arm, low_left_arm, low_left_arm.end, low_left_arm.item; right_arm,
low_right_arm, low_right_arm.end, low_right_arm.item; right_leg, low_leg_right; left_leg,
low_left_leg; misc_bone_1..3; misc_gbone_1..3`. (The cloth constant `ydiaerigoioaux = 22` is 22 UV
cells, unrelated.)

[LOCAL] `fcjfnmaaspjyjw.sfprurqrlzxjyd` parses the BOBJ: `arm_name` starts an armature
(`cvfgedzzhsgqxm`); `arm_bone <name> <parent> <x> <y> <z> <16 floats>` adds `xsmeghtssdlwoj(index,
name, parent, restVector, restMatrix)`; `arm_ik <target> [chainLength] [stretch]` attaches
`wsgixmlnvpsibt`; `arm_action` names the default animation.

[LOCAL] `xsmeghtssdlwoj` math:
- `dmuhuuqkstgvoq = (m03, m13, m23)`; `length = |restVector - that|`.
- rest-local `xppddthdpkymte` = `parentRest^-1 * rest` (root: `rest`) in `tsfusberskoloh()`.
- per frame `ghwbyxterowfcu`: start from rest-local, `*= T(x,y,z)`, `*= S(sx,sy,sz)`, and if no IK
  modifier `*= Rz`, `*= Ry`, `*= Rx`.
- world `pramtdgfhxjuqp` = `parent.world * local`; **skinning matrix** `hhzmzgfmkbqrji()` =
  `world * inverse(rest)` (`bgnhprtdhkhwbn` is the inverted rest).

[LOCAL] IK (`wsgixmlnvpsibt.jzimzfvtremprg`) builds a look-at basis from bone origin to target
(Z toward target, Y up, X = up x Z, Y = X x Z), optional stretch along `targetDistance - boneLength`,
then replaces the local matrix with `restLocal * ik`. Chain length is only tested `!= 0`; it does not
walk a chain.

### 2.2 `vw` weights

[LOCAL] `vw <bone> <weight>` lines follow a `v` vertex. `fcjfnmaaspjyjw` stores `(boneName, factor)`
per vertex. On the next `v` and at EOF, `kswtbgoduhahbt.nslypaodanejye()`: drops influences with
`factor < 0.05`; if the sum is `< 1.0`, adds `1.0 - sum` to the **last** influence.

[LOCAL] Flattening (`vdgwtgdydlrtyy`, `cxxmtggtnrqoye`) writes, per vertex, `min(influences, 4)`:
`float weights[v*4]` and `int boneIndex[v*4]` (`-1` if the bone name is not in the armature). UVs are
stored V-flipped (`1 - vt.y`). Meshes are grouped per `o` object and bound to the bone named by
`o_arm`.

[LOCAL] Weight counts in `default.bobj` (doc 22): anchor 634, body 630, low_body 622, right_arm 686,
low_right_arm 772, right_leg 374, head 16, left_arm 338, low_left_arm 336, left_leg 338,
low_left_leg 338, low_leg_right 338, low_left_arm.end 214, low_right_arm.end 210.

### 2.3 CPU or shader-side

[LOCAL] **CPU-side.** `aiynrulfjurwtg.tglitaijaukvxy(positions, normals, Matrix4f[] bones)`:
`p' = sum w_i * (M_i * p)` with translation; `n' = sum w_i * (M_i.xyz * n)` without; no influence
passes through unchanged. Vertices are deduplicated by a packed key of position/UV + 4 weights +
4 bone indices (`iumrtxxqgwuvbe.ccitzswbydeyob`, `jqsmjrtubqyrhh`), then scattered into the index
buffer (`vtfnfvmzdvdgah`). A GPU compute-shader path is named in doc 20 but the CPU path is the
ordinary one.

## 3. Cloth physics

[LOCAL] `hwybfswfvqhwls` owns a `gfsnlszyfoigqk` shader-cloak controller, which owns the
`xjyrnewppvufky` 5x8 node grid; `dxswfevpirskyu` is one node (`current, previous, rest, normal,
normal2, locked`); a daemon thread `"Cloth Cloak Physics Thread"` steps every 10 ms.

| Property | Value |
|---|---|
| Grid / spacing | 5 columns x 8 rows; 0.1 apart; structural rest 0.1, diagonals 0.14141999 |
| Init | `x=-0.25+0.1*i, y=-0.4+0.1*j, z=5e-7*sin(i*1.2+j*0.5)` |
| Pinned | `[0][0]`, `[4][0]` |
| Solver | 2 iterations/tick; each constraint moves both ends by `0.5*(dist-rest)/dist*delta`, stiffness 1.0, locked ends fixed |
| Timing | fixed 10 ms step; frame delta capped 50 ms; render interpolation 20 ms behind; idle reset 5000 ms |
| Damping | `(pos-prev)*0.95`; `0.75` for 100 ms after a crouch toggle |
| Gravity | `(0, 0.02*cos(a), 0.02*sin(a))`, `a = -30 deg` crouching else 0 |
| Wind | per node z: `k*(1+s)*(3+4000*s)*sin(j*0.33*(1+4*s) + i*0.3 + t*2*(1+4*s))`, `k = 2e-4*(1+s)`, `s = |velocity|` |
| Impulse | `(-vx, vy, vz)*0.1` from atomic velocity fields, capped at length 0.2 |
| Bounds | `x[-0.29,0.29] y[-1.8,1.8 or 0.11] z[-0.3,-0.016]`, then `x[-0.35,0.35] y[-1.5,-0.5] z[-0.15,0.15]` |
| Snapshots | 8 ring frames x 240 floats (5*8*6: pos + normal), timestamped, lerped for render |

[LOCAL] Render input: `(pos - lastTick) * 20` rotated by body yaw, then `* 0.06` into the grid
velocity fields; crouch flag into an atomic. The cloak draws as six 5x8 triangle-strip faces with
`lybylcqzfifcik` UV sections: front `(0.5, 0.95454544)`, back `(0.045454547, 0.5)`,
`(0, 0.045454547)`, `(0.045454547, 0.5)`, `(0.5, 0.54545456)`, `(1.0, 0.54545456)`, `v` in
`(0.05882353, 1.0)` (22 x 17 cell atlas).

## 4. Animation evaluation and Molang

### 4.1 Controller pipeline

[LOCAL] `xgrtzahdmqxsjl.fnsvqadbndeuns` per frame:
1. `dt = (now - lastFrame)/20 * speed`; wrap helper `oiiiauhifrrhoq` for tick rollover; freeze when
   the world tick manager is frozen;
2. `stateMachine.handle(context)` picks the raw chain (`ohxdstadfjthpo`) or `STOP`;
3. `xxwdciwcykkprr` builds a `meqhypzzfiehej` timeline via `ssvruxwvedctoe(...)`: for each chained
   animation a **wait segment** of `transitionTicks/20` s holds the old pose before the anim;
4. `sarzntfuolffin` advances it, applies loop handlers, resolves the keyframe index per
   bone/channel/axis;
5. `meixzlmxnidcvr.apply` evaluates the eased start/end Molang expressions; the pose is written into
   `xsmeghtssdlwoj`, IK runs, matrices compose (2.1);
6. sound/particle instruction keyframes dispatch if handlers exist, else log under `"GeckoLib
   Animations"`.

[LOCAL] Transitions: `transition_tick_length` default 10 ticks (0.5 s), per-state override by the
`transition_ticks` Molang expression; easing default `LINEAR`; `transition_args` feeds it. A new
animation keeps the old timeline as fade-out when current time `> 0` (`clwxbctbhlsgfm`);
`idziizwmyhpbet(time, old, easing)` reuses the old timeline while `newTime*2 < oldLength`.

### 4.2 Keyframes and interpolation

[LOCAL] `zluohavkpvhaob` = `(startTime, length, startValueExpr, endValueExpr, easingType,
easingArgs[])`. Three channels per bone (`epjtvdnlbeglrn`): `SCALE` (default 1), `ROTATION`
(default 0), `TRANSLATION` (default 0), three axes each. `hkcipdgmkctjrp` holds three
`binorpnrkjgupn` stacks per bone; index lookup `bone*9+channel*3+axis` (`yeohyjiczbaiev`) is memoized
per time; `-2` means channel absent.

[LOCAL] Easing `meixzlmxnidcvr` (33 names): `linear/none/custom`, `step`,
`easein|out|inout` x `sine, quad, cubic, quart, quint, expo, circ, back, elastic, bounce`,
`catmullrom`. Constants: back overshoot 1.70158 (in-out 2.5949095); elastic
`2^(10t-10)*cos((t-1)*20*pi/3)`; bounce 7.5625/2.75 with thresholds 0.3636/0.7272/0.9090; step is
binary search over `floor(t*n)/n`. `catmullrom` rewrites keyframes from neighbours
(`modifyKeyframes`) and evaluates a cubic Hermite. `apply` = `lerp(from, to, ease(progress, args))`,
`progress >= 1` returns `to`, `<= 0` returns `from`.

[LOCAL] Loop modes: `play_once` stops, `hold_on_last_frame` pins to end, `loop` rewraps
`start + (time - end)`.

### 4.3 Molang context

[LOCAL] Namespaces (`brjcrllbhvvcgj`): `q./query., v./variable., c./context., t./temp., r./readout.`;
unknown identifiers evaluate to 0.

[LOCAL] `bfaobiyqryfuli.ygcdedsbwyrcus()` registers **72** `query.*` names:
`absolute_speed, anim_time, biome_id, block_light, body_slot_equipped, body_x_rotation,
body_y_rotation, camera_pitch, camera_x, camera_y, camera_yaw, camera_z, combined_light,
distance_from_surface, entity_y_rotation, entity_y_rotation_target, feet_slot_equipped, ground_speed,
head_slot_equipped, head_x_rotation, head_y_rotation, is_biome_<id>, is_blocking, is_crouching,
is_elytra_flying, is_first_person, is_flying, is_in_gui, is_in_preview_model, is_in_water, is_moving,
is_on_fire, is_on_ground, is_radio_playing, is_raining, is_riding_boat, is_running, is_slim_model,
is_snowy_biome, is_sprinting, is_swimming, last_attacked_by, last_attacked_someone, last_damaged,
left_arm_{x,y,z}_rotation, left_leg_{x,y,z}_rotation, legs_slot_equipped, life_time,
local_{x,y,z}_velocity, minecraft_version, owner_distance, partial_ticks,
right_arm_{x,y,z}_rotation, right_leg_{x,y,z}_rotation, sky_light, surface_blocked, tick,
world_{x,y,z}_pos, {x,y,z}_velocity`.

[LOCAL] `tycaprtouiyshw.bootstrap()` registers **80** `c.*` values, defined in
`cosmetics/constants.molang`, evaluated each frame over a persistent variable map (`??` is the
persistence). Core semantics:
- `c.delta = abs(q.life_time - c.last_frame)`, `c.last_frame = q.life_time`,
  `c.current_tick = floor(life_time*20)`.
- Exponential smoothing alphas: velocities `0.25` (`*4` set `0.125`); movement flags `0.1`;
  crouch/fly/swim/run `0.1`; backwards/deep-water/submerged `0.08`; entity yaw and head deltas
  `0.05`; eye-look offsets `+diff/45` then `*0.85`.
- `c.ground_speed_smoothed = lerp(prev, q.ground_speed, 0.5)`;
  `c.normalized_ground_speed = clamp(gs,0,6)/6`; `c.highspeed = gs > 8`;
  `c.abs_groundspeed = abs(q.local_z_velocity)`; `c.leg_ampl = min(abs_groundspeed,4)*15`.
- `c.tmul = 80`, `c.ftmul = 256`, `c.pi = 3.14159265359`,
  `c.nutcracker_anim_speed = 384` if `gs < 0.25` else 90.
- `c.tick_step0..10` is an 11-deep shift register updated when `round(life_time*20-0.5)` changes,
  fed by `c.tick_step_value`; `c.tick_delta = mod(life_time*20,1)`, `c.second_delta =
  mod(life_time,1)`; `c.timer1/2` count down by `c.delta`; `c.toggle1..4`, `c.smooth1(_target)`
  persist.

[LOCAL] `lunar.*` helpers: `functions.molang` defines **53** distinct functions (30 easing); the
earlier desk counted **61** in the jar registry, the extra 8 being registered in Java (e.g.
`lunar.get_light_level`). Families: `sigmoid, smoothmin, smoothclamp, highfalloff,
movewave[_sin/_cos], sin/cos/sinw/cosw, speed_adapt_sin, adapt_ampl, adapt_freq, speed_vibration,
lopsided_wave, linear_wave, interval, swim_x_stabilize, is_jumping, check_for_groundspeed,
random_integer, set_tick_step_value` plus 33 `lunar.ease*` wrappers mirroring the engine names.

### 4.4 Cosmetic options as Molang

[LOCAL] Each option registers `molang_query` via `bfaobiyqryfuli.poeiyadfcmymbl(name, resolver)`;
the resolver reads the option's current JSON value and returns `0.0` when the instance or value is
absent (booleans 0/1, numbers clamped to `[min,max]`, strings 0).

## 5. Render types and passes

[LOCAL] Layer order per `RenderPlayer` (doc 20): cloth cloak first, then GeckoLib layers in
registration order. `aqxbpdlpqagmrz` splits a cosmetic into **five baked parts**, one per skin slot:

| slot `oqdiiaquyjdpzv` | group `bsoddohrbcanah` | mirrored | vanilla source | config |
|---|---|---:|---|---|
| `LEFT_PANTS_LEG` | `LEGS` | no | `bipedLeftLeg` | left pants |
| `RIGHT_PANTS_LEG` | `LEGS` | no | `bipedRightLeg` | right pants |
| `LEFT_SLEEVE` | `ARMS`/`ARMS_SLIM` | no | `bipedLeftArm` | left sleeve |
| `RIGHT_SLEEVE` | `ARMS`/`ARMS_SLIM` | yes | `bipedRightArm` | right sleeve |
| `JACKET` | `BODY` | no | `bipedBody` | jacket |

[LOCAL] Part visibility = group setting AND `ModelRenderer.isVisible()`. `bsoddohrbcanah` y offsets:
`HEAD 0.0, BODY 0.6, LEGS -0.2, ARMS 0.4, ARMS_SLIM 0.4`; x scale `0.998` (`ARMS`), `0.499`
(`ARMS_SLIM`), else 0, negated for the mirrored sleeve; y scale always `1.035`.

[LOCAL] Render types (`aerykxgimdbxzo`): the GeckoLib body layer uses
`ujeczewviwnrwo = lunar_cloth_cloak` (256 buffer, no cull, SMOOTH, OVERLAY; LIGHTMAP only on
modern) and the outline `cmcgxcmzcidlcx = lunar_cloth_cloak_outline` (adds LIGHTMAP);
`redtzvdatgzdos = lunar_entity_translucent` (DIFFUSE_LIGHTING, LIGHTMAP, OVERLAY, 256, no cull,
depth write) is returned for the skin texture by `wbssnnvsqlwxnb`. Shader cloak
(`znbpisyorthfil.yjklpdkraprnjl`): custom pipeline, `TRIANGLE_STRIP`, `NO_DEPTH_TEST`, no culling,
texture filtering `false,false`. `lunar_cloak` enables the extra flag + depth write;
`lunar_gui_textured_premultiplied` is preview UI; `lunar_cosmetic` is the general type.

[LOCAL] Passes: `rvailontanacna` (5) in the model layer, `bkroncymdnrasb` (6) in the feature/armor
layer, `sdsqmusvfxoxmh` writes vertices directly. Vertex colour is packed ARGB from the render int;
light `655360` (15/15) normally, `196608` for a red hurt overlay; channels divided by 255. Geometry is
multiplied by `0.0625` only at the final vertex call. The outline path draws into an outline vertex
consumer before the main pass. `is_translucent` selects the translucent path; `animated_texture`
loads the `.mcmeta` companion; textures come from `lunar-jit` with dev overrides forbidden.

## 6. Attachment transforms per `attached_bone`

[LOCAL] `vjcazrswsczqgr` has exactly **7** values; there is no `BACK`/`CHEST` in this build:

| `attached_bone` | boneName | body part | vanilla part | 1.8.9 pivot (model units) |
|---|---|---|---|---:|
| `NONE` | `""` | `HEAD` | `bipedHead` | 0,0,0 [INFERRED] |
| `HEAD` (default) | `head` | `HEAD` | `bipedHead` | 0,0,0 [INFERRED] |
| `SHOULDER` | `low_body` | `BODY` | `bipedBody` | 0,0,0 [INFERRED] |
| `LEFT_ARM` | `left_arm` | `LEFT_ARM` | `bipedLeftArm` | 5,2,0 [INFERRED] |
| `RIGHT_ARM` | `right_arm` | `RIGHT_ARM` | `bipedRightArm` | -5,2,0 [INFERRED] |
| `LEFT_LEG` | `left_leg` | `LEFT_LEG` | `bipedLeftLeg` | 1.9,12,0 [INFERRED] |
| `RIGHT_LEG` | `right_leg` | `RIGHT_LEG` | `bipedRightLeg` | -1.9,12,0 [INFERRED] |

The pivots are vanilla `ModelBiped` rotation points; the enum mapping is [LOCAL], the numeric pivots
[INFERRED] because the 1.8.9 game jar is not in this workspace.

[LOCAL] Attached matrix (`yoppwxfbekiprb.aepgzhdkuyjxql`), in order: `T(pivot)*0.0625`, then
`Rz(rotZ)`, `Ry(rotY)`, `Rx(rotX)` in radians. The fixed-function twin `bridge$postRender(float)` does
the same with `glTranslatef(pivot*scale)` and `glRotatef(angle*57.295776f)` in Z, Y, X order.

[LOCAL] Per-part composition (`rzxmiymtmvcacz` / `sdsqmusvfxoxmh`): crouch `translate(0,0.2,0)`
unless version 1.7; copy pivot/angles (`cjhbrodiabcypg.rscnoajzlvrtam`); push;
`modelRenderer.bridge$translateAndRotate(stack)`; `stack.scale(xScale, 1.035, yScale)`;
`fwztbmitbqkmmg`: `T(part)*0.0625`, `Ry`, `Rx`, `Rz`, `T(xScale*0.0625, yOffset*0.0625, 0)`,
`S(xScale,yScale,zScale)`; emit quads; pop.

[LOCAL] Cloth attachment is separate: `T(0.08, 0.635, 0.14)`, `Rx(2.76 deg)`, crouch
`Rx(+30 deg) + T(0, 0.19, 0.21)` (or `T(0, 0.02, 0.31)` on the 1.7 renderer), `S(1.5)`, plus
`T(0,0,0.08)` with a chest item. Legacy pre-transform: `Ry(180)`, `Rz(180)`, `T(0,0,-0.15)`, then
`cloak.postRender(0.0625)`, `Ry(180)`, `Rz(180)`, `T(0,-0.03,-0.15)`.

## 7. What our `gecko.rs` is missing (exact gaps)

1. **Pivot/rotation convention.** `gecko.rs` uses the raw Bedrock pivot and `R(x)*R(y)*R(z)` in
   degrees; Lunar negates pivot X, uses `(-x, -y, +z)` radians, and composes `Rz * Ry * Rx`.
2. **Transform order.** Lunar `restLocal * T(pos) * S(scale) * Rz * Ry * Rx`; ours
   `T(pivot) * R * S * T(-pivot)` then `T(position) * local`.
3. **Keyframed channels.** We read only `{"vector": [...]}`; Lunar reads per-axis keyframe lists
   (`zluohavkpvhaob`: start/end Molang expressions, easing + args) and the `{"0.0": {...}}` map form.
4. **Easing.** None: 33 types, `catmullrom` neighbour rewriting, `step`,
   `lerp(from,to,ease(progress,args))`.
5. **Transitions/blending.** No old/new timeline overlap, wait segments, loop handlers, transition
   ticks (default 10) or per-state easing.
6. **State machine coverage.** We flatten `molang` controllers and ignore `animation_speed, transition_ticks, transition_args, transition_easing, default_transition_ticks`;
   no `simple_movement`, `attacking`, `occasional_blended`, `layered`, no animation chain.
7. **Animation chain.** No `internal.wait`, repeats, or per-entry loop mode.
8. **Molang context.** Only `anim_time`/`life_time`; no 72-name `query.*` table, no persistent
   `c.*` / `constants.molang` evaluation, no `lunar.*` helpers, no `cosmetic_options` query
   registration, no `readout.` namespace.
9. **Per-part split/attachment.** One rigid pose at a height constant; no five-slot split, no
   `ModelRenderer` pivot copy, no `attached_bone` matrix, no y offsets (0/0.6/-0.2/0.4), no x scale
   (0.998/0.499), no mirror negation, no crouch `+0.2`.
10. **Skinning.** No `vw` weights, no 4-influence CPU skinning, no rest-inverse matrices, no IK.
11. **Cloth.** No 5x8 grid, solver, damping, wind, gravity, bounds, snapshot interpolation, or
    shader-cloak pipeline.
12. **Render types.** No translucent/outline/shader-cloak selection, per-texture RenderType, light
    values, ARGB packing, or alpha path.
13. **UV details.** No zero-size face culling, mirror winding flip, per-face UV pivot
    (`origin + size.x`), `poly_mesh`/`texture_meshes`, or locators.
14. **Loop semantics.** `time_for` implements loop/once/hold, but `evaluate_pose` always wraps with
    `rem_euclid`, so `Once`/`HoldOnLastFrame` are not honoured at pose time.
15. **Instruction keyframes.** No sound/particle marker dispatch.

## 8. Evidence index and limits

[LOCAL] Class -> package (`Lc` = `com.moonsworth.lunar.client`): `rbjbkaihdxlgml, gzpmovxzkcxrlh, jetbmbffqokedr, gjaplqfhcpzkks` -> `Lc.zbyormkebtwscz.mdcyvwqomfcuzw.xnzbnlvyidwczj`; `vjcazrswsczqgr, gbtgmfnksagsii, grgvuuqewpolor, odrqwafgetnbct` -> `...xnzbnlvyidwczj.xfhahudpasfsus`; `qdoywmgxtznlzm, bwwpxtwwsexyos, koprtwnyxexbnr, zeyyipykrxcnuk, wrmnexpdkgbeym` -> `...jlwjtrrmspauos.ubzvoqyswzngpg.sjstjpkradtxsk.zvpyaeqnubkhtz`; `xgrtzahdmqxsjl, ohxdstadfjthpo, meqhypzzfiehej, prhhlnlmfaagqm, unwpusioocaxxl, ljaojmpcctkefq` -> `...jlwjtrrmspauos.dtudxuzctlwvdn[.vgrwgqcenvnbht]`; `aivoomjxwzijha` + 6 state machines -> `...owghpajxrqcnbg.zyqsmtkmczkiij`; `fcjfnmaaspjyjw, cvfgedzzhsgqxm, xsmeghtssdlwoj` -> `...mcgaomixyceohd.spuyblqbnfqkja.oapmkhdjhgwffe.avmlbhbuaxfhzg.tixtkdomyolljz`; `aqxbpdlpqagmrz, cjhbrodiabcypg, njuiuubedtsoir` -> `Lc.szqtukmelnhzeu.nfqkzzifmvsonp.umanghcbdcrnco[.kietwdojtkfyeo|.ipyxcsiyocgghw]`; `hwybfswfvqhwls, xjyrnewppvufky, dxswfevpirskyu, aukrimxvselmhq` -> `Lc.ssmpdelqclmntm.ygkraympifupqu.ezlxzxbksgqxwi`; `gfsnlszyfoigqk, qvbrogzvhphwpz` -> `...ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv` / `Lc.util.tmasnbjpisdxbc`; `bfaobiyqryfuli, tycaprtouiyshw, brjcrllbhvvcgj` -> `...ubzvoqyswzngpg.gjjnhxadaenfeh`.

[LOCAL] Method evidence: `rbjbkaihdxlgml.xmzeobtyygzdfs/owizmqzvuoditq`, `cvvikbfyzkneip.vtokfofbqeyqba`, `qdoywmgxtznlzm.gewnkozkhsepxr`, `koprtwnyxexbnr.pnbmgpqiftfztm`, `zeyyipykrxcnuk.fpsyljehhvtrpw`, `aqxbpdlpqagmrz.tpckvwxacjswyi/rzxmiymtmvcacz/sdsqmusvfxoxmh`, `cjhbrodiabcypg.fwztbmitbqkmmg`, `xgrtzahdmqxsjl.mbamsdobgalruh/sarzntfuolffin`, `prhhlnlmfaagqm.*`, `meixzlmxnidcvr.*`, `fcjfnmaaspjyjw.sfprurqrlzxjyd/cxxmtggtnrqoye`, `aiynrulfjurwtg.tglitaijaukvxy`, `xjyrnewppvufky.lkidhpzvwlccrx/urgdrmefpwvhof`, `gfsnlszyfoigqk.*`, `vjcazrswsczqgr.*`.

Limits: exact `ModelBiped` pivots are [INFERRED] (no 1.8.9 game jar here) - verify before encoding. The cloth class is the multi-version implementation; the 1.8.9 path is the `isLegacy()` branch with `xqjpvupnwspita.CURRENT` gates. Gap 14 describes our code, not Lunar. `query.*`/`c.*`/`lunar.*` counts are [LOCAL] for this build; the 53-vs-61 `lunar.*` split is named in 4.3.
