# 46 - Lunar gap register: everything Lunar has that we do not

Consolidated from every `research/*.md` dossier (00-44, 05 and 23 absent), the data indexes under
`research/09|16|17|19|28|apollo|mcp/`, `ROADMAP.md` M5 and `ARCHITECT-CHECK.md` §11.
Status was checked against the tree (ROADMAP counts plus grep of `crates/` and `java/ojbs-helper/`):
`done` = verified present, `partial` = some path exists, `none` = no implementation found.

Tags: `[LOCAL]` = verified on this machine or in this repo; `[INFERRED]` = estimated from the dossier.
All effort values are `[INFERRED]` estimates unless the source names a day count. `blocked by` names the one
thing that stops the row; `none` means it can start today.

Area index: render, UI, cosmetics, emotes, Apollo, network, HUD, menu, performance, launcher, tooling.

---

## render (in-world 3D, 2D overlay, cosmetics drawing)

Lunar runs a dedicated pass per Apollo module: billboards (hologram, marker, nametag), stencil outlines (glow),
model masks (limb, colored fire), beams/walls (beam, border) and entity-attached cosmetic parts driven by live
`ModelRenderer` matrices. We have the frame breakpoint, an in-game 2D HUD, waypoint beam/box/label, beam and
border walls, cloak/wing quads and cooldown/notification/title/team text. What is missing is the entity-level
hook, the billboard family, the outline/mask passes and bone-space transforms. Single next step: arm a
per-entity breakpoint on `biu.a(pk,DDDFFZ)Z` and prove one billboard before writing any module renderer.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| render | Per-entity 3D hook (`biu.a`/`bln.a`/`biv.a`) | 02 §4.2, 25 §4-5 | none [LOCAL] | M | no method-body transform writer | per-entity breakpoint first; read entity/x/y/z/yaw locals, draw one test box |
| render | Hologram billboard text | 14 §1, 34 #1 | none [LOCAL] | S | hologram codec | decode `DisplayHologramMessage`; draw lines at `y+1+i*0.25`, scale 0.0266667 |
| render | Marker billboard + style | 14 §3, 34 #3 | none [LOCAL] | M | marker codec | MVP icon quad + owner/distance, 325-block cull, 12-entry cap |
| render | Nametag override | 14 §1, 34 #2 | none [LOCAL] | M | nametag codec | uuid->lines map; replace vanilla nametag lines |
| render | Glow entity outline | 14 §3, 34 #9 | none [LOCAL] | L | glow codec; stencil vs shader path unknown | stencil-based player outline from uuid->color |
| render | Limb / body-part hide masks | 14 §1, 34 #9 | none [LOCAL] | M | limb codec | apply mask in the model render event |
| render | Colored fire + entity overrides (rainbow sheep, flip) | 14 §1, 34 #10 | none [LOCAL] | M | codec | uuid->color; entity-id sets at entity hook |
| render | Height-limit world plane + HUD box | 14 §3, 34 #8 | none [LOCAL] | S | heightlimit codec | HUD text line first, then flat tinted quad at `y=limit` |
| render | TNT countdown billboard | 14 §3, 34 #7 | none [LOCAL] | S | tntcountdown codec | fuse text above entity, scale 0.5, clamp 0..80 |
| render | Vignette overlay | 14 §1, 34 #12 | none [LOCAL] | S | vignette codec | fullscreen textured quad at `opacity` |
| render | Inventory / chat buttons | 14 §1, 34 #11 | none [LOCAL] | M | chat + inventory codecs | 24 px button map around the 176x166 inventory |
| render | Cooldown HUD ring + icon | 14 §2 | partial [LOCAL] (`drawCooldowns` text) | S | icon atlas | draw `Icon` + radial arc from `style` colours |
| render | Notification toast card | 14 §2 | partial [LOCAL] (`setNotification`/`drawNotifications`) | S | original art for icon chips | add fade/slide and icon slot |
| render | Title/subtitle render | 14 §2 | done [LOCAL] (`setTitle`/`drawTitle`) | S | none | honour `interpolation_scale`/`rate` |
| render | Team HUD list + world markers | 14 §2, 34 #4 | partial [LOCAL] (`setTeamMembers` names only) | M | none | rows with prefix, distance, health colour; marker pass |
| render | Bone-space cosmetic anchor | 20 §6, 38 §7 | partial [LOCAL] (`anchor_y()` constants) | M | entity hook | copy per-part `ModelRenderer` pivot/rotation instead of fixed heights |
| render | Cloth cloak simulation | 20 §5.1, 38 §3 | none [LOCAL] | L | solver spec (5x8 grid, damping, wind) | port grid solver into `render_scene` |
| render | Skinning (`vw` weights) | 38 §2.2 | none [LOCAL] | L | none | parse weights; 4-influence CPU skinning |
| render | Animation chain / state machines / easing | 38 §7 | partial [LOCAL] (`evaluate_pose`, single/simple state) | M | none | read keyframe map form + 33 easing types + transitions |
| render | Shader cloak / render types | 38 §5 | none [LOCAL] | M | Lunar shader contract (reference only) | own shader pass; translucent/outline selection |
| render | In-game chat tabs / buttons / popup | 14 §1, 29 §6 | none [LOCAL] | L | chat codec | tab strip + filters after the mod menu |

## UI (in-game screens, widgets, launcher chrome)

Lunar's menu is a dense card/option surface: card grid with compact mode, drag reorder, favourites, category
chips, 2-column option rows, HSV colour picker, multi-value sliders, modifier-aware key capture, an 8-profile
rail and coalesced locked saves. We have a working `OjbsScreen` shell (HUD/Mods/Cosmetics/Emotes/Apollo/Settings
tabs, option rows, 3 sort modes, key capture) and a Win32 launcher. Missing: the card grid, the rich widgets and
the profile rail. Single next step: the colour picker, because 267 of Lunar's 1,312 documented options are
colours and it unblocks the rest of the option surface.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| UI | Mod card grid + compact mode toggle | 42 §6 #1 | none [LOCAL] (single-column rows) | M | none | 3-column 115x112 cards, 115x22 compact rows |
| UI | Drag-to-reorder writing `panelIndex` | 42 §6 #2 | partial [LOCAL] (editor renumbers; no card drag) | M | none | drag with 350 ms settle, persist dense index |
| UI | Persisted favourites as sort key | 42 §6 | none [LOCAL] | S | none | `favorite` in per-mod file; pin in 2 sort modes |
| UI | Category chips (`all/new/hud/server/mechanic/dev`) | 42 §6 #3 | none [LOCAL] | S | none | derive from category enum |
| UI | 2-column option layout + per-option reset/search | 42 §6 #4 | none [LOCAL] | M | none | half-width rule, 15 px indent, row reset on hover |
| UI | Multi-value slider (Shift precision, notches, smoothing, text entry) | 42 §6 #5 | none [LOCAL] | M | none | one slider widget with editable value |
| UI | HSV colour picker widget | 42 §6 #6 | none [LOCAL] | M | original art (SV square, hue/alpha bars) | popover 120x84 with hex + swatches |
| UI | Multi-modifier keybind capture + clash chip | 42 §6 #7 | partial [LOCAL] (capture chip) | S | none | ctrl/shift/alt + F-key modifiers, red chip on clash |
| UI | Profile rail (create/switch/import, cap 8, clone-on-create) | 42 §6 #8, 35 #10 | none [LOCAL] (profile name text only) | M | none | `profiles.json` index + per-profile config dirs |
| UI | Save-on-change coalescing + file lock + per-mod mirror | 42 §6 #9 | partial [LOCAL] (250 ms debounce, atomic rename) | S | none | one-in-flight save, `.settings.lock`, per-mod files |
| UI | Apollo override chip on the mod card | 42 §6 #10 | none [LOCAL] | S | override model | enum SERVER/CLIENT_* on the card |
| UI | Shared tooltip primitive | 42 §6 | none [LOCAL] | S | none | 150 px wrap, 4 px radius, 8 px pitch |
| UI | Settings three-scope screen (General/Performance/Controls + rail) | 35 §6 #1-4 | partial [LOCAL] (Settings tab exists) | M | none | left category rail, collapsible headers |
| UI | Toggle geometry 40x20 + on/off colours | 35 #5 | none [LOCAL] | S | none | replace 12x6 track widget |
| UI | Slider debounce ~30 ms + min/max labels | 35 #7 | none [LOCAL] | S | none | write after 30 ms idle |
| UI | Advanced-only options behind a shield toggle | 35 #8 | none [LOCAL] | S | none | 18x18 shield in the header |
| UI | In-game HUD editor (drag, snap, undo 50, handles) | 12 §6, 27 #8-10 | partial [LOCAL] (external `ojbs-hud` editor, undo 32) | M | none | port editor into `OjbsScreen`; raise undo to 50 with burst coalescing |
| UI | Menu animations (fade/scale in, 1000 ms) | 08 §5.2 | none [LOCAL] | S | none | one animation helper for all screens |
| UI | Chat emoji provider + shortcode map | 16 §2.1, 29 #3 | none [LOCAL] | M | own glyph sheets | 16x16 grid provider, PUA base `U+E000`, shortcode regex |
| UI | Main menu shell | 30 §5.3 | none [LOCAL] | L | hook names for `GuiMainMenu` | `OjbsMainMenu extends axu`, three-region layout |
| UI | Pause menu blur + extra buttons | 30 #10 | none [LOCAL] | M | none | inject into `GuiIngameMenu` |

## cosmetics

Lunar ships 5,866 catalogue entries, a slot/compat model, GeckoLib models, flat cloaks/wings, bodywear OBJ,
pets/companions, morphs and shader cloaks, with a turntable preview locker. We have the public appearance
metadata client, the catalogue parser, WebP decoding (266/266 cosmetics textures verified) and GeckoLib posing
with a rigid in-world quad pass. Missing: the preview, compat engine, outfits, pet queries and every original
asset. Single next step: wire the already-parsed GeckoLib quads into the in-world pass, since that is the
renderer path most cosmetic slots share.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| cosmetics | Appearance HTTP fetch/cache (60 s, 429 backoff) | 01 §2.1 | done [LOCAL] (ROADMAP M3) | S | none | keep; add badge/rank display |
| cosmetics | Local catalogue parser (5,866 entries) | 08 §3.1 | done [LOCAL] (`ojbs-cosmetics::catalog`) | S | none | expose slot/compat fields to UI |
| cosmetics | WebP VP8L/VP8 + `.mcmeta` strip decode | 06 §1 | done [LOCAL] (`ojbs-render/src/decode.rs`) | S | none | reuse for sprays/badges |
| cosmetics | GeckoLib pose evaluation | 10, 38 | partial [LOCAL] (`gecko.rs::evaluate_pose`) | M | none | close the 15 gaps in 38 §7 |
| cosmetics | Upload GeckoLib quads to the in-world pass | ROADMAP M3 | partial [LOCAL] (cloak/wing quads only) | M | texture upload path | draw posed model per attachment |
| cosmetics | Pet/companion query feed | 08 §3.6 | none [LOCAL] | M | expanded Molang context | add `q.is_in_gui`, movement, head rotation, velocity |
| cosmetics | Preview turntable (drag/zoom/pan) | 33 #4-5 | none [LOCAL] | M | offscreen render target | port drag model + 14-row category presets |
| cosmetics | Compat engine (slots, presets, evictions) | 33 #6 | none [LOCAL] | M | none | `compat.rs` with `equip() -> (new, evicted)` |
| cosmetics | Owned/equipped badges in the locker | 33 #3 | partial [LOCAL] (appearance fetch) | S | none | add `owned/active/seen` to `CatalogRow` |
| cosmetics | Fits / outfits CRUD | 33 #8 | none [LOCAL] | M | none | `Outfit` snapshot + select |
| cosmetics | Morphs + shader cloaks | 08 §3.6 | none [LOCAL] | L | model format | last renderer tier |
| cosmetics | Original cosmetic art set | 08 §5.4 | none [LOCAL] (placeholder set) | L | original art | see §5 below |

## emotes

Lunar has a full skeletal emote pipeline: `.bobj` clips, a playback animator with blending, prop attachment, a
radial wheel, badges and a server-brokered fan-out. We have the BOBJ parser, Bezier-aware sampling, an emote
catalogue and clip index, an emote grid/wheel drawn in `OjbsScreen`, and a Lunar-format emote table. Missing:
playback, pose application, the render hook and any sync. Single next step: build the `Playback` animator
(start/loop/blend) because both the wheel preview and the in-world render hook consume it.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| emotes | Emote wheel overlay | 08 §5.2, 22 | partial [LOCAL] (`drawEmoteWheel`) | S | original art | wire selection -> playback |
| emotes | Playback animator (start/loop/stop/one-deep blend) | 22 #6 | none [LOCAL] | M | none | `Playback { animation, started_at, duration, looping, priority }` |
| emotes | Bezier sampling | 22 #1 | partial [LOCAL] (`emote_anim` documents Bezier; `bobj::sample_actor`) | S | none | verify non-zero handles; fall back to linear |
| emotes | Per-channel tracks | 22 #2 | none [LOCAL] | S | none | filter by `GroupKind` + axis |
| emotes | Skeleton + `vw` weights parse | 22 #3 | partial [LOCAL] (keyframes parsed; `arm_bone`/`vw` skipped) | M | none | build bone parent map + vertex weights |
| emotes | Full emote metadata | 22 #4 | partial [LOCAL] (`emotes.rs`) | S | none | add morph/meshes/stop_on_move/particles/interaction |
| emotes | Clip index by action name | 22 #5 | partial [LOCAL] (`clips.rs`) | S | none | `action_for(name)` with cache |
| emotes | Pose apply + prop attachment | 22 #7 | none [LOCAL] | M | bone map | compose prop under bone world matrix, honour `show_at` |
| emotes | Render hook (hide vanilla model, draw skinned emote) | 22 #8 | none [LOCAL] | L | entity hook; skinning | reuse player skin + armor slots |
| emotes | Badge system (tab + nametag) | 22 #10 | none [LOCAL] | S | badge art | `Badge` map + `draw_badge` |
| emotes | Emote sync among ojbs users | 01 §6.4 | none [LOCAL] | L | own plugin channel/server relay | define `ojbs:emote` payload |
| emotes | Legacy `emote_broadcast` codec (probe only) | 01 §3.3 | none [LOCAL] | S | live check on old 1.8.9 | 21-byte `1A + UUID + i32` encoder behind a flag |

## Apollo

Lunar's client consumes the full 0.2.10 schema: ~239 symbols across 36 modules, applies them to live state and
renders most of them. We have the wire primitives and 11 decoded families (waypoint, beam, border, cooldown,
notification, title, team, staff mod, cosmetic, player handshake/world, configurable), state application for
beam/border/cooldown/notification/title/team/staff/cosmetic/player, a typed `apollo:json` path for a few
families, and 8/9 official fixtures byte-identical. Missing: the other module codecs, typed JSON for all of
them, the serverbound roundtrips, and a mock server to test against. Single next step: finish the codec slice
(unit 1 of 03 §5.3 is done; move through beam/border/cooldown/notification/title to the remaining modules).

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| Apollo | Codecs: hologram, marker, glow, coloredfire, entity, limb, nametag, nickhider, heightlimit, stopwatch, tntcountdown, totemcounter, serverlink, richpresence, transfer, modsetting, chat, inventory, vignette, paynow, tebex | 03 §5.3, 44 §5 | partial [LOCAL] (11 families) | L | none | one module file at a time, fixture first |
| Apollo | Typed `apollo:json` decoders for every family | 01 §1.1, 03 §5.2 | partial [LOCAL] (one `decode_json_message`) | M | codecs | mirror each proto struct with serde |
| Apollo | JSON profile encode (snake_case, defaults, type registry, reject unknown) | 37 #5 | none [LOCAL] | S | none | writer + round-trip tests |
| Apollo | Sticky per-session Binary/JSON format | 37 #4 | none [LOCAL] | S | none | track last inbound channel; switch all outbound |
| Apollo | REGISTER as reply/intersection with server list | 37 #1 | partial [LOCAL] (fixed channel list) | S | live check P0d | parse server REGISTER; send only intersection |
| Apollo | Handshake once per join generation | 37 #3 | partial [LOCAL] (sent on join) | S | live check P0e | reset the sent flag on disconnect/reconnect |
| Apollo | Plugin payload cap 32,767 | 37 #7 | none [LOCAL] | S | none | `MAX_PLUGIN_PAYLOAD` separate from WS cap |
| Apollo | `UpdatePlayerWorldMessage` into render world context | 37 #8 | partial [LOCAL] (decoded) | S | none | apply to waypoint/block filter |
| Apollo | Modstatus roundtrip responses | 03 §5.3, 44 §5 | none [LOCAL] | M | codec | respond to `ModStatusRequest`/`InstalledModsRequest` |
| Apollo | Transfer/ping roundtrip responses | 03 §5.3 | none [LOCAL] | S | codec | reply with `request_id` echo, 10 s timeout |
| Apollo | Packet-enrichment emission | 03 §5.3 | none [LOCAL] | M | option flags | send attack/chat/inventory/use-item events |
| Apollo | Apollo override mapped onto module options | 21 §4 vs 42 §5 | partial [LOCAL] (own state store only) | M | none | map option ids onto `ModuleConfig.options` per 42's finding |
| Apollo | Apollo mock server (`ojbs-apollo-mock`) | 44 §4 | none [LOCAL] | M | none | login/join/REGISTER loop, then fixture commands |
| Apollo | Enable-flag gating of display messages | 44 §6 q2 | unknown [INFERRED] | S | live check | test with mock server |
| Apollo | Chat popup response (C->S) | 03 §2.24 | none [LOCAL] | S | chat codec | send `ChatPopupResponseMessage` status |

## network

Lunar runs three transports: the Minecraft plugin channels (`lunar:apollo`, `apollo:json`, `lunarclient:pm`),
an authenticated account WebSocket (`websocket.lunarclientprod.com/game`) and HTTP APIs. We have the Apollo
channel, REGISTER, handshake and world messages, a ServerMappings parser, a server-ping model and the vanilla
brand. Missing: the account WebSocket (authenticator exchange, RPC framing, services), the legacy channel
codec, server-discovery WS and the Hypixel-safe profile. Single next step: none of the WS work is needed for
parity - do the Hypixel-safe profile locks and the legacy codec first.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| network | Account WebSocket module (`ws.rs`) | 37 #10 | none [LOCAL] | L | Lunar account JWT | plan only: URL, Handshake, RPC envelopes, heartbeat, reconnect |
| network | Authenticator RSA/AES exchange | 37 §4.2 | none [LOCAL] | L | account JWT | defer behind own-service decision |
| network | Legacy `lunarclient:pm` codec (31 ids) | 01 §3.2 | none [LOCAL] | M | schema disagreements (teammates key, border entry) | encode/decode table with lenient fields |
| network | ServerMappings launcher integration | 06 §5.5, 31 §5 | partial [LOCAL] (core parser + Servers tab) | M | none | trimmed cache TTL 24 h, logos via CDN, `inactive` filter |
| network | Server ping model (ms, bars, favicon, states) | 31 §5 #1-8 | partial [LOCAL] | S | none | signed ms (-1/-2/0), 150/300/600/1000 bars, 64x64 data-URL icon |
| network | Hypixel-safe profile locks | 06 §4.3 | none [LOCAL] | M | none | auto-disable Apollo/legacy channels, automation, ESP on `*.hypixel.net` |
| network | Brand policy (vanilla default, opt-in spoof) | 06 §4.1 | done [LOCAL] (no spoof) | S | live check P0b | capture real brand; keep spoof off by default |
| network | Player identity stack (Mojang, PlayerDB, 24 h cache, no Ashcon) | 06 §5.3-5.4 | partial [LOCAL] | S | none | one cache module shared by launcher + HUD |
| network | Server discovery WebSocket | 31 §4 | none [LOCAL] | M | endpoint schema | only if the in-game browser is built |

## HUD

Lunar's HUD framework has 10 anchors, per-element scale separate from GUI scale, text shadow/chroma options,
a cached HUD framebuffer and a full drag editor with snapping and 50-step undo. We have a 46-module registry,
the 10-anchor model imported from Lunar, an external overlay HUD with an editor, and in-game HUD text. Missing:
HUD caching, chroma, the exact Lunar geometry/alpha rules and the remaining state modules. Single next step:
the HUD framebuffer cache - it is the one performance win reachable with a breakpoint alone.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| HUD | 46-module registry | 07 | done [LOCAL] (`REGISTRY`) | S | none | extend as mods land |
| HUD | 10-anchor position model | 21 §7 #1-2 | done [LOCAL] (`ojbs-hud/src/lunar.rs`) | S | none | verify bottom-centre reach 30 / pad 2 |
| HUD | HUD caching framebuffer | 36 §7 #1 | none [LOCAL] | M | none | FBO at display res, ortho replay, blit, 50 ms throttle |
| HUD | Dirty-flag invalidation | 36 §7 #2 | none [LOCAL] | M | HUD cache | state hash -> skip redraw |
| HUD | PBO ring readback | 36 §7 #3 | none [LOCAL] | M | none | 5-deep ring, only for texture readbacks |
| HUD | Corner radius 4.0 + Lunar palette preset | 27 #1-2 | partial [LOCAL] (theme 6/7 px) | S | none | add `roundedCorners` option; preset `0x6F000000`/`0x9F000000` |
| HUD | Per-element `textShadow` | 27 #3 | partial [LOCAL] | S | none | read option; pass shadow flag |
| HUD | Chroma colour + speed (WAVE/SHIFT) | 27 #4 | none [LOCAL] | S | none | HSB hue per char, period `1e10*f` ns |
| HUD | Text alpha floor 4 | 27 #5 | none [LOCAL] | S | none | clamp in text draw |
| HUD | Element scale separate from GUI scale | 27 #6 | partial [LOCAL] (global `hud.scale`) | S | none | `option/guiScale`, divide offsets at resolve |
| HUD | Editor snap thresholds (centre 5 px, edges 2 px, drag 3 px) | 27 #8-9 | partial [LOCAL] (grid snap) | S | none | edge/centre guides, 8x8 handles, 5x5 scale handle |
| HUD | `panelIndex` dense renumber on save | 27 #10 | partial [LOCAL] (sorted, not renumbered) | S | none | renumber visible order, write non-zero only |
| HUD | Remaining state modules (staff/team lists, item counters, XP/food bars) | ROADMAP M3 | partial [LOCAL] (46-entry registry) | M | game state fields | add one module per state field |
| HUD | Shared HUD option block | 07 §5.3 | partial [LOCAL] | M | none | factor enabled/scale/background/border/text defaults |

## menu (main menu, pause, mod menu, locker, settings screens)

Lunar's in-game UI is a whole app: a themed main menu, pause menu, mod menu with a profile rail, locker
(cosmetics/emotes/outfits/sprays/nametag/skin/jams), settings with three scopes and an emote/spray wheel. We
have `OjbsScreen` with six tabs, a cosmetics text panel, an emote grid/wheel and a read-only Apollo tab.
Missing: the main menu, pause menu, locker preview/equip flows, settings scopes and waypoint manager. Single
next step: pause-menu injection, the cheapest entry point that exercises the same widget kit as the main menu.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| menu | Main menu screen | 30 | none [LOCAL] | L | `GuiMainMenu` obf name | shell + rail + centre stack + info column |
| menu | Pause menu blur + buttons | 30 #10 | none [LOCAL] | M | none | inject Mods/Settings/Server Links |
| menu | Mod menu shell | 13 | done [LOCAL] (`OjbsScreen`) | S | none | keep |
| menu | Mod menu parity (cards, widgets, rail) | 42 §6 | partial [LOCAL] | L | none | see UI rows |
| menu | Cosmetics locker (7 tabs, equip flow) | 33 | partial [LOCAL] (Cosmetics tab text) | L | original art | start with owned/equipped list + equip |
| menu | In-game settings screen | 35 | partial [LOCAL] (Settings tab) | M | none | three scopes + keybind chips |
| menu | Waypoint manager screen | 08 §5.2 | partial [LOCAL] (chat add + store) | M | none | list grouped by server/world, add/edit/delete |
| menu | Emote/spray wheel overlay | 08 §5.2 | partial [LOCAL] (emote wheel only) | M | playback; spray placement | add spray page + equip footer |

## performance

Lunar's performance stack is chunk visibility/regions, lazy chunk loading, entity and tile-entity culling,
HUD caching, batching, and OptiFine mirrors. We have none of it implemented beyond the external HUD; the agent
can do hooks today and needs transforms for the rest. Single next step: HUD caching (breakpoint-only), then
measure before touching chunk code.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| performance | HUD caching | 36 §7 #1 | none [LOCAL] | M | none | breakpoint at `avo.a(F)` entry/exit, bind/blit FBO |
| performance | Entity distance culling | 26 #7, 36 #5 | none [LOCAL] | L | transformer | cache `pk.a(DDD)Z` result per tick |
| performance | Turbo block entities | 36 #6 | none [LOCAL] | L | transformer | gated update call in `bhc.a` |
| performance | Per-mesh VBO cache | 36 #7 | none [LOCAL] | L | transformer | replace client-array draws |
| performance | VAO pool with idle retirement | 36 #8 | none [LOCAL] | M | transformer | pool + 5 s retire |
| performance | Lazy chunk loading budget | 36 #9 | none [LOCAL] | L | transformer | cap chunk dispatches per tick |
| performance | Fast Render / Render Regions mirror | 26 #1-2 | none [LOCAL] | L | OptiFine present; transformer | read `Config.isFastRender`, expose toggle |
| performance | Chunk update merge (dedupe set) | 26 #4 | none [LOCAL] | M | transformer | identity set for `chunksToUpdate` |
| performance | Particle optimisations | 26 #9 | none [LOCAL] | M | transformer | skip dead particles, cap scan |
| performance | Dynamic FPS / menu FPS limit | 26 #10 | none [LOCAL] | S | none | call `Display.sync` with focus-aware limit |
| performance | OptiFine agent compatibility | 32 §5 | partial [LOCAL] (frame identity check rejects `ave` once) | S | live debug run | compare class loaders; accept the launchwrapper `ave` |

## launcher

Lunar's launcher is an Electron app: version/profile store, account manager, Mission Control live logs, server
tiles from ServerMappings, deep links, updater with blockmap patches, tray, and a signed install tree. Our
pure-Win32 GUI has the shell, launch worker, progress, logs, accounts drawer, profiles and servers tabs. Missing:
single instance, crash handling, signing, the apply-on-exit updater, OAuth and packaging polish. Single next
step: single-instance mutex + `WM_COPYDATA`, because deep links and relaunch both depend on it.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| launcher | Win32 GUI shell + launch worker | 04 | done [LOCAL] (ROADMAP M1) | S | none | Day 5 polish only |
| launcher | Real-network refresh + GUI launch test | ROADMAP M1 | partial [LOCAL] | S | network | run against real tokens once |
| launcher | Per-profile JVM args, memory/resolution UI, version isolation | ROADMAP M1 | partial [LOCAL] | M | none | add args file + settings rows |
| launcher | Apply-on-exit updater helper | 06 §6.3 #8 | partial [LOCAL] (`updater.rs`, `packaging.rs`) | M | update manifest URL | `--apply-update <staging> --wait-pid` |
| launcher | Single instance + `WM_COPYDATA` forwarding | 06 §6.3 #4 | none [LOCAL] | S | none | `CreateMutexW("Local\\ojbs-launcher")` |
| launcher | `ojbs://play` deeplink + HKCU registration | 06 §6.3 #3 | partial [LOCAL] (`deeplink.rs`; registry write in `app.rs`) | S | none | cold-start handling + forward to running instance |
| launcher | Crash handler + minidump | 06 §6.3 #6 | none [LOCAL] | S | none | panic hook, `crash-*.log`, last 10, optional dump |
| launcher | Code signing | 06 §6.3 #5 | none [LOCAL] (local self-signed cert available) | S | OV/EV cert for public | sign with local cert for smoke; verify `/pa` |
| launcher | Portable ZIP + SHA256SUMS + manifest | 06 §6.3 #1 | partial [LOCAL] (`packaging.rs`) | S | none | `scripts/package.ps1` |
| launcher | Microsoft OAuth loopback | 04 §6, 43 #7 | none [LOCAL] | M | OAuth client id | browser + `http://localhost:<port>/callback` |
| launcher | Mirror settings to Lunar `launcher.json` | 04 §4.7 | none [LOCAL] | S | none | write with `.ojbs.bak` |
| launcher | Tray icon | 04 §2.3 | none [LOCAL] | S | none | `Shell_NotifyIconW` |
| launcher | ServerMappings server tiles | 06 §5.5 | partial [LOCAL] (Servers tab list) | M | none | tiles with logo/background/players |
| launcher | Profile store parity (SQLite-style store, per-profile JVM/env) | 43 #6 | partial [LOCAL] (read-only profile manager) | M | none | extend `gui/profiles.rs` |

## tooling (RE, mappings, transformers, test rigs)

Lunar's stack ships its own mapping data (`.kin`), a mature Ichor/Mixin transformer pipeline, and a class graph. We
have the agent with constant-pool transform rules, the class graph in `ojbs-decomp`, MCP mappings, the Apollo
fixtures and a dirty workspace test state. Missing: the `.kin` parser, Feather mappings, ASM-tree transforms,
the Apollo mock server and the quality gates. Single next step: `.kin` parsing in `ojbs-decomp` - the format is
fully specified by 19 §2 and gives accurate names for the installed build.

| area | item | source dossier | our status | effort | blocked by | next action |
|---|---|---|---|---|---|---|
| tooling | `.kin` parser in `ojbs-decomp` | 06 §3.3, 19 §2 | none [LOCAL] | M | none | port the grammar from 19 §2; join by (class, member, descriptor) |
| tooling | Feather `mergedv2` mappings under `research/` | 06 §2.5 | none [LOCAL] | S | none | vendor CC0 mapping, add SOURCES entry |
| tooling | Solstice CC0 Lunar name table | 18 §6 #1 | none [LOCAL] | S | none | copy `.mapping` files into `mappings/` table |
| tooling | Transformer ASM-tree IR | 41 §6 #1 | none [LOCAL] (constant-pool rules only) | L | none | in-memory instruction tree |
| tooling | Frame/max recomputation + StackMapTable writer | 41 #6 #2 | none [LOCAL] | L | class hierarchy resolver | `ClassWriter` round-trip with computed frames |
| tooling | Method-body editor | 41 #6 #3 | partial [LOCAL] (`MethodEdit::find`, no writer) | L | frame writer | anchored insert/remove |
| tooling | Injection-point matchers + ordinal/shift/slice | 41 #6 #4 | none [LOCAL] | M | body editor | INVOKE/FIELD/RETURN/CONSTANT matchers |
| tooling | Redirect / wrap operations | 41 #6 #5 | none [LOCAL] | M | matchers | replace call target, wrap call |
| tooling | Local/arg variable access | 41 #6 #6 | none [LOCAL] | M | body editor | read/write locals at injection |
| tooling | Staged pipeline with ordering | 41 #6 #7 | none [LOCAL] (flat registry) | S | none | named stages |
| tooling | Annotation-driven handler discovery | 41 #6 #8 | none [LOCAL] | S | staged pipeline | require/expect counts |
| tooling | Class remapping + `_v1_8` aliases | 41 #6 #9 | none [LOCAL] | M | kin/Feather tables | ASM remapper |
| tooling | Content-addressed bake cache | 41 #6 #10 | none [LOCAL] | S | none | key config hash + input hash |
| tooling | Apollo fixture round-trip tests | 03 §5.4 | partial [LOCAL] (8/9 fixtures) | S | map-order fix | fix `OverrideConfigurableSettings` entry order |
| tooling | Molang conformance corpus | 40 #5 | none [LOCAL] | S | none | port molangkit/mocha cases |
| tooling | Fuzz targets for asset parsers | 40 #8 | none [LOCAL] | M | none | `fuzz/` per parser |
| tooling | Workspace lints + `forbid(unsafe_code)` | 40 #1-3 | none [LOCAL] | S | none | `rust-toolchain.toml`, `[workspace.lints]` |
| tooling | OptiFine standalone runtime | 32 | partial [LOCAL] (launches; agent identity check fails) | S | none | debug the `IsInstanceOf` mismatch |
| tooling | Class-graph navigation (subclasses/referrers/shortest path) | 28 | done [LOCAL] (`ojbs-decomp::class_graph`) | S | none | keep; use it for hook discovery |
| tooling | Wire corpus of real captures + golden tests | 39 §6 #4 | none [LOCAL] | M | a real 1.8.9 capture | replay fixtures in `ojbs-core` protocol tests |

---

## Top 25 by value (affects real players first, then unlocks other work)

1. Apollo codecs for the remaining 20+ modules - every renderer below depends on one.
2. Per-entity 3D hook (`biu`/`bln`) - unlocks nametag, hologram, marker, limb, glow, cosmetics.
3. HSV colour picker - 267 colour options cannot be edited without it.
4. 2-column option layout + per-option reset/search - makes 1,312 options usable.
5. Mod card grid + drag reorder - the visible density difference in the menu.
6. Persisted favourites - cheap, player-facing, already designed.
7. Category chips - navigation for the full catalogue.
8. HUD caching - the only breakpoint-only performance win.
9. Apollo mock server - turns every renderer into a testable unit.
10. Typed `apollo:json` decoders - real servers use the JSON path.
11. Sticky reply channel + REGISTER intersection - protocol correctness on real servers.
12. Emote playback animator - feeds wheel preview and in-world playback.
13. Emote render hook - the actual emote feature.
14. Bone-space cosmetic anchor - fixes hats/wings following the head/arm.
15. Team HUD panel - one of the most-used PvP HUDs.
16. Cooldown ring + icon - visible on every Apollo PvP server.
17. Hologram billboard - cheapest world-space Apollo module.
18. Nametag override - staff/team servers use it constantly.
19. Marker billboard - the richest Apollo renderer.
20. Profile rail - per-server configs are how players actually play.
21. Main menu shell - first impression, and exercises the widget kit.
22. Chat tab strip + filters - the most-used social surface.
23. ServerMappings server tiles - the launcher's most-used tab.
24. Single instance + `ojbs://play` - prerequisites for every deep link.
25. Transformer ASM-tree pipeline - unlocks all chunk/entity performance work.

## Needs live check (only a running game/server settles these)

- Exact REGISTER bytes/order/separator from real Lunar 1.8.9, and whether the server list triggers Apollo (P0d).
- `PlayerHandshakeMessage.minecraftVersion.enum` string (`V1_8` vs `v1_8` vs `v1_8_9`) (P0c).
- Handshake timing: on join vs after server REGISTER (P0e).
- Actual `MC|Brand` payload on 1.8.9 (P0b) - docs say `lunarclient:<VERSION>`; OpenLunar says vanilla brand.
- `apollo:json` field-name/enum acceptance (snake_case vs camelCase, enum names vs numbers).
- Whether display messages are ignored when the module's `enable` is false.
- Cosmetic private-module gating on an approved server (`checkAuthorizedFeatures` + render filter).
- Legacy `emote_broadcast` id 26 on a current 1.8.9 Lunar build.
- Beam/border geometry (height, blend, depth), marker size/culling, hologram line spacing, nametag replace-vs-append,
  totem placement, team HUD layout, height-limit overlay form, TNT offset, cooldown arc direction, title
  queue-vs-replace, vignette resource resolution, glow/glint/limb shader-vs-fixed-pipeline.
- `CREATE_NO_WINDOW` spawn hiding the LWJGL window on Windows 11 (P6).
- OptiFine frame-hook identity failure (debug run).
- Whether Hypixel runs Apollo at all.
- Emote fan-out audience on the Lunar WebSocket (server policy).
- `for_each` semantics in molangkit (keyword declared, no implementation found).
- Server ping timeout + population string in `mc189` bytecode.
- OptiFine defaults for Fast Render / Render Regions / Smart Animations on this install.

## Needs original art (we must create these ourselves)

- In-game UI icon set (~40-60 monochrome 16/18/24/28 px: tabs, search, pencil, gear, key, reset, sort, layout,
  star, close, arrows, plus/minus, check, chevron) and the mod icons per module [17 §6].
- 9-slice panel/button/chip/slider/dropdown/scrollbar textures for dark glass and a light theme.
- Brand: logo lockups, animated 8-piece logo, splash art, panorama faces, main-menu button skin.
- Cosmetic demo set: 6 flat cloaks (one strip-animated + mcmeta), 4 wings, 2 bodywear OBJ + textures,
  3 GeckoLib-style models (static hat, animated shoulder pet, aura), 2 emotes with a prop.
- Emote/spray/badge thumbnails, wheel ring art, rarity frames, profile glyph grid, empty-state illustrations.
- Launcher hero/promo illustrations and the window icon.
- Own sound pack (click, equip, page-turn, wheel-open, spray place x4, toast chime) - not art, but original
  assets with the same rule: no Lunar OGGs.

## Cross-dossier contradictions (resolved toward the newer evidence)

| # | Older claim | Newer claim | Resolution |
|---|---|---|---|
| 1 | 21 §4: Apollo server values "persist into the profile json like anything else" | 42 §5: `StatusOptionsImpl#set` writes its own per-player map, does **not** touch `mods.json` | **42 wins.** It read `StatusOptionsImpl#set` directly and explicitly refutes 21; treat overrides as ephemeral server state plus a separate chip. |
| 2 | 03 §1.1: REGISTER payload is comma-separated (`ASSUMED`) | 01 §3.1 / 06 §4.2: NUL-separated channel list | **01/06 win** (vanilla REGISTER is NUL-separated). Live capture still needed for exact order. |
| 3 | 01 §1.2: handshake enum `v1_8_9` | 06 §3.6: Moonlight sends `v1_8`; 37 #9 marks `v1_8_9` `[INFERRED]` | **Unresolved** - P0c live check; decoder should accept all three. |
| 4 | 02 §1.11: player position is `p/q/r` | 00 §2 correction + 02 §1.11: live position is `s/t/u`, `p/q/r` is previous tick | **s/t/u wins** (self-corrected in 02). |
| 5 | 08 §1.0: "HudAnchor (11 anchors)" | 21 §7, 27 §5: 10 anchors | **10 wins** - the 08 list itself names exactly 10. |
| 6 | 06 §3.3: "310 `.kin` files" | 19 §1: 309 `.kin` + 23 class + 49 scope + 3 metadata = 384 | **19 wins** (parsed inventory). |
| 7 | 12 §4: 4 px scrollbar | 35 §7: 16 px track with a 6 px visible thumb | **35 wins** - literal CSS values, newer pass. |
| 8 | 01 §3.3: `emote_broadcast` is 21 bytes, emote id at 17..20 | 15 §8: 2019 LCEmotes plugin builds a 256-byte payload, id at `data[20]` | **Both can be true**: 01 is the schema-verified payload, 15 is one padded plugin implementation. Prefer 01 for the wire layout; probe the padding. |
| 9 | 09 §1.1: "1.8.9 is alive and default" | 15 §9-10: family `1.8` has `default:false`; subversion `1.8.9` has `default:true` | **15 wins** (refinement, not contradiction). |
| 10 | 09 §11: Apollo 1.3.0 commit `63fda2a` | 15 §10: release tag `v1.3.0` points at `d4d241d` | **15 wins** - use the tag commit. |
| 11 | 14 §1: chat module renders tabs/buttons/popups | 34 §5 note + 44 §5: 1.8.9 client has no chat tab/popup handler | **34/44 win** for tabs/popups; plain live chat lines remain plausible. |
| 12 | 01 §4.6: `sprays.json` has 5 entries (archive snapshot) | 08 §4.1: 7 entries (local install) | **Not a contradiction** - different snapshots; the full catalogue is remote in both. |

## Tally

157 rows: render 21, UI 21, cosmetics 12, emotes 12, Apollo 15, network 9, HUD 14, menu 8, performance 11,
launcher 14, tooling 20 (some rows span two dossiers; the count is by row, not by dossier).

Status mix: `done` 10, `partial` 50, `none` 96, `unknown` 1 [LOCAL]. Every dossier 00-44 is represented except
05 and 23, which do not exist in the tree (23 is the known series gap; ARCHITECT-CHECK §11.5).
