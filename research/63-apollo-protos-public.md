# Apollo protobuf schema inventory (public)

Tagging: `[WEB]` = fetched from public sources (Buf Schema Registry via Oxtaly setup); `[LOCAL]` = from our crates; `[INFERRED]` = inferred.

## Sources
- GitHub `LunarClient/Apollo` (docs module list, internals/protocol-buffers) [WEB]
- Buf Schema Registry `buf.build/lunarclient/apollo` (proto definitions) [WEB]
- Oxtaly `lunar-apollo-protobuf` setup (downloaded `.proto` files into scratch) [WEB]
- lunarclient.dev/apollo developers/modules + private-modules [WEB]
- Our crates: `crates/ojbs-core/src/apollo/*.rs`, `crates/ojbs-agent/src/apollo_client.rs` [LOCAL]

## Transport / channel ids [LOCAL+WEB]
| item | value |
|---|---|
| binary plugin channel | `lunar:apollo` |
| lightweight JSON channel | `apollo:json` |
| legacy Lunar channel | `lunarclient:pm` |
| plugin REGISTER payload | `lunar:apollo\0apollo:json\0lunarclient:pm` |
| protobuf Any type_url prefix | `type.googleapis.com/` |
| message type_url form | `type.googleapis.com/lunarclient.apollo.<module>.v1.<MessageName>` |

## Module list (38 packages) [WEB]
| module | package | messages | implemented (ours) |
|---|---|---:|---:|
| beam | `lunarclient.apollo.beam.v1` | 3 | 3 |
| border | `lunarclient.apollo.border.v1` | 3 | 3 |
| button | `lunarclient.apollo.button.v1` | 7 | 0 |
| chat | `lunarclient.apollo.chat.v1` | 18 | 0 |
| coloredfire | `lunarclient.apollo.coloredfire.v1` | 3 | 0 |
| common | `lunarclient.apollo.common.v1` | 21 | 19 |
| configurable | `lunarclient.apollo.configurable.v1` | 2 | 2 |
| cooldown | `lunarclient.apollo.cooldown.v1` | 4 | 4 |
| cosmetic | `lunarclient.apollo.cosmetic.v1` | 15 | 15 |
| entity | `lunarclient.apollo.entity.v1` | 4 | 0 |
| evnt | `lunarclient.apollo.evnt.v1` | 17 | 0 |
| glow | `lunarclient.apollo.glow.v1` | 3 | 0 |
| heightlimit | `lunarclient.apollo.heightlimit.v1` | 3 | 0 |
| hologram | `lunarclient.apollo.hologram.v1` | 3 | 0 |
| hud | `lunarclient.apollo.hud.v1` | 1 | 0 |
| inventory | `lunarclient.apollo.inventory.v1` | 5 | 0 |
| limb | `lunarclient.apollo.limb.v1` | 4 | 0 |
| marker | `lunarclient.apollo.marker.v1` | 14 | 0 |
| modsetting | `lunarclient.apollo.modsetting.v1` | 7 | 0 |
| nametag | `lunarclient.apollo.nametag.v1` | 3 | 0 |
| nickhider | `lunarclient.apollo.nickhider.v1` | 2 | 0 |
| notification | `lunarclient.apollo.notification.v1` | 2 | 2 |
| packetenrichment | `lunarclient.apollo.packetenrichment.v1` | 13 | 0 |
| paynow | `lunarclient.apollo.paynow.v1` | 1 | 0 |
| pingmarker | `lunarclient.apollo.pingmarker.v1` | 8 | 0 |
| player | `lunarclient.apollo.player.v1` | 3 | 3 |
| richpresence | `lunarclient.apollo.richpresence.v1` | 2 | 0 |
| serverlink | `lunarclient.apollo.serverlink.v1` | 6 | 0 |
| staffmod | `lunarclient.apollo.staffmod.v1` | 2 | 2 |
| stopwatch | `lunarclient.apollo.stopwatch.v1` | 12 | 0 |
| team | `lunarclient.apollo.team.v1` | 3 | 3 |
| tebex | `lunarclient.apollo.tebex.v1` | 1 | 0 |
| title | `lunarclient.apollo.title.v1` | 2 | 2 |
| tntcountdown | `lunarclient.apollo.tntcountdown.v1` | 1 | 0 |
| totemcounter | `lunarclient.apollo.totemcounter.v1` | 4 | 0 |
| transfer | `lunarclient.apollo.transfer.v1` | 5 | 0 |
| vignette | `lunarclient.apollo.vignette.v1` | 2 | 0 |
| waypoint | `lunarclient.apollo.waypoint.v1` | 6 | 6 |

## Module `beam` (lunarclient.apollo.beam.v1)

### `DisplayBeaconBeamMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 3 | `location` | `lunarclient.apollo.common.v1.BlockLocation` | 2 | false | false | - | false | unset (None) |

### `RemoveBeaconBeamMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.beam.v1.RemoveBeaconBeamMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetBeaconBeamsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.beam.v1.ResetBeaconBeamsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `border` (lunarclient.apollo.border.v1)

### `DisplayBorderMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.border.v1.DisplayBorderMessage`
- direction: S->C
- fields: 8

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `world` | `string` | 2 | false | false | - | false | "" |
| 3 | `cancel_entry` | `bool` | 0 | false | false | - | false | false |
| 4 | `cancel_exit` | `bool` | 0 | false | false | - | false | false |
| 5 | `can_shrink_or_expand` | `bool` | 0 | false | false | - | false | false |
| 6 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 7 | `bounds` | `lunarclient.apollo.common.v1.Cuboid2D` | 2 | false | false | - | false | unset (None) |
| 8 | `duration_ticks` | `int32` | 0 | false | false | - | false | 0 |

### `RemoveBorderMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.border.v1.RemoveBorderMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetBordersMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.border.v1.ResetBordersMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `button` (lunarclient.apollo.button.v1)

### `SelectChatTabAction` — missing [WEB]
- type_url: `lunarclient.apollo.button.v1.SelectChatTabAction`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `tab_id` | `string` | 2 | false | false | - | false | "" |
| 2 | `open_chat` | `bool` | 0 | false | false | - | false | false |

### `ButtonSize` — missing [WEB]
- type_url: `lunarclient.apollo.button.v1.ButtonSize`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `width` | `float` | 5 | false | false | - | false | 0 |
| 2 | `height` | `float` | 5 | false | false | - | false | 0 |

### `ButtonContentPart` — missing [WEB]
- type_url: `lunarclient.apollo.button.v1.ButtonContentPart`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `adventure_json_text` | `string` | 2 | false | false | part | false | "" |
| 2 | `icon` | `lunarclient.apollo.common.v1.Icon` | 2 | false | false | part | false | unset (None) |

### `ButtonTooltip` — missing [WEB]
- type_url: `lunarclient.apollo.button.v1.ButtonTooltip`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `adventure_json_lines` | `string` | 2 | true | false | - | false | [] |

### `ButtonContent` — missing [WEB]
- type_url: `lunarclient.apollo.button.v1.ButtonContent`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `parts` | `ButtonContentPart` | 2 | true | false | - | false | [] |
| 2 | `scale` | `float` | 5 | false | false | - | false | 0 |

### `Button` — missing [WEB]
- type_url: `lunarclient.apollo.button.v1.Button`
- direction: S->C
- fields: 14

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `position` | `lunarclient.apollo.hud.v1.HudPosition` | 2 | false | false | - | false | unset (None) |
| 3 | `size` | `ButtonSize` | 2 | false | false | - | false | 0 (first enum value) |
| 4 | `shape` | `ButtonShape` | 2 | false | false | - | false | 0 (first enum value) |
| 5 | `background_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 6 | `border_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 7 | `content` | `ButtonContent` | 2 | false | false | - | false | 0 (first enum value) |
| 8 | `tooltip` | `ButtonTooltip` | 2 | false | false | - | false | 0 (first enum value) |
| 9 | `run_command` | `string` | 2 | false | false | on_click | false | "" |
| 10 | `open_url` | `string` | 2 | false | false | on_click | false | "" |
| 11 | `client_action` | `ButtonClientAction` | 2 | false | false | on_click | false | 0 (first enum value) |
| 12 | `hovered_background_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 13 | `hovered_border_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 14 | `select_chat_tab` | `SelectChatTabAction` | 2 | false | false | on_click | false | 0 (first enum value) |

### `ButtonUpdate` — missing [WEB]
- type_url: `lunarclient.apollo.button.v1.ButtonUpdate`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `content` | `ButtonContent` | 2 | false | false | - | false | 0 (first enum value) |
| 2 | `tooltip` | `ButtonTooltip` | 2 | false | false | - | false | 0 (first enum value) |

## Module `chat` (lunarclient.apollo.chat.v1)

### `DisplayLiveChatMessageMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.DisplayLiveChatMessageMessage`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `message_id` | `int32` | 0 | false | false | - | false | 0 |
| 2 | `adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 3 | `tab_id` | `string` | 2 | false | false | - | false | "" |

### `RemoveLiveChatMessageMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.RemoveLiveChatMessageMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `message_id` | `int32` | 0 | false | false | - | false | 0 |

### `ChatButton` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ChatButton`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `button` | `lunarclient.apollo.button.v1.Button` | 2 | false | false | - | false | unset (None) |

### `DisplayChatButtonsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.DisplayChatButtonsMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `chat_buttons` | `ChatButton` | 2 | true | false | - | false | [] |

### `RemoveChatButtonMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.RemoveChatButtonMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetChatButtonsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ResetChatButtonsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `UpdateChatButtonMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.UpdateChatButtonMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `update` | `lunarclient.apollo.button.v1.ButtonUpdate` | 2 | false | false | - | false | unset (None) |

### `ChatTab` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ChatTab`
- direction: S->C
- fields: 7

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `display_name` | `lunarclient.apollo.button.v1.ButtonContent` | 2 | false | false | - | false | unset (None) |
| 3 | `patterns` | `lunarclient.apollo.common.v1.TextPattern` | 2 | true | false | - | false | [] |
| 4 | `input_prefix` | `string` | 2 | false | false | - | false | "" |
| 5 | `hide_from_all` | `bool` | 0 | false | false | - | false | false |
| 6 | `tooltip` | `lunarclient.apollo.button.v1.ButtonTooltip` | 2 | false | false | - | false | unset (None) |
| 7 | `background_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

### `UpdateChatTabMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.UpdateChatTabMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `update` | `lunarclient.apollo.button.v1.ButtonUpdate` | 2 | false | false | - | false | unset (None) |

### `DisplayChatTabsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.DisplayChatTabsMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `chat_tabs` | `ChatTab` | 2 | true | false | - | false | [] |

### `RemoveChatTabMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.RemoveChatTabMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetChatTabsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ResetChatTabsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `ChatPopupOption` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ChatPopupOption`
- direction: S->C
- fields: 6

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `label_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 3 | `run_command` | `string` | 2 | false | false | on_click | false | "" |
| 4 | `open_url` | `string` | 2 | false | false | on_click | false | "" |
| 5 | `client_action` | `lunarclient.apollo.button.v1.ButtonClientAction` | 2 | false | false | on_click | false | unset (None) |
| 6 | `select_chat_tab` | `lunarclient.apollo.button.v1.SelectChatTabAction` | 2 | false | false | on_click | false | unset (None) |

### `ChatPopup` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ChatPopup`
- direction: S->C
- fields: 5

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `title_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 3 | `description_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 4 | `display_time` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 5 | `options` | `ChatPopupOption` | 2 | true | false | - | false | [] |

### `DisplayChatPopupMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.DisplayChatPopupMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `chat_popup` | `ChatPopup` | 2 | false | false | - | false | 0 (first enum value) |

### `RemoveChatPopupMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.RemoveChatPopupMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetChatPopupsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ResetChatPopupsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `ChatPopupResponseMessage` — missing [WEB]
- type_url: `lunarclient.apollo.chat.v1.ChatPopupResponseMessage`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `popup_id` | `string` | 2 | false | false | - | false | "" |
| 2 | `option_id` | `string` | 2 | false | false | - | false | "" |
| 3 | `status` | `Status` | 2 | false | false | - | false | 0 (first enum value) |

Enums:
- `Status`: STATUS_UNSPECIFIED=0, STATUS_PICKED=1, STATUS_DISMISSED=2, STATUS_EXPIRED=3, STATUS_DROPPED=4

## Module `coloredfire` (lunarclient.apollo.coloredfire.v1)

### `OverrideColoredFireMessage` — missing [WEB]
- type_url: `lunarclient.apollo.coloredfire.v1.OverrideColoredFireMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

### `ResetColoredFireMessage` — missing [WEB]
- type_url: `lunarclient.apollo.coloredfire.v1.ResetColoredFireMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |

### `ResetColoredFiresMessage` — missing [WEB]
- type_url: `lunarclient.apollo.coloredfire.v1.ResetColoredFiresMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `common` (lunarclient.apollo.common.v1)

### `Color` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Color`
- direction: shared/embedded
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `color` | `int32` | 0 | false | false | - | false | 0 |

### `Component` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Component`
- direction: shared/embedded
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `content` | `string` | 2 | false | false | - | false | "" |
| 2 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 3 | `decorators` | `TextDecorator` | 2 | true | false | - | false | [] |
| 4 | `children` | `Component` | 2 | true | false | - | false | [] |

Enums:
- `TextDecorator`: TEXT_DECORATOR_UNSPECIFIED=0, TEXT_DECORATOR_OBFUSCATED=1, TEXT_DECORATOR_BOLD=2, TEXT_DECORATOR_STRIKETHROUGH=3, TEXT_DECORATOR_UNDERLINED=4, TEXT_DECORATOR_ITALIC=5

### `Cuboid2D` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Cuboid2D`
- direction: shared/embedded
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `min_x` | `double` | 1 | false | false | - | false | 0 |
| 2 | `min_z` | `double` | 1 | false | false | - | false | 0 |
| 3 | `max_x` | `double` | 1 | false | false | - | false | 0 |
| 4 | `max_z` | `double` | 1 | false | false | - | false | 0 |

### `Cuboid3D` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Cuboid3D`
- direction: shared/embedded
- fields: 6

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `min_x` | `double` | 1 | false | false | - | false | 0 |
| 2 | `min_y` | `double` | 1 | false | false | - | false | 0 |
| 3 | `min_z` | `double` | 1 | false | false | - | false | 0 |
| 4 | `max_x` | `double` | 1 | false | false | - | false | 0 |
| 5 | `max_y` | `double` | 1 | false | false | - | false | 0 |
| 6 | `max_z` | `double` | 1 | false | false | - | false | 0 |

### `EntityId` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.EntityId`
- direction: shared/embedded
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `entity_id` | `int32` | 0 | false | false | - | false | 0 |
| 2 | `entity_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |

### `ItemStackIcon` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.ItemStackIcon`
- direction: shared/embedded
- fields: 6

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `item_id` | `int32` | 0 | false | false | item | false | 0 |
| 2 | `item_name` | `string` | 2 | false | false | item | false | "" |
| 3 | `custom_model_data` | `int32` | 0 | false | false | - | true | 0 |
| 4 | `profile` | `lunarclient.apollo.common.v1.Profile` | 2 | false | false | - | false | unset (None) |
| 5 | `custom_model_data_object` | `lunarclient.apollo.common.v1.CustomModelData` | 2 | false | false | - | false | unset (None) |
| 6 | `potion` | `string` | 2 | false | false | - | false | "" |

### `SimpleResourceLocationIcon` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.SimpleResourceLocationIcon`
- direction: shared/embedded
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `resource_location` | `string` | 2 | false | false | - | false | "" |
| 2 | `size` | `int32` | 0 | false | false | - | false | 0 |

### `AdvancedResourceLocationIcon` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.AdvancedResourceLocationIcon`
- direction: shared/embedded
- fields: 7

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `resource_location` | `string` | 2 | false | false | - | false | "" |
| 2 | `width` | `float` | 5 | false | false | - | false | 0 |
| 3 | `height` | `float` | 5 | false | false | - | false | 0 |
| 4 | `min_u` | `float` | 5 | false | false | - | false | 0 |
| 5 | `max_u` | `float` | 5 | false | false | - | false | 0 |
| 6 | `min_v` | `float` | 5 | false | false | - | false | 0 |
| 7 | `max_v` | `float` | 5 | false | false | - | false | 0 |

### `ResourceLocationIcon` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.ResourceLocationIcon`
- direction: shared/embedded
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `resource_location` | `string` | 2 | false | false | - | false | "" |

### `Icon` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Icon`
- direction: shared/embedded
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `item_stack` | `ItemStackIcon` | 2 | false | false | contents | false | 0 (first enum value) |
| 2 | `simple_resource_location` | `SimpleResourceLocationIcon` | 2 | false | false | contents | false | 0 (first enum value) |
| 3 | `advanced_resource_location` | `AdvancedResourceLocationIcon` | 2 | false | false | contents | false | 0 (first enum value) |
| 4 | `resource_location` | `ResourceLocationIcon` | 2 | false | false | contents | false | 0 (first enum value) |

### `CustomModelData` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.CustomModelData`
- direction: shared/embedded
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `floats` | `float` | 5 | true | false | - | false | [] |
| 2 | `flags` | `bool` | 0 | true | false | - | false | [] |
| 3 | `strings` | `string` | 2 | true | false | - | false | [] |
| 4 | `colors` | `int32` | 0 | true | false | - | false | [] |

### `BlockLocation` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.BlockLocation`
- direction: shared/embedded
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `world` | `string` | 2 | false | false | - | false | "" |
| 2 | `x` | `sint32` | 0 | false | false | - | false | 0 |
| 3 | `y` | `sint32` | 0 | false | false | - | false | 0 |
| 4 | `z` | `sint32` | 0 | false | false | - | false | 0 |

### `PlayerLocation` — missing [WEB]
- type_url: `lunarclient.apollo.common.v1.PlayerLocation`
- direction: shared/embedded
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `location` | `Location` | 2 | false | false | - | false | 0 (first enum value) |
| 2 | `yaw` | `float` | 5 | false | false | - | false | 0 |
| 3 | `pitch` | `float` | 5 | false | false | - | false | 0 |

### `Location` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Location`
- direction: shared/embedded
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `world` | `string` | 2 | false | false | - | false | "" |
| 2 | `x` | `double` | 1 | false | false | - | false | 0 |
| 3 | `y` | `double` | 1 | false | false | - | false | 0 |
| 4 | `z` | `double` | 1 | false | false | - | false | 0 |

### `TextPattern` — missing [WEB]
- type_url: `lunarclient.apollo.common.v1.TextPattern`
- direction: shared/embedded
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `regex` | `string` | 2 | false | false | pattern | false | "" |
| 2 | `contains` | `string` | 2 | false | false | pattern | false | "" |
| 3 | `starts_with` | `string` | 2 | false | false | pattern | false | "" |
| 4 | `case_sensitive` | `bool` | 0 | false | false | - | false | false |

### `Profile` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Profile`
- direction: shared/embedded
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `texture` | `string` | 2 | false | false | - | false | "" |
| 3 | `signature` | `string` | 2 | false | false | - | false | "" |

### `SimpleResourceLocationSound` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.SimpleResourceLocationSound`
- direction: shared/embedded
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `resource_location` | `string` | 2 | false | false | - | false | "" |

### `Sound` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Sound`
- direction: shared/embedded
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `simple_resource_location` | `SimpleResourceLocationSound` | 2 | false | false | contents | false | 0 (first enum value) |

### `Uuid` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.Uuid`
- direction: shared/embedded
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `high64` | `fixed64` | 1 | false | false | - | false | 0 |
| 2 | `low64` | `fixed64` | 1 | false | false | - | false | 0 |

### `MinecraftVersion` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.MinecraftVersion`
- direction: shared/embedded
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `enum` | `string` | 2 | false | false | - | false | "" |

### `LunarClientVersion` — implemented [LOCAL]
- type_url: `lunarclient.apollo.common.v1.LunarClientVersion`
- direction: shared/embedded
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `git_branch` | `string` | 2 | false | false | - | false | "" |
| 2 | `git_commit` | `string` | 2 | false | false | - | false | "" |
| 3 | `semver` | `string` | 2 | false | false | - | false | "" |

## Module `configurable` (lunarclient.apollo.configurable.v1)

### `ConfigurableSettings` — implemented [LOCAL]
- type_url: `lunarclient.apollo.configurable.v1.ConfigurableSettings`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `lunar_client_mod` | `string` | 2 | false | false | target | false | "" |
| 2 | `apollo_module` | `string` | 2 | false | false | target | false | "" |
| 3 | `enable` | `bool` | 0 | false | false | - | false | false |
| 4 | `properties` | `map<string, google.protobuf.Value>` | 2 | false | false | - | false | {} |

### `OverrideConfigurableSettingsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `configurable_settings` | `ConfigurableSettings` | 2 | true | false | - | false | [] |

## Module `cooldown` (lunarclient.apollo.cooldown.v1)

### `DisplayCooldownMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cooldown.v1.DisplayCooldownMessage`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `name` | `string` | 2 | false | false | - | false | "" |
| 2 | `duration` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 3 | `icon` | `lunarclient.apollo.common.v1.Icon` | 2 | false | false | - | false | unset (None) |
| 4 | `style` | `CooldownStyle` | 2 | false | false | - | false | 0 (first enum value) |

### `RemoveCooldownMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cooldown.v1.RemoveCooldownMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `name` | `string` | 2 | false | false | - | false | "" |

### `ResetCooldownsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cooldown.v1.ResetCooldownsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `CooldownStyle` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cooldown.v1.CooldownStyle`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `circle_start_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 2 | `circle_end_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 3 | `circle_edge_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 4 | `text_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

## Module `cosmetic` (lunarclient.apollo.cosmetic.v1)

### `EquipNpcCosmeticsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.EquipNpcCosmeticsMessage`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `npc_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `cosmetics` | `Cosmetic` | 2 | true | false | - | false | [] |
| 3 | `copy_local_cosmetics` | `bool` | 0 | false | false | - | false | false |

### `UnequipNpcCosmeticsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.UnequipNpcCosmeticsMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `npc_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `cosmetic_ids` | `int32` | 0 | true | false | - | false | [] |

### `ResetNpcCosmeticsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.ResetNpcCosmeticsMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `npc_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |

### `Cosmetic` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.Cosmetic`
- direction: S->C
- fields: 5

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `int32` | 0 | false | false | - | false | 0 |
| 2 | `hat_options` | `HatOptions` | 2 | false | false | options | false | 0 (first enum value) |
| 3 | `cloak_options` | `CloakOptions` | 2 | false | false | options | false | 0 (first enum value) |
| 4 | `pet_options` | `PetOptions` | 2 | false | false | options | false | 0 (first enum value) |
| 5 | `body_options` | `BodyOptions` | 2 | false | false | options | false | 0 (first enum value) |

### `HatOptions` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.HatOptions`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `show_over_helmet` | `bool` | 0 | false | false | - | false | false |
| 2 | `show_over_skin_layer` | `bool` | 0 | false | false | - | false | false |
| 3 | `height_offset` | `float` | 5 | false | false | - | false | 0 |

### `CloakOptions` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.CloakOptions`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `use_cloth_physics` | `bool` | 0 | false | false | - | false | false |

### `PetOptions` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.PetOptions`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `flip_shoulder` | `bool` | 0 | false | false | - | false | false |

### `BodyOptions` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.BodyOptions`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `show_over_chestplate` | `bool` | 0 | false | false | - | false | false |
| 2 | `show_over_leggings` | `bool` | 0 | false | false | - | false | false |
| 3 | `show_over_boots` | `bool` | 0 | false | false | - | false | false |

### `StartNpcEmoteMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.StartNpcEmoteMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `npc_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `emote` | `Emote` | 2 | false | false | - | false | 0 (first enum value) |

### `StopNpcEmoteMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.StopNpcEmoteMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `npc_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |

### `ResetNpcEmotesMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.ResetNpcEmotesMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `Emote` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.Emote`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `int32` | 0 | false | false | - | false | 0 |
| 2 | `metadata` | `int32` | 0 | false | false | - | false | 0 |

### `DisplaySprayMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.DisplaySprayMessage`
- direction: S->C
- fields: 5

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `spray_id` | `int32` | 0 | false | false | - | false | 0 |
| 2 | `location` | `lunarclient.apollo.common.v1.BlockLocation` | 2 | false | false | - | false | unset (None) |
| 3 | `facing` | `lunarclient.apollo.packetenrichment.v1.Direction` | 2 | false | false | - | false | unset (None) |
| 4 | `rotation` | `float` | 5 | false | false | - | false | 0 |
| 5 | `duration` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |

### `RemoveSprayMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.RemoveSprayMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `spray_id` | `int32` | 0 | false | false | - | false | 0 |
| 2 | `location` | `lunarclient.apollo.common.v1.BlockLocation` | 2 | false | false | - | false | unset (None) |

### `ResetSpraysMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.cosmetic.v1.ResetSpraysMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `entity` (lunarclient.apollo.entity.v1)

### `OverrideRainbowSheepMessage` — missing [WEB]
- type_url: `lunarclient.apollo.entity.v1.OverrideRainbowSheepMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `entity_ids` | `lunarclient.apollo.common.v1.EntityId` | 2 | true | false | - | false | [] |

### `ResetRainbowSheepMessage` — missing [WEB]
- type_url: `lunarclient.apollo.entity.v1.ResetRainbowSheepMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `entity_ids` | `lunarclient.apollo.common.v1.EntityId` | 2 | true | false | - | false | [] |

### `FlipEntityMessage` — missing [WEB]
- type_url: `lunarclient.apollo.entity.v1.FlipEntityMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `entity_ids` | `lunarclient.apollo.common.v1.EntityId` | 2 | true | false | - | false | [] |

### `ResetFlipedEntityMessage` — missing [WEB]
- type_url: `lunarclient.apollo.entity.v1.ResetFlipedEntityMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `entity_ids` | `lunarclient.apollo.common.v1.EntityId` | 2 | true | false | - | false | [] |

## Module `evnt` (lunarclient.apollo.evnt.v1)

### `CharacterAbilityMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.CharacterAbilityMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `character_type` | `lunarclient.apollo.evnt.v1.CharacterType` | 2 | false | false | - | false | unset (None) |
| 2 | `abilities_adventure` | `string` | 2 | true | false | - | false | [] |

### `OverrideCharacterCosmeticMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.OverrideCharacterCosmeticMessage`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `character_type` | `lunarclient.apollo.evnt.v1.CharacterType` | 2 | false | false | - | false | unset (None) |
| 3 | `suit_name` | `string` | 2 | false | false | - | false | "" |

### `OverrideCharacterAbilityMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.OverrideCharacterAbilityMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `abilities` | `CharacterAbilityMessage` | 2 | true | false | - | false | [] |

### `OverrideCharacterMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.OverrideCharacterMessage`
- direction: S->C
- fields: 5

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `character_type` | `lunarclient.apollo.evnt.v1.CharacterType` | 2 | false | false | - | false | unset (None) |
| 2 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 3 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 4 | `equipped` | `bool` | 0 | false | false | - | false | false |
| 5 | `suit_name` | `string` | 2 | false | false | - | false | "" |

### `OverrideCosmeticResourcesMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.OverrideCosmeticResourcesMessage`
- direction: S->C
- fields: 5

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `character_type` | `lunarclient.apollo.evnt.v1.CharacterType` | 2 | false | false | - | false | unset (None) |
| 3 | `model_path` | `string` | 2 | false | false | - | false | "" |
| 4 | `animation_path` | `string` | 2 | false | false | - | false | "" |
| 5 | `texture_path` | `string` | 2 | false | false | - | false | "" |

### `UpdateCosmeticsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.UpdateCosmeticsMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `model_locations` | `string` | 2 | true | false | - | false | [] |
| 2 | `animation_locations` | `string` | 2 | true | false | - | false | [] |

### `OverrideCharacterSuitResourcesMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.OverrideCharacterSuitResourcesMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `character_type` | `lunarclient.apollo.evnt.v1.CharacterType` | 2 | false | false | - | false | unset (None) |
| 2 | `suit_names` | `string` | 2 | true | false | - | false | [] |

### `EventPlayerStatusMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.EventPlayerStatusMessage`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `health` | `float` | 5 | false | false | - | false | 0 |
| 3 | `ultimate_percentage` | `float` | 5 | false | false | - | false | 0 |
| 4 | `respawn_at` | `int64` | 0 | false | false | - | false | 0 |

### `EventStatusOverviewMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.EventStatusOverviewMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `team_one_status` | `EventPlayerStatusMessage` | 2 | true | false | - | false | [] |
| 2 | `team_two_status` | `EventPlayerStatusMessage` | 2 | true | false | - | false | [] |

### `EventTeamStatusMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.EventTeamStatusMessage`
- direction: S->C
- fields: 7

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `top_wither_health` | `float` | 5 | false | false | - | false | 0 |
| 2 | `top_crystal_health` | `float` | 5 | false | false | - | false | 0 |
| 3 | `middle_wither_health` | `float` | 5 | false | false | - | false | 0 |
| 4 | `middle_crystal_health` | `float` | 5 | false | false | - | false | 0 |
| 5 | `bottom_wither_health` | `float` | 5 | false | false | - | false | 0 |
| 6 | `bottom_crystal_health` | `float` | 5 | false | false | - | false | 0 |
| 7 | `dragon_health` | `float` | 5 | false | false | - | false | 0 |

### `EventGameOverviewMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.EventGameOverviewMessage`
- direction: S->C
- fields: 7

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `team_one_status` | `EventTeamStatusMessage` | 2 | false | false | - | false | 0 (first enum value) |
| 2 | `team_two_status` | `EventTeamStatusMessage` | 2 | false | false | - | false | 0 (first enum value) |
| 3 | `tier_three_health` | `float` | 5 | false | false | - | false | 0 |
| 4 | `game_start_time` | `int64` | 0 | false | false | - | false | 0 |
| 5 | `wither_shields` | `bool` | 0 | false | false | - | false | false |
| 6 | `lock_game_time` | `bool` | 0 | false | false | - | false | false |
| 7 | `mid_respawn_time` | `int64` | 0 | false | false | - | false | 0 |

### `EventPlayerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.EventPlayerMessage`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `player_name_adventure` | `string` | 2 | false | false | - | false | "" |
| 3 | `character_type` | `lunarclient.apollo.evnt.v1.CharacterType` | 2 | false | false | - | false | unset (None) |
| 4 | `team_one` | `bool` | 0 | false | false | - | false | false |

### `EventOverviewMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.EventOverviewMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `players` | `EventPlayerMessage` | 2 | true | false | - | false | [] |

### `OpenGuiMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.OpenGuiMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `gui_type` | `GuiType` | 2 | false | false | - | false | 0 (first enum value) |

### `CloseGuiMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.CloseGuiMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `gui_type` | `GuiType` | 2 | false | false | - | false | 0 (first enum value) |

### `OverrideHeartTextureMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.OverrideHeartTextureMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `location_x` | `int32` | 0 | false | false | - | false | 0 |
| 2 | `hardcore` | `bool` | 0 | false | false | - | false | false |

### `ResetHeartTextureMessage` — missing [WEB]
- type_url: `lunarclient.apollo.evnt.v1.ResetHeartTextureMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `glow` (lunarclient.apollo.glow.v1)

### `OverrideGlowEffectMessage` — missing [WEB]
- type_url: `lunarclient.apollo.glow.v1.OverrideGlowEffectMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

### `ResetGlowEffectMessage` — missing [WEB]
- type_url: `lunarclient.apollo.glow.v1.ResetGlowEffectMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |

### `ResetGlowEffectsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.glow.v1.ResetGlowEffectsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `heightlimit` (lunarclient.apollo.heightlimit.v1)

### `OverrideHeightLimitMessage` — missing [WEB]
- type_url: `lunarclient.apollo.heightlimit.v1.OverrideHeightLimitMessage`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `world` | `string` | 2 | false | false | - | false | "" |
| 2 | `limit` | `int32` | 0 | false | false | - | false | 0 |
| 3 | `display_name_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |

### `RemoveHeightLimitMessage` — missing [WEB]
- type_url: `lunarclient.apollo.heightlimit.v1.RemoveHeightLimitMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `world` | `string` | 2 | false | false | - | false | "" |

### `ResetHeightLimitsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.heightlimit.v1.ResetHeightLimitsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `hologram` (lunarclient.apollo.hologram.v1)

### `DisplayHologramMessage` — missing [WEB]
- type_url: `lunarclient.apollo.hologram.v1.DisplayHologramMessage`
- direction: S->C
- fields: 7

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |
| 3 | `lines` | `lunarclient.apollo.common.v1.Component` | 2 | true | false | - | true | [] |
| 4 | `show_through_walls` | `bool` | 0 | false | false | - | false | false |
| 5 | `show_shadow` | `bool` | 0 | false | false | - | false | false |
| 6 | `show_background` | `bool` | 0 | false | false | - | false | false |
| 7 | `adventure_json_lines` | `string` | 2 | true | false | - | false | [] |

### `RemoveHologramMessage` — missing [WEB]
- type_url: `lunarclient.apollo.hologram.v1.RemoveHologramMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetHologramsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.hologram.v1.ResetHologramsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `hud` (lunarclient.apollo.hud.v1)

### `HudPosition` — missing [WEB]
- type_url: `lunarclient.apollo.hud.v1.HudPosition`
- direction: embedded
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `x` | `float` | 5 | false | false | - | false | 0 |
| 2 | `y` | `float` | 5 | false | false | - | false | 0 |

## Module `inventory` (lunarclient.apollo.inventory.v1)

### `InventoryButton` — missing [WEB]
- type_url: `lunarclient.apollo.inventory.v1.InventoryButton`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `button` | `lunarclient.apollo.button.v1.Button` | 2 | false | false | - | false | unset (None) |
| 2 | `inventory_type` | `InventoryType` | 2 | false | false | - | false | 0 (first enum value) |
| 3 | `box` | `InventoryButtonBox` | 2 | false | false | - | false | 0 (first enum value) |

### `DisplayInventoryButtonsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.inventory.v1.DisplayInventoryButtonsMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `inventory_buttons` | `InventoryButton` | 2 | true | false | - | false | [] |

### `RemoveInventoryButtonMessage` — missing [WEB]
- type_url: `lunarclient.apollo.inventory.v1.RemoveInventoryButtonMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetInventoryButtonsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.inventory.v1.ResetInventoryButtonsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `UpdateInventoryButtonMessage` — missing [WEB]
- type_url: `lunarclient.apollo.inventory.v1.UpdateInventoryButtonMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `update` | `lunarclient.apollo.button.v1.ButtonUpdate` | 2 | false | false | - | false | unset (None) |

## Module `limb` (lunarclient.apollo.limb.v1)

### `HideArmorPiecesMessage` — missing [WEB]
- type_url: `lunarclient.apollo.limb.v1.HideArmorPiecesMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `armor_pieces` | `ArmorPiece` | 2 | true | false | - | false | [] |

### `ResetArmorPiecesMessage` — missing [WEB]
- type_url: `lunarclient.apollo.limb.v1.ResetArmorPiecesMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `armor_pieces` | `ArmorPiece` | 2 | true | false | - | false | [] |

### `HideBodyPartMessage` — missing [WEB]
- type_url: `lunarclient.apollo.limb.v1.HideBodyPartMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `body_parts` | `BodyPart` | 2 | true | false | - | false | [] |

### `ResetBodyPartMessage` — missing [WEB]
- type_url: `lunarclient.apollo.limb.v1.ResetBodyPartMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `body_parts` | `BodyPart` | 2 | true | false | - | false | [] |

## Module `marker` (lunarclient.apollo.marker.v1)

### `DisplayMarkerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.DisplayMarkerMessage`
- direction: S->C
- fields: 11

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |
| 3 | `owner_id` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 4 | `owner_name` | `string` | 2 | false | false | - | false | "" |
| 5 | `flag` | `MarkerFlag` | 2 | false | false | - | false | 0 (first enum value) |
| 6 | `target` | `MarkerTarget` | 2 | false | false | - | false | 0 (first enum value) |
| 7 | `duration` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 8 | `in_game_notification` | `bool` | 0 | false | false | - | false | false |
| 9 | `chat_notify` | `bool` | 0 | false | false | - | false | false |
| 10 | `middle_click_remove` | `bool` | 0 | false | false | - | false | false |
| 11 | `style` | `MarkerStyle` | 2 | false | false | - | false | 0 (first enum value) |

### `RemoveMarkerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.RemoveMarkerMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetMarkersMessage` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.ResetMarkersMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `MarkerFlag` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.MarkerFlag`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `normal` | `NormalMarker` | 2 | false | false | flag | false | 0 (first enum value) |
| 2 | `danger` | `DangerMarker` | 2 | false | false | flag | false | 0 (first enum value) |
| 3 | `info` | `InfoMarker` | 2 | false | false | flag | false | 0 (first enum value) |
| 4 | `interest` | `InterestMarker` | 2 | false | false | flag | false | 0 (first enum value) |

### `NormalMarker` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.NormalMarker`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

### `DangerMarker` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.DangerMarker`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

### `InfoMarker` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.InfoMarker`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

### `InterestMarker` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.InterestMarker`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |

### `MarkerTarget` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.MarkerTarget`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `item` | `ItemTarget` | 2 | false | false | target | false | 0 (first enum value) |
| 2 | `block` | `BlockTarget` | 2 | false | false | target | false | 0 (first enum value) |
| 3 | `entity` | `EntityTarget` | 2 | false | false | target | false | 0 (first enum value) |
| 4 | `player` | `PlayerTarget` | 2 | false | false | target | false | 0 (first enum value) |

### `ItemTarget` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.ItemTarget`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `item_stack` | `lunarclient.apollo.common.v1.ItemStackIcon` | 2 | false | false | - | false | unset (None) |

### `BlockTarget` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.BlockTarget`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `item_stack` | `lunarclient.apollo.common.v1.ItemStackIcon` | 2 | false | false | - | false | unset (None) |

### `EntityTarget` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.EntityTarget`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `entity_type` | `string` | 2 | false | false | - | false | "" |

### `PlayerTarget` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.PlayerTarget`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `name` | `string` | 2 | false | false | - | false | "" |

### `MarkerStyle` — missing [WEB]
- type_url: `lunarclient.apollo.marker.v1.MarkerStyle`
- direction: S->C
- fields: 11

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `scale` | `float` | 5 | false | false | - | false | 0 |
| 2 | `animate_marker_on_hover` | `bool` | 0 | false | false | - | false | false |
| 3 | `compact_mode` | `bool` | 0 | false | false | - | false | false |
| 4 | `text_shadow` | `bool` | 0 | false | false | - | false | false |
| 5 | `owner_suffix` | `string` | 2 | false | false | - | false | "" |
| 6 | `owner_display` | `MarkerOwnerDisplay` | 2 | false | false | - | false | 0 (first enum value) |
| 7 | `show_owner` | `MarkerDisplayCondition` | 2 | false | false | - | false | 0 (first enum value) |
| 8 | `show_coordinates` | `MarkerDisplayCondition` | 2 | false | false | - | false | 0 (first enum value) |
| 9 | `show_distance` | `MarkerDisplayCondition` | 2 | false | false | - | false | 0 (first enum value) |
| 10 | `show_description` | `MarkerDisplayCondition` | 2 | false | false | - | false | 0 (first enum value) |
| 11 | `description_display` | `MarkerDescriptionDisplay` | 2 | false | false | - | false | 0 (first enum value) |

## Module `modsetting` (lunarclient.apollo.modsetting.v1)

### `InstalledModsRequest` — missing [WEB]
- type_url: `lunarclient.apollo.modsetting.v1.InstalledModsRequest`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |

### `InstalledModsResponse` — missing [WEB]
- type_url: `lunarclient.apollo.modsetting.v1.InstalledModsResponse`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |
| 2 | `page` | `int32` | 0 | false | false | - | false | 0 |
| 3 | `total_pages` | `int32` | 0 | false | false | - | false | 0 |
| 4 | `mod_groups` | `ModGroup` | 2 | true | false | - | false | [] |

### `ModStatusRequest` — missing [WEB]
- type_url: `lunarclient.apollo.modsetting.v1.ModStatusRequest`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |

### `ModStatusResponse` — missing [WEB]
- type_url: `lunarclient.apollo.modsetting.v1.ModStatusResponse`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |
| 2 | `page` | `int32` | 0 | false | false | - | false | 0 |
| 3 | `total_pages` | `int32` | 0 | false | false | - | false | 0 |
| 4 | `mod_options` | `ModOptionStatus` | 2 | true | false | - | false | [] |

### `ModOptionStatus` — missing [WEB]
- type_url: `lunarclient.apollo.modsetting.v1.ModOptionStatus`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `key` | `string` | 2 | false | false | - | false | "" |
| 2 | `value` | `google.protobuf.Value` | 2 | false | false | - | false | unset |

### `ModGroup` — missing [WEB]
- type_url: `lunarclient.apollo.modsetting.v1.ModGroup`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `type` | `Type` | 2 | false | false | - | false | 0 (first enum value) |
| 2 | `mods` | `Mod` | 2 | true | false | - | false | [] |

Enums:
- `Type`: TYPE_UNSPECIFIED=0, TYPE_FABRIC_INTERNAL=1, TYPE_FABRIC_EXTERNAL=2, TYPE_FORGE_INTERNAL=3, TYPE_FORGE_EXTERNAL=4

### `Mod` — missing [WEB]
- type_url: `lunarclient.apollo.modsetting.v1.Mod`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `version` | `string` | 2 | false | false | - | false | "" |

## Module `nametag` (lunarclient.apollo.nametag.v1)

### `OverrideNametagMessage` — missing [WEB]
- type_url: `lunarclient.apollo.nametag.v1.OverrideNametagMessage`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `lines` | `lunarclient.apollo.common.v1.Component` | 2 | true | false | - | true | [] |
| 3 | `adventure_json_lines` | `string` | 2 | true | false | - | false | [] |
| 4 | `visibility_override` | `NametagVisibilityOverride` | 2 | false | false | - | false | 0 (first enum value) |

### `ResetNametagMessage` — missing [WEB]
- type_url: `lunarclient.apollo.nametag.v1.ResetNametagMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |

### `ResetNametagsMessage` — missing [WEB]
- type_url: `lunarclient.apollo.nametag.v1.ResetNametagsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `nickhider` (lunarclient.apollo.nickhider.v1)

### `OverrideNickHiderMessage` — missing [WEB]
- type_url: `lunarclient.apollo.nickhider.v1.OverrideNickHiderMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `nick` | `string` | 2 | false | false | - | false | "" |

### `ResetNickHiderMessage` — missing [WEB]
- type_url: `lunarclient.apollo.nickhider.v1.ResetNickHiderMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `notification` (lunarclient.apollo.notification.v1)

### `DisplayNotificationMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.notification.v1.DisplayNotificationMessage`
- direction: S->C
- fields: 7

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `title` | `string` | 2 | false | false | - | true | "" |
| 2 | `description` | `string` | 2 | false | false | - | true | "" |
| 3 | `resource_location` | `string` | 2 | false | false | - | true | "" |
| 4 | `display_time` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 5 | `title_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 6 | `description_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 7 | `icon` | `lunarclient.apollo.common.v1.Icon` | 2 | false | false | - | false | unset (None) |

### `ResetNotificationsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.notification.v1.ResetNotificationsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `packetenrichment` (lunarclient.apollo.packetenrichment.v1)

### `PlayerChatOpenMessage` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerChatOpenMessage`
- direction: C->S
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 2 | `packet_info` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 2 | false | false | - | false | unset (None) |

### `PlayerChatCloseMessage` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerChatCloseMessage`
- direction: C->S
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 2 | `packet_info` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 2 | false | false | - | false | unset (None) |

### `PlayerInventoryOpenMessage` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerInventoryOpenMessage`
- direction: C->S
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 2 | `packet_info` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 2 | false | false | - | false | unset (None) |

### `PlayerInventoryCloseMessage` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerInventoryCloseMessage`
- direction: C->S
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 2 | `packet_info` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 2 | false | false | - | false | unset (None) |

### `PlayerAttackMessage` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerAttackMessage`
- direction: C->S
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `packet_info` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 2 | false | false | - | false | unset (None) |
| 2 | `target_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 3 | `attacker_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 4 | `distance` | `double` | 1 | false | false | - | false | 0 |

### `PacketInfo` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PacketInfo`
- direction: embedded
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `instantiation_time` | `google.protobuf.Timestamp` | 2 | false | false | - | false | unset |

### `PlayerInfo` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerInfo`
- direction: C->S
- fields: 7

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `location` | `lunarclient.apollo.common.v1.PlayerLocation` | 2 | false | false | - | false | unset (None) |
| 3 | `sneaking` | `bool` | 0 | false | false | - | false | false |
| 4 | `sprinting` | `bool` | 0 | false | false | - | false | false |
| 5 | `jumping` | `bool` | 0 | false | false | - | false | false |
| 6 | `forward_speed` | `float` | 5 | false | false | - | false | 0 |
| 7 | `strafe_speed` | `float` | 5 | false | false | - | false | 0 |

### `RayTraceResult` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.RayTraceResult`
- direction: embedded
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `block` | `BlockHit` | 2 | false | false | hit | false | 0 (first enum value) |
| 2 | `entity` | `EntityHit` | 2 | false | false | hit | false | 0 (first enum value) |
| 3 | `miss` | `Miss` | 2 | false | false | hit | false | 0 (first enum value) |

### `BlockHit` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.BlockHit`
- direction: embedded
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `hit_location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |
| 2 | `block_location` | `lunarclient.apollo.common.v1.BlockLocation` | 2 | false | false | - | false | unset (None) |
| 3 | `direction` | `Direction` | 2 | false | false | - | false | 0 (first enum value) |

### `EntityHit` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.EntityHit`
- direction: embedded
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `hit_location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |
| 2 | `entity_id` | `lunarclient.apollo.common.v1.EntityId` | 2 | false | false | - | false | unset (None) |

### `Miss` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.Miss`
- direction: embedded
- fields: 0

_no fields (empty message)_

### `PlayerUseItemMessage` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerUseItemMessage`
- direction: C->S
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `packet_info` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 2 | false | false | - | false | unset (None) |
| 2 | `player_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 3 | `main_hand` | `bool` | 0 | false | false | - | false | false |

### `PlayerUseItemBucketMessage` — missing [WEB]
- type_url: `lunarclient.apollo.packetenrichment.v1.PlayerUseItemBucketMessage`
- direction: C->S
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `packet_info` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 2 | false | false | - | false | unset (None) |
| 2 | `player_info` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 2 | false | false | - | false | unset (None) |
| 3 | `ray_trace_result` | `lunarclient.apollo.packetenrichment.v1.RayTraceResult` | 2 | false | false | - | false | unset (None) |

## Module `paynow` (lunarclient.apollo.paynow.v1)

### `OpenPayNowEmbeddedCheckoutMessage` — missing [WEB]
- type_url: `lunarclient.apollo.paynow.v1.OpenPayNowEmbeddedCheckoutMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `checkout_token` | `string` | 2 | false | false | - | false | "" |

## Module `pingmarker` (lunarclient.apollo.pingmarker.v1)

### `SetPingMarkerTypeMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.SetPingMarkerTypeMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `icon` | `lunarclient.apollo.common.v1.Icon` | 2 | false | false | - | false | unset (None) |

### `SetPingMarkerTypesMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.SetPingMarkerTypesMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `types` | `SetPingMarkerTypeMessage` | 2 | true | false | - | false | [] |

### `RemovePingMarkerTypeMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.RemovePingMarkerTypeMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetPingMarkerTypesMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.ResetPingMarkerTypesMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `RequestPlayerPingMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.RequestPlayerPingMessage`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `type` | `string` | 2 | false | false | - | false | "" |
| 3 | `source_location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |
| 4 | `target_location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |

### `DisplayPlayerPingMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.DisplayPlayerPingMessage`
- direction: S->C
- fields: 8

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `type` | `string` | 2 | false | false | - | false | "" |
| 3 | `location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |
| 4 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 5 | `icon` | `lunarclient.apollo.common.v1.Icon` | 2 | false | false | - | false | unset (None) |
| 6 | `sound` | `lunarclient.apollo.common.v1.Sound` | 2 | false | false | - | false | unset (None) |
| 7 | `duration` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 8 | `focus` | `bool` | 0 | false | false | - | false | false |

### `RemovePlayerPingMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.RemovePlayerPingMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |

### `ResetPlayerPingMessage` — missing [WEB]
- type_url: `lunarclient.apollo.pingmarker.v1.ResetPlayerPingMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `player` (lunarclient.apollo.player.v1)

### `ModMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.player.v1.ModMessage`
- direction: S->C
- fields: 4

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `name` | `string` | 2 | false | false | - | false | "" |
| 3 | `version` | `string` | 2 | false | false | - | false | "" |
| 4 | `type` | `Type` | 2 | false | false | - | false | 0 (first enum value) |

Enums:
- `Type`: TYPE_UNSPECIFIED=0, TYPE_FABRIC_INTERNAL=1, TYPE_FABRIC_EXTERNAL=2, TYPE_FORGE_INTERNAL=3, TYPE_FORGE_EXTERNAL=4

### `PlayerHandshakeMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.player.v1.PlayerHandshakeMessage`
- direction: C->S
- fields: 5

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `minecraft_version` | `lunarclient.apollo.common.v1.MinecraftVersion` | 2 | false | false | - | false | unset (None) |
| 2 | `lunar_client_version` | `lunarclient.apollo.common.v1.LunarClientVersion` | 2 | false | false | - | false | unset (None) |
| 3 | `installed_mods` | `ModMessage` | 2 | true | false | - | true | [] |
| 4 | `embedded_checkout_support` | `EmbeddedCheckoutSupport` | 2 | false | false | - | false | 0 (first enum value) |
| 5 | `mod_status` | `map<string, google.protobuf.Value>` | 2 | false | false | - | true | {} |

### `UpdatePlayerWorldMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.player.v1.UpdatePlayerWorldMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `world` | `string` | 2 | false | false | - | false | "" |

## Module `richpresence` (lunarclient.apollo.richpresence.v1)

### `OverrideServerRichPresenceMessage` — missing [WEB]
- type_url: `lunarclient.apollo.richpresence.v1.OverrideServerRichPresenceMessage`
- direction: S->C
- fields: 8

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `game_name` | `string` | 2 | false | false | - | false | "" |
| 2 | `game_variant_name` | `string` | 2 | false | false | - | false | "" |
| 3 | `game_state` | `string` | 2 | false | false | - | false | "" |
| 4 | `player_state` | `string` | 2 | false | false | - | false | "" |
| 5 | `map_name` | `string` | 2 | false | false | - | false | "" |
| 6 | `sub_server` | `string` | 2 | false | false | - | false | "" |
| 7 | `team_current_size` | `int32` | 0 | false | false | - | false | 0 |
| 8 | `team_max_size` | `int32` | 0 | false | false | - | false | 0 |

### `ResetServerRichPresenceMessage` — missing [WEB]
- type_url: `lunarclient.apollo.richpresence.v1.ResetServerRichPresenceMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `serverlink` (lunarclient.apollo.serverlink.v1)

### `OverrideServerLinkResourceMessage` — missing [WEB]
- type_url: `lunarclient.apollo.serverlink.v1.OverrideServerLinkResourceMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `icon` | `lunarclient.apollo.common.v1.ResourceLocationIcon` | 2 | false | false | - | false | unset (None) |

### `ResetServerLinkResourceMessage` — missing [WEB]
- type_url: `lunarclient.apollo.serverlink.v1.ResetServerLinkResourceMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `AddServerLinkMessage` — missing [WEB]
- type_url: `lunarclient.apollo.serverlink.v1.AddServerLinkMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `server_links` | `ServerLink` | 2 | true | false | - | false | [] |

### `RemoveServerLinkMessage` — missing [WEB]
- type_url: `lunarclient.apollo.serverlink.v1.RemoveServerLinkMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `server_link_ids` | `string` | 2 | true | false | - | false | [] |

### `ResetServerLinksMessage` — missing [WEB]
- type_url: `lunarclient.apollo.serverlink.v1.ResetServerLinksMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `ServerLink` — missing [WEB]
- type_url: `lunarclient.apollo.serverlink.v1.ServerLink`
- direction: S->C
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `display_name_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 3 | `url` | `string` | 2 | false | false | - | false | "" |

## Module `staffmod` (lunarclient.apollo.staffmod.v1)

### `EnableStaffModsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.staffmod.v1.EnableStaffModsMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `staff_mods` | `StaffMod` | 2 | true | false | - | false | [] |
| 2 | `enabled_by_default` | `bool` | 0 | false | false | - | false | false |

### `DisableStaffModsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.staffmod.v1.DisableStaffModsMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `staff_mods` | `StaffMod` | 2 | true | false | - | false | [] |

## Module `stopwatch` (lunarclient.apollo.stopwatch.v1)

### `AddStopwatchMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.AddStopwatchMessage`
- direction: S->C
- fields: 8

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `name` | `string` | 2 | false | false | - | false | "" |
| 3 | `reset_on_start` | `bool` | 0 | false | false | - | false | false |
| 4 | `prevent_modification` | `bool` | 0 | false | false | - | false | false |
| 5 | `hide_when_stopped` | `bool` | 0 | false | false | - | false | false |
| 6 | `display_format` | `string` | 2 | false | false | - | false | "" |
| 7 | `text_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 8 | `hud_position` | `lunarclient.apollo.hud.v1.HudPosition` | 2 | false | false | - | false | unset (None) |

### `RemoveStopwatchMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.RemoveStopwatchMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `StartStopwatchMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.StartStopwatchMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `StopStopwatchMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.StopStopwatchMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetStopwatchMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.ResetStopwatchMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetStopwatchesMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.ResetStopwatchesMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `AddTimerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.AddTimerMessage`
- direction: S->C
- fields: 11

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |
| 2 | `name` | `string` | 2 | false | false | - | false | "" |
| 3 | `duration` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 4 | `loop` | `bool` | 0 | false | false | - | false | false |
| 5 | `prevent_modification` | `bool` | 0 | false | false | - | false | false |
| 6 | `in_game_notification` | `bool` | 0 | false | false | - | false | false |
| 7 | `hide_when_stopped` | `bool` | 0 | false | false | - | false | false |
| 8 | `display_format` | `string` | 2 | false | false | - | false | "" |
| 9 | `title_text_adventure_json_lines` | `string` | 2 | false | false | - | false | "" |
| 10 | `text_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 11 | `hud_position` | `lunarclient.apollo.hud.v1.HudPosition` | 2 | false | false | - | false | unset (None) |

### `RemoveTimerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.RemoveTimerMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `StartTimerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.StartTimerMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `StopTimerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.StopTimerMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetTimerMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.ResetTimerMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `id` | `string` | 2 | false | false | - | false | "" |

### `ResetTimersMessage` — missing [WEB]
- type_url: `lunarclient.apollo.stopwatch.v1.ResetTimersMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `team` (lunarclient.apollo.team.v1)

### `TeamMember` — implemented [LOCAL]
- type_url: `lunarclient.apollo.team.v1.TeamMember`
- direction: S->C
- fields: 5

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `player_display_name` | `lunarclient.apollo.common.v1.Component` | 2 | false | false | - | true | unset (None) |
| 3 | `location` | `lunarclient.apollo.common.v1.Location` | 2 | false | false | - | false | unset (None) |
| 4 | `marker_color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 5 | `adventure_json_player_name` | `string` | 2 | false | false | - | false | "" |

### `UpdateTeamMembersMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.team.v1.UpdateTeamMembersMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `members` | `TeamMember` | 2 | true | false | - | false | [] |

### `ResetTeamMembersMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.team.v1.ResetTeamMembersMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `tebex` (lunarclient.apollo.tebex.v1)

### `OpenTebexEmbeddedCheckoutMessage` — missing [WEB]
- type_url: `lunarclient.apollo.tebex.v1.OpenTebexEmbeddedCheckoutMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `basket_ident` | `string` | 2 | false | false | - | false | "" |
| 2 | `locale` | `string` | 2 | false | false | - | false | "" |

## Module `title` (lunarclient.apollo.title.v1)

### `DisplayTitleMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.title.v1.DisplayTitleMessage`
- direction: S->C
- fields: 9

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `title_type` | `TitleType` | 2 | false | false | - | false | 0 (first enum value) |
| 2 | `message` | `lunarclient.apollo.common.v1.Component` | 2 | false | false | - | true | unset (None) |
| 3 | `scale` | `float` | 5 | false | false | - | false | 0 |
| 4 | `fade_in_time` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 5 | `display_time` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 6 | `fade_out_time` | `google.protobuf.Duration` | 2 | false | false | - | false | unset |
| 7 | `adventure_json_message` | `string` | 2 | false | false | - | false | "" |
| 8 | `interpolation_scale` | `float` | 5 | false | false | - | false | 0 |
| 9 | `interpolation_rate` | `float` | 5 | false | false | - | false | 0 |

### `ResetTitlesMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.title.v1.ResetTitlesMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `tntcountdown` (lunarclient.apollo.tntcountdown.v1)

### `SetTntCountdownMessage` — missing [WEB]
- type_url: `lunarclient.apollo.tntcountdown.v1.SetTntCountdownMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `entity_id` | `lunarclient.apollo.common.v1.EntityId` | 2 | false | false | - | false | unset (None) |
| 2 | `duration_ticks` | `int32` | 0 | false | false | - | false | 0 |

## Module `totemcounter` (lunarclient.apollo.totemcounter.v1)

### `TotemCounter` — missing [WEB]
- type_url: `lunarclient.apollo.totemcounter.v1.TotemCounter`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuid` | `lunarclient.apollo.common.v1.Uuid` | 2 | false | false | - | false | unset (None) |
| 2 | `pops` | `int32` | 0 | false | false | - | false | 0 |

### `OverrideTotemCountersMessage` — missing [WEB]
- type_url: `lunarclient.apollo.totemcounter.v1.OverrideTotemCountersMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `totem_counters` | `TotemCounter` | 2 | true | false | - | false | [] |

### `ResetTotemCounterMessage` — missing [WEB]
- type_url: `lunarclient.apollo.totemcounter.v1.ResetTotemCounterMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `player_uuids` | `lunarclient.apollo.common.v1.Uuid` | 2 | true | false | - | false | [] |

### `ResetTotemCountersMessage` — missing [WEB]
- type_url: `lunarclient.apollo.totemcounter.v1.ResetTotemCountersMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `transfer` (lunarclient.apollo.transfer.v1)

### `PingData` — missing [WEB]
- type_url: `lunarclient.apollo.transfer.v1.PingData`
- direction: embedded
- fields: 3

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `server_ip` | `string` | 2 | false | false | - | false | "" |
| 2 | `status` | `Status` | 2 | false | false | - | false | 0 (first enum value) |
| 3 | `ping` | `int32` | 0 | false | false | - | false | 0 |

Enums:
- `Status`: STATUS_UNSPECIFIED=0, STATUS_SUCCESS=1, STATUS_TIMED_OUT=2

### `PingRequest` — missing [WEB]
- type_url: `lunarclient.apollo.transfer.v1.PingRequest`
- direction: S->C (request)
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |
| 2 | `server_ips` | `string` | 2 | true | false | - | false | [] |

### `PingResponse` — missing [WEB]
- type_url: `lunarclient.apollo.transfer.v1.PingResponse`
- direction: C->S (response)
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |
| 2 | `ping_data` | `PingData` | 2 | true | false | - | false | [] |

### `TransferRequest` — missing [WEB]
- type_url: `lunarclient.apollo.transfer.v1.TransferRequest`
- direction: S->C (request)
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |
| 2 | `server_ip` | `string` | 2 | false | false | - | false | "" |

### `TransferResponse` — missing [WEB]
- type_url: `lunarclient.apollo.transfer.v1.TransferResponse`
- direction: C->S (response)
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `request_id` | `bytes` | 2 | false | false | - | false | empty |
| 2 | `status` | `Status` | 2 | false | false | - | false | 0 (first enum value) |

Enums:
- `Status`: STATUS_UNSPECIFIED=0, STATUS_ACCEPTED=1, STATUS_REJECTED=2

## Module `vignette` (lunarclient.apollo.vignette.v1)

### `DisplayVignetteMessage` — missing [WEB]
- type_url: `lunarclient.apollo.vignette.v1.DisplayVignetteMessage`
- direction: S->C
- fields: 2

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `resource_location` | `string` | 2 | false | false | - | false | "" |
| 2 | `opacity` | `float` | 5 | false | false | - | false | 0 |

### `ResetVignetteMessage` — missing [WEB]
- type_url: `lunarclient.apollo.vignette.v1.ResetVignetteMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

## Module `waypoint` (lunarclient.apollo.waypoint.v1)

### `DisplayWaypointMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.waypoint.v1.DisplayWaypointMessage`
- direction: S->C
- fields: 9

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `name` | `string` | 2 | false | false | - | false | "" |
| 2 | `location` | `lunarclient.apollo.common.v1.BlockLocation` | 2 | false | false | - | false | unset (None) |
| 3 | `color` | `lunarclient.apollo.common.v1.Color` | 2 | false | false | - | false | unset (None) |
| 4 | `prevent_removal` | `bool` | 0 | false | false | - | false | false |
| 5 | `hidden` | `bool` | 0 | false | false | - | false | false |
| 6 | `show_beam` | `bool` | 0 | false | false | - | false | false |
| 7 | `highlight_block` | `bool` | 0 | false | false | - | false | false |
| 8 | `highlight_block_line_width` | `float` | 5 | false | false | - | false | 0 |
| 9 | `style` | `WaypointTextStyle` | 2 | false | false | - | false | 0 (first enum value) |

### `ShowWaypointMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.waypoint.v1.ShowWaypointMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `name` | `string` | 2 | false | false | - | false | "" |

### `HideWaypointMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.waypoint.v1.HideWaypointMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `name` | `string` | 2 | false | false | - | false | "" |

### `RemoveWaypointMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.waypoint.v1.RemoveWaypointMessage`
- direction: S->C
- fields: 1

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `name` | `string` | 2 | false | false | - | false | "" |

### `ResetWaypointsMessage` — implemented [LOCAL]
- type_url: `lunarclient.apollo.waypoint.v1.ResetWaypointsMessage`
- direction: S->C
- fields: 0

_no fields (empty message)_

### `WaypointTextStyle` — implemented [LOCAL]
- type_url: `lunarclient.apollo.waypoint.v1.WaypointTextStyle`
- direction: S->C
- fields: 9

| # | field | type | wire | repeated | optional | oneof | deprecated | default |
|---:|---|---|---:|---|---|---|---|---|
| 1 | `show_text` | `bool` | 0 | false | false | - | false | false |
| 2 | `only_show_text_when_looking_near` | `bool` | 0 | false | false | - | false | false |
| 3 | `show_icons` | `bool` | 0 | false | false | - | false | false |
| 4 | `text_icon_scale` | `float` | 5 | false | false | - | false | 0 |
| 5 | `label_scale` | `float` | 5 | false | false | - | false | 0 |
| 6 | `box_padding` | `float` | 5 | false | false | - | false | 0 |
| 7 | `box_borders` | `bool` | 0 | false | false | - | false | false |
| 8 | `text_shadow` | `bool` | 0 | false | false | - | false | false |
| 9 | `show_distance` | `bool` | 0 | false | false | - | false | false |

## Delta vs our codecs (`crates/ojbs-core/src/apollo`) [LOCAL]
| status | count | notes |
|---|---:|---|
| implemented | 64 | messages with type_urls in our Rust codecs |
| missing | 151 | not yet implemented in Rust codecs |
| partial | 0 | field-level gaps not detected; all implemented messages cover proto fields 1..N |

### Missing messages (to add) [WEB]
| module | message | type_url | field numbers to add |
|---|---|---|---|
| button | `SelectChatTabAction` | `lunarclient.apollo.button.v1.SelectChatTabAction` | 1, 2 |
| button | `ButtonSize` | `lunarclient.apollo.button.v1.ButtonSize` | 1, 2 |
| button | `ButtonContentPart` | `lunarclient.apollo.button.v1.ButtonContentPart` | 1, 2 |
| button | `ButtonTooltip` | `lunarclient.apollo.button.v1.ButtonTooltip` | 1 |
| button | `ButtonContent` | `lunarclient.apollo.button.v1.ButtonContent` | 1, 2 |
| button | `Button` | `lunarclient.apollo.button.v1.Button` | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14 |
| button | `ButtonUpdate` | `lunarclient.apollo.button.v1.ButtonUpdate` | 1, 2 |
| chat | `DisplayLiveChatMessageMessage` | `lunarclient.apollo.chat.v1.DisplayLiveChatMessageMessage` | 1, 2, 3 |
| chat | `RemoveLiveChatMessageMessage` | `lunarclient.apollo.chat.v1.RemoveLiveChatMessageMessage` | 1 |
| chat | `ChatButton` | `lunarclient.apollo.chat.v1.ChatButton` | 1 |
| chat | `DisplayChatButtonsMessage` | `lunarclient.apollo.chat.v1.DisplayChatButtonsMessage` | 1 |
| chat | `RemoveChatButtonMessage` | `lunarclient.apollo.chat.v1.RemoveChatButtonMessage` | 1 |
| chat | `ResetChatButtonsMessage` | `lunarclient.apollo.chat.v1.ResetChatButtonsMessage` | - |
| chat | `UpdateChatButtonMessage` | `lunarclient.apollo.chat.v1.UpdateChatButtonMessage` | 1, 2 |
| chat | `ChatTab` | `lunarclient.apollo.chat.v1.ChatTab` | 1, 2, 3, 4, 5, 6, 7 |
| chat | `UpdateChatTabMessage` | `lunarclient.apollo.chat.v1.UpdateChatTabMessage` | 1, 2 |
| chat | `DisplayChatTabsMessage` | `lunarclient.apollo.chat.v1.DisplayChatTabsMessage` | 1 |
| chat | `RemoveChatTabMessage` | `lunarclient.apollo.chat.v1.RemoveChatTabMessage` | 1 |
| chat | `ResetChatTabsMessage` | `lunarclient.apollo.chat.v1.ResetChatTabsMessage` | - |
| chat | `ChatPopupOption` | `lunarclient.apollo.chat.v1.ChatPopupOption` | 1, 2, 3, 4, 5, 6 |
| chat | `ChatPopup` | `lunarclient.apollo.chat.v1.ChatPopup` | 1, 2, 3, 4, 5 |
| chat | `DisplayChatPopupMessage` | `lunarclient.apollo.chat.v1.DisplayChatPopupMessage` | 1 |
| chat | `RemoveChatPopupMessage` | `lunarclient.apollo.chat.v1.RemoveChatPopupMessage` | 1 |
| chat | `ResetChatPopupsMessage` | `lunarclient.apollo.chat.v1.ResetChatPopupsMessage` | - |
| chat | `ChatPopupResponseMessage` | `lunarclient.apollo.chat.v1.ChatPopupResponseMessage` | 1, 2, 3 |
| coloredfire | `OverrideColoredFireMessage` | `lunarclient.apollo.coloredfire.v1.OverrideColoredFireMessage` | 1, 2 |
| coloredfire | `ResetColoredFireMessage` | `lunarclient.apollo.coloredfire.v1.ResetColoredFireMessage` | 1 |
| coloredfire | `ResetColoredFiresMessage` | `lunarclient.apollo.coloredfire.v1.ResetColoredFiresMessage` | - |
| common | `PlayerLocation` | `lunarclient.apollo.common.v1.PlayerLocation` | 1, 2, 3 |
| common | `TextPattern` | `lunarclient.apollo.common.v1.TextPattern` | 1, 2, 3, 4 |
| entity | `OverrideRainbowSheepMessage` | `lunarclient.apollo.entity.v1.OverrideRainbowSheepMessage` | 1 |
| entity | `ResetRainbowSheepMessage` | `lunarclient.apollo.entity.v1.ResetRainbowSheepMessage` | 1 |
| entity | `FlipEntityMessage` | `lunarclient.apollo.entity.v1.FlipEntityMessage` | 1 |
| entity | `ResetFlipedEntityMessage` | `lunarclient.apollo.entity.v1.ResetFlipedEntityMessage` | 1 |
| evnt | `CharacterAbilityMessage` | `lunarclient.apollo.evnt.v1.CharacterAbilityMessage` | 1, 2 |
| evnt | `OverrideCharacterCosmeticMessage` | `lunarclient.apollo.evnt.v1.OverrideCharacterCosmeticMessage` | 1, 2, 3 |
| evnt | `OverrideCharacterAbilityMessage` | `lunarclient.apollo.evnt.v1.OverrideCharacterAbilityMessage` | 1 |
| evnt | `OverrideCharacterMessage` | `lunarclient.apollo.evnt.v1.OverrideCharacterMessage` | 1, 2, 3, 4, 5 |
| evnt | `OverrideCosmeticResourcesMessage` | `lunarclient.apollo.evnt.v1.OverrideCosmeticResourcesMessage` | 1, 2, 3, 4, 5 |
| evnt | `UpdateCosmeticsMessage` | `lunarclient.apollo.evnt.v1.UpdateCosmeticsMessage` | 1, 2 |
| evnt | `OverrideCharacterSuitResourcesMessage` | `lunarclient.apollo.evnt.v1.OverrideCharacterSuitResourcesMessage` | 1, 2 |
| evnt | `EventPlayerStatusMessage` | `lunarclient.apollo.evnt.v1.EventPlayerStatusMessage` | 1, 2, 3, 4 |
| evnt | `EventStatusOverviewMessage` | `lunarclient.apollo.evnt.v1.EventStatusOverviewMessage` | 1, 2 |
| evnt | `EventTeamStatusMessage` | `lunarclient.apollo.evnt.v1.EventTeamStatusMessage` | 1, 2, 3, 4, 5, 6, 7 |
| evnt | `EventGameOverviewMessage` | `lunarclient.apollo.evnt.v1.EventGameOverviewMessage` | 1, 2, 3, 4, 5, 6, 7 |
| evnt | `EventPlayerMessage` | `lunarclient.apollo.evnt.v1.EventPlayerMessage` | 1, 2, 3, 4 |
| evnt | `EventOverviewMessage` | `lunarclient.apollo.evnt.v1.EventOverviewMessage` | 1 |
| evnt | `OpenGuiMessage` | `lunarclient.apollo.evnt.v1.OpenGuiMessage` | 1 |
| evnt | `CloseGuiMessage` | `lunarclient.apollo.evnt.v1.CloseGuiMessage` | 1 |
| evnt | `OverrideHeartTextureMessage` | `lunarclient.apollo.evnt.v1.OverrideHeartTextureMessage` | 1, 2 |
| evnt | `ResetHeartTextureMessage` | `lunarclient.apollo.evnt.v1.ResetHeartTextureMessage` | - |
| glow | `OverrideGlowEffectMessage` | `lunarclient.apollo.glow.v1.OverrideGlowEffectMessage` | 1, 2 |
| glow | `ResetGlowEffectMessage` | `lunarclient.apollo.glow.v1.ResetGlowEffectMessage` | 1 |
| glow | `ResetGlowEffectsMessage` | `lunarclient.apollo.glow.v1.ResetGlowEffectsMessage` | - |
| heightlimit | `OverrideHeightLimitMessage` | `lunarclient.apollo.heightlimit.v1.OverrideHeightLimitMessage` | 1, 2, 3 |
| heightlimit | `RemoveHeightLimitMessage` | `lunarclient.apollo.heightlimit.v1.RemoveHeightLimitMessage` | 1 |
| heightlimit | `ResetHeightLimitsMessage` | `lunarclient.apollo.heightlimit.v1.ResetHeightLimitsMessage` | - |
| hologram | `DisplayHologramMessage` | `lunarclient.apollo.hologram.v1.DisplayHologramMessage` | 1, 2, 3, 4, 5, 6, 7 |
| hologram | `RemoveHologramMessage` | `lunarclient.apollo.hologram.v1.RemoveHologramMessage` | 1 |
| hologram | `ResetHologramsMessage` | `lunarclient.apollo.hologram.v1.ResetHologramsMessage` | - |
| hud | `HudPosition` | `lunarclient.apollo.hud.v1.HudPosition` | 1, 2 |
| inventory | `InventoryButton` | `lunarclient.apollo.inventory.v1.InventoryButton` | 1, 2, 3 |
| inventory | `DisplayInventoryButtonsMessage` | `lunarclient.apollo.inventory.v1.DisplayInventoryButtonsMessage` | 1 |
| inventory | `RemoveInventoryButtonMessage` | `lunarclient.apollo.inventory.v1.RemoveInventoryButtonMessage` | 1 |
| inventory | `ResetInventoryButtonsMessage` | `lunarclient.apollo.inventory.v1.ResetInventoryButtonsMessage` | - |
| inventory | `UpdateInventoryButtonMessage` | `lunarclient.apollo.inventory.v1.UpdateInventoryButtonMessage` | 1, 2 |
| limb | `HideArmorPiecesMessage` | `lunarclient.apollo.limb.v1.HideArmorPiecesMessage` | 1, 2 |
| limb | `ResetArmorPiecesMessage` | `lunarclient.apollo.limb.v1.ResetArmorPiecesMessage` | 1, 2 |
| limb | `HideBodyPartMessage` | `lunarclient.apollo.limb.v1.HideBodyPartMessage` | 1, 2 |
| limb | `ResetBodyPartMessage` | `lunarclient.apollo.limb.v1.ResetBodyPartMessage` | 1, 2 |
| marker | `DisplayMarkerMessage` | `lunarclient.apollo.marker.v1.DisplayMarkerMessage` | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 |
| marker | `RemoveMarkerMessage` | `lunarclient.apollo.marker.v1.RemoveMarkerMessage` | 1 |
| marker | `ResetMarkersMessage` | `lunarclient.apollo.marker.v1.ResetMarkersMessage` | - |
| marker | `MarkerFlag` | `lunarclient.apollo.marker.v1.MarkerFlag` | 1, 2, 3, 4 |
| marker | `NormalMarker` | `lunarclient.apollo.marker.v1.NormalMarker` | 1 |
| marker | `DangerMarker` | `lunarclient.apollo.marker.v1.DangerMarker` | 1 |
| marker | `InfoMarker` | `lunarclient.apollo.marker.v1.InfoMarker` | 1 |
| marker | `InterestMarker` | `lunarclient.apollo.marker.v1.InterestMarker` | 1 |
| marker | `MarkerTarget` | `lunarclient.apollo.marker.v1.MarkerTarget` | 1, 2, 3, 4 |
| marker | `ItemTarget` | `lunarclient.apollo.marker.v1.ItemTarget` | 1 |
| marker | `BlockTarget` | `lunarclient.apollo.marker.v1.BlockTarget` | 1 |
| marker | `EntityTarget` | `lunarclient.apollo.marker.v1.EntityTarget` | 1 |
| marker | `PlayerTarget` | `lunarclient.apollo.marker.v1.PlayerTarget` | 1, 2 |
| marker | `MarkerStyle` | `lunarclient.apollo.marker.v1.MarkerStyle` | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 |
| modsetting | `InstalledModsRequest` | `lunarclient.apollo.modsetting.v1.InstalledModsRequest` | 1 |
| modsetting | `InstalledModsResponse` | `lunarclient.apollo.modsetting.v1.InstalledModsResponse` | 1, 2, 3, 4 |
| modsetting | `ModStatusRequest` | `lunarclient.apollo.modsetting.v1.ModStatusRequest` | 1 |
| modsetting | `ModStatusResponse` | `lunarclient.apollo.modsetting.v1.ModStatusResponse` | 1, 2, 3, 4 |
| modsetting | `ModOptionStatus` | `lunarclient.apollo.modsetting.v1.ModOptionStatus` | 1, 2 |
| modsetting | `ModGroup` | `lunarclient.apollo.modsetting.v1.ModGroup` | 1, 2 |
| modsetting | `Mod` | `lunarclient.apollo.modsetting.v1.Mod` | 1, 2 |
| nametag | `OverrideNametagMessage` | `lunarclient.apollo.nametag.v1.OverrideNametagMessage` | 1, 2, 3, 4 |
| nametag | `ResetNametagMessage` | `lunarclient.apollo.nametag.v1.ResetNametagMessage` | 1 |
| nametag | `ResetNametagsMessage` | `lunarclient.apollo.nametag.v1.ResetNametagsMessage` | - |
| nickhider | `OverrideNickHiderMessage` | `lunarclient.apollo.nickhider.v1.OverrideNickHiderMessage` | 1 |
| nickhider | `ResetNickHiderMessage` | `lunarclient.apollo.nickhider.v1.ResetNickHiderMessage` | - |
| packetenrichment | `PlayerChatOpenMessage` | `lunarclient.apollo.packetenrichment.v1.PlayerChatOpenMessage` | 1, 2 |
| packetenrichment | `PlayerChatCloseMessage` | `lunarclient.apollo.packetenrichment.v1.PlayerChatCloseMessage` | 1, 2 |
| packetenrichment | `PlayerInventoryOpenMessage` | `lunarclient.apollo.packetenrichment.v1.PlayerInventoryOpenMessage` | 1, 2 |
| packetenrichment | `PlayerInventoryCloseMessage` | `lunarclient.apollo.packetenrichment.v1.PlayerInventoryCloseMessage` | 1, 2 |
| packetenrichment | `PlayerAttackMessage` | `lunarclient.apollo.packetenrichment.v1.PlayerAttackMessage` | 1, 2, 3, 4 |
| packetenrichment | `PacketInfo` | `lunarclient.apollo.packetenrichment.v1.PacketInfo` | 1 |
| packetenrichment | `PlayerInfo` | `lunarclient.apollo.packetenrichment.v1.PlayerInfo` | 1, 2, 3, 4, 5, 6, 7 |
| packetenrichment | `RayTraceResult` | `lunarclient.apollo.packetenrichment.v1.RayTraceResult` | 1, 2, 3 |
| packetenrichment | `BlockHit` | `lunarclient.apollo.packetenrichment.v1.BlockHit` | 1, 2, 3 |
| packetenrichment | `EntityHit` | `lunarclient.apollo.packetenrichment.v1.EntityHit` | 1, 2 |
| packetenrichment | `Miss` | `lunarclient.apollo.packetenrichment.v1.Miss` | - |
| packetenrichment | `PlayerUseItemMessage` | `lunarclient.apollo.packetenrichment.v1.PlayerUseItemMessage` | 1, 2, 3 |
| packetenrichment | `PlayerUseItemBucketMessage` | `lunarclient.apollo.packetenrichment.v1.PlayerUseItemBucketMessage` | 1, 2, 3 |
| paynow | `OpenPayNowEmbeddedCheckoutMessage` | `lunarclient.apollo.paynow.v1.OpenPayNowEmbeddedCheckoutMessage` | 1 |
| pingmarker | `SetPingMarkerTypeMessage` | `lunarclient.apollo.pingmarker.v1.SetPingMarkerTypeMessage` | 1, 2 |
| pingmarker | `SetPingMarkerTypesMessage` | `lunarclient.apollo.pingmarker.v1.SetPingMarkerTypesMessage` | 1 |
| pingmarker | `RemovePingMarkerTypeMessage` | `lunarclient.apollo.pingmarker.v1.RemovePingMarkerTypeMessage` | 1 |
| pingmarker | `ResetPingMarkerTypesMessage` | `lunarclient.apollo.pingmarker.v1.ResetPingMarkerTypesMessage` | - |
| pingmarker | `RequestPlayerPingMessage` | `lunarclient.apollo.pingmarker.v1.RequestPlayerPingMessage` | 1, 2, 3, 4 |
| pingmarker | `DisplayPlayerPingMessage` | `lunarclient.apollo.pingmarker.v1.DisplayPlayerPingMessage` | 1, 2, 3, 4, 5, 6, 7, 8 |
| pingmarker | `RemovePlayerPingMessage` | `lunarclient.apollo.pingmarker.v1.RemovePlayerPingMessage` | 1 |
| pingmarker | `ResetPlayerPingMessage` | `lunarclient.apollo.pingmarker.v1.ResetPlayerPingMessage` | - |
| richpresence | `OverrideServerRichPresenceMessage` | `lunarclient.apollo.richpresence.v1.OverrideServerRichPresenceMessage` | 1, 2, 3, 4, 5, 6, 7, 8 |
| richpresence | `ResetServerRichPresenceMessage` | `lunarclient.apollo.richpresence.v1.ResetServerRichPresenceMessage` | - |
| serverlink | `OverrideServerLinkResourceMessage` | `lunarclient.apollo.serverlink.v1.OverrideServerLinkResourceMessage` | 1 |
| serverlink | `ResetServerLinkResourceMessage` | `lunarclient.apollo.serverlink.v1.ResetServerLinkResourceMessage` | - |
| serverlink | `AddServerLinkMessage` | `lunarclient.apollo.serverlink.v1.AddServerLinkMessage` | 1 |
| serverlink | `RemoveServerLinkMessage` | `lunarclient.apollo.serverlink.v1.RemoveServerLinkMessage` | 1 |
| serverlink | `ResetServerLinksMessage` | `lunarclient.apollo.serverlink.v1.ResetServerLinksMessage` | - |
| serverlink | `ServerLink` | `lunarclient.apollo.serverlink.v1.ServerLink` | 1, 2, 3 |
| stopwatch | `AddStopwatchMessage` | `lunarclient.apollo.stopwatch.v1.AddStopwatchMessage` | 1, 2, 3, 4, 5, 6, 7, 8 |
| stopwatch | `RemoveStopwatchMessage` | `lunarclient.apollo.stopwatch.v1.RemoveStopwatchMessage` | 1 |
| stopwatch | `StartStopwatchMessage` | `lunarclient.apollo.stopwatch.v1.StartStopwatchMessage` | 1 |
| stopwatch | `StopStopwatchMessage` | `lunarclient.apollo.stopwatch.v1.StopStopwatchMessage` | 1 |
| stopwatch | `ResetStopwatchMessage` | `lunarclient.apollo.stopwatch.v1.ResetStopwatchMessage` | 1 |
| stopwatch | `ResetStopwatchesMessage` | `lunarclient.apollo.stopwatch.v1.ResetStopwatchesMessage` | - |
| stopwatch | `AddTimerMessage` | `lunarclient.apollo.stopwatch.v1.AddTimerMessage` | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 |
| stopwatch | `RemoveTimerMessage` | `lunarclient.apollo.stopwatch.v1.RemoveTimerMessage` | 1 |
| stopwatch | `StartTimerMessage` | `lunarclient.apollo.stopwatch.v1.StartTimerMessage` | 1 |
| stopwatch | `StopTimerMessage` | `lunarclient.apollo.stopwatch.v1.StopTimerMessage` | 1 |
| stopwatch | `ResetTimerMessage` | `lunarclient.apollo.stopwatch.v1.ResetTimerMessage` | 1 |
| stopwatch | `ResetTimersMessage` | `lunarclient.apollo.stopwatch.v1.ResetTimersMessage` | - |
| tebex | `OpenTebexEmbeddedCheckoutMessage` | `lunarclient.apollo.tebex.v1.OpenTebexEmbeddedCheckoutMessage` | 1, 2 |
| tntcountdown | `SetTntCountdownMessage` | `lunarclient.apollo.tntcountdown.v1.SetTntCountdownMessage` | 1, 2 |
| totemcounter | `TotemCounter` | `lunarclient.apollo.totemcounter.v1.TotemCounter` | 1, 2 |
| totemcounter | `OverrideTotemCountersMessage` | `lunarclient.apollo.totemcounter.v1.OverrideTotemCountersMessage` | 1 |
| totemcounter | `ResetTotemCounterMessage` | `lunarclient.apollo.totemcounter.v1.ResetTotemCounterMessage` | 1 |
| totemcounter | `ResetTotemCountersMessage` | `lunarclient.apollo.totemcounter.v1.ResetTotemCountersMessage` | - |
| transfer | `PingData` | `lunarclient.apollo.transfer.v1.PingData` | 1, 2, 3 |
| transfer | `PingRequest` | `lunarclient.apollo.transfer.v1.PingRequest` | 1, 2 |
| transfer | `PingResponse` | `lunarclient.apollo.transfer.v1.PingResponse` | 1, 2 |
| transfer | `TransferRequest` | `lunarclient.apollo.transfer.v1.TransferRequest` | 1, 2 |
| transfer | `TransferResponse` | `lunarclient.apollo.transfer.v1.TransferResponse` | 1, 2 |
| vignette | `DisplayVignetteMessage` | `lunarclient.apollo.vignette.v1.DisplayVignetteMessage` | 1, 2 |
| vignette | `ResetVignetteMessage` | `lunarclient.apollo.vignette.v1.ResetVignetteMessage` | - |

### Implemented messages [LOCAL]
| type_url | direction |
|---|---|
| `lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage` | S->C |
| `lunarclient.apollo.beam.v1.RemoveBeaconBeamMessage` | S->C |
| `lunarclient.apollo.beam.v1.ResetBeaconBeamsMessage` | S->C |
| `lunarclient.apollo.border.v1.DisplayBorderMessage` | S->C |
| `lunarclient.apollo.border.v1.RemoveBorderMessage` | S->C |
| `lunarclient.apollo.border.v1.ResetBordersMessage` | S->C |
| `lunarclient.apollo.common.v1.AdvancedResourceLocationIcon` | shared/embedded |
| `lunarclient.apollo.common.v1.BlockLocation` | shared/embedded |
| `lunarclient.apollo.common.v1.Color` | shared/embedded |
| `lunarclient.apollo.common.v1.Component` | shared/embedded |
| `lunarclient.apollo.common.v1.Cuboid2D` | shared/embedded |
| `lunarclient.apollo.common.v1.Cuboid3D` | shared/embedded |
| `lunarclient.apollo.common.v1.CustomModelData` | shared/embedded |
| `lunarclient.apollo.common.v1.EntityId` | shared/embedded |
| `lunarclient.apollo.common.v1.Icon` | shared/embedded |
| `lunarclient.apollo.common.v1.ItemStackIcon` | shared/embedded |
| `lunarclient.apollo.common.v1.Location` | shared/embedded |
| `lunarclient.apollo.common.v1.LunarClientVersion` | shared/embedded |
| `lunarclient.apollo.common.v1.MinecraftVersion` | shared/embedded |
| `lunarclient.apollo.common.v1.Profile` | shared/embedded |
| `lunarclient.apollo.common.v1.ResourceLocationIcon` | shared/embedded |
| `lunarclient.apollo.common.v1.SimpleResourceLocationIcon` | shared/embedded |
| `lunarclient.apollo.common.v1.SimpleResourceLocationSound` | shared/embedded |
| `lunarclient.apollo.common.v1.Sound` | shared/embedded |
| `lunarclient.apollo.common.v1.Uuid` | shared/embedded |
| `lunarclient.apollo.configurable.v1.ConfigurableSettings` | S->C |
| `lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage` | S->C |
| `lunarclient.apollo.cooldown.v1.CooldownStyle` | S->C |
| `lunarclient.apollo.cooldown.v1.DisplayCooldownMessage` | S->C |
| `lunarclient.apollo.cooldown.v1.RemoveCooldownMessage` | S->C |
| `lunarclient.apollo.cooldown.v1.ResetCooldownsMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.BodyOptions` | S->C |
| `lunarclient.apollo.cosmetic.v1.CloakOptions` | S->C |
| `lunarclient.apollo.cosmetic.v1.Cosmetic` | S->C |
| `lunarclient.apollo.cosmetic.v1.DisplaySprayMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.Emote` | S->C |
| `lunarclient.apollo.cosmetic.v1.EquipNpcCosmeticsMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.HatOptions` | S->C |
| `lunarclient.apollo.cosmetic.v1.PetOptions` | S->C |
| `lunarclient.apollo.cosmetic.v1.RemoveSprayMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.ResetNpcCosmeticsMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.ResetNpcEmotesMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.ResetSpraysMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.StartNpcEmoteMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.StopNpcEmoteMessage` | S->C |
| `lunarclient.apollo.cosmetic.v1.UnequipNpcCosmeticsMessage` | S->C |
| `lunarclient.apollo.notification.v1.DisplayNotificationMessage` | S->C |
| `lunarclient.apollo.notification.v1.ResetNotificationsMessage` | S->C |
| `lunarclient.apollo.player.v1.ModMessage` | S->C |
| `lunarclient.apollo.player.v1.PlayerHandshakeMessage` | C->S |
| `lunarclient.apollo.player.v1.UpdatePlayerWorldMessage` | S->C |
| `lunarclient.apollo.staffmod.v1.DisableStaffModsMessage` | S->C |
| `lunarclient.apollo.staffmod.v1.EnableStaffModsMessage` | S->C |
| `lunarclient.apollo.team.v1.ResetTeamMembersMessage` | S->C |
| `lunarclient.apollo.team.v1.TeamMember` | S->C |
| `lunarclient.apollo.team.v1.UpdateTeamMembersMessage` | S->C |
| `lunarclient.apollo.title.v1.DisplayTitleMessage` | S->C |
| `lunarclient.apollo.title.v1.ResetTitlesMessage` | S->C |
| `lunarclient.apollo.waypoint.v1.DisplayWaypointMessage` | S->C |
| `lunarclient.apollo.waypoint.v1.HideWaypointMessage` | S->C |
| `lunarclient.apollo.waypoint.v1.RemoveWaypointMessage` | S->C |
| `lunarclient.apollo.waypoint.v1.ResetWaypointsMessage` | S->C |
| `lunarclient.apollo.waypoint.v1.ShowWaypointMessage` | S->C |
| `lunarclient.apollo.waypoint.v1.WaypointTextStyle` | S->C |

## Version notes [INFERRED/WEB]
- Public schema is the latest Apollo (buf.build `main`, proto package `*.v1`). [WEB]
- Our codecs target 1.8.9 legacy where noted: `MinecraftVersion.enum = "v1_8_9"`, `encode_player_handshake_1_8_9`. [LOCAL]
- `ModMessage` / `mod_status` / `installed_mods` are deprecated in proto but retained for handshake parity. [WEB+LOCAL]
- `Component` is deprecated in favor of adventure JSON fields (e.g. `adventure_json_message`, `title_adventure_json_lines`). [WEB]
- Messages marked S->C are server-to-client module updates; C->S are client-to-server (handshake, packet enrichment, transfer responses). [INFERRED from docs]
- 1.8.9-relevant: handshake with `v1_8_9`; world update; all module display messages are version-agnostic (wire format same). [INFERRED]

## Machine-readable inventory (JSON)

```json
{
  "source": "https://buf.build/lunarclient/apollo (via Oxtaly/lunar-apollo-protobuf setup; protos under bin/.proto)",
  "generated_at": "2026-12-18",
  "channel": "lunar:apollo",
  "json_channel": "apollo:json",
  "legacy_channel": "lunarclient:pm",
  "type_url_prefix": "type.googleapis.com/",
  "modules": [
    {
      "module": "beam",
      "package": "lunarclient.apollo.beam.v1",
      "messages": [
        {
          "name": "DisplayBeaconBeamMessage",
          "full_name": "lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.BlockLocation",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveBeaconBeamMessage",
          "full_name": "lunarclient.apollo.beam.v1.RemoveBeaconBeamMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetBeaconBeamsMessage",
          "full_name": "lunarclient.apollo.beam.v1.ResetBeaconBeamsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "border",
      "package": "lunarclient.apollo.border.v1",
      "messages": [
        {
          "name": "DisplayBorderMessage",
          "full_name": "lunarclient.apollo.border.v1.DisplayBorderMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "world",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "cancel_entry",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 4,
              "name": "cancel_exit",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "can_shrink_or_expand",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 7,
              "name": "bounds",
              "type": "lunarclient.apollo.common.v1.Cuboid2D",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 8,
              "name": "duration_ticks",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveBorderMessage",
          "full_name": "lunarclient.apollo.border.v1.RemoveBorderMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetBordersMessage",
          "full_name": "lunarclient.apollo.border.v1.ResetBordersMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "button",
      "package": "lunarclient.apollo.button.v1",
      "messages": [
        {
          "name": "SelectChatTabAction",
          "full_name": "lunarclient.apollo.button.v1.SelectChatTabAction",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "tab_id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "open_chat",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ButtonSize",
          "full_name": "lunarclient.apollo.button.v1.ButtonSize",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "width",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 2,
              "name": "height",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ButtonContentPart",
          "full_name": "lunarclient.apollo.button.v1.ButtonContentPart",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "adventure_json_text",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "part",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "icon",
              "type": "lunarclient.apollo.common.v1.Icon",
              "repeated": false,
              "optional": false,
              "oneof": "part",
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": [
            "part"
          ]
        },
        {
          "name": "ButtonTooltip",
          "full_name": "lunarclient.apollo.button.v1.ButtonTooltip",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "adventure_json_lines",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ButtonContent",
          "full_name": "lunarclient.apollo.button.v1.ButtonContent",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "parts",
              "type": "ButtonContentPart",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 2,
              "name": "scale",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Button",
          "full_name": "lunarclient.apollo.button.v1.Button",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "position",
              "type": "lunarclient.apollo.hud.v1.HudPosition",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "size",
              "type": "ButtonSize",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 4,
              "name": "shape",
              "type": "ButtonShape",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 5,
              "name": "background_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 6,
              "name": "border_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 7,
              "name": "content",
              "type": "ButtonContent",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 8,
              "name": "tooltip",
              "type": "ButtonTooltip",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 9,
              "name": "run_command",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 10,
              "name": "open_url",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 11,
              "name": "client_action",
              "type": "ButtonClientAction",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 12,
              "name": "hovered_background_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 13,
              "name": "hovered_border_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 14,
              "name": "select_chat_tab",
              "type": "SelectChatTabAction",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": [
            "on_click"
          ]
        },
        {
          "name": "ButtonUpdate",
          "full_name": "lunarclient.apollo.button.v1.ButtonUpdate",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "content",
              "type": "ButtonContent",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "tooltip",
              "type": "ButtonTooltip",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "chat",
      "package": "lunarclient.apollo.chat.v1",
      "messages": [
        {
          "name": "DisplayLiveChatMessageMessage",
          "full_name": "lunarclient.apollo.chat.v1.DisplayLiveChatMessageMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "message_id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "tab_id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveLiveChatMessageMessage",
          "full_name": "lunarclient.apollo.chat.v1.RemoveLiveChatMessageMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "message_id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ChatButton",
          "full_name": "lunarclient.apollo.chat.v1.ChatButton",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "button",
              "type": "lunarclient.apollo.button.v1.Button",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DisplayChatButtonsMessage",
          "full_name": "lunarclient.apollo.chat.v1.DisplayChatButtonsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "chat_buttons",
              "type": "ChatButton",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveChatButtonMessage",
          "full_name": "lunarclient.apollo.chat.v1.RemoveChatButtonMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetChatButtonsMessage",
          "full_name": "lunarclient.apollo.chat.v1.ResetChatButtonsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "UpdateChatButtonMessage",
          "full_name": "lunarclient.apollo.chat.v1.UpdateChatButtonMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "update",
              "type": "lunarclient.apollo.button.v1.ButtonUpdate",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ChatTab",
          "full_name": "lunarclient.apollo.chat.v1.ChatTab",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "display_name",
              "type": "lunarclient.apollo.button.v1.ButtonContent",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "patterns",
              "type": "lunarclient.apollo.common.v1.TextPattern",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 4,
              "name": "input_prefix",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 5,
              "name": "hide_from_all",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "tooltip",
              "type": "lunarclient.apollo.button.v1.ButtonTooltip",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 7,
              "name": "background_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "UpdateChatTabMessage",
          "full_name": "lunarclient.apollo.chat.v1.UpdateChatTabMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "update",
              "type": "lunarclient.apollo.button.v1.ButtonUpdate",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DisplayChatTabsMessage",
          "full_name": "lunarclient.apollo.chat.v1.DisplayChatTabsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "chat_tabs",
              "type": "ChatTab",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveChatTabMessage",
          "full_name": "lunarclient.apollo.chat.v1.RemoveChatTabMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetChatTabsMessage",
          "full_name": "lunarclient.apollo.chat.v1.ResetChatTabsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ChatPopupOption",
          "full_name": "lunarclient.apollo.chat.v1.ChatPopupOption",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "label_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "run_command",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 4,
              "name": "open_url",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 5,
              "name": "client_action",
              "type": "lunarclient.apollo.button.v1.ButtonClientAction",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 6,
              "name": "select_chat_tab",
              "type": "lunarclient.apollo.button.v1.SelectChatTabAction",
              "repeated": false,
              "optional": false,
              "oneof": "on_click",
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": [
            "on_click"
          ]
        },
        {
          "name": "ChatPopup",
          "full_name": "lunarclient.apollo.chat.v1.ChatPopup",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "title_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "description_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 4,
              "name": "display_time",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 5,
              "name": "options",
              "type": "ChatPopupOption",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DisplayChatPopupMessage",
          "full_name": "lunarclient.apollo.chat.v1.DisplayChatPopupMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "chat_popup",
              "type": "ChatPopup",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveChatPopupMessage",
          "full_name": "lunarclient.apollo.chat.v1.RemoveChatPopupMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetChatPopupsMessage",
          "full_name": "lunarclient.apollo.chat.v1.ResetChatPopupsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ChatPopupResponseMessage",
          "full_name": "lunarclient.apollo.chat.v1.ChatPopupResponseMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "popup_id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "option_id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "status",
              "type": "Status",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [
            {
              "name": "Status",
              "values": [
                {
                  "name": "STATUS_UNSPECIFIED",
                  "number": 0
                },
                {
                  "name": "STATUS_PICKED",
                  "number": 1
                },
                {
                  "name": "STATUS_DISMISSED",
                  "number": 2
                },
                {
                  "name": "STATUS_EXPIRED",
                  "number": 3
                },
                {
                  "name": "STATUS_DROPPED",
                  "number": 4
                }
              ]
            }
          ],
          "oneofs": []
        }
      ]
    },
    {
      "module": "coloredfire",
      "package": "lunarclient.apollo.coloredfire.v1",
      "messages": [
        {
          "name": "OverrideColoredFireMessage",
          "full_name": "lunarclient.apollo.coloredfire.v1.OverrideColoredFireMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetColoredFireMessage",
          "full_name": "lunarclient.apollo.coloredfire.v1.ResetColoredFireMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetColoredFiresMessage",
          "full_name": "lunarclient.apollo.coloredfire.v1.ResetColoredFiresMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "common",
      "package": "lunarclient.apollo.common.v1",
      "messages": [
        {
          "name": "Color",
          "full_name": "lunarclient.apollo.common.v1.Color",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "color",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Component",
          "full_name": "lunarclient.apollo.common.v1.Component",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "content",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "decorators",
              "type": "TextDecorator",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 4,
              "name": "children",
              "type": "Component",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [
            {
              "name": "TextDecorator",
              "values": [
                {
                  "name": "TEXT_DECORATOR_UNSPECIFIED",
                  "number": 0
                },
                {
                  "name": "TEXT_DECORATOR_OBFUSCATED",
                  "number": 1
                },
                {
                  "name": "TEXT_DECORATOR_BOLD",
                  "number": 2
                },
                {
                  "name": "TEXT_DECORATOR_STRIKETHROUGH",
                  "number": 3
                },
                {
                  "name": "TEXT_DECORATOR_UNDERLINED",
                  "number": 4
                },
                {
                  "name": "TEXT_DECORATOR_ITALIC",
                  "number": 5
                }
              ]
            }
          ],
          "oneofs": []
        },
        {
          "name": "Cuboid2D",
          "full_name": "lunarclient.apollo.common.v1.Cuboid2D",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "min_x",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 2,
              "name": "min_z",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 3,
              "name": "max_x",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 4,
              "name": "max_z",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Cuboid3D",
          "full_name": "lunarclient.apollo.common.v1.Cuboid3D",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "min_x",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 2,
              "name": "min_y",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 3,
              "name": "min_z",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 4,
              "name": "max_x",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 5,
              "name": "max_y",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 6,
              "name": "max_z",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EntityId",
          "full_name": "lunarclient.apollo.common.v1.EntityId",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "entity_id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "entity_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ItemStackIcon",
          "full_name": "lunarclient.apollo.common.v1.ItemStackIcon",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "item_id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": "item",
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "item_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "item",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "custom_model_data",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 4,
              "name": "profile",
              "type": "lunarclient.apollo.common.v1.Profile",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 5,
              "name": "custom_model_data_object",
              "type": "lunarclient.apollo.common.v1.CustomModelData",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 6,
              "name": "potion",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": [
            "item"
          ]
        },
        {
          "name": "SimpleResourceLocationIcon",
          "full_name": "lunarclient.apollo.common.v1.SimpleResourceLocationIcon",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "resource_location",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "size",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "AdvancedResourceLocationIcon",
          "full_name": "lunarclient.apollo.common.v1.AdvancedResourceLocationIcon",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "resource_location",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "width",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 3,
              "name": "height",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 4,
              "name": "min_u",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 5,
              "name": "max_u",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 6,
              "name": "min_v",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 7,
              "name": "max_v",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResourceLocationIcon",
          "full_name": "lunarclient.apollo.common.v1.ResourceLocationIcon",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "resource_location",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Icon",
          "full_name": "lunarclient.apollo.common.v1.Icon",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "item_stack",
              "type": "ItemStackIcon",
              "repeated": false,
              "optional": false,
              "oneof": "contents",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "simple_resource_location",
              "type": "SimpleResourceLocationIcon",
              "repeated": false,
              "optional": false,
              "oneof": "contents",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "advanced_resource_location",
              "type": "AdvancedResourceLocationIcon",
              "repeated": false,
              "optional": false,
              "oneof": "contents",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 4,
              "name": "resource_location",
              "type": "ResourceLocationIcon",
              "repeated": false,
              "optional": false,
              "oneof": "contents",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": [
            "contents"
          ]
        },
        {
          "name": "CustomModelData",
          "full_name": "lunarclient.apollo.common.v1.CustomModelData",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "floats",
              "type": "float",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "[]"
            },
            {
              "number": 2,
              "name": "flags",
              "type": "bool",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "[]"
            },
            {
              "number": 3,
              "name": "strings",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 4,
              "name": "colors",
              "type": "int32",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "BlockLocation",
          "full_name": "lunarclient.apollo.common.v1.BlockLocation",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "world",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "x",
              "type": "sint32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 3,
              "name": "y",
              "type": "sint32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 4,
              "name": "z",
              "type": "sint32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerLocation",
          "full_name": "lunarclient.apollo.common.v1.PlayerLocation",
          "status": "missing",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "location",
              "type": "Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "yaw",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 3,
              "name": "pitch",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Location",
          "full_name": "lunarclient.apollo.common.v1.Location",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "world",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "x",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 3,
              "name": "y",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 4,
              "name": "z",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "TextPattern",
          "full_name": "lunarclient.apollo.common.v1.TextPattern",
          "status": "missing",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "regex",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "pattern",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "contains",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "pattern",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "starts_with",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "pattern",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 4,
              "name": "case_sensitive",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": [
            "pattern"
          ]
        },
        {
          "name": "Profile",
          "full_name": "lunarclient.apollo.common.v1.Profile",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "texture",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "signature",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "SimpleResourceLocationSound",
          "full_name": "lunarclient.apollo.common.v1.SimpleResourceLocationSound",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "resource_location",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Sound",
          "full_name": "lunarclient.apollo.common.v1.Sound",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "simple_resource_location",
              "type": "SimpleResourceLocationSound",
              "repeated": false,
              "optional": false,
              "oneof": "contents",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": [
            "contents"
          ]
        },
        {
          "name": "Uuid",
          "full_name": "lunarclient.apollo.common.v1.Uuid",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "high64",
              "type": "fixed64",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            },
            {
              "number": 2,
              "name": "low64",
              "type": "fixed64",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "MinecraftVersion",
          "full_name": "lunarclient.apollo.common.v1.MinecraftVersion",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "enum",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "LunarClientVersion",
          "full_name": "lunarclient.apollo.common.v1.LunarClientVersion",
          "status": "implemented",
          "direction": "shared/embedded",
          "fields": [
            {
              "number": 1,
              "name": "git_branch",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "git_commit",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "semver",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "configurable",
      "package": "lunarclient.apollo.configurable.v1",
      "messages": [
        {
          "name": "ConfigurableSettings",
          "full_name": "lunarclient.apollo.configurable.v1.ConfigurableSettings",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "lunar_client_mod",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "target",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "apollo_module",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": "target",
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "enable",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 4,
              "name": "properties",
              "type": "map<string, google.protobuf.Value>",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "{}"
            }
          ],
          "enums": [],
          "oneofs": [
            "target"
          ]
        },
        {
          "name": "OverrideConfigurableSettingsMessage",
          "full_name": "lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "configurable_settings",
              "type": "ConfigurableSettings",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "cooldown",
      "package": "lunarclient.apollo.cooldown.v1",
      "messages": [
        {
          "name": "DisplayCooldownMessage",
          "full_name": "lunarclient.apollo.cooldown.v1.DisplayCooldownMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "duration",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 3,
              "name": "icon",
              "type": "lunarclient.apollo.common.v1.Icon",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "style",
              "type": "CooldownStyle",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveCooldownMessage",
          "full_name": "lunarclient.apollo.cooldown.v1.RemoveCooldownMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetCooldownsMessage",
          "full_name": "lunarclient.apollo.cooldown.v1.ResetCooldownsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "CooldownStyle",
          "full_name": "lunarclient.apollo.cooldown.v1.CooldownStyle",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "circle_start_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "circle_end_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "circle_edge_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "text_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "cosmetic",
      "package": "lunarclient.apollo.cosmetic.v1",
      "messages": [
        {
          "name": "EquipNpcCosmeticsMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.EquipNpcCosmeticsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "npc_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "cosmetics",
              "type": "Cosmetic",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 3,
              "name": "copy_local_cosmetics",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "UnequipNpcCosmeticsMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.UnequipNpcCosmeticsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "npc_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "cosmetic_ids",
              "type": "int32",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetNpcCosmeticsMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.ResetNpcCosmeticsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "npc_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Cosmetic",
          "full_name": "lunarclient.apollo.cosmetic.v1.Cosmetic",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "hat_options",
              "type": "HatOptions",
              "repeated": false,
              "optional": false,
              "oneof": "options",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "cloak_options",
              "type": "CloakOptions",
              "repeated": false,
              "optional": false,
              "oneof": "options",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 4,
              "name": "pet_options",
              "type": "PetOptions",
              "repeated": false,
              "optional": false,
              "oneof": "options",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 5,
              "name": "body_options",
              "type": "BodyOptions",
              "repeated": false,
              "optional": false,
              "oneof": "options",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": [
            "options"
          ]
        },
        {
          "name": "HatOptions",
          "full_name": "lunarclient.apollo.cosmetic.v1.HatOptions",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "show_over_helmet",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 2,
              "name": "show_over_skin_layer",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 3,
              "name": "height_offset",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "CloakOptions",
          "full_name": "lunarclient.apollo.cosmetic.v1.CloakOptions",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "use_cloth_physics",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PetOptions",
          "full_name": "lunarclient.apollo.cosmetic.v1.PetOptions",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "flip_shoulder",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "BodyOptions",
          "full_name": "lunarclient.apollo.cosmetic.v1.BodyOptions",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "show_over_chestplate",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 2,
              "name": "show_over_leggings",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 3,
              "name": "show_over_boots",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "StartNpcEmoteMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.StartNpcEmoteMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "npc_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "emote",
              "type": "Emote",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "StopNpcEmoteMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.StopNpcEmoteMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "npc_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetNpcEmotesMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.ResetNpcEmotesMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Emote",
          "full_name": "lunarclient.apollo.cosmetic.v1.Emote",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "metadata",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DisplaySprayMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.DisplaySprayMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "spray_id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.BlockLocation",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "facing",
              "type": "lunarclient.apollo.packetenrichment.v1.Direction",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "rotation",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 5,
              "name": "duration",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveSprayMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.RemoveSprayMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "spray_id",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.BlockLocation",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetSpraysMessage",
          "full_name": "lunarclient.apollo.cosmetic.v1.ResetSpraysMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "entity",
      "package": "lunarclient.apollo.entity.v1",
      "messages": [
        {
          "name": "OverrideRainbowSheepMessage",
          "full_name": "lunarclient.apollo.entity.v1.OverrideRainbowSheepMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "entity_ids",
              "type": "lunarclient.apollo.common.v1.EntityId",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetRainbowSheepMessage",
          "full_name": "lunarclient.apollo.entity.v1.ResetRainbowSheepMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "entity_ids",
              "type": "lunarclient.apollo.common.v1.EntityId",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "FlipEntityMessage",
          "full_name": "lunarclient.apollo.entity.v1.FlipEntityMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "entity_ids",
              "type": "lunarclient.apollo.common.v1.EntityId",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetFlipedEntityMessage",
          "full_name": "lunarclient.apollo.entity.v1.ResetFlipedEntityMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "entity_ids",
              "type": "lunarclient.apollo.common.v1.EntityId",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "evnt",
      "package": "lunarclient.apollo.evnt.v1",
      "messages": [
        {
          "name": "CharacterAbilityMessage",
          "full_name": "lunarclient.apollo.evnt.v1.CharacterAbilityMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "character_type",
              "type": "lunarclient.apollo.evnt.v1.CharacterType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "abilities_adventure",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OverrideCharacterCosmeticMessage",
          "full_name": "lunarclient.apollo.evnt.v1.OverrideCharacterCosmeticMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "character_type",
              "type": "lunarclient.apollo.evnt.v1.CharacterType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "suit_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OverrideCharacterAbilityMessage",
          "full_name": "lunarclient.apollo.evnt.v1.OverrideCharacterAbilityMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "abilities",
              "type": "CharacterAbilityMessage",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OverrideCharacterMessage",
          "full_name": "lunarclient.apollo.evnt.v1.OverrideCharacterMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "character_type",
              "type": "lunarclient.apollo.evnt.v1.CharacterType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "equipped",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "suit_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OverrideCosmeticResourcesMessage",
          "full_name": "lunarclient.apollo.evnt.v1.OverrideCosmeticResourcesMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "character_type",
              "type": "lunarclient.apollo.evnt.v1.CharacterType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "model_path",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 4,
              "name": "animation_path",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 5,
              "name": "texture_path",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "UpdateCosmeticsMessage",
          "full_name": "lunarclient.apollo.evnt.v1.UpdateCosmeticsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "model_locations",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 2,
              "name": "animation_locations",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OverrideCharacterSuitResourcesMessage",
          "full_name": "lunarclient.apollo.evnt.v1.OverrideCharacterSuitResourcesMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "character_type",
              "type": "lunarclient.apollo.evnt.v1.CharacterType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "suit_names",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EventPlayerStatusMessage",
          "full_name": "lunarclient.apollo.evnt.v1.EventPlayerStatusMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 3,
              "name": "ultimate_percentage",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 4,
              "name": "respawn_at",
              "type": "int64",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EventStatusOverviewMessage",
          "full_name": "lunarclient.apollo.evnt.v1.EventStatusOverviewMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "team_one_status",
              "type": "EventPlayerStatusMessage",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 2,
              "name": "team_two_status",
              "type": "EventPlayerStatusMessage",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EventTeamStatusMessage",
          "full_name": "lunarclient.apollo.evnt.v1.EventTeamStatusMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "top_wither_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 2,
              "name": "top_crystal_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 3,
              "name": "middle_wither_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 4,
              "name": "middle_crystal_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 5,
              "name": "bottom_wither_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 6,
              "name": "bottom_crystal_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 7,
              "name": "dragon_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EventGameOverviewMessage",
          "full_name": "lunarclient.apollo.evnt.v1.EventGameOverviewMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "team_one_status",
              "type": "EventTeamStatusMessage",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "team_two_status",
              "type": "EventTeamStatusMessage",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "tier_three_health",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 4,
              "name": "game_start_time",
              "type": "int64",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 5,
              "name": "wither_shields",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "lock_game_time",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 7,
              "name": "mid_respawn_time",
              "type": "int64",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EventPlayerMessage",
          "full_name": "lunarclient.apollo.evnt.v1.EventPlayerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "player_name_adventure",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "character_type",
              "type": "lunarclient.apollo.evnt.v1.CharacterType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "team_one",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EventOverviewMessage",
          "full_name": "lunarclient.apollo.evnt.v1.EventOverviewMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "players",
              "type": "EventPlayerMessage",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OpenGuiMessage",
          "full_name": "lunarclient.apollo.evnt.v1.OpenGuiMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "gui_type",
              "type": "GuiType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "CloseGuiMessage",
          "full_name": "lunarclient.apollo.evnt.v1.CloseGuiMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "gui_type",
              "type": "GuiType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OverrideHeartTextureMessage",
          "full_name": "lunarclient.apollo.evnt.v1.OverrideHeartTextureMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "location_x",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 2,
              "name": "hardcore",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetHeartTextureMessage",
          "full_name": "lunarclient.apollo.evnt.v1.ResetHeartTextureMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "glow",
      "package": "lunarclient.apollo.glow.v1",
      "messages": [
        {
          "name": "OverrideGlowEffectMessage",
          "full_name": "lunarclient.apollo.glow.v1.OverrideGlowEffectMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetGlowEffectMessage",
          "full_name": "lunarclient.apollo.glow.v1.ResetGlowEffectMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetGlowEffectsMessage",
          "full_name": "lunarclient.apollo.glow.v1.ResetGlowEffectsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "heightlimit",
      "package": "lunarclient.apollo.heightlimit.v1",
      "messages": [
        {
          "name": "OverrideHeightLimitMessage",
          "full_name": "lunarclient.apollo.heightlimit.v1.OverrideHeightLimitMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "world",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "limit",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 3,
              "name": "display_name_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveHeightLimitMessage",
          "full_name": "lunarclient.apollo.heightlimit.v1.RemoveHeightLimitMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "world",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetHeightLimitsMessage",
          "full_name": "lunarclient.apollo.heightlimit.v1.ResetHeightLimitsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "hologram",
      "package": "lunarclient.apollo.hologram.v1",
      "messages": [
        {
          "name": "DisplayHologramMessage",
          "full_name": "lunarclient.apollo.hologram.v1.DisplayHologramMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "lines",
              "type": "lunarclient.apollo.common.v1.Component",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 4,
              "name": "show_through_walls",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "show_shadow",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "show_background",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 7,
              "name": "adventure_json_lines",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveHologramMessage",
          "full_name": "lunarclient.apollo.hologram.v1.RemoveHologramMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetHologramsMessage",
          "full_name": "lunarclient.apollo.hologram.v1.ResetHologramsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "hud",
      "package": "lunarclient.apollo.hud.v1",
      "messages": [
        {
          "name": "HudPosition",
          "full_name": "lunarclient.apollo.hud.v1.HudPosition",
          "status": "missing",
          "direction": "embedded",
          "fields": [
            {
              "number": 1,
              "name": "x",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 2,
              "name": "y",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "inventory",
      "package": "lunarclient.apollo.inventory.v1",
      "messages": [
        {
          "name": "InventoryButton",
          "full_name": "lunarclient.apollo.inventory.v1.InventoryButton",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "button",
              "type": "lunarclient.apollo.button.v1.Button",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "inventory_type",
              "type": "InventoryType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "box",
              "type": "InventoryButtonBox",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DisplayInventoryButtonsMessage",
          "full_name": "lunarclient.apollo.inventory.v1.DisplayInventoryButtonsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "inventory_buttons",
              "type": "InventoryButton",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveInventoryButtonMessage",
          "full_name": "lunarclient.apollo.inventory.v1.RemoveInventoryButtonMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetInventoryButtonsMessage",
          "full_name": "lunarclient.apollo.inventory.v1.ResetInventoryButtonsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "UpdateInventoryButtonMessage",
          "full_name": "lunarclient.apollo.inventory.v1.UpdateInventoryButtonMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "update",
              "type": "lunarclient.apollo.button.v1.ButtonUpdate",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "limb",
      "package": "lunarclient.apollo.limb.v1",
      "messages": [
        {
          "name": "HideArmorPiecesMessage",
          "full_name": "lunarclient.apollo.limb.v1.HideArmorPiecesMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "armor_pieces",
              "type": "ArmorPiece",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetArmorPiecesMessage",
          "full_name": "lunarclient.apollo.limb.v1.ResetArmorPiecesMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "armor_pieces",
              "type": "ArmorPiece",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "HideBodyPartMessage",
          "full_name": "lunarclient.apollo.limb.v1.HideBodyPartMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "body_parts",
              "type": "BodyPart",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetBodyPartMessage",
          "full_name": "lunarclient.apollo.limb.v1.ResetBodyPartMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "body_parts",
              "type": "BodyPart",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "marker",
      "package": "lunarclient.apollo.marker.v1",
      "messages": [
        {
          "name": "DisplayMarkerMessage",
          "full_name": "lunarclient.apollo.marker.v1.DisplayMarkerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "owner_id",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "owner_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 5,
              "name": "flag",
              "type": "MarkerFlag",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 6,
              "name": "target",
              "type": "MarkerTarget",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 7,
              "name": "duration",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 8,
              "name": "in_game_notification",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 9,
              "name": "chat_notify",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 10,
              "name": "middle_click_remove",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 11,
              "name": "style",
              "type": "MarkerStyle",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveMarkerMessage",
          "full_name": "lunarclient.apollo.marker.v1.RemoveMarkerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetMarkersMessage",
          "full_name": "lunarclient.apollo.marker.v1.ResetMarkersMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "MarkerFlag",
          "full_name": "lunarclient.apollo.marker.v1.MarkerFlag",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "normal",
              "type": "NormalMarker",
              "repeated": false,
              "optional": false,
              "oneof": "flag",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "danger",
              "type": "DangerMarker",
              "repeated": false,
              "optional": false,
              "oneof": "flag",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "info",
              "type": "InfoMarker",
              "repeated": false,
              "optional": false,
              "oneof": "flag",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 4,
              "name": "interest",
              "type": "InterestMarker",
              "repeated": false,
              "optional": false,
              "oneof": "flag",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": [
            "flag"
          ]
        },
        {
          "name": "NormalMarker",
          "full_name": "lunarclient.apollo.marker.v1.NormalMarker",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DangerMarker",
          "full_name": "lunarclient.apollo.marker.v1.DangerMarker",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "InfoMarker",
          "full_name": "lunarclient.apollo.marker.v1.InfoMarker",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "InterestMarker",
          "full_name": "lunarclient.apollo.marker.v1.InterestMarker",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "MarkerTarget",
          "full_name": "lunarclient.apollo.marker.v1.MarkerTarget",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "item",
              "type": "ItemTarget",
              "repeated": false,
              "optional": false,
              "oneof": "target",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "block",
              "type": "BlockTarget",
              "repeated": false,
              "optional": false,
              "oneof": "target",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "entity",
              "type": "EntityTarget",
              "repeated": false,
              "optional": false,
              "oneof": "target",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 4,
              "name": "player",
              "type": "PlayerTarget",
              "repeated": false,
              "optional": false,
              "oneof": "target",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": [
            "target"
          ]
        },
        {
          "name": "ItemTarget",
          "full_name": "lunarclient.apollo.marker.v1.ItemTarget",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "item_stack",
              "type": "lunarclient.apollo.common.v1.ItemStackIcon",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "BlockTarget",
          "full_name": "lunarclient.apollo.marker.v1.BlockTarget",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "item_stack",
              "type": "lunarclient.apollo.common.v1.ItemStackIcon",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EntityTarget",
          "full_name": "lunarclient.apollo.marker.v1.EntityTarget",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "entity_type",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerTarget",
          "full_name": "lunarclient.apollo.marker.v1.PlayerTarget",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "MarkerStyle",
          "full_name": "lunarclient.apollo.marker.v1.MarkerStyle",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "scale",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 2,
              "name": "animate_marker_on_hover",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 3,
              "name": "compact_mode",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 4,
              "name": "text_shadow",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "owner_suffix",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 6,
              "name": "owner_display",
              "type": "MarkerOwnerDisplay",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 7,
              "name": "show_owner",
              "type": "MarkerDisplayCondition",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 8,
              "name": "show_coordinates",
              "type": "MarkerDisplayCondition",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 9,
              "name": "show_distance",
              "type": "MarkerDisplayCondition",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 10,
              "name": "show_description",
              "type": "MarkerDisplayCondition",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 11,
              "name": "description_display",
              "type": "MarkerDescriptionDisplay",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "modsetting",
      "package": "lunarclient.apollo.modsetting.v1",
      "messages": [
        {
          "name": "InstalledModsRequest",
          "full_name": "lunarclient.apollo.modsetting.v1.InstalledModsRequest",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "InstalledModsResponse",
          "full_name": "lunarclient.apollo.modsetting.v1.InstalledModsResponse",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            },
            {
              "number": 2,
              "name": "page",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 3,
              "name": "total_pages",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 4,
              "name": "mod_groups",
              "type": "ModGroup",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ModStatusRequest",
          "full_name": "lunarclient.apollo.modsetting.v1.ModStatusRequest",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ModStatusResponse",
          "full_name": "lunarclient.apollo.modsetting.v1.ModStatusResponse",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            },
            {
              "number": 2,
              "name": "page",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 3,
              "name": "total_pages",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 4,
              "name": "mod_options",
              "type": "ModOptionStatus",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ModOptionStatus",
          "full_name": "lunarclient.apollo.modsetting.v1.ModOptionStatus",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "key",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "value",
              "type": "google.protobuf.Value",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ModGroup",
          "full_name": "lunarclient.apollo.modsetting.v1.ModGroup",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "type",
              "type": "Type",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "mods",
              "type": "Mod",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [
            {
              "name": "Type",
              "values": [
                {
                  "name": "TYPE_UNSPECIFIED",
                  "number": 0
                },
                {
                  "name": "TYPE_FABRIC_INTERNAL",
                  "number": 1
                },
                {
                  "name": "TYPE_FABRIC_EXTERNAL",
                  "number": 2
                },
                {
                  "name": "TYPE_FORGE_INTERNAL",
                  "number": 3
                },
                {
                  "name": "TYPE_FORGE_EXTERNAL",
                  "number": 4
                }
              ]
            }
          ],
          "oneofs": []
        },
        {
          "name": "Mod",
          "full_name": "lunarclient.apollo.modsetting.v1.Mod",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "version",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "nametag",
      "package": "lunarclient.apollo.nametag.v1",
      "messages": [
        {
          "name": "OverrideNametagMessage",
          "full_name": "lunarclient.apollo.nametag.v1.OverrideNametagMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "lines",
              "type": "lunarclient.apollo.common.v1.Component",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 3,
              "name": "adventure_json_lines",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 4,
              "name": "visibility_override",
              "type": "NametagVisibilityOverride",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetNametagMessage",
          "full_name": "lunarclient.apollo.nametag.v1.ResetNametagMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetNametagsMessage",
          "full_name": "lunarclient.apollo.nametag.v1.ResetNametagsMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "nickhider",
      "package": "lunarclient.apollo.nickhider.v1",
      "messages": [
        {
          "name": "OverrideNickHiderMessage",
          "full_name": "lunarclient.apollo.nickhider.v1.OverrideNickHiderMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "nick",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetNickHiderMessage",
          "full_name": "lunarclient.apollo.nickhider.v1.ResetNickHiderMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "notification",
      "package": "lunarclient.apollo.notification.v1",
      "messages": [
        {
          "name": "DisplayNotificationMessage",
          "full_name": "lunarclient.apollo.notification.v1.DisplayNotificationMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "title",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "description",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "resource_location",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 4,
              "name": "display_time",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 5,
              "name": "title_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 6,
              "name": "description_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 7,
              "name": "icon",
              "type": "lunarclient.apollo.common.v1.Icon",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetNotificationsMessage",
          "full_name": "lunarclient.apollo.notification.v1.ResetNotificationsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "packetenrichment",
      "package": "lunarclient.apollo.packetenrichment.v1",
      "messages": [
        {
          "name": "PlayerChatOpenMessage",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerChatOpenMessage",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "player_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "packet_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerChatCloseMessage",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerChatCloseMessage",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "player_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "packet_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerInventoryOpenMessage",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerInventoryOpenMessage",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "player_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "packet_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerInventoryCloseMessage",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerInventoryCloseMessage",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "player_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "packet_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerAttackMessage",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerAttackMessage",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "packet_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "target_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "attacker_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "distance",
              "type": "double",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 1,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PacketInfo",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
          "status": "missing",
          "direction": "embedded",
          "fields": [
            {
              "number": 1,
              "name": "instantiation_time",
              "type": "google.protobuf.Timestamp",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerInfo",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.PlayerLocation",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "sneaking",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 4,
              "name": "sprinting",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "jumping",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "forward_speed",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 7,
              "name": "strafe_speed",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RayTraceResult",
          "full_name": "lunarclient.apollo.packetenrichment.v1.RayTraceResult",
          "status": "missing",
          "direction": "embedded",
          "fields": [
            {
              "number": 1,
              "name": "block",
              "type": "BlockHit",
              "repeated": false,
              "optional": false,
              "oneof": "hit",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "entity",
              "type": "EntityHit",
              "repeated": false,
              "optional": false,
              "oneof": "hit",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "miss",
              "type": "Miss",
              "repeated": false,
              "optional": false,
              "oneof": "hit",
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": [
            "hit"
          ]
        },
        {
          "name": "BlockHit",
          "full_name": "lunarclient.apollo.packetenrichment.v1.BlockHit",
          "status": "missing",
          "direction": "embedded",
          "fields": [
            {
              "number": 1,
              "name": "hit_location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "block_location",
              "type": "lunarclient.apollo.common.v1.BlockLocation",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "direction",
              "type": "Direction",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "EntityHit",
          "full_name": "lunarclient.apollo.packetenrichment.v1.EntityHit",
          "status": "missing",
          "direction": "embedded",
          "fields": [
            {
              "number": 1,
              "name": "hit_location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "entity_id",
              "type": "lunarclient.apollo.common.v1.EntityId",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "Miss",
          "full_name": "lunarclient.apollo.packetenrichment.v1.Miss",
          "status": "missing",
          "direction": "embedded",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerUseItemMessage",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerUseItemMessage",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "packet_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "player_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "main_hand",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PlayerUseItemBucketMessage",
          "full_name": "lunarclient.apollo.packetenrichment.v1.PlayerUseItemBucketMessage",
          "status": "missing",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "packet_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PacketInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "player_info",
              "type": "lunarclient.apollo.packetenrichment.v1.PlayerInfo",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "ray_trace_result",
              "type": "lunarclient.apollo.packetenrichment.v1.RayTraceResult",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "paynow",
      "package": "lunarclient.apollo.paynow.v1",
      "messages": [
        {
          "name": "OpenPayNowEmbeddedCheckoutMessage",
          "full_name": "lunarclient.apollo.paynow.v1.OpenPayNowEmbeddedCheckoutMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "checkout_token",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "pingmarker",
      "package": "lunarclient.apollo.pingmarker.v1",
      "messages": [
        {
          "name": "SetPingMarkerTypeMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.SetPingMarkerTypeMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "icon",
              "type": "lunarclient.apollo.common.v1.Icon",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "SetPingMarkerTypesMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.SetPingMarkerTypesMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "types",
              "type": "SetPingMarkerTypeMessage",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemovePingMarkerTypeMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.RemovePingMarkerTypeMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetPingMarkerTypesMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.ResetPingMarkerTypesMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RequestPlayerPingMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.RequestPlayerPingMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "type",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "source_location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "target_location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DisplayPlayerPingMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.DisplayPlayerPingMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "type",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 5,
              "name": "icon",
              "type": "lunarclient.apollo.common.v1.Icon",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 6,
              "name": "sound",
              "type": "lunarclient.apollo.common.v1.Sound",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 7,
              "name": "duration",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 8,
              "name": "focus",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemovePlayerPingMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.RemovePlayerPingMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetPlayerPingMessage",
          "full_name": "lunarclient.apollo.pingmarker.v1.ResetPlayerPingMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "player",
      "package": "lunarclient.apollo.player.v1",
      "messages": [
        {
          "name": "ModMessage",
          "full_name": "lunarclient.apollo.player.v1.ModMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "version",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 4,
              "name": "type",
              "type": "Type",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [
            {
              "name": "Type",
              "values": [
                {
                  "name": "TYPE_UNSPECIFIED",
                  "number": 0
                },
                {
                  "name": "TYPE_FABRIC_INTERNAL",
                  "number": 1
                },
                {
                  "name": "TYPE_FABRIC_EXTERNAL",
                  "number": 2
                },
                {
                  "name": "TYPE_FORGE_INTERNAL",
                  "number": 3
                },
                {
                  "name": "TYPE_FORGE_EXTERNAL",
                  "number": 4
                }
              ]
            }
          ],
          "oneofs": []
        },
        {
          "name": "PlayerHandshakeMessage",
          "full_name": "lunarclient.apollo.player.v1.PlayerHandshakeMessage",
          "status": "implemented",
          "direction": "C->S",
          "fields": [
            {
              "number": 1,
              "name": "minecraft_version",
              "type": "lunarclient.apollo.common.v1.MinecraftVersion",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "lunar_client_version",
              "type": "lunarclient.apollo.common.v1.LunarClientVersion",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "installed_mods",
              "type": "ModMessage",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 4,
              "name": "embedded_checkout_support",
              "type": "EmbeddedCheckoutSupport",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 5,
              "name": "mod_status",
              "type": "map<string, google.protobuf.Value>",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "{}"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "UpdatePlayerWorldMessage",
          "full_name": "lunarclient.apollo.player.v1.UpdatePlayerWorldMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "world",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "richpresence",
      "package": "lunarclient.apollo.richpresence.v1",
      "messages": [
        {
          "name": "OverrideServerRichPresenceMessage",
          "full_name": "lunarclient.apollo.richpresence.v1.OverrideServerRichPresenceMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "game_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "game_variant_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "game_state",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 4,
              "name": "player_state",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 5,
              "name": "map_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 6,
              "name": "sub_server",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 7,
              "name": "team_current_size",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            },
            {
              "number": 8,
              "name": "team_max_size",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetServerRichPresenceMessage",
          "full_name": "lunarclient.apollo.richpresence.v1.ResetServerRichPresenceMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "serverlink",
      "package": "lunarclient.apollo.serverlink.v1",
      "messages": [
        {
          "name": "OverrideServerLinkResourceMessage",
          "full_name": "lunarclient.apollo.serverlink.v1.OverrideServerLinkResourceMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "icon",
              "type": "lunarclient.apollo.common.v1.ResourceLocationIcon",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetServerLinkResourceMessage",
          "full_name": "lunarclient.apollo.serverlink.v1.ResetServerLinkResourceMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "AddServerLinkMessage",
          "full_name": "lunarclient.apollo.serverlink.v1.AddServerLinkMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "server_links",
              "type": "ServerLink",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveServerLinkMessage",
          "full_name": "lunarclient.apollo.serverlink.v1.RemoveServerLinkMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "server_link_ids",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetServerLinksMessage",
          "full_name": "lunarclient.apollo.serverlink.v1.ResetServerLinksMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ServerLink",
          "full_name": "lunarclient.apollo.serverlink.v1.ServerLink",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "display_name_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "url",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "staffmod",
      "package": "lunarclient.apollo.staffmod.v1",
      "messages": [
        {
          "name": "EnableStaffModsMessage",
          "full_name": "lunarclient.apollo.staffmod.v1.EnableStaffModsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "staff_mods",
              "type": "StaffMod",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            },
            {
              "number": 2,
              "name": "enabled_by_default",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "DisableStaffModsMessage",
          "full_name": "lunarclient.apollo.staffmod.v1.DisableStaffModsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "staff_mods",
              "type": "StaffMod",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "stopwatch",
      "package": "lunarclient.apollo.stopwatch.v1",
      "messages": [
        {
          "name": "AddStopwatchMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.AddStopwatchMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "reset_on_start",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 4,
              "name": "prevent_modification",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "hide_when_stopped",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "display_format",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 7,
              "name": "text_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 8,
              "name": "hud_position",
              "type": "lunarclient.apollo.hud.v1.HudPosition",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveStopwatchMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.RemoveStopwatchMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "StartStopwatchMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.StartStopwatchMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "StopStopwatchMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.StopStopwatchMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetStopwatchMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.ResetStopwatchMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetStopwatchesMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.ResetStopwatchesMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "AddTimerMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.AddTimerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 3,
              "name": "duration",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 4,
              "name": "loop",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "prevent_modification",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "in_game_notification",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 7,
              "name": "hide_when_stopped",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 8,
              "name": "display_format",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 9,
              "name": "title_text_adventure_json_lines",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 10,
              "name": "text_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 11,
              "name": "hud_position",
              "type": "lunarclient.apollo.hud.v1.HudPosition",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveTimerMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.RemoveTimerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "StartTimerMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.StartTimerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "StopTimerMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.StopTimerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetTimerMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.ResetTimerMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "id",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetTimersMessage",
          "full_name": "lunarclient.apollo.stopwatch.v1.ResetTimersMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "team",
      "package": "lunarclient.apollo.team.v1",
      "messages": [
        {
          "name": "TeamMember",
          "full_name": "lunarclient.apollo.team.v1.TeamMember",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "player_display_name",
              "type": "lunarclient.apollo.common.v1.Component",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.Location",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "marker_color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 5,
              "name": "adventure_json_player_name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "UpdateTeamMembersMessage",
          "full_name": "lunarclient.apollo.team.v1.UpdateTeamMembersMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "members",
              "type": "TeamMember",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetTeamMembersMessage",
          "full_name": "lunarclient.apollo.team.v1.ResetTeamMembersMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "tebex",
      "package": "lunarclient.apollo.tebex.v1",
      "messages": [
        {
          "name": "OpenTebexEmbeddedCheckoutMessage",
          "full_name": "lunarclient.apollo.tebex.v1.OpenTebexEmbeddedCheckoutMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "basket_ident",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "locale",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "title",
      "package": "lunarclient.apollo.title.v1",
      "messages": [
        {
          "name": "DisplayTitleMessage",
          "full_name": "lunarclient.apollo.title.v1.DisplayTitleMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "title_type",
              "type": "TitleType",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 2,
              "name": "message",
              "type": "lunarclient.apollo.common.v1.Component",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": true,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "scale",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 4,
              "name": "fade_in_time",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 5,
              "name": "display_time",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 6,
              "name": "fade_out_time",
              "type": "google.protobuf.Duration",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset"
            },
            {
              "number": 7,
              "name": "adventure_json_message",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 8,
              "name": "interpolation_scale",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 9,
              "name": "interpolation_rate",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetTitlesMessage",
          "full_name": "lunarclient.apollo.title.v1.ResetTitlesMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "tntcountdown",
      "package": "lunarclient.apollo.tntcountdown.v1",
      "messages": [
        {
          "name": "SetTntCountdownMessage",
          "full_name": "lunarclient.apollo.tntcountdown.v1.SetTntCountdownMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "entity_id",
              "type": "lunarclient.apollo.common.v1.EntityId",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "duration_ticks",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "totemcounter",
      "package": "lunarclient.apollo.totemcounter.v1",
      "messages": [
        {
          "name": "TotemCounter",
          "full_name": "lunarclient.apollo.totemcounter.v1.TotemCounter",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuid",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 2,
              "name": "pops",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "OverrideTotemCountersMessage",
          "full_name": "lunarclient.apollo.totemcounter.v1.OverrideTotemCountersMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "totem_counters",
              "type": "TotemCounter",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetTotemCounterMessage",
          "full_name": "lunarclient.apollo.totemcounter.v1.ResetTotemCounterMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "player_uuids",
              "type": "lunarclient.apollo.common.v1.Uuid",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetTotemCountersMessage",
          "full_name": "lunarclient.apollo.totemcounter.v1.ResetTotemCountersMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "transfer",
      "package": "lunarclient.apollo.transfer.v1",
      "messages": [
        {
          "name": "PingData",
          "full_name": "lunarclient.apollo.transfer.v1.PingData",
          "status": "missing",
          "direction": "embedded",
          "fields": [
            {
              "number": 1,
              "name": "server_ip",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "status",
              "type": "Status",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            },
            {
              "number": 3,
              "name": "ping",
              "type": "int32",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "0"
            }
          ],
          "enums": [
            {
              "name": "Status",
              "values": [
                {
                  "name": "STATUS_UNSPECIFIED",
                  "number": 0
                },
                {
                  "name": "STATUS_SUCCESS",
                  "number": 1
                },
                {
                  "name": "STATUS_TIMED_OUT",
                  "number": 2
                }
              ]
            }
          ],
          "oneofs": []
        },
        {
          "name": "PingRequest",
          "full_name": "lunarclient.apollo.transfer.v1.PingRequest",
          "status": "missing",
          "direction": "S->C (request)",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            },
            {
              "number": 2,
              "name": "server_ips",
              "type": "string",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "PingResponse",
          "full_name": "lunarclient.apollo.transfer.v1.PingResponse",
          "status": "missing",
          "direction": "C->S (response)",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            },
            {
              "number": 2,
              "name": "ping_data",
              "type": "PingData",
              "repeated": true,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "[]"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "TransferRequest",
          "full_name": "lunarclient.apollo.transfer.v1.TransferRequest",
          "status": "missing",
          "direction": "S->C (request)",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            },
            {
              "number": 2,
              "name": "server_ip",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "TransferResponse",
          "full_name": "lunarclient.apollo.transfer.v1.TransferResponse",
          "status": "missing",
          "direction": "C->S (response)",
          "fields": [
            {
              "number": 1,
              "name": "request_id",
              "type": "bytes",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "empty"
            },
            {
              "number": 2,
              "name": "status",
              "type": "Status",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [
            {
              "name": "Status",
              "values": [
                {
                  "name": "STATUS_UNSPECIFIED",
                  "number": 0
                },
                {
                  "name": "STATUS_ACCEPTED",
                  "number": 1
                },
                {
                  "name": "STATUS_REJECTED",
                  "number": 2
                }
              ]
            }
          ],
          "oneofs": []
        }
      ]
    },
    {
      "module": "vignette",
      "package": "lunarclient.apollo.vignette.v1",
      "messages": [
        {
          "name": "DisplayVignetteMessage",
          "full_name": "lunarclient.apollo.vignette.v1.DisplayVignetteMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "resource_location",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "opacity",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetVignetteMessage",
          "full_name": "lunarclient.apollo.vignette.v1.ResetVignetteMessage",
          "status": "missing",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        }
      ]
    },
    {
      "module": "waypoint",
      "package": "lunarclient.apollo.waypoint.v1",
      "messages": [
        {
          "name": "DisplayWaypointMessage",
          "full_name": "lunarclient.apollo.waypoint.v1.DisplayWaypointMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            },
            {
              "number": 2,
              "name": "location",
              "type": "lunarclient.apollo.common.v1.BlockLocation",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 3,
              "name": "color",
              "type": "lunarclient.apollo.common.v1.Color",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "unset (None)"
            },
            {
              "number": 4,
              "name": "prevent_removal",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 5,
              "name": "hidden",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 6,
              "name": "show_beam",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 7,
              "name": "highlight_block",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 8,
              "name": "highlight_block_line_width",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 9,
              "name": "style",
              "type": "WaypointTextStyle",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "0 (first enum value)"
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ShowWaypointMessage",
          "full_name": "lunarclient.apollo.waypoint.v1.ShowWaypointMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "HideWaypointMessage",
          "full_name": "lunarclient.apollo.waypoint.v1.HideWaypointMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "RemoveWaypointMessage",
          "full_name": "lunarclient.apollo.waypoint.v1.RemoveWaypointMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "name",
              "type": "string",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 2,
              "default": "\"\""
            }
          ],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "ResetWaypointsMessage",
          "full_name": "lunarclient.apollo.waypoint.v1.ResetWaypointsMessage",
          "status": "implemented",
          "direction": "S->C",
          "fields": [],
          "enums": [],
          "oneofs": []
        },
        {
          "name": "WaypointTextStyle",
          "full_name": "lunarclient.apollo.waypoint.v1.WaypointTextStyle",
          "status": "implemented",
          "direction": "S->C",
          "fields": [
            {
              "number": 1,
              "name": "show_text",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 2,
              "name": "only_show_text_when_looking_near",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 3,
              "name": "show_icons",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 4,
              "name": "text_icon_scale",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 5,
              "name": "label_scale",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 6,
              "name": "box_padding",
              "type": "float",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 5,
              "default": "0"
            },
            {
              "number": 7,
              "name": "box_borders",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 8,
              "name": "text_shadow",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            },
            {
              "number": 9,
              "name": "show_distance",
              "type": "bool",
              "repeated": false,
              "optional": false,
              "oneof": null,
              "deprecated": false,
              "wire_type": 0,
              "default": "false"
            }
          ],
          "enums": [],
          "oneofs": []
        }
      ]
    }
  ]
}
```
