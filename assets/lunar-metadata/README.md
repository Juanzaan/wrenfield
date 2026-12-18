# Lunar cosmetic metadata (assets/lunar-metadata)

Private use only. Text and metadata assets extracted for the ojbs private project on 2026-12-18. No textures, sounds, fonts, shaders, models or binaries are copied here.

## Sources

| source | location | version |
|---|---|---|
| `lunar.jar` | `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (70,850,623 bytes) | installed client build (multiver) |
| `reversal-2.22.35` | `%TEMP%\swarm\web\Lunar-Client-Reversal\libs\lunar-assets\textures\assets\lunar` | Lunar-Client-Reversal 2.22.35 |

## Extraction rules

- Only `*.json` and `*.molang` under `assets/lunar/**` were considered.
- The installed `lunar.jar` wins when a file exists in both sources. It contains no in-scope cosmetic, emote, spray, badge, cape, pet or animation metadata: its only `assets/lunar` JSON entries are `data/hypixel/autocomplete.json`, `emoji/shortcodes.json`, `font/emoji.json`, `hypixel/bedwars_levels_format.json`, `profanity/profanity_filter.json`, `sound/sound_id_map.json` and `sound_mod/sound_mappings.json` (sound, emoji, font, Hypixel and profanity data, all outside the metadata scope). None were copied.
- Every in-scope file therefore comes from the Reversal tree and lives under `reversal-2.22.35/`, mirroring its path under `assets/lunar/`.
- Note: the task named `functions.molang`; the file as shipped is `cosmetics/functions.molang` and is stored at that path.
- Excluded by scope: textures, sounds, fonts, shaders (`*.fsh`, `*.vsh`, `*.glsl`), models (`*.bobj`), and the metadata files at the multiver root that are not under `assets/lunar/**` (`vanilla_capes.json`, `tier-tagger.json`, `kill-sound-chat-patterns.json`, `user-message-patterns.json`, `waypoint-patterns.json`).

## Layout

```
assets/lunar-metadata/
  MANIFEST.txt
  README.md
  reversal-2.22.35/
    badges.json
    cosmetics.json
    sprays.json
    cosmetics/
      compat.json
      constants.molang
      functions.molang
      indexes/
        bodywear.json
        cosmetic_morphs.json
        hats.json
        shader_textures.json
    emotes/
      emotes.json
      models/entity/
        default.json
        default_simple.json
        legacy.json
        slim.json
        slim_simple.json
    particles/
      configuration.json
      schemes/            (74 *.particle.json)
```

`MANIFEST.txt` lists every copied file as `<source> <source-path> <bytes> <sha1>`, with the SHA-1 of the file as stored here.

## Schemas

### Catalog data

**cosmetics.json** - array of 5582 cosmetic entries.
Entry keys: `id` (int), `name` (string), `resource` (string, `lunar:<path>`), `category` (string, 20 values: `cloak` 2660, `hat` 491, `bandanna` 449, `pet` 449, `dragon_wings` 415, `mask` 255, `suits` 210, `backpack` 159, `bodywear` 101, `shoes` 97, `auras` 66, `neckwear` 61, `shields` 43, `belts` 40, `glasses` 39, `companion` 31, `wristwear` 10, `shovel` 3, `sword` 2, `hand` 1), `indexType` (string; `NONE` for 4208 entries, otherwise an index key such as `bandanna`, `mask`, `bowtie`), `morph` (string), `morphDuration` (int or null), `geckolibCosmetic` (bool), `special` (bool), `animated` (bool), `hideOnProfileExternal` (bool), `colors` (string[]), `tags` (string[]), `releasedAt` (ISO-8601 UTC), `scalable` (bool).

**badges.json** - array of 42 badge entries. Keys: `id` (int), `name`, `description`, `resource` (`lunar:<path>`), `releasedAt`, `animated` (bool).

**sprays.json** - array of 5 spray entries. Keys: `id`, `name`, `resource`, `canCover` (bool), `animated` (bool), `glowing` (bool), `particleColor` (hex RGB string), `width`, `height`, `offsetX`, `offsetY`, `durationTicks`, `durationMilliseconds` (nullable).

**cosmetics/compat.json** - object with one key `presets`: array of `{ name, parent?, compatible?, incompatible? }`. `compatible` and `incompatible` are space-separated selectors such as `type:hat type:mask`.

**cosmetics/indexes/*.json** - object keyed by index name. Except for `shader_textures`, each value is `{ animated, dynamic, name, bodyPart, cosmeticType, showWithArmor, transformations: [{ transformType, values }] }`; `hats.json` has 170 keys and `bodywear.json` has 104. `cosmetic_morphs.json` is keyed by cosmetic id string -> `{ morph, cycleTimeTicks }` (5 entries). `shader_textures.json` is keyed by texture path -> `{ fragment: { type, value }, vertex: { type, value }, uniforms: string[], samplers?: object, renderWidth, renderHeight }` (10 entries).

### Emotes

**emotes/emotes.json** - object with `props` (string[], prop model refs), `actions` (string[], action model refs), `meshes` (object keyed by mesh name -> `{ visible, normals, smooth?, texture? }`), `emotes` (array of 182 entries -> `{ id (int), name, duration (ticks), looping (bool), author }`).

**emotes/models/entity/*.json** - five player rigs (`default`, `default_simple`, `legacy`, `slim`, `slim_simple`). Keys: `name`, `primaryMesh`, `scale`, `scaleItems`, `scaleGui`, `renderHeldItems`, `leftHands`, `rightHands`, `head`, `meshes`. `leftHands`/`rightHands` map bone names to offset objects (`rx`, `ry`, `x`, `y`, `z`, ...); `meshes` maps mesh name -> `{ visible, normals, smooth?, texture? }`.

### Molang

**cosmetics/constants.molang** - shared constants: assignments to `c.*` (for example `c.pi`, `c.in_special_env`, `c.delta`, `c.last_frame`) built from `q.*` queries.
**cosmetics/functions.molang** - helper functions in the `lunar.*` namespace (for example `lunar.cos(wavelength, amplitude, delay)` and `lunar.sin(...)`).
Both are Molang source, not JSON; they are evaluated by the render animation layer.

### Particles

**particles/configuration.json** - object keyed by effect name (46 effects, for example `avatar_air`, `heart_fountain`, `rainbow`) -> `{ title, description, morphs: [{ morph, bone, start, length, target, fade_in, fade_out, translate: [x, y, z], rotation: [x, y, z] }] }`. `morph` is a stringified key/value pair such as `{Scheme:"avatar_air1",Name:"snowstorm"}`, not a JSON object.

**particles/schemes/*.particle.json** - 74 Snowstorm (Bedrock particle) schemes with `format_version` `1.10.0`. Top level: `format_version`, `particle_effect` -> `{ description: { identifier (lunar:<stem>), basic_render_parameters }, curves, components, events? }`. Texture references point at `lunar:particles/textures/*.webp`, which are not copied here.

## Pipeline consumers

| asset | consumer |
|---|---|
| `cosmetics.json` | `crates/ojbs-cosmetics` catalog (id/name/category/indexType/resource/tags/colors/morph); resource ids resolved by `crates/ojbs-render` |
| `badges.json`, `sprays.json` | `crates/ojbs-cosmetics` catalog (badges, sprays); spray `particleColor`, `width`, `height`, `offsetX/Y` and duration feed `crates/ojbs-render` |
| `cosmetics/compat.json` | `crates/ojbs-cosmetics` equip-compatibility validation |
| `cosmetics/indexes/hats.json`, `bodywear.json` | `crates/ojbs-cosmetics` index lookup; `crates/ojbs-render` attachment bone/bodyPart/transform data |
| `cosmetics/indexes/cosmetic_morphs.json` | `crates/ojbs-render` cosmetic -> particle morph mapping and cycle timing |
| `cosmetics/indexes/shader_textures.json` | `crates/ojbs-render` shader program, uniform and sampler metadata |
| `cosmetics/constants.molang`, `cosmetics/functions.molang` | `crates/ojbs-render` Molang evaluation for cosmetic animation |
| `emotes/emotes.json` | `crates/ojbs-cosmetics` emote catalog; `crates/ojbs-render` emote playback (duration, looping, mesh visibility) |
| `emotes/models/entity/*.json` | `crates/ojbs-render` emote player rig defaults and hand offsets |
| `particles/configuration.json` | `crates/ojbs-render` named particle effects and morph timelines |
| `particles/schemes/*.particle.json` | `crates/ojbs-render` particle scheme runtime (Snowstorm interpreter) |
| all of the above | `java helper` - loads and validates the raw asset JSON, and cross-checks ids/identifiers against the Lunar Apollo and websocket protobuf definitions while dumping mappings |

## File inventory

| path | bytes | description |
|---|---:|---|
| `badges.json` | 9405 | Badge catalog (42 entries). |
| `cosmetics.json` | 3549942 | Main cosmetic catalog (5582 entries). |
| `cosmetics/compat.json` | 1397 | Equip-compatibility presets. |
| `cosmetics/constants.molang` | 7020 | Shared Molang constants (c.*). |
| `cosmetics/functions.molang` | 7783 | Molang helper functions (lunar.*). |
| `cosmetics/indexes/bodywear.json` | 82414 | Bodywear attachment index (104 entries). |
| `cosmetics/indexes/cosmetic_morphs.json` | 436 | Cosmetic id -> particle morph + cycle time (5 entries). |
| `cosmetics/indexes/hats.json` | 127679 | Hat attachment index (170 entries). |
| `cosmetics/indexes/shader_textures.json` | 4213 | Texture path -> shader, uniforms and samplers (10 entries). |
| `emotes/emotes.json` | 35191 | Emote catalog with meshes, props and actions (182 emotes). |
| `emotes/models/entity/default.json` | 1351 | Default player rig for emotes. |
| `emotes/models/entity/default_simple.json` | 1177 | Simplified default player rig. |
| `emotes/models/entity/legacy.json` | 1376 | Legacy player rig. |
| `emotes/models/entity/slim.json` | 1349 | Slim (Alex) player rig. |
| `emotes/models/entity/slim_simple.json` | 1175 | Simplified slim player rig. |
| `particles/configuration.json` | 38011 | Named particle effects -> morph timelines (46 effects). |
| `particles/schemes/around.particle.json` | 4210 | Snowstorm particle scheme `lunar:around`. |
| `particles/schemes/avatar_air1.particle.json` | 4484 | Snowstorm particle scheme `lunar:avatar_air1`. |
| `particles/schemes/avatar_air2.particle.json` | 4345 | Snowstorm particle scheme `lunar:avatar_air2`. |
| `particles/schemes/avatar_air3.particle.json` | 4627 | Snowstorm particle scheme `lunar:avatar_air3`. |
| `particles/schemes/avatar_earth1.particle.json` | 4085 | Snowstorm particle scheme `lunar:avatar_earth1`. |
| `particles/schemes/avatar_earth2.particle.json` | 4087 | Snowstorm particle scheme `lunar:avatar_earth2`. |
| `particles/schemes/avatar_earth3.particle.json` | 4694 | Snowstorm particle scheme `lunar:avatar_earth3`. |
| `particles/schemes/avatar_fire1.particle.json` | 4713 | Snowstorm particle scheme `lunar:avatar_fire1`. |
| `particles/schemes/avatar_fire2.particle.json` | 4552 | Snowstorm particle scheme `lunar:avatar_fire2`. |
| `particles/schemes/avatar_fire3.particle.json` | 4745 | Snowstorm particle scheme `lunar:avatar_fire3`. |
| `particles/schemes/avatar_water.particle.json` | 4644 | Snowstorm particle scheme `lunar:avatar_water`. |
| `particles/schemes/blow_kiss_hearts.particle.json` | 1595 | Snowstorm particle scheme `lunar:blow_kiss_hearts`. |
| `particles/schemes/breathing_aura.particle.json` | 1707 | Snowstorm particle scheme `lunar:breathing_aura`. |
| `particles/schemes/bubbles.particle.json` | 4145 | Snowstorm particle scheme `lunar:bubbles`. |
| `particles/schemes/candies.particle.json` | 3697 | Snowstorm particle scheme `lunar:candies`. |
| `particles/schemes/candies_puke.particle.json` | 3707 | Snowstorm particle scheme `lunar:candies_puke`. |
| `particles/schemes/cauldron_bubbles.particle.json` | 1736 | Snowstorm particle scheme `lunar:cauldron_bubbles`. |
| `particles/schemes/cauldron_fire.particle.json` | 4257 | Snowstorm particle scheme `lunar:cauldron_fire`. |
| `particles/schemes/charge_up1.particle.json` | 3390 | Snowstorm particle scheme `lunar:charge_up1`. |
| `particles/schemes/charge_up2.particle.json` | 3639 | Snowstorm particle scheme `lunar:charge_up2`. |
| `particles/schemes/charge_up3.particle.json` | 3606 | Snowstorm particle scheme `lunar:charge_up3`. |
| `particles/schemes/charge_up4.particle.json` | 3509 | Snowstorm particle scheme `lunar:charge_up4`. |
| `particles/schemes/charge_up5.particle.json` | 1784 | Snowstorm particle scheme `lunar:charge_up5`. |
| `particles/schemes/charge_up6.particle.json` | 3390 | Snowstorm particle scheme `lunar:charge_up6`. |
| `particles/schemes/charge_up7.particle.json` | 3672 | Snowstorm particle scheme `lunar:charge_up7`. |
| `particles/schemes/christmas_ice_shatter.particle.json` | 3739 | Snowstorm particle scheme `lunar:christmas_ice_shatter`. |
| `particles/schemes/christmas_iceberg.particle.json` | 3643 | Snowstorm particle scheme `lunar:christmas_iceberg`. |
| `particles/schemes/christmas_icespray.particle.json` | 3719 | Snowstorm particle scheme `lunar:christmas_icespray`. |
| `particles/schemes/christmas_snow.particle.json` | 3720 | Snowstorm particle scheme `lunar:christmas_snow`. |
| `particles/schemes/christmas_snowballs.particle.json` | 3048 | Snowstorm particle scheme `lunar:christmas_snowballs`. |
| `particles/schemes/christmas_snowpuffs.particle.json` | 3841 | Snowstorm particle scheme `lunar:christmas_snowpuffs`. |
| `particles/schemes/cobra_kick_trail.particle.json` | 4060 | Snowstorm particle scheme `lunar:cobra_kick_trail`. |
| `particles/schemes/cold_breath.particle.json` | 3240 | Snowstorm particle scheme `lunar:cold_breath`. |
| `particles/schemes/crying.particle.json` | 3300 | Snowstorm particle scheme `lunar:crying`. |
| `particles/schemes/easter_petals.particle.json` | 1650 | Snowstorm particle scheme `lunar:easter_petals`. |
| `particles/schemes/fireworks.particle.json` | 4255 | Snowstorm particle scheme `lunar:fireworks`. |
| `particles/schemes/ghosts.particle.json` | 3977 | Snowstorm particle scheme `lunar:ghosts`. |
| `particles/schemes/green_sparkles.particle.json` | 3177 | Snowstorm particle scheme `lunar:green_sparkles`. |
| `particles/schemes/heart_aura.particle.json` | 1175 | Snowstorm particle scheme `lunar:heart_aura`. |
| `particles/schemes/heart_fountain.particle.json` | 4217 | Snowstorm particle scheme `lunar:heart_fountain`. |
| `particles/schemes/high_five_clap.particle.json` | 3645 | Snowstorm particle scheme `lunar:high_five_clap`. |
| `particles/schemes/jetpack_fire.particle.json` | 4161 | Snowstorm particle scheme `lunar:jetpack_fire`. |
| `particles/schemes/js_heart.particle.json` | 4544 | Snowstorm particle scheme `lunar:js_heart`. |
| `particles/schemes/js_letter_j.particle.json` | 4294 | Snowstorm particle scheme `lunar:js_letter_j`. |
| `particles/schemes/js_letter_plus.particle.json` | 3527 | Snowstorm particle scheme `lunar:js_letter_plus`. |
| `particles/schemes/js_letter_s.particle.json` | 4292 | Snowstorm particle scheme `lunar:js_letter_s`. |
| `particles/schemes/karate_chop_aura.particle.json` | 1688 | Snowstorm particle scheme `lunar:karate_chop_aura`. |
| `particles/schemes/karate_chop_smoke.particle.json` | 2560 | Snowstorm particle scheme `lunar:karate_chop_smoke`. |
| `particles/schemes/loading.particle.json` | 1559 | Snowstorm particle scheme `lunar:loading`. |
| `particles/schemes/lucky_day.particle.json` | 3533 | Snowstorm particle scheme `lunar:lucky_day`. |
| `particles/schemes/lucky_day_vacuum.particle.json` | 3557 | Snowstorm particle scheme `lunar:lucky_day_vacuum`. |
| `particles/schemes/make_it_rain.particle.json` | 4317 | Snowstorm particle scheme `lunar:make_it_rain`. |
| `particles/schemes/money.particle.json` | 2415 | Snowstorm particle scheme `lunar:money`. |
| `particles/schemes/music_notes.particle.json` | 3858 | Snowstorm particle scheme `lunar:music_notes`. |
| `particles/schemes/music_notes_1.particle.json` | 3955 | Snowstorm particle scheme `lunar:music_notes_1`. |
| `particles/schemes/popcorn_kernels.particle.json` | 4005 | Snowstorm particle scheme `lunar:popcorn_kernels`. |
| `particles/schemes/pure_salt.particle.json` | 3991 | Snowstorm particle scheme `lunar:pure_salt`. |
| `particles/schemes/pwr_flare.particle.json` | 3842 | Snowstorm particle scheme `lunar:pwr_flare`. |
| `particles/schemes/pwr_jump.particle.json` | 3395 | Snowstorm particle scheme `lunar:pwr_jump`. |
| `particles/schemes/pwr_sparks.particle.json` | 3136 | Snowstorm particle scheme `lunar:pwr_sparks`. |
| `particles/schemes/rainbow.particle.json` | 4636 | Snowstorm particle scheme `lunar:rainbow`. |
| `particles/schemes/rocket_start.particle.json` | 1996 | Snowstorm particle scheme `lunar:rocket_start`. |
| `particles/schemes/rocket_trail.particle.json` | 4104 | Snowstorm particle scheme `lunar:rocket_trail`. |
| `particles/schemes/sneeze.particle.json` | 1776 | Snowstorm particle scheme `lunar:sneeze`. |
| `particles/schemes/sparkleaura.particle.json` | 1615 | Snowstorm particle scheme `lunar:sparkleaura`. |
| `particles/schemes/sparkles.particle.json` | 1948 | Snowstorm particle scheme `lunar:sparkles`. |
| `particles/schemes/spit.particle.json` | 3742 | Snowstorm particle scheme `lunar:spit`. |
| `particles/schemes/star_power_rainbow.particle.json` | 3968 | Snowstorm particle scheme `lunar:star_power_rainbow`. |
| `particles/schemes/star_power_ring.particle.json` | 3371 | Snowstorm particle scheme `lunar:star_power_ring`. |
| `particles/schemes/vomit.particle.json` | 3710 | Snowstorm particle scheme `lunar:vomit`. |
| `particles/schemes/wand_spell.particle.json` | 2020 | Snowstorm particle scheme `lunar:wand_spell`. |
| `particles/schemes/zen_aura.particle.json` | 1929 | Snowstorm particle scheme `lunar:zen_aura`. |
| `particles/schemes/zen_aura_2.particle.json` | 3736 | Snowstorm particle scheme `lunar:zen_aura_2`. |
| `particles/schemes/zen_aura_3.particle.json` | 3792 | Snowstorm particle scheme `lunar:zen_aura_3`. |
| `sprays.json` | 1979 | Spray catalog (5 entries). |

## Totals

91 metadata files, 4,128,296 bytes, plus `MANIFEST.txt` and this `README.md`.
