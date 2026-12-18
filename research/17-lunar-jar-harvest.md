# 17 - Lunar jar harvest (non-GUI)

[LOCAL] All assets below come from the local Lunar Client install. Per `ASSETS-LOCAL-ONLY.md`: private project, not distributed, use as reference, replace before any public release.

- Jar: `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` - 70,850,623 B, 20,927 entries (70.8 MB)
- Data dirs: `%USERPROFILE%\.lunarclient\textures`, `shared\assets\indexes`, `offline\multiver`, `jit`
- GUI textures are desk 16's (`research/16`); this desk covers fonts/icons/data/shaders/sounds only.
- Harvested 2026-12-18. Staged copies: `research/17/lunar-harvest/` (see `MANIFEST.tsv` for SHA-256 per file).

## Staging summary

| Root | Files | Bytes |
|---|---:|---:|
| `jar/` (original jar entry paths) | 928 | 11,747,417 |
| `install/` (paths relative to `.lunarclient`) | 256 | 8,812,954 |
| **Total** | **1,184** | **20,560,371 (~19.6 MiB)** |

Cap was ~80 MB, so nothing in the staged set was cut for size. Layout keeps original relative paths under `jar/` or `install/`.

Not staged (still in the Lunar install): all `.ogg` audio (11.0 MB), `jit` cosmetic models/shaders (31.8 MB), cosmetic `.bobj`/`.webp` textures, backgrounds (6.9 MB), previews (1.0 MB), custom skies (2.3 MB), emote-wheel icons (624 KB), particle textures, and GUI/branding art. Only text/data files and small icons/fonts were copied.

## 1. Fonts and icons

### 1.1 Fonts - `lunar:font/*` providers + TTFs

| Path | Bytes |
|---|---:|
| `assets/lunar/fonts/roboto-regular.ttf` | 171,676 |
| `assets/lunar/fonts/roboto-bold.ttf` | 170,760 |
| `assets/lunar/fonts/roboto-medium.ttf` | 172,064 |
| `assets/lunar/fonts/roboto-light.ttf` | 170,420 |
| `assets/lunar/fonts/roboto-thin.ttf` | 171,904 |
| `assets/lunar/fonts/roboto-black.ttf` | 171,480 |
| `assets/lunar/fonts/roboto-italic.ttf` | 173,932 |
| `assets/lunar/fonts/roboto-bolditalic.ttf` | 174,952 |
| `assets/lunar/fonts/roboto-mediumitalic.ttf` | 176,864 |
| `assets/lunar/fonts/roboto-lightitalic.ttf` | 176,616 |
| `assets/lunar/fonts/roboto-thinitalic.ttf` | 176,300 |
| `assets/lunar/fonts/roboto-blackitalic.ttf` | 177,552 |
| `assets/lunar/fonts/raleway-extrabold.ttf` | 178,128 |
| `assets/lunar/fonts/raleway-light.ttf` | 182,376 |

14 TTFs, 2,445,024 B total. Roboto is the UI body face; Raleway is used for headings/logo-weight text.

### 1.2 Emoji sheets - `lunar:font/emoji_*.png`

Declared by `assets/lunar/font/emoji.json` (8 bitmap providers, `height=8`, `ascent=7`, 16 chars each = 128 glyphs).

| Path | Dimensions | Format | Bytes |
|---|---|---|---:|
| `assets/lunar/textures/font/emoji_0.png` | 512x512 | PNG | 241,497 |
| `assets/lunar/textures/font/emoji_1.png` | 512x512 | PNG | 434,213 |
| `assets/lunar/textures/font/emoji_2.png` | 512x512 | PNG | 435,354 |
| `assets/lunar/textures/font/emoji_3.png` | 512x512 | PNG | 361,848 |
| `assets/lunar/textures/font/emoji_4.png` | 512x512 | PNG | 378,798 |
| `assets/lunar/textures/font/emoji_5.png` | 512x512 | PNG | 484,786 |
| `assets/lunar/textures/font/emoji_6.png` | 512x512 | PNG | 420,126 |
| `assets/lunar/textures/font/emoji_7.png` | 512x512 | PNG | 112,885 |

2,869,507 B total. `assets/lunar/emoji/shortcodes.json` (175,456 B) maps shortcodes to them: 1,912 shortcodes, 1,377 unicode entries, 1,328 character entries, plus twemoji/emojibase/textSymbols base strings.

### 1.3 Badges - `lunar:badges/*`

Root: `textures/assets/lunar/badges/`; catalog `textures/assets/lunar/badges.json` (46 badges, every resource resolves on disk).

- 36 static webp at **16x16**, 5,574 B total: `76, apex, ballone, ballthree, balltwo, blackmoon, chat-diamond, chat-gold, chat-plain, christmas-tree, dancing, diamond, dog, easter-egg, hat, icecream, jordan, lunar-diamond, lunar-gold, lunar-plain, lunar7, lunar_twitchcon, macguy, physci, plus, pumpkin, shirt-diamond, shirt-gold, shirt-plain, snowflake, translators, tuxedo_badge, tux_black, tux_gold, tux_silver, wrench`
- 9 webp at **32x32**, 3,226 B total: `dragon_head, fistbronze, fistdiamond, fistgold, fistsilver, medal, pvphq, shoppingcart, snake`
- `trophy.webp` - 16x176 animated strip, webp, 330 B + `trophy.webp.mcmeta` (frametime 2, 16x16 frames)
- `trophy.gif` - 16x16, GIF, 1,572 B

All 48 files are tiny (<2 KB each except the GIF); the whole badge set is ~10.8 KB.

### 1.4 Sprays - `lunar:sprays/*`

`textures/assets/lunar/sprays.json` (2,689 B) is an array of 7 sprays: `fx` (id 1), `rocket` (34), `astro` (67), `lunar_plus` (68), `lunar_gold` (69), `lunar_client` (102), `happy_holiday` (103). Fields: id, name, resource, canCover, animated, glowing, particleColor, width/height (default 1), offset, duration. **No spray image files exist on disk** - all 7 resources are server-pushed, so only the catalog is harvestable.

### 1.5 HUD, menu and item icons

| Source | Files | Bytes | Format / dimensions |
|---|---:|---:|---|
| `assets/lunar/icons/features/*` | 253 | 203,941 | PNG, 125 at 20x20 + 124 at 52x52 + 3 at 18x18 + 1 at 50x50 |
| `assets/lunar/icons/mainmenu/*` | 96 | 442,379 | 87 PNG + 9 SVG; PNG dims: 72 at 60x82, 5 at 20x20, 2 at 24x24, 2 at 17x17, 2 at 96x96, 1 each 1280x360, 360x60, 64x64, 21x21 |
| `assets/lunar/icons/cosmetics/*` | 29 | 26,346 | PNG, 18 at 40x40, 6 at 32x32, 2 at 28x28, 1 each 16x16/20x20/64x64 |
| `assets/lunar/icons/assets/*` | 39 | 25,306 | PNG, 12 at 16x16, 5 at 32x32, 4 at 17x17, 3 at 12x12, 2 at 10x10, 2 at 15x15, 2 at 64x64, plus 9 misc |
| `assets/lunar/icons/rewind/*` | 8 | 10,314 | PNG, 6 at 16x16 + 2 at 24x24 |
| `assets/lunar/icons/settings/*` | 7 | 3,240 | PNG, 3 at 16x16, 2 at 18x18, 1 at 12x12, 1 at 32x32 |
| `assets/lunar/icons/stars/*` | 6 | 8,614 | PNG, 4 at 26x28, 1 at 12x12, 1 at 64x64 |
| `assets/lunar/icons/profiles/*` | 5 | 2,440 | PNG, 20x20 |
| `assets/lunar/icons/sort_icons/*` | 4 | 2,300 | PNG, 24x24 |
| other `icons/` PNG/SVG | 57 | ~0.38 MB | single menu/audio/auth/compass/console/star icons; `round-compass.png` 1255x1255 (231,504 B), `compass-modern.png` 1186x122 (31,462 B), `icons.png` 512x512 |
| `assets/lunar/mobs/*.png` | 95 | 114,833 | PNG mob head icons (HUD/entity list) |
| `assets/lunar/skyblock/**/*.png` | 114 | ~4.9 MB | PNG item/mob/dungeon-map icons (`hud/`, `dungeon/map_icon/`, `inventorybuttons/`, `entity/`) |
| `textures/assets/lunar/icons/alerts/*` | 27 | 6,818 | webp, 9 icons x 3 densities (18x18, 36x36, 72x72) |
| `textures/assets/lunar/icons/hypixel/*` | 25 | 114,666 | webp, 64x64 and 128x128 game-mode logos |
| `textures/assets/lunar/emotes/icons/*` | 172 | 623,786 | webp 420x420 emote-wheel icons (not staged; GUI-adjacent, desk 16) |

Jar `icons/` total: **504 files, 1,103,212 B**. The feature icon pair set (`*-20x20` + `*-52x52`) is the mod-list contract; skyblock HUD icons are the largest single binary group.

## 2. Sounds - `lunar:sound/*`

15 OGG Vorbis files, 10,972,580 B total. Duration from Ogg granule / sample rate.

| Path | Duration | Bytes | Where Lunar uses it |
|---|---:|---:|---|
| `sound/friend_message.ogg` | 2.83 s | 20,829 | friend-message notification (`.../hwkaxficuoyrqs/azclvnykshjxqx.class`, `bridge$getSoundHandler`) |
| `sound/heartbeat.ogg` | 0.49 s | 11,868 | low-health heartbeat (ModDamageTint `HEARTBEAT_AUDIO`, plus 3 classes) |
| `sound/transition.ogg` | 1.05 s | 20,015 | menu open/close transition (`.../hucwpmgbymkvbq/libxytmnxtgroc.class`) |
| `sound/voice_up.ogg` | 0.52 s | 10,819 | voice-chat volume up (`.../ekrywjljthmaqc/fctvaxaxdrcffi.class`) |
| `sound/voice_down.ogg` | 0.50 s | 10,301 | voice-chat volume down (paired counterpart; no direct string ref) |
| `sound/spray/spraySound1.ogg` | 0.28 s | 9,335 | spray placement (`.../ptqluowbnpxkso/vlkwwbzvzhmsee.class`) |
| `sound/spray/spraySound2.ogg` | 0.33 s | 10,085 | spray placement |
| `sound/spray/spraySound3.ogg` | 0.31 s | 10,077 | spray placement |
| `sound/spray/spraySound4.ogg` | 0.39 s | 10,923 | spray placement |
| `sound/jingle_bells.ogg` | 138.32 s | 1,786,856 | Christmas music player (`.../hucwpmgbymkvbq/rndfrzbzkbwofh.class`) |
| `sound/jingle_through_the_snow.ogg` | 165.45 s | 2,108,545 | Christmas music player |
| `sound/silent_night.ogg` | 113.68 s | 1,534,821 | Christmas music player |
| `sound/twelve_days_of_christmas.ogg` | 234.98 s | 3,153,475 | Christmas music player |
| `sound/we_wish_you.ogg` | 118.78 s | 2,274,631 | Christmas music player |
| `sound/sound_id_map.json` | - | 73,138 | vanilla sound-id alias map, ~896 keys (two keys collide case-insensitively) |
| `sound_mod/sound_mappings.json` | - | 29,683 | Sound Changer display names/categories: modern 276 names/6 categories, legacy 74 names/5 categories |

`assets/lunar/sound/sound_id_map.json` + `sound_mappings.json` are the whole Sound Changer data contract (`lunar_lib-audio`).

## 3. Shaders

### 3.1 `assets/lunar/shaders/*` - 16 files, 10,085 B

| Path | Bytes | Declared uniforms / IO |
|---|---:|---|
| `font.fsh` | 183 | `sampler2D textureSampler`; varying `texCoord, vertexColor` |
| `font.vsh` | 259 | `mat4 projMat`; attribute `vertex, color, uv`; varying `texCoord, vertexColor` |
| `p.fsh` | 67 | - |
| `p.vsh` | 124 | `mat4 projMat`; attribute `vertex` |
| `pc.fsh` | 89 | varying `vertexColor` |
| `pc.vsh` | 198 | `mat4 projMat`; attribute `vertex, color`; varying `vertexColor` |
| `pt.fsh` | 143 | `sampler2D textureSampler`; varying `texCoord` |
| `pt.vsh` | 186 | `mat4 projMat`; attribute `vertex, uv`; varying `texCoord` |
| `ptc.fsh` | 183 | `sampler2D textureSampler`; varying `texCoord, vertexColor` |
| `ptc.vsh` | 259 | `mat4 projMat`; attribute `vertex, color, uv`; varying `texCoord, vertexColor` |
| `post/blit.glsl` | 315 | post-process blit |
| `post/color_saturation.glsl` | 1,551 | saturation post |
| `post/cosmetic_highlight.glsl` | 1,991 | cosmetic highlight post |
| `post/menu_blur.glsl` | 1,534 | menu blur |
| `post/motion_blur.glsl` | 636 | motion blur |
| `post/rewind_dof.glsl` | 2,367 | Rewind depth-of-field |

### 3.2 `assets/minecraft/shaders/*` - 21 files

| Path | Bytes | Uniforms |
|---|---:|---|
| `core/lunar_gui_item_glint_v1_21_6.fsh` | 1,062 | `Sampler0, GlintSampler` |
| `core/lunar_gui_item_glint_v1_21_6.vsh` | 1,238 | `Sampler1, Sampler2` |
| `core/lunar_gui_item_glint_v26_1.vsh` | 1,280 | `Sampler1, Sampler2` |
| `core/lunar_position_tex_color_no_alpha.fsh` | 220 | `Sampler0` |
| `core/lunar_position_tex_color_no_alpha.json` | 578 | shader pipeline definition |
| `core/lunar_position_tex_color_no_alpha_v26_3.fsh` | 335 | `Sampler0` |
| `core/position_normal_tex_lightmap.fsh` | 427 | `Sampler0, ColorModulator, FogStart, FogEnd, FogColor` |
| `core/position_normal_tex_lightmap.vsh` | 795 | `ModelViewMat, ProjMat, Light0_Direction, Light1_Direction, Sampler0, Sampler2` |
| `core/position_normal_tex_lightmap.json` | 1,190 | shader pipeline definition |
| `core/position_tex_color_normal_replacement.fsh` | 490 | `Sampler0, ColorModulator, FogStart, FogEnd, FogColor` |
| `core/position_tex_color_normal_replacement.vsh` | 498 | `ModelViewMat, ProjMat, FogShape` |
| `core/position_tex_color_normal_replacement.json` | 1,150 | shader pipeline definition |
| `core/position_tex_color_normal_replacement_v26_3.fsh` | 647 | `Sampler0, ColorModulator, FogStart, FogEnd, FogColor` |
| `core/position_tex_color_normal_replacement_v26_3.vsh` | 718 | `ModelViewMat, ProjMat, FogShape` |
| `core/position_tex_normal_v26_2.fsh` | 1,038 | `Sampler0` |
| `core/position_tex_normal_v26_2.vsh` | 1,167 | - |
| `core/position_tex_normal_v26_3.fsh` | 725 | `Sampler0` |
| `core/position_tex_normal_v26_3.vsh` | 890 | - |
| `post/lunar_entity_outline_1_7.json` | 1,112 | post pipeline definition |
| `program/lunar_entity_outline_1_7.json` | 619 | program pipeline definition |
| `program/lunar_entity_sobel_1_7.fsh` | 901 | `DiffuseSampler` |

### 3.3 `textures/assets/lunar/shaders/` - cloak shaders

| Path | Bytes | Notes |
|---|---:|---|
| `cloaks/lunarplus_glow_logo.fsh` | 1,233 | Lunar+ glow cloak |
| `cloaks/testerplus_rainbow.fsh` | 805 | Tester+ rainbow cloak |

A third cloak shader exists in `jit/assets/lunar-jit/cosmetics/cloaks/endportal_bw/endportal_bw.fsh` (1,231 B); staged.

### 3.4 `textures/assets/lunar/cosmetics/indexes/shader_textures.json` - 15 entries

Each entry: `fragment {type,value}`, `vertex {type,value}`, `uniforms[]`, optional `samplers[]`, `renderOnTick`, `renderWidth`, `renderHeight`.

| Texture key | Uniforms | Render size |
|---|---|---|
| `cloaks/testerplus_shader_rainbow.webp` | TimeSeconds | 176x136 |
| `cloaks/lunarplus_glow/lunarplus_glow.webp` | OutSize, TimeSeconds, VelocitySmooth, LunarPlusColor | 660x510 |
| `cloaks/staff_dev/staff_dev.webp` | OutSize, TimeSeconds | 814x629 |
| `cloaks/staff_holographic/staff_holographic.webp` | OutSize, TimeSeconds | 814x629 |
| `cloaks/staff_infinity/staff_infinity.webp` | OutSize, TimeSeconds | 660x510 |
| `cloaks/dev_end_portal/dev_end_portal.webp` | OutSize, TimeSeconds | 1716x1326 |
| `cloaks/endportal_bw/endportal_bw.webp` | OutSize, TimeSeconds | 1716x1326 |
| `cloaks/leaves/leaves.webp` | BiomeColor | 176x136 |
| `cloaks/halloween_eye/halloween_eye.webp` | OutSize | 176x136 |
| `cloaks/holo_bunny/holo_bunny.webp` | TimeSeconds | 176x136 |
| `cloaks/snow_drive/snow_drive.webp` | TimeSeconds | 176x136 |
| `cloaks/dev_creepy_smile/dev_creepy_smile.webp` | VelocitySmooth | 176x136 |
| `cloaks/ingame_debug/normal_debug.webp` | - | 176x136 |
| `cloaks/ingame_debug/position_debug.webp` | - | 176x136 |
| `cloaks/ingame_debug/screen_debug.webp` | - | 176x136 |

Vertex modes seen: `simple`, `positioned`, `positioned_proj`. Thirteen entries set `renderOnTick`.

## 4. Data JSON

### 4.1 Core data from the jar

| Path | Bytes | Shape | Purpose |
|---|---:|---|---|
| `assets/lunar/font/emoji.json` | 14,959 | object{1}: providers[8] | bitmap emoji font providers (8 sheets, 16 chars each, height 8/ascent 7) |
| `assets/lunar/emoji/shortcodes.json` | 175,456 | object{8} | shortcode/unicode/character dictionaries for chat emoji (1,912 shortcodes) |
| `assets/lunar/data/hypixel/autocomplete.json` | 2,221 | object{11} | Hypixel command autocomplete: party, p, ignore, lobby, play, chat, duel, friend, stream, msg, nick, guild |
| `assets/lunar/hypixel/bedwars_levels_format.json` | 7,788 | object{1}: formats[101] | BedWars prestige formats `{name, colors, symbol}` |
| `assets/lunar/profanity/profanity_filter.json` | 3,762 | object{2}: regex, words | regex normal 11 / high 72; word lists normal 14 / high 34 |
| `assets/lunar/sound/sound_id_map.json` | 73,138 | object, ~896 keys | vanilla sound-id alias map (Sound Changer) |
| `assets/lunar/sound_mod/sound_mappings.json` | 29,683 | object{2}: modern, legacy | sound display names + categories |

### 4.2 Data from `textures/`

| Path | Bytes | Shape | Purpose |
|---|---:|---|---|
| `badges.json` | 9,965 | array[46] | badge catalog (id, name, description, resource, releasedAt, animated) |
| `sprays.json` | 2,689 | array[7] | spray catalog; images server-pushed |
| `cosmetics.json` | 4,103,077 | array[5,866] | full cosmetic catalog (id, name, resource, category, indexType, morph, colors, tags, slots); all 5,866 resources appear in `jit_index` |
| `emotes/emotes.json` | 44,375 | object{4}: props[54], actions[188], meshes{54}, emotes[184] | emote catalog with duration/looping/author + part/action/mesh maps |
| `cosmetics/index` | 624,931 | CSV, 4,911 lines | cosmetic id catalog: id, name, category, index type, model path, colours |
| `cosmetics/compat.json` | 3,036 | object | cosmetic compatibility presets |
| `cosmetics/constants.molang` | 6,835 | text | Molang constants for cosmetic animation |
| `cosmetics/functions.molang` | 7,569 | text | Molang helper functions |
| `particles/configuration.json` | 41,679 | object{50} | particle scheme configuration |
| `particles/schemes/*.particle.json` | 78 files | object per file | per-effect particle schemes |
| `jit_index` | 1,695,880 | 13,766 lines | texture path -> sha1, size, mtime index |

### 4.3 `indexes/*.json`

| Path | Bytes | Shape | Purpose |
|---|---:|---|---|
| `shared/assets/indexes/1.8.json` | 78,494 | object{1}: objects{734} | Mojang 1.8 asset index (path -> hash + size) for the version manifest/downloader |
| `textures/.../cosmetics/indexes/bodywear.json` | 2,964 | object{104} | bodywear id -> model/texture |
| `textures/.../cosmetics/indexes/hats.json` | 5,511 | object{170} | hat id -> model/texture |
| `textures/.../cosmetics/indexes/cosmetic_morphs.json` | 867 | object{10} | cosmetic morph id map |
| `textures/.../cosmetics/indexes/shader_textures.json` | 6,257 | object{15} | cloak texture -> shader + uniforms (section 3.4) |

### 4.4 Loose data in `offline/multiver/`

| Path | Bytes | Shape | Purpose |
|---|---:|---|---|
| `waypoint-patterns.json` | 191 | object{2} | waypoint chat regexes: `coordinates`, `hcf` (named x/y/z groups) |
| `kill-sound-chat-patterns.json` | 963 | array[2] | chat patterns that trigger kill sounds |
| `user-message-patterns.json` | 709 | object{6} | message parsing: vanilla, vanillaWhisper, hypixel, hypixelWhisper, hypixelSkyBlock |
| `tier-tagger.json` | 8,223 | object{4}: tiertests, mctiers, subtiers, pvphq | PvP tier lookup tables |
| `vanilla_capes.json` | 6,669 | array[51] | vanilla cape catalog |
| `hypixel/quickplay.json` | 12,304 | array[22] | quickplay game -> command/lobby |
| `hypixel/teamview.json` | 915 | object{2}: partySupport, blacklist | Team View rules |
| `hypixel/bedwars.json` | 6,183 | object{2}: bed_locations, build_heights | per-map bed coordinates and build limits |

BedWars textures (not staged, under `textures/assets/lunar/textures/`): 8 `bedwars_coloured_beds` PNGs (4,952 B), 16 `bedwars_height_limit` wool PNGs (5,229 B), `height_limit/barrier.png` (225 B) - 25 PNGs, 10,406 B.

### 4.5 `hypixel/skyblock/*` (47 JSON files, ~2.4 MB)

| Path | Bytes | Shape | Purpose |
|---|---:|---|---|
| `adblock-websites.json` | 604 | array[30] | blocked ad/redirect domains |
| `api-items-override.json` | 3,874 | object{84} | item-id overrides for the API layer |
| `api-materials-override.json` | 10,041 | object{293} | material overrides |
| `autocomplete-warps.json` | 957 | array[78] | warp names for autocomplete |
| `chocolate-factory-prices.json` | 752 | object{20} | Chocolate Factory item prices |
| `commands.json` | 11,305 | object{37} | SkyBlock command aliases/definitions |
| `compactor-recipes.json` | 26,688 | object{292} | compactor recipe table |
| `deployable-textures.json` | 1,525 | object{3} | flare deployable textures |
| `enchants.json` | 21,618 | array[158] | enchantment metadata |
| `fairy-souls.json` | 16,994 | object{17} | fairy soul coordinates per island |
| `garden.json` | 6,657 | object{1}: milestones | garden milestone data |
| `glacite-tunnels.json` | 188,006 | object{2}: nodes, links | Glacite Tunnels waypoint graph |
| `hoppity-eggs.json` | 18,702 | object{15} | Hoppity egg locations per island |
| `important-items.json` | 2,566 | object{2}: dungeons, kuudra | important item lists |
| `important-npc-locations.json` | 2,247 | object{9} | NPC coordinates per island |
| `item-abilities.json` | 29,806 | object{5} | chat/sound triggers, exceptions, handled items, mining abilities |
| `item-shop-prices.json` | 35,379 | object{3}: bits, skyMart, chocolate | shop price tables |
| `item-textures.json` | 43,735 | object{3}: items, pets, runes | item/pet/rune texture map |
| `kuudra-waypoints.json` | 1,580 | object{2}: pearl, stun | Kuudra waypoint coordinates |
| `max-levels.json` | 345 | object{2}: skills, pets | max level tables |
| `metal-detector-locations.json` | 9,227 | object{4} | detector spots: Gold, Diamond, Emerald, Lapis |
| `middle-click.json` | 5,201 | array[62] | middle-click menu entries |
| `mineshaft-corpse-waypoints.json` | 5,475 | object{23} | corpse waypoints by type |
| `minions.json` | 8,173 | object{2}: categories, xp | minion catalog + XP |
| `modern-islands.json` | 484 | object{23} | island id -> modern metadata |
| `pest-textures.json` | 981 | array[14] | pest texture map |
| `pets.json` | 11,684 | object{92} | pet metadata |
| `profit-tracker-drops.json` | 30,090 | object{7} | drop tables: slayer, dungeons, farming, mining, foraging... |
| `shards.json` | 23,784 | object{326} | attribute shard metadata |
| `skill-xp.json` | 5,594 | object{6} | skill XP tables |
| `skyblock-vanilla-items.json` | 749,526 | object{6,341} | vanilla-item -> SkyBlock item map (largest data table) |
| `sphinx-key.json` | 820 | object{15} | Sphinx riddle Q/A |
| `splits.json` | 8,413 | object{2}: catacombs, kuudra | split definitions |
| `stacking-enchants.json` | 843 | object{7} | stacking enchant ids |
| `tab-widgets.json` | 3,548 | array[45] | tab-list widget parsers |
| `unlisted-items.json` | 103,804 | object{1,144} | unlisted/AH item metadata |
| `vendor-items.json` | 1,018 | object{5} | vendor tiers: Basic..Infernal |
| `dungeon/quiz-key.json` | 3,449 | object{6} | dungeon quiz answers |
| `dungeon/rooms.json` | 81,020 | array[147] | dungeon room metadata |
| `dungeon/routes.json` | 201,685 | ZIP archive (271 `.lcroute` entries), despite `.json` name | pre-recorded dungeon routes |
| `dungeon/trash-items.json` | 1,924 | array[82] | dungeon trash item list |
| `dungeon/waterboard-solutions.json` | 41,789 | object{3}: normal, fast, experimental | waterboard puzzle solutions |
| `fishing/baits.json` | 627 | array[31] | bait catalog |
| `fishing/sea-creatures.json` | 19,515 | object{87} | sea creature metadata |
| `fishing/trophy-fish-fillet.json` | 2,066 | object{72} | trophy fish data |
| `fishing/trophy-frog-fillet.json` | 1,364 | object{48} | trophy frog data |
| `mining/gemstone-route.json` | 1,130 | array[23] | gemstone route waypoints |

### 4.6 `lunar:dynamic/*`

No static `lunar:dynamic/*` files exist in the install. Dynamic content is server-pushed at runtime (same channel that supplies spray images); nothing to harvest.

## 5. Duplicates

SHA-256 comparison of all 20,927 jar files against all 719 files in `textures/`:

- **0 identical files** between the jar and the textures dir.
- Within the jar: 20 duplicate hash groups, 21 redundant entries. Examples: `assets/lunar/mobs/wither.png == assets/lunar/skyblock/hud/goldor.png`; `assets/lunar/icons/assets/accept-16x16.png == assets/lunar/icons/settings/checked-16x16.png`; `assets/lunar/apollo/button_circle.png.mcmeta == button_circle_border.png.mcmeta`.

## 6. What saves us the most work - top 15

1. **`cosmetics.json` + `jit_index` + `cosmetics/index`** - 5,866 catalogued cosmetics, every resource already resolved to a texture path in the 13,766-line index; rebuilds the entire cosmetic DB and asset resolver without guessing.
2. **`emotes/emotes.json`** - 184 emotes with duration/looping/author plus 54 props, 188 actions and 54 meshes; the whole emote playback contract in one file.
3. **`shared/assets/indexes/1.8.json`** - exact 734-object vanilla 1.8 asset set; drives the version manifest, downloader and resource-pack checksum logic.
4. **Hypixel SkyBlock data pack (47 files, ~2.4 MB)** - item/material/enchant/pet/shard tables, dungeon rooms and routes, waypoints and price data; this is months of community-maintained data we would otherwise re-derive.
5. **`assets/lunar/shaders/*` + `shader_textures.json` + cloak `.fsh`** - exact uniform contract (`OutSize`, `TimeSeconds`, `VelocitySmooth`, `LunarPlusColor`, `BiomeColor`) and working GLSL for font, primitive and post passes.
6. **Emoji font system** - `emoji.json` (8 providers) + 8 512x512 sheets + `shortcodes.json` (1,912 shortcodes); complete chat-emoji rendering table.
7. **Roboto + Raleway TTFs** - 14 brand faces, ready for the launcher and HUD text stack with no licensing guesswork for local use.
8. **Badges** - `badges.json` plus all 47 badge images at exact 16x16/32x32/animated strip sizes; badge rendering and nametag parity in one pass.
9. **Sound set + sound maps** - 15 OGGs with confirmed consumers (friend message, heartbeat, transition, voice up/down, spray, Christmas music) plus the ~896-key vanilla alias map for the Sound Changer.
10. **Feature icon set** - 253 pairs of 20x20/52x52 PNGs; the mod-list UI can mirror Lunar's icon vocabulary immediately.
11. **Hypixel command surface** - `autocomplete.json`, `commands.json`, `autocomplete-warps.json`, `quickplay.json`; gives the exact command names, aliases and warp list.
12. **Waypoint data** - `waypoint-patterns.json` regexes plus Kuudra, mineshaft, Glacite, gemstone and dungeon route coordinates; parser and route features both get their fixtures.
13. **BedWars pack** - 101 prestige formats, per-map bed locations and build heights, plus the coloured bed/height-limit textures; the whole BedWars mod data side.
14. **Profanity filter** - 11/72 regexes and 14/34 word lists; chat filtering parity without hand-building a word list.
15. **`META-INF/lunar/genesis/*.json`** - 131 module manifests (feature, lib, event, ext) that map Lunar's module graph and dependencies; useful for architecture comparison and load-order questions.

Honourable mentions: 78 particle schemes, `hats.json` (170) and `bodywear.json` (104), `tier-tagger.json`, `vanilla_capes.json` (51), `particles/configuration.json` (50 effects).
