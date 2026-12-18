# GeckoLib + Molang — formats and our evaluator

Desk note for renderer phase 2. Sources: `research/09-intel-sweep.md` §2.1 (local Lunar
assets), the cached files themselves (read-only), and our own implementation in
`crates/ojbs-render/src/{molang.rs,gecko.rs}`.

## What Lunar ships

| Asset | Count (local cache) | Format |
|---|---|---|
| `.geo.json` | 83 | Bedrock geometry `format_version 1.12.0` |
| `.anim.json` | 82 | Bedrock animation `format_version 1.8.0`, vector channels only |
| `.gek.json` | 83 | Lunar descriptor: type, attached bone, model/texture/animation refs, state machine |
| `.obj` | 34 | Blender 2.93 OBJ exports (bodywear/hats) |
| `.bobj` | 276 | Emote action animations (mchorse format) |
| `.display.json` | 2 | Item display transforms |

Aggregates from the sweep: 3,271 bones, 4,364 cubes (max 323 bones in one model);
260 animations; `.anim.json` expressions heavily use `math.cos` (18,626), `math.clamp`
(2,832), `math.sin` (588), `lunar.sigmoid` (46), `q.life_time`, `query.anim_time`,
`c.local_*`, `v.wing_y_jerk`.

## `.gek.json`

Keys observed: `type`, `attached_bone` (`SHOULDER`/`NONE`/`HEAD`), `model`, `texture`,
`animation`, `state_machine`, `transformations`, `default_anim`, `animated_texture`,
`attributes`, `compat`, `cosmetic_options`, `hide_left_leg`, `hide_right_leg`,
`item_render_type`, `item_transformation`, `render_first_person`, `show_during_emote`,
`special_cosmetic_type`.

State machine is either:

- `{"name":"single","transition_tick_length":8,"anim":"main"}`, or
- `{"name":"molang","controllers":[{"name":..., "default_transition_ticks":"8",
  "states":[{"anim":"...","plays_when":"<Molang predicate>","transition_easing":"..."}]}]}`
  where the first state whose `plays_when` is non-zero wins (else `default_anim`).

## `.geo.json`

Bedrock 1.12 geometry. `minecraft:geometry` is an array; we use the first entry.
`description` carries `identifier`, `texture_width/height` and visible bounds; `bones`
carry `name`, `parent`, `pivot`, `rotation`, and `cubes` with `origin`, `size`, `pivot`,
`rotation`, `inflate`, `mirror`, and either array `uv: [u, v]` (box unwrap) or object
`uv` with per-face `{uv, uv_size}`.

Box unwrap (texture pixels, `w×h×d` = cube size):

| face | u | v | width | height |
|---|---|---|---|---|
| east (+X) | u | v | d | h |
| north (−Z) | u+d | v | w | h |
| west (−X) | u+d+w | v | d | h |
| south (+Z) | u+2d+w | v | w | h |
| up (+Y) | u+d | v+h | w | d |
| down (−Y) | u+d+w | v+h | w | d |

## `.anim.json`

`animations.<name>` with `loop` (`true`, `false`, `"hold_on_last_frame"`),
`animation_length`, and `bones.<bone>.{position,rotation,scale}.vector` where each
element is a number or a Molang expression string. Only the vector form occurs in the
cached subset; keyframed forms are not implemented (fall back to the vector/default pose).

## Molang

Lunar's own engine is `LunarClient/molangkit` (MIT, fork of `fadookie/particleman`), a full
little scripting language. Lunar's `lunar.*` helpers and `c.*` environment live in
`textures/assets/lunar/{constants,functions}.molang`, not in the engine.

Our evaluator (`molang.rs`) implements the subset the cached animations need, with hard
bounds:

| Bound | Value |
|---|---|
| `MAX_EXPRESSION_BYTES` | 4,096 |
| `MAX_TOKENS` | 2,048 |
| `MAX_PARSE_DEPTH` | 32 |
| `MAX_EVAL_STEPS` | 100,000 |

Grammar: `?:`, `??`, `||`, `&&`, comparisons, `+ - * / %`, unary `- !`, calls,
assignment `v.x = expr`, `;` statement sequences (in order, last value wins).

Namespaces: `q./query.`, `v./variable.`, `t./temp.`, `c./context.`, `r./readout.`; unknown
identifiers evaluate to 0. Builtins: the Bedrock `math.*` family we need plus
`lunar.sigmoid/highfalloff/smoothmin/smoothclamp/cos/sin/movewave_sin/movewave_cos`.
`math.random`/`die_roll` are deterministic 0 until a seeded RNG is wired (documented, not
silent). Division/modulo by zero is a typed error; `eval_or_zero` gives Bedrock's
fail-to-zero behavior for render paths.

## Posing

`evaluate_pose(model, anim, time_seconds, ctx)`:

1. `query.anim_time` and `query.life_time` are set to the loop-adjusted time.
2. Each bone's local matrix: `T(pivot) · R(xyz degrees) · S · T(-pivot)`, then
   `T(position)` from the animation channel, then the parent's matrix.
3. Cube matrix: bone matrix · `T(pivot) · R(cube rotation) · T(-pivot)`; `inflate` grows
   the box on all axes.
4. Six faces per cube become quads; corners are transformed in model units and divided by
   `UNITS_PER_BLOCK` (16) only at the end.

Caps: `MAX_BONES` 4,096, `MAX_CUBES` 65,536, `MAX_ANIMATIONS` 512. Parent cycles and
missing parents are rejected at parse time.

## Open items

- Keyframed animation form (`{"0.0": {...}}`) and `loop` interpolation easing.
- Molang `if/else`, `loop`, `foreach`, `return` statements (molangkit has them; cached
  animations don't need them yet).
- Seeded `math.random`.
- OBJ/BOBJ loaders (next unit), shader cosmetics, per-face mirror flip.
