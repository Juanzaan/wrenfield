# 01 — Lunar Client Protocol Dossier

**Project:** `ojbs` (Rust launcher + Rust JVMTI/JNI agent + external overlay HUD on vanilla Minecraft 1.8.9)
**Author:** Protocol Research Lead (subagent)
**Date:** 2026-12-17
**Repo baseline:** commit `8ae7713` (`research/` untracked at time of writing; no existing repo files modified)
**Scope:** public-source reconnaissance only — GitHub repos, Buf Schema Registry, official Maven metadata, `lunarclient.dev` docs, `api.lunarclientprod.com/openapi.json`, public gists and public deobfuscation archives. No credentials, no cracked/pirated assets, no private access. Third-party repos were shallow-cloned into `%TEMP%\opencode\lc-recon` for inspection only.

**Evidence tags used throughout**

| Tag | Meaning |
|---|---|
| `[DOC]` | Official Lunar/Moonsworth documentation or OpenAPI spec |
| `[SRC]` | Official open-source Lunar code (`LunarClient/Apollo`) |
| `[PROTO]` | Proto definition exported from the official Buf Schema Registry module `buf.build/lunarclient/apollo` |
| `[COM]` | Third-party public code/gist (date-stamped in section 5) |
| `[PUB]` | Public deobfuscation archive `Lopesnextgen/LunarClient` (2026-10-05 snapshot). Third-party/Moonsworth content in it remains Moonsworth's property |
| `[INF]` | Inference or analysis, not directly stated by a source |
| `[UNVERIFIED]` | Needs a live/harness probe (section 8) |

---

## TL;DR — feasibility at a glance

| Goal | Verdict | One-line reason |
|---|---|---|
| (a) Render other players' real Lunar cosmetics at full fidelity | **Not feasible via public protocol** | Real player cosmetics ride Lunar's authenticated account WebSocket (`websocket.lunarclientprod.com/game`), not the Minecraft server; Apollo's `cosmetic` module is NPC-only (`LSB(uuid)==0`), private, and server-allowlisted. |
| (a-alt) Show *some* metadata for other players' equipped cosmetics | **Feasible (limited)** | Public `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` returns equipped cosmetic IDs/names/categories/image URLs (60 s cache, per-IP rate limit). No options, no models, no emotes. |
| (a-alt2) Server-driven NPC cosmetics/sprays/emotes on Lunar clients | **Feasible only for approved servers** | Apollo private module `cosmetic` exists in public protos, but client gates packets behind `checkAuthorizedFeatures(serverIp)` and a `CosmeticRenderFilter`. |
| (b) Our user "using" their own Lunar-owned cosmetics | **Feasible only as a local look-alike, not as Lunar cosmetics** | Owned/equipped state lives behind the Lunar account WebSocket. HTTP API exposes equipped IDs; rendering with Lunar's assets/models violates the Terms (no license, no derivative works, no use outside the Services). Our own original assets/look-alike system is technically unblocked. |
| (c) Our user's emote visible to real Lunar users | **Not feasible directly; only via an approved Apollo server NPC emote (or legacy packet on old clients)** | Modern Lunar emote fan-out is WebSocket `EmoteService.UseEmoteRequest → UseEmotePush` (account-bound, ownership-checked). Apollo has only `StartNpcEmoteMessage` (NPC UUIDs, private module). Legacy `lunarclient:pm` id 26 `emote_broadcast` is marked deprecated/not handled by current community APIs. |

---

## 1. Apollo protocol facts

### 1.1 Channel names, envelopes and framing

| Item | Value | Source |
|---|---|---|
| Binary plugin channel | `lunar:apollo` | `[SRC]` `ApolloManager.PLUGIN_MESSAGE_CHANNEL`, <https://github.com/LunarClient/Apollo/blob/master/common/src/main/java/com/lunarclient/apollo/ApolloManager.java> |
| JSON plugin channel | `apollo:json` | `[SRC]` `JsonPacketUtil.sendPacket`, <https://github.com/LunarClient/Apollo/blob/master/example/bukkit/json/src/main/java/com/lunarclient/apollo/example/json/util/JsonPacketUtil.java>; `[DOC]` <https://lunarclient.dev/apollo/developers/lightweight/json/player-detection> |
| Legacy plugin channel | `lunarclient:pm` | `[SRC]` / `[PUB]` `PluginChannelRegistry`, `PluginMessageHandler` (see section 3) |
| Binary frame | Serialized `google.protobuf.Any` (`Any.pack(message).toByteArray()`); type URL = `type.googleapis.com/<full message name>` | `[SRC]` `ApolloNetworkManager.sendPacket`, `ProtobufPacketUtil.sendPacket` |
| JSON frame | UTF-8 JSON object accepted by protobuf `JsonFormat.Parser` into `Any.Builder`; first key must be `"@type": "type.googleapis.com/<full message name>"`, remaining keys are lower_snake_case proto field names | `[DOC]` <https://lunarclient.dev/apollo/developers/lightweight>; `[PUB]` `ApolloModuleManager.method12` |
| JSON numeric example | `EquipNpcCosmeticsMessage` uses `"@type"`, `"npc_uuid"` (`{"high64": ..., "low64": ...}`), `"cosmetics": [{"id": 434, "cloak_options": {"use_cloth_physics": true}}]` | `[SRC]` `CosmeticJsonExample.java` |
| Reply channel rule | Client remembers which channel the last Apollo packet arrived on; if `apollo:json`, it prints replies as JSON to `apollo:json`; otherwise binary `lunar:apollo` (`field8`) | `[PUB]` `ApolloModuleManager.method12` / `method16` |
| Official Apollo plugin transport | Always sends binary `Any` on `lunar:apollo` (`BukkitApolloPlayer.sendPacket`), even though the client can parse JSON on `apollo:json` | `[SRC]` `platform/bukkit/.../wrapper/BukkitApolloPlayer.java` |
| Proto distribution | `com.lunarclient:apollo-protos`; BSR module `buf.build/lunarclient/apollo` | `[DOC]` <https://lunarclient.dev/apollo/internals/protocol-buffers> |
| Maven repo | `https://us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public` | `[SRC]` `settings.gradle.kts` |
| Latest proto version | `0.2.10` (metadata `lastUpdated 20261216015716`); Apollo `master` pins `0.2.7` | `[DOC]` Maven metadata <https://us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public/com/lunarclient/apollo-protos/maven-metadata.xml>; `[SRC]` `gradle/libs.versions.toml` |
| Apollo version at recon | `1.3.0`, commit `6aea5f9` (2026-12-02); latest GitHub release `v1.3.0` (2026-10-14); first release `v1.0.0` (2023-10-14) | `[SRC]` `gradle.properties`; GitHub API `repos/LunarClient/Apollo/releases` |

Exporting the protos yourself (what this dossier did):

```bash
buf export buf.build/lunarclient/apollo -o ./protos
# verified with buf 1.76.0 on 2026-12-17 — 60 .proto files
```

> `[PROTO]` All Apollo message numbers below were read from the BSR export (identical content to the generated classes in `com.lunarclient:apollo-protos:0.2.10` / `0.2.7` and the public `libs/lunarclient-protocol.jar`).

### 1.2 Player detection / registration flow

Documented and source-verified flow:

1. Server registers outgoing/incoming plugin channel `lunar:apollo` and listens for Bukkit `PlayerRegisterChannelEvent` (or, in lightweight mode, just the plugin-channel registration). `[DOC]` <https://lunarclient.dev/apollo/developers/lightweight/protobuf/player-detection>, <https://lunarclient.dev/apollo/developers/lightweight/json/player-detection>.
2. On a 1.8.9 server, advertising/REGISTERing `lunar:apollo` makes Lunar respond with its `REGISTER` payload. `[PUB]` `PluginMessageHandler.method5` handles the server's REGISTER list: if it contains `lunarclient:pm` or the client's LC channel name, it answers with a null-separated list; if the server list contains `lunar:apollo`, `apollo:json` **or** `lunarclient:pm`, it calls `ApolloModuleManager.method21()` to send the Apollo handshake. `[PUB]` `src/reference/java/com/moonsworth/lunar/client/network/server/PluginMessageHandler.java`.
3. Client's known Lunar channel list is `lunar:apollo`, `apollo:json`, `lunarclient:pm` (plus `badlion:timers`). `[PUB]` `PluginChannelRegistry.java`.
4. Apollo-side listener only reacts to the Apollo channel name: `if (!event.getChannel().equalsIgnoreCase("lunar:apollo")) return;` → adds `BukkitApolloPlayer` to `ApolloPlayerManagerImpl`, which immediately sends `NetworkOptions.sendOptions(modules, true, player)` (an `OverrideConfigurableSettingsMessage` describing every module + present option) and fires `ApolloRegisterPlayerEvent`. `[SRC]` `platform/bukkit/.../listener/ApolloPlayerListener.java`, `common/.../player/ApolloPlayerManagerImpl.java`.
5. Server then must send `UpdatePlayerWorldMessage{world}` on register and on world change (required by world-scoped modules like waypoint/border). `[SRC]` `ApolloWorldListener.java`.
6. Client sends `PlayerHandshakeMessage` (binary `Any` on `lunar:apollo`) with Minecraft version enum, Lunar git branch/commit/semver, checkout support, deprecated mod status; Apollo handles it into `ApolloPlayerHandshakeEvent` and stores version fields. `[PUB]` `ApolloModuleManager.method21`; `[SRC]` `ApolloPlayerManagerImpl.handlePlayerHandshake`.
7. Important docs note: do not send Apollo state on `PlayerJoinEvent`; wait for `ApolloRegisterPlayerEvent` / `PlayerRegisterChannelEvent("lunar:apollo")` because the handshake may not be complete at join. `[DOC]` <https://lunarclient.dev/apollo/developers/general>.

### 1.3 Core envelopes (field numbers)

**`lunarclient.apollo.configurable.v1`** (`lunarclient/apollo/configurable/v1/schema.proto`)

```proto
message ConfigurableSettings {
  oneof target { string lunar_client_mod = 1; string apollo_module = 2; }
  bool enable = 3;
  map<string, google.protobuf.Value> properties = 4;
}
message OverrideConfigurableSettingsMessage {
  repeated ConfigurableSettings configurable_settings = 1;
}
```

**`lunarclient.apollo.player.v1`** (`player/v1/handshake.proto`, `player/v1/world.proto`)

```proto
message PlayerHandshakeMessage {
  lunarclient.apollo.common.v1.MinecraftVersion minecraft_version = 1;
  lunarclient.apollo.common.v1.LunarClientVersion lunar_client_version = 2;
  repeated ModMessage installed_mods = 3 [deprecated = true];
  EmbeddedCheckoutSupport embedded_checkout_support = 4;
  map<string, google.protobuf.Value> mod_status = 5 [deprecated = true];
}
message UpdatePlayerWorldMessage { string world = 1; }
```

`MinecraftVersion{ string enum = 1; }` e.g. `v1_8_9`; `LunarClientVersion{ git_branch=1, git_commit=2, semver=3 }`. `EmbeddedCheckoutSupport`: 0 unspecified, 1 overlay, 2 window. `ModMessage.Type`: 1 Fabric internal, 2 Fabric external, 3 Forge internal, 4 Forge external.

**Common types** (`common/v1/*.proto`)

- `Uuid{ fixed64 high64 = 1; fixed64 low64 = 2; }` — **all** Apollo UUID fields use this wrapper, not strings.
- `BlockLocation{ string world = 1; sint32 x = 2; sint32 y = 3; sint32 z = 4; }`
- `Location{ string world = 1; double x = 2; double y = 3; double z = 4; }`; `PlayerLocation{ Location location=1; float yaw=2; float pitch=3; }`
- `Color{ int32 color = 1; }` (RGB int, e.g. `0xFFAABB`)
- `EntityId{ int32 entity_id = 1; Uuid entity_uuid = 2; }`
- `Component` is deprecated (replaced by `adventure_json_*` strings in newer messages).

**`lunarclient.apollo.modsetting.v1`** (`modsetting/v1/schema.proto`)

```proto
message InstalledModsRequest  { bytes request_id = 1; }
message InstalledModsResponse { bytes request_id = 1; int32 page = 2; int32 total_pages = 3; repeated ModGroup mod_groups = 4; }
message ModGroup { Type type = 1; repeated Mod mods = 2; }   // Mod{ string id = 1; string version = 2; }
message ModStatusRequest  { bytes request_id = 1; }
message ModStatusResponse { bytes request_id = 1; int32 page = 2; int32 total_pages = 3; repeated ModOptionStatus mod_options = 4; }
message ModOptionStatus   { string key = 1; google.protobuf.Value value = 2; }
```

Mod option keys are dotted config keys: e.g. `waypoints.enabled`, `minimap.scale`, `fov.default-fov`, `lighting.enabled` (`[DOC]` <https://lunarclient.dev/apollo/developers/private-modules/modstatus>, <https://lunarclient.dev/apollo/developers/modules/modsetting>). Server overrides use `ConfigurableSettings{apollo_module="mod_setting", properties={"lighting.enabled": false}}`; sending protobuf `null` rolls the override back. `ModStatusRequest/Response` and `InstalledModsRequest/Response` are the private Mod Status feature (roundtrip over `lunar:apollo`).

### 1.4 Cosmetic module — complete wire schema (private module)

Sources: `[PROTO]` `lunarclient/apollo/cosmetic/v1/schema.proto` (<https://buf.build/lunarclient/apollo>), `[DOC]` <https://lunarclient.dev/apollo/developers/private-modules/cosmetic>, `[SRC]` `CosmeticModuleImpl.java`, `[PUB]` `CosmeticApolloHandler.java`.

Package: `lunarclient.apollo.cosmetic.v1`. **All eleven messages are server → client only** (no serverbound cosmetic message exists).

```proto
message EquipNpcCosmeticsMessage   { Uuid npc_uuid = 1; repeated Cosmetic cosmetics = 2; bool copy_local_cosmetics = 3; }
message UnequipNpcCosmeticsMessage { Uuid npc_uuid = 1; repeated int32 cosmetic_ids = 2; }
message ResetNpcCosmeticsMessage   { Uuid npc_uuid = 1; }
message Cosmetic {
  int32 id = 1;                    // Lunar cosmetic id, > 0
  oneof options {
    HatOptions  hat_options  = 2;
    CloakOptions cloak_options = 3;
    PetOptions  pet_options  = 4;
    BodyOptions body_options = 5;
  }
}
message HatOptions   { bool show_over_helmet = 1; bool show_over_skin_layer = 2; float height_offset = 3; }
message CloakOptions { bool use_cloth_physics = 1; }
message PetOptions   { bool flip_shoulder = 1; }
message BodyOptions  { bool show_over_chestplate = 1; bool show_over_leggings = 2; bool show_over_boots = 3; }

message StartNpcEmoteMessage { Uuid npc_uuid = 1; Emote emote = 2; }
message StopNpcEmoteMessage  { Uuid npc_uuid = 1; }
message ResetNpcEmotesMessage {}
message Emote { int32 id = 1; int32 metadata = 2; }

message DisplaySprayMessage {
  int32 spray_id = 1;
  lunarclient.apollo.common.v1.BlockLocation location = 2;
  lunarclient.apollo.packetenrichment.v1.Direction facing = 3;
  float rotation = 4;              // degrees, default 0
  google.protobuf.Duration duration = 5;  // seconds=1, nanos=2
}
message RemoveSprayMessage { int32 spray_id = 1; lunarclient.apollo.common.v1.BlockLocation location = 2; }
message ResetSpraysMessage {}
```

`Direction` enum (`packetenrichment/v1/raytrace.proto`): `0 UNSPECIFIED, 1 DOWN, 2 UP, 3 NORTH, 4 SOUTH, 5 WEST, 6 EAST`. (Client converts protobuf enum to legacy direction via `value - 1`.) `[PUB]` `CosmeticApolloHandler`.

**Semantics / hard rules**

- **NPC-only.** Every message targets `npc_uuid`. Client enforces `uuid.getLeastSignificantBits() == 0L`; docs warn: *"NPC UUIDs must have their least significant bits set to 0 (i.e. `new UUID(msb, 0L)`). Lunar Client rejects cosmetic packets for UUIDs that do not follow this format."* `[DOC]` cosmetic page; `[PUB]` `CosmeticApolloHandler.method6`. Therefore real player UUIDs cannot be targeted.
- **Copy local cosmetics:** `copy_local_cosmetics=true` fills an NPC with the *viewing player's own* equipped cosmetics (client only if `CosmeticRenderFilter` grants `RENDER_COSMETICS_EQUIPPED`). `[DOC]`; `[PUB]`.
- **Emote metadata:** `metadata` selects a variant where supported (docs example: coin flip 1=heads/2=tails; RPS 1/2/3); ignored by emotes that do not use it. Docs sample uses `.id(56)`. `[DOC]`.
- **Sprays are client-local**, validated against loaded chunks; unloaded chunk removes the spray and it does not reappear until re-sent. `duration` default in API is 30 s (docs example 60 s); client converts `duration.toMillis()/50` to ticks, min 1 tick. `removeSpray` can carry optional `location` to remove one placement (API overload). `[DOC]`; `[PUB]`.
- **Private module:** not publicly available; access must be granted by Lunar (`apollo@lunarclient.com`, currently not granting broad access). Marked `@RestrictedAccess`. Acceptable Use says private modules are reserved for features needing Lunar's infrastructure, exclusivity, or that would otherwise compete with the Lunar store. `[DOC]` <https://lunarclient.dev/apollo/developers/private-modules>, <https://lunarclient.dev/apollo/acceptable-use>.
- **Client-side authorization gate (critical):** in the 2026 public source, on server ping the client calls `checkAuthorizedFeatures(serverIp)` over its WebSocket and builds a `CosmeticRenderFilter(scopes, associatedCosmeticIds, associatedEmoteIds, associatedSprayIds)`. `CosmeticApolloHandler` refuses NPC cosmetics/sprays/emotes unless the filter grants the scope and the id is in the associated list; if no filter exists, packets are ignored. `CosmeticRenderFilter` supports scopes `RENDER_COSMETICS`, `RENDER_COSMETICS_ALL`, `RENDER_COSMETICS_EQUIPPED`, `RENDER_EMOTES(_ALL)`, `RENDER_SPRAYS(_ALL)`. Public source includes a special case for server address `test.lunarclient.com` granting all scopes. `[PUB]` `ApolloModuleManager.method23`, `CosmeticRenderFilter.java`, `CosmeticApolloHandler.java`. `[INF]` Sending the cosmetic packets without server approval is insufficient on a current Lunar client.

### 1.5 High-value modules — exact message names and field numbers

All packages are `lunarclient.apollo.<module>.v1`; all are server → client unless marked serverbound. Source for every row: BSR export (`<module>/v1/schema.proto`), cross-checked with `Apollo` `common/.../module/<module>/`.

| Module | Messages and fields |
|---|---|
| **beam** | `DisplayBeaconBeamMessage{ id=1 string, color=2 Color, location=3 BlockLocation }`, `RemoveBeaconBeamMessage{id=1}`, `ResetBeaconBeamsMessage{}` |
| **border** | `DisplayBorderMessage{ id=1, world=2, cancel_entry=3 bool, cancel_exit=4 bool, can_shrink_or_expand=5 bool, color=6 Color, bounds=7 Cuboid2D, duration_ticks=8 int32 }`, `RemoveBorderMessage{id=1}`, `ResetBordersMessage{}` |
| **cooldown** | `DisplayCooldownMessage{ name=1, duration=2 Duration, icon=3 Icon, style=4 CooldownStyle }`, `RemoveCooldownMessage{name=1}`, `ResetCooldownsMessage{}`; `CooldownStyle{ circle_start_color=1, circle_end_color=2, circle_edge_color=3, text_color=4 }` |
| **notification** | `DisplayNotificationMessage{ title=1 [deprecated], description=2 [deprecated], resource_location=3 [deprecated], display_time=4 Duration, title_adventure_json_lines=5 string, description_adventure_json_lines=6 string, icon=7 Icon }`, `ResetNotificationsMessage{}` |
| **staffmod** | `enum StaffMod{ UNSPECIFIED=0, XRAY=1, BHOP=2, NAMETAGS=3 }`; `EnableStaffModsMessage{ staff_mods=1 repeated StaffMod, enabled_by_default=2 bool }`, `DisableStaffModsMessage{ staff_mods=1 }` |
| **team** | `TeamMember{ player_uuid=1 Uuid, player_display_name=2 Component [deprecated], location=3 Location, marker_color=4 Color, adventure_json_player_name=5 string }`; `UpdateTeamMembersMessage{ members=1 repeated TeamMember }`, `ResetTeamMembersMessage{}` |
| **title** | `enum TitleType{UNSPECIFIED=0,TITLE=1,SUBTITLE=2}`; `DisplayTitleMessage{ title_type=1, message=2 Component [deprecated], scale=3 float, fade_in_time=4 Duration, display_time=5 Duration, fade_out_time=6 Duration, adventure_json_message=7 string, interpolation_scale=8 float, interpolation_rate=9 float }`, `ResetTitlesMessage{}` |
| **nametag** | `enum NametagVisibilityOverride{UNSPECIFIED=0,NONE=1,SHOWN=2,HIDDEN=3}`; `OverrideNametagMessage{ player_uuid=1 Uuid, lines=2 repeated Component [deprecated], adventure_json_lines=3 repeated string, visibility_override=4 enum }`, `ResetNametagMessage{player_uuid=1}`, `ResetNametagsMessage{}` |
| **hologram** | `DisplayHologramMessage{ id=1 string, location=2 Location, lines=3 repeated Component [deprecated], show_through_walls=4 bool, show_shadow=5 bool, show_background=6 bool, adventure_json_lines=7 repeated string }`, `RemoveHologramMessage{id=1}`, `ResetHologramsMessage{}` |
| **waypoint** | `DisplayWaypointMessage{ name=1, location=2 BlockLocation, color=3 Color, prevent_removal=4 bool, hidden=5 bool, show_beam=6 bool, highlight_block=7 bool, highlight_block_line_width=8 float, style=9 WaypointTextStyle }`, `ShowWaypointMessage{name=1}`, `HideWaypointMessage{name=1}`, `RemoveWaypointMessage{name=1}`, `ResetWaypointsMessage{}`; `WaypointTextStyle{ show_text=1, only_show_text_when_looking_near=2, show_icons=3, text_icon_scale=4, label_scale=5, box_padding=6, box_borders=7, text_shadow=8, show_distance=9 }` |
| **glow** | `OverrideGlowEffectMessage{ player_uuid=1 Uuid, color=2 Color }`, `ResetGlowEffectMessage{player_uuid=1}`, `ResetGlowEffectsMessage{}` |
| **entity** | `OverrideRainbowSheepMessage{entity_ids=1 repeated EntityId}`, `ResetRainbowSheepMessage{entity_ids=1}`, `FlipEntityMessage{entity_ids=1}`, `ResetFlipedEntityMessage{entity_ids=1}` |
| **transfer** (roundtrip) | `PingRequest{ request_id=1 bytes, server_ips=2 repeated string }` → `PingResponse{ request_id=1, ping_data=2 repeated PingData }`; `TransferRequest{ request_id=1, server_ip=2 }` → `TransferResponse{ request_id=1, status=2 enum(0 unspecified,1 accepted,2 rejected) }` |
| **packetenrichment** (serverbound) | `PlayerAttackMessage{packet_info=1,target_info=2,attacker_info=3,distance=4 double}`; `PlayerChatOpenMessage{player_info=1,packet_info=2}`; `PlayerChatCloseMessage{same}`; `PlayerInventoryOpenMessage{player_info=1,packet_info=2}`; `PlayerInventoryCloseMessage{same}`; `PlayerUseItemMessage{packet_info=1,player_info=2,main_hand=3}`; `PlayerUseItemBucketMessage{packet_info=1,player_info=2,ray_trace_result=3}`. `PlayerInfo{player_uuid=1,location=2 PlayerLocation,sneaking=3,sprinting=4,jumping=5,forward_speed=6,strafe_speed=7}`; `PacketInfo{instantiation_time=1 Timestamp}`; `RayTraceResult{oneof hit{block=1,entity=2,miss=3}}` |
| **serverlink** | `AddServerLinkMessage{server_links=1 repeated ServerLink{id=1,display_name_adventure_json_lines=2,url=3}}`, `RemoveServerLinkMessage{server_link_ids=1 repeated string}`, `ResetServerLinksMessage{}`, `OverrideServerLinkResourceMessage{icon=1}`, `ResetServerLinkResourceMessage{}` |
| **inventory** | `DisplayInventoryButtonsMessage{inventory_buttons=1 repeated InventoryButton{button=1 Button,inventory_type=2 enum(1 PLAYER),box=3 enum(1 LEFT,2 RIGHT)}}`, `RemoveInventoryButtonMessage{id=1}`, `ResetInventoryButtonsMessage{}`, `UpdateInventoryButtonMessage{id=1,update=2 ButtonUpdate}` |

Other BSR packages present (not all have docs pages): `autotexthotkey`, `chat` (live chat messages, buttons, tabs, popups), `coloredfire`, `combat` (module only, no schema file exported), `evnt` (EVNT characters/cosmetics resource overrides — not listed as public module docs), `glint`, `heightlimit`, `limb`, `marker`, `nickhider`, `paynow`, `pingmarker`, `richpresence`, `saturation`, `serverrule`, `stopwatch`, `tebex`, `tntcountdown`, `totemcounter`, `vignette`, `button`, `hud`.

**Public module IDs** (35 docs pages; also the `APOLLO_MODULES` list in `JsonPacketUtil`): `auto_text_hotkey, beam, border, chat, colored_fire, combat, cooldown, cosmetic, entity, glint, glow, hologram, inventory, limb, marker, mod_setting, nametag, nick_hider, notification, pay_now, packet_enrichment, rich_presence, saturation, server_link, server_rule, staff_mod, stopwatch, team, tebex, title, tnt_countdown, totem_counter, transfer, vignette, waypoint`.

**Module option keys the client reads from `ConfigurableSettings.properties`** (`[SRC]` `JsonPacketUtil`/`ProtobufPacketUtil`):

| Module | Key → default |
|---|---|
| `colored_fire` | `persist-colors-on-unload` → false |
| `combat` | `disable-miss-penalty` → false; `disable-block-miss-penalty` → false; `allow-dig-and-use` → false |
| `packet_enrichment` | `player-attack.send-packet`, `player-chat-open.send-packet`, `player-chat-close.send-packet`, `player-inventory-open.send-packet`, `player-inventory-close.send-packet`, `player-use-item.send-packet`, `player-use-item-bucket.send-packet` → all false |
| `server_link` | `legacy-button-placement` → `"NEW_ROW"`; `modern-button-placement` → `"REPLACE_REPORT_BUGS"` |
| `server_rule` | `competitive-game` → false; `competitive-commands` → `["/server","/servers","/hub"]`; `disable-shaders`, `disable-chunk-reloading`, `disable-broadcasting` → false; `anti-portal-traps` → true; `override-brightness` → false; `brightness` → 50; `override-nametag-render-distance` → false; `nametag-render-distance` → 64; `override-max-chat-length` → false; `max-chat-length` → 256; `crystal-optimizer` → false |
| `tnt_countdown` | `tnt-ticks` → 80 |
| `title` | `clear-title-on-server-switch` → false |
| `totem_counter` | `disable-local-tracking` → false |
| `waypoint` | `server-handles-waypoints` → false |

**Serverbound / roundtrip (client → server on `lunar:apollo`)** — `ApolloNetworkManager.receivePacket` parses `Any` and fires `ApolloReceivePacketEvent`. Known serverbound message classes:

- `PlayerHandshakeMessage` (once after registration)
- `PacketEnrichment` events (only if enabled): `PlayerAttackMessage`, `PlayerChatOpenMessage`, `PlayerChatCloseMessage`, `PlayerInventoryOpenMessage`, `PlayerInventoryCloseMessage`, `PlayerUseItemMessage`, `PlayerUseItemBucketMessage`
- Roundtrip responses: `PingResponse`, `TransferResponse`, `InstalledModsResponse`, `ModStatusResponse` (all correlate by `request_id bytes` set by server; docs example uses UTF-8 UUID string; 10 s timeout in example)

**Client brand** (`[DOC]` <https://lunarclient.dev/client-brand>): MC `MC|Brand`/`minecraft:brand` is a comma-delimited list starting with `lunarclient:<VERSION>`, e.g. `lunarclient:v2.12.0-2349` or `lunarclient:<VERSION>,fabric`; since 2025-12-01 the brand is sent as a single string. Docs explicitly say it is **not cryptographically secure** and can be spoofed. Not the same as plugin-channel registration.

---

## 2. HTTP API — Get user appearance + partner grant/revoke

**Spec:** <https://api.lunarclientprod.com/openapi.json> (OpenAPI 3.1.0, title "Lunar Client API", version `v1`). **Docs:** <https://lunarclient.dev/http-api>. Base URL `https://api.lunarclientprod.com`. Public data, JSON over HTTPS. Requests are rate-limited **per client IP**; exceeding returns HTTP 429 `{"error":"RATE_LIMITED"}`. Numeric rate-limit values are not published. `[DOC]`/OpenAPI.

### 2.1 `GET /v1/user/{uuid}/appearance` — public, no auth (`x-public: true`)

- **Path param:** `uuid` — hyphenated Minecraft UUID, e.g. `3a870b6c-7b93-40e7-acb4-26f566360637`.
- **Auth:** none. **Cache:** responses cached 60 seconds. `[DOC]` <https://lunarclient.dev/http-api/users/get-user-appearance>.
- **200 response:** `{"user": UserAppearance}` with `additionalProperties:false`; all fields required:

| Field | Type | Notes |
|---|---|---|
| `uuid` | string(uuid) | Player's Minecraft UUID |
| `username` | string | Player's Minecraft username |
| `rank` | object `{id, name, colorHex}` | Highest rank; `id` can be `"NONE"`; `colorHex` pattern `^#([0-9A-Fa-f]{6}|[0-9A-Fa-f]{3})$` |
| `logoColorHex` | string hex | Nametag Lunar logo color; matches `rank.colorHex` unless custom |
| `lunarPlusColorHex` | string hex \| null | Lunar+ icon color, null if no Lunar+ |
| `equippedBadge` | object \| null `{id:number, name:string, imageUrl:uri}` | Badge next to nametag; null if none |
| `cosmetics` | array of `{id:number, name:string, category:string, imageUrl:uri}` | Equipped cosmetics, or `[]` |

- **404:** `{"user": null}` when no player exists with the UUID.
- **429:** `{"error": "RATE_LIMITED"}`.

Illustrative response (constructed from the OpenAPI schema; field names exact, values placeholders):

```json
{
  "user": {
    "uuid": "3a870b6c-7b93-40e7-acb4-26f566360637",
    "username": "ThatKawaiiSam",
    "rank": { "id": "DEVELOPER", "name": "Developer", "colorHex": "#55FFFF" },
    "logoColorHex": "#55FFFF",
    "lunarPlusColorHex": "#FFAA00",
    "equippedBadge": { "id": 1, "name": "Trophy", "imageUrl": "https://textures.lunarclientcdn.com/file/..." },
    "cosmetics": [
      { "id": 434, "name": "<cosmetic name>", "category": "cloak", "imageUrl": "https://textures.lunarclientcdn.com/file/..." }
    ]
  }
}
```

**What it does NOT return:** cosmetic display options (hat height offset, cloak physics, pet shoulder), emote ownership/loadout, sprays, owned-but-unequipped cosmetics, model/animation data. It only describes visible equipped appearance. `[DOC]`/OpenAPI schema.

### 2.2 Partner endpoints (Bearer partner API key required)

Security scheme `PartnerApiKey` = HTTP Bearer (`Authorization: Bearer <partner API key>`). No public signup documented; keys are for Lunar partners. `[DOC]`/OpenAPI.

**`POST /v1/user/{uuid}/cosmetics` — grant cosmetics** (<https://lunarclient.dev/http-api/partners/grant-cosmetics-to-a-player>)

Request body (`required`, `additionalProperties:false`):

| Field | Type | Constraints |
|---|---|---|
| `cosmeticIds` | array<int> | `minItems:1`, `maxItems:50`, each `exclusiveMinimum:0` |
| `reason` | string | `minLength:1`, `maxLength:256` |
| `duration` | string(ISO 8601 duration) | optional; if omitted, grant is permanent; example `"P7D"` |

Responses:

- `200 {"granted":[int]}` — cosmetics granted, omitting ones the player already owned.
- `400 {"error":"COSMETICS_NOT_GRANTABLE","cosmeticIds":[int]}` — partner cannot grant these; nothing granted.
- `401 {"error":"UNAUTHORIZED"}`; `404 {"error":"PLAYER_NOT_FOUND"}` (no player with that UUID has joined Lunar Client); `429 {"error":"RATE_LIMITED"}`.

Semantics: grants from *your partner packages* only; cosmetics the player already owns permanently are skipped. `[DOC]`/OpenAPI.

**`DELETE /v1/user/{uuid}/cosmetics` — revoke cosmetics** (<https://lunarclient.dev/http-api/partners/revoke-cosmetics-from-a-player>)

Request body: same `cosmeticIds` (1–50, >0) and `reason` (1–256); **no `duration`**. Responses: `200 {"revoked":[int]}` (omits ones the partner had not granted), `401 UNAUTHORIZED`, `429 RATE_LIMITED`. Only revokes active grants made by your partner. `[DOC]`/OpenAPI.

---

## 3. Legacy `lunarclient:pm`

### 3.1 Channel & framing

- Channel names: `lunarclient:pm` (current legacy name), historical `Lunar-Client` (old; still noted as working in community library, TewPingz 2020 code uses `"Lunar-Client"`). `[COM]` <https://github.com/MinecraftJS/LunarBukkitAPI/blob/master/src/constants.ts>, <https://github.com/TewPingz/LunarClientAPI/blob/master/Plugin/src/main/java/net/mineaus/lunar/LunarClientImplementation.java>.
- Registration: plugin channel registration via Minecraft `REGISTER` custom payload with `\0`-separated channel names; Lunar still registers `lunarclient:pm` in 2026 (`[PUB]` `PluginChannelRegistry`, `ServerConfigurationManagerMixin` injects `S3FPacketCustomPayload("REGISTER", "lunarclient:pm")`). Community `LCPlayer` supports both `client.registerChannel(...)` and legacy raw `custom_payload{channel:"REGISTER", data:"lunarclient:pm\0"}`. `[COM]` `LCPlayer.js`.
- Frame layout: `[varint messageId][payload per schema]` (Protodef scheme, `id` type `mapper`/varint). No length prefix inside the plugin-message payload; Minecraft custom-payload packet already carries length. `[COM]` <https://gist.github.com/Beaness/1e85d34abdee51d0ceef7baf0a480c84> (`lunar.js`), `[COM]` <https://github.com/Solar-Tweaks/minecraft-protocol-lunarclient/blob/main/src/scheme.js>.
- Direction convention in the gist: comments `/* Server */` = client → server (serverbound), `/* Client */` = server → client (clientbound), `/* Shared */` = handled in either direction by the protodef codec. `[COM]` gist `lunar.js`.

### 3.2 Complete legacy message ID table (verified against three independent sources)

Sources agree on every ID: gist `lunar.js`; `Solar-Tweaks/minecraft-protocol-lunarclient` `src/packets/mapper.js`; `FYAH2211/BukkitAPI-NetHandler` `LCPacket.java` static map; `MinecraftJS/LunarBukkitAPI` protocol files. Direction labels as in gist.

| ID | Name | Direction | Payload (field order) |
|---:|---|---|---|
| 0 | `client_voice` | C→S | `blob` ByteArray |
| 1 | `voice_channel_switch` | C→S | `switchingTo` UUID |
| 2 | `voice_mute` | C→S | `muting` UUID, `volume` varint |
| 3 | `cooldown` | S→C | `message` string, `durationMs` i64, `iconId` i32 |
| 4 | `hologram` | S→C | `uuid` UUID, `x/y/z` f64, `lines` array<string> (varint count) |
| 5 | `hologram_update` | S→C | `uuid` UUID, `lines` array<string> |
| 6 | `hologram_remove` | S→C | `uuid` UUID |
| 7 | `nametags_override` | S→C | `player` UUID, `present` bool, if present: `tags` array<string> |
| 8 | `nametags_update` | S→C | `size` varint (`-1` = clear, no body); else `size` × {`player` UUID, `tags` array<string>} |
| 9 | `notification` | S→C | `message` string, `durationMs` i64, `level` string (`info/success/warning/error`; may include `warning` per readme) |
| 10 | `server_rule` | S→C | `rule` string, `boolean` bool, `integer` i32, `float` f32, `string` string |
| 11 | `server_update` | S→C | `server` string |
| 12 | `staff_mods` | S→C | `mod` string, `state` bool |
| 13 | `teammates` | S→C | `leaderPresent` bool, [if present `leader` UUID], `lastMs` i64, `players` array<{`player` UUID, `posMap` array<{`key` string, `value` f64}>}> (gist says `key` is `double`, Solar-Tweaks says `string` — schema disagreement, flag for probe) |
| 14 | `title` | S→C | `type` string, `message` string, `scale` f32, `displayTimeMs` i64, `fadeInTimeMs` i64, `fadeOutTimeMs` i64 |
| 15 | `update_world` | S→C | `world` string |
| 16 | `voice` | C→S | `senders` array<UUID> (varint count), `blob` ByteArray |
| 17 | `voice_channel` | C→S | `channel` UUID, `name` string, `players` array<{`player` UUID, `displayName` string}> |
| 18 | `voice_channel_remove` | C→S | `channel` UUID |
| 19 | `voice_channel_update` | C→S | `status` varint, `channel` UUID, `uuid` UUID, `name` string |
| 20 | `world_border` | S→C | `idPresent` bool, [if present `id` string], `world` string, `cancelsExit` bool, `canShrinkExpand` bool, `color` i32, `minX/minZ/maxX/maxZ` f64 |
| 21 | `world_border_remove` | S→C | `id` string |
| 22 | `wolrd_border_update` (typo in sources) | S→C | `id` string, `minX/minZ/maxX/maxZ` f64, `durationTicks` i32 |
| 23 | `waypoint_add` | Shared (S→C used) | `name` string, `world` string, `color` i32, `x/y/z` i32, `forced` bool, `visible` bool |
| 24 | `waypoint_remove` | Shared (S→C used) | `name` string, `world` string |
| 25 | `ghost` | S→C | `addGhostList` array<UUID> (varint count), `removeGhostList` array<UUID> |
| 26 | `emote_broadcast` | Shared (S→C broadcast) | `player` (uuid) UUID, `emoteId` i32 |
| 28 | `boss_bar` | S→C | `action` varint; if `action==0`: `text` string, `health` f32 |
| 29 | `world_border_create_new` | S→C | same body as `world_border` (`id` optional string, world, cancelsEntry/cancelsExit/canShrinkExpand, color, bounds) |
| 30 | `world_border_update_new` | S→C | `id` string, bounds, `durationTicks` i32, `cancelsEntry` bool, `cancelsExit` bool, `color` i32 |
| 31 | `mod_settings` | S→C | `settings` string — a **JSON string** mapping mod name → `{enabled: boolean, properties: {...}}` (see `LCPlayer.sendModSettings`; example key `"Coordinates"`, `"textHotKey"`) |

No IDs 27 or ≥32 are defined in any public schema found. `[COM]` gist/`mapper.js`/`LCPacket.java`. Known schema disagreements across community sources: `teammates.posMap` entry `key` type (`double` in gist vs `string` in Solar-Tweaks); `world_border` id 20 omits `cancelsEntry` in the gist while id 29 `world_border_create_new` includes it (both include `cancelsExit`, `canShrinkExpand`, `color`, bounds). Probe these before byte-exact legacy reimplementation. `LCPlayer` helper usage of `mod_settings` writes `JSON.stringify({[mod]: {enabled, properties}})`; `staff_mods` sends `"XRAY"`; `server_rule` helper uses keys `minimapStatus`, `serverHandlesWaypoints`, `competitiveGame`, `shadersDisabled`, `legacyEnchanting`, `voiceEnabled`, `legacyCombat` with `MiniMapStatus` `NEUTRAL`/`FORCED_OFF`. `[COM]` `src/LCPlayer.js`, `src/constants.js`.

### 3.3 Byte-level: `emote_broadcast` (id 26)

Wire bytes (total 21 bytes for id 26):

| Offset | Size | Field | Encoding |
|---:|---:|---|---|
| 0 | 1 | message id = 26 | unsigned LEB128 varint → `0x1A` |
| 1 | 16 | player UUID | raw 16 bytes (`writeUUID`; Java `UUID` big-endian msb then lsb; equivalent to two big-endian longs) |
| 17 | 4 | emoteId | signed 32-bit big-endian `int` (`writeInt`) |

Sources: `[COM]` `FYAH2211/BukkitAPI-NetHandler/src/main/java/com/lunarclient/bukkitapi/nethandler/shared/LCPacketEmoteBroadcast.java` (`writeUUID(uuid); buf.writeInt(emoteId)`), `[COM]` `MinecraftJS/LunarBukkitAPI/src/protocol/shared/EmoteBroadcastPacket.ts` (`id = 26; writeUUID; writeInt`), `[COM]` `Solar-Tweaks/minecraft-protocol-lunarclient/src/packets/shared/emote_broadcast.js` (`UUID`, `i32`), gist `lunar.js`.

- **Direction / relay:** listed as "shared" in schemas, but public usage is **server → client(s)**: the plugin broadcasts the emote packet to Lunar clients (TewPingz `performEmote` sends the 21-byte payload via `sendPluginMessage` to every authenticated player, or only the actor; old channel name `"Lunar-Client"`). `[COM]` `TewPingz/LunarClientAPI/.../LunarClientImplementation.java`.
- **Modern status:** community libraries mark it obsolete: `MinecraftJS/LunarBukkitAPI` annotates `EmoteBroadcastPacket` with `@deprecated Packet not handled by the official Lunar Client`; `FYAH2211` `handleEmote` says *"Deprecated entirely from a time when Emotes went through the server… DO NOT ATTEMPT TO IMPLEMENT."* `[COM]` <https://github.com/MinecraftJS/LunarBukkitAPI/blob/master/src/protocol/shared/EmoteBroadcastPacket.ts>, <https://github.com/FYAH2211/BukkitAPI/blob/master/src/main/java/com/lunarclient/bukkitapi/LunarClientDefaultNetHandler.java>. Whether an older 1.8.9 Lunar build still renders id 26 is `[UNVERIFIED]` (probe P2 in section 8).
- **Legacy emote IDs (historical, 2020 API):** enum 0..57 — `WAVE(0), HANDS_UP(1), FLOSS(2), DAB(3), T_POSE(4), SHRUG(5), FACEPALM(6), FRESH(7), HYPE(8), SQUAT_KICK(9), L_DANCE(10), TIDY(11), FREE_FLOW(12), SHIMMER(13), GET_FUNKY(14), GUN_LEAN(15), GANGAM_STYLE(16), SALUTE(17), BITCHSLAP(18), BONGO_CAT(19), BREATHTAKING(20), DISGUSTED(21), EXHAUSTED(22), PUNCH(23), SNEEZE(24), THREATENING(25), WOAH(26), BONELESS(27), BEST_MATES(28), DEFAULT(29), DISCO_FEVER(30), ELECTRO_SHUFFLE(31), FLOSS_2(32), INFINITE_DAB(33), ORANGE_JUSITCE(34), SKIBIDI(35), … YES(57)`; `-1` cancels. `[COM]` `TewPingz/LunarClientAPI/API/src/main/java/net/mineaus/lunar/api/type/Emote.java`, `EmoteCommand.java`. **Do not assume this enum matches 2026 Apollo emote IDs**; docs' Apollo example `.id(56)` shows IDs are still in the same numeric range but the enum is old. `[INF]`.

### 3.4 Legacy "cosmetic-related" messages

- **`lunarclient:pm` has no cosmetic equip/broadcast message** in any public schema. Cosmetics in the legacy era were delivered by the Lunar WebSocket, not the Minecraft server (see section 3.5, packets `PlayerInfo` id 8, `ApplyCosmetics` id 20, `GiveEmotes` 57, `PlayEmote` 51, `DoEmote` 39, `EquipEmotes` 56).
- `mod_settings` (31) and `staff_mods` (12) are the only nearby "client feature" legacy messages; they do not touch cosmetics.

### 3.5 Legacy WebSocket (2022 era, `assetserver.lunarclientprod.com`) — verified packet layouts

Sources: `[COM]` `nealol/LunarSocket` (fork of the removed `Solar-Tweaks/LunarSocket`, commit `def5425`, 2022-04-05, GPL-3.0) <https://github.com/nealol/LunarSocket>, `doc/protocol.md`, `src/packets/*.ts`, `src/index.ts`, `src/Player.ts`; `[COM]` `PringlePot/LCWebsocket` (archived; Java) <https://github.com/PringlePot/LCWebsocket>; `[COM]` `Solar-Tweaks/minecraft-protocol-lunarclient` (README links the original protocol doc).

- **Endpoint:** `wss://assetserver.lunarclientprod.com/connect` (PringlePot `Websocket.java`; LunarSocket proxy connects to same).
- **Handshake:** HTTP upgrade headers, lower-cased in LunarSocket: `accountType` (`MOJANG`), `version` (`v1_8`), `gitCommit`, `branch`, `os`, `arch`, `launcherVersion`, `username`, `playerId` (UUID), `Authorization` (JWT from authenticator), `clothCloak`, `hwid`, plus `hatHeightOffset`, `lunarPlusColor`, `protocolVersion`, `showHatsOverHelmet`, `showHatsOverSkinlayer`. **LunarSocket rejects any connection whose `protocolVersion !== "5"`.** `[COM]` `index.ts`, `Player.ts`.
- **Auth flow:** `wss://authenticator.lunarclientprod.com` WebSocket; JSON messages with `packetType`: `SPacketEncryptionRequest` (public key + random bytes; client calls Mojang `joinServer` with Minecraft session and replies `CPacketEncryptionResponse` encrypted shared key+nonce) → `SPacketAuthenticatedRequest` carries `jwtKey`; that JWT is passed as `Authorization` to the assets socket. `[COM]` `PringlePot/LCWebsocket/src/main/java/me/pringles/lcwebsocketclient/auth/AuthWebsocket.java`, `auth/packet/auth/*`.
- **Framing:** binary WS message = `varint packetId` + payload. Registry (`AssetsPacket.java`): 1 `SPacketAuthentication`, 2 `ShPacketConsole`, 3 `SPacketFormattedConsoleOutput`, 4 `SPacketConnection`, 5 `ShPacketMessage`, 6 `ShPacketStatusUpdate`, 7 `SPacketBulkFriends`, 8 `SPacketCosmetics` (later `PlayerInfo`), 9 `ShPacketFriendRequest`, 16 `SPacketFriendUpdate`, 17 `ShPacketFriendRemove`, 18 `ShPacketFriendUpdate`, 21 `ShPacketFriendRequestUpdate`, 57 `SPacketEmotes`, 64 `CPacketMods`.
- **LunarSocket `doc/protocol.md` table** ("Bound to Server" = client→Lunar; "Client" = Lunar→client):

| ID | Name | Bound | Payload |
|---:|---|---|---|
| 2 | ConsoleCommand | Server (C→S) | `command: string` |
| 3 | Notification | Client (S→C) | `title: string, message: string` |
| 4 | FriendList | Client | `consoleAccess, requestsEnabled, onlineMapSize, offlineMapSize, onlineMap[], offlineMap[]` |
| 5 | FriendMessage | Client | `uuid, message` |
| 6 | JoinServer | Server | one `0x00` byte then `ip: string` (`JoinServerPacket.ts`) |
| 8 | PlayerInfo | Client | see below |
| 9 | FriendRequest | Server | `uuid, username` |
| 20 | ApplyCosmetics | Server | `cosmetics: Array<{id, equipped}>, update: boolean` |
| 21 | FriendResponse | Client | `added: boolean, uuid: string` |
| 33 | ForceCrash | Client | (no schema) |
| 39 | DoEmote | Server | `id: int` |
| 51 | PlayEmote | Client | `uuid: UUID, id: int` |
| 56 | EquipEmote(s) | Server | `emotes: Array<int>` |
| 57 | GiveEmotes | Client | `owned: Array<int>, equipped: Array<int>` |
| ≥64 | (unassigned in doc; PringlePot has 64 CPacketMods) | — | — |

- **`PlayerInfo` (id 8, S→C)** exact write/read order from `LunarSocket/src/packets/PlayerInfoPacket.ts`: `uuid` (16 raw bytes), `varint cosmeticsLength`, repeated `{ varint id, boolean equipped }`, `int color`, boolean `unknownBooleanA`, boolean `premium`, boolean `clothCloak`, boolean `unknownBooleanC`, boolean `unknownBooleanD`, `varint mapSize`, repeated `{ int key, long value }`, `int plusColor`.
- **`ApplyCosmetics` (id 20, C→S)** from `ApplyCosmeticsPacket.ts`: `int cosmeticsLength`, repeated `{ long id, boolean equipped }`, `boolean update`. (Note: uses `int` count + `long` ids here, unlike `PlayerInfo`'s varint count/ids; the TypeScript code is unverified reverse engineering — flag the discrepancy.)
- **`GiveEmotes` (id 57, S→C)** from `GiveEmotesPacket.ts`: `varint ownedCount`, owned ids (varint), `varint equippedCount`, equipped ids (varint), then a literal trailer byte `0x44`. PringlePot `SPacketEmotes.read` instead reads `n = varint`, then `n` ids for list1, then **another `n`** ids for list2 (no trailer) — likely a buggy/older variant. Flag as `[UNVERIFIED]` byte-layout detail.
- **Emote relay in the legacy proxy (`Player.ts`):** `doEmote` id 39 from client is forwarded to the real Lunar server if the client owns the emote id (or id `-1` = cancel); otherwise the proxy calls `playEmote(id)` which constructs `PlayEmote{uuid, id}` (id 51) and broadcasts it to every proxied player currently on the same `server` value (tracked from `JoinServer` id 6). So even in 2022, peer emote broadcasts were **server/websocket-brokered**: Lunar's real server fans out `PlayEmote` (51) to clients; the proxy emulates that fan-out for unowned fake emotes. `[COM]` `src/Player.ts`.
- **How peers get cosmetics in this model:** `PlayerInfo` is per-UUID and includes `Array<{id, equipped}>` plus color/premium/clothCloak/flags/map/plusColor — the proxy rewrites its own player's `PlayerInfo` with fake cosmetic IDs/emote lists (`cosmetics.fake`, `emotes.owned.fake`) to test giving cosmetics/emotes. `[COM]` `Player.ts`.

### 3.6 Legacy vs Apollo — versioning and discrepancies

| Aspect | Legacy `lunarclient:pm` | Apollo (`lunar:apollo` / `apollo:json`) |
|---|---|---|
| First public appearance | LunarClientAPI (2020), BukkitAPI-NetHandler (2021), gist (2021–22) | Repo commits from 2022-07, **v1.0.0 released 2023-10-14** `[SRC]` GitHub releases |
| Encoding | Hand-rolled varint ID + big-endian fields; schema via community Protodef | Protobuf `Any`; JSON variant via `JsonFormat` |
| Registration trigger | Client registers `lunarclient:pm`; server sends plugin messages | Client registers `lunar:apollo`/`apollo:json`; **in 2026 source, a server REGISTER containing any of `lunar:apollo`, `apollo:json`, `lunarclient:pm` also triggers the Apollo `PlayerHandshakeMessage`** `[PUB]` `PluginMessageHandler.method5` |
| Official status | Maven legacy artifacts `com.lunarclient:BukkitImpl`, `com.lunarclient:bukkitapi`, `com.lunarclient:bukkitapi-nethandler` "only available for backwards compatibility. All new development should use Apollo" `[DOC]` <https://lunarclient.dev/maven-repository> | Current; MIT-licensed API; 35 public + 2 private modules |
| Emote broadcast | id 26 `emote_broadcast{UUID,i32}`; community libs mark it deprecated/"not handled by official client" | No emote-broadcast message in Apollo. Only `StartNpcEmoteMessage` (NPC UUID LSB 0, private). Player emotes use account WebSocket `EmoteService` |
| Cosmetics | No plugin-channel messages; WebSocket `PlayerInfo`/`ApplyCosmetics` + `PlayerCosmeticsPush` | NPC-only private module; real player cosmetics via WebSocket `cosmetic.v2` |
| Voice | Legacy `lunarclient:pm` ids 0–2, 16–19; FYAH2211 marks voice "do not implement / may return" | Not in Apollo |

---

## 4. Cosmetics / emote sync architecture (modern 2026)

Sources for this section are primarily `[PUB]` `Lopesnextgen/LunarClient` files (paths under <https://github.com/Lopesnextgen/LunarClient/blob/main/>):
`src/reference/java/com/moonsworth/lunar/client/util/net/ServiceEndpoints.java`, `network/websocket/AssetServerClient.java`, `network/websocket/WebSocketRpcChannel.java`, `network/websocket/WebSocketClientHandler.java`, `framework/Client.java`, `framework/listener/PlayerCosmeticsSubscription.java`, `cosmetics/CosmeticManager.java`, `cosmetics/emote/EmoteManager.java`, `cosmetics/SprayManager.java`, `cosmetics/CosmeticRenderFilter.java`, `network/apollo/ApolloModuleManager.java`, `network/apollo/CosmeticApolloHandler.java`, and `libs/lunarclient-protocol.jar` (generated protobuf classes for `com.lunarclient.websocket.*`). This is a public deobfuscation archive, not official documentation; treat field names as accurate-to-snapshot and verify against live traffic before hard-coding.

### 4.1 Endpoints and service discovery (`ServiceEndpoints.java`)

| Purpose | Production | Staging (`devServices=yes`) | Accessor (obfuscated name) |
|---|---|---|---|
| Authenticator WS | `wss://authenticator.lunarclientprod.com` | `wss://authenticator.lunarclientdev.com` | `method5` |
| Asset/WebSocket server | `wss://websocket.lunarclientprod.com` | `wss://websocket.lunarclientdev.com` | `method6` |
| HTTP API | `https://api.lunarclientprod.com` | `https://api.lunarclientdev.com` | `method7` |
| Texture CDN | `https://textures.lunarclientcdn.com/file/` | — | constant |
| Skins / third-party cache | `https://skins.mcstats.com`, `https://thirdpartycache.lunarclientprod.com` | staging variants | `method3`/`method4` |

Legacy (2022): authenticator `wss://authenticator.lunarclientprod.com` JSON flow; assets `wss://assetserver.lunarclientprod.com/connect` (section 3.5). Modern asset path is `/game` on `websocket.lunarclientprod.com`. `[PUB]` vs `[COM]`.

### 4.2 Authentication and socket open (documented from source)

1. Game/launcher obtains a Lunar JWT by connecting to `wss://authenticator.lunarclientprod.com/game` with WebSocket headers `Accept: application/x-protobuf`, `User-Agent: Lunar Client <version>`, `X-Initiator: <initiator>`, `sentry-trace`. On open it sends `lunarclient.authenticator.v1.ServerboundWebSocketMessage{hello: HelloMessage{identity: UuidAndUsername{...}, initiator}}`. Server replies `ClientboundWebSocketMessage{ encryption_request | auth_success }`; client handles `EncryptionRequestMessage` and on `AuthSuccessMessage` receives the JWT. `[PUB]` `WebSocketClientHandler.java`.
2. Asset socket connects to `wss://websocket.lunarclientprod.com/game` (headers `sentry-trace`, `User-Agent: Lunar Client <version>`). In `onOpen` it sends **one raw binary WebSocket frame = serialized `lunarclient.websocket.handshake.v1.Handshake`** (not wrapped in `ServerboundWebSocketMessage`). No further request/response handshake before pushes arrive. `[PUB]` `AssetServerClient.java` lines around constructor/onOpen.
3. `Handshake` field names (from generated descriptor strings in `lunarclient-protocol.jar`): `identity` (MinecraftIdentity: `player`, `type`, `authenticator_jwt`, `skins`, `capes`, `attributes`, `created_at`, `name_change`, `owns_bedrock_edition`), `launcher_version`, `installation_id`, `hwid`, `overwolf_muid`, operating_system, operating_system_release, cpu_architecture, language, canary_token, overwolf_muid, plus oneof `game_handshake` / `launcher_handshake`. `GameHandshake`: `minecraft_version`, `lunar_client_version`, `location`, `ichor_modules`, `installed_mods`, `modpack`, `gl_extensions`, `launch_id`, `gpu memory (nvidia/mesa)`, `settings`, `lunar_client_ui_version`. `[PUB]` `Client.method5()` builds it with launcher semver, installation ID, OS, language, Minecraft version enum, Lunar branch/commit/semver, location, Ichor modules, installed mods, modpack IDs, GL extensions, launch ID, UI version.

### 4.3 RPC framing after open

- Client → server: binary frame = serialized `lunarclient.websocket.protocol.v1.ServerboundWebSocketMessage` with fields `request_id` (bytes; ASCII decimal string of an incrementing `AtomicInteger`), `service` (fully-qualified service name, e.g. `lunarclient.websocket.emote.v1.EmoteService`), `method` (e.g. `useEmote`), `input` (serialized request message bytes). Implemented as a protobuf `RpcChannel`; pending requests cached 1 minute. `[PUB]` `WebSocketRpcChannel.java`.
- Server → client: binary frame = `ClientboundWebSocketMessage`, oneof `contents`: `rpc_response` (`WebSocketRpcResponse{request_id=1 bytes, output=2 bytes}`) or `push_notification` (`google.protobuf.Any`, unpacked by type URL against a handler map). Unknown push types are logged ("Failed to find handler for push notification …") and dropped. `[PUB]` `AssetServerClient.onMessage`, `WebSocketRpcChannel.method1`.
- `onMessage(String)` is empty — all traffic is binary protobuf. `[PUB]`.

### 4.4 Cosmetic / emote / spray services and who receives what

Service and message names below exist as generated classes in the public `libs/lunarclient-protocol.jar` (packages `com.lunarclient.websocket.emote.v1`, `...spray.v1`, `...cosmetic.v1`, `...cosmetic.v2`, `...subscription.v1`, `...apollo.v1`, `...handshake.v1`, `...protocol.v1`). Field lists are from generated descriptor constant-pool strings (`*_FIELD_NUMBER` + getters) and usage in `AssetServerClient.java`.

| Service (full name implied by package) | Messages found | Who / what |
|---|---|---|
| `lunarclient.websocket.emote.v1.EmoteService` | Requests: `UseEmoteRequest{emote_id, emote_metadata, emote_soundtrack_url, emote_jam_id}`, `StopEmoteRequest`, `UpdateEquippedEmotesRequest{equipped_emotes}`; Responses: `UseEmoteResponse{status}` (statuses seen in code: `STATUS_OK`, `STATUS_EMOTE_NOT_OWNED`, `STATUS_ILLEGAL_SOUNDTRACK`), `StopEmoteResponse`, `UpdateEquippedEmotesResponse`; also `LoginRequest/Response`; Pushes: `UseEmotePush{player_uuid, emote_id, emote_metadata, emote_soundtrack_url, emote_jam_id}`, `StopEmotePush{player_uuid}`, `RefreshEmotesPush`; models `OwnedEmote{emote_id, granted_at, expires_at, recommended_jams, gift_info}`, `EquippedEmote{emote_id, slot_number, attached_jam_id}`, `RecommendedJam` | Client's own emote play: `EmoteManager` calls `useEmote(UseEmoteRequest{...})` over WebSocket; Lunar server validates ownership/status and fans out `UseEmotePush` to other Lunar clients. Receiving client (`AssetServerClient.method53`) resolves `player_uuid` in world and starts emote with `emote_metadata`, soundtrack URL, jam id. `StopEmotePush` stops it. `RefreshEmotesPush` reloads owned/equipped emote data. |
| `lunarclient.websocket.spray.v1.SprayService` | `UseSprayRequest{spray_id, pos, facing, rotation}` → `UseSprayResponse`; `RemoveSprayRequest` → `RemoveSprayResponse`; `UpdateEquippedSpraysRequest/Response`; `LoginRequest/Response`; Pushes: `UseSprayPush{player_uuid, spray_id, pos, facing, rotation, max_active_sprays}`, `RemoveSprayPush{player_uuid, pos}`, `RefreshSpraysPush`; models `OwnedSpray`, `EquippedSpray` | `SprayManager` calls `useSpray(UseSprayRequest)`; server broadcasts `UseSprayPush`; receiver validates range (`blockInteractionRange * 1.6`) and renders if sprays enabled; `RemoveSprayPush` removes by player + position. |
| `lunarclient.websocket.cosmetic.v2.CosmeticService` (and v1) | Requests: `LoginRequest/Response`, `CreateOutfitRequest`, `UpdateOutfitRequest`, `DeleteOutfitRequest`, `SelectOutfitRequest`, `FavoriteCosmeticRequest`, `UnfavoriteCosmeticRequest`, `SetCosmeticOwnershipVisibilityRequest`, `UpdateLunarPlusColorRequest`, `LoadTabLogosRequest`; Pushes: `PlayerCosmeticsPushV2{player_uuid, logo_color, logo_always_show, plus_color, conditional_cosmetics[], default_cosmetics[], badge_id, outfit_uuid}`, `RefreshCosmeticsPush`; `EquippedCosmetic{cosmetic_id, geckolib_metadata, cloth_cloak, show_over_skin_layer, show_over_helmet, show_over_chestplate, show_over_leggings, show_over_boots, hat_height_offset, flip_arm}`; `PlayerCosmeticsPushV2.ConditionalCosmetics{equip_condition, cosmetics[]}`; conditions include `ServerCondition`, `DimensionCondition`, `BiomeTemperatureCondition`, `WeatherCondition`, `TimeCondition`, `MovementStateCondition`, `InLiquidCondition`, `OnFireCondition`, `RadioPlayingCondition`, `PassengerOfEntityCondition` | Own account: `CosmeticService.login` returns owned cosmetics/outfits; outfit/favorite/visibility/Lunar+ color mutations. Other players: client subscribes via `SubscriptionService.subscribeV2(SubscribeV2Request{target_uuids})` for players entering the world (150 ms tick batching), receives `PlayerCosmeticsPushV2` lists; `unsubscribe` on leave (750 ms batching). `PlayerCosmeticsPushV2` includes equipped cosmetic IDs + all option flags above, badge id, logo/Plus colors, and conditional cosmetics. `CosmeticManager.method9` applies it. |
| `lunarclient.websocket.subscription.v1.SubscriptionService` | `SubscribeRequest/Response`, `SubscribeV2Request{target_uuids}/Response`, `UnsubscribeRequest{target_uuids}/Response` | Drives per-world player cosmetic subscriptions (see `PlayerCosmeticsSubscription.java`: non-self, non-NPC players only). |
| `lunarclient.websocket.apollo.v1.ApolloService` | `TrackFeatureAdoptionRequest/Response` | Analytics for Apollo feature use; also WebSocket `checkAuthorizedFeatures` call returning scopes + associated cosmetic/emote/spray IDs (used by Apollo cosmetic gating; exact service/method name for `checkAuthorizedFeatures` not recovered in source, only call site in `ApolloModuleManager.method23`). |
| Other services seen in imports | `friend.v1.FriendService`, `conversation.v1.ConversationService`, `badge.v1.BadgeService`, `notification.v1.NotificationService`, `radio.v1.RadioService`, `store.v1.StoreService`, `jam.v1.JamService`, `hostedworld.v1.HostedWorldService`, `marker.v1.MarkerService`, `heartbeat.v1.HeartbeatService`, `analytics.v1.AnalyticsService`, `screenshot.v1.ScreenshotService`, `server.v1.ServerService`, `serverdiscovery.v1.ServerDiscoveryService`, `skyblock.v1.SkyblockService`, `promotion.v1.PromotionService`, `liveexperience.v1.LiveExperienceService`, `legacyapi.v1.LegacyApiService`, `tebex/openCheckout`, `paynow`, `performance.v1.PerformanceService`, `socials.v1.SocialsService` | Broader account/social surface; not needed for parity layer 1. |

### 4.5 End-to-end flows (documented/source-verified vs inferred)

**A. Lunar player equips a cosmetic and other Lunar players see it**
`[PUB]`-documented: client calls Cosmetics v2 mutation (`SelectOutfit`, etc.) or Lunar app changes ownership → server pushes `RefreshCosmeticsPush`/`PlayerCosmeticsPushV2` → every Lunar client subscribed to that UUID receives the push and `CosmeticManager` renders. `[INF]` The server subscription response is per-target UUID; no Minecraft-server involvement.

**B. Lunar player plays an emote**
`[PUB]`-documented: user triggers owned emote → client sends `EmoteService.UseEmoteRequest` over WS (with optional jam/soundtrack) → Lunar backend rejects unowned (`STATUS_EMOTE_NOT_OWNED`) or illegal soundtrack → on OK Lunar fans out `UseEmotePush` to subscribed/same-session clients → each client renders on the matching UUID; local client also applies via same handler path. `StopEmoteRequest`/`StopEmotePush` stops. `[PUB]` `EmoteManager.java` + `AssetServerClient.method53/54`. `[INF]` The exact fan-out audience (friends only vs everyone in same world/session) is server-side policy; client subscribes to all non-NPC players in its world, so likely same-world/session scope, but not provable from client source.

**C. Server sends Apollo NPC cosmetics/emotes/sprays**
`[DOC]` + `[PROTO]` + `[PUB]`: server (approved for private `cosmetic` module) sends `EquipNpcCosmeticsMessage`/`StartNpcEmoteMessage`/`DisplaySprayMessage` via `lunar:apollo` or `apollo:json` to selected recipients → client requires `npc_uuid.low64 == 0`, requires `CosmeticRenderFilter` scope + id allowlist from `checkAuthorizedFeatures(serverIp)` → renders on the fake player/NPC entity with that UUID. `Remove*`/`Reset*` undo. Sprays are tied to loaded chunks. `[PUB]` `CosmeticApolloHandler.java`, `CosmeticRenderFilter.java`.

**D. Real player cosmetics on a non-Lunar client (our ojbs client)**
Not provided by any Minecraft-server protocol. Only public signal: HTTP API appearance (`GET /v1/user/{uuid}/appearance`) gives equipped cosmetic IDs/names/categories/image URLs (60 s cache). No options, no emotes, no sprays, no owned list. `[DOC]` OpenAPI. `[INF]` Everything else would require either unauthorized Lunar WebSocket access (JWT-bound) or scraping undocumented endpoints, both outside public scope and Terms.

### 4.6 Public asset/catalogue observations (from the archive only; reference, not for reuse)

- `libs/lunar-assets/textures/assets/lunar/cosmetics.json` in the public archive: **5,582 entries**; fields include `id, name, resource, category, indexType, morph, morphDuration, geckolibCosmetic, special, animated, hideOnProfileExternal, colors[], tags[], releasedAt, scalable`. Categories (counts): `cloak 2660, hat 491, bandanna 449, pet 449, dragon_wings 415, mask 255, suits 210, backpack 159, bodywear 101, shoes 97, auras 66, neckwear 61, shields 43, belts 40, glasses 39, companion 31, wristwear 10, shovel 3, sword 2, hand 1`. `[PUB]` `libs/lunar-assets/textures/assets/lunar/cosmetics.json`.
- `sprays.json` in that snapshot has **5 entries** (ids 69 Lunar (Gold), 68 Lunar+, 67 Astro, 34 Rocket, 1 FX's Logo); fields `id, name, resource, canCover, animated, glowing, particleColor, width, height, offsetX/Y, durationTicks, durationMilliseconds`. It may be a partial/stale client asset in the archive; do not treat as complete server catalogue. `[PUB]` + `[UNVERIFIED]`.
- `src/main/resources/assets/lunar/emotes/emotes.json` holds emote model/action mesh references for the renderer, not an ID→name table. `[PUB]`.
- Apollo docs use cosmetic IDs like `434`, `3654`, `5095`, `3`, `3977` and emote `56` as examples; these are not a complete mapping. `[DOC]`.

---

## 5. Third-party compatibility projects

| Project | Lang / license / snapshot | What it solved | Useful patterns (summarized) | Limits / caveats |
|---|---|---|---|---|
| [LunarClient/Apollo](https://github.com/LunarClient/Apollo) | Java / MIT / `1.3.0`, commit `6aea5f9` 2026-12-02 | Official server API, 35 public modules + private cosmetic/modstatus; lightweight JSON and protobuf examples; proto artifacts | Reference for canonical envelope/channel handling, `NetworkOptions`, per-module impls, `apollo:json` and `lunar:apollo` examples | Does not contain client code or cosmetic assets; private modules gated server-side and client-side. |
| [nealol/LunarSocket](https://github.com/nealol/LunarSocket) (fork of delisted Solar-Tweaks/LunarSocket; original URL 404 at recon) | TypeScript / GPL-3.0 (package.json) / commit `def5425` 2022-04-05 | Reverse-proxied legacy Lunar WebSocket; protocol doc for legacy binary WS packets (protocolVersion 5); intercept/rewrite to grant fake emotes/cosmetics; same-server `PlayEmote` broadcast | `doc/protocol.md`; per-packet classes; proxy pattern `Lunar Client ↔ local WS ↔ real Lunar WS`; relay logic keyed by server | Stale: targets `assetserver.lunarclientprod.com/connect`, protocolVersion 5, 2022 binary packet IDs. Modern server uses protobuf RPC over `/game`. |
| [PringlePot/LCWebsocket](https://github.com/PringlePot/LCWebsocket) | Java / no license declared in repo / archived, README updated 2026-04 | Console client for legacy Lunar WebSocket; documented old authenticator JSON + Mojang `joinServer` → JWT → assets socket; packet IDs/classes (`SPacketCosmetics`=8, `SPacketEmotes`=57, `CPacketMods`=64, etc.) | Auth flow details (encryption request/response, `joinServer`, JWT as `Authorization` header); registry map in `AssetsPacket.java`; shows handshake headers | README explicitly: *"Lunar has updated their websocket to use protobuf. This means this version does not work anymore."* Some packet readers buggy/incomplete. |
| [Solar-Tweaks/minecraft-protocol-lunarclient](https://github.com/Solar-Tweaks/minecraft-protocol-lunarclient) | JavaScript / MIT / archived 2022-08 | Protodef scheme for `lunarclient:pm` on top of `node-minecraft-protocol`; high-level `LCPlayer` helpers (waypoints, notification, teammates, cooldown, staff mods, server rules, mod settings) | `src/packets/mapper.js`, per-message schema files, `LCPlayer.js` examples; channel registration using `REGISTER` + `\0` | Deprecated by README in favor of `MinecraftJS/LunarBukkitAPI`; does not implement emote broadcast helper; pre-Apollo only. |
| [MinecraftJS/LunarBukkitAPI](https://github.com/MinecraftJS/LunarBukkitAPI) | TypeScript / MIT / last commit 2022-09-24 | Complete typed legacy `lunarclient:pm` protocol library + `LunarClientPlayer` helpers; constants for channel names, ServerRule, StaffMod, large `LunarClientMod` ID enum | `src/constants.ts` channel names (`lunarclient:pm`, old `Lunar-Client`, `transfer:channel`), mod config key list; `EmoteBroadcastPacket.ts` explicitly marks id 26 deprecated and not handled by official client; protocol packet readers/writers | Legacy only; no Apollo; emote broadcast known-dead. |
| [FYAH2211/BukkitAPI-NetHandler](https://github.com/FYAH2211/BukkitAPI-NetHandler) + [FYAH2211/BukkitAPI](https://github.com/FYAH2211/BukkitAPI) | Java / no license declared / 2021 forks of official legacy API | Full legacy `LCPacket` registry + read/write for all ids (incl. `LCPacketEmoteBroadcast`, voice); Bukkit API layer | `LCPacket.java` central ID map; `ByteBufWrapper`; `LCNetHandlerClient`; default handler comments mark emote broadcast, client voice, voice as "do not implement" | Legacy/archived-era; voice + emote not functional; pre-Apollo. Original official repos `LunarClient/BukkitAPI-NetHandler`, `LunarClient/BukkitImpl` are listed on lunarclient.dev but GitHub API returned not found/removed at recon. |
| [TewPingz/LunarClientAPI](https://github.com/TewPingz/LunarClientAPI) | Java / no license declared / archived 2020-12 | Earliest community API; shows 2020 wire format of emote broadcast under old channel `Lunar-Client` (id byte 26 + UUID + int), notification, title, etc. | `LunarClientImplementation.performEmote` builds 21-byte payload and sends via `sendPluginMessage` to actors; `Emote` enum 0..57; `LunarClientAPI.MESSAGE_CHANNEL = "lunarclient:pm"` in later versions | Pre-Apollo, community-maintained, no license; old channel name `"Lunar-Client"`. |
| [Oxtaly/lunar-apollo-protobuf](https://github.com/Oxtaly/lunar-apollo-protobuf) | TypeScript / GPL-3.0 / pushed 2025-12-31 | Node protobufjs encoder/decoder for Apollo messages; downloads BSR protos and bundles them; `decodeMessage(buffer)` resolves `Any` type | Shows how to consume `buf.build/lunarclient/apollo` in JS; `@name` resolution; BSR setup scripts | Library only; no transport/cosmetics logic; GPL-3.0. |
| [TBHGodPro/LC-Apollo-JS](https://github.com/TBHGodPro/LC-Apollo-JS) | TypeScript / ISC / pushed 2025-07-11 | Server-side Apollo in JS: `Player` registers `lunar:apollo`, receives `PlayerHandshakeMessage`, queues packets until handshake, builds `OverrideConfigurableSettingsMessage`, waypoint/team/cooldown/staffmod/glow/notification builders | `src/Player.ts` shows handshake-gated queue pattern and `Any.pack(packet).toBinary()`; depends on `@buf/lunarclient_apollo.bufbuild_es` | Server-side only; no cosmetics in README exports; not a client. |
| [Logixel/Lunar-Client-Notifications-for-Fabric](https://github.com/Logixel/Lunar-Client-Notifications-for-Fabric) | Java / README says MIT but `LICENSE.txt` says "All rights reserved" / Fabric 1.21.11 | Intercepts S2C `lunar:apollo` payloads on a vanilla Fabric client and renders `DisplayNotificationMessage` titles/descriptions as native toasts | Registers client S2C custom payload for `Identifier.of("lunar", "apollo")`; string-scans raw bytes for `notification.v1.DisplayNotificationMessage` then extracts `{"...` JSON chunks via brace matching; parses via 1.21.11 `TextCodecs` | Not a real protobuf decode — brittle string heuristic; only notification; 1.21.11 only; license contradiction; no cosmetic handling. |
| [SU4G3/OpSec-Enhanced](https://github.com/SU4G3/OpSec-Enhanced) | Java / GPL-3.0 / 2026-10-28 | Privacy/spoof mod for Fabric/NeoForge. Brand spoof mode sends `lunarclient:v<version>,fabric` (e.g. `v2.22.1-2620`) but blocks all mod channels | README explicitly states it does **not** implement Lunar's proprietary cosmetics protocol behind `lunarclient:pm` that some server plugins check, so those servers can still detect vanilla/Forge; documents Lunar brand version scheme | Brand spoof only; no channel registration; confirms `lunarclient:pm` is a server-side detection/probe signal. |
| [GoldenProxy/GoldenProxy](https://github.com/GoldenProxy/GoldenProxy) | TypeScript / GPL-3.0 / 2024-08 | Multi-purpose Minecraft proxy; lists Lunar channels among client channels it is aware of | `src/consts.ts` `CLIENT_CHANNELS` includes `"lunarclient:pm"` and `"lunar:apollo"`; confirms both channels are registered in the wild | General proxy, not lunar-specific implementation. |
| [Lopesnextgen/LunarClient](https://github.com/Lopesnextgen/LunarClient) | Java / GPL-3.0 for original deobfuscation work; third-party Moonsworth code/assets excluded (NOTICE.md) / snapshot `0c83cbf` 2026-10-05 | Public deobfuscated 1.8.9 tree + bundled protocol lib. Shows current Apollo module handlers, plugin-channel registration, WebSocket auth/handshake/RPC, cosmetics subscription, emote/spray services, render filters | Best single reference for modern client behaviour; `libs/lunarclient-protocol.jar` has generated `com.lunarclient.apollo.*` and `com.lunarclient.websocket.*` classes; `cosmetics.json`/`sprays.json` catalogue metadata | Contains Moonsworth proprietary code/assets; cannot copy code/models/textures into ojbs. Use as behavioural reference only. |
| [LunarClient/lunarclient.dev](https://github.com/LunarClient/lunarclient.dev) | MDX docs source / no license declared / commit `8021399` 2026-11-30 | Docs source for site; `http-api/index.mdx`, `client-brand.mdx`, `maven-repository.mdx` | Authoritative links and legacy artifact list | Docs only; Apollo module docs live in `LunarClient/Apollo/docs`. |

Other public hits worth noting (not cloned/audited in depth): `PointOfPressure/sunset-client` (`client/mixins/sunset/client_spoofer.rs` references `lunar:apollo`), `TBHGodPro/LC-Apollo-JS`, `zhgmx/Moonlight` (`apollo/ApolloHandler.java`), `CultAC/CultAC` (`ClientClassification.java` lunar proto detection), `GoldenProxy`, `envoy-ornithe` `ApolloProtocol.java`. Several search hits are cheat/piracy projects ("unlock every cosmetic", cracked accounts) — deliberately excluded.

---

## 6. Feasibility verdicts and blockers

### 6.1 (a) Seeing other players' Lunar cosmetics on our client

| Path | Feasible? | Blockers / notes |
|---|---|---|
| Receive full cosmetic state the way Lunar clients do (WebSocket `PlayerCosmeticsPushV2`) | **No** | Requires `wss://websocket.lunarclientprod.com/game` authenticated with a Lunar-account `authenticator_jwt` from `wss://authenticator.lunarclientprod.com/game` (`MinecraftIdentity.authenticator_jwt`). It is an account-bound client service, not a server plugin channel. Terms prohibit accessing Services by non-public/automated means, circumventing security, and reverse engineering/derivative use (§2, §3.3–3.6, §9). `[DOC]` Terms; `[PUB]` `WebSocketClientHandler`, `AssetServerClient`. |
| Get cosmetic list/IDs from public HTTP API and render our own version | **Partial** | `GET /v1/user/{uuid}/appearance` returns `cosmetics[{id,name,category,imageUrl}]`, plus rank/badge colors, no auth, 60 s cache. Missing: cosmetic options (hat height/overlays, cloak physics, pet shoulder, body layers), outfits/conditional cosmetics, emotes, sprays, owned list. Image URLs are preview renders, not in-game models. Matching IDs to names requires API call per player; rate limits per IP unpublished (cache + exponential backoff needed). `[DOC]` OpenAPI. |
| Server sends Apollo `EquipNpcCosmeticsMessage` for each real player's UUID | **No** | Client rejects NPC UUIDs whose `low64 != 0` (docs: must be `new UUID(msb, 0L)`). Even for valid NPC UUIDs, current client requires `checkAuthorizedFeatures(serverIp)` + `CosmeticRenderFilter` scope/id allowlist. `[DOC]` cosmetic page; `[PUB]` `CosmeticApolloHandler`. |
| Render Lunar cosmetics on *our* client using Lunar's assets/models | **No (legal)** | Cosmetic Items are licensed for use *within the Services* only; Terms §2/§7/§9 prohibit copying, redistributing, creating derivative works, or use outside the Services; §3.3–3.4 prohibit reverse engineering/modification/derivative works except as permitted by law. Using the public deobfuscation archive's assets/code is not a license. `[DOC]` <https://lunarclient.com/terms>. |
| Render *our own original* cosmetics over other players based on public appearance metadata (e.g., rank/badge, custom capes) | **Feasible (legal-risk lowest)** | Our own models/textures/art. Map by HTTP API IDs/categories to our own catalogue; respect 60 s cache. Fidelity is ours, not Lunar's. |

**Verdict (a):** Cannot achieve true Lunar-cosmetic parity for real players from public protocol. Practical parity layer: (1) HTTP appearance fetch (public, documented) for metadata; (2) optional approved-server Apollo private module only if Lunar grants access, and only for NPC entities (could be used for server-spawned NPCs, not actual player cosmetic sync).

### 6.2 (b) Our user using their own Lunar-owned cosmetics

| Path | Feasible? | Blockers / notes |
|---|---|---|
| Make Lunar's servers/clients treat our user as equipped with Lunar cosmetics | **No** | Equipped cosmetics live in the Lunar account/cosmetic service (`CosmeticService`, `EquipNpc…` is NPC-only). Granting cosmetics to a player requires a **partner API key** (`POST /v1/user/{uuid}/cosmetics`); no self-serve endpoint. Reading appearance is public, but writing/owning is partner-only. `[DOC]` OpenAPI, HTTP API. |
| Import/mirror user's own Lunar look into ojbs | **Partial / legal risk** | `/appearance` gives equipped IDs/names/categories/imageUrl but not per-cosmetic options (those live in `PlayerCosmeticsPushV2`/`EquippedCosmetic` over authenticated WS). Rendering with Lunar's actual art/models is prohibited by Terms §2/§7/§9. Rendering an original ojbs cosmetic that the user selects/unlocks locally is feasible; optionally seed the list from public `/appearance` metadata (IDs/names) without copying Lunar artwork. |
| Use Apollo `copy_local_cosmetics` on an NPC to duplicate "my" look | **Only on approved server** | `EquipNpcCosmeticsMessage{copy_local_cosmetics:true}` copies the *viewing Lunar player's* equipped cosmetics onto an NPC, not onto our client/user, and only if filter grants `RENDER_COSMETICS_EQUIPPED`. No way for a non-Lunar client to define its own Luna-style cosmetic loadout for other Lunar clients. |
| Modify Lunar's local files / inject into Lunar client to unlock cosmetics | **No** | Exactly what Terms §3.3–3.5 prohibit (reverse engineer, modify, circumvent security); also out of scope per task rules (no cracked/pirated assets). |

**Verdict (b):** Our user can only *display* cosmetics in ojbs as ojbs's own cosmetic system. Lunar-owned cosmetics cannot be legitimately "used" inside our client; public API is read-only metadata for what the user already has on Lunar, useful if we build an original-asset look-alike catalogue.

### 6.3 (c) Our emote visible to real Lunar users

| Path | Feasible? | Blockers / notes |
|---|---|---|
| Legacy `lunarclient:pm` id 26 `emote_broadcast{player,uuid; emoteId i32}` sent by server to Lunar clients | **Unreliable / probably dead** | Exact 21-byte layout verified. But community libraries mark the packet deprecated and *not handled by the official Lunar Client* (`MinecraftJS`), and `FYAH2211` says it is from "a time when Emotes went through the server" and "DO NOT ATTEMPT TO IMPLEMENT." Needs live test against the exact 1.8.9 build (`UNVERIFIED`). Even if an old client renders id 26, emote ID mapping is legacy (2020 enum), and modern clients likely ignore it. |
| Apollo `StartNpcEmoteMessage` via approved server | **Yes, conditionally** | Requires: (1) server approved for private `cosmetic` module (contact `apollo@lunarclient.com`, not broadly granted); (2) client `checkAuthorizedFeatures(serverIp)` returns emote scope + `associatedEmoteIds` including the emote id; (3) target is an NPC UUID with `low64==0` present on clients; (4) clients have `CosmeticRenderFilter` scope `RENDER_EMOTES(_ALL)`. This shows an emote on an NPC, not on the real player entity; could be used to "preview" an emote near the player or via a server-side NPC stand-in. Emote metadata supports variants. `[DOC]` + `[PUB]`. |
| WebSocket `EmoteService.UseEmoteRequest` sent by our client as if Lunar | **No** | Needs valid Lunar authenticator JWT tied to Minecraft session + Lunar account, Lunar client handshake, and ownership server-side (`STATUS_EMOTE_NOT_OWNED`); also violates Terms §3.3–3.6 / §9. Not a public protocol for third-party clients. |
| Our own emote system visible to Lunar users via vanilla means | **Feasible** | Vanilla-compatible alternatives (armor stands/pose packets, particles, chat, resource-pack models, player animation packets if client-side modded) work for *all* clients including Lunar. Not Lunar-native emote UI, but reliable and ToS-clean. |

**Verdict (c):** Direct emote broadcast from ojbs to Lunar users is not available through any public current protocol. Only an approved Apollo server using the private cosmetic module (`StartNpcEmoteMessage` on an NPC with LSB 0) gives genuine Lunar-rendered emotes to Lunar users; legacy id 26 is a possible compatibility probe on old builds, not a foundation.

### 6.4 Consolidated blockers

**Technical**
1. Player cosmetic/emote state is account-bound WebSocket data (`websocket.lunarclientprod.com/game`), authenticated via Lunar JWT; not exposed on the Minecraft server connection.
2. Apollo cosmetic module is NPC-only (`low64==0`), private (approval required), and additionally gated client-side by `checkAuthorizedFeatures(serverIp)` + `CosmeticRenderFilter` allowlists.
3. No Apollo message exists for player emote broadcast, spray broadcast by players, or player cosmetic equip. Sending is server→client only.
4. Legacy `lunarclient:pm` emote broadcast (id 26) is deprecated/unhandled by current community descriptions and unverified on modern 1.8.9.
5. Legacy WebSocket protocol (protocolVersion 5, binary) is dead; modern WebSocket is protobuf RPC with handshake fields (HWID, installation ID, JWT, mods, GL extensions) that a third-party client cannot honestly produce.

**Terms / acceptable use / IP** (<https://lunarclient.com/terms>, last updated 2025-10-16; <https://lunarclient.dev/apollo/acceptable-use>)
- §2 License: personal, limited, non-transferable, revocable, non-exclusive; may not access/copy/modify/distribute Services unless authorized; may not reverse engineer/extract source unless authorized or permitted by law; cosmetic items licensed only within Services.
- §3.3–3.5: no reverse engineering/decompiling; no modifying/translating/creating derivative works; no removing/circumventing security features.
- §3.6: no automated access/scraping/bypassing access restrictions to Company resources.
- §7: cosmetic purchase is a license, no ownership; no resale/trade; cosmetic items from one launcher may not be used in another.
- §9: Protected Content includes Cosmetic Items; no derivative works or exploitation outside personal use in the Services.
- Apollo Acceptable Use: private modules reserved for features requiring Lunar infra, exclusivity, or that would compete with the Lunar store; all experiences must comply with Minecraft EULA and Lunar ToS.
- Apollo API code is MIT, but that license covers Apollo plugin code only, not the Lunar client, cosmetic assets, models, textures, or WebSocket services.

**Bottom line for ojbs:** Build parity layers that are independent and ToS-clean:
1. **Apollo server↔client protocol implementation** (binary `lunar:apollo` + JSON `apollo:json`) for public modules (waypoints, border, beam, cooldown, notifications, staff mod unlock UI, team, title, nametag, hologram, transfer/round-trip, mod settings overrides). This gives real interoperability with Lunar users on any server that runs Apollo, using our own renderer inside our client. No private access needed.
2. **Appearance metadata cache** from public HTTP API for display-only rank/badge/cosmetic-name badges in ojbs UI; cache ≥60 s, backoff on 429.
3. **Original cosmetic/emote/spray system** rendered by ojbs (own assets), optionally exchanging via our own plugin channel / server plugin; never claim or render Lunar assets.
4. **Only if Lunar grants private access:** server-side Apollo `cosmetic` integration for NPCs/sprays/emotes visible to Lunar users.

---

## 7. Mod catalogue index (parity checklist)

### 7.1 Apollo public modules (35 docs pages)

`auto_text_hotkey, beam, border, chat, colored_fire, combat, cooldown, entity, glint, glow, heightlimit, hologram, inventory, limb, marker, mod_setting, nametag, nick_hider, notification, pay_now, packet_enrichment, rich_presence, saturation, server_link, server_rule, staff_mod, stopwatch, team, tebex, title, tnt_countdown, totem_counter, transfer, vignette, waypoint`.
Private: `cosmetic`, Mod Status feature of `mod_setting`.
BSR-only/undocumented packages: `button` (shared button model for chat/inventory), `evnt` (EVNT character/cosmetic resource overrides), `pingmarker`, `hud`.

Canonical module option example (`[SRC]` `JsonPacketUtil` / `ProtobufPacketUtil`, `CONFIG_MODULE_PROPERTIES`; `[DOC]` each module page):
- `colored_fire`: `persist-colors-on-unload=false`
- `combat`: `disable-miss-penalty=false`, `disable-block-miss-penalty=false`, `allow-dig-and-use=false`
- `packet_enrichment`: 7 keys `*.send-packet=false` (`player-attack`, `player-chat-open`, `player-chat-close`, `player-inventory-open`, `player-inventory-close`, `player-use-item`, `player-use-item-bucket`)
- `server_link`: `legacy-button-placement="NEW_ROW"`, `modern-button-placement="REPLACE_REPORT_BUGS"`
- `server_rule`: `competitive-game=false`, `competitive-commands=["/server","/servers","/hub"]`, `disable-shaders=false`, `disable-chunk-reloading=false`, `disable-broadcasting=false`, `anti-portal-traps=true`, `override-brightness=false`, `brightness=50`, `override-nametag-render-distance=false`, `nametag-render-distance=64`, `override-max-chat-length=false`, `max-chat-length=256`, `crystal-optimizer=false`
- `tnt_countdown`: `tnt-ticks=80`
- `title`: `clear-title-on-server-switch=false`
- `totem_counter`: `disable-local-tracking=false`
- `waypoint`: `server-handles-waypoints=false`

### 7.2 Mod option docs (99 pages, 1,312 config keys)

Source: `docs/developers/mods/*.mdx` in <https://github.com/LunarClient/Apollo/tree/master/docs/developers/mods> and rendered at `https://lunarclient.dev/apollo/developers/mods/<slug>`. Each page documents `Mod<Name>` constants (`ENABLED` etc.), a `Config Key:` string, type, default min/max. **JSON settings key format:** `<mod-id>.<config-key>` (e.g., `waypoints.enabled`, `minimap.scale`, `fov.default-fov`, `lighting.enabled` — confirmed in `modstatus`/`modsetting` docs: `ModWaypoints.ENABLED`, `ModMinimap.SCALE`, `ModFov.DEFAULT_FOV`). The mod-id prefix is the Lunar mod config identifier; docs filenames are close but not guaranteed identical to prefix (e.g., doc `fov` → `fov.default-fov`; doc `lighting` → `lighting.enabled`). Appendix 7.A lists every extracted `Config Key` per mod page. Treat prefixes as `[INF]` until validated against live Mod Status output.

Note: every non-legacy mod page currently exposes at least `enabled (Boolean)`; some large mods (e.g., `hitbox`, `overlaymod`, `potioneffects`, `chat`) have 50–120+ keys. All keys below are from the docs snapshot in the Apollo repo at commit `6aea5f9` (2026-12-02).

| # | Doc slug | Display name | Options |
|---|---|---|---|
| 1 | `2ditems` | 2D Items | 1 |
| 2 | `3dskins` | 3D Skins | 16 |
| 3 | `actionbar` | Action Bar | 3 |
| 4 | `armorstatus` | Armor Status | 31 |
| 5 | `attackindicator` | Attack Indicator | 30 |
| 6 | `audiosubtitles` | Audio Subtitles | 10 |
| 7 | `autotextactions` | Auto Text Actions | 1 |
| 8 | `autotexthotkey` | Auto Text Hot Key | 2 |
| 9 | `blockoutline` | Block Outline | 20 |
| 10 | `bossbar` | Boss Bar | 8 |
| 11 | `chat` | Chat | 42 |
| 12 | `chunkborders` | Chunk Borders | 11 |
| 13 | `clock` | Clock | 17 |
| 14 | `colorsaturation` | Color Saturation | 6 |
| 15 | `combo` | Combo Counter | 15 |
| 16 | `cooldowns` | Cooldowns | 6 |
| 17 | `coordinates` | Coordinates | 12 |
| 18 | `cps` | CPS | 20 |
| 19 | `crosshair` | Crosshair | 2 |
| 20 | `damagetint` | Damage Tint | 4 |
| 21 | `daycounter` | Day Counter | 16 |
| 22 | `directionhud` | Direction HUD | 18 |
| 23 | `f3display` | F3 Display | 9 |
| 24 | `fog` | Fog Customizer | 11 |
| 25 | `fov` | FOV Changer | 25 |
| 26 | `fps` | FPS | 16 |
| 27 | `freelook` | Freelook | 5 |
| 28 | `glintcolorizer` | Glint Colorizer | 10 |
| 29 | `guiscale` | GUI Scale | 3 |
| 30 | `heightlimit` | Height Limit | 15 |
| 31 | `hitbox` | Hitbox | 120 |
| 32 | `hitcolor` | Hit Color | 3 |
| 33 | `horsestats` | Horse Stats | 5 |
| 34 | `hurtcam` | Hurt Cam | 4 |
| 35 | `hypixelbedwars` | Hypixel Bedwars | 10 |
| 36 | `hypixelmod` | Hypixel Mods | 26 |
| 37 | `hypixelstats` | Hypixel Stats | 1 |
| 38 | `inventorymod` | Inventory | 4 |
| 39 | `itemcounter` | Item Counter | 9 |
| 40 | `itemcustomizer` | Item Customizer | 1 |
| 41 | `itemphysics` | Item Physics | 2 |
| 42 | `itemtracker` | Item Tracker | 5 |
| 43 | `keystrokes` | Key Strokes | 26 |
| 44 | `killsounds` | Kill Sounds | 1 |
| 45 | `knockbacktrainer` | Knockback Trainer | 3 |
| 46 | `lighting` | Lighting | 3 |
| 47 | `lightoverlay` | Light Overlay | 14 |
| 48 | `locatorbar` | Locator Bar | 24 |
| 49 | `markers` | Markers | 23 |
| 50 | `memory` | Memory Usage | 19 |
| 51 | `menublur` | Menu Blur | 8 |
| 52 | `minimap` | Minimap | 26 |
| 53 | `mobsize` | Mob Size | 5 |
| 54 | `momentum` | Momentum | 18 |
| 55 | `motionblur` | Motion Blur | 2 |
| 56 | `mumblelink` | Mumble Link | 1 |
| 57 | `nametag` | Nametags | 9 |
| 58 | `nickhider` | Nick Hider | 9 |
| 59 | `onesevenvisuals` | 1.7 Visuals | 3 |
| 60 | `overlaymod` | Overlay | 62 |
| 61 | `packdisplay` | Pack Display | 23 |
| 62 | `packorganizer` | Pack Organizer | 2 |
| 63 | `particlechanger` | Particle Changer | 10 |
| 64 | `ping` | Ping | 17 |
| 65 | `playtime` | Playtime | 15 |
| 66 | `potioncounter` | Potion Counter | 15 |
| 67 | `potioneffects` | Potion Effects | 70 |
| 68 | `pvpinfo` | PvP Info | 2 |
| 69 | `quickplay` | Hypixel Quickplay | 1 |
| 70 | `radio` | Radio | 24 |
| 71 | `reachdisplay` | Reach Display | 19 |
| 72 | `replaymod` | ReplayMod | 17 |
| 73 | `rewind` | Rewind | 1 |
| 74 | `saturation` | Saturation | 7 |
| 75 | `scoreboard` | Scoreboard | 12 |
| 76 | `screenshot` | Screenshot Uploader | 7 |
| 77 | `scrollabletooltips` | Scrollable Tooltips | 6 |
| 78 | `serveraddress` | Server Address | 16 |
| 79 | `shields` | Shields | 9 |
| 80 | `shinypots` | Shiny Pots | 4 |
| 81 | `shulkerpreview` | Shulker Preview | 3 |
| 82 | `skyblock` | Hypixel Skyblock | 13 |
| 83 | `snaplook` | Snaplook | 3 |
| 84 | `soundchanger` | Better Sounds | 1 |
| 85 | `stopwatch` | Stopwatch | 1 |
| 86 | `tab` | Tab Editor | 26 |
| 87 | `teamview` | Team View | 5 |
| 88 | `tiertagger` | Tier Tagger | 18 |
| 89 | `timechanger` | Time Changer | 6 |
| 90 | `titles` | Titles | 10 |
| 91 | `tntcountdown` | TNT Countdown | 7 |
| 92 | `togglesneak` | Toggle Sneak/Sprint | 11 |
| 93 | `totemcounter` | Totem Counter | 10 |
| 94 | `viewangles` | View Angles | 29 |
| 95 | `waila` | WAILA | 24 |
| 96 | `waypoints` | Waypoints | 17 |
| 97 | `weatherchanger` | Weather Changer | 8 |
| 98 | `worldeditcui` | WorldEdit CUI | 4 |
| 99 | `zoom` | Zoom | 8 |

### 7.A Full extracted config-key index (all 99 mod pages)

Generated from the `Config Key:` entries in `docs/developers/mods/*.mdx` (`docs/developers/mods` at Apollo commit `6aea5f9`). Types/defaults were omitted in this compact list; see each mod page for types, defaults, and min/max. Keys are listed as published (`enabled`, `scale`, `default-fov`, …); prefix each with the mod id to form the JSON/property key (e.g. `waypoints.enabled`).

- **2ditems** (2D Items, 1): `enabled`
- **3dskins** (3D Skins, 16): `enabled`, `render-distance-lod`, `show-others`, `enable-hat`, `enable-jacket`, `enable-left-sleeve`, `enable-right-sleeve`, `enable-left-pants`, `enable-right-pants`, `base-voxel-size`, `body-voxel-width-size`, `head-voxel-size`, `first-person-voxel-size`, `enable-skulls`, `enable-skulls-items`, `skull-voxel-size`
- **actionbar** (Action Bar, 3): `enabled`, `scale`, `lock-to-vanilla-position`
- **armorstatus** (Armor Status, 31): `enabled`, `move-armor-individually`, `vanilla-mode`, `hotbar-anchor`, `rounded-corners`, `hide-empty-slots`, `item-name`, `item-count`, `show-while-typing`, `text-shadow`, `background`, `background-color`, `border`, `border-thickness`, `border-color`, `scale`, `damage-overlay`, `low-durability-indicator`, `low-durability-threshold`, `item-damage`, `armor-damage`, `max-damage`, `hide-unbreakable-durability`, `name-text-color`, `highest-color`, `high-color`, `medium-color`, `medium-low-color`, `low-color`, `lowest-color`, `static-damage-colors`
- **attackindicator** (Attack Indicator, 30): `enabled`, `horizontal`, `scale`, `lock-to-vanilla-position`, `show-in-hud-editor`, `always-show`, `render-icon`, `background`, `background-color`, `border`, `border-thickness`, `border-color`, `vanilla-blending`, `dynamic-color`, `color-low`, `color-high`, `color`, `swords`, `axes`, `pickaxes`, `shovel`, `non-weapons`, `sleep`, `block-breaking`, `ender-pearl`, `chorus-fruit`, `bows`, `shields`, `consumables`, `storage`
- **audiosubtitles** (Audio Subtitles, 10): `enabled`, `scale`, `text-shadow`, `background`, `border`, `border-thickness`, `border-color`, `background-color`, `lock-to-vanilla-position`, `text-color`
- **autotextactions** (Auto Text Actions, 1): `enabled`
- **autotexthotkey** (Auto Text Hot Key, 2): `enabled`, `notify-on-blocked-input`
- **blockoutline** (Block Outline, 20): `enabled`, `block-outline`, `block-outline-width`, `block-outline-color`, `block-outline-color-end`, `block-outline-interpolate-alpha`, `block-outline-accurate`, `block-outline-traversal`, `block-outline-traversal-speed`, `block-overlay`, `block-overlay-color`, `block-overlay-color-end`, `block-overlay-interpolate-alpha`, `block-overlay-accurate`, `block-overlay-traversal`, `block-overlay-traversal-speed`, `block-outline-side`, `block-outline-show-hidden-foliage`, `block-outline-multi-block`, `show-in-spectator`
- **bossbar** (Boss Bar, 8): `enabled`, `scale`, `render-bar`, `render-boss-text`, `custom-boss-bar`, `bar-color`, `lock-to-vanilla-position`, `use-minecraft-g-u-i-scale`
- **chat** (Chat, 42): `enabled`, `unlimited-chat`, `modern-chat-length-hypixel`, `long-chat-singleplayer`, `stack-messages`, `stack-messages-time-based`, `time-based-stack-messages-timeframe`, `chat-stack-ignore-blank`, `chat-stack-ignore-break`, `chat-height`, `chat-shadow`, `disable-chat`, `no-close-my-chat`, `chat-ping-exact-match`, `chat-heads`, `chat-heads-fetch-unknown`, `chat-emoji`, `chat-emoji-unicode-only`, `chat-emoji-convert-shortcodes`, `copy-chat`, `copy-chat-right-click`, `hover-image-preview`, `min-image-size`, `max-image-size`, `fullscreen-image`, `smooth-chat`, `smooth-chat-speed`, `chat-name-bold`, `chat-name-italic`, `chat-name-underline`, `chat-name-strikethrough`, `chat-name-obfuscated`, `chat-background-opacity`, `input-field-opacity`, `stop-profane-messages`, `chat-timestamps`, `timestamp-italics`, `timestamp-bold`, `twelve-hour-clock`, `show-am-pm`, `show-seconds`, `show-brackets`
- **chunkborders** (Chunk Borders, 11): `enabled`, `grid`, `grid-size`, `grid-line-thickness`, `grid-color`, `inner-corners`, `inner-corner-thickness`, `inner-chunk-corner-color`, `outer-corners`, `outer-corner-thickness`, `outer-chunk-corner-color`
- **clock** (Clock, 17): `enabled`, `scale`, `military-time`, `show-am-pm`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **colorsaturation** (Color Saturation, 6): `enabled`, `color-saturation-hue`, `color-saturation-saturation`, `color-saturation-brightness`, `color-saturation-contrast`, `grayscale`
- **combo** (Combo Counter, 15): `enabled`, `scale`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **cooldowns** (Cooldowns, 6): `enabled`, `scale`, `cooldown-circle-start-color`, `cooldown-circle-end-color`, `cooldown-edge-color`, `text-color`
- **coordinates** (Coordinates, 12): `enabled`, `scale`, `text-shadow`, `show-while-typing`, `background`, `border`, `border-thickness`, `decimal-coordinates`, `decimal-places`, `move-children-individually`, `background-color`, `border-color`
- **cps** (CPS, 20): `enabled`, `scale`, `right-click`, `line-color`, `show-c-p-s-text`, `reverse-text`, `ignore-cancelled-clicks`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **crosshair** (Crosshair, 2): `enabled`, `show-in-f5`
- **damagetint** (Damage Tint, 4): `enabled`, `vignette-color`, `vignette-intensity`, `show-vignette-below`
- **daycounter** (Day Counter, 16): `enabled`, `scale`, `use-world-type`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **directionhud** (Direction HUD, 18): `enabled`, `scale`, `width`, `text-shadow`, `bold-directions`, `background`, `border`, `border-thickness`, `show-with-tab`, `show-marker`, `show-marker-value`, `show-waypoints`, `show-teammates`, `show-external-markers`, `background-color`, `border-color`, `marker-color`, `direction-color`
- **f3display** (F3 Display, 9): `enabled`, `enter-animation-duration`, `exit-animation-duration`, `only-movers-in-f3`, `text-shadow`, `background`, `background-color`, `label-color`, `value-color`
- **fog** (Fog Customizer, 11): `enabled`, `water-fog-density`, `render-distance-fog-density`, `atmospheric-fog-density`, `dimension-fog-density`, `render-distance-fog-color-toggle`, `render-distance-fog-color`, `atmospheric-fog-color-toggle`, `atmospheric-fog-color`, `dimension-fog-color-toggle`, `dimension-fog-color`
- **fov** (FOV Changer, 25): `enabled`, `static-f-o-v`, `default-fov`, `smooth-fov`, `dynamic-bow`, `aiming-modifier`, `aiming-min`, `aiming-max`, `dynamic-effects`, `speed-f-o-v`, `speed-two-f-o-v`, `slowness-f-o-v`, `movement-modifier`, `movement-min`, `movement-max`, `dynamic-sprint`, `sprinting-f-o-v`, `sprint-modifier`, `sprint-min`, `sprint-max`, `dynamic-flying`, `flying-fov`, `flying-modifier`, `flying-min`, `flying-max`
- **fps** (FPS, 16): `enabled`, `scale`, `reverse-order`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **freelook** (Freelook, 5): `enabled`, `invert-pitch`, `invert-yaw`, `toggle-key-freelook`, `smooth-camera`
- **glintcolorizer** (Glint Colorizer, 10): `enabled`, `show-glint`, `use-lunar-equation`, `override-item-glint`, `item-glint-lunar-color`, `item-glint-vanilla-color`, `override-armor-glint`, `armor-glint-lunar`, `armor-glint-vanilla`, `glint-color`
- **guiscale** (GUI Scale, 3): `enabled`, `hotbar-scale`, `inventory-scale`
- **heightlimit** (Height Limit, 15): `enabled`, `scale`, `render-range`, `height-limit-overlay`, `text-shadow`, `background`, `border`, `border-thickness`, `auto-align`, `auto-color-distance`, `title-color`, `text-color`, `number-color`, `background-color`, `border-color`
- **hitbox** (Hitbox, 120): `enabled`, `max-distance-toggle`, `max-distance`, `hitbox-player-show`, `hitbox-player-line-width`, `hitbox-player-line-color`, `hitbox-player-show-hittable-color`, `hitbox-player-hittable-color`, `hitbox-player-only-show-hittable`, `hitbox-player-show-damaged-color`, `hitbox-player-damaged-color`, `hitbox-player-look-vector`, `hitbox-item-show`, `hitbox-item-line-width`, `hitbox-item-line-color`, `hitbox-item-show-hittable-color`, `hitbox-item-hittable-color`, `hitbox-item-only-show-hittable`, `hitbox-item-show-damaged-color`, `hitbox-item-damaged-color`, `hitbox-item-look-vector`, `hitbox-exp-orb-show`, `hitbox-exp-orb-line-width`, `hitbox-exp-orb-line-color`, `hitbox-exp-orb-show-hittable-color`, `hitbox-exp-orb-hittable-color`, `hitbox-exp-orb-only-show-hittable`, `hitbox-exp-orb-show-damaged-color`, `hitbox-exp-orb-damaged-color`, `hitbox-exp-orb-look-vector`, `hitbox-item-frame-show`, `hitbox-item-frame-line-width`, `hitbox-item-frame-line-color`, `hitbox-item-frame-show-hittable-color`, `hitbox-item-frame-hittable-color`, `hitbox-item-frame-only-show-hittable`, `hitbox-item-frame-show-damaged-color`, `hitbox-item-frame-damaged-color`, `hitbox-item-frame-look-vector`, `hitbox-firework-show`, `hitbox-firework-line-width`, `hitbox-firework-line-color`, `hitbox-firework-show-hittable-color`, `hitbox-firework-hittable-color`, `hitbox-firework-only-show-hittable`, `hitbox-firework-show-damaged-color`, `hitbox-firework-damaged-color`, `hitbox-firework-look-vector`, `hitbox-wither-skull-show`, `hitbox-wither-skull-line-width`, `hitbox-wither-skull-line-color`, `hitbox-wither-skull-show-hittable-color`, `hitbox-wither-skull-hittable-color`, `hitbox-wither-skull-only-show-hittable`, `hitbox-wither-skull-show-damaged-color`, `hitbox-wither-skull-damaged-color`, `hitbox-wither-skull-look-vector`, `hitbox-snowball-show`, `hitbox-snowball-line-width`, `hitbox-snowball-line-color`, `hitbox-snowball-show-hittable-color`, `hitbox-snowball-hittable-color`, `hitbox-snowball-only-show-hittable`, `hitbox-snowball-show-damaged-color`, `hitbox-snowball-damaged-color`, `hitbox-snowball-look-vector`, `hitbox-fireball-show`, `hitbox-fireball-line-width`, `hitbox-fireball-line-color`, `hitbox-fireball-show-hittable-color`, `hitbox-fireball-hittable-color`, `hitbox-fireball-only-show-hittable`, `hitbox-fireball-show-damaged-color`, `hitbox-fireball-damaged-color`, `hitbox-fireball-look-vector`, `hitbox-arrow-show`, `hitbox-arrow-line-width`, `hitbox-arrow-line-color`, `hitbox-arrow-show-hittable-color`, `hitbox-arrow-hittable-color`, `hitbox-arrow-only-show-hittable`, `hitbox-arrow-show-damaged-color`, `hitbox-arrow-damaged-color`, `hitbox-arrow-look-vector`, `hitbox-projectile-show`, `hitbox-projectile-line-width`, `hitbox-projectile-line-color`, `hitbox-projectile-show-hittable-color`, `hitbox-projectile-hittable-color`, `hitbox-projectile-only-show-hittable`, `hitbox-projectile-show-damaged-color`, `hitbox-projectile-damaged-color`, `hitbox-projectile-look-vector`, `hitbox-monster-show`, `hitbox-monster-line-width`, `hitbox-monster-line-color`, `hitbox-monster-show-hittable-color`, `hitbox-monster-hittable-color`, `hitbox-monster-only-show-hittable`, `hitbox-monster-show-damaged-color`, `hitbox-monster-damaged-color`, `hitbox-monster-look-vector`, `hitbox-passive-show`, `hitbox-passive-line-width`, `hitbox-passive-line-color`, `hitbox-passive-show-hittable-color`, `hitbox-passive-hittable-color`, `hitbox-passive-only-show-hittable`, `hitbox-passive-show-damaged-color`, `hitbox-passive-damaged-color`, `hitbox-passive-look-vector`, `hitbox-other-show`, `hitbox-other-line-width`, `hitbox-other-line-color`, `hitbox-other-show-hittable-color`, `hitbox-other-hittable-color`, `hitbox-other-only-show-hittable`, `hitbox-other-show-damaged-color`, `hitbox-other-damaged-color`, `hitbox-other-look-vector`
- **hitcolor** (Hit Color, 3): `enabled`, `hit-armor-color`, `should-color-armor`
- **horsestats** (Horse Stats, 5): `enabled`, `text-color`, `speed-color`, `jump-color`, `health-color`
- **hurtcam** (Hurt Cam, 4): `enabled`, `disable-hurt-cam`, `hurt-shaking-intensity`, `old-camera-tilt`
- **hypixelbedwars** (Hypixel Bedwars, 10): `enabled`, `colored-beds`, `enable-practice-color`, `bw-hardcore-hearts`, `bw-hide-food-bar`, `bw-hide-armor-bar`, `custom-trap-alert`, `mute-alert-sound`, `alert-primary-color`, `alert-sub-color`
- **hypixelmod** (Hypixel Mods, 26): `enabled`, `remove-guild-on-tab`, `remove-guild-motd`, `short-channel-names`, `auto-friend`, `auto-tip`, `auto-g-g`, `anti-g-g`, `auto-who`, `level-head`, `hypixel-autocomplete`, `level-color`, `level-head-number-color`, `level-above`, `use-bedwars-levels-format`, `hide-private-messages`, `hide-team-chat`, `hide-party-chat`, `hide-guild-chat`, `hide-shout`, `hide-spectator-chat`, `remove-lobby-statuses`, `hide-join-messages`, `hide-leave-messages`, `hide-soul-well-announcements`, `hide-mystery-box-announcements`
- **hypixelstats** (Hypixel Stats, 1): `enabled`
- **inventorymod** (Inventory, 4): `enabled`, `dont-reset-cursor`, `reset-cursor-timeout`, `cursor-reset-chest-screens-only`
- **itemcounter** (Item Counter, 9): `enabled`, `scale`, `child-scale`, `item-counter-grouped`, `background`, `border`, `background-color`, `border-color`, `border-thickness`
- **itemcustomizer** (Item Customizer, 1): `enabled`
- **itemphysics** (Item Physics, 2): `enabled`, `rotation-speed`
- **itemtracker** (Item Tracker, 5): `enabled`, `scale`, `text-shadow`, `skyblock-only`, `popup-duration-sec`
- **keystrokes** (Key Strokes, 26): `enabled`, `scale`, `key-strokes-clicks`, `left-c-p-s`, `right-c-p-s`, `use-arrows`, `key-strokes-movement`, `key-strokes-spacebar`, `text-shadow`, `border`, `inner-border`, `animate`, `duration`, `animate-color`, `animation-start-color`, `animation-center-color`, `animation-end-color`, `border-thickness`, `box-size`, `border-color`, `text-color`, `text-pressed-color`, `background-color`, `background-pressed-color`, `key-fade-delay`, `spacebar-thickness`
- **killsounds** (Kill Sounds, 1): `enabled`
- **knockbacktrainer** (Knockback Trainer, 3): `enabled`, `target-ticks`, `window-ticks`
- **lighting** (Lighting, 3): `enabled`, `full-bright`, `brightness-boost`
- **lightoverlay** (Light Overlay, 14): `enabled`, `render-range-limit`, `fast-updates`, `culling`, `include-sky-light`, `hide-unspawnable-light`, `custom-light-threshold`, `threshold`, `show-light-value`, `cross-thickness`, `text-color`, `bright-color`, `dark-color`, `light-overlay-dynamic-color`
- **locatorbar** (Locator Bar, 24): `enabled`, `hide-locator-bar`, `detached`, `scale`, `use-player-heads`, `player-head-scale`, `player-head-highlight`, `limit-head-range`, `player-head-display-range`, `show-player-name`, `player-name-scale`, `only-show-name-when-looking-near`, `limit-name-range`, `player-name-display-range`, `colored-player-name`, `hide-overlapping-names`, `cut-long-names`, `show-direction`, `use-coordinate-directions`, `show-bar-icons`, `use-xp-bar`, `text-shadow`, `locator-bar-peek`, `only-show-while-peeking`
- **markers** (Markers, 23): `enabled`, `ding-volume-self`, `ding-volume-others`, `middle-click-remove`, `chat-notify`, `lunar-notify`, `team-members`, `scoreboard-teams`, `apollo-teams`, `color-teams`, `hypixel-party`, `lunar-friends`, `scale`, `visible-duration`, `animate-marker`, `compact-mode`, `text-shadow`, `background`, `background-color`, `marker-color`, `danger-marker-color`, `info-marker-color`, `interest-marker-color`
- **memory** (Memory Usage, 19): `enabled`, `scale`, `color-based-on-usage`, `low-mem-color`, `med-mem-color`, `high-mem-color`, `text-color`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`
- **menublur** (Menu Blur, 8): `enabled`, `blur-strength`, `blur-lunar-toggle`, `blur-lunar-background`, `blur-inventory-toggle`, `blur-inventory-background`, `blur-pause-toggle`, `blur-pause-background`
- **minimap** (Minimap, 26): `enabled`, `scale`, `minimap-save-as-picture-file`, `map-width`, `map-height`, `map-zoom`, `rotate-with-player`, `fit-text-to-width`, `border`, `border-color`, `border-thickness`, `compass`, `compass-color`, `compass-shadow`, `player-marker-color`, `player-marker-size`, `entity-marker-opacity`, `entity-marker-size`, `entity-marker-shadow`, `show-coordinates`, `show-biome`, `preset-biome-color`, `show-clock`, `show-am-pm`, `military-time`, `show-distant-waypoints`
- **mobsize** (Mob Size, 5): `enabled`, `player-size-skyblock-only`, `player-size`, `other-player-size`, `change-npc-size`
- **momentum** (Momentum, 18): `enabled`, `scale`, `use-ground-speed`, `use-average-velocity`, `averaging-period`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **motionblur** (Motion Blur, 2): `enabled`, `value`
- **mumblelink** (Mumble Link, 1): `enabled`
- **nametag** (Nametags, 9): `enabled`, `nametag-shadow`, `nametag`, `toggle-nametags`, `hide-nametags-in-f1`, `nametag-background-opacity`, `hide-nametag-f5-passengers`, `replace-own-nametag-color`, `own-nametag-color`
- **nickhider** (Nick Hider, 9): `enabled`, `hide-name`, `hide-real-name`, `hide-others-names`, `custom-suffix`, `hide-lobby-i-d`, `hide-own-skin`, `use-real-skin`, `hide-others-skin`
- **onesevenvisuals** (1.7 Visuals, 3): `enabled`, `use-item-while-digging`, `always-swing`
- **overlaymod** (Overlay, 62): `enabled`, `minimal-view-bobbing`, `no-map-bobbing`, `fire-height`, `fire-block-height`, `shield-height`, `pumpkin-overlay`, `spyglass-overlay`, `frost-overlay`, `fishing-bobber-overlay`, `hide-foliage`, `entity-shadow`, `ground-arrows`, `stuck-arrows`, `hide-skulls`, `clear-glass`, `clear-glass-transparency`, `clear-colored-glass`, `clear-glass-outline`, `clear-glass-outline-thickness`, `clear-glass-outline-transparency`, `ore-outlines`, `smart-outline-colors`, `shiny-ore-outlines`, `ore-outline-thickness`, `diamond-ore-outline`, `gold-ore-outline`, `iron-ore-outline`, `lapis-ore-outline`, `redstone-ore-outline`, `emerald-ore-outline`, `coal-ore-outline`, `nether-quartz-ore-outline`, `barrier-outlines`, `barrier-outline-thickness`, `barrier-outline-color`, `colored-string`, `bold-string`, `string-color`, `override-xp-orb-color`, `xp-orb-color`, `xp-hotbar-text-color`, `custom-fishing-line`, `fishing-line-thickness`, `fishing-line-color`, `custom-gui-colors`, `container-tint`, `hotbar-tint`, `menu-tint`, `gui-text-color`, `menu-text-color`, `headless-horses`, `headless-l-lamas`, `headless-camels`, `disable-death-animation`, `disable-damage-overlay`, `disable-fire-overlay`, `hide-helmet`, `hide-chest`, `hide-leggings`, `hide-boots`, `self-only`
- **packdisplay** (Pack Display, 23): `enabled`, `scale`, `pack-icon`, `pack-description`, `pack-extension`, `move-title-down`, `ignore-server-pack`, `text-shadow`, `brackets`, `bracket-color`, `background`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`, `description-replacement-color`, `keep-bold`, `keep-italic`, `keep-underline`, `keep-strikethrough`, `keep-obfuscated`
- **packorganizer** (Pack Organizer, 2): `enabled`, `show-incompatible`
- **particlechanger** (Particle Changer, 10): `enabled`, `always-enchant-strikes`, `hide-first-person-particles`, `hide-block-break-particles`, `hide-all-particles`, `scale`, `particle-multiplier`, `hide-particle`, `overlay-color`, `color`
- **ping** (Ping, 17): `enabled`, `update-interval-sec`, `average-samples`, `ping-spike-detection`, `medium-spike-threshold`, `medium-spike-color`, `large-spike-threshold`, `large-spike-color`, `ping-show-ms`, `show-ping-prefix`, `ping-prefix-color`, `dynamic-ping-color`, `ping-number-color`, `low-ping-number-color`, `medium-ping-number-color`, `high-ping-number-color`, `extreme-ping-number-color`
- **playtime** (Playtime, 15): `enabled`, `scale`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **potioncounter** (Potion Counter, 15): `enabled`, `scale`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **potioneffects** (Potion Effects, 70): `enabled`, `hide-ambient-duration`, `vanilla-group-effects`, `vanilla-mode-horizontal`, `vanilla-mode-tiles-per-line`, `vanilla-spacing`, `minimal-mode-horizontal`, `minimal-mode-tiles-per-line`, `effect-name`, `effect-duration`, `effect-amplifier`, `formatted-durations`, `uppercase-potion-names`, `reversed-text`, `show-while-typing`, `potion-blink`, `potion-blink-icon`, `blink-duration`, `vanilla-blink-color`, `show-in-inventory`, `hide-modern-icons`, `hide-potion-status`, `effect-bars`, `effect-bar-vanilla-hud`, `effect-bar-inventory`, `effect-bar-lunar-hud`, `effect-bar-hide-ambient`, `effect-bar-gradient`, `effect-bar-custom-color`, `effect-bar-color`, `background`, `background-color`, `border`, `border-thickness`, `border-color`, `text-shadow`, `color-name-based-on-effect`, `color-info-based-on-effect`, `show-effect-background`, `text-color`, `info-color`, `vanilla-icon-scale`, `vanilla-text-scale`, `scale`, `lock-to-vanilla-position`, `use-minecraft-g-u-i-scale`, `exclude-perm`, `exclude-absorption`, `exclude-blindness`, `exclude-fire-res`, `exclude-haste`, `exclude-health-boost`, `exclude-hunger`, `exclude-instant-damage`, `exclude-instant-health`, `exclude-invis`, `exclude-jump-boost`, `exclude-mining-fatigue`, `exclude-nausea`, `exclude-night-vision`, `exclude-poison`, `exclude-regen`, `exclude-resistance`, `exclude-saturation`, `exclude-slowness`, `exclude-speed`, `exclude-strength`, `exclude-water-breathing`, `exclude-weakness`, `exclude-wither`
- **pvpinfo** (PvP Info, 2): `enabled`, `reset-on-world-change`
- **quickplay** (Hypixel Quickplay, 1): `enabled`
- **radio** (Radio, 24): `enabled`, `scale`, `volume`, `mute-radio`, `show-cover-art`, `show-progress`, `song-scroll-animation`, `show-when-nothing-playing`, `bold-arist-name`, `bold-song-name`, `show-duration`, `show-play-button`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `song-name-text-color`, `artist-name-text-color`, `radio-progress-bar-color`
- **reachdisplay** (Reach Display, 19): `enabled`, `scale`, `reverse-order`, `hide-zero`, `highlight-attackable-players`, `highlight-color`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **replaymod** (ReplayMod, 17): `enabled`, `indicator`, `auto-post-process`, `show-server-ip`, `auto-sync`, `timeline-length`, `ask-for-open-eye`, `skip-post-render-gui`, `skip-post-screenshot-gui`, `path-preview`, `lunar-u-i`, `notifications`, `record-singleplayer`, `record-server`, `auto-start-recording`, `rename-dialog`, `show-chat`
- **rewind** (Rewind, 1): `enabled`
- **saturation** (Saturation, 7): `enabled`, `show-saturation-overlay`, `show-held-item-hunger`, `show-held-item-saturation`, `show-appleskin-tooltip`, `use-inverse-color`, `saturation-color`
- **scoreboard** (Scoreboard, 12): `enabled`, `scale`, `numbers`, `hide-scoreboard`, `text-shadow`, `border-thickness`, `border`, `lock-to-vanilla-position`, `display-toggle-message`, `background-color`, `header-color`, `border-color`
- **screenshot** (Screenshot Uploader, 7): `enabled`, `copy-automatically`, `upload-option`, `tweet-option`, `copy-option`, `delete-option`, `world-details`
- **scrollabletooltips** (Scrollable Tooltips, 6): `enabled`, `start-at-top`, `vertical-keybind`, `tooltip-scale`, `tooltip-free-scroll`, `line-shift-mode`
- **serveraddress** (Server Address, 16): `enabled`, `scale`, `server-icon`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `text-color`
- **shields** (Shields, 9): `enabled`, `enable-shield-colors`, `shield-active-color`, `shield-inactive-color`, `animate-color-transition`, `shield-inactive-sound`, `shield-use-sound`, `ignore5-ticks`, `better-blocking`
- **shinypots** (Shiny Pots, 4): `enabled`, `colored-potions`, `render-glint-behind-potion`, `render-entire-slot`
- **shulkerpreview** (Shulker Preview, 3): `enabled`, `always-preview`, `colored-shulker-preview`
- **skyblock** (Hypixel Skyblock, 13): `enabled`, `skyblock-alert-scale`, `middle-click-armor-fix`, `skyblock-autocomplete-warps`, `skyblock-hide-hearts`, `skyblock-hide-absorb`, `only-movers-on-skyblock`, `skyblock-subject-color`, `skyblock-separator-color`, `skyblock-value-color`, `fix-lava-bobber`, `skyblock-use-tick-timers`, `skyblock-line-thickness`
- **snaplook** (Snaplook, 3): `enabled`, `smooth-camera`, `snaplook-toggle-mode`
- **soundchanger** (Better Sounds, 1): `enabled`
- **stopwatch** (Stopwatch, 1): `enabled`
- **tab** (Tab Editor, 26): `enabled`, `toggle-key-tab`, `disable-header`, `display-player-head`, `disable-footer`, `hide-n-p-c`, `show-lunar-icons-on-right`, `header-color`, `footer-color`, `background-color`, `ping-row`, `rows-color`, `highlight-own-name`, `name-color`, `name-shadow`, `move-self-to-top`, `hide-ping`, `hide-ping-if-over500`, `display-ping-as-number`, `ping-number-shadow`, `dynamic-ping-color`, `low-ping-number-color`, `medium-ping-number-color`, `high-ping-number-color`, `extreme-ping-number-color`, `ping-number-color`
- **teamview** (Team View, 5): `enabled`, `apollo-teams`, `teamview-hypixel`, `hypixel-team-color`, `hypixel-party-color`
- **tiertagger** (Tier Tagger, 18): `enabled`, `switch-order`, `combine-separate-nametags`, `color-h-t1`, `color-m-t1`, `color-l-t1`, `color-h-t2`, `color-m-t2`, `color-l-t2`, `color-h-t3`, `color-m-t3`, `color-l-t3`, `color-h-t4`, `color-m-t4`, `color-l-t4`, `color-h-t5`, `color-m-t5`, `color-l-t5`
- **timechanger** (Time Changer, 6): `enabled`, `time-changer-time`, `horizon-y-level`, `use-real-time`, `time-passage`, `speed`
- **titles** (Titles, 10): `enabled`, `scale`, `show-in-hud-editor`, `title-color`, `subtitle-color`, `keep-title-centered`, `show-title`, `show-subtitle`, `lock-to-vanilla-position`, `use-minecraft-g-u-i-scale`
- **tntcountdown** (TNT Countdown, 7): `enabled`, `adjust-fuse-time`, `background`, `text-shadow`, `static-countdown-color`, `color`, `prefix-color`
- **togglesneak** (Toggle Sneak/Sprint, 11): `enabled`, `toggle-sprint`, `always-sprint`, `sprint-keybind-override`, `toggle-sneak`, `sneak-keybind-override`, `toggle-sneak-container`, `double-tap`, `fly-boost`, `fly-boost-amount`, `restrict-fly-boost`
- **totemcounter** (Totem Counter, 10): `enabled`, `show-for-self`, `show-tab-list`, `flip`, `count-color`, `show-nametag`, `show-prefix`, `separate-nametag`, `render-first`, `prefix-color`
- **viewangles** (View Angles, 29): `enabled`, `scale`, `decimal-places`, `show-yaw`, `show-pitch`, `optimal-pitch-indicator`, `ascend-target`, `descend-target`, `show-speed`, `show-altitude`, `show-in-first-person`, `show-in-third-person`, `show-while-elytra-flying-only`, `reverse-order`, `text-shadow`, `brackets`, `bracket-color`, `background`, `static-background-width`, `static-background-height`, `background-width`, `background-height`, `border`, `border-thickness`, `border-color`, `background-color`, `label-color`, `value-color`, `text-color`
- **waila** (WAILA, 24): `enabled`, `scale`, `always-show`, `show-entities`, `show-cosmetics`, `show-sprays`, `show-companions`, `text-shadow`, `background`, `border`, `border-thickness`, `show-block-coords`, `block-coords-color`, `show-correct-tool`, `correct-tool-color`, `show-break-time`, `break-time-color`, `show-light-level`, `light-level-color`, `text-color`, `background-color`, `border-color`, `vertical-spacing`, `horizontal-spacing`
- **waypoints** (Waypoints, 17): `enabled`, `add-waypoints-from-chat`, `confirm-delete`, `death-waypoint`, `limit-death-waypoints`, `max-death-waypoints`, `waypoint-beams`, `box-border`, `text-shadow`, `box-padding`, `show-icons`, `label-scale`, `icon-scale`, `highlight-waypoint-block`, `highlight-waypoint-block-line-width`, `waypoint-show-distance`, `only-show-when-looking-near`
- **weatherchanger** (Weather Changer, 8): `enabled`, `rain-strength`, `rain-color`, `thunder-storm`, `play-thunder-sound`, `lightning-freq`, `lightning-radius-x-z`, `lightning-offset-y`
- **worldeditcui** (WorldEdit CUI, 4): `enabled`, `position-one-color`, `position-two-color`, `outline-color`
- **zoom** (Zoom, 8): `enabled`, `toggle-key-zoom`, `smooth-camera`, `smooth-zoom`, `variable-zoom`, `zoom-scroll-speed`, `zoom-divisor`, `camera-sensitivity`

---

## 8. Open questions and recommended next probes

Ordered by value; all require the local harness or a test server with a licensed, real Lunar Client 1.8.9 build running alongside ojbs. Do not attempt unauthorized access to Lunar WebSocket services; probes 1–8 are ordinary Minecraft/Apollo server-side tests.

| # | Question | Probe | Expected / decision value |
|---:|---|---|---|
| P1 | Exact plugin-channel registration bytes from a real 1.8.9 Lunar client | Run a local 1.8.9 server (protocol lib or packet logger) that sends `REGISTER` containing `lunar:apollo`, `apollo:json`, and separately `lunarclient:pm`; log client's `REGISTER` reply and first plugin message per channel | Confirms `PluginMessageHandler` behaviour (`lunar:apollo`, `apollo:json`, `lunarclient:pm`, maybe `badlion:timers`), whether handshake is `PlayerHandshakeMessage` (`Any` type URL) and arrives before/after our config packet. Needed for ojbs agent channel registration & Apollo client implementation. |
| P2 | Does the current Lunar 1.8.9 client still handle legacy `lunarclient:pm` id 26 `emote_broadcast`? | On a test server with Lunar client and a second player, send custom payload `lunarclient:pm` with bytes `1A + actorUuid(16) + int32(be emoteId)` to the Lunar client; try several IDs incl. -1 cancel and docs id 56. Also send an unknown legacy id to see failure mode | If ignored: legacy path dead, close section 3 question. If rendered: capture whether actor UUID must be in view and which IDs map to which animations; document version tested. |
| P3 | Does a real Lunar client send `PlayerHandshakeMessage` unprompted on `lunar:apollo` registration, and what fields does 1.8.9 send? | Capture raw `lunar:apollo` frame; decode `Any` with `lunar-apollo-protobuf` / generated proto; check `minecraft_version.enum` (`v1_8_9`), semver, embedded_checkout_support | Validates handshake assumptions for our Apollo client; confirms no unknown required fields. |
| P4 | `apollo:json` round-trip and limits | Send JSON `@type` messages (`OverrideConfigurableSettingsMessage`, `UpdatePlayerWorldMessage`, `DisplayWaypointMessage`) on `apollo:json`; observe whether client responds/replies on `apollo:json` and whether binary `lunar:apollo` still works after; check malformed JSON handling and max payload size | Confirms JSON lightweight path usable by ojbs server-side features without protobuf library on 1.8.9; docs only state client-side support. |
| P5 | Apollo public module coverage on 1.8.9 | Enable each public module via `OverrideConfigurableSettingsMessage{apollo_module, enable=true}` and exercise: waypoint, beam, border, cooldown, notification, title, team, nametag override, hologram, glow, staff mod, transfer ping/transfer roundtrip, packet enrichment | Produces per-module pass/fail + exact visual expectations for ojbs parity; flags modules that require extra world/name data. `UpdatePlayerWorldMessage` must be sent first. |
| P6 | Cosmetic private-module gating in practice | With a licensed test client, send `EquipNpcCosmeticsMessage` for (a) a random UUID with low64≠0, (b) UUID(msb,0) with an arbitrary id, (c) same on a server address that is not approved; log client logs/behaviour. Optional: test the `test.lunarclient.com` special-case only if using a local host override you are authorized to control | Confirms whether packets are silently dropped vs logged, and whether `checkAuthorizedFeatures` failure blocks all cosmetics; validates risk model for NPC parity. |
| P7 | Emote ID & metadata catalogue | Using approved-server access or a test setup, render a grid of emote IDs / metadata values via `StartNpcEmoteMessage` and log visual/audio result; compare against public `assets/lunar/emotes/emotes.json` structure and Apollo docs sample id 56 | Builds our own (non-Lunar-asset) emote compatibility mapping if we later support Apollo NPC emotes; avoids guessing IDs. |
| P8 | HTTP API live behaviour | Call `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` for several known UUIDs (self, random UUID, malformed UUID, uppercase UUID); record status codes, headers, response time, whether 404 body is `{"user":null}`, and behaviour under burst (rate-limit threshold; back off politely) | Confirms exact client parsing and caching strategy; verify `imageUrl` reachability; do not exceed reasonable request rate. |
| P9 | Client brand on our stack | Sniff `MC|Brand` sent by vanilla 1.8.9 vs Lunar 1.8.9 (`lunarclient:v...` format; docs now single string) | Decide whether ojbs should send `lunarclient:<version>` brand for cosmetic-only discovery or stay vanilla; note brand is spoofable and not proof of Apollo support. |
| P10 | Modern WebSocket details not in public source | Public questions only: exact `checkAuthorizedFeatures` service/method name/request message; exact `EmoteService`/`SprayService` method names and `UseSprayResponse` statuses; whether `PlayerCosmeticsPushV2` for non-friends is visible on same server | Only resolvable via more public RE sources or official partner documentation; do not probe Lunar production WebSocket with unofficial clients (Terms §3.6). |

**Unresolved / documentation gaps**
- Numeric rate limits for `api.lunarclientprod.com` are not published (only "per client IP" + 429 `RATE_LIMITED`).
- No public `.proto` for `lunarclient.websocket.*` on BSR; field names above are reconstructed from generated classes in the public archive's `lunarclient-protocol.jar`. Treat field numbers for those as unknown unless re-derived from descriptors; names/semantics observed in `AssetServerClient`/`EmoteManager`/`SprayManager`.
- Whether the legacy websocket `ApplyCosmetics` uses `int` count + `long` id (LunarSocket code) or varint/varint (docs table) is ambiguous; the proxy code is unverified reverse engineering.
- Official legacy repos `LunarClient/BukkitAPI`, `LunarClient/BukkitAPI-NetHandler`, `LunarClient/BukkitImpl` were not resolvable via GitHub API at recon (removed or private); the Maven artifacts remain listed in `lunarclient.dev/maven-repository`. Community forks carry the same packet tables.
- `Solar-Tweaks/LunarSocket` original repository is gone (404); `nealol/LunarSocket` is the surviving 2022 snapshot.
- Public `emotes.json`/`sprays.json`/`cosmetics.json` in the archive are client assets, not authoritative server catalogues (sprays list only 5 entries).

---

### Source index (primary URLs)

- Apollo repo: <https://github.com/LunarClient/Apollo> (docs under `docs/`, protos via BSR <https://buf.build/lunarclient/apollo>, Maven metadata <https://us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public/com/lunarclient/apollo-protos/maven-metadata.xml>)
- Apollo docs: <https://lunarclient.dev/apollo/introduction>, <https://lunarclient.dev/apollo/internals/protocol-buffers>, <https://lunarclient.dev/apollo/developers/private-modules>, <https://lunarclient.dev/apollo/developers/private-modules/cosmetic>, <https://lunarclient.dev/apollo/developers/private-modules/modstatus>, <https://lunarclient.dev/apollo/acceptable-use>, <https://lunarclient.dev/apollo/license>, <https://lunarclient.dev/maven-repository>
- Lightweight: <https://lunarclient.dev/apollo/developers/lightweight>, <https://lunarclient.dev/apollo/developers/lightweight/protobuf/player-detection>, <https://lunarclient.dev/apollo/developers/lightweight/protobuf/serverbound-packets>, <https://lunarclient.dev/apollo/developers/lightweight/protobuf/roundtrip-packets>, <https://lunarclient.dev/apollo/developers/lightweight/protobuf/packet-util>, <https://lunarclient.dev/apollo/developers/lightweight/json/player-detection>
- HTTP API: <https://lunarclient.dev/http-api>, <https://lunarclient.dev/http-api/users/get-user-appearance>, <https://lunarclient.dev/http-api/partners/grant-cosmetics-to-a-player>, <https://lunarclient.dev/http-api/partners/revoke-cosmetics-from-a-player>, <https://api.lunarclientprod.com/openapi.json>
- Client brand: <https://lunarclient.dev/client-brand>
- Terms: <https://lunarclient.com/terms>
- Legacy gist: <https://gist.github.com/Beaness/1e85d34abdee51d0ceef7baf0a480c84> (`lunar.js`)
- Legacy packet parsers: <https://github.com/Solar-Tweaks/minecraft-protocol-lunarclient>, <https://github.com/MinecraftJS/LunarBukkitAPI>, <https://github.com/FYAH2211/BukkitAPI-NetHandler>, <https://github.com/FYAH2211/BukkitAPI>, <https://github.com/TewPingz/LunarClientAPI>
- Legacy WS: <https://github.com/nealol/LunarSocket>, <https://github.com/PringlePot/LCWebsocket>
- Apollo JS: <https://github.com/Oxtaly/lunar-apollo-protobuf>, <https://github.com/TBHGodPro/LC-Apollo-JS>
- Fabric/vanilla intercept: <https://github.com/Logixel/Lunar-Client-Notifications-for-Fabric>, <https://github.com/SU4G3/OpSec-Enhanced>, <https://github.com/GoldenProxy/GoldenProxy>
- Public 2026 deobfuscation archive: <https://github.com/Lopesnextgen/LunarClient> (individual files cited inline)
