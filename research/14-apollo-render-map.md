# 14 — Apollo render map: what Lunar draws per module

Read-only research desk, 2026-12-17. Sources mined offline: `research/09-intel-sweep.md` §4, `research/09/apollo-surface.md`, vendored protos under `research/apollo/protos/lunarclient/apollo/`, `research/apollo/mod-options-full.json` (option text is Apollo docs-derived), `crates/ojbs-core/src/apollo*/` decoders (read-only), `%TEMP%\lc-lang-en\lang\lunar\en_US.json` (Lunar en_US strings), `%USERPROFILE%\.lunarclient` settings/assets. No game run, no Lunar code or art copied.

Tags: **[PROTO]** verified in the vendored `.proto`; **[DOC]** stated by Apollo/Lunar docs, mod-option text or local Lunar strings; **[INFERRED]** my inference from names/fields/options, not verified live.

Module ids: docs use `height_limit`, `colored_fire`, `server_link`, `mod_setting`, `nick_hider`, `packet_enrichment`, `pay_now`, `staff_mod`, `tnt_countdown`, `totem_counter`; proto dirs drop the underscore (`heightlimit`, `coloredfire`, …). `presence` appears as `rich_presence` in the module list **[DOC]**. `pingmarker` has protos but no public module row; treat it as a related namespace, not one of the 35 **[PROTO]**.

## Per-module table

| module | server messages (top-level) | what the client shows | where | lifetime | our target | conf |
|---|---|---|---|---|---|---|
| auto_text_hotkey | none of its own; option overrides ride `OverrideConfigurableSettingsMessage` | no visual; hotkey sends a chat command **[DOC]** | none (chat input action) | persistent while on server | envelope decoded yes; apply option map; no render | [PROTO][DOC] |
| beam | `DisplayBeaconBeamMessage`, `RemoveBeaconBeamMessage`, `ResetBeaconBeamsMessage` | world render: colored beacon beam at a block location; docs say renders through blocks **[DOC]** | world space | until remove/reset | decoded yes; applied (beam list); needs world 3D draw (helper stores beams, draws none) | [PROTO][DOC] |
| border | `DisplayBorderMessage`, `RemoveBorderMessage`, `ResetBordersMessage` | world render: colored 2D-cuboid border, entry/exit cancel, shrink/expand over `duration_ticks`; 1.7–1.12 only **[DOC]** | world space | until remove/reset | decoded yes; applied; needs world 3D (walls + edges) | [PROTO][DOC] |
| chat | `DisplayLiveChatMessageMessage`, `RemoveLiveChatMessageMessage`, `DisplayChatButtonsMessage`, `RemoveChatButtonMessage`, `ResetChatButtonsMessage`, `UpdateChatButtonMessage`, `DisplayChatTabsMessage`, `RemoveChatTabMessage`, `ResetChatTabsMessage`, `UpdateChatTabMessage`, `DisplayChatPopupMessage`, `RemoveChatPopupMessage`, `ResetChatPopupsMessage`, `ChatPopupResponseMessage` | chat: server messages by tab, tab bar, buttons above input, popup modal; caps 16 tabs, 16 patterns, 3 popup options **[PROTO comments]** | chat + chat screen | until remove/reset; popup `display_time` transient | decoded no; apply tab/message/button/popup maps; render chat pass | [PROTO] |
| colored_fire | `OverrideColoredFireMessage`, `ResetColoredFireMessage`, `ResetColoredFiresMessage` | entity fire quads recolored per player; burning overlay tint **[INFERRED]** | world space (entity) + screen overlay | until reset | decoded no; apply uuid→color; world 3D + screen tint | [PROTO] |
| combat | none of its own; `configurable` properties | no visual **[INFERRED]** | none | while on server | envelope decoded; apply flags; no render | [PROTO] |
| cooldown | `DisplayCooldownMessage`, `RemoveCooldownMessage`, `ResetCooldownsMessage` | HUD element: icon + radial cooldown arc + seconds, styled colors **[PROTO fields; DOC "integrates with Cooldown mod"]** | HUD 2D (corner/list) | countdown from `duration`, then gone; remove/reset **[INFERRED from duration]** | decoded yes; applied timed entries; needs HUD 2D | [PROTO][DOC] |
| entity | `OverrideRainbowSheepMessage`, `ResetRainbowSheepMessage`, `FlipEntityMessage`, `ResetFlipedEntityMessage` | world entity render: rainbow sheep wool, flipped entity **[PROTO names; INFERRED visuals]** | world space (entities) | until reset | decoded no; apply entity-id sets; world 3D entity hook | [PROTO] |
| glint | none of its own; `configurable` properties | recolored enchant glint on items/armor **[DOC options]** | inventory + world items | persistent | envelope decoded; apply color; needs glint-pass hook | [PROTO][DOC] |
| glow | `OverrideGlowEffectMessage`, `ResetGlowEffectMessage`, `ResetGlowEffectsMessage` | world render: colored glow/outline per player **[PROTO uuid+color; INFERRED outline]** | world space | until reset | decoded no; apply uuid→color; world 3D outline pass | [PROTO] |
| height_limit | `OverrideHeightLimitMessage`, `RemoveHeightLimitMessage`, `ResetHeightLimitsMessage` | block overlay near the limit + HUD box with limit/world name **[DOC mod description; PROTO fields]** | HUD 2D + world 3D | until remove/reset per world | decoded no; apply world→limit; HUD 2D + world 3D overlay | [PROTO][DOC] |
| hologram | `DisplayHologramMessage`, `RemoveHologramMessage`, `ResetHologramsMessage` | world render: multi-line billboard text at `Location`, through-walls/shadow/background flags **[PROTO fields]** | world space | until remove/reset | decoded no; apply id→hologram; world 3D text pass | [PROTO] |
| inventory | `DisplayInventoryButtonsMessage`, `RemoveInventoryButtonMessage`, `ResetInventoryButtonsMessage`, `UpdateInventoryButtonMessage` | screen: buttons around the player inventory, left/right box **[PROTO enums]** | inventory screen | until remove/reset | decoded no; apply buttons; inventory-screen widget | [PROTO] |
| limb | `HideArmorPiecesMessage`, `ResetArmorPiecesMessage`, `HideBodyPartMessage`, `ResetBodyPartMessage` | world entity render: hide armor pieces/body parts per player **[PROTO enums]** | world space | until reset | decoded no; apply uuid→part masks; entity-model hook | [PROTO] |
| marker | `DisplayMarkerMessage`, `RemoveMarkerMessage`, `ResetMarkersMessage` (+ flag/target/style sub-messages) | world render: billboard marker with owner, icon, flag color, distance/coords, hover animation, middle-click remove **[PROTO + DOC options]** | world space (+ HUD compass **[INFERRED]**) | `duration` if set, else until remove/reset **[PROTO]** | decoded no; apply marker map; world 3D billboard + interaction | [PROTO][DOC] |
| mod_setting | `InstalledModsRequest`, `InstalledModsResponse`, `ModStatusRequest`, `ModStatusResponse`, `ModOptionStatus`, `ModGroup`, `Mod` | no visual of its own; reads/writes mod options **[INFERRED]** | none | request/response; overrides while on server | decoded no; apply requests + overrides via `configurable`; no render | [PROTO] |
| nametag | `OverrideNametagMessage`, `ResetNametagMessage`, `ResetNametagsMessage` | world render: replaces a player's nametag lines and can force shown/hidden **[PROTO fields]** | world space above head | until reset | decoded no; apply uuid→nametag; world 3D text pass | [PROTO] |
| nick_hider | `OverrideNickHiderMessage`, `ResetNickHiderMessage` | renames yourself/others across nametag, chat, tab, skin **[INFERRED from option text]** | chat + tab + nametag | until reset | decoded no; apply nick; text substitution in all passes | [PROTO][DOC] |
| notification | `DisplayNotificationMessage`, `ResetNotificationsMessage` | screen toast upper right: icon, title, description, display time **[PROTO + DOC upper right]** | screen 2D overlay | `display_time` transient **[PROTO]** | decoded yes; applied timed queue; needs screen/HUD 2D | [PROTO][DOC] |
| pay_now | `OpenPayNowEmbeddedCheckoutMessage` | screen: embedded PayNow checkout (overlay or window per handshake support) **[PROTO + handshake enum]** | checkout screen | while checkout open | decoded no; apply open event; checkout surface | [PROTO] |
| packet_enrichment | `PlayerAttackMessage`, `PlayerChatOpenMessage`, `PlayerChatCloseMessage`, `PlayerInventoryOpenMessage`, `PlayerInventoryCloseMessage`, `PlayerUseItemMessage`, `PlayerUseItemBucketMessage` | no visual; enriches serverbound packet info **[INFERRED from module name/messages]** | none | per event | decoded no; forward events; no render | [PROTO] |
| presence | `OverrideServerRichPresenceMessage`, `ResetServerRichPresenceMessage` | no in-game visual; Discord rich presence (game/variant/state/map/team size) **[PROTO comments]** | external (Discord) | until reset | decoded no; apply presence; no in-game render | [PROTO] |
| saturation | none of its own; `configurable` properties | HUD saturation overlay + held-item hunger/saturation tooltips **[DOC options]** | HUD 2D | persistent | envelope decoded; apply; HUD 2D (saturation HUD exists) | [PROTO][DOC] |
| server_link | `OverrideServerLinkResourceMessage`, `ResetServerLinkResourceMessage`, `AddServerLinkMessage`, `RemoveServerLinkMessage`, `ResetServerLinksMessage`, `ServerLink` | screen: "Server Links…" entries in the pause menu with name + URL **[PROTO + local lang string]** | menu screen | until remove/reset | decoded no; apply link list; menu widget | [PROTO][DOC] |
| server_rule | none of its own; `configurable` properties | mix: competitive-leave warning screen, shader disable, brightness, nametag distance, chat length, anti-portal-trap, crystal optimizer **[DOC options]** | screen + render settings | while on server | envelope decoded; apply rule struct; screen popup + render settings | [PROTO][DOC] |
| staff_mod | `EnableStaffModsMessage`, `DisableStaffModsMessage` | world/movement: XRAY see-through, BHOP, NAMETAGS through walls **[DOC local lang]** | world space + movement | until disable | decoded yes; applied set; world render hooks + movement | [PROTO][DOC] |
| stopwatch | `AddStopwatchMessage`, `RemoveStopwatchMessage`, `StartStopwatchMessage`, `StopStopwatchMessage`, `ResetStopwatchMessage`, `ResetStopwatchesMessage`, `AddTimerMessage`, `RemoveTimerMessage`, `StartTimerMessage`, `StopTimerMessage`, `ResetTimerMessage`, `ResetTimersMessage` | HUD text lines at `HudPosition`, format/color per entry; timer can loop and fire a notification **[PROTO fields]** | HUD 2D | until remove/reset; timer duration/loop | decoded no; apply stopwatch/timer maps; HUD 2D | [PROTO] |
| team | `UpdateTeamMembersMessage`, `ResetTeamMembersMessage` | HUD team view list, teammate markers, minimap/direction HUD **[DOC; INFERRED marker part]** | HUD 2D + world 3D | snapshot until reset **[PROTO]** | decoded yes; applied list; HUD 2D + world marker | [PROTO][DOC] |
| tebex | `OpenTebexEmbeddedCheckoutMessage` | screen: embedded Tebex checkout with basket id + locale **[PROTO]** | checkout screen | while checkout open | decoded no; apply open; checkout surface | [PROTO] |
| title | `DisplayTitleMessage`, `ResetTitlesMessage` | screen: centered title/subtitle, scale, fade-in/display/fade-out, interpolation **[PROTO fields]** | screen 2D | transient per timings **[PROTO]** | decoded yes; applied title slots; needs screen 2D | [PROTO] |
| tnt_countdown | `SetTntCountdownMessage` | world render: fuse countdown number above a TNT entity **[DOC mod description]** | world space | per-entity fuse **(transient)** | decoded no; apply entity→fuse; world 3D text | [PROTO][DOC] |
| totem_counter | `OverrideTotemCountersMessage`, `ResetTotemCounterMessage`, `ResetTotemCountersMessage` | per-player pop count on HUD, nametag and tab list **[PROTO + DOC options `show-nametag`, `show-tab-list`]** | HUD 2D + nametag | snapshot until reset | decoded no; apply uuid→pops; HUD 2D + nametag text | [PROTO][DOC] |
| transfer | `PingRequest`, `PingResponse`, `TransferRequest`, `TransferResponse` | no continuous visual; confirmation dialog when a server requests transfer **[DOC local lang `verifyTransfersDescription`]** | screen | per request | decoded no; apply request/response; confirm screen | [PROTO][DOC] |
| vignette | `DisplayVignetteMessage`, `ResetVignetteMessage` | screen overlay: resource-location texture at `opacity` **[PROTO]** | screen 2D | until reset | decoded no; apply texture+opacity; screen 2D | [PROTO] |
| waypoint | `DisplayWaypointMessage`, `ShowWaypointMessage`, `HideWaypointMessage`, `RemoveWaypointMessage`, `ResetWaypointsMessage` | world render: beam, block highlight outline, billboard label with distance/icon/style **[PROTO + DOC mod description]** | world space | until remove/reset; hidden toggle | decoded yes; applied; needs world 3D (beam + box + label) | [PROTO][DOC] |
| cosmetic (private, separate) | `EquipNpcCosmeticsMessage`, `UnequipNpcCosmeticsMessage`, `ResetNpcCosmeticsMessage`, `StartNpcEmoteMessage`, `StopNpcEmoteMessage`, `ResetNpcEmotesMessage`, `DisplaySprayMessage`, `RemoveSprayMessage`, `ResetSpraysMessage` | world render: NPC hats/cloaks/pets/bodywear, NPC emotes, world sprays; NPC uuid LSB must be 0 **[PROTO/DOC]** | world space | until reset / spray duration | decoded yes; apply not in module state; needs world 3D cosmetic renderer | [PROTO][DOC] |

## 1. Priority table

| shippable with | modules |
|---|---|
| HUD text line only | `cooldown` (needs icon+ring, text-only first), `stopwatch`, `title` (text+timing), `notification` (text-only toast), `team` (text list), `totem_counter` (HUD variant), `height_limit` (HUD variant) |
| World 3D only | `beam`, `border`, `colored_fire`, `entity`, `glow`, `hologram`, `limb`, `nametag`, `tnt_countdown`, `waypoint` |
| Screen widgets | `chat`, `inventory`, `server_link`, `vignette`, `pay_now`, `tebex`, `transfer`, `title`, `notification` |
| Needs deeper hooks | `entity`, `limb`, `nametag`, `glow`, `glint`, `height_limit`, `marker` |

No-visual modules (no render work): `auto_text_hotkey`, `combat`, `mod_setting`, `packet_enrichment`, `presence`, `server_rule` (except its warning screen), `staff_mod` (except XRAY/NAMETAGS).

## 2. Per-render-pass inventory

### HUD 2D pass
- `cooldown`: icon quad + arc ring (start→end color) + seconds text, stacked list at the Cooldowns mod position **[INFERRED layout]**.
- `stopwatch` / timers: one formatted text line per entry at `HudPosition{x,y}` in GUI units, per-entry color.
- `notification`: stacked card, icon left, title + description right, fade/slide, upper right **[DOC position]**.
- `title` / `subtitle`: centered text, scale 0.5–1.5, alpha from fade timings.
- `height_limit` HUD: box with limit number + world display name, background quad, optional border, auto color by distance **[DOC options]**.
- `team` view: per-teammate row (name, distance, direction) or direction indicator **[INFERRED]**.
- `totem_counter`: prefix + count beside player names when `show-nametag`; tab-list variant.

### World 3D pass
- `beam`: vertical column (quad or box) from `BlockLocation` to build height, color-multiplied, additive blend, depth-write off for through-blocks **[INFERRED geometry]**.
- `border`: four vertical wall quads on `Cuboid2D` bounds, translucent fill + edge lines, full world height **[INFERRED geometry]**.
- `waypoint`: beam at block center + wireframe box around the block (`highlight_block_line_width`) + billboard label (name, distance, icon) **[PROTO fields]**.
- `hologram`: camera-facing multi-line text quads, line stack, optional background quad, optional depth test off (`show_through_walls`).
- `marker`: billboard icon + owner/coords/distance lines, flag-colored, `scale`, hover animation, middle-click pick.
- `nametag`: billboard multi-line text above the player head replacing vanilla, visibility override.
- `tnt_countdown`: billboard integer above the TNT entity, color lerp by remaining fuse.
- `totem_counter` nametag: extra suffix line by player uuid.
- `glow`: entity silhouette outline in the given color (stencil or shader pass).
- `glint`: recolor the enchant-glint pass for items and armor.
- `height_limit` block overlay: tinted horizontal grid at `y = limit` within `render-range` blocks **[INFERRED from option text]**.
- `limb`: skip model parts / armor layers per uuid.
- `entity`: rainbow sheep wool color cycle; flipped model (180° pitch) **[INFERRED]**.
- `colored_fire`: multiply fire quads by the player color.
- `staff_mod` XRAY: render selected entity types through blocks; NAMETAGS: nametags through walls at far distance.
- `cosmetic`: NPC cosmetic attachments, emote animations, spray quads.

### Screen / chat pass
- `chat`: tab bar, message list per tab, input prefix, button row above input, popup modal with up to 3 option buttons.
- `inventory`: small buttons in left/right boxes around the player inventory.
- `server_link`: pause-menu row opening a "Server Links…" list.
- `vignette`: fullscreen textured quad, alpha = `opacity`.
- `pay_now` / `tebex`: embedded checkout surface (overlay or window).
- `transfer`: confirm dialog before transferring.
- `server_rule`: competitive-leave warning screen.

## 3. Five most complex render requirements

**`marker`.** It is a full billboard system, not a pin: one `DisplayMarkerMessage` carries a world location, an owner (uuid + name), a flag oneof (normal/danger/info/interest, each with a color), a target oneof (item/block/entity/player icon), an optional duration, notification flags, middle-click removal, and a 11-field `MarkerStyle` (scale, hover animation, compact mode, text shadow, owner suffix, owner display, and four display-condition enums for owner/coords/distance/description). Minimum viable first version: draw a camera-facing colored icon quad at `location` with the owner name and distance below it, always visible, fixed scale, no hover, no middle-click; keep the style struct decoded so the rest is a render change, not a wire change.

**`chat`.** The proto is a UI spec: live messages keyed by `message_id` (with `-1` reserved), 16 server tabs with regex/contains/startsWith patterns, per-tab input prefixes, hidden-from-all, tooltips, background colors, updatable tabs and buttons, and a popup with options that trigger commands/URLs/client actions and return a `ChatPopupResponseMessage` status. Minimum viable first version: accept `DisplayLiveChatMessageMessage` and render it as a normal chat line, keep tabs in a map but render only the "All" tab, ignore buttons and popups; the interaction state machine comes after the message pipeline.

**`height_limit`.** It needs two passes over the same state: a world-space plane/grid at the per-world limit within `render-range`, and a HUD box with the limit, world display name, distance-based color, background, border and alignment. The per-world key means the overlay must be re-evaluated on world change, and `RemoveHeightLimitMessage` is per world. Minimum viable first version: HUD text line only ("Height Limit: N" in the configured color) plus a flat tinted quad at `y = limit`, no per-block grid, no auto color.

**`waypoint`.** One message drives three primitives at once: a vertical beam, a block highlight box with configurable line width, and a styled label (show text, icons, distance, padding, borders, shadow, only-when-looking-near). It also has show/hide/remove by name and a `prevent_removal` bit. Minimum viable first version: beam + label only, using the existing decoded `DisplayWaypoint`; the block outline and the style flags follow on the same render path.

**`glow`.** It is an entity-outline pass keyed by player uuid, so it needs the entity list, a silhouette extraction (stencil or shader), a color per uuid, and reset semantics. Minimum viable first version: stencil-based solid outline around players in the current color map, no through-wall, no distance falloff; through-wall and soft edge come later.

## 4. Open questions needing a live check

1. Beam geometry: full-height column vs above-block only; through-block depth behavior; blend mode; height on 1.8.9 (256) vs modern worlds.
2. Border: wall height, fill/stripe pattern, whether being outside tints the screen, and exact 1.8 behavior.
3. Marker: billboard pixel size, icon atlas/source, distance culling, hover animation curve, whether markers also appear in a HUD compass or minimap.
4. Hologram: line spacing, background box size, depth ordering with nametags, and whether `adventure_json_lines` supports multiline.
5. Nametag: does the override fully replace vanilla nametag or append? How do multiple lines stack? What does `NAMETAG_VISIBILITY_OVERRIDE_NONE` do vs `HIDDEN`?
6. Totem counter: exact HUD placement, whether counts appear on the tab list and nametag simultaneously, and how `separate-nametag` changes layout.
7. Team view HUD: list layout vs direction bar, distance units, and whether markers are drawn in world space.
8. Height limit: overlay drawn as a plane at the limit or per-block tint; what `render-range` counts; whether the HUD box has a fixed corner.
9. TNT countdown: text offset above the entity, scale, and how `tnt-ticks` / `adjust-fuse-time` change the number.
10. Cooldown ring: arc direction, stacking order, icon rendering for `ItemStackIcon` vs resource icons, and whether the entry disappears at 0.
11. Title: whether titles queue or replace, and how `interpolation_scale` / `interpolation_rate` map to the 1.8 title renderer.
12. Vignette: how `resource_location` resolves (server resource pack vs client), and whether opacity stacks.
13. Inventory buttons: exact anchor boxes around the 1.8 inventory GUI, and button hit-testing.
14. Glow/glint/limb: which of these are shader vs fixed-pipeline paths on 1.8.9, and whether they respect F1/hidden HUD.
15. Whether a module must be enabled via `OverrideConfigurableSettingsMessage` before its display messages render (assumed yes for most) **[INFERRED]**.
16. `pingmarker` (no public module row): whether it is enabled through Marker or an always-on feature.
