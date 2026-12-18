# 03 — Apollo protocol dossier: official schemas, framing facts, and Rust codec extension plan

**Status:** source-of-truth extraction complete. Official `.proto` files were fetched, compiled, and compared
against the published `apollo-protos` jars. No existing repo files were modified. Machine-readable artifacts
live under `research/apollo/` (see §4).

Every wire fact below is verified against one of:

- **BSR** — Buf Schema Registry module `buf.build/lunarclient/apollo`: <https://buf.build/lunarclient/apollo>,
  archive <https://buf.build/lunarclient/apollo/archive/main.zip> (60 `.proto` files; vendored verbatim under
  `research/apollo/protos/lunarclient/apollo/`).
- **JAR 0.2.10** — `com.lunarclient:apollo-protos:0.2.10`
  (<https://repo.lunarclient.dev/com/lunarclient/apollo-protos/maven-metadata.xml>,
  mirrored at
  <https://us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public/com/lunarclient/apollo-protos/maven-metadata.xml>),
  latest release as of 2026-12-16.
- **JAR 0.2.7** — `com.lunarclient:apollo-protos:0.2.7`, the version pinned by the Apollo repo (`gradle/libs.versions.toml`
  in `LunarClient/Apollo`).
- **Apollo repo** — <https://github.com/LunarClient/Apollo>, commit
  `6aea5f9a21c7406deb33631304c33dc1e126a5b3` (2026-12-02), `gradle.properties` version `1.3.0`.
- **Docs** — pages under `https://lunarclient.dev/apollo/...` cited inline.

**Verification result:** the BSR `main` descriptor set and the descriptors embedded in the generated Java
classes of `apollo-protos-0.2.10.jar` are structurally identical: 60 files, 239 symbols, **0 field/message/enum
diffs** after `protoc 35.1` compilation (`descriptor_set.bin` = 0.2.10, 55,494 bytes). `0.2.7` has 59 files and
225 symbols; its delta to `0.2.10` is listed in §4.3.

---

## 1. Channel and framing facts

### 1.1 Channels

| Channel | Direction | Payload | Purpose |
|---|---|---|---|
| `lunar:apollo` | bidirectional | `google.protobuf.Any` (binary) | Native Apollo protocol; also the **presence/detection** channel. Server detects a Lunar Client player when it receives the client's `REGISTER lunar:apollo` (`PlayerRegisterChannelEvent`). |
| `apollo:json` | bidirectional | UTF-8 JSON object | "Lightweight JSON" encoding of the same messages. Server registers outgoing/incoming `apollo:json`; docs: "this method uses a different plugin channel for sending and receiving packets, which is `apollo:json`, while still using the `lunar:apollo` for player detection." |
| `lunarclient:pm` | — | — | Legacy pre-Apollo channel. Not referenced anywhere in `LunarClient/Apollo` sources; only mentioned by third-party client analysis (OpenLunar). Out of scope; **ASSUMED** irrelevant to Apollo servers. |

Citations:
- `ApolloManager.PLUGIN_MESSAGE_CHANNEL = "lunar:apollo"` (`common/src/main/java/com/lunarclient/apollo/ApolloManager.java`).
- Player detection: <https://lunarclient.dev/apollo/developers/lightweight/protobuf/player-detection> and
  <https://lunarclient.dev/apollo/developers/lightweight/json/player-detection>.
- JSON channel: <https://lunarclient.dev/apollo/developers/lightweight/json>,
  <https://lunarclient.dev/apollo/developers/lightweight/json/packet-util>,
  <https://lunarclient.dev/apollo/developers/lightweight/json/serverbound-packets>.
- Example listeners: `example/bukkit/json/.../ApolloPlayerJsonListener.java` registers incoming
  `lunar:apollo` (empty handler) plus incoming and outgoing `apollo:json`; it does **not** register outgoing
  `lunar:apollo`. The protobuf example registers incoming+outgoing `lunar:apollo`.

**Framing consequence for ojbs-agent:** currently the agent sends `REGISTER lunar:apollo` only and only decodes
`lunar:apollo` payloads (`crates/ojbs-agent/src/lib.rs`). Servers that use the JSON path register
`apollo:json` on their side and send JSON on it; to see those packets the agent must also watch incoming
`apollo:json` custom payloads (and, if it wants servers to consider JSON available, register `apollo:json`
in the REGISTER payload alongside `lunar:apollo`, e.g. `lunar:apollo,apollo:json`; the REGISTER payload is a
comma-separated channel list). **ASSUMED:** whether Lunar Client's own REGISTER includes `apollo:json` is not
visible in the public repos/docs; docs only require server-side registration of `apollo:json` for JSON mode.

### 1.2 `lunar:apollo` wire format (`google.protobuf.Any` envelope)

From `ApolloNetworkManager.sendPacket(Recipients, Message)`:
`Any packet = Any.pack(message); byte[] data = packet.toByteArray();` — the plugin payload **is** the serialized
`Any`, no extra header.

`google.protobuf.Any` (standard proto3):

| # | field | wire type | value |
|---|---|---|---|
| 1 | `type_url` | LEN (2) | `"type.googleapis.com/" + <fully-qualified protobuf message name>` (e.g. `type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage`) |
| 2 | `value` | LEN (2) | serialized message body |

- `Any.pack()` uses the `type.googleapis.com/` prefix. `decode_any` in our `apollo.rs` already accepts a
  bare full name too; official Java `Any.parseFrom` also accepts either (suffix after last `/`).
- Proto3 default omission: an empty message (e.g. `ResetWaypointsMessage`, `ResetBeaconsMessage`) packs to a
  `type_url` field only; field 2 is absent (verified against `lunar.jar` bytes in `apollo.rs` tests and
  against 0.2.10 descriptors).
- `Any.is(Class)` checks only the type name, not bytes; unknown types must be skipped gracefully.

**Join / registration sequence** (from docs + Apollo Java listeners):

1. Client joins; registers `lunar:apollo`; sends `PlayerHandshakeMessage` (serverbound). Evidence:
   <https://lunarclient.dev/apollo/developers/general> ("Do not rely on the PlayerJoinEvent ... the client
   has often not completed the Apollo registration handshake yet"), docs `events` page
   ("ApolloPlayerHandshakeEvent: Called when the client sends a PlayerHandshakeMessage"), the example
   serverbound listener, and third-party client analysis at <https://codeberg.org/openclient/OpenLunar>
   ("Plugin channel `lunar:apollo` — Registered on join; the client sends an Apollo `PlayerHandshakeMessage`
   protobuf containing `lunarClientVersion`, `minecraftVersion`, `installedMods`, and
   `embeddedCheckoutSupport`"). **ASSUMED:** exact ordering relative to the server's enable packet is not
   published; examples send enable modules + `UpdatePlayerWorldMessage` as soon as
   `PlayerRegisterChannelEvent(lunar:apollo)` fires, and separately handle the handshake.
2. Server sends `OverrideConfigurableSettingsMessage` listing enabled Apollo modules (see §1.4), then
   `UpdatePlayerWorldMessage { world }`. Docs note the world name is "required for some modules".
3. Server sends module packets (`DisplayBeaconBeamMessage`, etc.) on `lunar:apollo`.
4. Server-initiated roundtrips: server sends request (e.g. `PingRequest`) with `request_id`; client replies
   with the matching response (`PingResponse`) carrying the same `request_id` bytes. Examples time out after
   10 s. Paginated responses (`InstalledModsResponse`, `ModStatusResponse`) carry `page` and `total_pages`
   (0-based; last page is `total_pages - 1`).

Server-side Java handlers prove direction:

- Server→client senders: every module API's `ApolloManager.getNetworkManager().sendPacket(recipients, message)`
  (e.g. `BeamModuleImpl`, `BorderModuleImpl`, `CosmeticModuleImpl`, `TeamModuleImpl`, `ChatModuleImpl`).
- Client→server handlers: `ApolloPlayerManagerImpl.handlePlayerHandshake(PlayerHandshakeMessage)`;
  `PacketEnrichmentImpl.onReceivePacket` (7 message types); `TransferModuleImpl.onTransferResponse`
  (`TransferResponse`, `PingResponse`); `ModSettingModuleImpl.onReceivePacket`
  (`InstalledModsResponse`, `ModStatusResponse`, and any `OverrideConfigurableSettingsMessage`/`ConfigurableSettings`).
- `ApolloNetworkManager.receivePacket(UUID, byte[])` parses `Any.parseFrom(bytes)` on the server.

### 1.3 `apollo:json` framing

- Payload: UTF-8 JSON object (`new String(bytes, StandardCharsets.UTF_8)` → `JsonParser.parse(...).getAsJsonObject()`).
- Top-level envelope: a JSON object with **`"@type"`** = `"type.googleapis.com/<full message name>"`.
  Docs: "While constructing messages, note that the `@type` field isn't required if the message is being sent
  within a message." (i.e. nested messages are plain nested objects; only the top-level message carries `@type`).
- Field names in every official example are the **proto snake_case names** (`title_adventure_json_lines`,
  `display_time`, `server_ips`, `request_id`). The official example parsers read them snake_case.
  (Protobuf JSON parsers normally accept both the proto name and lowerCamelCase json_name; **ASSUMED** the
  client accepts both since the schema's `json_name` is standard lowerCamelCase; our writer should emit
  snake_case to match docs.)
- Well-known-type JSON mappings used by the examples:
  - `google.protobuf.Duration` → string like `"15s"`, `"1.500s"`, `"0.250s"` (from `JsonUtil.createDurationObject`).
  - `Uuid` (custom message) → `{"high64": "<unsigned decimal string>", "low64": "<unsigned decimal string>"}`.
  - `Color` → `{"color": <signed 32-bit int>}` (`Color.getRGB()`, e.g. CYAN = `-16711681`, RED = `-65536`, WHITE = `-1`).
  - `BlockLocation` / `Location` → `{"world":"world","x":..,"y":..,"z":..}` (`Location` uses doubles).
  - `EntityId` → `{"entity_id": <int>, "entity_uuid": {"high64":"...","low64":"..."}}`.
  - `google.protobuf.Value` map values → plain JSON values (bool / number / string / array / null). Over the
    wire `number_value` is a **double** (wire type 1, fixed64).
  - Enums: examples are inconsistent between numeric and string forms — both are shown in official code:
    `title_type: 1` (number), `staff_mods: [1,2,3]` (numbers), `visibility_override:
    "NAMETAG_VISIBILITY_OVERRIDE_NONE"` (string), `facing: "UP"` (string; enum value is `DIRECTION_UP`).
    Protobuf JSON semantics accept enum names or numbers; **ASSUMED** client accepts both.
  - `bytes request_id`: examples send `request_id` as the UUID string (`UUID.toString()`) in the JSON request
    and read it back as `payload.get("request_id").getAsString().replace("+", "-")` in
    `ApolloRoundtripJsonListener`. Standard protobuf JSON would encode bytes as base64, so the JSON path is
    clearly custom; **ASSUMED** the client echoes the request_id string verbatim and the `+`→`-` replace is a
    defensive workaround in the example (a UUID string never contains `+`).
- `apollo:json` is bidirectional: server→client display packets, client→server handshake/enrichment/roundtrip
  responses. Example server `sendPacket` = `player.sendPluginMessage(plugin, "apollo:json", json.toString().getBytes())`.

Example JSON payloads (verbatim shapes from official examples, minimal):

```json
{"@type":"type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage",
 "id":"spawn-beacon","location":{"world":"world","x":0,"y":60,"z":0},
 "color":{"color":-16711681}}
```

```json
{"@type":"type.googleapis.com/lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage",
 "configurable_settings":[
   {"apollo_module":"beam","enable":true},
   {"apollo_module":"title","enable":true,"properties":{"clear-title-on-server-switch":false}},
   {"apollo_module":"server_rule","enable":true,
    "properties":{"anti-portal-traps":true,"competitive-game":false,"brightness":50,
                  "competitive-commands":["/server","/servers","/hub"],"max-chat-length":256}}]}
```

### 1.4 Module enable / options packets (`ConfigurableSettings`)

`lunarclient.apollo.configurable.v1` (`lunarclient/apollo/configurable/v1/schema.proto`):

```proto
message ConfigurableSettings {
  oneof target {
    string lunar_client_mod = 1;   // Lunar Client mod id (e.g. "waypoints", "lighting")
    string apollo_module = 2;      // Apollo module id (e.g. "beam", "server_rule")
  }
  bool enable = 3;
  map<string, google.protobuf.Value> properties = 4;
}
message OverrideConfigurableSettingsMessage {
  repeated ConfigurableSettings configurable_settings = 1;
}
```

- Module ids (36 module classes in `api/src/main/java/com/lunarclient/apollo/module/`):
  `auto_text_hotkey`, `beam`, `border`, `chat`, `colored_fire`, `combat`, `cooldown`, `cosmetic` (private),
  `entity`, `glint`, `glow`, `height_limit`, `hologram`, `inventory`, `limb`, `marker`, `mod_setting`,
  `nametag`, `nick_hider`, `notification`, `packet_enrichment`, `pay_now`, `rich_presence`, `saturation`,
  `server_link`, `server_rule`, `staff_mod`, `stopwatch`, `team`, `tebex`, `title`, `tnt_countdown`,
  `totem_counter`, `transfer`, `vignette`, `waypoint`.
- The canonical enable list in the official examples (`ProtobufPacketUtil.APOLLO_MODULES`,
  `JsonPacketUtil.APOLLO_MODULES`) omits the private `cosmetic` module and lists 35 ids.
- `server_rule` and `mod_setting` have **no dedicated message protos**; they travel as
  `ConfigurableSettings` / `OverrideConfigurableSettingsMessage` properties:
  - target `apollo_module = "server_rule"` with module option keys such as `competitive-game`,
    `competitive-commands`, `disable-shaders`, `disable-chunk-reloading`, `disable-broadcasting`,
    `anti-portal-traps`, `override-brightness`, `brightness`, `override-nametag-render-distance`,
    `nametag-render-distance`, `override-max-chat-length`, `max-chat-length`, `crystal-optimizer`.
  - target `apollo_module = "mod_setting"` with property keys `"<mod_id>.<config-key>"`, e.g.
    `"lighting.enabled"`; `null` rolls back a server override (`ModSettingsJsonExample`).
  - target `lunar_client_mod = "<mod_id>"` with the same `"<mod_id>.<config-key>"` keys (Java `Option.getKey()`
    joins the `.node(...)` path with `"."`; `ModWaypoints.ENABLED` has node `("waypoints","enabled")`, so its
    key is `"waypoints.enabled"`). On the docs mod pages the `Config Key:` line is the suffix after the mod id
    (e.g. `enabled` for Waypoints). `research/apollo/mod-options.json` gives the authoritative full paths from
    the Java sources: **102 mod classes, 1,553 option keys**; `mod-options.docs.json` has the **99 documented
    mod pages / 1,312 documented keys** (types + defaults).
- `NetworkOptions` wraps option values: enums → string name, numbers → `number_value` (double), strings →
  `string_value`, booleans → `bool_value`, lists → `list_value` (`google.protobuf.ListValue`), `Color` →
  hex string, `null` → `null_value`.
- The client also accepts a bare `ConfigurableSettings` packed directly in `Any` (Apollo Java checks both
  `Any.is(OverrideConfigurableSettingsMessage.class)` and `Any.is(ConfigurableSettings.class)`).

---

## 2. Message catalog (official 0.2.10 / BSR main)

All messages are `proto3` in package `lunarclient.apollo.<module>.v1`. Field types below use proto names;
non-scalar types are shortened (`common.v1.Color` = `lunarclient.apollo.common.v1.Color`). Every unqualified
message referenced lives in the same package. `repeated` fields in proto3 are packed on the wire when the
element type is numeric/bool/enum.

### 2.0 Direction legend

| Direction | Meaning |
|---|---|
| **S→C** | Server sends to client (agent decodes inbound). |
| **C→S** | Client sends to server (agent must emit if emulating Lunar Client). |
| **RT** | Roundtrip pair: request S→C, response C→S with matching `request_id`. |

### 2.1 Common types (`common/v1/*`, `hud/v1/position.proto`)

| Message | Fields |
|---|---|
| `common.v1.Color` | `int32 color = 1` (ARGB bits; negative Java ints arrive as 10-byte varints) |
| `common.v1.BlockLocation` | `string world = 1; sint32 x = 2; sint32 y = 3; sint32 z = 4` |
| `common.v1.Location` | `string world = 1; double x = 2; double y = 3; double z = 4` |
| `common.v1.PlayerLocation` | `Location location = 1; float yaw = 2; float pitch = 3` |
| `common.v1.Cuboid2D` | `double min_x = 1; double min_z = 2; double max_x = 3; double max_z = 4` |
| `common.v1.Cuboid3D` | `double min_x = 1; double min_y = 2; double min_z = 3; double max_x = 4; double max_y = 5; double max_z = 6` |
| `common.v1.Uuid` | `fixed64 high64 = 1; fixed64 low64 = 2` |
| `common.v1.EntityId` | `int32 entity_id = 1; Uuid entity_uuid = 2` |
| `common.v1.Component` | `string content = 1; Color color = 2; repeated TextDecorator decorators = 3 (packed enum); repeated Component children = 4`. Nested enum `TextDecorator`: 0 UNSPECIFIED, 1 OBFUSCATED, 2 BOLD, 3 STRIKETHROUGH, 4 UNDERLINED, 5 ITALIC |
| `common.v1.Icon` | `oneof contents { ItemStackIcon item_stack = 1; SimpleResourceLocationIcon simple_resource_location = 2; AdvancedResourceLocationIcon advanced_resource_location = 3; ResourceLocationIcon resource_location = 4 }` |
| `common.v1.ItemStackIcon` | `oneof item { int32 item_id = 1; string item_name = 2 }; int32 custom_model_data = 3; Profile profile = 4; CustomModelData custom_model_data_object = 5; string potion = 6` |
| `common.v1.SimpleResourceLocationIcon` | `string resource_location = 1; int32 size = 2` |
| `common.v1.AdvancedResourceLocationIcon` | `string resource_location = 1; float width = 2; float height = 3; float min_u = 4; float max_u = 5; float min_v = 6; float max_v = 7` |
| `common.v1.ResourceLocationIcon` | `string resource_location = 1` |
| `common.v1.CustomModelData` | `repeated float floats = 1; repeated bool flags = 2; repeated string strings = 3; repeated int32 colors = 4` |
| `common.v1.Profile` | `Uuid id = 1; string texture = 2; string signature = 3` |
| `common.v1.Sound` | `oneof contents { SimpleResourceLocationSound simple_resource_location = 1 }`; `SimpleResourceLocationSound { string resource_location = 1 }` |
| `common.v1.TextPattern` (new in 0.2.10) | `oneof pattern { string regex = 1; string contains = 2; string starts_with = 3 }; bool case_sensitive = 4` |
| `common.v1.MinecraftVersion` | `string enum = 1` |
| `common.v1.LunarClientVersion` | `string git_branch = 1; string git_commit = 2; string semver = 3` |
| `hud.v1.HudPosition` | `float x = 1; float y = 2` |
| `google.protobuf.Duration` | `int64 seconds = 1; int32 nanos = 2` (well-known) |
| `google.protobuf.Timestamp` | `int64 seconds = 1; int32 nanos = 2` (well-known) |
| `google.protobuf.Value` | oneof: `null_value=1 (enum)`, `number_value=2 (double/fixed64)`, `string_value=3`, `bool_value=4`, `struct_value=5`, `list_value=6` |
| `google.protobuf.ListValue` | `repeated Value values = 1` |

### 2.2 Waypoint — CONFIRMED against official schema

`lunarclient.apollo.waypoint.v1` (`lunarclient/apollo/waypoint/v1/schema.proto`). **Our existing schema in
`crates/ojbs-core/src/apollo.rs` matches field-for-field, number-for-number.** All S→C.

| Message | Fields |
|---|---|
| `DisplayWaypointMessage` | `1 string name; 2 BlockLocation location; 3 Color color; 4 bool prevent_removal; 5 bool hidden; 6 bool show_beam; 7 bool highlight_block; 8 float highlight_block_line_width; 9 WaypointTextStyle style` |
| `ShowWaypointMessage` / `HideWaypointMessage` / `RemoveWaypointMessage` | `1 string name` |
| `ResetWaypointsMessage` | empty |
| `WaypointTextStyle` | `1 bool show_text; 2 bool only_show_text_when_looking_near; 3 bool show_icons; 4 float text_icon_scale; 5 float label_scale; 6 float box_padding; 7 bool box_borders; 8 bool text_shadow; 9 bool show_distance` |

Waypoint module option: `waypoint.server-handles-waypoints` (bool, default false; notifyClient).
Independent check: the existing `JAVA_DISPLAY` fixture in `apollo.rs` was re-encoded from the official 0.2.10
schema and is byte-identical (`research/apollo/fixtures.json` fixture 1, `matches_expected_any_hex: true`).

### 2.3 Beam — S→C

`lunarclient.apollo.beam.v1` (`beam/v1/schema.proto`).

| Message | Fields |
|---|---|
| `DisplayBeaconBeamMessage` | `1 string id; 2 Color color; 3 BlockLocation location` |
| `RemoveBeaconBeamMessage` | `1 string id` |
| `ResetBeaconBeamsMessage` | empty |

### 2.4 Border — S→C

`lunarclient.apollo.border.v1` (`border/v1/schema.proto`).

| Message | Fields |
|---|---|
| `DisplayBorderMessage` | `1 string id; 2 string world; 3 bool cancel_entry; 4 bool cancel_exit; 5 bool can_shrink_or_expand; 6 Color color; 7 Cuboid2D bounds; 8 int32 duration_ticks` |
| `RemoveBorderMessage` | `1 string id` |
| `ResetBordersMessage` | empty |

### 2.5 Cooldown — S→C

`lunarclient.apollo.cooldown.v1` (`cooldown/v1/schema.proto`).

| Message | Fields |
|---|---|
| `DisplayCooldownMessage` | `1 string name; 2 google.protobuf.Duration duration; 3 Icon icon; 4 CooldownStyle style` |
| `RemoveCooldownMessage` | `1 string name` |
| `ResetCooldownsMessage` | empty |
| `CooldownStyle` | `1 Color circle_start_color; 2 Color circle_end_color; 3 Color circle_edge_color; 4 Color text_color` |

### 2.6 Stopwatch / Timer — S→C

`lunarclient.apollo.stopwatch.v1` (`stopwatch/v1/schema.proto`). 12 messages.

| Message | Fields |
|---|---|
| `AddStopwatchMessage` | `1 string id; 2 string name; 3 bool reset_on_start; 4 bool prevent_modification; 5 bool hide_when_stopped; 6 string display_format; 7 Color text_color; 8 HudPosition hud_position` |
| `RemoveStopwatchMessage`, `StartStopwatchMessage`, `StopStopwatchMessage`, `ResetStopwatchMessage` | `1 string id` |
| `ResetStopwatchesMessage` | empty |
| `AddTimerMessage` | `1 string id; 2 string name; 3 Duration duration; 4 bool loop; 5 bool prevent_modification; 6 bool in_game_notification; 7 bool hide_when_stopped; 8 string display_format; 9 string title_text_adventure_json_lines; 10 Color text_color; 11 HudPosition hud_position` |
| `RemoveTimerMessage`, `StartTimerMessage`, `StopTimerMessage`, `ResetTimerMessage` | `1 string id` |
| `ResetTimersMessage` | empty |

### 2.7 Notification — S→C

`lunarclient.apollo.notification.v1` (`notification/v1/schema.proto`).

| Message | Fields |
|---|---|
| `DisplayNotificationMessage` | `1 string title; 2 string description; 3 string resource_location; 4 Duration display_time; 5 string title_adventure_json_lines; 6 string description_adventure_json_lines; 7 Icon icon` |
| `ResetNotificationsMessage` | empty |

### 2.8 Title — S→C

`lunarclient.apollo.title.v1` (`title/v1/schema.proto`).

| Symbol | Fields / values |
|---|---|
| `enum TitleType` | `0 TITLE_TYPE_UNSPECIFIED; 1 TITLE_TYPE_TITLE; 2 TITLE_TYPE_SUBTITLE` |
| `DisplayTitleMessage` | `1 TitleType title_type; 2 Component message; 3 float scale; 4 Duration fade_in_time; 5 Duration display_time; 6 Duration fade_out_time; 7 string adventure_json_message; 8 float interpolation_scale; 9 float interpolation_rate` |
| `ResetTitlesMessage` | empty |

Module option `title.clear-title-on-server-switch` (bool, notifyClient).

### 2.9 Staff Mod — S→C

`lunarclient.apollo.staffmod.v1` (`staffmod/v1/schema.proto`).

| Symbol | Fields / values |
|---|---|
| `enum StaffMod` | `0 STAFF_MOD_UNSPECIFIED; 1 STAFF_MOD_XRAY; 2 STAFF_MOD_BHOP; 3 STAFF_MOD_NAMETAGS` |
| `EnableStaffModsMessage` | `1 repeated StaffMod staff_mods (packed enum); 2 bool enabled_by_default` |
| `DisableStaffModsMessage` | `1 repeated StaffMod staff_mods (packed enum)` |

### 2.10 Team / teammates — S→C

`lunarclient.apollo.team.v1` (`team/v1/schema.proto`). Docs call the feature "Team"; the mod is `team-view`.

| Message | Fields |
|---|---|
| `TeamMember` | `1 Uuid player_uuid; 2 Component player_display_name; 3 Location location; 4 Color marker_color; 5 string adventure_json_player_name` |
| `UpdateTeamMembersMessage` | `1 repeated TeamMember members` (full replacement snapshot; examples re-send every tick; omit `location`/name when within tracking range) |
| `ResetTeamMembersMessage` | empty |

### 2.11 Nametag — S→C

`lunarclient.apollo.nametag.v1` (`nametag/v1/schema.proto`).

| Symbol | Fields / values |
|---|---|
| `enum NametagVisibilityOverride` | `0 ..._UNSPECIFIED; 1 NAMETAG_VISIBILITY_OVERRIDE_NONE; 2 NAMETAG_VISIBILITY_OVERRIDE_SHOWN; 3 NAMETAG_VISIBILITY_OVERRIDE_HIDDEN` |
| `OverrideNametagMessage` | `1 Uuid player_uuid; 2 repeated Component lines; 3 repeated string adventure_json_lines; 4 NametagVisibilityOverride visibility_override` |
| `ResetNametagMessage` | `1 Uuid player_uuid` |
| `ResetNametagsMessage` | empty |

### 2.12 Nick Hider — S→C

`lunarclient.apollo.nickhider.v1` (`nickhider/v1/schema.proto`).

| Message | Fields |
|---|---|
| `OverrideNickHiderMessage` | `1 string nick` |
| `ResetNickHiderMessage` | empty |

### 2.13 Hologram — S→C

`lunarclient.apollo.hologram.v1` (`hologram/v1/schema.proto`).

| Message | Fields |
|---|---|
| `DisplayHologramMessage` | `1 string id; 2 Location location; 3 repeated Component lines; 4 bool show_through_walls; 5 bool show_shadow; 6 bool show_background; 7 repeated string adventure_json_lines` |
| `RemoveHologramMessage` | `1 string id` |
| `ResetHologramsMessage` | empty |

### 2.14 Glow — S→C

`lunarclient.apollo.glow.v1` (`glow/v1/schema.proto`).

| Message | Fields |
|---|---|
| `OverrideGlowEffectMessage` | `1 Uuid player_uuid; 2 Color color` |
| `ResetGlowEffectMessage` | `1 Uuid player_uuid` |
| `ResetGlowEffectsMessage` | empty |

### 2.15 Colored Fire — S→C

`lunarclient.apollo.coloredfire.v1` (`coloredfire/v1/schema.proto`).

| Message | Fields |
|---|---|
| `OverrideColoredFireMessage` | `1 Uuid player_uuid; 2 Color color` |
| `ResetColoredFireMessage` | `1 Uuid player_uuid` |
| `ResetColoredFiresMessage` | empty (module option `persist-colors-on-unload`, bool, notifyClient) |

### 2.16 Entity (rainbow sheep / flip) — S→C

`lunarclient.apollo.entity.v1` (`entity/v1/schema.proto`).

| Message | Fields |
|---|---|
| `OverrideRainbowSheepMessage` | `1 repeated EntityId entity_ids` |
| `ResetRainbowSheepMessage` | `1 repeated EntityId entity_ids` |
| `FlipEntityMessage` | `1 repeated EntityId entity_ids` |
| `ResetFlipedEntityMessage` (sic, one "p") | `1 repeated EntityId entity_ids` |

### 2.17 Limb (hide armor / body parts) — S→C

`lunarclient.apollo.limb.v1` (`limb/v1/schema.proto`).

| Symbol | Fields / values |
|---|---|
| `enum ArmorPiece` | `0 UNSPECIFIED; 1 HELMET; 2 CHESTPLATE; 3 LEGGINGS; 4 BOOTS` |
| `enum BodyPart` | `0 UNSPECIFIED; 1 HEAD; 2 TORSO; 3 LEFT_ARM; 4 RIGHT_ARM; 5 LEFT_LEG; 6 RIGHT_LEG` |
| `HideArmorPiecesMessage` | `1 Uuid player_uuid; 2 repeated ArmorPiece armor_pieces` |
| `ResetArmorPiecesMessage` | `1 Uuid player_uuid; 2 repeated ArmorPiece armor_pieces` |
| `HideBodyPartMessage` | `1 Uuid player_uuid; 2 repeated BodyPart body_parts` |
| `ResetBodyPartMessage` | `1 Uuid player_uuid; 2 repeated BodyPart body_parts` |

### 2.18 Cosmetic / Emote / Spray — S→C (private module)

`lunarclient.apollo.cosmetic.v1` (`cosmetic/v1/schema.proto`), 15 messages. Private module (approval
required); the docs note NPC UUIDs must have least-significant bits 0 (`new UUID(msb, 0L)`), and sprays are
client-local, validated against loaded chunks.

| Message | Fields |
|---|---|
| `Cosmetic` | `1 int32 id; oneof options { 2 HatOptions hat_options; 3 CloakOptions cloak_options; 4 PetOptions pet_options; 5 BodyOptions body_options }` |
| `HatOptions` | `1 bool show_over_helmet; 2 bool show_over_skin_layer; 3 float height_offset` |
| `CloakOptions` | `1 bool use_cloth_physics` |
| `PetOptions` | `1 bool flip_shoulder` |
| `BodyOptions` | `1 bool show_over_chestplate; 2 bool show_over_leggings; 3 bool show_over_boots` |
| `EquipNpcCosmeticsMessage` | `1 Uuid npc_uuid; 2 repeated Cosmetic cosmetics; 3 bool copy_local_cosmetics` |
| `UnequipNpcCosmeticsMessage` | `1 Uuid npc_uuid; 2 repeated int32 cosmetic_ids` |
| `ResetNpcCosmeticsMessage` | `1 Uuid npc_uuid` |
| `Emote` | `1 int32 id; 2 int32 metadata` |
| `StartNpcEmoteMessage` | `1 Uuid npc_uuid; 2 Emote emote` |
| `StopNpcEmoteMessage` | `1 Uuid npc_uuid` |
| `ResetNpcEmotesMessage` | empty |
| `DisplaySprayMessage` | `1 int32 spray_id; 2 BlockLocation location; 3 packetenrichment.v1.Direction facing; 4 float rotation; 5 Duration duration` |
| `RemoveSprayMessage` | `1 int32 spray_id; 2 BlockLocation location` |
| `ResetSpraysMessage` | empty |

`packetenrichment.v1.Direction`: `0 UNSPECIFIED, 1 DOWN, 2 UP, 3 NORTH, 4 SOUTH, 5 WEST, 6 EAST`.

### 2.19 Packet Enrichment — C→S (requires enable + option flags)

`lunarclient.apollo.packetenrichment.v1` (multiple files: `packet.proto`, `player.proto`, `raytrace.proto`,
`chat.proto`, `inventory.proto`, `melee.proto`, `world.proto`). Client only sends a message when the matching
module option `<event>.send-packet` is enabled (default false in the example `enableModules` call):
`player-attack.send-packet`, `player-chat-open.send-packet`, `player-chat-close.send-packet`,
`player-inventory-open.send-packet`, `player-inventory-close.send-packet`, `player-use-item.send-packet`,
`player-use-item-bucket.send-packet`.

| Message | Fields |
|---|---|
| `PacketInfo` | `1 google.protobuf.Timestamp instantiation_time` |
| `PlayerInfo` | `1 Uuid player_uuid; 2 PlayerLocation location; 3 bool sneaking; 4 bool sprinting; 5 bool jumping; 6 float forward_speed; 7 float strafe_speed` |
| `PlayerAttackMessage` | `1 PacketInfo packet_info; 2 PlayerInfo target_info; 3 PlayerInfo attacker_info; 4 double distance` |
| `PlayerChatOpenMessage` | `1 PlayerInfo player_info; 2 PacketInfo packet_info` |
| `PlayerChatCloseMessage` | `1 PlayerInfo player_info; 2 PacketInfo packet_info` |
| `PlayerInventoryOpenMessage` | `1 PlayerInfo player_info; 2 PacketInfo packet_info` |
| `PlayerInventoryCloseMessage` | `1 PlayerInfo player_info; 2 PacketInfo packet_info` |
| `PlayerUseItemMessage` | `1 PacketInfo packet_info; 2 PlayerInfo player_info; 3 bool main_hand` |
| `PlayerUseItemBucketMessage` | `1 PacketInfo packet_info; 2 PlayerInfo player_info; 3 RayTraceResult ray_trace_result` |
| `RayTraceResult` | `oneof hit { BlockHit block = 1; EntityHit entity = 2; Miss miss = 3 }` |
| `BlockHit` | `1 Location hit_location; 2 BlockLocation block_location; 3 Direction direction` |
| `EntityHit` | `1 Location hit_location; 2 EntityId entity_id` |
| `Miss` | empty |

### 2.20 Height Limit — S→C

`lunarclient.apollo.heightlimit.v1` (`heightlimit/v1/schema.proto`).

| Message | Fields |
|---|---|
| `OverrideHeightLimitMessage` | `1 string world; 2 int32 limit; 3 string display_name_adventure_json_lines` |
| `RemoveHeightLimitMessage` | `1 string world` |
| `ResetHeightLimitsMessage` | empty |

### 2.21 Marker — S→C

`lunarclient.apollo.marker.v1` (`marker/v1/schema.proto`), 14 messages, 3 enums.

| Symbol | Fields / values |
|---|---|
| `DisplayMarkerMessage` | `1 string id; 2 Location location; 3 Uuid owner_id; 4 string owner_name; 5 MarkerFlag flag; 6 MarkerTarget target; 7 Duration duration; 8 bool in_game_notification; 9 bool chat_notify; 10 bool middle_click_remove; 11 MarkerStyle style` |
| `RemoveMarkerMessage` | `1 string id`; `ResetMarkersMessage` empty |
| `MarkerFlag` | `oneof flag { NormalMarker normal=1; DangerMarker danger=2; InfoMarker info=3; InterestMarker interest=4 }`; each has `1 Color color` |
| `MarkerTarget` | `oneof target { ItemTarget item=1; BlockTarget block=2; EntityTarget entity=3; PlayerTarget player=4 }`; `ItemTarget/BlockTarget { 1 ItemStackIcon item_stack }`, `EntityTarget { 1 string entity_type }`, `PlayerTarget { 1 Uuid uuid; 2 string name }` |
| `MarkerStyle` | `1 float scale; 2 bool animate_marker_on_hover; 3 bool compact_mode; 4 bool text_shadow; 5 string owner_suffix; 6 MarkerOwnerDisplay owner_display; 7 MarkerDisplayCondition show_owner; 8 ... show_coordinates; 9 ... show_distance; 10 ... show_description; 11 MarkerDescriptionDisplay description_display` |
| `MarkerDisplayCondition` | 0 UNSPECIFIED, 1 NEVER, 2 HOVER, 3 ALWAYS |
| `MarkerOwnerDisplay` | 0 UNSPECIFIED, 1 HEAD, 2 NAME |
| `MarkerDescriptionDisplay` | 0 UNSPECIFIED, 1 ICON, 2 TEXT |

### 2.22 TNT Countdown — S→C

`lunarclient.apollo.tntcountdown.v1` (`tntcountdown/v1/schema.proto`).

| Message | Fields |
|---|---|
| `SetTntCountdownMessage` | `1 EntityId entity_id; 2 int32 duration_ticks` |

Module options: `tnt-ticks` (int, notifyClient), `override-custom-ticks` (bool).

### 2.23 Totem Counter — S→C

`lunarclient.apollo.totemcounter.v1` (`totemcounter/v1/schema.proto`).

| Message | Fields |
|---|---|
| `TotemCounter` | `1 Uuid player_uuid; 2 int32 pops` (absolute total, not increment) |
| `OverrideTotemCountersMessage` | `1 repeated TotemCounter totem_counters` |
| `ResetTotemCounterMessage` | `1 repeated Uuid player_uuids` |
| `ResetTotemCountersMessage` | empty |

### 2.24 Chat (+ buttons, tabs, popups) — S→C; popup response C→S

`lunarclient.apollo.chat.v1` (`chat/v1/schema.proto`), 18 messages in 0.2.10 (7 in 0.2.7), plus
`lunarclient.apollo.button.v1` and `inventory.v1`. Chat buttons/tabs/popups are new in the 0.2.10 BSR/jar;
the public docs pages fetched do not yet cover popups/tabs (schema-only, no Java API usage in repo 1.3.0).

| Message | Fields |
|---|---|
| `DisplayLiveChatMessageMessage` | `1 int32 message_id; 2 string adventure_json_lines; 3 string tab_id` (`tab_id` added in 0.2.10) |
| `RemoveLiveChatMessageMessage` | `1 int32 message_id` |
| `ChatButton` | `1 button.v1.Button button` |
| `DisplayChatButtonsMessage` | `1 repeated ChatButton chat_buttons` |
| `RemoveChatButtonMessage` | `1 string id`; `ResetChatButtonsMessage` empty; `UpdateChatButtonMessage { 1 string id; 2 ButtonUpdate update }` |
| `ChatTab` | `1 string id; 2 ButtonContent display_name; 3 repeated common.v1.TextPattern patterns; 4 string input_prefix; 5 bool hide_from_all; 6 ButtonTooltip tooltip; 7 Color background_color` |
| `DisplayChatTabsMessage` / `UpdateChatTabMessage` / `RemoveChatTabMessage` / `ResetChatTabsMessage` | repeated ChatTab / id+ButtonUpdate / id / empty |
| `ChatPopupOption` | `1 string id; 2 string label_adventure_json_lines; oneof on_click { 3 string run_command; 4 string open_url; 5 ButtonClientAction client_action; 6 SelectChatTabAction select_chat_tab }` |
| `ChatPopup` | `1 string id; 2 string title_adventure_json_lines; 3 string description_adventure_json_lines; 4 Duration display_time; 5 repeated ChatPopupOption options` |
| `DisplayChatPopupMessage` | `1 ChatPopup chat_popup`; `RemoveChatPopupMessage { 1 string id }`; `ResetChatPopupsMessage` empty |
| `ChatPopupResponseMessage` | `1 string popup_id; 2 string option_id; 3 Status status` where `Status`: 0 UNSPECIFIED, 1 PICKED, 2 DISMISSED, 3 EXPIRED, 4 DROPPED. **C→S** (response to a displayed popup) — **ASSUMED** direction from semantics; no Java handler in repo 1.3.0 |

`button.v1` (`button/v1/button.proto`): `Button { 1 string id; 2 HudPosition position; 3 ButtonSize size; 4 ButtonShape shape; 5 Color background_color; 6 Color border_color; 7 ButtonContent content; 8 ButtonTooltip tooltip; oneof on_click { 9 string run_command; 10 string open_url; 11 ButtonClientAction client_action; 14 SelectChatTabAction select_chat_tab }; 12 Color hovered_background_color; 13 Color hovered_border_color }`; `ButtonSize { 1 float width; 2 float height }`; `ButtonContent { 1 repeated ButtonContentPart parts; 2 float scale }`; `ButtonContentPart { oneof part { 1 string adventure_json_text; 2 common.v1.Icon icon } }`; `ButtonTooltip { 1 repeated string adventure_json_lines }`; `ButtonUpdate { 1 ButtonContent content; 2 ButtonTooltip tooltip }`; `SelectChatTabAction { 1 string tab_id; 2 bool open_chat }`; enums `ButtonShape` (0 UNSPEC, 1 ROUNDED_SQUARE, 2 CIRCLE), `ButtonClientAction` (0 UNSPEC, 1 OPEN_MINIMAP_VIEW, 2 OPEN_WAYPOINTS_MENU).

`inventory.v1` has the same button surface plus `InventoryButton { Button button; InventoryButtonBox box }` and
`InventoryType` enum; see `research/apollo/protos/lunarclient/apollo/inventory/v1/schema.proto` for the full
set (not expanded here; lower parity value).

### 2.25 Server Link — S→C

`lunarclient.apollo.serverlink.v1` (`serverlink/v1/serverlink.proto`): `OverrideServerLinkResourceMessage { 1 ResourceLocationIcon icon }`, `ResetServerLinkResourceMessage` empty, `AddServerLinkMessage { 1 repeated ServerLink server_links }` where `ServerLink { 1 string id; 2 string display_name_adventure_json_lines; 3 string url }`, `RemoveServerLinkMessage { 1 repeated string server_link_ids }`, `ResetServerLinksMessage` empty.

### 2.26 Rich Presence — S→C

`lunarclient.apollo.richpresence.v1`: `OverrideServerRichPresenceMessage { 1 string game_name; 2 string game_variant_name; 3 string game_state; 4 string player_state; 5 string map_name; 6 string sub_server; 7 int32 team_current_size; 8 int32 team_max_size }`; `ResetServerRichPresenceMessage` empty.

### 2.27 Transfer / Ping / Mod Setting (roundtrip) — RT

`lunarclient.apollo.transfer.v1` (`transfer/v1/schema.proto`):

| Message | Direction | Fields |
|---|---|---|
| `PingRequest` | S→C | `1 bytes request_id; 2 repeated string server_ips` |
| `PingResponse` | C→S | `1 bytes request_id; 2 repeated PingData ping_data` |
| `PingData` | — | `1 string server_ip; 2 Status status; 3 int32 ping`; `Status`: 0 UNSPEC, 1 SUCCESS, 2 TIMED_OUT |
| `TransferRequest` | S→C | `1 bytes request_id; 2 string server_ip` |
| `TransferResponse` | C→S | `1 bytes request_id; 2 Status status`; `Status`: 0 UNSPEC, 1 ACCEPTED, 2 REJECTED |

`lunarclient.apollo.modsetting.v1` (`modsetting/v1/schema.proto`):

| Message | Direction | Fields |
|---|---|---|
| `InstalledModsRequest` | S→C | `1 bytes request_id` |
| `InstalledModsResponse` | C→S | `1 bytes request_id; 2 int32 page; 3 int32 total_pages; 4 repeated ModGroup mod_groups` |
| `ModGroup` | — | `1 Type type; 2 repeated Mod mods`; `Type`: 0 UNSPEC, 1 FABRIC_INTERNAL, 2 FABRIC_EXTERNAL, 3 FORGE_INTERNAL, 4 FORGE_EXTERNAL |
| `Mod` | — | `1 string id; 2 string version` |
| `ModStatusRequest` | S→C | `1 bytes request_id` |
| `ModStatusResponse` | C→S | `1 bytes request_id; 2 int32 page; 3 int32 total_pages; 4 repeated ModOptionStatus mod_options` |
| `ModOptionStatus` | — | `1 string key; 2 google.protobuf.Value value` |

`request_id` is the UTF-8 bytes of a UUID string (`ByteString.copyFromUtf8(requestId.toString())`); JSON
examples send/read it as a string. Requests are S→C, responses C→S (roundtrip); examples time out at 10 s.

### 2.28 Player handshake / world — C→S and S→C

`lunarclient.apollo.player.v1.handshake`:

| Message | Direction | Fields |
|---|---|---|
| `PlayerHandshakeMessage` | C→S | `1 MinecraftVersion minecraft_version; 2 LunarClientVersion lunar_client_version; 3 repeated ModMessage installed_mods; 4 EmbeddedCheckoutSupport embedded_checkout_support; 5 map<string, google.protobuf.Value> mod_status` |
| `ModMessage` | — | `1 string id; 2 string name; 3 string version; 4 ModMessage.Type type` (enum: 0 UNSPEC, 1 FABRIC_INTERNAL, 2 FABRIC_EXTERNAL, 3 FORGE_INTERNAL, 4 FORGE_EXTERNAL) |
| `EmbeddedCheckoutSupport` | — | 0 UNSPEC, 1 OVERLAY, 2 WINDOW |

`MinecraftVersion { 1 string enum }` carries names like `V1_8`, `V1_7`, ... (docs events page).
`lunarclient.apollo.player.v1.world`: `UpdatePlayerWorldMessage { 1 string world }` — **S→C**, required for some
modules.

### 2.29 Misc S→C modules

- `lunarclient.apollo.vignette.v1`: `DisplayVignetteMessage { 1 string resource_location; 2 float opacity }`, `ResetVignetteMessage` empty.
- `lunarclient.apollo.paynow.v1`: `OpenPayNowEmbeddedCheckoutMessage { 1 string checkout_token }` (S→C, private/approval).
- `lunarclient.apollo.tebex.v1`: `OpenTebexEmbeddedCheckoutMessage { 1 string basket_ident; 2 string locale }`.
- `lunarclient.apollo.pingmarker.v1` and `lunarclient.apollo.evnt.v1` exist in the 0.2.10 schema (event/ping
  marker display features); see `research/apollo/protos/` — not expanded.
- Configurable-only modules with **no** dedicated protos: `server_rule`, `mod_setting`, `saturation`, `glint`,
  `combat`, `auto_text_hotkey`, `inventory` buttons support (config keys only), `stopwatch`/`cooldown` mod
  options. Their client-side effect is driven by `ConfigurableSettings` properties.

---

## 3. JSON equivalents (verbatim shapes from official examples/docs)

Sources: `LunarClient/Apollo` `example/bukkit/json/...` classes and the docs module pages
(`https://lunarclient.dev/apollo/developers/modules/<module>` and
`.../lightweight/json/*`). Every server→client message above has a JSON form by replacing the `Any` envelope
with `@type` + snake_case fields.

| Module | Example JSON payload |
|---|---|
| Waypoint | `{"@type":"type.googleapis.com/lunarclient.apollo.waypoint.v1.DisplayWaypointMessage","name":"Rally","location":{"world":"world","x":120,"y":64,"z":-340},"color":{"color":-43776},"show_beam":true,"style":{"show_text":true,"label_scale":0.75}}` (field shape from proto; see fixtures) |
| Beam | `{"@type":"type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage","id":"spawn-beacon","location":{"world":"world","x":0,"y":60,"z":0},"color":{"color":-16711681}}`; remove `{"@type":"...RemoveBeaconBeamMessage","id":"spawn-beacon"}`; reset `{"@type":"...ResetBeaconBeamsMessage"}` |
| Border | `{"@type":"type.googleapis.com/lunarclient.apollo.border.v1.DisplayBorderMessage","id":"pvp-tagged-spawn","world":"world","cancel_entry":true,"cancel_exit":true,"can_shrink_or_expand":false,"color":{"color":-65536},"bounds":{"min_x":-50.0,"min_z":-50.0,"max_x":50.0,"max_z":50.0},"duration_ticks":1000}` |
| Cooldown | `{"@type":"type.googleapis.com/lunarclient.apollo.cooldown.v1.DisplayCooldownMessage","name":"enderpearl-cooldown","duration":"15s","icon":{"item_stack":{"item_name":"ENDER_PEARL","item_id":0}}}`; styled variant adds `"style"` with four `Color` sub-objects `circle_start_color` (docs: `new Color(255,85,85)`), `circle_end_color` (85,255,85), `circle_edge_color` (85,85,85), `text_color` (255,85,255); resource icon variant `{"simple_resource_location":{"resource_location":"lunar:logo/logo-64x64.png","size":24}}` |
| Notification | `{"@type":"type.googleapis.com/lunarclient.apollo.notification.v1.DisplayNotificationMessage","title_adventure_json_lines":"{\"color\":\"green\",\"text\":\"UHC Announcement\"}","description_adventure_json_lines":"...","display_time":"5s","resource_location":"textures/items/apple_golden.png"}`; reset `{"@type":"...ResetNotificationsMessage"}` |
| Title | `{"@type":"type.googleapis.com/lunarclient.apollo.title.v1.DisplayTitleMessage","title_type":1,"adventure_json_message":"{\"color\":\"green\",\"text\":\"Hello, player!\",\"bold\":true}","scale":1.0,"fade_in_time":"1.5s","display_time":"0.25s","fade_out_time":"0.3s"}`; interpolated adds `"interpolation_scale":1.0,"interpolation_rate":0.01` and uses `"scale":0.1`; durations are protobuf-JSON strings like `"1.5s"`, `"0.25s"`, `"0.3s"` |
| Team | `{"@type":"type.googleapis.com/lunarclient.apollo.team.v1.UpdateTeamMembersMessage","members":[{"player_uuid":{"high64":"17399138019505031291","low64":"0"},"marker_color":{"color":-1},"location":{"world":"world","x":5.5,"y":105.0,"z":-3.25},"adventure_json_player_name":"{\"color\":\"white\",\"text\":\"Steve\"}"}]}`; reset `{"@type":"...ResetTeamMembersMessage"}` |
| Staff Mod | `{"@type":"type.googleapis.com/lunarclient.apollo.staffmod.v1.EnableStaffModsMessage","staff_mods":[1,2,3],"enabled_by_default":true}`; disable same without `enabled_by_default` |
| Nametag | `{"@type":"type.googleapis.com/lunarclient.apollo.nametag.v1.OverrideNametagMessage","player_uuid":{"high64":"...","low64":"..."},"adventure_json_lines":["{\"italic\":true,\"color\":\"gray\",\"text\":\"[StaffMode]\"}","{\"color\":\"red\",\"text\":\"Steve\"}"],"visibility_override":"NAMETAG_VISIBILITY_OVERRIDE_NONE"}` |
| Hologram | `{"@type":"type.googleapis.com/lunarclient.apollo.hologram.v1.DisplayHologramMessage","id":"welcome-hologram","location":{"world":"world","x":5.0,"y":105.0,"z":0.0},"adventure_json_lines":["..."],"show_through_walls":true,"show_shadow":false,"show_background":true}` |
| Stopwatch | `{"@type":"type.googleapis.com/lunarclient.apollo.stopwatch.v1.AddStopwatchMessage","id":"parkour-stopwatch","name":"Parkour","reset_on_start":true,"prevent_modification":true,"hide_when_stopped":false,"display_format":"mm:ss","text_color":{"color":-16737750},"hud_position":{"x":-30.0,"y":30.0}}`; `AddTimerMessage` adds `duration:"45s"`, `loop`, `in_game_notification`, `title_text_adventure_json_lines` |
| Cosmetic | Equip: `{"@type":"type.googleapis.com/lunarclient.apollo.cosmetic.v1.EquipNpcCosmeticsMessage","npc_uuid":{"high64":"...","low64":"0"},"cosmetics":[{"id":434},{"id":5095,"pet_options":{"flip_shoulder":true}},{"id":3,"cloak_options":{"use_cloth_physics":true}}]}`; `copy_local_cosmetics:true` variant; unequip `{...,"npc_uuid":{...},"cosmetic_ids":[434,3654]}`; reset `{...,"npc_uuid":{...}}`; emote `StartNpcEmoteMessage {"npc_uuid":{...},"emote":{"id":56,"metadata":0}}`; spray `DisplaySprayMessage {"spray_id":123,"location":{"world":"world","x":10,"y":64,"z":20},"facing":"UP","rotation":0.0,"duration":"60s"}`; `RemoveSprayMessage {"spray_id":123}`; `ResetSpraysMessage {}` |
| Glow / Colored fire | `{"@type":"...glow.v1.OverrideGlowEffectMessage","player_uuid":{...},"color":{"color":-65536}}`; reset per-uuid / reset-all |
| Height limit | `{"@type":"...heightlimit.v1.OverrideHeightLimitMessage","world":"world_the_end","limit":150,"display_name_adventure_json_lines":"{\"color\":\"dark_purple\",\"text\":\"The End\"}"}` |
| TNT countdown | `{"@type":"...tntcountdown.v1.SetTntCountdownMessage","entity_id":{"entity_id":123,"entity_uuid":{"high64":"...","low64":"..."}},"duration_ticks":200}`; option via `ConfigurableSettings` `{"@type":"...ConfigurableSettings","apollo_module":"tnt_countdown","enable":true,"properties":{"tnt-ticks":160}}` |
| Totem counter | `{"@type":"...totemcounter.v1.OverrideTotemCountersMessage","totem_counters":[{"player_uuid":{...},"pops":3}]}`; reset per uuid `ResetTotemCounterMessage {"player_uuids":[{...}]}` |
| Server rule / mod setting | `{"@type":"type.googleapis.com/lunarclient.apollo.configurable.v1.ConfigurableSettings","apollo_module":"server_rule","enable":true,"properties":{"anti-portal-traps":true}}`; `{"...","apollo_module":"mod_setting","enable":true,"properties":{"lighting.enabled":false}}`; rollback sets `"lighting.enabled": null` |
| Transfer roundtrip | Request `{"@type":"type.googleapis.com/lunarclient.apollo.transfer.v1.TransferRequest","server_ip":"mc.hypixel.net","request_id":"<uuid>"}`; response `{"@type":"type.googleapis.com/lunarclient.apollo.transfer.v1.TransferResponse","request_id":"<uuid>","status":"STATUS_ACCEPTED"}` |
| Ping roundtrip | Request `{"@type":"type.googleapis.com/lunarclient.apollo.transfer.v1.PingRequest","server_ips":["mc.hypixel.net","minehut.com"],"request_id":"<uuid>"}`; response `{"@type":"...PingResponse","request_id":"<uuid>","ping_data":[{"server_ip":"mc.hypixel.net","status":"STATUS_SUCCESS","ping":25}]}` |
| Mod status roundtrip | Request `{"@type":"type.googleapis.com/lunarclient.apollo.modsetting.v1.ModStatusRequest","request_id":"<uuid>"}` (empty object + @type + request_id); response `{"@type":"...ModStatusResponse","request_id":"<uuid>","page":0,"total_pages":1,"mod_options":[{"key":"waypoints.enabled","value":true}]}`; `InstalledModsResponse` carries `mod_groups:[{"type":"TYPE_FABRIC_INTERNAL","mods":[{"id":"...","version":"..."}]}]` |

JSON notes:
- The official examples construct JSON with Gson `JsonObject`; `@type` is added only to the top-level object
  (nested `ConfigurableSettings` in the `configurable_settings` array omit `@type`; single-module examples add
  it).
- Adventure text fields are serialized Adventure `Component` JSON strings (e.g.
  `{"color":"green","text":"UHC Announcement"}`, children in `"extra"`, newline as `"\n"` or
  `{"text":"\n"}`); `adventure_json_lines` is an array of those strings, `..._adventure_json_lines` singular
  fields are a single string.
- `mod_setting` JSON example keys are `"<mod_id>.<option-key>"`; target field `apollo_module` is used for
  `mod_setting` in examples too (single message form with `@type` = `ConfigurableSettings`).

---

## 4. Artifact coordinates, versioning, and vendoring

### 4.1 Coordinates

| Item | Value |
|---|---|
| Maven coordinates | `com.lunarclient:apollo-protos:<version>` |
| Latest version | `0.2.10` (metadata `lastUpdated 20261216015716`) |
| Version used by Apollo repo 1.3.0 | `0.2.7` (`gradle/libs.versions.toml` → `protobuf = "0.2.7"`); docs Getting Started pages also show `0.2.7` |
| All published versions | 0.0.6 … 0.0.9, 0.1.0 … 0.1.9, 0.2.0 … 0.2.10 (plus 0.2.2-feat-snapshot-publishing.1) |
| Repositories | `https://repo.lunarclient.dev` and Google Artifact Registry `https://us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public` (Apollo repo `settings.gradle.kts`) |
| Source of `.proto` files | Buf Schema Registry `buf.build/lunarclient/apollo` (docs `apollo/internals/protocol-buffers` and `developers/lightweight/protobuf` point there); archive `https://buf.build/lunarclient/apollo/archive/main.zip` |
| License | Apollo project is MIT (`license.txt`, Copyright (c) 2026 Moonsworth). The `.proto` files on BSR carry no separate license header; **ASSUMED** same MIT terms as the Apollo repo. Facts-only schemas are safe to vendor with attribution; keep this dossier's source URLs alongside. |

### 4.2 Extracting schemas without BSR

The jars contain no `.proto` files, but every generated `*Proto.class` (0.2.7) or
`*Proto$InternalDescriptors.class` (0.2.10) embeds the serialized `FileDescriptorProto` in its constant pool
(`descriptorData` string chunks). `research/apollo/descriptor_set.bin` was reconstructed from 0.2.10 classes
and equals the BSR `main` descriptor set. `catalog.json` is the flattened message/field/enum listing.

### 4.3 0.2.7 → 0.2.10 delta

Added: `button.v1.SelectChatTabAction`; `common.v1.TextPattern`; `chat.v1.ChatTab`,
`DisplayChatTabsMessage`, `UpdateChatTabMessage`, `RemoveChatTabMessage`, `ResetChatTabsMessage`,
`ChatPopup`, `ChatPopupOption`, `ChatPopupResponseMessage(.Status)`, `DisplayChatPopupMessage`,
`RemoveChatPopupMessage`, `ResetChatPopupsMessage`. Changed: `button.v1.Button` adds
`14 SelectChatTabAction select_chat_tab` to oneof `on_click`; `chat.v1.DisplayLiveChatMessageMessage` adds
`3 string tab_id`. No fields removed. Everything else is identical between 0.2.7 and 0.2.10.

### 4.4 Vendored artifacts (`research/apollo/`)

| Path | Contents |
|---|---|
| `protos/lunarclient/apollo/**` | 60 official `.proto` files, verbatim BSR `main` archive (== 0.2.10). Compiles clean with `protoc 35.1 -I . -I <well-known-types>`. |
| `descriptor_set.bin` | Binary `FileDescriptorSet` for all 60 files (0.2.10). |
| `catalog.json` | 239 flattened symbols: full names, fields (number, label, type, type_name, json_name, oneof, packed), enum values. |
| `fixtures.json` | 9 canonical fixtures (Any hex + body hex + proto JSON), see §6. |
| `mod-options.json` | Java-extracted Lunar Client mod identifiers and 1,553 option paths/types/defaults/notify flags from `api/.../mods/impl/Mod*.java` (102 classes). |
| `mod-options.docs.json` | Docs-extracted data from the 99 `lunarclient.dev/apollo/developers/mods/*` pages (1,312 config keys with type/default). |
| `module-options.json` | 36 Apollo modules: id, name, `client_notify`, option paths/types/defaults from `api/.../module/**`. |

---

## 5. Proposed Rust plan for extending `ojbs-core::apollo` (no new crates)

### 5.1 What the current codec already has vs what is missing

Present in `crates/ojbs-core/src/apollo.rs`: `Reader` with varint, tag, length-delimited bytes/string/message,
fixed32 float, skip (wires 0/1/2/5), zigzag sint32 decode/encode, `Any` envelope encode/decode, boolean,
int32 (signed, 10-byte negative varints), string/message/bytes writes, module-specific decoders for the 9
waypoint types.

Missing wire primitives, in order of need:

1. **fixed64 / double (wire type 1)** — `Uuid.high64/low64`, `Location`/`Cuboid2D`/`Cuboid3D` doubles,
   `google.protobuf.Value.number_value` (double), `fixed64` write for UUIDs.
2. **Packed repeated fields** — proto3 default for numeric/bool/enum repeated fields. Read: wire type 2 payload
   parsed as repeated scalars (accept both packed and unpacked wire 0/5/1 for robustness). Write: emit a single
   wire-2 packed field. Needed for `repeated ArmorPiece`, `BodyPart`, `StaffMod`, `int32 cosmetic_ids`,
   `float floats`, `bool flags`, `int32 colors`.
3. **Enums as `i32` with optional name mapping** — keep unknown numeric values (forward-compatible).
4. **oneof** — codec-level: last-set field wins (`Option<T>` per variant). No special wire handling beyond
   normal optional fields; dispatch by field number.
5. **Maps** — wire-identical to repeated message entries `{key=1, value=2}`. Needed for
   `ConfigurableSettings.properties` (`map<string, Value>`) and `PlayerHandshakeMessage.mod_status`. Decode
   into `Vec<(String, Value)>` or `BTreeMap` (std only); duplicate keys last-wins.
6. **Well-known types** (small hand-written codecs in `apollo/common.rs`):
   - `Duration`/`Timestamp`: `int64 seconds = 1` (varint, **not** zigzag), `int32 nanos = 2`.
   - `Value`: oneof `1 null_value (enum)`, `2 number_value (double, fixed64)`, `3 string_value`,
     `4 bool_value`, `5 struct_value (Struct: repeated ValueEntry fields=1)`, `6 list_value (ListValue:
     repeated Value values=1)`.
   - `ListValue`, `Struct` recursively.
7. **Signed/unsigned 64-bit helpers** — `varint` returns `u64` already; add `int64` (cast) and `uint64`
   accessors, and `google.protobuf.Timestamp` ISO/epoch helpers only if needed (JSON only).
8. **Raw body retention for `Unsupported`** — change `ApolloMessage::Unsupported(String)` or add a variant
   holding `type_url + raw value bytes` so unknown/unsupported messages can be logged, forwarded, or decoded
   later without losing bytes. (Signature change in `apollo.rs` is owned by the other engineer; propose adding
   `Unsupported { type_name: String, value: Vec<u8> }` or keeping a parallel `decode_any_raw` API for the
   agent's forwarder.)
9. **Writer parity** — add `put_fixed64`, `put_double`, `put_int64`, `put_enum`, `put_packed_*`,
   `put_message_if_nonempty`, map-entry encoder, and a generic `encode_any(type_name, body)` helper so every
   module only writes its own message encoder.

### 5.2 Module codec structure

Two viable shapes:

- **A — one file per module family (recommended).** Keep `apollo.rs` as the public facade (`Channel`,
  `ApolloMessage`, `decode_any`, `encode_any`, state machines) and split internals into
  `crates/ojbs-core/src/apollo/`:
  - `wire.rs` — `Reader`/`Writer` primitives above.
  - `common.rs` — `Color`, `BlockLocation`, `Location`, `Cuboid2D`, `Uuid`, `EntityId`, `Component`, `Icon`
    (+ `ItemStackIcon`, resource icons), `Duration`, `Value`/`ListValue`/`Struct`.
  - `modules/<family>.rs` — one file per module (`beam.rs`, `border.rs`, `cooldown.rs`, `notification.rs`,
    `title.rs`, `team.rs`, `staff_mod.rs`, `cosmetic.rs`, `stopwatch.rs`, `configurable.rs`, ...), each with
    `pub fn decode_<msg>(&[u8]) -> Result<T, ApolloError>` and `pub fn encode_<msg>(&T) -> Vec<u8>`.
  - A single `dispatch(type_name, &[u8])` match in `apollo.rs` mapping full names to codecs.
  Why: explicit field numbers stay greppable and auditable against `research/apollo/protos/`; zero macro
  machinery; modules can be added independently without touching existing codecs; matches the existing
  hand-rolled style of `apollo.rs` and the repo's no-new-deps rule.
- **B — table/macro-driven generic schema.** A `FieldSpec` table + generic derive macro. Faster for 200+
  messages, but reintroduces a reflection layer and makes oneofs/maps/well-known types awkward. Not worth it
  for the 8-module backlog; revisit only if full 239-symbol coverage is needed.

State machines: keep one `ApolloState` (or per-domain states) alongside `ApolloWaypoints` — `Beams { by_id }`,
`Borders`, `Cooldowns`, `Notifications`, `Titles`, `TeamMembers`, `StaffMods`, `Cosmetics`, etc. — each
applying decoded S→C messages and producing a snapshot for the HUD/overlay JSON, reusing the existing
`save`/`load` atomic-snapshot pattern. `Unsupported` stays a no-op. Keep `MAX_MESSAGE_BYTES` gate at the
`Any` boundary; add per-field bounds (string/bytes lengths, repeated count cap, recursion depth cap for
`Component`/`Value`) so malformed payloads fail closed.

For **`apollo:json`**: add a separate lightweight path in `ojbs-core` (e.g. `apollo/json.rs` or a sibling
`apollo_json.rs`) using `serde_json` (already a dependency of `ojbs-core`; confirmed by `apollo.rs` `use
serde_json`). Parse top-level object, read `@type` (strip `type.googleapis.com/`), dispatch on the same
message names to typed structs mirroring the proto structs, with `#[serde(rename_all = "snake_case")]` and a
custom `Duration` string deserializer (`"<sec>[.<frac>]s"`), UUID as `{high64,low64}` decimal strings, Color as
`{color: i32}`, enums accepting string or integer. Unknown `@type` returns the raw `serde_json::Value` for
logging. JSON decode can feed the same state machines. Agent integration is separate (`ojbs-agent`): watch
channel `apollo:json` in the same custom-payload hook, and consider registering both channels in
`send_apollo_register`.

### 5.3 Ordered backlog slice (8 units, highest parity per unit first)

| # | Unit | Messages / types | Why now |
|---|---|---|---|
| 1 | Wire primitives + common types | `wire.rs` + `common.rs`: `Uuid`, `Color`, `BlockLocation`, `Location`, `Cuboid2D`, `Component`, `Icon`/`ItemStackIcon`/resource icons, `Duration`, `google.protobuf.Value`/`ListValue`/`Struct` | Unblocks every other module; fixes fixed64/double/packed/map/well-known gaps. |
| 2 | Beam | `DisplayBeaconBeamMessage`, `RemoveBeaconBeamMessage`, `ResetBeaconBeamsMessage` | Simplest non-waypoint visible module; 3 messages; validates common `Color`+`BlockLocation` end-to-end. |
| 3 | Border | `DisplayBorderMessage`, `RemoveBorderMessage`, `ResetBordersMessage` | Adds `Cuboid2D` doubles + ticks; high visibility on PvP servers. |
| 4 | Cooldown | `DisplayCooldownMessage`, `RemoveCooldownMessage`, `ResetCooldownsMessage`, `CooldownStyle` | Adds `Duration` + `Icon` union; common HUD overlay. |
| 5 | Notification | `DisplayNotificationMessage`, `ResetNotificationsMessage` | Adds `Duration` + Adventure JSON strings; trivial after #1/#4. |
| 6 | Title (+ player world + configurable) | `DisplayTitleMessage`, `ResetTitlesMessage`, `TitleType`; `UpdatePlayerWorldMessage`; `OverrideConfigurableSettingsMessage`/`ConfigurableSettings` (incl. `server_rule`/`mod_setting` properties) | Title needs enum + Component + 3 Durations; configurable settings makes `server_rule`, `mod_setting`, and module enabling observable/decodable; `UpdatePlayerWorldMessage` is required by world-scoped modules. |
| 7 | Team + Staff Mod | `UpdateTeamMembersMessage`, `ResetTeamMembersMessage`; `EnableStaffModsMessage`, `DisableStaffModsMessage`, `StaffMod` | Team needs Uuid+Component+Location; staff mod validates packed repeated enums. Both are frequent parity requests. |
| 8 | Cosmetic / Emote / Spray | `EquipNpcCosmeticsMessage`, `UnequipNpcCosmeticsMessage`, `ResetNpcCosmeticsMessage`, `StartNpcEmoteMessage`, `StopNpcEmoteMessage`, `ResetNpcEmotesMessage`, `DisplaySprayMessage`, `RemoveSprayMessage`, `ResetSpraysMessage`, `Cosmetic` oneof + 4 options, `Emote` | Biggest single parity jump for Lunar Client cosmetics; exercises oneofs, Uuid, Direction enum, Duration. Private module but schema is public. |

Deferred to the next slice after the above: `apollo:json` typed decoders for units 2–8 (generic pass-through
first, then typed), stopwatch/timer, nametag, nick_hider, hologram, glow, colored fire, limb, entity, marker,
height_limit, tnt_countdown, totem_counter, server_link, rich_presence, chat (+buttons/popups/tabs), inventory
buttons, transfer/ping/modstatus roundtrip, handshake emission, packet enrichment emission.

**Client-side emission note:** to behave like a real Apollo client toward servers, the agent eventually needs
to send (C→S) `PlayerHandshakeMessage` after REGISTER, roundtrip responses for `PingRequest`/`TransferRequest`/
`InstalledModsRequest`/`ModStatusRequest`, `ChatPopupResponseMessage`, and optionally packet-enrichment
messages when enabled. The codec work in units 1–8 gives the primitives; emission can be a later
`encode_any` path using the same message codecs.

### 5.4 Testing strategy

- Load `research/apollo/fixtures.json` as test vectors: decode `any_hex` → struct, re-encode → exact
  `any_hex` for every fixture (the waypoint vector already matches `JAVA_DISPLAY` byte-for-byte).
- Add negative tests for each new primitive: truncated fixed64/double, oversized length prefixes, packed
  field with wrong wire type, malformed map entry (missing key/value), recursion depth in `Component`/`Value`.
- Keep the BSR descriptor set (`research/apollo/descriptor_set.bin`) as the reference when adding a module:
  field numbers in Rust codecs must be checked against `catalog.json`.
- For `apollo:json`, round-trip the verbatim JSON snippets from §3 and docs pages.

---

## 6. Concrete decoded fixtures (from official schema + doc example values)

Generated by compiling the official BSR/0.2.10 `.proto` files with `protoc 35.1` and building messages with the
official example values (see `research/apollo/fixtures.json` for full `body_hex`, `any_hex`, and
`proto_json_snake_case`). Fixture 1 is byte-identical to the existing `JAVA_DISPLAY` test vector, proving the
extracted schema matches `lunar.jar`.

| Type | `any_hex` (plugin payload to send/decode) | Decoded proto JSON (snake_case) |
|---|---|---|
| `lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage` | `0a47747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e6265616d2e76312e446973706c6179426561636f6e4265616d4d65737361676512260a0c737061776e2d626561636f6e120b08ffff83f8ffffffffff011a090a05776f726c641878` | `{"id":"spawn-beacon","color":{"color":-16711681},"location":{"world":"world","y":60}}` |
| `lunarclient.apollo.border.v1.DisplayBorderMessage` | `0a45747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e626f726465722e76312e446973706c6179426f726465724d65737361676512530a107076702d7461676765642d737061776e1205776f726c6418012001320b088080fcffffffffffff013a240900000000000049c01100000000000049c019000000000000494021000000000000494040e807` | `{"id":"pvp-tagged-spawn","world":"world","cancel_entry":true,"cancel_exit":true,"color":{"color":-65536},"bounds":{"min_x":-50.0,"min_z":-50.0,"max_x":50.0,"max_z":50.0},"duration_ticks":1000}` |
| `lunarclient.apollo.cooldown.v1.DisplayCooldownMessage` | `0a49747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e636f6f6c646f776e2e76312e446973706c6179436f6f6c646f776e4d657373616765122a0a13656e646572706561726c2d636f6f6c646f776e1202080f1a0f0a0d120b454e4445525f504541524c` | `{"name":"enderpearl-cooldown","duration":"15s","icon":{"item_stack":{"item_name":"ENDER_PEARL"}}}` (`item_name` wins the `ItemStackIcon.item` oneof; `item_id:0` is the proto3 default) |
| `lunarclient.apollo.notification.v1.DisplayNotificationMessage` | `0a51747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e6e6f74696669636174696f6e2e76312e446973706c61794e6f74696669636174696f6e4d65737361676512f9011a1f74657874757265732f6974656d732f6170706c655f676f6c64656e2e706e67220208052a2b7b22636f6c6f72223a22677265656e222c2274657874223a2255484320416e6e6f756e63656d656e74227d32a4017b22636f6c6f72223a22726564222c2274657874223a225548432073746172747320696e2035206d696e757465732e2e2e222c226578747261223a5b7b2274657874223a225c6e227d2c7b22636f6c6f72223a227768697465222c2274657874223a2247657420726561647921227d2c7b2274657874223a225c6e227d2c7b22636f6c6f72223a22676f6c64222c2274657874223a22476f6f64206c75636b21227d5d7d` | `{"resource_location":"textures/items/apple_golden.png","display_time":"5s","title_adventure_json_lines":"{\"color\":\"green\",\"text\":\"UHC Announcement\"}","description_adventure_json_lines":"{...}"}` |
| `lunarclient.apollo.title.v1.DisplayTitleMessage` | `0a43747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e7469746c652e76312e446973706c61795469746c654d657373616765125708011d0000803f220808011080cab5ee012a051080e59a7732061080c6868f013a357b22636f6c6f72223a22677265656e222c2274657874223a2248656c6c6f2c20706c6179657221222c22626f6c64223a747275657d` | `{"title_type":"TITLE_TYPE_TITLE","scale":1.0,"fade_in_time":"1.500s","display_time":"0.250s","fade_out_time":"0.300s","adventure_json_message":"{\"color\":\"green\",\"text\":\"Hello, player!\",\"bold\":true}"}` |
| `lunarclient.apollo.team.v1.UpdateTeamMembersMessage` | `0a47747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e7465616d2e76312e5570646174655465616d4d656d626572734d65737361676512600a5e0a09097b48971ad82776f11a220a05776f726c64110000000000001640190000000000405a40210000000000000ac0220b08ffffffffffffffffff012a207b22636f6c6f72223a227768697465222c2274657874223a225374657665227d` | `{"members":[{"player_uuid":{"high64":"17399138019505031291"},"location":{"world":"world","x":5.5,"y":105.0,"z":-3.25},"marker_color":{"color":-1},"adventure_json_player_name":"{\"color\":\"white\",\"text\":\"Steve\"}"}]}` |
| `lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage` | `0a5a747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e636f6e666967757261626c652e76312e4f76657272696465436f6e666967757261626c6553657474696e67734d65737361676512ee010a0812046265616d18010a2d12057469746c65180122220a1c636c6561722d7469746c652d6f6e2d7365727665722d737769746368120220000ab201120b7365727665725f72756c65180122170a11616e74692d706f7274616c2d74726170731202200122390a14636f6d70657469746976652d636f6d6d616e64731221321f0a091a072f7365727665720a0a1a082f736572766572730a061a042f68756222160a10636f6d70657469746976652d67616d651202200022170a0a6272696768746e6573731209110000000000004940221c0a0f6d61782d636861742d6c656e6774681209110000000000007040` | `{"configurable_settings":[{"apollo_module":"beam","enable":true},{"apollo_module":"title","enable":true,"properties":{"clear-title-on-server-switch":false}},{"apollo_module":"server_rule","enable":true,"properties":{"max-chat-length":256.0,"brightness":50.0,"competitive-game":false,"competitive-commands":["/server","/servers","/hub"],"anti-portal-traps":true}}]}` |
| `lunarclient.apollo.cosmetic.v1.DisplaySprayMessage` | `0a46747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e636f736d657469632e76312e446973706c617953707261794d65737361676512180801120e0a05776f726c641014188001202818022a02083c` | `{"spray_id":1,"location":{"world":"world","x":10,"y":64,"z":20},"facing":"DIRECTION_UP","duration":"60s"}` |
| `lunarclient.apollo.waypoint.v1.DisplayWaypointMessage` (reference check) | `0a49...` = exact existing `JAVA_DISPLAY` hex from `apollo.rs` (see `fixtures.json`) | matches `sample_display()` in `apollo.rs` |

All fixture 2–9 bytes are synthesized from official schema + official doc example values, not captured from a
live server; the waypoint fixture proves the schema-correct encoding matches `lunar.jar`. The cooldown
fixture's `item_name` wins the `ItemStackIcon.item` oneof (setting both `item_id` and `item_name` keeps the
last one, matching the docs example's `createItemStackIconObject("ENDER_PEARL", 0)`).

---

## 7. ASSUMED / unverified items (explicit)

1. **Client handshake trigger order** — client sends `PlayerHandshakeMessage` on join after registering
   `lunar:apollo` (corroborated by OpenLunar analysis + docs events/general), but exact ordering relative to
   the server's enable-module packet is not published. Treat as "send immediately after REGISTER on join".
2. **Whether Lunar Client's REGISTER includes `apollo:json`** — docs only require server-side registration of
   `apollo:json` for JSON mode; the JSON example's REGISTER is emitted by Bukkit's
   `registerOutgoingPluginChannel(plugin, "apollo:json")` on the server. Our agent registering
   `lunar:apollo,apollo:json` is a safe superset (unverified whether client itself registers `apollo:json`).
3. **JSON enum and field-name acceptance** — examples mix numeric and string enums and use snake_case; client
   protobuf-JSON parser behavior (lowerCamelCase acceptance, enum numbers vs names) is assumed standard
   protobuf JSON.
4. **`request_id` JSON encoding** — examples send UUID string and parse with `.replace("+", "-")`; assumed
   echoed verbatim as a string (standard protobuf JSON would be base64 bytes; the JSON path is custom).
5. **Chat popup response direction** — `ChatPopupResponseMessage` is assumed C→S (client answers a displayed
   popup); it is new in 0.2.10 with no public Java handler or docs page yet.
6. **`lunarclient:pm`** — legacy channel not referenced in Apollo sources; assumed out of scope.
7. **Proto license** — BSR files carry no header; assumed MIT like the Apollo repo.
8. **Exact Adventure JSON serialization** — fixture strings use the docs' GsonComponentSerializer shape;
   byte-exact `adventure_json_*` strings are client-generated and only need to be valid Adventure JSON.
9. **`enabled_by_default` semantics** and cosmetic/spray ids in examples are runtime values, not protocol
   constants; fixture spray_id=1 is arbitrary.
