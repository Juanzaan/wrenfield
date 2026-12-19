# 127 - Lunar module behaviour inventory

Every Lunar module, what it actually does, which hooks it rides, and where our build stands.
Read-only research: one new file, nothing else touched.

Sources:

- `%TEMP%\swarm\web\Lunar-Client-Reversal` - Lunar Client 2.22.35, read from `src/reference/java`
  (5,778 readable classes; the catalog's module class name was located for every entry).
- `%TEMP%\lunar-full-src` - Lunar Client 2.23.41 decompiled corpus (class names obfuscated).
- `research/data/lunar-reversal-modules.json` (176 module entries, 1,484 options),
  `research/data/lunar-modules-options.json` (102 installed modules, 1,553 options),
  `research/data/lunar-hud-defaults.json` (enabled/anchor defaults),
  `research/lunar-map/modules.md`, `research/21-lunar-mod-framework-re.md`,
  `research/57-lunar-module-catalog-diff.md`, `research/81-module-parity-matrix.md`.
- `crates/ojbs-core/src/modules.rs` (`REGISTRY`, 121 rows) and
  `java/ojbs-helper/src/OjbsHelper.java` (70 HUD element ids, `hudDrawElementBody`).

Tags: **[LOCAL]** = read from the class body / repo in this session; **[INFERRED]** = deduced
from the module name, catalog description or options only.

---

## 0. Summary

- **186 entries**: 176 module entries from the Reversal catalog
  (176 rows, duplicates kept: `REWIND_HANDLERS` appears 7x, `COORDINATES`/`WAILA`/`MINIMAP`/`REWIND` twice) plus
  10 installed-only modules that have no Reversal twin.
- A class body was located and read for **176 of 176** Reversal entries [LOCAL]; no entry is name-only.
- Implementation class: **event hook** 72, **HUD-only** 64, **pure utility** 27, **mixin patch** 23.
- Effort (ours): **L** 35, **M** 71, **S** 80.
- Our status across the entries: registry row-only 70, missing 60, HUD PARTIAL 31, HUD DRAW 25.
- **No module class carries `@Mixin`** [LOCAL: 0 matches in 176 class bodies]. Modules ride Lunar event types
  (`EventTick`, `EventRenderHudBase`, `EventSecond`, ...) that the global mixin layer publishes; the vanilla
  surface is reached through `bridge$*` calls on the module's Minecraft bridge [LOCAL].
- The most common hooks: `EventTick` 43, `EventRenderHudBase` 32, `EventSecond` 15, `EventClientTick` 12, `EventDisconnect` 11, `EventChatMessage` 7, `EventServerJoin` 6, `EventRenderNameTag` 6, `EventWorld` 5, `EventRenderContainerSlot` 5, `EventKeybind` 5, `EventRenderItemGlint` 4.
- Cross-check against the installed jar: **155 of the 176** Reversal module ids appear as string literals
  in the 2.23.41 decompiled corpus, so the module surface survives the version bump [LOCAL: literal scan].

### 0.1 Caveats

- Counts are per **entry**, not per unique feature. The Reversal catalog repeats ids across deobfuscated
  twins and handlers (`REWIND_HANDLERS` 7x, `COORDINATES`/`WAILA`/`MINIMAP`/`REWIND` 2x each), and the
  102 installed modules therefore join 106 Reversal entries.
- `on` (`enabled_default`) is only known where `lunar-hud-defaults.json` has an element for the module;
  `?` means no recorded default, not "off".
- Options counts come from the catalogs verbatim. For `COMBO` the Reversal catalog lists 0 options even
  though the class carries option-building code, so treat the count as a floor.
- The 10 installed-only entries have no Reversal class body; their behaviour is [INFERRED] from the
  installed catalog description and options.

## 1. Method

1. **Locate the class.** Each Reversal catalog entry names a class (`Cps`, `Hitbox`, `Minimap`, ...). The name was
   resolved in `src/reference/java`; all 176 exist. Where several files share a name, the one that extends
   `AbstractFeature` and declares `getId()`/`registerOptions` was taken.
2. **Read the body.** Extracted per class: package, superclass, imports, event registration calls
   (`handle(EventX.class, ...)`, `method14(EventX.class, ...)`, `method2(EventX.class, ...)`), `bridge$*` bridge calls,
   `mc.*` accesses, inner HUD renderer classes (`extends HudElementBase` / `TypedHudRenderer`), option fields,
   declared methods, packet classes and string literals.
3. **Describe.** Behaviour lines name the event handlers, the HUD element the module owns, the data it reads and
   the effect it has. They are 1-3 lines and only claim what the body shows [LOCAL].
4. **Hooks.** The registered Lunar event types, plus "HUD element in the HUD registry" when the class owns a
   `HudElementBase`/`TypedHudRenderer`. No mixin targets are listed because module classes declare none.
5. **Our status.** Joined against the helper's element table (`hudElementIds` + the status comment block, parsed)
   and `REGISTRY`. Vocabulary: `HUD DRAW` / `HUD PARTIAL` (helper element with a draw path), `registry row-only`
   (a `REGISTRY` row with `implemented: false`), `registry implemented`, `missing`.
6. **Implementation class** - where the module's product lives:
   - `HUD-only` - owns a HUD element; the product is the drawn line/panel.
   - `event hook` - drives game state from Lunar event handlers (tick, entity, world, input, render).
   - `mixin patch` - changes a vanilla render/behaviour path (post-process shaders, item/skin/model transforms,
     fog/outline/nametag/crosshair replacement).
   - `network` - socket/websocket/upload protocol plumbing.
   - `pure utility` - debug, config, profile or parent/manager class with no draw of its own.
7. **Effort** is our implementation effort, not Lunar's complexity:
   - `S` - text/panel HUD from data the helper already exposes, or a one-hook toggle.
   - `M` - a new hook with state, custom geometry, a bounded data source, or a small editor.
   - `L` - a vanilla render/tick patch, world scanning, a multi-element family or a full GUI/network feature.

---

## 2.1 Combat (19)

`on` = enabled default from `lunar-hud-defaults.json` (`-` unknown). `opts` = option count in the catalog.

| id | name | on | opts | behaviour | hooks | our status | impl | effort |
|---|---|---:|---:|---|---|---|---|---|
| `ATTACK_INDICATOR` | Attack Indicator | no | 17 | Re-draws the vanilla attack indicator as a movable HUD element: mode (vanilla/custom), horizontal or vertical bar, icon, dynamic colour ramp low->high, background/border, optional vanilla/custom sounds; EventTick feeds the player's attack strength. | `EventRenderHudBase`, `EventTick`, `HUD element in the HUD registry` | registry row-only (attackindicator) | HUD-only | M |
| `COMBO` | Combo Counter | no | 0 | Counts consecutive hits: EventEntityStatus on damage to a player increments when the victim is the entity that last attacked you and the hit is within 4 ticks; EventTick resets on wasJustHurt; EventSecond zeroes after 80 ticks idle. HUD line 'Combo: N' / 'No Combo'. | `EventEntityStatus`, `EventSecond`, `EventTick`, `HUD element in the HUD registry` | HUD DRAW (combo #41); registry row-only (combo) | event hook | S |
| `COOLDOWNS` | Cooldowns | yes | 6 | HUD element that renders item/ability cooldowns as a circle or text with configurable mode, text position, circle start/end/edge colours and text colour; EventTick ages the tracked cooldowns. | `EventRenderHudBase`, `EventTick`, `HUD element in the HUD registry` | HUD DRAW (cooldowns #67); registry row-only (cooldowns) | HUD-only | M |
| `DAMAGE_TINT` | Damage Tint | ? | 5 | Low-health vignette and heartbeat: draws textures/misc/vignette.png tinted with a configurable colour/intensity below a health threshold, plays sound/heartbeat.ogg at a volume; skips creative, spectator and paused. Hooks HUD render + tick. | `EventRenderHudBase`, `EventRenderHudFocused`, `EventTick` | registry row-only (damagetint) | event hook | M |
| `HITBOX` | Hitbox | ? | 4 | Per-entity-type hitbox styles: a config list with match predicates and defaults (Player, Item, ExpOrb, ItemFrame, Firework, WitherSkull, Snowball, Fireball, Arrow, Projectile, Monster, Passive, Mob, Other), an entity-to-config lookup, a line pattern and max-distance option, and an EventTick handler that keeps the module's enabled state in sync with the vanilla debug-bounding-box flag (bridge$setDebugBoundingBox). | `EventTick` | registry row-only (hitbox) | event hook | M |
| `HIT_COLOR` | Hit Color | ? | 2 | Recolours the item glint while an item is hurt (hurtTime/deathTime), optionally only armour; hooks EventRenderItemGlint. Options hitArmorColor, shouldColorArmor. | `EventRenderItemGlint` | registry row-only (hitcolor) | event hook | S |
| `KILLSOUNDENTRY` | KillSoundEntry | ? | 3 | Child config row for one kill sound: sound file name, volume and a preview button; id is KILL_SOUND_<n>_CHILD. | - | missing | pure utility | S |
| `KILL_SOUNDS` | Kill Sounds | ? | 1 | Plays a user sound (mp3/wav in the killsounds folder, or a URL) when a kill is detected from attack/projectile/title/chat/world events; opens the sound folder, creates it if missing. | `EventAttack`, `EventChatMessage`, `EventProjectileBase`, `EventProjectileHit`, `EventProjectileRemove`, `EventProjectileSpawn`, `EventTitle`, `EventWorld`, `EventWorldLoad` | registry row-only (killsounds) | event hook | M |
| `KNOCKBACK_GROUND_GRAPH` | Ground Distance Graph | no | 8 | Records knockback ground distance per hit into a ring buffer and draws it as a bar graph HUD (hit colour, background, border, width/height, scan cap); EventWorldChange resets. | `EventRenderHudBase`, `EventTick`, `EventWorld`, `EventWorldChange`, `HUD element in the HUD registry` | HUD DRAW (knockback-ground-graph #53); registry row-only (knockbackgroundgraph) | HUD-only | L |
| `KNOCKBACK_JUMP_TIMING` | Jump Timing Feedback | ? | 4 | Displays a PERFECT / EARLY / LATE title telling you your jump timing after a hit, each with its own colour and a titleStayTicks duration. | - | HUD DRAW (knockback-jump-timing #54); registry row-only (knockbackjumptiming) | event hook | S |
| `KNOCKBACK_STATS` | Knockback Stats | no | 7 | HUD stats for the trainer: falling-hit percentage, current streak, average error, subject/value colours and a reset action; copies a summary to the clipboard. | - | registry row-only (knockbackstats) | HUD-only | S |
| `KNOCKBACK_TRAINER` | Knockback Trainer | ? | 4 | Measures knockback and evaluates your jump timing against targetTicks/windowTicks, plays voice_up.ogg on a falling hit with volume, exposes 'jump'/'reset' commands; resets on world change/disconnect. | `EventDisconnect`, `EventTick`, `EventWorld`, `EventWorldLoad` | registry row-only (knockbacktrainer) | event hook | M |
| `POTION_COUNTER` | Potion Counter | no | 1 | Counts potion stacks and mushroom stew across main/offhand inventory on EventInventoryUpdate and EventTick, then renders 'pot N' / 'soup N' on the HUD. | `EventInventoryUpdate`, `EventTick`, `HUD element in the HUD registry` | HUD DRAW (potion-counter #11); registry implemented (potion-counter) | HUD-only | S |
| `PVP_INFO` | PvP Info | ? | 3 | Tracks PvP session stats over a time period (kills, deaths, streak, K/D) and resets on world change or the reset command; shown as HUD text. | `EventServerJoin` | HUD PARTIAL (pvp-info #47); registry row-only (pvpinfo) | event hook | S |
| `REACH_DISPLAY` | Reach Display | no | 4 | On EventPreAttackEntity measures eye-to-target reach, remembers the last value and renders it (#.##); highlights attackable players, reverse order, hide zero, second-based decay. | `EventEntityStatus`, `EventPreAttackEntity`, `EventSecond`, `HUD element in the HUD registry` | HUD DRAW (reach #17); registry row-only (reachdisplay) | event hook | S |
| `SHIELDS` | Shields | ? | 8 | Shield status tracker: watches players' main/off-hand items, colours shields when active/inactive, plays block/break sounds, better-blocking and a 5-tick ignore window; explosion and attack events included. | `EventEntityStatus`, `EventExplosion`, `EventPlaySound`, `EventPreAttackEntity`, `EventTick` | registry row-only (shields) | event hook | M |
| `TNT_COUNTDOWN` | TNT Countdown | ? | 8 | Draws a countdown over primed TNT: tracks primed entities on join/tick, reads fuse and maximum fuse, renders text with prefix/colour/background, optionally adjusts fuse time for Bed Wars. | `EventEntityJoinWorld`, `EventServerChange`, `EventTick` | registry row-only (tntcountdown) | event hook | M |
| `TOTEM_COUNTER` | Totem Counter | yes | 11 | Counts totem pops per player from pop events, chat, tab entries and nametags; shows counts in nametag and tab list, reset keybind, and winner messages. Many display options. | `EventChatMessage`, `EventDisconnect`, `EventLocalPlayerDeath`, `EventRenderNameTag`, `EventRenderTabListEntry`, `EventTotemPop` | registry row-only (totemcounter) | event hook | L |
| `TOTEM_COUNTER_HUD_CHILD` | HUD | ? | 4 | HUD child that counts totems in your inventory plus pops, with icon mode, prefix, flip and HUD type; renders on EventRenderHudBase. | `EventRenderHudBase`, `HUD element in the HUD registry` | missing | HUD-only | S |

## 2.2 HUD (33)

`on` = enabled default from `lunar-hud-defaults.json` (`-` unknown). `opts` = option count in the catalog.

| id | name | on | opts | behaviour | hooks | our status | impl | effort |
|---|---|---:|---:|---|---|---|---|---|
| `ACTION_BAR` | Action Bar | no | 1 | HUD element that takes over the vanilla action-bar/overlay message (text + remaining time) so it can be moved and scaled; textShadow and 'minecraftDefault' options; hooks EventRenderHudBase. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD DRAW (action-bar #35); registry row-only (actionbar) | HUD-only | S |
| `AUDIO_SUBTITLES` | Audio Subtitles | no | 7 | HUD element that renders the subtitle feed with direction arrows: reads recent sounds from the sound handler, projects their position relative to the player (dot/normalize/subtract), fades by alive time; background, border, colours, display time. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD PARTIAL (audio-subtitles #68); registry row-only (audiosubtitles) | HUD-only | M |
| `BOSSBAR` | Boss Bar | yes | 5 | HUD element that re-renders the boss bar: custom bar or vanilla textures/gui/bars.png + icons.png, boss text, bar colour, Minecraft GUI scale; hooks EventRenderBossBar and EventRenderHudBase. | `EventRenderBossBar`, `EventRenderHudBase`, `HUD element in the HUD registry` | HUD PARTIAL (bossbar #34); registry row-only (bossbar) | HUD-only | M |
| `CLOCK` | Clock | no | 2 | HUD line with the local time, formatted h:mm / h:mm a / HH:mm with militaryTime and showAmPm options; refreshed on EventSecond. | `EventSecond`, `HUD element in the HUD registry` | HUD DRAW (clock #1); registry implemented (clock) | HUD-only | S |
| `COORDINATES` | Coordinates | yes | 11 | Coordinates HUD family: X/Y/Z, direction, biome and render-count rows as children; reads player position, LevelRenderer culled/uncounted counts, shows while typing/chat-open, copy-to-clipboard, move-children-together, decimals, mode and per-child position. | `HUD element in the HUD registry` | HUD DRAW (coordinates #4); registry implemented (coordinates) | HUD-only | M |
| `COORDINATES` | Coordinates | yes | 11 | Same coordinates HUD family as Coordinates (duplicate deobf class in the reference tree), rendering on EventRenderHudBase with the same child rows and options. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD DRAW (coordinates #4); registry implemented (coordinates) | HUD-only | M |
| `COORDINATESHUDENTRY` | CoordinatesHudEntry | ? | 2 | Generic coordinate child row: label + value supplier + label colour, background configuration and click predicate, used to build the X/Y/Z/Biome/Direction entries (COORDINATES_*_CHILD ids). | `EventRenderHudBase`, `HUD element in the HUD registry` | missing | HUD-only | S |
| `CPS` | CPS | no | 5 | HUD line with left/right CPS from CpsListener; options rightClick, showCPSText, reverseText, ignoreCancelledClicks and line colour, plus a separator decoration drawn beside the text. | `HUD element in the HUD registry` | HUD DRAW (cps #2); registry implemented (cps) | HUD-only | S |
| `DAY_COUNTER` | Day Counter | no | 1 | HUD line with the in-game day number from WorldInfo game time (or day time when useWorldType), singular/plural 'day'/'days'. | `HUD element in the HUD registry` | HUD DRAW (day-counter #12); registry implemented (day-counter) | HUD-only | S |
| `DIRECTION_HUD` | Direction HUD | yes | 20 | Compass-strip HUD: 280x23 strip scrolled by yaw with a marker and optional marker value, NORMAL/LEGACY/SIMPLE/COMPASS styles, width, bold directions, teammate/waypoint/external markers, show with tab. | `HUD element in the HUD registry` | HUD DRAW (direction #5); registry row-only (directionhud) | HUD-only | M |
| `F3DISPLAYMODULE` | F3DisplayModule | ? | 22 | One modular F3 debug element inside the F3 editor: collects lines from game/player/world info, block/fluid properties and tags, simulation distance, mood and allocation rate; per-element display options and anchor/reset. | `HUD element in the HUD registry` | missing | HUD-only | L |
| `F3_DISPLAY` | F3 Display | ? | 10 | F3 screen manager: creates the default module set (game_info, player_info, world_info, ...), registers extension modules, toggles pie/ping/ram/fps/gpu/bandwidth charts, enter/exit animations, only-movers filter, global display options; renders on EventRenderHudLegacy and persists modules. | `EventRenderHudLegacy` | registry row-only (f3display) | HUD-only | L |
| `FPS` | FPS | no | 1 | HUD line with Minecraft's debug FPS, reverse-order option. | `HUD element in the HUD registry` | HUD DRAW (fps #6); registry implemented (fps) | HUD-only | S |
| `HORSE_STATS` | Horse Stats | ? | 4 | Renders horse health/jump-height/speed values and bars inside the inventory container slot, with per-stat colours and the Lunar horse-stat icons; hooks container slot render pre/post. | `EventRenderContainerSlot`, `EventRenderContainerSlotPost` | registry row-only (horsestats) | HUD-only | S |
| `INVENTORY_HUD` | Inventory Hud | no | 7 | HUD panel that draws the player inventory grid (vanilla inventory.png background or custom), main-inventory items, show-empty, grid and item colours; updates on EventTick, renders on EventRenderHudBase. | `EventRenderHudBase`, `EventTick`, `HUD element in the HUD registry` | HUD DRAW (inventory-hud #61); registry none | HUD-only | M |
| `ITEMCOUNTERELEMENT` | ItemCounterElement | ? | 7 | One counted-item row of the item counter: item icon + count, text side, background/border and colours, scaled; renders on EventRenderHudBase. | `EventRenderHudBase`, `HUD element in the HUD registry` | missing | HUD-only | S |
| `ITEM_COUNTER` | Item Counter | no | 8 | HUD group that tracks configured items across inventory/offhand/armour and lays out one element per item, with grouped option, child scale, layout/position; refreshes on inventory/tick events. | `EventInventoryUpdate`, `EventRenderHudBase`, `EventTick`, `HUD element in the HUD registry` | HUD PARTIAL (item_counter #20); registry implemented (item_counter) | HUD-only | M |
| `KEYSTROKES` | Key Strokes | no | 32 | WASD/space/LMB/RMB key boxes with pressed fill, fade animation and CPS text; arrows mode, per-key colours, border/inner border, box size, border thickness, key fade delay, per-key child options. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD PARTIAL (keystrokes #3); registry implemented (keystrokes) | HUD-only | M |
| `MEMORY` | Memory Usage | no | 5 | HUD line with JVM memory usage in percentage, megabytes or gigabytes, colouring by low/medium/high thresholds and an optional colour-by-usage mode. | `HUD element in the HUD registry` | HUD DRAW (memory #14); registry implemented (memory) | HUD-only | S |
| `PACK_DISPLAY` | Pack Display | no | 14 | HUD list of the selected resource packs: icons, names, descriptions, title/description replacement strings and colours, order, bold/italic/underline handling; refreshes on EventResourcePackUpdate and renders on EventRenderHudBase. | `EventRenderHudBase`, `EventResourcePackUpdate`, `HUD element in the HUD registry` | registry row-only (packdisplay) | HUD-only | M |
| `PING` | Ping | yes | 18 | Ping tracker, no HUD of its own: samples server ping on a dedicated thread each second, keeps a rolling average, detects medium/large spikes, computes dynamic ping colour and prefix, clears on disconnect; the Ping HUD reads it. | `EventDisconnect`, `EventSecond`, `EventTick` | HUD DRAW (ping #7); registry implemented (ping) | event hook | M |
| `PING_HUD` | Ping Hud | ? | 16 | HUD element that draws the ping number/bars: icon mode and colours, brackets, prefix, text colour override, background, border and shadow; hooks EventRenderHudBase. | `EventRenderHudBase`, `HUD element in the HUD registry` | missing | HUD-only | S |
| `PING_NAMETAG` | Ping Nametag | ? | 1 | Draws each player's latency above their nametag (pingAbove, optional self); hooks EventRenderNameTag. | `EventRenderNameTag` | missing | event hook | S |
| `PLAYTIME` | Playtime | no | 1 | HUD line with session playtime, formatted per the display option (HH:mm:ss). | `HUD element in the HUD registry` | HUD DRAW (playtime #15); registry implemented (playtime) | HUD-only | S |
| `SCOREBOARD` | Scoreboard | yes | 10 | HUD element that renders the sidebar scoreboard: objective name, sorted scores, formatting, header colour, background and border, hide toggle + keybind and toggle message. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD PARTIAL (scoreboard #18); HUD alias scoreboard-compact #65; registry implemented (scoreboard) | HUD-only | M |
| `SERVER_ADDRESS` | Server Address | no | 1 | HUD line with the current server IP (or na.lunar.gg) and the server icon as a dynamic texture; refreshes on join/disconnect/tick and deletes the texture on leave. | `EventDisconnect`, `EventRenderHudBase`, `EventServerJoin`, `EventTick`, `HUD element in the HUD registry` | HUD DRAW (server-address #13); registry implemented (server-address) | HUD-only | S |
| `SHADER_PACK_DISPLAY` | Shader Pack Display | no | 2 | HUD line with the active shader pack name (or 'No shaders'), a display prefix, '.zip' trimming and '(off)' when disabled. | `EventRenderHudBase`, `HUD element in the HUD registry` | registry row-only (shaderpackdisplay) | HUD-only | S |
| `STOPWATCH` | Stopwatch | ? | 2 | Manages the stopwatch/timer list: add/remove, start/pause/reset, keybinds, pending titles and HUD rendering of every timer; state persists. | `EventRenderHud`, `EventTick` | HUD DRAW (stopwatch #48); registry row-only (stopwatch) | event hook | M |
| `STOPWATCHCOUNTER` | StopwatchCounter | ? | 7 | One stopwatch HUD entry: counts up from its start time with display option or custom format, keybind, reset-every-start and hide-when-stopped; applies remote settings. | `HUD element in the HUD registry` | missing | HUD-only | S |
| `STOPWATCHTIMER` | StopwatchTimer | ? | 17 | One countdown timer: hours/minutes/seconds, loop-on-end, custom format, title/notification/sound on completion, start/pause/resume keybinds and a user-created flag. | `HUD element in the HUD registry` | missing | HUD-only | M |
| `TAB` | Tab Editor | ? | 26 | Customises the player-list overlay: header/footer colours and disabling, rows colour, own-name highlight, name colour/shadow, ping number/colour/threshold, NPC hiding, Lunar icon side, badges and icons. | - | HUD PARTIAL (tab #44); registry row-only (tab) | event hook | M |
| `WAILA` | WAILA | no | 22 | Block/entity overlay data source: ray-traces the object mouse over, exposes display name, block coords, correct tool, break time, light level and entity hover state with decay; consumed by the WAILA HUD. | `EventClientTick`, `EventTickEnd`, `HUD element in the HUD registry` | HUD PARTIAL (waila #52); registry row-only (waila) | event hook | M |
| `WAILA` | WAILA | no | 22 | WAILA renderer: builds a layout of lines for the targeted block/entity (name, coords, tool, break time, light, cosmetics/sprays/companions), renders background/border/text on EventRenderHudBase and ticks on events. | `EventRenderHudBase`, `EventRewindTick`, `EventTick`, `HUD element in the HUD registry` | HUD PARTIAL (waila #52); registry row-only (waila) | HUD-only | M |

## 2.3 Misc (57)

`on` = enabled default from `lunar-hud-defaults.json` (`-` unknown). `opts` = option count in the catalog.

| id | name | on | opts | behaviour | hooks | our status | impl | effort |
|---|---|---:|---:|---|---|---|---|---|
| `APOLLO_DEBUG_MOD` | ApolloDebugMod | ? | 18 | Debug HUD/log of Apollo traffic: payload registers, received/sent packets with filters and JSON-in-chat, transfer ping, feature tracking, tab UUIDs and Apollo modules shown in HUD; refreshes on EventSecond. | `EventSecond` | missing | pure utility | S |
| `AUTO_TEXT_ACTIONS` | Auto Text Actions | ? | 3 | Trigger->action automation for incoming chat: each action has triggers and an action (command/chat/notification/title/alert), fires on EventChatMessage, renders alerts on the HUD, and persists its action list. | `EventChatMessage`, `EventRenderHudBase`, `EventTick` | registry row-only (autotextactions) | event hook | M |
| `AUTO_TEXT_HOTKEY` | Auto Text Hot Key | ? | 2 | Sends configured chat/command text on a hotkey; suppressed while a screen is open, an item is in use or blocking, with an optional blocked-input notification; hotkey list persisted. | `EventTick` | registry row-only (autotexthotkey) | event hook | S |
| `BASIC_DEBUG_MOD` | BasicDebugMod | ? | 4 | Test command exercising the argument parsers (word, greedy string, username, int, double, time) and printing the parsed values. | - | missing | pure utility | S |
| `CHAT` | Chat | ? | 54 | Full chat overhaul: unlimited/stacked messages (optionally time based), chat height, background opacity, shadow, disable chat, keep-open, name colour/bold, join/leave filters, sounds; hooks chat send, receive and component events. 54 options. | `EventChatMessageLegacy`, `EventChatSendLegacy`, `EventComponentMessageLegacy` | HUD PARTIAL (chat #64); registry row-only (chat) | event hook | L |
| `CHAT_COMMAND_ALIASES_CHILD` | Command Aliases | ? | 6 | User-defined command aliases: intercepts outgoing chat (EventChatSend) and rewrites an alias to its command when active and case matches; editable add/remove list. | `EventChatSend` | missing | event hook | S |
| `COMPANION_DEBUG` | Companion Debug Mod | no | 9 | HUD debug for the companion entity: path, collision boxes/collisions, state, target position, velocity, on-ground and position; can teleport you to it. | `HUD element in the HUD registry` | missing | HUD-only | S |
| `COSMETIC_DEBUG_MOD` | CosmeticDebugMod | no | 2 | HUD readout of the equipped cosmetics with enabled/disabled colours plus server and dimension context. | `HUD element in the HUD registry` | missing | HUD-only | S |
| `DYNAMICLISTENER_DEBUG_MOD` | DynamiclistenerDebugMod | ? | 2 | HUD list of dynamic listeners (DynamicListener<...>, Live, Unknown) with enabled/disabled colours; refreshes on EventSecond. | `EventSecond` | missing | pure utility | S |
| `EVENT_DEBUG_MOD` | EventDebugMod | ? | 0 | Logs event-bus activity (event name + integer value) to the HUD on EventSecond; has a mustUseDebuggingBus switch. | `EventDebugMod`, `EventSecond` | missing | pure utility | S |
| `FEATURE_FLAG_DEBUG` | FeatureFlagDebug | ? | 0 | Debug entry for feature flags (a toggle surface, no options of its own). | - | missing | pure utility | S |
| `FPS_DEBUG_MOD` | Fps Debug Mod | ? | 0 | FPS profiling command: samples frames for ~20 seconds into a zip (fps-dump-<date>.zip) under the Minecraft dir, reports progress and errors in chat; command 'lcfpsdata'. | `EventBusDebugTask` | missing | pure utility | S |
| `GECKOLIB_DEBUG_MOD` | Geckolib Debug Mod | no | 28 | GeckoLib model debugger: renders model/bone info, bounding boxes, molang colours, transform sliders, hot-reload cosmetics, hide player model and short-query mode. | `EventRenderEntityModel`, `EventTick`, `HUD element in the HUD registry` | missing | event hook | L |
| `GRAPH_DEBUG_MOD` | GraphDebugMod | ? | 1 | Debug graph of child mod names (showChildModNames). | - | missing | pure utility | S |
| `GUI_SCALE` | GUI Scale | ? | 2 | Per-screen GUI scale overrides (hotbar scale, inventory scale) applied when the render scale and screen change. | `EventRenderScale`, `EventScreenChange` | registry row-only (guiscale) | event hook | S |
| `HUD_DEBUG` | HudDebug | no | 0 | HUD element that prints its own absolute and relative position, scale and Minecraft scale. | `HUD element in the HUD registry` | missing | HUD-only | S |
| `HYPIXEL_BEDWARS` | Hypixel Bedwars | yes | 11 | Bed Wars helper family: coloured beds, practice-bed colour, hardcore hearts, hide food/armour bars, custom trap alert and mute, bed locations loaded from hypixel/bedwars.json; parents the resource counter, timers, stats, team display and upgrade HUD children. | `EventLocationChange`, `EventPlaySound`, `EventRenderArmor`, `EventRenderHud`, `EventRenderVanillaHud`, `EventServerBrand`, `EventTick` | HUD PARTIAL (hypixel-bedwars #56); registry row-only (hypixelbedwars) | event hook | L |
| `HYPIXEL_BEDWARS_RESOURCE_COUNTER_CHILD` | Resource Counter | ? | 19 | HUD resource counter for Bed Wars: counts iron/gold/diamond/emerald in the inventory (and ender chest when enabled), icons or text, title, colours and alignment; async executor scans on screen change and renders on its element. | `EventScreenChange` | HUD PARTIAL (hypixel-bedwars #56); registry none | HUD-only | M |
| `HYPIXEL_BEDWARS_STATS_CHILD` | Stats | ? | 28 | Bed Wars session stats HUD: games, winstreak, finals, beds, kills and ratios, session/game time and averages, parsed from chat, scoreboard, entity spawn and server join events. | `EventChatMessage`, `EventEntitySpawn`, `EventSecond`, `EventServerJoin` | HUD PARTIAL (hypixel-bedwars #56); registry none | HUD-only | L |
| `HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD` | Team Display | ? | 19 | Team display HUD: per-team players with head skin, health/hearts, dynamic health colour, minimal mode, flip, castles-mode ignore; reads the scoreboard teams and player info, renders on EventRenderHudBase. | `EventEntityJoinWorld`, `EventRenderHudBase`, `EventTick`, `HUD element in the HUD registry` | HUD PARTIAL (hypixel-bedwars #56); registry none | HUD-only | L |
| `HYPIXEL_BEDWARS_TIMERS_CHILD_HUD` | Timers | ? | 14 | Bed Wars event-timer HUD fed by plugin messages (BLC/T, badlion:timers): timer names, icons, durations, ordering, title colours, per-world cache and sync pending state; renders on EventRenderHudBase. | `EventDisconnect`, `EventEntityJoinWorld`, `EventPluginMessage`, `EventRenderHudBase`, `EventTick`, `HUD element in the HUD registry` | HUD PARTIAL (hypixel-bedwars #56); registry none | HUD-only | M |
| `HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD` | Upgrade Display | ? | 18 | Bed Wars upgrade/trap HUD: parses chat for team upgrades, traps set/removed/triggered and team elimination, shows active upgrades with costs and roman numerals; hides when empty. | `EventChatMessage`, `EventRenderHudBase`, `EventTick`, `HUD element in the HUD registry` | HUD PARTIAL (hypixel-bedwars #56); registry none | HUD-only | L |
| `HYPIXEL_MOD` | Hypixel Mods | ? | 27 | Hypixel quality-of-life bundle: chat filters, tab completion, /achat, party/game stat parsing (winners, seekers, kills), lobby detection; hooks chat, location, nametag and second events. | `EventChatMessage`, `EventDisconnect`, `EventLocationChange`, `EventRenderNameTag`, `EventSecond`, `EventTabComplete` | registry row-only (hypixelmod) | event hook | L |
| `HYPIXEL_TPS` | TPS Hud | no | 1 | TPS HUD for Hypixel: derives server TPS from tick timing with a rolling-average window and renders 'TPS: 20.0'; only shown where the location listener says Hypixel. | `EventSecond`, `HUD element in the HUD registry` | registry row-only (hypixeltps) | HUD-only | S |
| `ITEM_TRACKER` | Item Tracker | no | 4 | HUD popups for item gains/losses: diffs inventory, armour and offhand each client tick, prints '+N Item' / '-N Item' rows for a duration; skyblock-only, blacklist and ignored slots. | `EventClientTick`, `EventWorldChanged`, `EventWorldLifecycle`, `HUD element in the HUD registry` | registry row-only (itemtracker) | HUD-only | M |
| `MC_DEBUG_RENDERER` | McDebugRenderer | ? | 16 | Toggles for the vanilla debug renderers: pathfinding, water, height map, collision box, neighbour updates, structure, light, worldgen, solid face, chunk, brain, village sections, bee, raid, goal and game event. | - | missing | event hook | M |
| `MODS_ENABLED_DEBUG_MOD` | Mods Enabled Debug | ? | 1 | HUD list of enabled mods, optionally only those without a dynamic feature; refreshes on EventSecond. | `EventSecond` | missing | pure utility | S |
| `OPTIMIZATION_DEBUG_MOD` | Optimization debug mod | ? | 5 | Optimisation test harness: disable/force-enable lists, HUD of running optimisations and resource load time, timed fps tests per optimisation with chat results. | `EventRewindUpdate`, `EventSecond` | missing | pure utility | M |
| `OPTION_DUMP_MOD` | OptionDumpMod | ? | 2 | Dumps the whole option-manager and feature structure to ./optionManagerStructure_dump.txt and ./featureStructure_dump.txt (categories, options, sliders, colours, children). | - | missing | pure utility | S |
| `PACK_ORGANIZER` | Pack Organizer | ? | 1 | Resource-pack list tweak that also shows incompatible packs. | - | registry row-only (packorganizer) | pure utility | S |
| `PANORAMA_MAKER` | PanoramaMaker | ? | 2 | Captures a main-menu panorama: takes the panorama screenshot, saves it under screenshots/panoramas with a timestamp and reports when not in game. | `EventTick` | missing | event hook | S |
| `PATHFINDING_DEBUG` | PathfindingDebug | ? | 6 | Renders pathfinding nodes for the followed entity: open/closed sets, target, node map and node info, follow range; hooks disconnect to reset. | `EventDisconnect` | missing | event hook | M |
| `PROFILER_DEBUG_MOD` | Profiler | ? | 1 | Sampling profiler: samples stacks every tick into .lcprofile files (data-*.lcprofile, profile.lcprofile, pauses.txt) in the Minecraft dir on a scheduled executor. | `EventRewindUpdate`, `EventSecond` | missing | pure utility | M |
| `QUICKPLAY` | Hypixel Quickplay | ? | 1 | Hypixel quick-play GUI: game list from hypixel/quickplay.json, favourites and per-entry keybinds, opens the screen and sends the command. | - | registry row-only (quickplay) | event hook | M |
| `RADIO` | Radio | yes | 17 | Lunar radio HUD: station list, play/pause, skip, mute, volume, cover art, progress bar and keybinds; textures from lunar/icons, websocket-ready and marker-input events. 28 options. | `EventMarkerInput`, `EventRenderHudBase`, `EventTick`, `EventWebSocketReady`, `HUD element in the HUD registry` | registry row-only (radio) | HUD-only | L |
| `RAYCAST_DEBUG` | RaycastDebug | ? | 12 | Raycast visualiser: casts the view ray each tick in block/entity/all modes, draws the ray, hit box and text, with hit-yourself, accurate mode, entity-without-bbox and always-show options. | - | missing | event hook | L |
| `REPLAYMOD` | ReplayMod | yes | 25 | ReplayMod integration: Lunar UI skin, start/stop and pause keybinds, post-processing, server IP display, camera settings and auto-sync. | - | registry row-only (replaymod) | event hook | M |
| `REPLAYMOD_RECORDING_INDICATOR_CHILD` | Recording Indicator | ? | 1 | HUD indicator for the ReplayMod recording/paused state using replaymod lang keys, text shadow; renders on EventRenderHudBase. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD PARTIAL (replay-indicator #69); registry none | HUD-only | S |
| `REWIND` | Rewind | ? | 13 | Lunar Rewind recording: record/pause/marker keybinds, auto-record on connect, cross-server recording, backup, shadow rewind, mic and system-audio options, HUD popups and marker titles. | `EventClientTick`, `EventEverySecond`, `EventRenderHudLegacy`, `EventRunDirectory` | registry row-only (rewind) | event hook | L |
| `REWIND` | Rewind | ? | 13 | Same Rewind recording feature (duplicate deobf class): record/pause/marker keybinds, auto-record, cross-server, backup, shadow, mic/system audio, popups. | `EventClientShutdown`, `EventDisconnect`, `EventGameDirectory`, `EventRenderBossBar`, `EventRenderContainerSlot`, `EventRenderContainerSlotPost`, `EventRenderHud`, `EventSecond`, `EventServerPing`, `EventTick` | registry row-only (rewind) | event hook | L |
| `REWIND_HANDLERS` | RewindAudioManager | ? | 0 | Rewind audio handler: reloads and cleans up the audio capture used by Rewind recordings. | - | missing | pure utility | S |
| `REWIND_HANDLERS` | RewindHandlers | ? | 0 | Rewind playback handler: drives the rewind frame/tick/update loop, render tick, providers for packets, chunks, chat and player input; connects to the local rewind server. | `EventRenderTick`, `EventRenderTickEnd`, `EventRenderTickStart`, `EventRewindFrame`, `EventRewindTick`, `EventRewindUpdate`, `EventTick` | missing | event hook | L |
| `REWIND_HANDLERS` | RewindHandlers2 | ? | 0 | Rewind handler registration stub (reload/cleanup of the Rewind handler set). | - | missing | pure utility | S |
| `REWIND_HANDLERS` | RewindHandlers4 | ? | 0 | Rewind render/export queue: renders frames from render_queue.json, writes .pcm audio and runs FFmpeg to encode the video, then opens the result in the file explorer. | - | missing | event hook | L |
| `REWIND_HANDLERS` | RewindHandlers5 | ? | 0 | Rewind recorder variant: captures block break/pick, cursor, mouse wheel, use-item/block and world-effect events per tick; saves and resumes recordings, shadow rewind. | `EventBlockBreakingProgress`, `EventBlockPick`, `EventClientTick`, `EventCursorPosition`, `EventMouseWheelLegacy`, `EventUseItemLegacy`, `EventUseItemOnBlockLegacy`, `EventWorldEffectRecord` | missing | event hook | L |
| `REWIND_HANDLERS` | RewindRecorder | ? | 0 | Rewind recorder: records packets and input (block break, drop, key, mouse position/wheel, packet, teleport, container slot, resource pack, screen open, use item) into the rewind format; saves the last N seconds. | `EventBlockBreakProgress`, `EventDisconnect`, `EventDropItem`, `EventKeyInput`, `EventMarkerInput`, `EventMousePosition`, `EventMouseWheel`, `EventPacket`, `EventPickBlock`, `EventPreAttackEntity`, `EventRenderContainerSlot`, `EventRenderContainerSlotPre`, `EventResourcePackUpdate`, `EventScreenChange`, `EventScreenOpen`, `EventServerResourcePackRemove`, `EventServerResourcePackUpdate`, `EventTeleportBase`, `EventTeleportPost`, `EventTick`, `EventUseItem`, `EventUseItemOnBlock`, `EventWorldEffect` | missing | event hook | L |
| `REWIND_HANDLERS` | RewindRenderQueue | ? | 0 | Rewind render queue (same body as RewindHandlers4): frame rendering from the queue JSON, .pcm audio, FFmpeg encode and open. | - | missing | event hook | L |
| `REWIND_RECORDING_INDICATOR_CHILD` | Recording HUD | ? | 2 | Rewind HUD: record/pause/marker/play/stop/shadow icons, interaction on the pause screen, show-shadow-recording; marker input and HUD render events. | `EventMarkerInput`, `EventRenderHudBase`, `HUD element in the HUD registry` | missing | HUD-only | M |
| `SCREENSHOT` | Screenshot Uploader | ? | 7 | Screenshot uploader: keybind, mouse or /lc_upload_screenshot triggers, upload/copy/tweet/delete options, privacy and world-details settings, sends the matching command per choice. | `EventCommand`, `EventKeybind`, `EventMouseButton` | registry row-only (screenshot) | event hook | M |
| `SERVER_COMMAND_CONFIG` | Server Command Config | ? | 0 | Server-side command configuration stub; no options, no events, no render. | - | registry row-only (servercommandconfig) | pure utility | S |
| `SETTINGS_OVERRIDE_DEBUG` | SettingsOverrideDebug | ? | 2 | Debug overrides for mod and option values applied on options reload and server change. | `EventOptionsReload`, `EventOptionsReloadBase`, `EventServerChange` | missing | pure utility | M |
| `SHADER_DEBUG_MOD` | Shader Debug Mod | ? | 3 | Shader debugging: reload the worn shader cloak, open the shader-cloak editor, screenshot the texture, load dev shaders/cloaks with chat feedback. | `EventRenderTick`, `EventRenderTickStart`, `EventTick` | missing | event hook | M |
| `SOUND_CHANGER` | Better Sounds | ? | 1 | Custom sound replacement: maps registered sounds to user files from sound_settings.txt and reloads on options reload. | `EventOptionsReload`, `EventOptionsReloadBase` | registry row-only (soundchanger) | event hook | M |
| `TICK_DEBUG` | Tick Debug | no | 0 | HUD line with the tick counter. | `EventTick`, `HUD element in the HUD registry` | missing | HUD-only | S |
| `TRANSFORMATION_DEBUG` | TransformationDebug | ? | 9 | Debug sliders for x/y/z rotation and translation with reset rotate/translate/all actions. | - | missing | pure utility | S |
| `TURBO_GROUP_REBUILDS_CHILD_HUD_MOD` | TurboGroupRebuilds | no | 3 | HUD line with group rebuilds per frame, average seconds and sample count; refreshes on tick/second. | `EventSecond`, `EventTick`, `HUD element in the HUD registry` | missing | HUD-only | S |
| `TURBO_RENDERING_DEBUG_MOD` | TurboRenderingDebugMod | no | 4 | Turbo-rendering debug: entity and block-entity toggles, entity dump (all/closest), and per-child HUD toggles generated from MOD_ID prefixes. | `HUD element in the HUD registry` | missing | pure utility | S |

## 2.4 Movement (6)

`on` = enabled default from `lunar-hud-defaults.json` (`-` unknown). `opts` = option count in the catalog.

| id | name | on | opts | behaviour | hooks | our status | impl | effort |
|---|---|---:|---:|---|---|---|---|---|
| `FREELOOK` | Freelook | ? | 6 | Free camera look: while held or toggled, mouse movement rotates a free yaw/pitch camera without moving the player, switches to third person with optional smooth camera, invert yaw/pitch; restores perspective on release. Hooks mouse-move, perspective, screen-init and overlay render. | `EventMouseMove`, `EventPerspectiveChange`, `EventRenderScreenOverlay`, `EventScreenInitPost` | registry row-only (freelook) | event hook | M |
| `MOMENTUM` | Momentum | no | 4 | HUD line with player speed in m/s from position deltas (or ground speed), rounding and averaging-window options. | `HUD element in the HUD registry` | HUD DRAW (velocity #16); registry row-only (momentum) | HUD-only | S |
| `SNAPLOOK` | Snaplook | ? | 4 | Snaps to third person while a key is held (or toggled): third-person and forward-person keys, optional smooth camera, restores the previous perspective. No HUD element. | - | registry row-only (snaplook) | event hook | S |
| `TOGGLE_SNEAK` | Toggle Sneak/Sprint | yes | 10 | Toggle sprint/sneak: turns held keys into toggles, keybind overrides, double-tap, fly boost amount; writes the pressed state of the vanilla key bindings. Hooks keybind, mouse, living update, screen update and tick. | `EventKeybind`, `EventMouseButton`, `EventPlayerLivingUpdate`, `EventScreenUpdate`, `EventTick` | registry row-only (togglesneak) | event hook | M |
| `TOGGLE_SNEAK_HUD_CHILD` | Toggle Sneak/Sprint HUD | ? | 6 | HUD text/icon for sprint, sneak, fly, riding and descending state with a speed format; icon mode and custom strings. | `HUD element in the HUD registry` | missing | HUD-only | S |
| `ZOOM` | Zoom | ? | 8 | OptiFine-style zoom: hold or toggle a key to divide FOV, smooth zoom and variable zoom by scroll wheel, camera sensitivity, smooth camera; hooks FOV modifier pre/post, mouse wheel, screen init/open and tick. | `EventFovModifier`, `EventFovModifierPost`, `EventMouseWheel`, `EventRenderScreenOverlay`, `EventScreenInitPost`, `EventScreenOpen`, `EventTick` | registry row-only (zoom) | event hook | M |

## 2.5 Player (6)

`on` = enabled default from `lunar-hud-defaults.json` (`-` unknown). `opts` = option count in the catalog.

| id | name | on | opts | behaviour | hooks | our status | impl | effort |
|---|---|---:|---:|---|---|---|---|---|
| `HOTBAR_KEY_OVERLAY` | Hotbar Key Overlay | ? | 11 | Draws each hotbar slot's keybind name over the hotbar and in the inventory screen; position, colour, small/lowercase, shadow, padding, hide when selected/empty, fade options. Hooks hotbar post-render, inventory render and tick. | `EventRenderHotbarPost`, `EventRenderInventoryScreen`, `EventTick` | registry row-only (hotbarkeyoverlay) | event hook | S |
| `INVENTORY_MOD` | Inventory | ? | 3 | Inventory tweaks: keep the cursor item, reset it only on chest screens, reset-cursor timeout; parents the inventory search child. | - | HUD PARTIAL (inventory-mod #43); registry row-only (inventorymod) | event hook | S |
| `INVENTORY_SEARCH` | Inventory Search | ? | 10 | Search box for inventories: filters and highlights slots by name/lore, theme and position options, open keybind, reset on close, storage overlay scale; hooks key input and hologram render. | `EventKeyInput`, `EventRenderHologram`, `EventRenderHologramItem` | registry row-only (inventorysearch) | event hook | M |
| `ITEM_DROP_PROTECTION` | Item Drop Protection | ? | 4 | Prevents dropping protected items and draws a protection icon/highlight in slots, hotbar and inventory; non-inventory and creative-inventory options; hooks item drop and render events. | `EventItemDrop`, `EventRenderHologram`, `EventRenderHologramText`, `EventRenderHotbarPost`, `EventRenderInventoryScreen`, `EventRenderSlot` | registry row-only (itemdropprotection) | event hook | S |
| `SLOT_BINDING` | Slot Binding | ? | 5 | Binds an item to a slot: press the bind key over a slot to link, renders a link icon on the slot; skyblock-only and lock-bound options, bindings persisted. | `EventKeybind`, `EventRenderContainerSlot`, `EventRenderContainerSlotAfterItems`, `EventRenderSlot` | registry row-only (slotbinding) | event hook | M |
| `SLOT_LOCKING` | Slot Locking | ? | 3 | Locks slots so items cannot be moved or dropped: renders a padlock on locked slots and filters drop events; skyblock-only, colour option, persisted locked-slot set. | `EventItemDrop`, `EventKeybind`, `EventRenderContainerSlot`, `EventRenderContainerSlotAfterItems`, `EventRenderHotbarPost`, `EventRenderInventoryScreen`, `EventRenderSlot` | registry row-only (slotlocking) | event hook | M |

## 2.6 Render (55)

`on` = enabled default from `lunar-hud-defaults.json` (`-` unknown). `opts` = option count in the catalog.

| id | name | on | opts | behaviour | hooks | our status | impl | effort |
|---|---|---:|---:|---|---|---|---|---|
| `2D_ITEMS` | 2D Items | ? | 1 | Renders dropped items as flat 2D sprites (or with sprites) on EventRenderEntityItem; rendering-options child set. | `EventRenderEntityItem` | registry row-only (2ditems) | mixin patch | S |
| `3D_SKINS` | 3D Skins | ? | 15 | Voxel 3D skin layers on the biped model: hat, jacket, sleeves, pants toggles, voxel sizes, render-distance LOD, skulls/skull-items options, show-others; hooks biped/model render events and player join/remove. | `EventPlayerRemove`, `EventRenderBipedModel`, `EventRenderModel`, `EventServerJoin` | registry row-only (3dskins) | mixin patch | L |
| `ARMORSTATUS` | Armor Status | no | 33 | Armour HUD data: item name, count, durability, damage overlay, list mode, damage display, background/border and colours; reads armour item damage/max damage each tick and feeds the armour status element. | `EventTick` | HUD PARTIAL (armor-status #8); registry implemented (armor-status) | HUD-only | M |
| `ARMORSTATUS_BARS_CHILD` | Armor Bars | ? | 4 | Armour bars child: coloured bars per armour piece with smart colours, glint, low-durability indicator and threshold; reads armour material/value each client tick. | `EventClientTick` | missing | HUD-only | S |
| `ARMORSTATUS_PROTECTION_CHILD` | Protection | ? | 1 | Protection HUD child: total armour value/toughness and protection percentage from enchantments, rendered as a percentage; updates on inventory change. | `EventInventoryUpdate`, `HUD element in the HUD registry` | missing | HUD-only | S |
| `BLOCK_OUTLINE` | Block Outline | ? | 21 | Custom block outline and overlay: width, mode, colour + gradient end, alpha interpolation, accurate shape, traversal speed, side hit; overlay mode/colour for the block face. Hooks outline render (modern/legacy) and tick. | `EventRenderBlockOutline`, `EventRenderBlockOutlineLegacy`, `EventRenderBlockOutlineModern`, `EventTick` | registry row-only (blockoutline) | mixin patch | M |
| `CHUNK_BORDERS` | Chunk Borders | ? | 11 | Chunk-border grid overlay: toggles vanilla chunk borders and draws a grid with size, line thickness, colour, inner/outer corner lines and colours; keybind toggles it. Reads chunk coords and render position. | `EventKeybind` | registry row-only (chunkborders) | event hook | S |
| `COLOR_SATURATION` | Color Saturation | ? | 5 | Post-process colour grading shader: saturation, hue, contrast, brightness and grayscale, applied by setting shader uniforms on EventPostProcess. | `EventPostProcess` | registry row-only (colorsaturation) | mixin patch | M |
| `CROSSHAIR` | Crosshair | ? | 1 | Custom crosshair replacement: picks the crosshair style/preset, shows in F5, hides for invisible or hostile pointed entities; renders on the crosshair event. Ships with the CrosshairStyle engine. | `EventRenderCrosshair`, `EventRenderHudBase` | HUD PARTIAL (crosshair #37); registry row-only (crosshair) | mixin patch | M |
| `CROSSHAIRSTYLE` | CrosshairStyle | ? | 24 | Crosshair style engine: mode, colour, outline and thickness, vanilla blending colour, scale, health colour shift, dynamic bow/attack scale, spectator visibility, grid size; loads presets and the banned list. | - | missing | mixin patch | L |
| `CUSTOM_DROPPED_ITEMS` | Dropped Item Size | ? | 2 | Per-item dropped-item scale and rotation: applies configured scale to selected items on ground-item transform/render rotation events. | `EventGroundItemTransform`, `EventRenderItemRotation` | registry row-only (customdroppeditems) | mixin patch | S |
| `CUSTOM_HELD_ITEMS` | First Person Items | ? | 2 | Per-item first-person held-item transforms: global and individual configs, empty arms/hands, selected items; reads the held item each render. | - | registry row-only (customhelditems) | mixin patch | M |
| `FOG` | Fog Customizer | ? | 10 | Fog customiser: densities for water, render distance, atmospheric and dimension fog; colour toggles and values per kind. Hooks fog, fog colour and fog range events. | `EventFog`, `EventFogColor`, `EventFogRange` | registry row-only (fog) | event hook | M |
| `FOV` | FOV Changer | ? | 24 | FOV changer: static FOV or dynamic modifiers for flying, potion effects, movement speed and sprinting, smooth FOV, min/max clamps and item use. Hooks FOV modifier and FOV render events. | `EventFovModifier`, `EventFovRender` | HUD DRAW (fov #42); registry row-only (fov) | event hook | M |
| `GLINT_COLORIZER` | Glint Colorizer | ? | 9 | Recolours the enchantment glint: item and armour glint colours, Lunar equation vs vanilla, custom glint texture loading with alpha. Hooks EventRenderItemGlint and texture/resource events. | `EventAlertUpdate`, `EventRenderItemGlint` | registry row-only (glintcolorizer) | mixin patch | M |
| `HEIGHTLIMITPROFILE` | HeightLimitProfile | ? | 13 | One height-limit profile: overlay mode and colours, gradient height, top-face-only, HUD style/title, map name and limit, current height and distance to limit. | - | missing | pure utility | S |
| `HEIGHT_LIMIT` | Height Limit | ? | 17 | Height-limit overlay and HUD: draws a coloured barrier plane at the build limit, tracks chunk/block changes, auto colour by distance, alignment and title; 28 options. | `EventBlockModified`, `EventChunkLifecycle`, `EventChunkLoaded` | registry row-only (heightlimit) | event hook | L |
| `HELD_ITEM_ANIMATIONS` | Animations | ? | 7 | Held-item animation tweaks: swing scale, custom swing speed, ignore haste/mining fatigue, rotationless drink, cancel re-equip. | - | registry row-only (helditemanimations) | mixin patch | S |
| `HURT_CAM` | Hurt Cam | ? | 3 | Disables or scales the hurt-camera shake/tilt (disableHurtCam, hurtShakingIntensity). | - | HUD PARTIAL (hurt-cam #66); registry row-only (hurtcam) | mixin patch | S |
| `ITEM_CUSTOMIZER` | Item Customizer | ? | 0 | Parent for item visual children (Animations, UHC overlay, item size/resizer/scale, held item, overlay, item model, view model). | - | registry row-only (itemcustomizer) | pure utility | S |
| `ITEM_PHYSICS` | Item Physics | ? | 1 | Dropped items get physical rotation and bobbing: tracks item entities, rotation speed, ground contact, and renders them rotated by motion and grounded state. Hooks dropped-item, item-clump, rotation and tick events. | `EventRenderDroppedItem`, `EventRenderItemClump`, `EventRenderItemRotation`, `EventTick` | HUD PARTIAL (item-physics #38); registry row-only (itemphysics) | mixin patch | M |
| `LIGHTING` | Lighting | ? | 3 | Full-bright gamma override: boosts brightness, toggle keybind, confirmation/warning screens, auto-disable in world. Hooks tick and reads the game settings. | `EventTick` | registry row-only (lighting) | event hook | S |
| `LIGHT_OVERLAY` | Light Overlay | ? | 15 | Spawnable-light overlay: scans chunks around the player for blocks where monsters can spawn, draws an X with the light value, threshold/mode/culling options, async executor, refreshes on block/time changes. | `EventClientTick`, `EventWorldTimeUpdate` | registry row-only (lightoverlay) | event hook | L |
| `MARKERS` | Markers | ? | 26 | Waypoint/marker system: add and remove markers with keybinds and middle-click, chat/ding notification, team/party/friend/scoreboard marker sources, visible duration, scale, animation, owner/description/coords/distance display and per-world persistence. | `EventClientTick`, `EventMouseButtonLegacy`, `EventWorldChanged`, `EventWorldLifecycle` | HUD PARTIAL (markers #49); registry row-only (markers) | event hook | L |
| `MENU_BLUR` | Menu Blur | ? | 2 | Blurs the world behind screens (Lunar, inventory, pause) with an animated blur strength and shader uniforms; reacts to screen changes and post-process. | `EventPostProcess`, `EventScreenChange` | registry row-only (menublur) | mixin patch | M |
| `MINIMAP` | Minimap | no | 29 | Minimap HUD: renders the loaded chunks top-down with the player marker, zoom, shape, rotate-with-player, border, compass and biome colours; chunk/world events maintain the map, plus save-as-picture and an open-folder action. | `EventBlockModified`, `EventChunkLifecycle`, `EventChunkLoaded`, `EventChunkUnloaded`, `EventClientTick`, `EventRenderTickFinish`, `EventRenderTickPhase`, `EventRunDirectory`, `EventWorldChanged`, `EventWorldLifecycle`, `EventWorldLoaded`, `HUD element in the HUD registry` | HUD PARTIAL (minimap #51); registry row-only (minimap) | HUD-only | L |
| `MINIMAP` | Minimap | no | 29 | Same minimap HUD as Minimap (duplicate deobf class): chunk map, player marker, zoom/shape/rotation, border, compass, biome colours, maintained from chunk/world events. | `EventBlockChange`, `EventChunk`, `EventChunkLoad`, `EventChunkUnload`, `EventDisconnect`, `EventGameDirectory`, `EventRenderHudBase`, `EventRenderTick`, `EventRenderTickEnd`, `EventServerJoin`, `EventTick`, `EventWorld`, `EventWorldChange`, `EventWorldLoad`, `HUD element in the HUD registry` | HUD PARTIAL (minimap #51); registry row-only (minimap) | HUD-only | L |
| `MOB_SIZE` | Mob Size | ? | 4 | Per-entity-type scale for mobs and players: player/other-player size, NPC change, skyblock-only, one option per entity type; hooks entity scale and adjusts nametag height. | `EventEntityScale`, `EventLivingEntityBase`, `EventRenderNameTag` | registry row-only (mobsize) | mixin patch | M |
| `MOTION_BLUR` | Motion Blur | ? | 2 | Post-process motion blur: accumulates the previous frame into the current one with configurable amount and type via framebuffers and shader uniforms. | `EventPostProcess` | registry row-only (motionblur) | mixin patch | M |
| `NAMETAG` | Nametags | ? | 10 | Nametag customiser: background opacity, shadow, toggle keybinds for all/player nametags, hide in F1 or F5 passengers, own-name colour and replacement pattern. Hooks name tag render and label lines. | `EventDisconnect`, `EventRenderEntityLabel`, `EventRenderEntityLabelLines`, `EventRenderNameTag` | HUD PARTIAL (nametag #45); registry row-only (nametag) | mixin patch | M |
| `NICK_HIDER` | Nick Hider | ? | 11 | Hides your real name and skin (and optionally others'): nickname with custom prefix/suffix, hidden lobby id, own/other skins as Steve/Alex or real skin; hooks chat, player list, join-world and server ping. | `EventChatMessage`, `EventPlayerJoinWorld`, `EventPlayerListAdd`, `EventPlayerListEntry`, `EventServerPing` | registry row-only (nickhider) | event hook | L |
| `ONE_SEVEN_ANIMATIONS_LEGACY` | Animations | ? | 1 | 1.7 animations, legacy mode: health-bar animation, glint animation, hurt camera shake, sneak animation with eye height and speed. Hooks eye height, glint and tick. | `EventEyeHeight`, `EventRenderItemGlint`, `EventTick` | missing | mixin patch | S |
| `ONE_SEVEN_ANIMATIONS_MODERN` | Animations | ? | 1 | 1.7 animations, modern mode: health animation, glint animation, hurt camera shake, sneak animation with eye height/speed. Hooks the same events. | `EventEyeHeight`, `EventRenderItemGlint`, `EventTick` | missing | mixin patch | S |
| `ONE_SEVEN_ITEMS_LEGACY` | Items | ? | 0 | 1.7 item rendering, legacy: first/third-person item transforms, block-hit swing animation, per-item toggles (carpet, fishing rod, sword, potions, food, bow) and swing progress. Hooks client tick and the item render path. | `EventClientTick` | missing | mixin patch | L |
| `ONE_SEVEN_ITEMS_MODERN` | Items | ? | 0 | 1.7 item rendering, modern: per-item transforms, first-person item toggles, sword block-hit animation and splash-potion handling. Hooks tick end. | `EventTickEnd` | missing | mixin patch | M |
| `ONE_SEVEN_VISUALS` | 1.7 Visuals | ? | 1 | Parent of the 1.7 visuals children (items/animations legacy and modern), use-item-while-digging and always-swing toggles. | - | registry row-only (onesevenvisuals) | pure utility | S |
| `OVERLAY_MOD` | Overlay | ? | 66 | Broad render overlay tweaks: clear glass/coloured glass/outline and thickness, glint mode, foliage hiding, string colour, fire and shield heights, minimal view bobbing, ground arrows, barrier outline; refreshes the chunk cache on changes. | `EventClientTick` | registry row-only (overlaymod) | mixin patch | L |
| `PARTICLESTYLE` | ParticleStyle | ? | 6 | One particle-style child: per particle type colour/scale/multiplier/hide, overlay colour and colour mode; must be created via ParticleStyle.create(). | - | missing | pure utility | S |
| `PARTICLE_CHANGER` | Particle Changer | ? | 12 | Parent of particle-style children: always enchanted strikes, hide first-person/block-break/all particles, apply-to-all and enable/disable buttons, blood child. | - | registry row-only (particlechanger) | event hook | M |
| `POTION_EFFECTS` | Potion Effects | ? | 48 | Potion-effects HUD overhaul: minimal or vanilla mode, horizontal layout and tiles per line, spacing, names/durations/amplifiers, blinking icons, uppercase and reversed text, exclusions, show in inventory/HUD, hide modern icons. | `EventClientTick` | HUD PARTIAL (potion-effects #9); registry implemented (potion-effects) | HUD-only | M |
| `SATURATION` | Saturation | no | 6 | Saturation and food overlay: draws the saturation/food overlay with inverse-colour option, held-item hunger/saturation icons, an AppleSkin-style tooltip line and a flash animation; hooks client tick. | `EventClientTick` | HUD DRAW (saturation #10); registry implemented (saturation) | event hook | M |
| `SATURATION_HUD_CHILD` | Saturation HUD | ? | 0 | HUD line with the player's food saturation level. | `HUD element in the HUD registry` | missing | HUD-only | S |
| `SCROLLABLE_TOOLTIPS` | Scrollable Tooltips | ? | 5 | Makes item tooltips scrollable with the mouse: vertical/horizontal/scale keys, tooltip scale, start-at-top. Hooks scroll and tooltip render pre/post. | `EventMouseScroll`, `EventRenderTooltip`, `EventRenderTooltipPre` | registry row-only (scrollabletooltips) | event hook | S |
| `SERVER_BORDERS` | ServerBorders | ? | 0 | World-border style server borders: expands entity collision boxes at the border and renders the border walls, clamping motion; uses min/max build height and render distance. | `EventEntityCollisionBoxes` | missing | event hook | M |
| `SERVER_CUSTOM_NAMEPLATE` | ServerCustomNameplate | ? | 0 | Lets the server replace nametags: hooks EventRenderNameTag and resolves the rendered entity by unique id. No options of its own. | `EventRenderNameTag` | missing | event hook | S |
| `SERVER_HOLOGRAMS` | ServerHolograms | ? | 0 | Server hologram renderer: draws floating text lines in the world using player view rotation and camera offsets. | - | missing | event hook | S |
| `SHINY_POTS` | Shiny Pots | ? | 4 | Potion glint: coloured potions, glint behind the potion, whole-slot glint, square or bottle glint shape. | - | registry row-only (shinypots) | mixin patch | S |
| `SHULKER_PREVIEW` | Shulker Preview | ? | 3 | Previews shulker contents inside the item tooltip (or by key): coloured preview, always-preview, cached on inventory update; hooks tooltip pre/render. | `EventInventoryUpdate`, `EventRenderTooltip`, `EventRenderTooltipPre` | registry row-only (shulkerpreview) | event hook | M |
| `STAFF_XRAY` | XRAY | ? | 3 | Staff X-ray: toggles an xray block list with opacity and reloads chunks on toggle; reacts to server change. | `EventServerChange` | registry row-only (staffxray) | event hook | S |
| `TIER_TAGGER` | Tier Tagger | ? | 29 | Tier Tagger integration: resolves player tiers asynchronously and shows them in nametag/chat with per-tier colours, game modes, suffixes, icons, retired/region flags; many display options. | - | registry row-only (tiertagger) | event hook | L |
| `TIME_CHANGER` | Time Changer | ? | 8 | Client-side world time: set time, real time, increase/decrease, speed, time passage, per-dimension (overworld/nether/end) and horizon level/sky colour; writes world time each tick. | `EventFog`, `EventFogColor`, `EventGetHorizon`, `EventTick`, `EventWorld`, `EventWorldChange`, `EventWorldTime` | registry row-only (timechanger) | event hook | M |
| `TITLES` | Titles | yes | 9 | Title/subtitle HUD element: renders the vanilla title and subtitle with colours, show/hide, keep centred, Minecraft GUI scale and a HUD-editor gate. Hooks EventRenderHudBase. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD PARTIAL (titles #36); registry row-only (titles) | HUD-only | S |
| `TOTEM_ANIMATION_OVERLAY_CHILD` | Custom Totem Animation | no | 6 | Custom totem-pop animation: hides the vanilla pop, custom position, locks rotation/position, duration and rotate speed, preview text. Renders as a HUD element on EventRenderHudBase. | `EventRenderHudBase`, `HUD element in the HUD registry` | HUD DRAW (totem-animation #58); registry none | HUD-only | S |
| `WAYPOINTS` | Waypoints | ? | 20 | Waypoint system: beams, boxes, padding, block highlight, distance labels, death waypoints with a limit, add/quick-add/toggle keybinds, icon and label scale, only-show-near, per-dimension storage; HUD render plus world highlighting. | `EventLocalPlayerDeath`, `EventRenderHudBase`, `EventRenderHudFocused`, `EventServerJoin`, `EventTick` | registry row-only (waypoints) | event hook | L |
| `WEATHER_CHANGER` | Weather Changer | ? | 8 | Client-side weather: natural/clear/rain/snow mode, rain strength and colour, thunderstorm toggle, thunder sound, lightning frequency/radius/offset. | - | HUD PARTIAL (weather-changer #40); registry row-only (weatherchanger) | event hook | S |

## 2.7 Installed-only modules (no Reversal twin) (10)

`on` = enabled default from `lunar-hud-defaults.json` (`-` unknown). `opts` = option count in the catalog.

| id | name | on | opts | behaviour | hooks | our status | impl | effort |
|---|---|---:|---:|---|---|---|---|---|
| `hypixel-stats` | Hypixel Stats | ? | 1 | Tracks stats across Hypixel games and shows them (installed-catalog module). No Reversal class; behaviour inferred from name/description. | - | registry row-only (hypixelstats) | pure utility | M |
| `locator-bar` | Locator Bar | ? | 24 | Locator bar: shows the direction of nearby players/entities on a bar with configurable position, size and displayed information (24 options). Ours maps to the locator-bar HUD element. | - | HUD PARTIAL (locator-bar #50); registry row-only (locatorbar) | HUD-only | M |
| `mumble-link` | Mumble Link | ? | 1 | Positional audio: feeds player position/orientation to Mumble (mumble link) so voice chat is spatial. | - | registry row-only (mumblelink) | pure utility | M |
| `neu` | NotEnoughUpdates | ? | 1 | NotEnoughUpdates integration (third-party SkyBlock mod bridge). | - | missing | pure utility | L |
| `sba` | Skyblock Addons | ? | 90 | SkyblockAddons integration: 90 options of a third-party SkyBlock mod surfaced in Lunar's menu. | - | missing | pure utility | L |
| `skyblock` | Hypixel Skyblock | ? | 80 | Hypixel SkyBlock family: 80 options of SkyBlock helpers. Ours maps to the skyblock HUD element (PARTIAL). | - | HUD PARTIAL (skyblock #57); registry row-only (skyblock) | HUD-only | L |
| `team-view` | Team View | ? | 5 | Team view: shows teammates on the HUD with markers, health and edge arrows. Ours draws it (team-view #39). | - | HUD DRAW (team-view #39); registry row-only (teamview) | HUD-only | M |
| `uhc-overlay` | UHC Overlay | ? | 6 | UHC overlay: resizes commonly needed UHC items (golden head, healing) to make them easier to spot. | - | missing | mixin patch | S |
| `view-angles` | View Angles | ? | 29 | View angles HUD: yaw/pitch with optional flight targets, speed and altitude (29 options). | - | registry row-only (viewangles) | HUD-only | M |
| `worldedit-cui` | WorldEdit CUI | ? | 4 | WorldEdit CUI: renders the WorldEdit selection region in-game (4 options). | - | registry row-only (worldeditcui) | event hook | M |

## 3. Next 25 modules to make real (value x effort)

Ranked over entries with no HUD DRAW path yet (row-only, HUD PARTIAL or missing). Value is 1-5
(how much a player notices and uses it), effort weight S=3 / M=2 / L=1, and a x1.5 bonus when the module
has no HUD draw path at all. Score = value x weight x status bonus.

| # | module | value | effort | score | why it is worth the bench time |
|---:|---|---:|---:|---:|---|
| 1 | `ATTACK_INDICATOR` (Attack Indicator) | 5 | M | 15.0 | PvP-critical crosshair feedback; 17 Reversal options, zero draw today |
| 2 | `BLOCK_OUTLINE` (Block Outline) | 5 | M | 15.0 | seen on every block placed or broken; 20 options, row-only |
| 3 | `FREELOOK` (Freelook) | 5 | M | 15.0 | movement staple with a small event surface (mouse, perspective) |
| 4 | `GLINT_COLORIZER` (Glint Colorizer) | 5 | M | 15.0 | cosmetic favourite; one glint render hook |
| 5 | `HITBOX` (Hitbox) | 5 | M | 15.0 | combat/training staple; the per-type config list is already modelled |
| 6 | `TOGGLE_SNEAK` (Toggle Sneak/Sprint) | 5 | M | 15.0 | movement QoL; only keybind state to drive |
| 7 | `ZOOM` (Zoom) | 5 | M | 15.0 | most-used render toggle; FOV events already exist |
| 8 | `ONE_SEVEN_VISUALS` (1.7 Visuals) | 3 | S | 13.5 | parent of four 1.7 children; high perceived value |
| 9 | `HELD_ITEM_ANIMATIONS` (Animations) | 3 | S | 13.5 | swing feel; one set of render transforms |
| 10 | `AUTO_TEXT_HOTKEY` (Auto Text Hot Key) | 3 | S | 13.5 | macro QoL; chat send is already bridged |
| 11 | `CHUNK_BORDERS` (Chunk Borders) | 3 | S | 13.5 | builder/skyblock utility; a vanilla flag toggle |
| 12 | `HIT_COLOR` (Hit Color) | 3 | S | 13.5 | cheap combat feedback; one glint hook |
| 13 | `HORSE_STATS` (Horse Stats) | 3 | S | 13.5 | container-slot render; small and self-contained |
| 14 | `ITEM_DROP_PROTECTION` (Item Drop Protection) | 3 | S | 13.5 | prevents item loss; slot render hooks |
| 15 | `LIGHTING` (Lighting) | 3 | S | 13.5 | full-bright; gamma override only |
| 16 | `PING_HUD` (Ping Hud) | 3 | S | 13.5 | ping display; the data is already tracked by Ping |
| 17 | `PING_NAMETAG` (Ping Nametag) | 3 | S | 13.5 | ping above heads; same data as Ping |
| 18 | `SCROLLABLE_TOOLTIPS` (Scrollable Tooltips) | 3 | S | 13.5 | long tooltips everywhere; wheel + tooltip pre/post |
| 19 | `SHADER_PACK_DISPLAY` (Shader Pack Display) | 3 | S | 13.5 | one line from the shader-pack name |
| 20 | `uhc-overlay` (UHC Overlay) | 3 | S | 13.5 | installed-only and missing today; small item resize |
| 21 | `DAMAGE_TINT` (Damage Tint) | 4 | M | 12.0 | low-health vignette; texture + sound |
| 22 | `HURT_CAM` (Hurt Cam) | 4 | S | 12.0 | one camera transform toggle |
| 23 | `INVENTORY_MOD` (Inventory) | 4 | S | 12.0 | inventory cursor QoL; two flags |
| 24 | `MENU_BLUR` (Menu Blur) | 4 | M | 12.0 | post-process pass; reusable for motion blur |
| 25 | `MOTION_BLUR` (Motion Blur) | 4 | M | 12.0 | post-process pass; shares the menu-blur plumbing |

Deferred by the formula, not by value: the high-value `L` modules (`MINIMAP`, `NAMETAG`, `TAB`, `CROSSHAIR`,
`POTION_EFFECTS`, `SCOREBOARD`, `WAYPOINTS`, `MARKERS`) score 5-7.5 because an `L` costs a full render/world
integration. They are the big-ticket backlog once the `S`/`M` surface is real.

## 4. Counts

### 4.1 By implementation class

| class | count |
|---|---:|
| event hook | 72 |
| HUD-only | 64 |
| pure utility | 27 |
| mixin patch | 23 |

### 4.2 By category

| category | entries | HUD-only | event hook | mixin patch | pure utility | S | M | L |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Combat | 19 | 6 | 12 | 0 | 1 | 9 | 8 | 2 |
| HUD | 33 | 28 | 5 | 0 | 0 | 15 | 16 | 2 |
| Misc | 57 | 15 | 24 | 0 | 18 | 26 | 15 | 16 |
| Movement | 6 | 2 | 4 | 0 | 0 | 3 | 3 | 0 |
| Player | 6 | 0 | 6 | 0 | 0 | 3 | 3 | 0 |
| Render | 55 | 9 | 20 | 22 | 4 | 23 | 20 | 12 |
| Installed-only modules (no Reversal twin) | 10 | 4 | 1 | 1 | 4 | 1 | 6 | 3 |

### 4.3 By effort

| effort | count |
|---|---:|
| L | 35 |
| M | 71 |
| S | 80 |

### 4.4 Most frequent event hooks

| event | modules |
|---|---:|
| `EventTick` | 43 |
| `EventRenderHudBase` | 32 |
| `EventSecond` | 15 |
| `EventClientTick` | 12 |
| `EventDisconnect` | 11 |
| `EventChatMessage` | 7 |
| `EventServerJoin` | 6 |
| `EventRenderNameTag` | 6 |
| `EventWorld` | 5 |
| `EventRenderContainerSlot` | 5 |
| `EventKeybind` | 5 |
| `EventRenderItemGlint` | 4 |
| `EventInventoryUpdate` | 4 |
| `EventScreenChange` | 4 |
| `EventEntityStatus` | 3 |
| `EventWorldLoad` | 3 |
| `EventWorldChange` | 3 |
| `EventPreAttackEntity` | 3 |
| `EventEntityJoinWorld` | 3 |
| `EventServerChange` | 3 |

---

## 5. JSON index

One object per entry. `enabled_default` null = unknown. `options` = catalog option count.
`class` is the Reversal source file (relative to `src/reference/java`) or the installed jar class.
`tag` is LOCAL when the class body was read, INFERRED when the entry has no Reversal class.

```json
[
 {
  "id": "ATTACK_INDICATOR",
  "name": "Attack Indicator",
  "category": "combat",
  "enabled_default": false,
  "options": 17,
  "behaviour": "Re-draws the vanilla attack indicator as a movable HUD element: mode (vanilla/custom), horizontal or vertical bar, icon, dynamic colour ramp low->high, background/border, optional vanilla/custom sounds; EventTick feeds the player's attack strength.",
  "hooks": [
   "EventRenderHudBase",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "registry row-only (attackindicator)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\attackindicator\\AttackIndicator.java",
  "tag": "LOCAL"
 },
 {
  "id": "COMBO",
  "name": "Combo Counter",
  "category": "combat",
  "enabled_default": false,
  "options": 0,
  "behaviour": "Counts consecutive hits: EventEntityStatus on damage to a player increments when the victim is the entity that last attacked you and the hit is within 4 ticks; EventTick resets on wasJustHurt; EventSecond zeroes after 80 ticks idle. HUD line 'Combo: N' / 'No Combo'.",
  "hooks": [
   "EventEntityStatus",
   "EventSecond",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (combo #41); registry row-only (combo)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\combo\\Combo.java",
  "tag": "LOCAL"
 },
 {
  "id": "COOLDOWNS",
  "name": "Cooldowns",
  "category": "combat",
  "enabled_default": true,
  "options": 6,
  "behaviour": "HUD element that renders item/ability cooldowns as a circle or text with configurable mode, text position, circle start/end/edge colours and text colour; EventTick ages the tracked cooldowns.",
  "hooks": [
   "EventRenderHudBase",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (cooldowns #67); registry row-only (cooldowns)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\cooldowns\\Cooldowns.java",
  "tag": "LOCAL"
 },
 {
  "id": "DAMAGE_TINT",
  "name": "Damage Tint",
  "category": "combat",
  "enabled_default": null,
  "options": 5,
  "behaviour": "Low-health vignette and heartbeat: draws textures/misc/vignette.png tinted with a configurable colour/intensity below a health threshold, plays sound/heartbeat.ogg at a volume; skips creative, spectator and paused. Hooks HUD render + tick.",
  "hooks": [
   "EventRenderHudBase",
   "EventRenderHudFocused",
   "EventTick"
  ],
  "our_status": "registry row-only (damagetint)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\damagetint\\DamageTint.java",
  "tag": "LOCAL"
 },
 {
  "id": "HITBOX",
  "name": "Hitbox",
  "category": "combat",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Per-entity-type hitbox styles: a config list with match predicates and defaults (Player, Item, ExpOrb, ItemFrame, Firework, WitherSkull, Snowball, Fireball, Arrow, Projectile, Monster, Passive, Mob, Other), an entity-to-config lookup, a line pattern and max-distance option, and an EventTick handler that keeps the module's enabled state in sync with the vanilla debug-bounding-box flag (bridge$setDebugBoundingBox).",
  "hooks": [
   "EventTick"
  ],
  "our_status": "registry row-only (hitbox)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\hitbox\\Hitbox.java",
  "tag": "LOCAL"
 },
 {
  "id": "HIT_COLOR",
  "name": "Hit Color",
  "category": "combat",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Recolours the item glint while an item is hurt (hurtTime/deathTime), optionally only armour; hooks EventRenderItemGlint. Options hitArmorColor, shouldColorArmor.",
  "hooks": [
   "EventRenderItemGlint"
  ],
  "our_status": "registry row-only (hitcolor)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\hitcolor\\HitColor.java",
  "tag": "LOCAL"
 },
 {
  "id": "KILLSOUNDENTRY",
  "name": "KillSoundEntry",
  "category": "combat",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Child config row for one kill sound: sound file name, volume and a preview button; id is KILL_SOUND_<n>_CHILD.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\killsounds\\KillSoundEntry.java",
  "tag": "LOCAL"
 },
 {
  "id": "KILL_SOUNDS",
  "name": "Kill Sounds",
  "category": "combat",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Plays a user sound (mp3/wav in the killsounds folder, or a URL) when a kill is detected from attack/projectile/title/chat/world events; opens the sound folder, creates it if missing.",
  "hooks": [
   "EventAttack",
   "EventChatMessage",
   "EventProjectileBase",
   "EventProjectileHit",
   "EventProjectileRemove",
   "EventProjectileSpawn",
   "EventTitle",
   "EventWorld",
   "EventWorldLoad"
  ],
  "our_status": "registry row-only (killsounds)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\killsounds\\KillSounds.java",
  "tag": "LOCAL"
 },
 {
  "id": "KNOCKBACK_GROUND_GRAPH",
  "name": "Ground Distance Graph",
  "category": "combat",
  "enabled_default": false,
  "options": 8,
  "behaviour": "Records knockback ground distance per hit into a ring buffer and draws it as a bar graph HUD (hit colour, background, border, width/height, scan cap); EventWorldChange resets.",
  "hooks": [
   "EventRenderHudBase",
   "EventTick",
   "EventWorld",
   "EventWorldChange",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (knockback-ground-graph #53); registry row-only (knockbackgroundgraph)",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\knockbacktrainer\\KnockbackGroundGraph.java",
  "tag": "LOCAL"
 },
 {
  "id": "KNOCKBACK_JUMP_TIMING",
  "name": "Jump Timing Feedback",
  "category": "combat",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Displays a PERFECT / EARLY / LATE title telling you your jump timing after a hit, each with its own colour and a titleStayTicks duration.",
  "hooks": [],
  "our_status": "HUD DRAW (knockback-jump-timing #54); registry row-only (knockbackjumptiming)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\knockbacktrainer\\KnockbackJumpTiming.java",
  "tag": "LOCAL"
 },
 {
  "id": "KNOCKBACK_STATS",
  "name": "Knockback Stats",
  "category": "combat",
  "enabled_default": false,
  "options": 7,
  "behaviour": "HUD stats for the trainer: falling-hit percentage, current streak, average error, subject/value colours and a reset action; copies a summary to the clipboard.",
  "hooks": [],
  "our_status": "registry row-only (knockbackstats)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\knockbacktrainer\\KnockbackStats.java",
  "tag": "LOCAL"
 },
 {
  "id": "KNOCKBACK_TRAINER",
  "name": "Knockback Trainer",
  "category": "combat",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Measures knockback and evaluates your jump timing against targetTicks/windowTicks, plays voice_up.ogg on a falling hit with volume, exposes 'jump'/'reset' commands; resets on world change/disconnect.",
  "hooks": [
   "EventDisconnect",
   "EventTick",
   "EventWorld",
   "EventWorldLoad"
  ],
  "our_status": "registry row-only (knockbacktrainer)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\knockbacktrainer\\KnockbackTrainer.java",
  "tag": "LOCAL"
 },
 {
  "id": "POTION_COUNTER",
  "name": "Potion Counter",
  "category": "combat",
  "enabled_default": false,
  "options": 1,
  "behaviour": "Counts potion stacks and mushroom stew across main/offhand inventory on EventInventoryUpdate and EventTick, then renders 'pot N' / 'soup N' on the HUD.",
  "hooks": [
   "EventInventoryUpdate",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (potion-counter #11); registry implemented (potion-counter)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\potioncounter\\PotionCounter.java",
  "tag": "LOCAL"
 },
 {
  "id": "PVP_INFO",
  "name": "PvP Info",
  "category": "combat",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Tracks PvP session stats over a time period (kills, deaths, streak, K/D) and resets on world change or the reset command; shown as HUD text.",
  "hooks": [
   "EventServerJoin"
  ],
  "our_status": "HUD PARTIAL (pvp-info #47); registry row-only (pvpinfo)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\pvpinfo\\PvpInfo.java",
  "tag": "LOCAL"
 },
 {
  "id": "REACH_DISPLAY",
  "name": "Reach Display",
  "category": "combat",
  "enabled_default": false,
  "options": 4,
  "behaviour": "On EventPreAttackEntity measures eye-to-target reach, remembers the last value and renders it (#.##); highlights attackable players, reverse order, hide zero, second-based decay.",
  "hooks": [
   "EventEntityStatus",
   "EventPreAttackEntity",
   "EventSecond",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (reach #17); registry row-only (reachdisplay)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\reachdisplay\\ReachDisplay.java",
  "tag": "LOCAL"
 },
 {
  "id": "SHIELDS",
  "name": "Shields",
  "category": "combat",
  "enabled_default": null,
  "options": 8,
  "behaviour": "Shield status tracker: watches players' main/off-hand items, colours shields when active/inactive, plays block/break sounds, better-blocking and a 5-tick ignore window; explosion and attack events included.",
  "hooks": [
   "EventEntityStatus",
   "EventExplosion",
   "EventPlaySound",
   "EventPreAttackEntity",
   "EventTick"
  ],
  "our_status": "registry row-only (shields)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\shields\\Shields.java",
  "tag": "LOCAL"
 },
 {
  "id": "TNT_COUNTDOWN",
  "name": "TNT Countdown",
  "category": "combat",
  "enabled_default": null,
  "options": 8,
  "behaviour": "Draws a countdown over primed TNT: tracks primed entities on join/tick, reads fuse and maximum fuse, renders text with prefix/colour/background, optionally adjusts fuse time for Bed Wars.",
  "hooks": [
   "EventEntityJoinWorld",
   "EventServerChange",
   "EventTick"
  ],
  "our_status": "registry row-only (tntcountdown)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\tntcountdown\\TntCountdown.java",
  "tag": "LOCAL"
 },
 {
  "id": "TOTEM_COUNTER",
  "name": "Totem Counter",
  "category": "combat",
  "enabled_default": true,
  "options": 11,
  "behaviour": "Counts totem pops per player from pop events, chat, tab entries and nametags; shows counts in nametag and tab list, reset keybind, and winner messages. Many display options.",
  "hooks": [
   "EventChatMessage",
   "EventDisconnect",
   "EventLocalPlayerDeath",
   "EventRenderNameTag",
   "EventRenderTabListEntry",
   "EventTotemPop"
  ],
  "our_status": "registry row-only (totemcounter)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\totemcounter\\TotemCounter.java",
  "tag": "LOCAL"
 },
 {
  "id": "TOTEM_COUNTER_HUD_CHILD",
  "name": "HUD",
  "category": "combat",
  "enabled_default": null,
  "options": 4,
  "behaviour": "HUD child that counts totems in your inventory plus pops, with icon mode, prefix, flip and HUD type; renders on EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\combat\\totemcounter\\TotemCounterHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "ACTION_BAR",
  "name": "Action Bar",
  "category": "hud",
  "enabled_default": false,
  "options": 1,
  "behaviour": "HUD element that takes over the vanilla action-bar/overlay message (text + remaining time) so it can be moved and scaled; textShadow and 'minecraftDefault' options; hooks EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (action-bar #35); registry row-only (actionbar)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\actionbar\\ActionBar.java",
  "tag": "LOCAL"
 },
 {
  "id": "AUDIO_SUBTITLES",
  "name": "Audio Subtitles",
  "category": "hud",
  "enabled_default": false,
  "options": 7,
  "behaviour": "HUD element that renders the subtitle feed with direction arrows: reads recent sounds from the sound handler, projects their position relative to the player (dot/normalize/subtract), fades by alive time; background, border, colours, display time.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (audio-subtitles #68); registry row-only (audiosubtitles)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\audiosubtitles\\AudioSubtitles.java",
  "tag": "LOCAL"
 },
 {
  "id": "BOSSBAR",
  "name": "Boss Bar",
  "category": "hud",
  "enabled_default": true,
  "options": 5,
  "behaviour": "HUD element that re-renders the boss bar: custom bar or vanilla textures/gui/bars.png + icons.png, boss text, bar colour, Minecraft GUI scale; hooks EventRenderBossBar and EventRenderHudBase.",
  "hooks": [
   "EventRenderBossBar",
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (bossbar #34); registry row-only (bossbar)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\bossbar\\Bossbar.java",
  "tag": "LOCAL"
 },
 {
  "id": "CLOCK",
  "name": "Clock",
  "category": "hud",
  "enabled_default": false,
  "options": 2,
  "behaviour": "HUD line with the local time, formatted h:mm / h:mm a / HH:mm with militaryTime and showAmPm options; refreshed on EventSecond.",
  "hooks": [
   "EventSecond",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (clock #1); registry implemented (clock)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\clock\\Clock.java",
  "tag": "LOCAL"
 },
 {
  "id": "COORDINATES",
  "name": "Coordinates",
  "category": "hud",
  "enabled_default": true,
  "options": 11,
  "behaviour": "Coordinates HUD family: X/Y/Z, direction, biome and render-count rows as children; reads player position, LevelRenderer culled/uncounted counts, shows while typing/chat-open, copy-to-clipboard, move-children-together, decimals, mode and per-child position.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (coordinates #4); registry implemented (coordinates)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\coordinates\\Coordinates.java",
  "tag": "LOCAL"
 },
 {
  "id": "COORDINATES",
  "name": "Coordinates",
  "category": "hud",
  "enabled_default": true,
  "options": 11,
  "behaviour": "Same coordinates HUD family as Coordinates (duplicate deobf class in the reference tree), rendering on EventRenderHudBase with the same child rows and options.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (coordinates #4); registry implemented (coordinates)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\coordinates\\CoordinatesHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "COORDINATESHUDENTRY",
  "name": "CoordinatesHudEntry",
  "category": "hud",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Generic coordinate child row: label + value supplier + label colour, background configuration and click predicate, used to build the X/Y/Z/Biome/Direction entries (COORDINATES_*_CHILD ids).",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\coordinates\\CoordinatesHudEntry.java",
  "tag": "LOCAL"
 },
 {
  "id": "CPS",
  "name": "CPS",
  "category": "hud",
  "enabled_default": false,
  "options": 5,
  "behaviour": "HUD line with left/right CPS from CpsListener; options rightClick, showCPSText, reverseText, ignoreCancelledClicks and line colour, plus a separator decoration drawn beside the text.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (cps #2); registry implemented (cps)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\cps\\Cps.java",
  "tag": "LOCAL"
 },
 {
  "id": "DAY_COUNTER",
  "name": "Day Counter",
  "category": "hud",
  "enabled_default": false,
  "options": 1,
  "behaviour": "HUD line with the in-game day number from WorldInfo game time (or day time when useWorldType), singular/plural 'day'/'days'.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (day-counter #12); registry implemented (day-counter)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\daycounter\\DayCounter.java",
  "tag": "LOCAL"
 },
 {
  "id": "DIRECTION_HUD",
  "name": "Direction HUD",
  "category": "hud",
  "enabled_default": true,
  "options": 20,
  "behaviour": "Compass-strip HUD: 280x23 strip scrolled by yaw with a marker and optional marker value, NORMAL/LEGACY/SIMPLE/COMPASS styles, width, bold directions, teammate/waypoint/external markers, show with tab.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (direction #5); registry row-only (directionhud)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\directionhud\\DirectionHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "F3DISPLAYMODULE",
  "name": "F3DisplayModule",
  "category": "hud",
  "enabled_default": null,
  "options": 22,
  "behaviour": "One modular F3 debug element inside the F3 editor: collects lines from game/player/world info, block/fluid properties and tags, simulation distance, mood and allocation rate; per-element display options and anchor/reset.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\f3display\\F3DisplayModule.java",
  "tag": "LOCAL"
 },
 {
  "id": "F3_DISPLAY",
  "name": "F3 Display",
  "category": "hud",
  "enabled_default": null,
  "options": 10,
  "behaviour": "F3 screen manager: creates the default module set (game_info, player_info, world_info, ...), registers extension modules, toggles pie/ping/ram/fps/gpu/bandwidth charts, enter/exit animations, only-movers filter, global display options; renders on EventRenderHudLegacy and persists modules.",
  "hooks": [
   "EventRenderHudLegacy"
  ],
  "our_status": "registry row-only (f3display)",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\f3display\\F3Display.java",
  "tag": "LOCAL"
 },
 {
  "id": "FPS",
  "name": "FPS",
  "category": "hud",
  "enabled_default": false,
  "options": 1,
  "behaviour": "HUD line with Minecraft's debug FPS, reverse-order option.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (fps #6); registry implemented (fps)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\fps\\Fps.java",
  "tag": "LOCAL"
 },
 {
  "id": "HORSE_STATS",
  "name": "Horse Stats",
  "category": "hud",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Renders horse health/jump-height/speed values and bars inside the inventory container slot, with per-stat colours and the Lunar horse-stat icons; hooks container slot render pre/post.",
  "hooks": [
   "EventRenderContainerSlot",
   "EventRenderContainerSlotPost"
  ],
  "our_status": "registry row-only (horsestats)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\horsestats\\HorseStats.java",
  "tag": "LOCAL"
 },
 {
  "id": "INVENTORY_HUD",
  "name": "Inventory Hud",
  "category": "hud",
  "enabled_default": false,
  "options": 7,
  "behaviour": "HUD panel that draws the player inventory grid (vanilla inventory.png background or custom), main-inventory items, show-empty, grid and item colours; updates on EventTick, renders on EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (inventory-hud #61); registry none",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\inventoryhud\\InventoryHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "ITEMCOUNTERELEMENT",
  "name": "ItemCounterElement",
  "category": "hud",
  "enabled_default": null,
  "options": 7,
  "behaviour": "One counted-item row of the item counter: item icon + count, text side, background/border and colours, scaled; renders on EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\itemcounter\\ItemCounterElement.java",
  "tag": "LOCAL"
 },
 {
  "id": "ITEM_COUNTER",
  "name": "Item Counter",
  "category": "hud",
  "enabled_default": false,
  "options": 8,
  "behaviour": "HUD group that tracks configured items across inventory/offhand/armour and lays out one element per item, with grouped option, child scale, layout/position; refreshes on inventory/tick events.",
  "hooks": [
   "EventInventoryUpdate",
   "EventRenderHudBase",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (item_counter #20); registry implemented (item_counter)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\itemcounter\\ItemCounter.java",
  "tag": "LOCAL"
 },
 {
  "id": "KEYSTROKES",
  "name": "Key Strokes",
  "category": "hud",
  "enabled_default": false,
  "options": 32,
  "behaviour": "WASD/space/LMB/RMB key boxes with pressed fill, fade animation and CPS text; arrows mode, per-key colours, border/inner border, box size, border thickness, key fade delay, per-key child options.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (keystrokes #3); registry implemented (keystrokes)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\keystrokes\\Keystrokes.java",
  "tag": "LOCAL"
 },
 {
  "id": "MEMORY",
  "name": "Memory Usage",
  "category": "hud",
  "enabled_default": false,
  "options": 5,
  "behaviour": "HUD line with JVM memory usage in percentage, megabytes or gigabytes, colouring by low/medium/high thresholds and an optional colour-by-usage mode.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (memory #14); registry implemented (memory)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\memory\\Memory.java",
  "tag": "LOCAL"
 },
 {
  "id": "PACK_DISPLAY",
  "name": "Pack Display",
  "category": "hud",
  "enabled_default": false,
  "options": 14,
  "behaviour": "HUD list of the selected resource packs: icons, names, descriptions, title/description replacement strings and colours, order, bold/italic/underline handling; refreshes on EventResourcePackUpdate and renders on EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "EventResourcePackUpdate",
   "HUD element in the HUD registry"
  ],
  "our_status": "registry row-only (packdisplay)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\packdisplay\\PackDisplay.java",
  "tag": "LOCAL"
 },
 {
  "id": "PING",
  "name": "Ping",
  "category": "hud",
  "enabled_default": true,
  "options": 18,
  "behaviour": "Ping tracker, no HUD of its own: samples server ping on a dedicated thread each second, keeps a rolling average, detects medium/large spikes, computes dynamic ping colour and prefix, clears on disconnect; the Ping HUD reads it.",
  "hooks": [
   "EventDisconnect",
   "EventSecond",
   "EventTick"
  ],
  "our_status": "HUD DRAW (ping #7); registry implemented (ping)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\ping\\Ping.java",
  "tag": "LOCAL"
 },
 {
  "id": "PING_HUD",
  "name": "Ping Hud",
  "category": "hud",
  "enabled_default": null,
  "options": 16,
  "behaviour": "HUD element that draws the ping number/bars: icon mode and colours, brackets, prefix, text colour override, background, border and shadow; hooks EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\ping\\PingHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "PING_NAMETAG",
  "name": "Ping Nametag",
  "category": "hud",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Draws each player's latency above their nametag (pingAbove, optional self); hooks EventRenderNameTag.",
  "hooks": [
   "EventRenderNameTag"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\ping\\PingNametag.java",
  "tag": "LOCAL"
 },
 {
  "id": "PLAYTIME",
  "name": "Playtime",
  "category": "hud",
  "enabled_default": false,
  "options": 1,
  "behaviour": "HUD line with session playtime, formatted per the display option (HH:mm:ss).",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (playtime #15); registry implemented (playtime)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\playtime\\Playtime.java",
  "tag": "LOCAL"
 },
 {
  "id": "SCOREBOARD",
  "name": "Scoreboard",
  "category": "hud",
  "enabled_default": true,
  "options": 10,
  "behaviour": "HUD element that renders the sidebar scoreboard: objective name, sorted scores, formatting, header colour, background and border, hide toggle + keybind and toggle message.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (scoreboard #18); HUD alias scoreboard-compact #65; registry implemented (scoreboard)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\scoreboard\\Scoreboard.java",
  "tag": "LOCAL"
 },
 {
  "id": "SERVER_ADDRESS",
  "name": "Server Address",
  "category": "hud",
  "enabled_default": false,
  "options": 1,
  "behaviour": "HUD line with the current server IP (or na.lunar.gg) and the server icon as a dynamic texture; refreshes on join/disconnect/tick and deletes the texture on leave.",
  "hooks": [
   "EventDisconnect",
   "EventRenderHudBase",
   "EventServerJoin",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (server-address #13); registry implemented (server-address)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\serveraddress\\ServerAddress.java",
  "tag": "LOCAL"
 },
 {
  "id": "SHADER_PACK_DISPLAY",
  "name": "Shader Pack Display",
  "category": "hud",
  "enabled_default": false,
  "options": 2,
  "behaviour": "HUD line with the active shader pack name (or 'No shaders'), a display prefix, '.zip' trimming and '(off)' when disabled.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "registry row-only (shaderpackdisplay)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\shaderpackdisplay\\ShaderPackDisplay.java",
  "tag": "LOCAL"
 },
 {
  "id": "STOPWATCH",
  "name": "Stopwatch",
  "category": "hud",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Manages the stopwatch/timer list: add/remove, start/pause/reset, keybinds, pending titles and HUD rendering of every timer; state persists.",
  "hooks": [
   "EventRenderHud",
   "EventTick"
  ],
  "our_status": "HUD DRAW (stopwatch #48); registry row-only (stopwatch)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\stopwatch\\Stopwatch.java",
  "tag": "LOCAL"
 },
 {
  "id": "STOPWATCHCOUNTER",
  "name": "StopwatchCounter",
  "category": "hud",
  "enabled_default": null,
  "options": 7,
  "behaviour": "One stopwatch HUD entry: counts up from its start time with display option or custom format, keybind, reset-every-start and hide-when-stopped; applies remote settings.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\stopwatch\\StopwatchCounter.java",
  "tag": "LOCAL"
 },
 {
  "id": "STOPWATCHTIMER",
  "name": "StopwatchTimer",
  "category": "hud",
  "enabled_default": null,
  "options": 17,
  "behaviour": "One countdown timer: hours/minutes/seconds, loop-on-end, custom format, title/notification/sound on completion, start/pause/resume keybinds and a user-created flag.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\stopwatch\\StopwatchTimer.java",
  "tag": "LOCAL"
 },
 {
  "id": "TAB",
  "name": "Tab Editor",
  "category": "hud",
  "enabled_default": null,
  "options": 26,
  "behaviour": "Customises the player-list overlay: header/footer colours and disabling, rows colour, own-name highlight, name colour/shadow, ping number/colour/threshold, NPC hiding, Lunar icon side, badges and icons.",
  "hooks": [],
  "our_status": "HUD PARTIAL (tab #44); registry row-only (tab)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\tab\\Tab.java",
  "tag": "LOCAL"
 },
 {
  "id": "WAILA",
  "name": "WAILA",
  "category": "hud",
  "enabled_default": false,
  "options": 22,
  "behaviour": "Block/entity overlay data source: ray-traces the object mouse over, exposes display name, block coords, correct tool, break time, light level and entity hover state with decay; consumed by the WAILA HUD.",
  "hooks": [
   "EventClientTick",
   "EventTickEnd",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (waila #52); registry row-only (waila)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\waila\\Waila.java",
  "tag": "LOCAL"
 },
 {
  "id": "WAILA",
  "name": "WAILA",
  "category": "hud",
  "enabled_default": false,
  "options": 22,
  "behaviour": "WAILA renderer: builds a layout of lines for the targeted block/entity (name, coords, tool, break time, light, cosmetics/sprays/companions), renders background/border/text on EventRenderHudBase and ticks on events.",
  "hooks": [
   "EventRenderHudBase",
   "EventRewindTick",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (waila #52); registry row-only (waila)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\hud\\waila\\WailaHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "APOLLO_DEBUG_MOD",
  "name": "ApolloDebugMod",
  "category": "misc",
  "enabled_default": null,
  "options": 18,
  "behaviour": "Debug HUD/log of Apollo traffic: payload registers, received/sent packets with filters and JSON-in-chat, transfer ping, feature tracking, tab UUIDs and Apollo modules shown in HUD; refreshes on EventSecond.",
  "hooks": [
   "EventSecond"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\ApolloDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "AUTO_TEXT_ACTIONS",
  "name": "Auto Text Actions",
  "category": "misc",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Trigger->action automation for incoming chat: each action has triggers and an action (command/chat/notification/title/alert), fires on EventChatMessage, renders alerts on the HUD, and persists its action list.",
  "hooks": [
   "EventChatMessage",
   "EventRenderHudBase",
   "EventTick"
  ],
  "our_status": "registry row-only (autotextactions)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\autotextactions\\AutoTextActions.java",
  "tag": "LOCAL"
 },
 {
  "id": "AUTO_TEXT_HOTKEY",
  "name": "Auto Text Hot Key",
  "category": "misc",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Sends configured chat/command text on a hotkey; suppressed while a screen is open, an item is in use or blocking, with an optional blocked-input notification; hotkey list persisted.",
  "hooks": [
   "EventTick"
  ],
  "our_status": "registry row-only (autotexthotkey)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\autotextactions\\AutoTextHotkey.java",
  "tag": "LOCAL"
 },
 {
  "id": "BASIC_DEBUG_MOD",
  "name": "BasicDebugMod",
  "category": "misc",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Test command exercising the argument parsers (word, greedy string, username, int, double, time) and printing the parsed values.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\BasicDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "CHAT",
  "name": "Chat",
  "category": "misc",
  "enabled_default": null,
  "options": 54,
  "behaviour": "Full chat overhaul: unlimited/stacked messages (optionally time based), chat height, background opacity, shadow, disable chat, keep-open, name colour/bold, join/leave filters, sounds; hooks chat send, receive and component events. 54 options.",
  "hooks": [
   "EventChatMessageLegacy",
   "EventChatSendLegacy",
   "EventComponentMessageLegacy"
  ],
  "our_status": "HUD PARTIAL (chat #64); registry row-only (chat)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\chat\\Chat.java",
  "tag": "LOCAL"
 },
 {
  "id": "CHAT_COMMAND_ALIASES_CHILD",
  "name": "Command Aliases",
  "category": "misc",
  "enabled_default": null,
  "options": 6,
  "behaviour": "User-defined command aliases: intercepts outgoing chat (EventChatSend) and rewrites an alias to its command when active and case matches; editable add/remove list.",
  "hooks": [
   "EventChatSend"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\chat\\ChatCommandAliases.java",
  "tag": "LOCAL"
 },
 {
  "id": "COMPANION_DEBUG",
  "name": "Companion Debug Mod",
  "category": "misc",
  "enabled_default": false,
  "options": 9,
  "behaviour": "HUD debug for the companion entity: path, collision boxes/collisions, state, target position, velocity, on-ground and position; can teleport you to it.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\CompanionDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "COSMETIC_DEBUG_MOD",
  "name": "CosmeticDebugMod",
  "category": "misc",
  "enabled_default": false,
  "options": 2,
  "behaviour": "HUD readout of the equipped cosmetics with enabled/disabled colours plus server and dimension context.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\CosmeticDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "DYNAMICLISTENER_DEBUG_MOD",
  "name": "DynamiclistenerDebugMod",
  "category": "misc",
  "enabled_default": null,
  "options": 2,
  "behaviour": "HUD list of dynamic listeners (DynamicListener<...>, Live, Unknown) with enabled/disabled colours; refreshes on EventSecond.",
  "hooks": [
   "EventSecond"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\DynamiclistenerDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "EVENT_DEBUG_MOD",
  "name": "EventDebugMod",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Logs event-bus activity (event name + integer value) to the HUD on EventSecond; has a mustUseDebuggingBus switch.",
  "hooks": [
   "EventDebugMod",
   "EventSecond"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\EventDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "FEATURE_FLAG_DEBUG",
  "name": "FeatureFlagDebug",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Debug entry for feature flags (a toggle surface, no options of its own).",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\FeatureFlagDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "FPS_DEBUG_MOD",
  "name": "Fps Debug Mod",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "FPS profiling command: samples frames for ~20 seconds into a zip (fps-dump-<date>.zip) under the Minecraft dir, reports progress and errors in chat; command 'lcfpsdata'.",
  "hooks": [
   "EventBusDebugTask"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\FpsDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "GECKOLIB_DEBUG_MOD",
  "name": "Geckolib Debug Mod",
  "category": "misc",
  "enabled_default": false,
  "options": 28,
  "behaviour": "GeckoLib model debugger: renders model/bone info, bounding boxes, molang colours, transform sliders, hot-reload cosmetics, hide player model and short-query mode.",
  "hooks": [
   "EventRenderEntityModel",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\GeckolibDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "GRAPH_DEBUG_MOD",
  "name": "GraphDebugMod",
  "category": "misc",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Debug graph of child mod names (showChildModNames).",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\GraphDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "GUI_SCALE",
  "name": "GUI Scale",
  "category": "misc",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Per-screen GUI scale overrides (hotbar scale, inventory scale) applied when the render scale and screen change.",
  "hooks": [
   "EventRenderScale",
   "EventScreenChange"
  ],
  "our_status": "registry row-only (guiscale)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\guiscale\\GuiScale.java",
  "tag": "LOCAL"
 },
 {
  "id": "HUD_DEBUG",
  "name": "HudDebug",
  "category": "misc",
  "enabled_default": false,
  "options": 0,
  "behaviour": "HUD element that prints its own absolute and relative position, scale and Minecraft scale.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\HudDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_BEDWARS",
  "name": "Hypixel Bedwars",
  "category": "misc",
  "enabled_default": true,
  "options": 11,
  "behaviour": "Bed Wars helper family: coloured beds, practice-bed colour, hardcore hearts, hide food/armour bars, custom trap alert and mute, bed locations loaded from hypixel/bedwars.json; parents the resource counter, timers, stats, team display and upgrade HUD children.",
  "hooks": [
   "EventLocationChange",
   "EventPlaySound",
   "EventRenderArmor",
   "EventRenderHud",
   "EventRenderVanillaHud",
   "EventServerBrand",
   "EventTick"
  ],
  "our_status": "HUD PARTIAL (hypixel-bedwars #56); registry row-only (hypixelbedwars)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixelbedwars\\HypixelBedwars.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_BEDWARS_RESOURCE_COUNTER_CHILD",
  "name": "Resource Counter",
  "category": "misc",
  "enabled_default": null,
  "options": 19,
  "behaviour": "HUD resource counter for Bed Wars: counts iron/gold/diamond/emerald in the inventory (and ender chest when enabled), icons or text, title, colours and alignment; async executor scans on screen change and renders on its element.",
  "hooks": [
   "EventScreenChange"
  ],
  "our_status": "HUD PARTIAL (hypixel-bedwars #56); registry none",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixelbedwars\\HypixelBedwarsResourceCounter.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_BEDWARS_STATS_CHILD",
  "name": "Stats",
  "category": "misc",
  "enabled_default": null,
  "options": 28,
  "behaviour": "Bed Wars session stats HUD: games, winstreak, finals, beds, kills and ratios, session/game time and averages, parsed from chat, scoreboard, entity spawn and server join events.",
  "hooks": [
   "EventChatMessage",
   "EventEntitySpawn",
   "EventSecond",
   "EventServerJoin"
  ],
  "our_status": "HUD PARTIAL (hypixel-bedwars #56); registry none",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixelbedwars\\HypixelBedwarsStats.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD",
  "name": "Team Display",
  "category": "misc",
  "enabled_default": null,
  "options": 19,
  "behaviour": "Team display HUD: per-team players with head skin, health/hearts, dynamic health colour, minimal mode, flip, castles-mode ignore; reads the scoreboard teams and player info, renders on EventRenderHudBase.",
  "hooks": [
   "EventEntityJoinWorld",
   "EventRenderHudBase",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (hypixel-bedwars #56); registry none",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixelbedwars\\HypixelBedwarsTeamDisplay.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_BEDWARS_TIMERS_CHILD_HUD",
  "name": "Timers",
  "category": "misc",
  "enabled_default": null,
  "options": 14,
  "behaviour": "Bed Wars event-timer HUD fed by plugin messages (BLC/T, badlion:timers): timer names, icons, durations, ordering, title colours, per-world cache and sync pending state; renders on EventRenderHudBase.",
  "hooks": [
   "EventDisconnect",
   "EventEntityJoinWorld",
   "EventPluginMessage",
   "EventRenderHudBase",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (hypixel-bedwars #56); registry none",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixelbedwars\\HypixelBedwarsTimers.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD",
  "name": "Upgrade Display",
  "category": "misc",
  "enabled_default": null,
  "options": 18,
  "behaviour": "Bed Wars upgrade/trap HUD: parses chat for team upgrades, traps set/removed/triggered and team elimination, shows active upgrades with costs and roman numerals; hides when empty.",
  "hooks": [
   "EventChatMessage",
   "EventRenderHudBase",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (hypixel-bedwars #56); registry none",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixelbedwars\\HypixelBedwarsUpgradeDisplay.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_MOD",
  "name": "Hypixel Mods",
  "category": "misc",
  "enabled_default": null,
  "options": 27,
  "behaviour": "Hypixel quality-of-life bundle: chat filters, tab completion, /achat, party/game stat parsing (winners, seekers, kills), lobby detection; hooks chat, location, nametag and second events.",
  "hooks": [
   "EventChatMessage",
   "EventDisconnect",
   "EventLocationChange",
   "EventRenderNameTag",
   "EventSecond",
   "EventTabComplete"
  ],
  "our_status": "registry row-only (hypixelmod)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixel\\HypixelMods.java",
  "tag": "LOCAL"
 },
 {
  "id": "HYPIXEL_TPS",
  "name": "TPS Hud",
  "category": "misc",
  "enabled_default": false,
  "options": 1,
  "behaviour": "TPS HUD for Hypixel: derives server TPS from tick timing with a rolling-average window and renders 'TPS: 20.0'; only shown where the location listener says Hypixel.",
  "hooks": [
   "EventSecond",
   "HUD element in the HUD registry"
  ],
  "our_status": "registry row-only (hypixeltps)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\hypixel\\HypixelTps.java",
  "tag": "LOCAL"
 },
 {
  "id": "ITEM_TRACKER",
  "name": "Item Tracker",
  "category": "misc",
  "enabled_default": false,
  "options": 4,
  "behaviour": "HUD popups for item gains/losses: diffs inventory, armour and offhand each client tick, prints '+N Item' / '-N Item' rows for a duration; skyblock-only, blacklist and ignored slots.",
  "hooks": [
   "EventClientTick",
   "EventWorldChanged",
   "EventWorldLifecycle",
   "HUD element in the HUD registry"
  ],
  "our_status": "registry row-only (itemtracker)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\itemtracker\\ItemTracker.java",
  "tag": "LOCAL"
 },
 {
  "id": "MC_DEBUG_RENDERER",
  "name": "McDebugRenderer",
  "category": "misc",
  "enabled_default": null,
  "options": 16,
  "behaviour": "Toggles for the vanilla debug renderers: pathfinding, water, height map, collision box, neighbour updates, structure, light, worldgen, solid face, chunk, brain, village sections, bee, raid, goal and game event.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\McDebugRenderer.java",
  "tag": "LOCAL"
 },
 {
  "id": "MODS_ENABLED_DEBUG_MOD",
  "name": "Mods Enabled Debug",
  "category": "misc",
  "enabled_default": null,
  "options": 1,
  "behaviour": "HUD list of enabled mods, optionally only those without a dynamic feature; refreshes on EventSecond.",
  "hooks": [
   "EventSecond"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\ModsEnabledDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "OPTIMIZATION_DEBUG_MOD",
  "name": "Optimization debug mod",
  "category": "misc",
  "enabled_default": null,
  "options": 5,
  "behaviour": "Optimisation test harness: disable/force-enable lists, HUD of running optimisations and resource load time, timed fps tests per optimisation with chat results.",
  "hooks": [
   "EventRewindUpdate",
   "EventSecond"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\OptimizationDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "OPTION_DUMP_MOD",
  "name": "OptionDumpMod",
  "category": "misc",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Dumps the whole option-manager and feature structure to ./optionManagerStructure_dump.txt and ./featureStructure_dump.txt (categories, options, sliders, colours, children).",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\OptionDumpMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "PACK_ORGANIZER",
  "name": "Pack Organizer",
  "category": "misc",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Resource-pack list tweak that also shows incompatible packs.",
  "hooks": [],
  "our_status": "registry row-only (packorganizer)",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\packorganizer\\PackOrganizer.java",
  "tag": "LOCAL"
 },
 {
  "id": "PANORAMA_MAKER",
  "name": "PanoramaMaker",
  "category": "misc",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Captures a main-menu panorama: takes the panorama screenshot, saves it under screenshots/panoramas with a timestamp and reports when not in game.",
  "hooks": [
   "EventTick"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\panoramamaker\\PanoramaMaker.java",
  "tag": "LOCAL"
 },
 {
  "id": "PATHFINDING_DEBUG",
  "name": "PathfindingDebug",
  "category": "misc",
  "enabled_default": null,
  "options": 6,
  "behaviour": "Renders pathfinding nodes for the followed entity: open/closed sets, target, node map and node info, follow range; hooks disconnect to reset.",
  "hooks": [
   "EventDisconnect"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\PathfindingDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "PROFILER_DEBUG_MOD",
  "name": "Profiler",
  "category": "misc",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Sampling profiler: samples stacks every tick into .lcprofile files (data-*.lcprofile, profile.lcprofile, pauses.txt) in the Minecraft dir on a scheduled executor.",
  "hooks": [
   "EventRewindUpdate",
   "EventSecond"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\ProfilerDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "QUICKPLAY",
  "name": "Hypixel Quickplay",
  "category": "misc",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Hypixel quick-play GUI: game list from hypixel/quickplay.json, favourites and per-entry keybinds, opens the screen and sends the command.",
  "hooks": [],
  "our_status": "registry row-only (quickplay)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\quickplay\\Quickplay.java",
  "tag": "LOCAL"
 },
 {
  "id": "RADIO",
  "name": "Radio",
  "category": "misc",
  "enabled_default": true,
  "options": 17,
  "behaviour": "Lunar radio HUD: station list, play/pause, skip, mute, volume, cover art, progress bar and keybinds; textures from lunar/icons, websocket-ready and marker-input events. 28 options.",
  "hooks": [
   "EventMarkerInput",
   "EventRenderHudBase",
   "EventTick",
   "EventWebSocketReady",
   "HUD element in the HUD registry"
  ],
  "our_status": "registry row-only (radio)",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\radio\\Radio.java",
  "tag": "LOCAL"
 },
 {
  "id": "RAYCAST_DEBUG",
  "name": "RaycastDebug",
  "category": "misc",
  "enabled_default": null,
  "options": 12,
  "behaviour": "Raycast visualiser: casts the view ray each tick in block/entity/all modes, draws the ray, hit box and text, with hit-yourself, accurate mode, entity-without-bbox and always-show options.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\RaycastDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "REPLAYMOD",
  "name": "ReplayMod",
  "category": "misc",
  "enabled_default": true,
  "options": 25,
  "behaviour": "ReplayMod integration: Lunar UI skin, start/stop and pause keybinds, post-processing, server IP display, camera settings and auto-sync.",
  "hooks": [],
  "our_status": "registry row-only (replaymod)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\replaymod\\ReplayMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "REPLAYMOD_RECORDING_INDICATOR_CHILD",
  "name": "Recording Indicator",
  "category": "misc",
  "enabled_default": null,
  "options": 1,
  "behaviour": "HUD indicator for the ReplayMod recording/paused state using replaymod lang keys, text shadow; renders on EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (replay-indicator #69); registry none",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\replaymod\\ReplayModRecordingIndicator.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND",
  "name": "Rewind",
  "category": "misc",
  "enabled_default": null,
  "options": 13,
  "behaviour": "Lunar Rewind recording: record/pause/marker keybinds, auto-record on connect, cross-server recording, backup, shadow rewind, mic and system-audio options, HUD popups and marker titles.",
  "hooks": [
   "EventClientTick",
   "EventEverySecond",
   "EventRenderHudLegacy",
   "EventRunDirectory"
  ],
  "our_status": "registry row-only (rewind)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\Rewind.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND",
  "name": "Rewind",
  "category": "misc",
  "enabled_default": null,
  "options": 13,
  "behaviour": "Same Rewind recording feature (duplicate deobf class): record/pause/marker keybinds, auto-record, cross-server, backup, shadow, mic/system audio, popups.",
  "hooks": [
   "EventClientShutdown",
   "EventDisconnect",
   "EventGameDirectory",
   "EventRenderBossBar",
   "EventRenderContainerSlot",
   "EventRenderContainerSlotPost",
   "EventRenderHud",
   "EventSecond",
   "EventServerPing",
   "EventTick"
  ],
  "our_status": "registry row-only (rewind)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_HANDLERS",
  "name": "RewindAudioManager",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Rewind audio handler: reloads and cleans up the audio capture used by Rewind recordings.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindAudioManager.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_HANDLERS",
  "name": "RewindHandlers",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Rewind playback handler: drives the rewind frame/tick/update loop, render tick, providers for packets, chunks, chat and player input; connects to the local rewind server.",
  "hooks": [
   "EventRenderTick",
   "EventRenderTickEnd",
   "EventRenderTickStart",
   "EventRewindFrame",
   "EventRewindTick",
   "EventRewindUpdate",
   "EventTick"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindHandlers.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_HANDLERS",
  "name": "RewindHandlers2",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Rewind handler registration stub (reload/cleanup of the Rewind handler set).",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindHandlers2.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_HANDLERS",
  "name": "RewindHandlers4",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Rewind render/export queue: renders frames from render_queue.json, writes .pcm audio and runs FFmpeg to encode the video, then opens the result in the file explorer.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindHandlers4.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_HANDLERS",
  "name": "RewindHandlers5",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Rewind recorder variant: captures block break/pick, cursor, mouse wheel, use-item/block and world-effect events per tick; saves and resumes recordings, shadow rewind.",
  "hooks": [
   "EventBlockBreakingProgress",
   "EventBlockPick",
   "EventClientTick",
   "EventCursorPosition",
   "EventMouseWheelLegacy",
   "EventUseItemLegacy",
   "EventUseItemOnBlockLegacy",
   "EventWorldEffectRecord"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindHandlers5.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_HANDLERS",
  "name": "RewindRecorder",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Rewind recorder: records packets and input (block break, drop, key, mouse position/wheel, packet, teleport, container slot, resource pack, screen open, use item) into the rewind format; saves the last N seconds.",
  "hooks": [
   "EventBlockBreakProgress",
   "EventDisconnect",
   "EventDropItem",
   "EventKeyInput",
   "EventMarkerInput",
   "EventMousePosition",
   "EventMouseWheel",
   "EventPacket",
   "EventPickBlock",
   "EventPreAttackEntity",
   "EventRenderContainerSlot",
   "EventRenderContainerSlotPre",
   "EventResourcePackUpdate",
   "EventScreenChange",
   "EventScreenOpen",
   "EventServerResourcePackRemove",
   "EventServerResourcePackUpdate",
   "EventTeleportBase",
   "EventTeleportPost",
   "EventTick",
   "EventUseItem",
   "EventUseItemOnBlock",
   "EventWorldEffect"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindRecorder.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_HANDLERS",
  "name": "RewindRenderQueue",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Rewind render queue (same body as RewindHandlers4): frame rendering from the queue JSON, .pcm audio, FFmpeg encode and open.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindRenderQueue.java",
  "tag": "LOCAL"
 },
 {
  "id": "REWIND_RECORDING_INDICATOR_CHILD",
  "name": "Recording HUD",
  "category": "misc",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Rewind HUD: record/pause/marker/play/stop/shadow icons, interaction on the pause screen, show-shadow-recording; marker input and HUD render events.",
  "hooks": [
   "EventMarkerInput",
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\rewind\\RewindRecordingIndicator.java",
  "tag": "LOCAL"
 },
 {
  "id": "SCREENSHOT",
  "name": "Screenshot Uploader",
  "category": "misc",
  "enabled_default": null,
  "options": 7,
  "behaviour": "Screenshot uploader: keybind, mouse or /lc_upload_screenshot triggers, upload/copy/tweet/delete options, privacy and world-details settings, sends the matching command per choice.",
  "hooks": [
   "EventCommand",
   "EventKeybind",
   "EventMouseButton"
  ],
  "our_status": "registry row-only (screenshot)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\screenshot\\Screenshot.java",
  "tag": "LOCAL"
 },
 {
  "id": "SERVER_COMMAND_CONFIG",
  "name": "Server Command Config",
  "category": "misc",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Server-side command configuration stub; no options, no events, no render.",
  "hooks": [],
  "our_status": "registry row-only (servercommandconfig)",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\servercommandconfig\\ServerCommandConfig.java",
  "tag": "LOCAL"
 },
 {
  "id": "SETTINGS_OVERRIDE_DEBUG",
  "name": "SettingsOverrideDebug",
  "category": "misc",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Debug overrides for mod and option values applied on options reload and server change.",
  "hooks": [
   "EventOptionsReload",
   "EventOptionsReloadBase",
   "EventServerChange"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\SettingsOverrideDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "SHADER_DEBUG_MOD",
  "name": "Shader Debug Mod",
  "category": "misc",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Shader debugging: reload the worn shader cloak, open the shader-cloak editor, screenshot the texture, load dev shaders/cloaks with chat feedback.",
  "hooks": [
   "EventRenderTick",
   "EventRenderTickStart",
   "EventTick"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\ShaderDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "SOUND_CHANGER",
  "name": "Better Sounds",
  "category": "misc",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Custom sound replacement: maps registered sounds to user files from sound_settings.txt and reloads on options reload.",
  "hooks": [
   "EventOptionsReload",
   "EventOptionsReloadBase"
  ],
  "our_status": "registry row-only (soundchanger)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\soundchanger\\SoundChanger.java",
  "tag": "LOCAL"
 },
 {
  "id": "TICK_DEBUG",
  "name": "Tick Debug",
  "category": "misc",
  "enabled_default": false,
  "options": 0,
  "behaviour": "HUD line with the tick counter.",
  "hooks": [
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\TickDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "TRANSFORMATION_DEBUG",
  "name": "TransformationDebug",
  "category": "misc",
  "enabled_default": null,
  "options": 9,
  "behaviour": "Debug sliders for x/y/z rotation and translation with reset rotate/translate/all actions.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\TransformationDebug.java",
  "tag": "LOCAL"
 },
 {
  "id": "TURBO_GROUP_REBUILDS_CHILD_HUD_MOD",
  "name": "TurboGroupRebuilds",
  "category": "misc",
  "enabled_default": false,
  "options": 3,
  "behaviour": "HUD line with group rebuilds per frame, average seconds and sample count; refreshes on tick/second.",
  "hooks": [
   "EventSecond",
   "EventTick",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\TurboGroupRebuilds.java",
  "tag": "LOCAL"
 },
 {
  "id": "TURBO_RENDERING_DEBUG_MOD",
  "name": "TurboRenderingDebugMod",
  "category": "misc",
  "enabled_default": false,
  "options": 4,
  "behaviour": "Turbo-rendering debug: entity and block-entity toggles, entity dump (all/closest), and per-child HUD toggles generated from MOD_ID prefixes.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\misc\\debug\\TurboRenderingDebugMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "FREELOOK",
  "name": "Freelook",
  "category": "movement",
  "enabled_default": null,
  "options": 6,
  "behaviour": "Free camera look: while held or toggled, mouse movement rotates a free yaw/pitch camera without moving the player, switches to third person with optional smooth camera, invert yaw/pitch; restores perspective on release. Hooks mouse-move, perspective, screen-init and overlay render.",
  "hooks": [
   "EventMouseMove",
   "EventPerspectiveChange",
   "EventRenderScreenOverlay",
   "EventScreenInitPost"
  ],
  "our_status": "registry row-only (freelook)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\movement\\freelook\\Freelook.java",
  "tag": "LOCAL"
 },
 {
  "id": "MOMENTUM",
  "name": "Momentum",
  "category": "movement",
  "enabled_default": false,
  "options": 4,
  "behaviour": "HUD line with player speed in m/s from position deltas (or ground speed), rounding and averaging-window options.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (velocity #16); registry row-only (momentum)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\movement\\momentum\\Momentum.java",
  "tag": "LOCAL"
 },
 {
  "id": "SNAPLOOK",
  "name": "Snaplook",
  "category": "movement",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Snaps to third person while a key is held (or toggled): third-person and forward-person keys, optional smooth camera, restores the previous perspective. No HUD element.",
  "hooks": [],
  "our_status": "registry row-only (snaplook)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\movement\\snaplook\\Snaplook.java",
  "tag": "LOCAL"
 },
 {
  "id": "TOGGLE_SNEAK",
  "name": "Toggle Sneak/Sprint",
  "category": "movement",
  "enabled_default": true,
  "options": 10,
  "behaviour": "Toggle sprint/sneak: turns held keys into toggles, keybind overrides, double-tap, fly boost amount; writes the pressed state of the vanilla key bindings. Hooks keybind, mouse, living update, screen update and tick.",
  "hooks": [
   "EventKeybind",
   "EventMouseButton",
   "EventPlayerLivingUpdate",
   "EventScreenUpdate",
   "EventTick"
  ],
  "our_status": "registry row-only (togglesneak)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\movement\\togglesneak\\ToggleSneak.java",
  "tag": "LOCAL"
 },
 {
  "id": "TOGGLE_SNEAK_HUD_CHILD",
  "name": "Toggle Sneak/Sprint HUD",
  "category": "movement",
  "enabled_default": null,
  "options": 6,
  "behaviour": "HUD text/icon for sprint, sneak, fly, riding and descending state with a speed format; icon mode and custom strings.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\movement\\togglesneak\\ToggleSneakHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "ZOOM",
  "name": "Zoom",
  "category": "movement",
  "enabled_default": null,
  "options": 8,
  "behaviour": "OptiFine-style zoom: hold or toggle a key to divide FOV, smooth zoom and variable zoom by scroll wheel, camera sensitivity, smooth camera; hooks FOV modifier pre/post, mouse wheel, screen init/open and tick.",
  "hooks": [
   "EventFovModifier",
   "EventFovModifierPost",
   "EventMouseWheel",
   "EventRenderScreenOverlay",
   "EventScreenInitPost",
   "EventScreenOpen",
   "EventTick"
  ],
  "our_status": "registry row-only (zoom)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\movement\\zoom\\Zoom.java",
  "tag": "LOCAL"
 },
 {
  "id": "HOTBAR_KEY_OVERLAY",
  "name": "Hotbar Key Overlay",
  "category": "player",
  "enabled_default": null,
  "options": 11,
  "behaviour": "Draws each hotbar slot's keybind name over the hotbar and in the inventory screen; position, colour, small/lowercase, shadow, padding, hide when selected/empty, fade options. Hooks hotbar post-render, inventory render and tick.",
  "hooks": [
   "EventRenderHotbarPost",
   "EventRenderInventoryScreen",
   "EventTick"
  ],
  "our_status": "registry row-only (hotbarkeyoverlay)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\player\\hotbarkeyoverlay\\HotbarKeyOverlay.java",
  "tag": "LOCAL"
 },
 {
  "id": "INVENTORY_MOD",
  "name": "Inventory",
  "category": "player",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Inventory tweaks: keep the cursor item, reset it only on chest screens, reset-cursor timeout; parents the inventory search child.",
  "hooks": [],
  "our_status": "HUD PARTIAL (inventory-mod #43); registry row-only (inventorymod)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\player\\inventorymod\\InventoryMods.java",
  "tag": "LOCAL"
 },
 {
  "id": "INVENTORY_SEARCH",
  "name": "Inventory Search",
  "category": "player",
  "enabled_default": null,
  "options": 10,
  "behaviour": "Search box for inventories: filters and highlights slots by name/lore, theme and position options, open keybind, reset on close, storage overlay scale; hooks key input and hologram render.",
  "hooks": [
   "EventKeyInput",
   "EventRenderHologram",
   "EventRenderHologramItem"
  ],
  "our_status": "registry row-only (inventorysearch)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\player\\inventorysearch\\InventorySearch.java",
  "tag": "LOCAL"
 },
 {
  "id": "ITEM_DROP_PROTECTION",
  "name": "Item Drop Protection",
  "category": "player",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Prevents dropping protected items and draws a protection icon/highlight in slots, hotbar and inventory; non-inventory and creative-inventory options; hooks item drop and render events.",
  "hooks": [
   "EventItemDrop",
   "EventRenderHologram",
   "EventRenderHologramText",
   "EventRenderHotbarPost",
   "EventRenderInventoryScreen",
   "EventRenderSlot"
  ],
  "our_status": "registry row-only (itemdropprotection)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\player\\itemdropprotection\\ItemDropProtection.java",
  "tag": "LOCAL"
 },
 {
  "id": "SLOT_BINDING",
  "name": "Slot Binding",
  "category": "player",
  "enabled_default": null,
  "options": 5,
  "behaviour": "Binds an item to a slot: press the bind key over a slot to link, renders a link icon on the slot; skyblock-only and lock-bound options, bindings persisted.",
  "hooks": [
   "EventKeybind",
   "EventRenderContainerSlot",
   "EventRenderContainerSlotAfterItems",
   "EventRenderSlot"
  ],
  "our_status": "registry row-only (slotbinding)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\player\\slotbinding\\SlotBinding.java",
  "tag": "LOCAL"
 },
 {
  "id": "SLOT_LOCKING",
  "name": "Slot Locking",
  "category": "player",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Locks slots so items cannot be moved or dropped: renders a padlock on locked slots and filters drop events; skyblock-only, colour option, persisted locked-slot set.",
  "hooks": [
   "EventItemDrop",
   "EventKeybind",
   "EventRenderContainerSlot",
   "EventRenderContainerSlotAfterItems",
   "EventRenderHotbarPost",
   "EventRenderInventoryScreen",
   "EventRenderSlot"
  ],
  "our_status": "registry row-only (slotlocking)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\player\\slotlocking\\SlotLocking.java",
  "tag": "LOCAL"
 },
 {
  "id": "2D_ITEMS",
  "name": "2D Items",
  "category": "render",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Renders dropped items as flat 2D sprites (or with sprites) on EventRenderEntityItem; rendering-options child set.",
  "hooks": [
   "EventRenderEntityItem"
  ],
  "our_status": "registry row-only (2ditems)",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\items2d\\Items2d.java",
  "tag": "LOCAL"
 },
 {
  "id": "3D_SKINS",
  "name": "3D Skins",
  "category": "render",
  "enabled_default": null,
  "options": 15,
  "behaviour": "Voxel 3D skin layers on the biped model: hat, jacket, sleeves, pants toggles, voxel sizes, render-distance LOD, skulls/skull-items options, show-others; hooks biped/model render events and player join/remove.",
  "hooks": [
   "EventPlayerRemove",
   "EventRenderBipedModel",
   "EventRenderModel",
   "EventServerJoin"
  ],
  "our_status": "registry row-only (3dskins)",
  "impl_class": "mixin patch",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\skins3d\\Skins3d.java",
  "tag": "LOCAL"
 },
 {
  "id": "ARMORSTATUS",
  "name": "Armor Status",
  "category": "render",
  "enabled_default": false,
  "options": 33,
  "behaviour": "Armour HUD data: item name, count, durability, damage overlay, list mode, damage display, background/border and colours; reads armour item damage/max damage each tick and feeds the armour status element.",
  "hooks": [
   "EventTick"
  ],
  "our_status": "HUD PARTIAL (armor-status #8); registry implemented (armor-status)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\armorstatus\\Armorstatus.java",
  "tag": "LOCAL"
 },
 {
  "id": "ARMORSTATUS_BARS_CHILD",
  "name": "Armor Bars",
  "category": "render",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Armour bars child: coloured bars per armour piece with smart colours, glint, low-durability indicator and threshold; reads armour material/value each client tick.",
  "hooks": [
   "EventClientTick"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\armorstatus\\ArmorstatusBars.java",
  "tag": "LOCAL"
 },
 {
  "id": "ARMORSTATUS_PROTECTION_CHILD",
  "name": "Protection",
  "category": "render",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Protection HUD child: total armour value/toughness and protection percentage from enchantments, rendered as a percentage; updates on inventory change.",
  "hooks": [
   "EventInventoryUpdate",
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\armorstatus\\ArmorstatusProtection.java",
  "tag": "LOCAL"
 },
 {
  "id": "BLOCK_OUTLINE",
  "name": "Block Outline",
  "category": "render",
  "enabled_default": null,
  "options": 21,
  "behaviour": "Custom block outline and overlay: width, mode, colour + gradient end, alpha interpolation, accurate shape, traversal speed, side hit; overlay mode/colour for the block face. Hooks outline render (modern/legacy) and tick.",
  "hooks": [
   "EventRenderBlockOutline",
   "EventRenderBlockOutlineLegacy",
   "EventRenderBlockOutlineModern",
   "EventTick"
  ],
  "our_status": "registry row-only (blockoutline)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\blockoutline\\BlockOutline.java",
  "tag": "LOCAL"
 },
 {
  "id": "CHUNK_BORDERS",
  "name": "Chunk Borders",
  "category": "render",
  "enabled_default": null,
  "options": 11,
  "behaviour": "Chunk-border grid overlay: toggles vanilla chunk borders and draws a grid with size, line thickness, colour, inner/outer corner lines and colours; keybind toggles it. Reads chunk coords and render position.",
  "hooks": [
   "EventKeybind"
  ],
  "our_status": "registry row-only (chunkborders)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\chunkborders\\ChunkBorders.java",
  "tag": "LOCAL"
 },
 {
  "id": "COLOR_SATURATION",
  "name": "Color Saturation",
  "category": "render",
  "enabled_default": null,
  "options": 5,
  "behaviour": "Post-process colour grading shader: saturation, hue, contrast, brightness and grayscale, applied by setting shader uniforms on EventPostProcess.",
  "hooks": [
   "EventPostProcess"
  ],
  "our_status": "registry row-only (colorsaturation)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\colorsaturation\\ColorSaturation.java",
  "tag": "LOCAL"
 },
 {
  "id": "CROSSHAIR",
  "name": "Crosshair",
  "category": "render",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Custom crosshair replacement: picks the crosshair style/preset, shows in F5, hides for invisible or hostile pointed entities; renders on the crosshair event. Ships with the CrosshairStyle engine.",
  "hooks": [
   "EventRenderCrosshair",
   "EventRenderHudBase"
  ],
  "our_status": "HUD PARTIAL (crosshair #37); registry row-only (crosshair)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\crosshair\\Crosshair.java",
  "tag": "LOCAL"
 },
 {
  "id": "CROSSHAIRSTYLE",
  "name": "CrosshairStyle",
  "category": "render",
  "enabled_default": null,
  "options": 24,
  "behaviour": "Crosshair style engine: mode, colour, outline and thickness, vanilla blending colour, scale, health colour shift, dynamic bow/attack scale, spectator visibility, grid size; loads presets and the banned list.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "mixin patch",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\crosshair\\CrosshairStyle.java",
  "tag": "LOCAL"
 },
 {
  "id": "CUSTOM_DROPPED_ITEMS",
  "name": "Dropped Item Size",
  "category": "render",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Per-item dropped-item scale and rotation: applies configured scale to selected items on ground-item transform/render rotation events.",
  "hooks": [
   "EventGroundItemTransform",
   "EventRenderItemRotation"
  ],
  "our_status": "registry row-only (customdroppeditems)",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\itemcustomizer\\CustomDroppedItems.java",
  "tag": "LOCAL"
 },
 {
  "id": "CUSTOM_HELD_ITEMS",
  "name": "First Person Items",
  "category": "render",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Per-item first-person held-item transforms: global and individual configs, empty arms/hands, selected items; reads the held item each render.",
  "hooks": [],
  "our_status": "registry row-only (customhelditems)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\itemcustomizer\\CustomHeldItems.java",
  "tag": "LOCAL"
 },
 {
  "id": "FOG",
  "name": "Fog Customizer",
  "category": "render",
  "enabled_default": null,
  "options": 10,
  "behaviour": "Fog customiser: densities for water, render distance, atmospheric and dimension fog; colour toggles and values per kind. Hooks fog, fog colour and fog range events.",
  "hooks": [
   "EventFog",
   "EventFogColor",
   "EventFogRange"
  ],
  "our_status": "registry row-only (fog)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\fog\\Fog.java",
  "tag": "LOCAL"
 },
 {
  "id": "FOV",
  "name": "FOV Changer",
  "category": "render",
  "enabled_default": null,
  "options": 24,
  "behaviour": "FOV changer: static FOV or dynamic modifiers for flying, potion effects, movement speed and sprinting, smooth FOV, min/max clamps and item use. Hooks FOV modifier and FOV render events.",
  "hooks": [
   "EventFovModifier",
   "EventFovRender"
  ],
  "our_status": "HUD DRAW (fov #42); registry row-only (fov)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\fov\\Fov.java",
  "tag": "LOCAL"
 },
 {
  "id": "GLINT_COLORIZER",
  "name": "Glint Colorizer",
  "category": "render",
  "enabled_default": null,
  "options": 9,
  "behaviour": "Recolours the enchantment glint: item and armour glint colours, Lunar equation vs vanilla, custom glint texture loading with alpha. Hooks EventRenderItemGlint and texture/resource events.",
  "hooks": [
   "EventAlertUpdate",
   "EventRenderItemGlint"
  ],
  "our_status": "registry row-only (glintcolorizer)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\glintcolorizer\\GlintColorizer.java",
  "tag": "LOCAL"
 },
 {
  "id": "HEIGHTLIMITPROFILE",
  "name": "HeightLimitProfile",
  "category": "render",
  "enabled_default": null,
  "options": 13,
  "behaviour": "One height-limit profile: overlay mode and colours, gradient height, top-face-only, HUD style/title, map name and limit, current height and distance to limit.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\heightlimit\\HeightLimitProfile.java",
  "tag": "LOCAL"
 },
 {
  "id": "HEIGHT_LIMIT",
  "name": "Height Limit",
  "category": "render",
  "enabled_default": null,
  "options": 17,
  "behaviour": "Height-limit overlay and HUD: draws a coloured barrier plane at the build limit, tracks chunk/block changes, auto colour by distance, alignment and title; 28 options.",
  "hooks": [
   "EventBlockModified",
   "EventChunkLifecycle",
   "EventChunkLoaded"
  ],
  "our_status": "registry row-only (heightlimit)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\heightlimit\\HeightLimit.java",
  "tag": "LOCAL"
 },
 {
  "id": "HELD_ITEM_ANIMATIONS",
  "name": "Animations",
  "category": "render",
  "enabled_default": null,
  "options": 7,
  "behaviour": "Held-item animation tweaks: swing scale, custom swing speed, ignore haste/mining fatigue, rotationless drink, cancel re-equip.",
  "hooks": [],
  "our_status": "registry row-only (helditemanimations)",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\itemcustomizer\\HeldItemAnimations.java",
  "tag": "LOCAL"
 },
 {
  "id": "HURT_CAM",
  "name": "Hurt Cam",
  "category": "render",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Disables or scales the hurt-camera shake/tilt (disableHurtCam, hurtShakingIntensity).",
  "hooks": [],
  "our_status": "HUD PARTIAL (hurt-cam #66); registry row-only (hurtcam)",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\hurtcam\\HurtCam.java",
  "tag": "LOCAL"
 },
 {
  "id": "ITEM_CUSTOMIZER",
  "name": "Item Customizer",
  "category": "render",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Parent for item visual children (Animations, UHC overlay, item size/resizer/scale, held item, overlay, item model, view model).",
  "hooks": [],
  "our_status": "registry row-only (itemcustomizer)",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\itemcustomizer\\ItemCustomizer.java",
  "tag": "LOCAL"
 },
 {
  "id": "ITEM_PHYSICS",
  "name": "Item Physics",
  "category": "render",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Dropped items get physical rotation and bobbing: tracks item entities, rotation speed, ground contact, and renders them rotated by motion and grounded state. Hooks dropped-item, item-clump, rotation and tick events.",
  "hooks": [
   "EventRenderDroppedItem",
   "EventRenderItemClump",
   "EventRenderItemRotation",
   "EventTick"
  ],
  "our_status": "HUD PARTIAL (item-physics #38); registry row-only (itemphysics)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\itemphysics\\ItemPhysics.java",
  "tag": "LOCAL"
 },
 {
  "id": "LIGHTING",
  "name": "Lighting",
  "category": "render",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Full-bright gamma override: boosts brightness, toggle keybind, confirmation/warning screens, auto-disable in world. Hooks tick and reads the game settings.",
  "hooks": [
   "EventTick"
  ],
  "our_status": "registry row-only (lighting)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\lighting\\Lighting.java",
  "tag": "LOCAL"
 },
 {
  "id": "LIGHT_OVERLAY",
  "name": "Light Overlay",
  "category": "render",
  "enabled_default": null,
  "options": 15,
  "behaviour": "Spawnable-light overlay: scans chunks around the player for blocks where monsters can spawn, draws an X with the light value, threshold/mode/culling options, async executor, refreshes on block/time changes.",
  "hooks": [
   "EventClientTick",
   "EventWorldTimeUpdate"
  ],
  "our_status": "registry row-only (lightoverlay)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\lightoverlay\\LightOverlay.java",
  "tag": "LOCAL"
 },
 {
  "id": "MARKERS",
  "name": "Markers",
  "category": "render",
  "enabled_default": null,
  "options": 26,
  "behaviour": "Waypoint/marker system: add and remove markers with keybinds and middle-click, chat/ding notification, team/party/friend/scoreboard marker sources, visible duration, scale, animation, owner/description/coords/distance display and per-world persistence.",
  "hooks": [
   "EventClientTick",
   "EventMouseButtonLegacy",
   "EventWorldChanged",
   "EventWorldLifecycle"
  ],
  "our_status": "HUD PARTIAL (markers #49); registry row-only (markers)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\markers\\Markers.java",
  "tag": "LOCAL"
 },
 {
  "id": "MENU_BLUR",
  "name": "Menu Blur",
  "category": "render",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Blurs the world behind screens (Lunar, inventory, pause) with an animated blur strength and shader uniforms; reacts to screen changes and post-process.",
  "hooks": [
   "EventPostProcess",
   "EventScreenChange"
  ],
  "our_status": "registry row-only (menublur)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\menublur\\MenuBlur.java",
  "tag": "LOCAL"
 },
 {
  "id": "MINIMAP",
  "name": "Minimap",
  "category": "render",
  "enabled_default": false,
  "options": 29,
  "behaviour": "Minimap HUD: renders the loaded chunks top-down with the player marker, zoom, shape, rotate-with-player, border, compass and biome colours; chunk/world events maintain the map, plus save-as-picture and an open-folder action.",
  "hooks": [
   "EventBlockModified",
   "EventChunkLifecycle",
   "EventChunkLoaded",
   "EventChunkUnloaded",
   "EventClientTick",
   "EventRenderTickFinish",
   "EventRenderTickPhase",
   "EventRunDirectory",
   "EventWorldChanged",
   "EventWorldLifecycle",
   "EventWorldLoaded",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (minimap #51); registry row-only (minimap)",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\minimap\\Minimap.java",
  "tag": "LOCAL"
 },
 {
  "id": "MINIMAP",
  "name": "Minimap",
  "category": "render",
  "enabled_default": false,
  "options": 29,
  "behaviour": "Same minimap HUD as Minimap (duplicate deobf class): chunk map, player marker, zoom/shape/rotation, border, compass, biome colours, maintained from chunk/world events.",
  "hooks": [
   "EventBlockChange",
   "EventChunk",
   "EventChunkLoad",
   "EventChunkUnload",
   "EventDisconnect",
   "EventGameDirectory",
   "EventRenderHudBase",
   "EventRenderTick",
   "EventRenderTickEnd",
   "EventServerJoin",
   "EventTick",
   "EventWorld",
   "EventWorldChange",
   "EventWorldLoad",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (minimap #51); registry row-only (minimap)",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\minimap\\MinimapMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "MOB_SIZE",
  "name": "Mob Size",
  "category": "render",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Per-entity-type scale for mobs and players: player/other-player size, NPC change, skyblock-only, one option per entity type; hooks entity scale and adjusts nametag height.",
  "hooks": [
   "EventEntityScale",
   "EventLivingEntityBase",
   "EventRenderNameTag"
  ],
  "our_status": "registry row-only (mobsize)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\mobsize\\MobSize.java",
  "tag": "LOCAL"
 },
 {
  "id": "MOTION_BLUR",
  "name": "Motion Blur",
  "category": "render",
  "enabled_default": null,
  "options": 2,
  "behaviour": "Post-process motion blur: accumulates the previous frame into the current one with configurable amount and type via framebuffers and shader uniforms.",
  "hooks": [
   "EventPostProcess"
  ],
  "our_status": "registry row-only (motionblur)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\motionblur\\MotionBlur.java",
  "tag": "LOCAL"
 },
 {
  "id": "NAMETAG",
  "name": "Nametags",
  "category": "render",
  "enabled_default": null,
  "options": 10,
  "behaviour": "Nametag customiser: background opacity, shadow, toggle keybinds for all/player nametags, hide in F1 or F5 passengers, own-name colour and replacement pattern. Hooks name tag render and label lines.",
  "hooks": [
   "EventDisconnect",
   "EventRenderEntityLabel",
   "EventRenderEntityLabelLines",
   "EventRenderNameTag"
  ],
  "our_status": "HUD PARTIAL (nametag #45); registry row-only (nametag)",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\nametag\\Nametag.java",
  "tag": "LOCAL"
 },
 {
  "id": "NICK_HIDER",
  "name": "Nick Hider",
  "category": "render",
  "enabled_default": null,
  "options": 11,
  "behaviour": "Hides your real name and skin (and optionally others'): nickname with custom prefix/suffix, hidden lobby id, own/other skins as Steve/Alex or real skin; hooks chat, player list, join-world and server ping.",
  "hooks": [
   "EventChatMessage",
   "EventPlayerJoinWorld",
   "EventPlayerListAdd",
   "EventPlayerListEntry",
   "EventServerPing"
  ],
  "our_status": "registry row-only (nickhider)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\nickhider\\NickHider.java",
  "tag": "LOCAL"
 },
 {
  "id": "ONE_SEVEN_ANIMATIONS_LEGACY",
  "name": "Animations",
  "category": "render",
  "enabled_default": null,
  "options": 1,
  "behaviour": "1.7 animations, legacy mode: health-bar animation, glint animation, hurt camera shake, sneak animation with eye height and speed. Hooks eye height, glint and tick.",
  "hooks": [
   "EventEyeHeight",
   "EventRenderItemGlint",
   "EventTick"
  ],
  "our_status": "missing",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\onesevenvisuals\\OneSevenAnimationsLegacy.java",
  "tag": "LOCAL"
 },
 {
  "id": "ONE_SEVEN_ANIMATIONS_MODERN",
  "name": "Animations",
  "category": "render",
  "enabled_default": null,
  "options": 1,
  "behaviour": "1.7 animations, modern mode: health animation, glint animation, hurt camera shake, sneak animation with eye height/speed. Hooks the same events.",
  "hooks": [
   "EventEyeHeight",
   "EventRenderItemGlint",
   "EventTick"
  ],
  "our_status": "missing",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\onesevenvisuals\\OneSevenAnimationsModern.java",
  "tag": "LOCAL"
 },
 {
  "id": "ONE_SEVEN_ITEMS_LEGACY",
  "name": "Items",
  "category": "render",
  "enabled_default": null,
  "options": 0,
  "behaviour": "1.7 item rendering, legacy: first/third-person item transforms, block-hit swing animation, per-item toggles (carpet, fishing rod, sword, potions, food, bow) and swing progress. Hooks client tick and the item render path.",
  "hooks": [
   "EventClientTick"
  ],
  "our_status": "missing",
  "impl_class": "mixin patch",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\onesevenvisuals\\OneSevenItemsLegacy.java",
  "tag": "LOCAL"
 },
 {
  "id": "ONE_SEVEN_ITEMS_MODERN",
  "name": "Items",
  "category": "render",
  "enabled_default": null,
  "options": 0,
  "behaviour": "1.7 item rendering, modern: per-item transforms, first-person item toggles, sword block-hit animation and splash-potion handling. Hooks tick end.",
  "hooks": [
   "EventTickEnd"
  ],
  "our_status": "missing",
  "impl_class": "mixin patch",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\onesevenvisuals\\OneSevenItemsModern.java",
  "tag": "LOCAL"
 },
 {
  "id": "ONE_SEVEN_VISUALS",
  "name": "1.7 Visuals",
  "category": "render",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Parent of the 1.7 visuals children (items/animations legacy and modern), use-item-while-digging and always-swing toggles.",
  "hooks": [],
  "our_status": "registry row-only (onesevenvisuals)",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\onesevenvisuals\\OneSevenVisuals.java",
  "tag": "LOCAL"
 },
 {
  "id": "OVERLAY_MOD",
  "name": "Overlay",
  "category": "render",
  "enabled_default": null,
  "options": 66,
  "behaviour": "Broad render overlay tweaks: clear glass/coloured glass/outline and thickness, glint mode, foliage hiding, string colour, fire and shield heights, minimal view bobbing, ground arrows, barrier outline; refreshes the chunk cache on changes.",
  "hooks": [
   "EventClientTick"
  ],
  "our_status": "registry row-only (overlaymod)",
  "impl_class": "mixin patch",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\overlay\\OverlayMod.java",
  "tag": "LOCAL"
 },
 {
  "id": "PARTICLESTYLE",
  "name": "ParticleStyle",
  "category": "render",
  "enabled_default": null,
  "options": 6,
  "behaviour": "One particle-style child: per particle type colour/scale/multiplier/hide, overlay colour and colour mode; must be created via ParticleStyle.create().",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\particlechanger\\ParticleStyle.java",
  "tag": "LOCAL"
 },
 {
  "id": "PARTICLE_CHANGER",
  "name": "Particle Changer",
  "category": "render",
  "enabled_default": null,
  "options": 12,
  "behaviour": "Parent of particle-style children: always enchanted strikes, hide first-person/block-break/all particles, apply-to-all and enable/disable buttons, blood child.",
  "hooks": [],
  "our_status": "registry row-only (particlechanger)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\particlechanger\\ParticleChanger.java",
  "tag": "LOCAL"
 },
 {
  "id": "POTION_EFFECTS",
  "name": "Potion Effects",
  "category": "render",
  "enabled_default": null,
  "options": 48,
  "behaviour": "Potion-effects HUD overhaul: minimal or vanilla mode, horizontal layout and tiles per line, spacing, names/durations/amplifiers, blinking icons, uppercase and reversed text, exclusions, show in inventory/HUD, hide modern icons.",
  "hooks": [
   "EventClientTick"
  ],
  "our_status": "HUD PARTIAL (potion-effects #9); registry implemented (potion-effects)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\potioneffects\\PotionEffects.java",
  "tag": "LOCAL"
 },
 {
  "id": "SATURATION",
  "name": "Saturation",
  "category": "render",
  "enabled_default": false,
  "options": 6,
  "behaviour": "Saturation and food overlay: draws the saturation/food overlay with inverse-colour option, held-item hunger/saturation icons, an AppleSkin-style tooltip line and a flash animation; hooks client tick.",
  "hooks": [
   "EventClientTick"
  ],
  "our_status": "HUD DRAW (saturation #10); registry implemented (saturation)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\saturation\\Saturation.java",
  "tag": "LOCAL"
 },
 {
  "id": "SATURATION_HUD_CHILD",
  "name": "Saturation HUD",
  "category": "render",
  "enabled_default": null,
  "options": 0,
  "behaviour": "HUD line with the player's food saturation level.",
  "hooks": [
   "HUD element in the HUD registry"
  ],
  "our_status": "missing",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\saturation\\SaturationHud.java",
  "tag": "LOCAL"
 },
 {
  "id": "SCROLLABLE_TOOLTIPS",
  "name": "Scrollable Tooltips",
  "category": "render",
  "enabled_default": null,
  "options": 5,
  "behaviour": "Makes item tooltips scrollable with the mouse: vertical/horizontal/scale keys, tooltip scale, start-at-top. Hooks scroll and tooltip render pre/post.",
  "hooks": [
   "EventMouseScroll",
   "EventRenderTooltip",
   "EventRenderTooltipPre"
  ],
  "our_status": "registry row-only (scrollabletooltips)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\scrollabletooltips\\ScrollableTooltips.java",
  "tag": "LOCAL"
 },
 {
  "id": "SERVER_BORDERS",
  "name": "ServerBorders",
  "category": "render",
  "enabled_default": null,
  "options": 0,
  "behaviour": "World-border style server borders: expands entity collision boxes at the border and renders the border walls, clamping motion; uses min/max build height and render distance.",
  "hooks": [
   "EventEntityCollisionBoxes"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\serverborders\\ServerBorders.java",
  "tag": "LOCAL"
 },
 {
  "id": "SERVER_CUSTOM_NAMEPLATE",
  "name": "ServerCustomNameplate",
  "category": "render",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Lets the server replace nametags: hooks EventRenderNameTag and resolves the rendered entity by unique id. No options of its own.",
  "hooks": [
   "EventRenderNameTag"
  ],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\servercustomnameplate\\ServerCustomNameplate.java",
  "tag": "LOCAL"
 },
 {
  "id": "SERVER_HOLOGRAMS",
  "name": "ServerHolograms",
  "category": "render",
  "enabled_default": null,
  "options": 0,
  "behaviour": "Server hologram renderer: draws floating text lines in the world using player view rotation and camera offsets.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\serverholograms\\ServerHolograms.java",
  "tag": "LOCAL"
 },
 {
  "id": "SHINY_POTS",
  "name": "Shiny Pots",
  "category": "render",
  "enabled_default": null,
  "options": 4,
  "behaviour": "Potion glint: coloured potions, glint behind the potion, whole-slot glint, square or bottle glint shape.",
  "hooks": [],
  "our_status": "registry row-only (shinypots)",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\shinypots\\ShinyPots.java",
  "tag": "LOCAL"
 },
 {
  "id": "SHULKER_PREVIEW",
  "name": "Shulker Preview",
  "category": "render",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Previews shulker contents inside the item tooltip (or by key): coloured preview, always-preview, cached on inventory update; hooks tooltip pre/render.",
  "hooks": [
   "EventInventoryUpdate",
   "EventRenderTooltip",
   "EventRenderTooltipPre"
  ],
  "our_status": "registry row-only (shulkerpreview)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\shulkerpreview\\ShulkerPreview.java",
  "tag": "LOCAL"
 },
 {
  "id": "STAFF_XRAY",
  "name": "XRAY",
  "category": "render",
  "enabled_default": null,
  "options": 3,
  "behaviour": "Staff X-ray: toggles an xray block list with opacity and reloads chunks on toggle; reacts to server change.",
  "hooks": [
   "EventServerChange"
  ],
  "our_status": "registry row-only (staffxray)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\staffxray\\StaffXray.java",
  "tag": "LOCAL"
 },
 {
  "id": "TIER_TAGGER",
  "name": "Tier Tagger",
  "category": "render",
  "enabled_default": null,
  "options": 29,
  "behaviour": "Tier Tagger integration: resolves player tiers asynchronously and shows them in nametag/chat with per-tier colours, game modes, suffixes, icons, retired/region flags; many display options.",
  "hooks": [],
  "our_status": "registry row-only (tiertagger)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\tiertagger\\TierTagger.java",
  "tag": "LOCAL"
 },
 {
  "id": "TIME_CHANGER",
  "name": "Time Changer",
  "category": "render",
  "enabled_default": null,
  "options": 8,
  "behaviour": "Client-side world time: set time, real time, increase/decrease, speed, time passage, per-dimension (overworld/nether/end) and horizon level/sky colour; writes world time each tick.",
  "hooks": [
   "EventFog",
   "EventFogColor",
   "EventGetHorizon",
   "EventTick",
   "EventWorld",
   "EventWorldChange",
   "EventWorldTime"
  ],
  "our_status": "registry row-only (timechanger)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\timechanger\\TimeChanger.java",
  "tag": "LOCAL"
 },
 {
  "id": "TITLES",
  "name": "Titles",
  "category": "render",
  "enabled_default": true,
  "options": 9,
  "behaviour": "Title/subtitle HUD element: renders the vanilla title and subtitle with colours, show/hide, keep centred, Minecraft GUI scale and a HUD-editor gate. Hooks EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD PARTIAL (titles #36); registry row-only (titles)",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\titles\\Titles.java",
  "tag": "LOCAL"
 },
 {
  "id": "TOTEM_ANIMATION_OVERLAY_CHILD",
  "name": "Custom Totem Animation",
  "category": "render",
  "enabled_default": false,
  "options": 6,
  "behaviour": "Custom totem-pop animation: hides the vanilla pop, custom position, locks rotation/position, duration and rotate speed, preview text. Renders as a HUD element on EventRenderHudBase.",
  "hooks": [
   "EventRenderHudBase",
   "HUD element in the HUD registry"
  ],
  "our_status": "HUD DRAW (totem-animation #58); registry none",
  "impl_class": "HUD-only",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\overlay\\OverlayTotemAnimation.java",
  "tag": "LOCAL"
 },
 {
  "id": "WAYPOINTS",
  "name": "Waypoints",
  "category": "render",
  "enabled_default": null,
  "options": 20,
  "behaviour": "Waypoint system: beams, boxes, padding, block highlight, distance labels, death waypoints with a limit, add/quick-add/toggle keybinds, icon and label scale, only-show-near, per-dimension storage; HUD render plus world highlighting.",
  "hooks": [
   "EventLocalPlayerDeath",
   "EventRenderHudBase",
   "EventRenderHudFocused",
   "EventServerJoin",
   "EventTick"
  ],
  "our_status": "registry row-only (waypoints)",
  "impl_class": "event hook",
  "effort": "L",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\waypoints\\Waypoints.java",
  "tag": "LOCAL"
 },
 {
  "id": "WEATHER_CHANGER",
  "name": "Weather Changer",
  "category": "render",
  "enabled_default": null,
  "options": 8,
  "behaviour": "Client-side weather: natural/clear/rain/snow mode, rain strength and colour, thunderstorm toggle, thunder sound, lightning frequency/radius/offset.",
  "hooks": [],
  "our_status": "HUD PARTIAL (weather-changer #40); registry row-only (weatherchanger)",
  "impl_class": "event hook",
  "effort": "S",
  "class": "com\\moonsworth\\lunar\\client\\mod\\render\\weatherchanger\\WeatherChanger.java",
  "tag": "LOCAL"
 },
 {
  "id": "hypixel-stats",
  "name": "Hypixel Stats",
  "category": "installed-only",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Tracks stats across Hypixel games and shows them (installed-catalog module). No Reversal class; behaviour inferred from name/description.",
  "hooks": [],
  "our_status": "registry row-only (hypixelstats)",
  "impl_class": "pure utility",
  "effort": "M",
  "class": "com.lunarclient.apollo.mods.impl.ModHypixelStats",
  "tag": "INFERRED"
 },
 {
  "id": "locator-bar",
  "name": "Locator Bar",
  "category": "installed-only",
  "enabled_default": null,
  "options": 24,
  "behaviour": "Locator bar: shows the direction of nearby players/entities on a bar with configurable position, size and displayed information (24 options). Ours maps to the locator-bar HUD element.",
  "hooks": [],
  "our_status": "HUD PARTIAL (locator-bar #50); registry row-only (locatorbar)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com.lunarclient.apollo.mods.impl.ModLocatorBar",
  "tag": "INFERRED"
 },
 {
  "id": "mumble-link",
  "name": "Mumble Link",
  "category": "installed-only",
  "enabled_default": null,
  "options": 1,
  "behaviour": "Positional audio: feeds player position/orientation to Mumble (mumble link) so voice chat is spatial.",
  "hooks": [],
  "our_status": "registry row-only (mumblelink)",
  "impl_class": "pure utility",
  "effort": "M",
  "class": "com.lunarclient.apollo.mods.impl.ModMumbleLink",
  "tag": "INFERRED"
 },
 {
  "id": "neu",
  "name": "NotEnoughUpdates",
  "category": "installed-only",
  "enabled_default": null,
  "options": 1,
  "behaviour": "NotEnoughUpdates integration (third-party SkyBlock mod bridge).",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "L",
  "class": "com.lunarclient.apollo.mods.impl.ModNeu",
  "tag": "INFERRED"
 },
 {
  "id": "sba",
  "name": "Skyblock Addons",
  "category": "installed-only",
  "enabled_default": null,
  "options": 90,
  "behaviour": "SkyblockAddons integration: 90 options of a third-party SkyBlock mod surfaced in Lunar's menu.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "pure utility",
  "effort": "L",
  "class": "com.lunarclient.apollo.mods.impl.ModSba",
  "tag": "INFERRED"
 },
 {
  "id": "skyblock",
  "name": "Hypixel Skyblock",
  "category": "installed-only",
  "enabled_default": null,
  "options": 80,
  "behaviour": "Hypixel SkyBlock family: 80 options of SkyBlock helpers. Ours maps to the skyblock HUD element (PARTIAL).",
  "hooks": [],
  "our_status": "HUD PARTIAL (skyblock #57); registry row-only (skyblock)",
  "impl_class": "HUD-only",
  "effort": "L",
  "class": "com.lunarclient.apollo.mods.impl.ModSkyblock",
  "tag": "INFERRED"
 },
 {
  "id": "team-view",
  "name": "Team View",
  "category": "installed-only",
  "enabled_default": null,
  "options": 5,
  "behaviour": "Team view: shows teammates on the HUD with markers, health and edge arrows. Ours draws it (team-view #39).",
  "hooks": [],
  "our_status": "HUD DRAW (team-view #39); registry row-only (teamview)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com.lunarclient.apollo.mods.impl.ModTeamView",
  "tag": "INFERRED"
 },
 {
  "id": "uhc-overlay",
  "name": "UHC Overlay",
  "category": "installed-only",
  "enabled_default": null,
  "options": 6,
  "behaviour": "UHC overlay: resizes commonly needed UHC items (golden head, healing) to make them easier to spot.",
  "hooks": [],
  "our_status": "missing",
  "impl_class": "mixin patch",
  "effort": "S",
  "class": "com.lunarclient.apollo.mods.impl.ModUhcOverlay",
  "tag": "INFERRED"
 },
 {
  "id": "view-angles",
  "name": "View Angles",
  "category": "installed-only",
  "enabled_default": null,
  "options": 29,
  "behaviour": "View angles HUD: yaw/pitch with optional flight targets, speed and altitude (29 options).",
  "hooks": [],
  "our_status": "registry row-only (viewangles)",
  "impl_class": "HUD-only",
  "effort": "M",
  "class": "com.lunarclient.apollo.mods.impl.ModViewAngles",
  "tag": "INFERRED"
 },
 {
  "id": "worldedit-cui",
  "name": "WorldEdit CUI",
  "category": "installed-only",
  "enabled_default": null,
  "options": 4,
  "behaviour": "WorldEdit CUI: renders the WorldEdit selection region in-game (4 options).",
  "hooks": [],
  "our_status": "registry row-only (worldeditcui)",
  "impl_class": "event hook",
  "effort": "M",
  "class": "com.lunarclient.apollo.mods.impl.ModWorldeditCui",
  "tag": "INFERRED"
 }
]
```
