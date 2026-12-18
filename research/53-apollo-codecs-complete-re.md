# 53 - Apollo protocol and plugin channels: complete inventory vs ours

Read-only research desk, 2026-12-18, Windows PowerShell. Tags: `[LOCAL]` = direct evidence on this
machine (lunar.jar generated classes under `%TEMP%\lunar-re`, decompiled with Vineflower on JDK 21;
the vendored schemas under `research/apollo/protos`; our tree), `[INFERRED]` = my deduction, not
directly observed. Nothing in the repo was modified except creating this file.

Scope: every `lunarclient.apollo.*` symbol in Lunar's client jar, its channel and wire shape,
direction, defaults, our codec status, and Lunar's own Apollo registration/handshake/plugin frame
flow.

## 0. Headline numbers

- 60 schema files: 215 messages, 22 enums, 506 fields, 12 oneofs `[LOCAL]` (counted from
  `research/apollo/protos`).
- All 237 message/enum symbols in those schemas exist as generated classes in `lunar.jar`
  `[LOCAL]` (presence check over `%TEMP%\lunar-re`, 0 missing).
- Field numbers in `lunar.jar` match the vendored schemas on every checkable message: 178
  multi-field builders parsed from `javap` switches, 0 unexplained mismatches `[LOCAL]` (§2).
- There are no Apollo opcodes or numeric plugin-message ids. A 1.8.9 plugin message is a channel
  string plus bytes; Apollo discriminates messages by `google.protobuf.Any.type_url` `[LOCAL]`.
- Lunar's client Apollo manager speaks both `lunar:apollo` (binary `Any`) and `apollo:json`
  (protobuf JSON), and sends replies in whichever format last arrived `[LOCAL]` (§4).
- Our binary codec dispatches 35 `type_url`s across 11 families; our JSON path has 17 match arms
  with 5 lossy ones. 27 of the 38 schema families have no top-level codec `[LOCAL]` (§6).

## 1. Transport, channels and addressing

### 1.1 Channels

| Channel | Direction | Payload | Evidence |
|---|---|---|---|
| `lunar:apollo` | bidirectional | serialized `google.protobuf.Any` (binary) | `[LOCAL]` `jfsirfzndwwttr` static init registers it; `ApolloManager.PLUGIN_MESSAGE_CHANNEL = "lunar:apollo"` |
| `apollo:json` | bidirectional | protobuf JSON (`JsonFormat`) of the same `Any` | `[LOCAL]` `jfsirfzndwwttr.exmlgyilxbcutf = "apollo:json"`; JSON parser/printer in the same class |
| `lunarclient:pm` | legacy | Lunar's old private payloads | `[LOCAL]` listed in `ovgjspnoepvruf.yxfeipayrzcglq` and in the REGISTER-intersection special case; the Apollo manager does not parse it |
| `badlion:timers` | unrelated | not Apollo | `[LOCAL]` same channel list |

Lunar's own registered channel list is exactly
`["lunar:apollo", "apollo:json", "lunarclient:pm", "badlion:timers"]`
(`[LOCAL]` `com.moonsworth.lunar.client.vlspwwxersubbc.ovgjspnoepvruf.yxfeipayrzcglq`).
`worldedit:cui` maps to the `worldeditcui` mod in the same class.

### 1.2 Addressing: no opcode, no message id

1.8.9 carries plugin messages as `C17PacketCustomPayload(channel: string, data: bytes)`. Apollo adds
no header inside `data`: the payload *is* the serialized `Any` `[LOCAL]` (`ApolloNetworkManager.sendPacket`:
`Any.pack(message).toByteArray()`).

`google.protobuf.Any` on the wire:

| # | field | wire type | value |
|---|---|---|---|
| 1 | `type_url` | LEN (2) | `type.googleapis.com/<full protobuf name>` |
| 2 | `value` | LEN (2) | serialized message body; omitted by proto3 when empty |

The client dispatcher matches the full name after the last `/`, so a bare `lunarclient.apollo...`
name in field 1 also resolves `[LOCAL]` `qcnnugebhfwhks.ilghigzdfylrcm`. Unknown `type_url`s are
dropped silently (`ifqbgphoxulqod` returns false) `[LOCAL]`.

### 1.3 Binary vs JSON variants

Both channels carry the same message set; JSON is not a different schema.

- Inbound `[LOCAL]` `jfsirfzndwwttr.xhlblpbyomhtpb`: if the channel is `lunar:apollo` or
  `apollo:json`, the client cancels the event, remembers which channel it was
  (`shmgqpkyjvobgs = channel.equals("apollo:json")`), then either `Any.parseFrom(bytes)` or
  `JsonFormat.parser().usingTypeRegistry(registry).merge(text, Any.newBuilder())`.
- Outbound `[LOCAL]` `jfsirfzndwwttr.ryhlmokyrksmmj`: prints the `Any` with
  `JsonFormat.printer().usingTypeRegistry(registry).preservingProtoFieldNames().includingDefaultValueFields()`
  when the last inbound was JSON, otherwise sends `Any.toByteArray()` on `lunar:apollo`.
- The JSON printer therefore emits **snake_case proto field names** and **default-valued fields**;
  the parser accepts both snake_case and lowerCamelCase (standard protobuf JSON) `[LOCAL]`.
- The `TypeRegistry` is built from every message type the client registered, asynchronously at
  class-init `[LOCAL]` (`ibfwozknkqofbu.krierfzcdffyme()`).
- Our codec has a hand-written JSON reader instead of a schema-driven one; §7 lists the 17 arms.

### 1.4 Direction and defaults

All fields are proto3: default `""`/`0`/`false`/empty repeated/absent message, and oneofs have no
default member. Directions below follow the schemas plus the Apollo module code:

- Client -> server (13 message types): `PlayerHandshakeMessage`, `InstalledModsResponse`,
  `ModStatusResponse`, `PingResponse`, `TransferResponse`, `ChatPopupResponseMessage`, and the
  seven `packetenrichment` messages (`PlayerAttackMessage`, `PlayerChatOpenMessage`,
  `PlayerChatCloseMessage`, `PlayerInventoryOpenMessage`, `PlayerInventoryCloseMessage`,
  `PlayerUseItemMessage`, `PlayerUseItemBucketMessage`) `[LOCAL]` (server-side handlers in
  `TransferModuleImpl`, `PacketEnrichmentImpl`, `ModSettingModuleImpl`; the handshake sender is
  `jfsirfzndwwttr.fophhnrtxnrwyu`).
- Server -> client: every display/override/reset message, the `modsetting` requests, the
  `transfer` requests, `UpdatePlayerWorldMessage`, and `ChatPopupResponseMessage`'s counterparts
  `[LOCAL]`/`[INFERRED]` per row in §2.
- Helper messages (`common.*`, `button.*`, `hud.*`, `ConfigurableSettings`) travel both ways
  `[LOCAL]`.
- `evnt.*`: no public Bukkit module and no direction visible in the client; marked
  `S->C [INFERRED]` (event-server-only family, research/44).

## 2. Complete schema inventory

Method. The tables below are generated from the 60 vendored `.proto` files (BSR
`buf.build/lunarclient/apollo`, identical to `apollo-protos` 0.2.10 per research/03). Every message
and enum was then checked against `lunar.jar`:

1. Presence: for each symbol, `com/lunarclient/apollo/.../<Name>.class` exists in `%TEMP%\lunar-re`
   - 237/237 present `[LOCAL]`.
2. Field numbers: `javap -p -c` over all 215 generated `$Builder` classes; the
   `mergeFrom(CodedInputStream)` `lookupswitch` tag values were shifted right by 3 and compared
   with the schema's field-number set. 178 messages have a switch; all match after oneof members
   are folded into their parent message. The 12 without a switch are oneof-only or single-field
   messages whose members appear in the enclosing message's switch `[LOCAL]`. No field-number
   difference was found.

Notation: `N type name` = field N; `repeated`/`optional` shown when present; `(oneof x)` marks
oneof membership; `[deprecated = true]` and other options are copied from the schema. `dir` is
S->C, C->S, or `both (helper)`.

Wire format per field follows protobuf: varint (0) for `int32`/`int64`/`uint32`/`uint64`/`bool`/
enum, zigzag varint for `sint32`/`sint64`, fixed32 (5) for `float`, fixed64 (1) for `double`,
length-delimited (2) for `string`/`bytes`/messages/maps and packed repeated scalars. Every message
can travel as binary `Any` or as protobuf JSON (S1.3); the JSON key is the lowerCamelCase form of
the field name, with snake_case also accepted by a spec-compliant parser.

### `beam/v1/schema.proto` - `lunarclient.apollo.beam.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayBeaconBeamMessage` | message | 1 string id; 2 lunarclient.apollo.common.v1.Color color; 3 lunarclient.apollo.common.v1.BlockLocation location | S->C |
| `RemoveBeaconBeamMessage` | message | 1 string id | S->C |
| `ResetBeaconBeamsMessage` | message | (empty) | S->C |

### `border/v1/schema.proto` - `lunarclient.apollo.border.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayBorderMessage` | message | 1 string id; 2 string world; 3 bool cancel_entry; 4 bool cancel_exit; 5 bool can_shrink_or_expand; 6 lunarclient.apollo.common.v1.Color color; 7 lunarclient.apollo.common.v1.Cuboid2D bounds; 8 int32 duration_ticks | S->C |
| `RemoveBorderMessage` | message | 1 string id | S->C |
| `ResetBordersMessage` | message | (empty) | S->C |

### `button/v1/button.proto` - `lunarclient.apollo.button.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `ButtonShape` | enum | BUTTON_SHAPE_UNSPECIFIED=0, BUTTON_SHAPE_ROUNDED_SQUARE=1, BUTTON_SHAPE_CIRCLE=2 | both (helper) |
| `ButtonClientAction` | enum | BUTTON_CLIENT_ACTION_UNSPECIFIED=0, BUTTON_CLIENT_ACTION_OPEN_MINIMAP_VIEW=1, BUTTON_CLIENT_ACTION_OPEN_WAYPOINTS_MENU=2 | both (helper) |
| `SelectChatTabAction` | message | 1 string tab_id; 2 bool open_chat | both (helper) |
| `ButtonSize` | message | 1 float width; 2 float height | both (helper) |
| `ButtonContentPart` | message | 1 string adventure_json_text (oneof part); 2 lunarclient.apollo.common.v1.Icon icon (oneof part) | both (helper) |
| `ButtonTooltip` | message | 1 repeated string adventure_json_lines | both (helper) |
| `ButtonContent` | message | 1 repeated ButtonContentPart parts; 2 float scale | both (helper) |
| `Button` | message | 1 string id; 2 lunarclient.apollo.hud.v1.HudPosition position; 3 ButtonSize size; 4 ButtonShape shape; 5 lunarclient.apollo.common.v1.Color background_color; 6 lunarclient.apollo.common.v1.Color border_color; 7 ButtonContent content; 8 ButtonTooltip tooltip; 9 string run_command (oneof on_click); 10 string open_url (oneof on_click); 11 ButtonClientAction client_action (oneof on_click); 12 lunarclient.apollo.common.v1.Color hovered_background_color; 13 lunarclient.apollo.common.v1.Color hovered_border_color; 14 SelectChatTabAction select_chat_tab (oneof on_click) | both (helper) |
| `ButtonUpdate` | message | 1 ButtonContent content; 2 ButtonTooltip tooltip | both (helper) |

### `chat/v1/schema.proto` - `lunarclient.apollo.chat.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayLiveChatMessageMessage` | message | 1 int32 message_id; 2 string adventure_json_lines; 3 string tab_id | S->C |
| `RemoveLiveChatMessageMessage` | message | 1 int32 message_id | S->C |
| `ChatButton` | message | 1 lunarclient.apollo.button.v1.Button button | S->C |
| `DisplayChatButtonsMessage` | message | 1 repeated ChatButton chat_buttons | S->C |
| `RemoveChatButtonMessage` | message | 1 string id | S->C |
| `ResetChatButtonsMessage` | message | (empty) | S->C |
| `UpdateChatButtonMessage` | message | 1 string id; 2 lunarclient.apollo.button.v1.ButtonUpdate update | S->C |
| `ChatTab` | message | 1 string id; 2 lunarclient.apollo.button.v1.ButtonContent display_name; 3 repeated lunarclient.apollo.common.v1.TextPattern patterns; 4 string input_prefix; 5 bool hide_from_all; 6 lunarclient.apollo.button.v1.ButtonTooltip tooltip; 7 lunarclient.apollo.common.v1.Color background_color | S->C |
| `UpdateChatTabMessage` | message | 1 string id; 2 lunarclient.apollo.button.v1.ButtonUpdate update | S->C |
| `DisplayChatTabsMessage` | message | 1 repeated ChatTab chat_tabs | S->C |
| `RemoveChatTabMessage` | message | 1 string id | S->C |
| `ResetChatTabsMessage` | message | (empty) | S->C |
| `ChatPopupOption` | message | 1 string id; 2 string label_adventure_json_lines; 3 string run_command (oneof on_click); 4 string open_url (oneof on_click); 5 lunarclient.apollo.button.v1.ButtonClientAction client_action (oneof on_click); 6 lunarclient.apollo.button.v1.SelectChatTabAction select_chat_tab (oneof on_click) | S->C |
| `ChatPopup` | message | 1 string id; 2 string title_adventure_json_lines; 3 string description_adventure_json_lines; 4 google.protobuf.Duration display_time; 5 repeated ChatPopupOption options | S->C |
| `DisplayChatPopupMessage` | message | 1 ChatPopup chat_popup | S->C |
| `RemoveChatPopupMessage` | message | 1 string id | S->C |
| `ResetChatPopupsMessage` | message | (empty) | S->C |
| `ChatPopupResponseMessage` | message | 1 string popup_id; 2 string option_id; 3 Status status | C->S |
| `ChatPopupResponseMessage.Status` | enum | STATUS_UNSPECIFIED=0, STATUS_PICKED=1, STATUS_DISMISSED=2, STATUS_EXPIRED=3, STATUS_DROPPED=4 | C->S |

### `coloredfire/v1/schema.proto` - `lunarclient.apollo.coloredfire.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideColoredFireMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 lunarclient.apollo.common.v1.Color color | S->C |
| `ResetColoredFireMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid | S->C |
| `ResetColoredFiresMessage` | message | (empty) | S->C |

### `common/v1/color.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `Color` | message | 1 int32 color | both (helper) |

### `common/v1/component.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `Component` | message | 1 string content; 2 lunarclient.apollo.common.v1.Color color; 3 repeated TextDecorator decorators; 4 repeated Component children | both (helper) |
| `Component.TextDecorator` | enum | TEXT_DECORATOR_UNSPECIFIED=0, TEXT_DECORATOR_OBFUSCATED=1, TEXT_DECORATOR_BOLD=2, TEXT_DECORATOR_STRIKETHROUGH=3, TEXT_DECORATOR_UNDERLINED=4, TEXT_DECORATOR_ITALIC=5 | both (helper) |

### `common/v1/cuboid.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `Cuboid2D` | message | 1 double min_x; 2 double min_z; 3 double max_x; 4 double max_z | both (helper) |
| `Cuboid3D` | message | 1 double min_x; 2 double min_y; 3 double min_z; 4 double max_x; 5 double max_y; 6 double max_z | both (helper) |

### `common/v1/entityid.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `EntityId` | message | 1 int32 entity_id; 2 lunarclient.apollo.common.v1.Uuid entity_uuid | both (helper) |

### `common/v1/icon.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `ItemStackIcon` | message | 1 int32 item_id (oneof item); 2 string item_name (oneof item); 3 int32 custom_model_data [deprecated = true]; 4 lunarclient.apollo.common.v1.Profile profile; 5 lunarclient.apollo.common.v1.CustomModelData custom_model_data_object; 6 string potion | both (helper) |
| `SimpleResourceLocationIcon` | message | 1 string resource_location; 2 int32 size | both (helper) |
| `AdvancedResourceLocationIcon` | message | 1 string resource_location; 2 float width; 3 float height; 4 float min_u; 5 float max_u; 6 float min_v; 7 float max_v | both (helper) |
| `ResourceLocationIcon` | message | 1 string resource_location | both (helper) |
| `Icon` | message | 1 ItemStackIcon item_stack (oneof contents); 2 SimpleResourceLocationIcon simple_resource_location (oneof contents); 3 AdvancedResourceLocationIcon advanced_resource_location (oneof contents); 4 ResourceLocationIcon resource_location (oneof contents) | both (helper) |

### `common/v1/item.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `CustomModelData` | message | 1 repeated float floats; 2 repeated bool flags; 3 repeated string strings; 4 repeated int32 colors | both (helper) |

### `common/v1/location.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `BlockLocation` | message | 1 string world; 2 sint32 x; 3 sint32 y; 4 sint32 z | both (helper) |
| `PlayerLocation` | message | 1 Location location; 2 float yaw; 3 float pitch | both (helper) |
| `Location` | message | 1 string world; 2 double x; 3 double y; 4 double z | both (helper) |

### `common/v1/pattern.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `TextPattern` | message | 1 string regex (oneof pattern); 2 string contains (oneof pattern); 3 string starts_with (oneof pattern); 4 bool case_sensitive | both (helper) |

### `common/v1/profile.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `Profile` | message | 1 lunarclient.apollo.common.v1.Uuid id; 2 string texture; 3 string signature | both (helper) |

### `common/v1/sound.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `SimpleResourceLocationSound` | message | 1 string resource_location | both (helper) |
| `Sound` | message | 1 SimpleResourceLocationSound simple_resource_location (oneof contents) | both (helper) |

### `common/v1/uuid.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `Uuid` | message | 1 fixed64 high64; 2 fixed64 low64 | both (helper) |

### `common/v1/version.proto` - `lunarclient.apollo.common.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `MinecraftVersion` | message | 1 string enum | both (helper) |
| `LunarClientVersion` | message | 1 string git_branch; 2 string git_commit; 3 string semver | both (helper) |

### `configurable/v1/schema.proto` - `lunarclient.apollo.configurable.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `ConfigurableSettings` | message | 1 string lunar_client_mod (oneof target); 2 string apollo_module (oneof target); 3 bool enable; 4 map map<string,google.protobuf.Value> properties | both (helper) |
| `OverrideConfigurableSettingsMessage` | message | 1 repeated ConfigurableSettings configurable_settings | S->C |

### `cooldown/v1/schema.proto` - `lunarclient.apollo.cooldown.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayCooldownMessage` | message | 1 string name; 2 google.protobuf.Duration duration; 3 lunarclient.apollo.common.v1.Icon icon; 4 CooldownStyle style | S->C |
| `RemoveCooldownMessage` | message | 1 string name | S->C |
| `ResetCooldownsMessage` | message | (empty) | S->C |
| `CooldownStyle` | message | 1 lunarclient.apollo.common.v1.Color circle_start_color; 2 lunarclient.apollo.common.v1.Color circle_end_color; 3 lunarclient.apollo.common.v1.Color circle_edge_color; 4 lunarclient.apollo.common.v1.Color text_color | S->C |

### `cosmetic/v1/schema.proto` - `lunarclient.apollo.cosmetic.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `EquipNpcCosmeticsMessage` | message | 1 lunarclient.apollo.common.v1.Uuid npc_uuid; 2 repeated Cosmetic cosmetics; 3 bool copy_local_cosmetics | S->C |
| `UnequipNpcCosmeticsMessage` | message | 1 lunarclient.apollo.common.v1.Uuid npc_uuid; 2 repeated int32 cosmetic_ids | S->C |
| `ResetNpcCosmeticsMessage` | message | 1 lunarclient.apollo.common.v1.Uuid npc_uuid | S->C |
| `Cosmetic` | message | 1 int32 id; 2 HatOptions hat_options (oneof options); 3 CloakOptions cloak_options (oneof options); 4 PetOptions pet_options (oneof options); 5 BodyOptions body_options (oneof options) | S->C |
| `HatOptions` | message | 1 bool show_over_helmet; 2 bool show_over_skin_layer; 3 float height_offset | S->C |
| `CloakOptions` | message | 1 bool use_cloth_physics | S->C |
| `PetOptions` | message | 1 bool flip_shoulder | S->C |
| `BodyOptions` | message | 1 bool show_over_chestplate; 2 bool show_over_leggings; 3 bool show_over_boots | S->C |
| `StartNpcEmoteMessage` | message | 1 lunarclient.apollo.common.v1.Uuid npc_uuid; 2 Emote emote | S->C |
| `StopNpcEmoteMessage` | message | 1 lunarclient.apollo.common.v1.Uuid npc_uuid | S->C |
| `ResetNpcEmotesMessage` | message | (empty) | S->C |
| `Emote` | message | 1 int32 id; 2 int32 metadata | S->C |
| `DisplaySprayMessage` | message | 1 int32 spray_id; 2 lunarclient.apollo.common.v1.BlockLocation location; 3 lunarclient.apollo.packetenrichment.v1.Direction facing; 4 float rotation; 5 google.protobuf.Duration duration | S->C |
| `RemoveSprayMessage` | message | 1 int32 spray_id; 2 lunarclient.apollo.common.v1.BlockLocation location | S->C |
| `ResetSpraysMessage` | message | (empty) | S->C |

### `entity/v1/schema.proto` - `lunarclient.apollo.entity.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideRainbowSheepMessage` | message | 1 repeated lunarclient.apollo.common.v1.EntityId entity_ids | S->C |
| `ResetRainbowSheepMessage` | message | 1 repeated lunarclient.apollo.common.v1.EntityId entity_ids | S->C |
| `FlipEntityMessage` | message | 1 repeated lunarclient.apollo.common.v1.EntityId entity_ids | S->C |
| `ResetFlipedEntityMessage` | message | 1 repeated lunarclient.apollo.common.v1.EntityId entity_ids | S->C |

### `evnt/v1/character.proto` - `lunarclient.apollo.evnt.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `CharacterType` | enum | CHARACTER_TYPE_UNSPECIFIED=0, CHARACTER_TYPE_ANGEL=1, CHARACTER_TYPE_AXEL=2, CHARACTER_TYPE_BANJAX=3, CHARACTER_TYPE_DAEDRA=4, CHARACTER_TYPE_FROSKA=5, CHARACTER_TYPE_GRANNY=6, CHARACTER_TYPE_GREAT_MAGE=7, CHARACTER_TYPE_IGNUS=8, CHARACTER_TYPE_TULABOT=9, CHARACTER_TYPE_SIR_BLOCK=10, CHARACTER_TYPE_HARMONY=11 | S->C [INFERRED] |
| `CharacterAbilityMessage` | message | 1 lunarclient.apollo.evnt.v1.CharacterType character_type; 2 repeated string abilities_adventure | S->C [INFERRED] |
| `OverrideCharacterCosmeticMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 lunarclient.apollo.evnt.v1.CharacterType character_type; 3 string suit_name | S->C [INFERRED] |
| `OverrideCharacterAbilityMessage` | message | 1 repeated CharacterAbilityMessage abilities | S->C [INFERRED] |
| `OverrideCharacterMessage` | message | 1 lunarclient.apollo.evnt.v1.CharacterType character_type; 2 lunarclient.apollo.common.v1.Uuid player_uuid; 3 lunarclient.apollo.common.v1.Color color; 4 bool equipped; 5 string suit_name | S->C [INFERRED] |

### `evnt/v1/cosmetics.proto` - `lunarclient.apollo.evnt.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideCosmeticResourcesMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 lunarclient.apollo.evnt.v1.CharacterType character_type; 3 string model_path; 4 string animation_path; 5 string texture_path | S->C [INFERRED] |
| `UpdateCosmeticsMessage` | message | 1 repeated string model_locations; 2 repeated string animation_locations | S->C [INFERRED] |
| `OverrideCharacterSuitResourcesMessage` | message | 1 lunarclient.apollo.evnt.v1.CharacterType character_type; 2 repeated string suit_names | S->C [INFERRED] |

### `evnt/v1/event.proto` - `lunarclient.apollo.evnt.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `EventPlayerStatusMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 float health; 3 float ultimate_percentage; 4 int64 respawn_at | S->C [INFERRED] |
| `EventStatusOverviewMessage` | message | 1 repeated EventPlayerStatusMessage team_one_status; 2 repeated EventPlayerStatusMessage team_two_status | S->C [INFERRED] |
| `EventTeamStatusMessage` | message | 1 float top_wither_health; 2 float top_crystal_health; 3 float middle_wither_health; 4 float middle_crystal_health; 5 float bottom_wither_health; 6 float bottom_crystal_health; 7 float dragon_health | S->C [INFERRED] |
| `EventGameOverviewMessage` | message | 1 EventTeamStatusMessage team_one_status; 2 EventTeamStatusMessage team_two_status; 3 float tier_three_health; 4 int64 game_start_time; 5 bool wither_shields; 6 bool lock_game_time; 7 int64 mid_respawn_time | S->C [INFERRED] |
| `EventPlayerMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 string player_name_adventure; 3 lunarclient.apollo.evnt.v1.CharacterType character_type; 4 bool team_one | S->C [INFERRED] |
| `EventOverviewMessage` | message | 1 repeated EventPlayerMessage players | S->C [INFERRED] |

### `evnt/v1/gui.proto` - `lunarclient.apollo.evnt.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `GuiType` | enum | GUI_TYPE_UNSPECIFIED=0, GUI_TYPE_SUIT=1, GUI_TYPE_CHARACTER_SELECTION=2, GUI_TYPE_OBSERVER_UI=3, GUI_TYPE_WELCOME_UI=4, GUI_TYPE_ESC=5, GUI_TYPE_PLAYER_INVENTORY=6 | S->C [INFERRED] |
| `OpenGuiMessage` | message | 1 GuiType gui_type | S->C [INFERRED] |
| `CloseGuiMessage` | message | 1 GuiType gui_type | S->C [INFERRED] |

### `evnt/v1/hearttexture.proto` - `lunarclient.apollo.evnt.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideHeartTextureMessage` | message | 1 int32 location_x; 2 bool hardcore | S->C [INFERRED] |
| `ResetHeartTextureMessage` | message | (empty) | S->C [INFERRED] |

### `glow/v1/schema.proto` - `lunarclient.apollo.glow.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideGlowEffectMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 lunarclient.apollo.common.v1.Color color | S->C |
| `ResetGlowEffectMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid | S->C |
| `ResetGlowEffectsMessage` | message | (empty) | S->C |

### `heightlimit/v1/schema.proto` - `lunarclient.apollo.heightlimit.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideHeightLimitMessage` | message | 1 string world; 2 int32 limit; 3 string display_name_adventure_json_lines | S->C |
| `RemoveHeightLimitMessage` | message | 1 string world | S->C |
| `ResetHeightLimitsMessage` | message | (empty) | S->C |

### `hologram/v1/schema.proto` - `lunarclient.apollo.hologram.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayHologramMessage` | message | 1 string id; 2 lunarclient.apollo.common.v1.Location location; 3 repeated lunarclient.apollo.common.v1.Component lines [deprecated = true]; 4 bool show_through_walls; 5 bool show_shadow; 6 bool show_background; 7 repeated string adventure_json_lines | S->C |
| `RemoveHologramMessage` | message | 1 string id | S->C |
| `ResetHologramsMessage` | message | (empty) | S->C |

### `hud/v1/position.proto` - `lunarclient.apollo.hud.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `HudPosition` | message | 1 float x; 2 float y | both (helper) |

### `inventory/v1/schema.proto` - `lunarclient.apollo.inventory.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `InventoryButtonBox` | enum | INVENTORY_BUTTON_BOX_UNSPECIFIED=0, INVENTORY_BUTTON_BOX_LEFT=1, INVENTORY_BUTTON_BOX_RIGHT=2 | S->C |
| `InventoryType` | enum | INVENTORY_TYPE_UNSPECIFIED=0, INVENTORY_TYPE_PLAYER=1 | S->C |
| `InventoryButton` | message | 1 lunarclient.apollo.button.v1.Button button; 2 InventoryType inventory_type; 3 InventoryButtonBox box | S->C |
| `DisplayInventoryButtonsMessage` | message | 1 repeated InventoryButton inventory_buttons | S->C |
| `RemoveInventoryButtonMessage` | message | 1 string id | S->C |
| `ResetInventoryButtonsMessage` | message | (empty) | S->C |
| `UpdateInventoryButtonMessage` | message | 1 string id; 2 lunarclient.apollo.button.v1.ButtonUpdate update | S->C |

### `limb/v1/schema.proto` - `lunarclient.apollo.limb.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `ArmorPiece` | enum | ARMOR_PIECE_UNSPECIFIED=0, ARMOR_PIECE_HELMET=1, ARMOR_PIECE_CHESTPLATE=2, ARMOR_PIECE_LEGGINGS=3, ARMOR_PIECE_BOOTS=4 | S->C |
| `BodyPart` | enum | BODY_PART_UNSPECIFIED=0, BODY_PART_HEAD=1, BODY_PART_TORSO=2, BODY_PART_LEFT_ARM=3, BODY_PART_RIGHT_ARM=4, BODY_PART_LEFT_LEG=5, BODY_PART_RIGHT_LEG=6 | S->C |
| `HideArmorPiecesMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 repeated ArmorPiece armor_pieces | S->C |
| `ResetArmorPiecesMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 repeated ArmorPiece armor_pieces | S->C |
| `HideBodyPartMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 repeated BodyPart body_parts | S->C |
| `ResetBodyPartMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 repeated BodyPart body_parts | S->C |

### `marker/v1/schema.proto` - `lunarclient.apollo.marker.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayMarkerMessage` | message | 1 string id; 2 lunarclient.apollo.common.v1.Location location; 3 lunarclient.apollo.common.v1.Uuid owner_id; 4 string owner_name; 5 MarkerFlag flag; 6 MarkerTarget target; 7 google.protobuf.Duration duration; 8 bool in_game_notification; 9 bool chat_notify; 10 bool middle_click_remove; 11 MarkerStyle style | S->C |
| `RemoveMarkerMessage` | message | 1 string id | S->C |
| `ResetMarkersMessage` | message | (empty) | S->C |
| `MarkerFlag` | message | 1 NormalMarker normal (oneof flag); 2 DangerMarker danger (oneof flag); 3 InfoMarker info (oneof flag); 4 InterestMarker interest (oneof flag) | S->C |
| `NormalMarker` | message | 1 lunarclient.apollo.common.v1.Color color | S->C |
| `DangerMarker` | message | 1 lunarclient.apollo.common.v1.Color color | S->C |
| `InfoMarker` | message | 1 lunarclient.apollo.common.v1.Color color | S->C |
| `InterestMarker` | message | 1 lunarclient.apollo.common.v1.Color color | S->C |
| `MarkerTarget` | message | 1 ItemTarget item (oneof target); 2 BlockTarget block (oneof target); 3 EntityTarget entity (oneof target); 4 PlayerTarget player (oneof target) | S->C |
| `ItemTarget` | message | 1 lunarclient.apollo.common.v1.ItemStackIcon item_stack | S->C |
| `BlockTarget` | message | 1 lunarclient.apollo.common.v1.ItemStackIcon item_stack | S->C |
| `EntityTarget` | message | 1 string entity_type | S->C |
| `PlayerTarget` | message | 1 lunarclient.apollo.common.v1.Uuid uuid; 2 string name | S->C |
| `MarkerStyle` | message | 1 float scale; 2 bool animate_marker_on_hover; 3 bool compact_mode; 4 bool text_shadow; 5 string owner_suffix; 6 MarkerOwnerDisplay owner_display; 7 MarkerDisplayCondition show_owner; 8 MarkerDisplayCondition show_coordinates; 9 MarkerDisplayCondition show_distance; 10 MarkerDisplayCondition show_description; 11 MarkerDescriptionDisplay description_display | S->C |
| `MarkerDisplayCondition` | enum | MARKER_DISPLAY_CONDITION_UNSPECIFIED=0, MARKER_DISPLAY_CONDITION_NEVER=1, MARKER_DISPLAY_CONDITION_HOVER=2, MARKER_DISPLAY_CONDITION_ALWAYS=3 | S->C |
| `MarkerOwnerDisplay` | enum | MARKER_OWNER_DISPLAY_UNSPECIFIED=0, MARKER_OWNER_DISPLAY_HEAD=1, MARKER_OWNER_DISPLAY_NAME=2 | S->C |
| `MarkerDescriptionDisplay` | enum | MARKER_DESCRIPTION_DISPLAY_UNSPECIFIED=0, MARKER_DESCRIPTION_DISPLAY_ICON=1, MARKER_DESCRIPTION_DISPLAY_TEXT=2 | S->C |

### `modsetting/v1/schema.proto` - `lunarclient.apollo.modsetting.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `InstalledModsRequest` | message | 1 bytes request_id | S->C |
| `InstalledModsResponse` | message | 1 bytes request_id; 2 int32 page; 3 int32 total_pages; 4 repeated ModGroup mod_groups | C->S |
| `ModStatusRequest` | message | 1 bytes request_id | S->C |
| `ModStatusResponse` | message | 1 bytes request_id; 2 int32 page; 3 int32 total_pages; 4 repeated ModOptionStatus mod_options | C->S |
| `ModOptionStatus` | message | 1 string key; 2 google.protobuf.Value value | S->C |
| `ModGroup` | message | 1 Type type; 2 repeated Mod mods | S->C |
| `ModGroup.Type` | enum | TYPE_UNSPECIFIED=0, TYPE_FABRIC_INTERNAL=1, TYPE_FABRIC_EXTERNAL=2, TYPE_FORGE_INTERNAL=3, TYPE_FORGE_EXTERNAL=4 | S->C |
| `Mod` | message | 1 string id; 2 string version | S->C |

### `nametag/v1/schema.proto` - `lunarclient.apollo.nametag.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `NametagVisibilityOverride` | enum | NAMETAG_VISIBILITY_OVERRIDE_UNSPECIFIED=0, NAMETAG_VISIBILITY_OVERRIDE_NONE=1, NAMETAG_VISIBILITY_OVERRIDE_SHOWN=2, NAMETAG_VISIBILITY_OVERRIDE_HIDDEN=3 | S->C |
| `OverrideNametagMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 repeated lunarclient.apollo.common.v1.Component lines [deprecated = true]; 3 repeated string adventure_json_lines; 4 NametagVisibilityOverride visibility_override | S->C |
| `ResetNametagMessage` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid | S->C |
| `ResetNametagsMessage` | message | (empty) | S->C |

### `nickhider/v1/schema.proto` - `lunarclient.apollo.nickhider.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideNickHiderMessage` | message | 1 string nick | S->C |
| `ResetNickHiderMessage` | message | (empty) | S->C |

### `notification/v1/schema.proto` - `lunarclient.apollo.notification.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayNotificationMessage` | message | 1 string title [deprecated = true]; 2 string description [deprecated = true]; 3 string resource_location [deprecated = true]; 4 google.protobuf.Duration display_time; 5 string title_adventure_json_lines; 6 string description_adventure_json_lines; 7 lunarclient.apollo.common.v1.Icon icon | S->C |
| `ResetNotificationsMessage` | message | (empty) | S->C |

### `packetenrichment/v1/chat.proto` - `lunarclient.apollo.packetenrichment.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `PlayerChatOpenMessage` | message | 1 lunarclient.apollo.packetenrichment.v1.PlayerInfo player_info; 2 lunarclient.apollo.packetenrichment.v1.PacketInfo packet_info | C->S |
| `PlayerChatCloseMessage` | message | 1 lunarclient.apollo.packetenrichment.v1.PlayerInfo player_info; 2 lunarclient.apollo.packetenrichment.v1.PacketInfo packet_info | C->S |

### `packetenrichment/v1/inventory.proto` - `lunarclient.apollo.packetenrichment.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `PlayerInventoryOpenMessage` | message | 1 lunarclient.apollo.packetenrichment.v1.PlayerInfo player_info; 2 lunarclient.apollo.packetenrichment.v1.PacketInfo packet_info | C->S |
| `PlayerInventoryCloseMessage` | message | 1 lunarclient.apollo.packetenrichment.v1.PlayerInfo player_info; 2 lunarclient.apollo.packetenrichment.v1.PacketInfo packet_info | C->S |

### `packetenrichment/v1/melee.proto` - `lunarclient.apollo.packetenrichment.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `PlayerAttackMessage` | message | 1 lunarclient.apollo.packetenrichment.v1.PacketInfo packet_info; 2 lunarclient.apollo.packetenrichment.v1.PlayerInfo target_info; 3 lunarclient.apollo.packetenrichment.v1.PlayerInfo attacker_info; 4 double distance | C->S |

### `packetenrichment/v1/packet.proto` - `lunarclient.apollo.packetenrichment.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `PacketInfo` | message | 1 google.protobuf.Timestamp instantiation_time | C->S |

### `packetenrichment/v1/player.proto` - `lunarclient.apollo.packetenrichment.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `PlayerInfo` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 lunarclient.apollo.common.v1.PlayerLocation location; 3 bool sneaking; 4 bool sprinting; 5 bool jumping; 6 float forward_speed; 7 float strafe_speed | C->S |

### `packetenrichment/v1/raytrace.proto` - `lunarclient.apollo.packetenrichment.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `RayTraceResult` | message | 1 BlockHit block (oneof hit); 2 EntityHit entity (oneof hit); 3 Miss miss (oneof hit) | C->S |
| `BlockHit` | message | 1 lunarclient.apollo.common.v1.Location hit_location; 2 lunarclient.apollo.common.v1.BlockLocation block_location; 3 Direction direction | C->S |
| `EntityHit` | message | 1 lunarclient.apollo.common.v1.Location hit_location; 2 lunarclient.apollo.common.v1.EntityId entity_id | C->S |
| `Miss` | message | (empty) | C->S |
| `Direction` | enum | DIRECTION_UNSPECIFIED=0, DIRECTION_DOWN=1, DIRECTION_UP=2, DIRECTION_NORTH=3, DIRECTION_SOUTH=4, DIRECTION_WEST=5, DIRECTION_EAST=6 | C->S |

### `packetenrichment/v1/world.proto` - `lunarclient.apollo.packetenrichment.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `PlayerUseItemMessage` | message | 1 lunarclient.apollo.packetenrichment.v1.PacketInfo packet_info; 2 lunarclient.apollo.packetenrichment.v1.PlayerInfo player_info; 3 bool main_hand | C->S |
| `PlayerUseItemBucketMessage` | message | 1 lunarclient.apollo.packetenrichment.v1.PacketInfo packet_info; 2 lunarclient.apollo.packetenrichment.v1.PlayerInfo player_info; 3 lunarclient.apollo.packetenrichment.v1.RayTraceResult ray_trace_result | C->S |

### `paynow/v1/schema.proto` - `lunarclient.apollo.paynow.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OpenPayNowEmbeddedCheckoutMessage` | message | 1 string checkout_token | S->C |

### `pingmarker/v1/schema.proto` - `lunarclient.apollo.pingmarker.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `SetPingMarkerTypeMessage` | message | 1 string id; 2 lunarclient.apollo.common.v1.Icon icon | S->C |
| `SetPingMarkerTypesMessage` | message | 1 repeated SetPingMarkerTypeMessage types | S->C |
| `RemovePingMarkerTypeMessage` | message | 1 string id | S->C |
| `ResetPingMarkerTypesMessage` | message | (empty) | S->C |
| `RequestPlayerPingMessage` | message | 1 lunarclient.apollo.common.v1.Uuid id; 2 string type; 3 lunarclient.apollo.common.v1.Location source_location; 4 lunarclient.apollo.common.v1.Location target_location | S->C |
| `DisplayPlayerPingMessage` | message | 1 lunarclient.apollo.common.v1.Uuid id; 2 string type; 3 lunarclient.apollo.common.v1.Location location; 4 lunarclient.apollo.common.v1.Color color; 5 lunarclient.apollo.common.v1.Icon icon; 6 lunarclient.apollo.common.v1.Sound sound; 7 google.protobuf.Duration duration; 8 bool focus | S->C |
| `RemovePlayerPingMessage` | message | 1 lunarclient.apollo.common.v1.Uuid id | S->C |
| `ResetPlayerPingMessage` | message | (empty) | S->C |

### `player/v1/handshake.proto` - `lunarclient.apollo.player.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `ModMessage` | message | 1 string id; 2 string name; 3 string version; 4 Type type | S->C |
| `ModMessage.Type` | enum | TYPE_UNSPECIFIED=0, TYPE_FABRIC_INTERNAL=1, TYPE_FABRIC_EXTERNAL=2, TYPE_FORGE_INTERNAL=3, TYPE_FORGE_EXTERNAL=4 | S->C |
| `EmbeddedCheckoutSupport` | enum | EMBEDDED_CHECKOUT_SUPPORT_UNSPECIFIED=0, EMBEDDED_CHECKOUT_SUPPORT_OVERLAY=1, EMBEDDED_CHECKOUT_SUPPORT_WINDOW=2 | S->C |
| `PlayerHandshakeMessage` | message | 1 lunarclient.apollo.common.v1.MinecraftVersion minecraft_version; 2 lunarclient.apollo.common.v1.LunarClientVersion lunar_client_version; 3 repeated ModMessage installed_mods [deprecated = true]; 4 EmbeddedCheckoutSupport embedded_checkout_support; 5 map map<string,google.protobuf.Value> mod_status [deprecated = true] | C->S |

### `player/v1/world.proto` - `lunarclient.apollo.player.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `UpdatePlayerWorldMessage` | message | 1 string world | S->C |

### `richpresence/v1/schema.proto` - `lunarclient.apollo.richpresence.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideServerRichPresenceMessage` | message | 1 string game_name; 2 string game_variant_name; 3 string game_state; 4 string player_state; 5 string map_name; 6 string sub_server; 7 int32 team_current_size; 8 int32 team_max_size | S->C |
| `ResetServerRichPresenceMessage` | message | (empty) | S->C |

### `serverlink/v1/serverlink.proto` - `lunarclient.apollo.serverlink.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OverrideServerLinkResourceMessage` | message | 1 lunarclient.apollo.common.v1.ResourceLocationIcon icon | S->C |
| `ResetServerLinkResourceMessage` | message | (empty) | S->C |
| `AddServerLinkMessage` | message | 1 repeated ServerLink server_links | S->C |
| `RemoveServerLinkMessage` | message | 1 repeated string server_link_ids | S->C |
| `ResetServerLinksMessage` | message | (empty) | S->C |
| `ServerLink` | message | 1 string id; 2 string display_name_adventure_json_lines; 3 string url | S->C |

### `staffmod/v1/schema.proto` - `lunarclient.apollo.staffmod.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `StaffMod` | enum | STAFF_MOD_UNSPECIFIED=0, STAFF_MOD_XRAY=1, STAFF_MOD_BHOP=2, STAFF_MOD_NAMETAGS=3 | S->C |
| `EnableStaffModsMessage` | message | 1 repeated StaffMod staff_mods; 2 bool enabled_by_default | S->C |
| `DisableStaffModsMessage` | message | 1 repeated StaffMod staff_mods | S->C |

### `stopwatch/v1/schema.proto` - `lunarclient.apollo.stopwatch.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `AddStopwatchMessage` | message | 1 string id; 2 string name; 3 bool reset_on_start; 4 bool prevent_modification; 5 bool hide_when_stopped; 6 string display_format; 7 lunarclient.apollo.common.v1.Color text_color; 8 lunarclient.apollo.hud.v1.HudPosition hud_position | S->C |
| `RemoveStopwatchMessage` | message | 1 string id | S->C |
| `StartStopwatchMessage` | message | 1 string id | S->C |
| `StopStopwatchMessage` | message | 1 string id | S->C |
| `ResetStopwatchMessage` | message | 1 string id | S->C |
| `ResetStopwatchesMessage` | message | (empty) | S->C |
| `AddTimerMessage` | message | 1 string id; 2 string name; 3 google.protobuf.Duration duration; 4 bool loop; 5 bool prevent_modification; 6 bool in_game_notification; 7 bool hide_when_stopped; 8 string display_format; 9 string title_text_adventure_json_lines; 10 lunarclient.apollo.common.v1.Color text_color; 11 lunarclient.apollo.hud.v1.HudPosition hud_position | S->C |
| `RemoveTimerMessage` | message | 1 string id | S->C |
| `StartTimerMessage` | message | 1 string id | S->C |
| `StopTimerMessage` | message | 1 string id | S->C |
| `ResetTimerMessage` | message | 1 string id | S->C |
| `ResetTimersMessage` | message | (empty) | S->C |

### `team/v1/schema.proto` - `lunarclient.apollo.team.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `TeamMember` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 lunarclient.apollo.common.v1.Component player_display_name [deprecated = true]; 3 lunarclient.apollo.common.v1.Location location; 4 lunarclient.apollo.common.v1.Color marker_color; 5 string adventure_json_player_name | S->C |
| `UpdateTeamMembersMessage` | message | 1 repeated TeamMember members | S->C |
| `ResetTeamMembersMessage` | message | (empty) | S->C |

### `tebex/v1/schema.proto` - `lunarclient.apollo.tebex.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `OpenTebexEmbeddedCheckoutMessage` | message | 1 string basket_ident; 2 string locale | S->C |

### `title/v1/schema.proto` - `lunarclient.apollo.title.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `TitleType` | enum | TITLE_TYPE_UNSPECIFIED=0, TITLE_TYPE_TITLE=1, TITLE_TYPE_SUBTITLE=2 | S->C |
| `DisplayTitleMessage` | message | 1 TitleType title_type; 2 lunarclient.apollo.common.v1.Component message [deprecated = true]; 3 float scale; 4 google.protobuf.Duration fade_in_time; 5 google.protobuf.Duration display_time; 6 google.protobuf.Duration fade_out_time; 7 string adventure_json_message; 8 float interpolation_scale; 9 float interpolation_rate | S->C |
| `ResetTitlesMessage` | message | (empty) | S->C |

### `tntcountdown/v1/schema.proto` - `lunarclient.apollo.tntcountdown.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `SetTntCountdownMessage` | message | 1 lunarclient.apollo.common.v1.EntityId entity_id; 2 int32 duration_ticks | S->C |

### `totemcounter/v1/schema.proto` - `lunarclient.apollo.totemcounter.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `TotemCounter` | message | 1 lunarclient.apollo.common.v1.Uuid player_uuid; 2 int32 pops | S->C |
| `OverrideTotemCountersMessage` | message | 1 repeated TotemCounter totem_counters | S->C |
| `ResetTotemCounterMessage` | message | 1 repeated lunarclient.apollo.common.v1.Uuid player_uuids | S->C |
| `ResetTotemCountersMessage` | message | (empty) | S->C |

### `transfer/v1/schema.proto` - `lunarclient.apollo.transfer.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `PingData` | message | 1 string server_ip; 2 Status status; 3 int32 ping | C->S |
| `PingData.Status` | enum | STATUS_UNSPECIFIED=0, STATUS_SUCCESS=1, STATUS_TIMED_OUT=2 | C->S |
| `PingRequest` | message | 1 bytes request_id; 2 repeated string server_ips | S->C |
| `PingResponse` | message | 1 bytes request_id; 2 repeated PingData ping_data | C->S |
| `TransferRequest` | message | 1 bytes request_id; 2 string server_ip | S->C |
| `TransferResponse` | message | 1 bytes request_id; 2 Status status | C->S |
| `TransferResponse.Status` | enum | STATUS_UNSPECIFIED=0, STATUS_ACCEPTED=1, STATUS_REJECTED=2 | C->S |

### `vignette/v1/schema.proto` - `lunarclient.apollo.vignette.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayVignetteMessage` | message | 1 string resource_location; 2 float opacity | S->C |
| `ResetVignetteMessage` | message | (empty) | S->C |

### `waypoint/v1/schema.proto` - `lunarclient.apollo.waypoint.v1`

| symbol | kind | fields / values | dir |
|---|---|---|---|
| `DisplayWaypointMessage` | message | 1 string name; 2 lunarclient.apollo.common.v1.BlockLocation location; 3 lunarclient.apollo.common.v1.Color color; 4 bool prevent_removal; 5 bool hidden; 6 bool show_beam; 7 bool highlight_block; 8 float highlight_block_line_width; 9 WaypointTextStyle style | S->C |
| `ShowWaypointMessage` | message | 1 string name | S->C |
| `HideWaypointMessage` | message | 1 string name | S->C |
| `RemoveWaypointMessage` | message | 1 string name | S->C |
| `ResetWaypointsMessage` | message | (empty) | S->C |
| `WaypointTextStyle` | message | 1 bool show_text; 2 bool only_show_text_when_looking_near; 3 bool show_icons; 4 float text_icon_scale; 5 float label_scale; 6 float box_padding; 7 bool box_borders; 8 bool text_shadow; 9 bool show_distance | S->C |


## 3. Client module registry - 36 Apollo modules

Every `@ModuleDefinition` class under `com.lunarclient.apollo.module` in `lunar.jar`
`[LOCAL]`, with the option defaults read from the module sources (not docs). `our variant` is the
matching arm in `crates/ojbs-core/src/apollo.rs` (`ApolloAnyMessage`) or `none`.

| # | module id | name | Apollo options (default) | our variant |
|---|---|---|---|---|
| 1 | `auto_text_hotkey` | Auto Text Hotkey | `block-text-inputs=false`; `blocked-text-inputs=["/sellall","/msg","/pay"]`; `block-chat-message-text-inputs=false` | Configurable only |
| 2 | `beam` | Beam | - | `Beam` |
| 3 | `border` | Border | - | `Border` |
| 4 | `chat` | Chat | `buttons.live-broadcast=false`; `buttons.send-defaults=false`; `buttons.defaults=<built-ins>` | none |
| 5 | `colored_fire` | Colored Fire | `persist-colors-on-unload=false` | none |
| 6 | `combat` | Combat | `disable-miss-penalty=false`; `disable-block-miss-penalty=false`; `allow-dig-and-use=false` | Configurable only |
| 7 | `cooldown` | Cooldown | - | `Cooldown` |
| 8 | `cosmetic` | Cosmetic | - | `Cosmetic` |
| 9 | `entity` | Entity | - | none |
| 10 | `glint` | Glint | no Apollo options (`isClientNotify()=true`) | Configurable only |
| 11 | `glow` | Glow | - | none |
| 12 | `height_limit` | Height Limit | `default-height-limits=[overworld preset]` | none |
| 13 | `hologram` | Hologram | - | none |
| 14 | `inventory` | Inventory | `buttons.live-broadcast=false`; `buttons.send-defaults=false`; `buttons.defaults=<built-ins>` | none |
| 15 | `limb` | Limb | - | none |
| 16 | `marker` | Marker | - | none |
| 17 | `mod_setting` | Mod Setting | - | partial (`ConfigurableSettings` only) |
| 18 | `nametag` | Nametag | - | none |
| 19 | `nick_hider` | Nick Hider | - | none |
| 20 | `notification` | Notification | - | `Notification` |
| 21 | `packet_enrichment` | PacketEnrichment | 14 flags, all `false`: `player-attack.send-packet`, `player-attack.fire-apollo-event`, and the same pair for chat-open, chat-close, inventory-open, inventory-close, use-item, use-item-bucket | none |
| 22 | `pay_now` | PayNow | - | none |
| 23 | `rich_presence` | RichPresence | - | none |
| 24 | `saturation` | Saturation | no Apollo options (`isClientNotify()=true`) | Configurable only |
| 25 | `server_link` | Server Link | `legacy-button-placement=NEW_ROW`; `modern-button-placement=REPLACE_REPORT_BUGS` | none |
| 26 | `server_rule` | Server Rule | `competitive-game=false`; `competitive-commands=["/server","/servers","/hub"]`; `disable-shaders=false`; `disable-chunk-reloading=false`; `disable-broadcasting=false`; `anti-portal-traps=true`; `override-brightness=false`; `brightness=50`; `override-nametag-render-distance=false`; `nametag-render-distance=64`; `override-max-chat-length=false`; `max-chat-length=256`; `crystal-optimizer=false` | Configurable only |
| 27 | `staff_mod` | Staff Mod | - | `StaffMod` |
| 28 | `stopwatch` | Stopwatch | - | none |
| 29 | `team` | Team | - | `Team` |
| 30 | `tebex` | Tebex | - | none |
| 31 | `title` | Title | `clear-title-on-server-switch=false` | `Title` |
| 32 | `tnt_countdown` | TNT Countdown | `tnt-ticks=80`; `override-custom-ticks=false` | none |
| 33 | `totem_counter` | Totem Counter | `disable-local-tracking=false` | none |
| 34 | `transfer` | Transfer | - | none |
| 35 | `vignette` | Vignette | - | none |
| 36 | `waypoint` | Waypoint | `default-waypoints=[spawn]`; `server-handles-waypoints=false` | `Waypoint` |

Base-module options `[LOCAL]` `ApolloModule`: `enable` (default `true` for the "on" variant,
`false` for the "off" variant). `button` has no module class - `button.v1.Button` is a shared
helper used by chat/inventory/hud.

## 4. Registration, handshake and plugin frame flow

### 4.1 Lunar client flow `[LOCAL]`

Classes: `com.moonsworth.lunar.client.knhbakrabtjpmx.jfsirfzndwwttr` (Apollo manager),
`...knhbakrabtjpmx.qcnnugebhfwhks` (type dispatcher), `...vlspwwxersubbc.mobdkczbazfcjd`
(plugin-message handler), `...vlspwwxersubbc.ovgjspnoepvruf` (channel lists),
`...knhbakrabtjpmx.sdsepimecbmfue` (handshake dedupe).

1. Channel registration: the client registers `lunar:apollo` and `apollo:json` in
   `jfsirfzndwwttr`'s static init (`mobdkczbazfcjd.qydpfrlivoremh`). Its known channel set is
   `lunar:apollo, apollo:json, lunarclient:pm, badlion:timers` (`ovgjspnoepvruf`).
2. Server `REGISTER` arrives as a `lgyrynduhxnqdf(channel, data)` event.
   `mobdkczbazfcjd.uktzilwzsmtkjj` splits the payload on NUL, stores it, and computes the
   **intersection** of Lunar's channels with the server's list. If the server named
   `lunarclient:pm`, that channel is preferred for the reply; otherwise the client's own
   `LCChannelName`. The joined string is sent back as a `REGISTER` payload only if non-empty.
3. Immediately after that, the client fires `gjwizawbiwlhqh`; `jfsirfzndwwttr.izpwpuswskvdgp`
   calls `sdsepimecbmfue.neovhuvgmhkigg(serverChannels, resetFlag, port)`, which dedupes handshakes
   per server/port `[INFERRED semantics; LOCAL code]`, then `fophhnrtxnrwyu()`:
   `Any.pack(PlayerHandshakeMessage{
     1 minecraft_version{1 enum},
     2 lunar_client_version{1 git_branch, 2 git_commit, 3 semver},
     4 embedded_checkout_support  // only when the client's support value is not UNSPECIFIED
   })` sent on the current channel (binary at this point). Fields 3 (`installed_mods`) and
   5 (`mod_status`) are deprecated and not set by this client.
4. Inbound `Any`/JSON is dispatched by `qcnnugebhfwhks.ifqbgphoxulqod(type_url)` to the
   per-message consumers modules registered. Unknown types return false and are dropped;
   malformed payloads are logged with the raw bytes.
5. `OverrideConfigurableSettingsMessage` **and** a bare `ConfigurableSettings` are registered at
   manager level: each entry sets a module's enabled flag and, if enabled, applies the
   `properties` map through `NetworkOptions.unwrapValue` into the module's options
   (`jfsirfzndwwttr.xqtpfkqyrrocdb`).
6. Handlers registered through `omfzrcblxqmhyp.handle()` are gated on the module being enabled
   (`enable()` registers them on the event bus, `disable()` unregisters them); handlers registered
   in a module's `kefpofpqmjreip(dispatcher)` are wired at manager construction regardless of the
   enabled flag (e.g. the `modsetting` request handlers).

### 4.2 Our side `[LOCAL]`

`crates/ojbs-agent/src/apollo_client.rs` + `crates/ojbs-agent/src/lib.rs`:

- `REGISTER_CHANNELS = [lunar:apollo, apollo:json, lunarclient:pm]` (line 35);
  `REGISTER_PAYLOAD` is the fixed NUL-joined string (line 39).
- On outbound `MC|Brand` the agent injects that fixed `REGISTER` and sends
  `PlayerHandshakeMessage` (`lib.rs` 1538-1544). On a server `REGISTER` naming any of the three
  channels it sends the handshake only (`lib.rs` 1312-1320).
- Handshake body (`apollo_client.rs` 102-118): fields 1 (`MinecraftVersion.enum = "v1_8_9"`) and
  2 (`LunarClientVersion{git_branch="ojbs", git_commit="dev", semver="v0.1.0"}`). No field 4.
- It always sends binary on `lunar:apollo`; it never sends on `apollo:json`.
- Inbound JSON is decoded by the hand-written 17-arm reader (`apollo_client.rs` 299-411).

### 4.3 Exact differences from Lunar's client

| # | Behaviour | Lunar `[LOCAL]` | Ours `[LOCAL]` |
|---|---|---|---|
| D1 | `REGISTER` content | intersection of its 4 channels with the server's list, NUL-joined, only if non-empty | fixed 3-channel payload, always |
| D2 | `REGISTER` trigger | in reply to the server's `REGISTER` | on outbound `MC|Brand` only |
| D3 | Handshake trigger | after the `REGISTER` intersection reply, deduped per server/port | on `MC|Brand` unconditionally and on a server `REGISTER` that names Apollo, latched once per join |
| D4 | Handshake field 4 `embedded_checkout_support` | sent when not UNSPECIFIED | never sent |
| D5 | Handshake identity | real Lunar branch/commit/semver | `ojbs`/`dev`/`v0.1.0` |
| D6 | `MinecraftVersion.enum` value | derived from the client's version enum | hardcoded `"v1_8_9"` - the schema comment gives this as the 1.8.9 example, but the exact runtime string was not readable in this jar `[INFERRED]` |
| D7 | Reply channel | same format as the last inbound Apollo payload (`apollo:json` or `lunar:apollo`) | always `lunar:apollo` binary |
| D8 | JSON coverage | schema-driven `JsonFormat` over a `TypeRegistry` of all registered types | 17 hand-written arms; 18 of our 35 binary types have no JSON arm |
| D9 | `badlion:timers` | registered in the client's channel list | absent |
| D10 | JSON field naming | parser accepts snake_case and camelCase; its own printer emits snake_case + defaults | reader mostly expects camelCase; only `request_id`/`requestId` is aliased |

## 5. Settings, config persistence and module toggling

Server side `[LOCAL]`:

- `ApolloModuleManagerImpl.saveConfiguration()` writes every option to
  `modules.<module-id lowercase>.<option path...>` in the YAML for the module's `ConfigTarget`:
  `GENERAL_SETTINGS` (Apollo's `config.yml`) or `MOD_SETTINGS` (the client-mod `mods.yml`).
  `loadConfiguration()` reads the same nodes back through Sponge configurate
  (`ConfigOptions.loadOptions`), and `enableModules()` enables a module unless its `enable`
  option is `false`.
- Option values are typed (`SimpleOption`, `EnumOption`, `ListOption`, `NumberOption`) and
  serialized by `CommonSerializers`; defaults come from the module classes (§3).
- `ApolloManager.loadConfiguration()` / `saveConfiguration()` iterate every `ApolloConfig` and the
  module manager.

Client side `[LOCAL]`:

- Apollo module state is in memory: `zfhgcwrhlbmdji extends OptionsImpl` holds a registry of
  option definitions, a global value map and a per-player value map keyed by UUID. `enable()`
  rebuilds the option object from the module's definitions; `disable()` replaces it with an empty
  one and unregisters the module's packet handlers (`omfzrcblxqmhyp`).
- The server drives it with `OverrideConfigurableSettingsMessage` / `ConfigurableSettings`
  (`target` oneof `lunar_client_mod = 1` or `apollo_module = 2`, `enable = 3`,
  `properties = 4` map<string, `google.protobuf.Value`>). A disabled module's `handle()`
  handlers are unregistered, so its messages are ignored; `kefpofpqmjreip` handlers stay wired.
- Mod-option edits made in the client UI are sent to the server as
  `ConfigurableSettings{apollo_module="mod_setting", properties{"<mod>.<option>": Value}}`
  (`jecwkjihrfhpva.mtirenhmvoxiyn`); the server persists them. No client-side disk write of
  Apollo module options was found in the decompiled classes `[LOCAL]`; persistence is the
  server's `mods.yml` `[INFERRED]`.
- `mod_setting` answers `InstalledModsRequest` with `InstalledModsResponse` pages and
  `ModStatusRequest` with `ModStatusResponse` pages, 100 entries per page, and only when the
  player has the `mod-status` authorized scope (`zlfeckgqaisnyy.cvpnekypkyopue`).

## 6. Codec delta table

Effort: S = one sitting with existing helpers, no renderer/hook dependency; M = nested/stateful
family or needs an entity/UI hook; L = many messages plus a new UI/system surface. Field numbers
for fully missing families are the §2 inventory rows; the first-slice fields are repeated in §8.

| family | schema messages | our status | exact fields/messages missing | effort |
|---|---|---|---|---|
| `waypoint` | 6 | binary done; JSON partial | JSON `DisplayWaypointMessage` missing `9 style` (`WaypointTextStyle` 1-9); snake_case aliases | S |
| `beam` | 3 | done (binary + JSON) | - | - |
| `border` | 3 | binary done; JSON none | JSON arms for `DisplayBorderMessage` 1-8, `RemoveBorderMessage` 1, `ResetBordersMessage` | S |
| `cooldown` | 4 | binary done; JSON partial | JSON `DisplayCooldownMessage` missing `3 icon`, `4 style` (`CooldownStyle` 1-4) | S |
| `notification` | 2 | binary done; JSON partial | JSON `DisplayNotificationMessage` missing `7 icon` (`Icon` oneof 1-4) | S |
| `title` | 2 | binary done; JSON partial | JSON `DisplayTitleMessage` missing `2 message` (`Component` 1-4) | S |
| `team` | 3 | binary done; JSON partial | JSON `TeamMember` missing `2 player_display_name` (`Component` 1-4) | S |
| `configurable` | 2 | binary done; JSON none | JSON `OverrideConfigurableSettingsMessage` 1; `ConfigurableSettings` oneof target 1/2, `3 enable`, `4 properties` | S |
| `staffmod` | 2 | binary done; JSON none | JSON `EnableStaffModsMessage` 1 (repeated `StaffMod`), 2 `enabled_by_default`; `DisableStaffModsMessage` 1 | S |
| `cosmetic` | 15 | binary done; JSON none | 9 top-level JSON arms; nested `Cosmetic` 1 + oneof options 2-5, `Emote`, `Spray` | M |
| `player` | 3 | binary done; JSON none | JSON `PlayerHandshakeMessage` 1,2,4; `UpdatePlayerWorldMessage` 1; `ModMessage` is deprecated and unread | S |
| `modsetting` | 7 | partial (settings only) | `InstalledModsRequest/Response`, `ModStatusRequest/Response`, `ModOptionStatus`, `ModGroup`, `Mod` | M |
| `transfer` | 5 | none | `PingRequest/Response`, `TransferRequest/Response`, `PingData` (roundtrip) | S |
| `hologram` | 3 | none | `DisplayHologramMessage` 1-7, `RemoveHologramMessage` 1, `ResetHologramsMessage` | S |
| `heightlimit` | 3 | none | `OverrideHeightLimitMessage` 1-3, `RemoveHeightLimitMessage` 1, `ResetHeightLimitsMessage` | S |
| `vignette` | 2 | none | `DisplayVignetteMessage` 1-2, `ResetVignetteMessage` | S |
| `glow` | 3 | none | `OverrideGlowEffectMessage` 1-2, `ResetGlowEffectMessage` 1, `ResetGlowEffectsMessage` | M |
| `limb` | 4 | none | `HideArmorPiecesMessage`/`ResetArmorPiecesMessage` 1-2, `HideBodyPartMessage`/`ResetBodyPartMessage` 1-2 | M |
| `nametag` | 3 | none | `OverrideNametagMessage` 1-4, `ResetNametagMessage` 1, `ResetNametagsMessage` | M |
| `entity` | 4 | none | `OverrideRainbowSheepMessage`, `ResetRainbowSheepMessage`, `FlipEntityMessage`, `ResetFlipedEntityMessage` | S |
| `coloredfire` | 3 | none | `OverrideColoredFireMessage` 1-2, `ResetColoredFireMessage` 1, `ResetColoredFiresMessage` | S |
| `totemcounter` | 4 | none | `TotemCounter` 1-2, `OverrideTotemCountersMessage` 1, `ResetTotemCounterMessage` 1, `ResetTotemCountersMessage` | S |
| `stopwatch` | 12 | none | all 12 (`Add/Remove/Start/Stop/Reset` for stopwatch and timer) | M |
| `marker` | 14 | none | all 14; `DisplayMarkerMessage` 1-11 | M |
| `chat` | 18 | none | all 18; first slice `DisplayLiveChatMessageMessage` 1-3, `RemoveLiveChatMessageMessage` 1, `ChatPopupResponseMessage` 1-3 | L |
| `inventory` | 5 | none | all 5 | M |
| `serverlink` | 6 | none | all 6 | S/M |
| `pingmarker` | 8 | none | all 8 | M |
| `nickhider` | 2 | none | `OverrideNickHiderMessage`, `ResetNickHiderMessage` | S |
| `richpresence` | 2 | none | `OverrideServerRichPresenceMessage`, `ResetServerRichPresenceMessage` | S |
| `tntcountdown` | 1 | none | `SetTntCountdownMessage` | S |
| `paynow` / `tebex` | 2 | none | one checkout message each (UI-gated) | S |
| `packetenrichment` | 13 | none | 7 event messages + `PacketInfo`, `PlayerInfo`, `RayTraceResult`, `BlockHit`, `EntityHit`, `Miss` | M |
| `evnt` | 17 | none | all 17 (event server only; no public module) | L |
| `button` / `hud` helpers | 8 | none | `Button` 1-14, `ButtonContent`, `ButtonContentPart`, `ButtonTooltip`, `ButtonSize`, `ButtonUpdate`, `SelectChatTabAction`, `HudPosition` 1-2 | S |
| `common` helpers | 21 | partial | have Uuid, Location, BlockLocation, Cuboid2D, Duration, Component, Profile, CustomModelData, Icon (all variants), Value/Struct/ListValue; missing `PlayerLocation`, `Cuboid3D`, `EntityId`, `TextPattern`, `Sound`, `SimpleResourceLocationSound`, and `Color` as a type | S/M |

## 7. JSON arms: 35 family types, 17 JSON arms

`crates/ojbs-apollo-mock/src/lib.rs` `FAMILY_TYPES` lists 35 `type_url`s - exactly our binary
dispatch set - of which 17 are marked `json_supported`. The 17 match the arms in
`decode_json_message` (`crates/ojbs-agent/src/apollo_client.rs` 332-411):

| # | type | JSON keys read by us | loss vs schema |
|---|---|---|---|
| 1 | `DisplayWaypointMessage` | `name`, `location{world,x,y,z}`, `color`, `preventRemoval`, `hidden`, `showBeam`, `highlightBlock`, `highlightBlockLineWidth` | `style` (field 9) |
| 2 | `ShowWaypointMessage` | `name` | - |
| 3 | `HideWaypointMessage` | `name` | - |
| 4 | `RemoveWaypointMessage` | `name` | - |
| 5 | `ResetWaypointsMessage` | `{}` | - |
| 6 | `DisplayBeaconBeamMessage` | `id`, `color`, `location{world,x,y,z}` | - |
| 7 | `RemoveBeaconBeamMessage` | `id` | - |
| 8 | `ResetBeaconBeamsMessage` | `{}` | - |
| 9 | `DisplayCooldownMessage` | `name`, `duration` (`{seconds,nanos}` or `"1.5s"` or seconds number) | `icon` (3), `style` (4) |
| 10 | `RemoveCooldownMessage` | `name` | - |
| 11 | `ResetCooldownsMessage` | `{}` | - |
| 12 | `DisplayNotificationMessage` | `title`, `description`, `resourceLocation`, `displayTime`, `titleAdventureJsonLines`, `descriptionAdventureJsonLines` | `icon` (7) |
| 13 | `ResetNotificationsMessage` | `{}` | - |
| 14 | `DisplayTitleMessage` | `titleType` (number or `title`/`subtitle`), `scale`, `fadeInTime`, `displayTime`, `fadeOutTime`, `adventureJsonMessage`, `interpolationScale`, `interpolationRate` | `message` (2) |
| 15 | `ResetTitlesMessage` | `{}` | - |
| 16 | `UpdateTeamMembersMessage` | `members[]{playerUuid{high64,low64}, location{world,x,y,z}, markerColor, adventureJsonPlayerName}` | `playerDisplayName` (2) |
| 17 | `ResetTeamMembersMessage` | `{}` | - |

The 18 binary types with no JSON arm: `border` 3, `configurable` 2, `staffmod` 2, `cosmetic` 9,
`player` 2. Also note `json_message` requires a top-level object and `@type`; `request_id` and
`requestId` are the only aliased key names. Lunar's client has no arm list at all: it parses every
registered type with `JsonFormat` + `TypeRegistry`, so all families are JSON-capable there
`[LOCAL]` (§4).

## 8. Top-8 codec additions, prioritised

Priority is dependency-weighted: cheap, unblocked, high visible surface first.

| # | addition | exact fields | effort | why |
|---|---|---|---|---|
| 1 | JSON path completion: snake_case aliases + the 5 lossy arms | aliases for every key; `waypoint 9`, `cooldown 3,4`, `notification 7`, `title 2`, `team member 2` | S | real servers may use `apollo:json`; every existing arm improves at once |
| 2 | `configurable` JSON + module toggle | `ConfigurableSettings` oneof target 1/2, 3, 4; `OverrideConfigurableSettingsMessage` 1 | S | servers enable/disable modules and push options only through this; already done in binary |
| 3 | `hologram` | `Display` 1-7, `Remove` 1, `Reset` | S | renderer row already specced (46); simple billboard text |
| 4 | `marker` | `Display` 1-11, `Remove` 1, `Reset`, style/target helpers | M | world billboard + owner/distance; 12-entry cap |
| 5 | `nametag` | `Override` 1-4, `ResetNametag` 1, `ResetNametags` | M | uuid -> lines override, high visibility |
| 6 | `chat` first slice | `DisplayLiveChatMessageMessage` 1-3, `RemoveLiveChatMessageMessage` 1, `ChatPopupResponseMessage` 1-3 | S then L | largest UI surface; the first 3 messages are cheap and useful |
| 7 | `transfer` roundtrip | `PingRequest` 1-2, `PingResponse` 1-2, `TransferRequest` 1-2, `TransferResponse` 1-2, `PingData` 1-3 | S | completes an interactive protocol path; reply echoes `request_id` |
| 8 | `heightlimit` + `vignette` | height: `Override` 1-3, `Remove` 1, `Reset`; vignette: `Display` 1-2, `Reset` | S | two small families, both with renderer rows |

Next in line: `glow`/`limb` (entity hooks), `stopwatch` (12 messages, HUD), `totemcounter`,
`tntcountdown`, `entity`, `coloredfire`.

## Sources

- `[LOCAL]` `%TEMP%\lunar-re` - 19,499 class files from the Lunar 1.8.9 client artifacts;
  decompiled on demand with `%TEMP%\lunar-tools\vineflower.jar` on
  `C:\Users\jpzan\tools\jdk-21.0.12.1+1`. Key classes: `com.moonsworth.lunar.client.knhbakrabtjpmx.jfsirfzndwwttr`,
  `...knhbakrabtjpmx.qcnnugebhfwhks`, `...knhbakrabtjpmx.sdsepimecbmfue`,
  `...vlspwwxersubbc.mobdkczbazfcjd`, `...vlspwwxersubbc.ovgjspnoepvruf`,
  `...knhbakrabtjpmx.aedvujxjqwfcdl.mzxmbyidgvhqcc`, `...knhbakrabtjpmx.mqebvoeuhoumoo.zfhgcwrhlbmdji`,
  `com.lunarclient.apollo.module.ApolloModuleManagerImpl`, `com.lunarclient.apollo.network.NetworkOptions`,
  `com.lunarclient.apollo.ApolloManager`.
- `[LOCAL]` `research/apollo/protos/lunarclient/apollo/**` - 60 vendored schemas; direction and
  defaults cross-checked against the module code.
- `[LOCAL]` our tree: `crates/ojbs-core/src/apollo.rs`, `crates/ojbs-core/src/apollo/*.rs`,
  `crates/ojbs-agent/src/apollo_client.rs`, `crates/ojbs-agent/src/lib.rs`,
  `crates/ojbs-apollo-mock/src/lib.rs`.
- Prior desks used for continuity: `research/03-apollo-protos.md` (schema provenance),
  `research/44-apollo-plugin-study.md` (server plugin semantics), `research/46-lunar-gap-register.md`
  (renderer rows), `research/49-gap-verification.md` (G-01/G-10/G-11).
