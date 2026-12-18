# Apollo 1.3.0 — Public Module Surface (data appendix for `research/09-intel-sweep.md`)

Generated 2026-12-18 from vendored repo data (`research/apollo/module-options.json`, `research/apollo/protos/lunarclient/apollo/*/v1/schema.proto`). Option keys/types/defaults are copied from Apollo `config.yml` generation data in the upstream docs/repo; verify against docs before relying on an untrusted default. No Lunar proprietary assets here — schemas and option names only.

**Modules in module-options.json:** 36. **Proto namespaces present:** beam, border, button, chat, coloredfire, common, configurable, cooldown, cosmetic, entity, evnt, glow, heightlimit, hologram, hud, inventory, limb, marker, modsetting, nametag, nickhider, notification, packetenrichment, paynow, pingmarker, player, richpresence, serverlink, staffmod, stopwatch, team, tebex, title, tntcountdown, totemcounter, transfer, vignette, waypoint.

## Module table (id → class, options)

| id | name | class | options (key: type = default) |
|---|---|---|---|
| `auto_text_hotkey` | Auto Text Hotkey | AutoTextHotkeyModule | block-text-inputs: Boolean = false; blocked-text-inputs:  = new ArrayList<>(Arrays.asList("/sellall", …; block-chat-message-text-inputs: Boolean = false |
| `beam` | Beam | BeamModule | — |
| `border` | Border | BorderModule | — |
| `chat` | Chat | ChatModule | buttons.live-broadcast: Boolean = false; buttons.send-defaults: Boolean = false; buttons.defaults:  = ChatModule.createDefaultButtons( |
| `colored_fire` | Colored Fire | ColoredFireModule | persist-colors-on-unload: Boolean = false |
| `combat` | Combat | CombatModule | disable-miss-penalty: Boolean = false; disable-block-miss-penalty: Boolean = false; allow-dig-and-use: Boolean = false |
| `cooldown` | Cooldown | CooldownModule | — |
| `cosmetic` | Cosmetic | CosmeticModule | — |
| `entity` | Entity | EntityModule | — |
| `glint` | Glint | GlintModule | — |
| `glow` | Glow | GlowModule | — |
| `height_limit` | Height Limit | HeightLimitModule | default-height-limits:  = new ArrayList<>(Collections.singletonList(… |
| `hologram` | Hologram | HologramModule | — |
| `inventory` | Inventory | InventoryModule | buttons.live-broadcast: Boolean = false; buttons.send-defaults: Boolean = false; buttons.defaults:  = InventoryModule.createDefaultButtons( |
| `limb` | Limb | LimbModule | — |
| `marker` | Marker | MarkerModule | — |
| `mod_setting` | Mod Setting | ModSettingModule | — |
| `nametag` | Nametag | NametagModule | — |
| `nick_hider` | NickHider | NickHiderModule | — |
| `notification` | Notification | NotificationModule | — |
| `packet_enrichment` | PacketEnrichment | PacketEnrichmentModule | player-attack.send-packet: Boolean = false; player-attack.fire-apollo-event: Boolean = false; player-chat-open.send-packet: Boolean = false; player-chat-open.fire-apollo-event: Boolean = false; player-chat-close.send-packet: Boolean = false; player-chat-close.fire-apollo-event: Boolean = false; player-inventory-open.send-packet: Boolean = false; player-inventory-open.fire-apollo-event: Boolean = false; player-inventory-close.send-packet: Boolean = false; player-inventory-close.fire-apollo-event: Boolean = false; player-use-item.send-packet: Boolean = false; player-use-item.fire-apollo-event: Boolean = false; player-use-item-bucket.send-packet: Boolean = false; player-use-item-bucket.fire-apollo-event: Boolean = false |
| `pay_now` | PayNow | PayNowModule | — |
| `rich_presence` | RichPresence | RichPresenceModule | — |
| `saturation` | Saturation | SaturationModule | — |
| `server_link` | Server Link | ServerLinkModule | legacy-button-placement: LegacyServerLinkPlacement = LegacyServerLinkPlacement.NEW_ROW; modern-button-placement: ModernServerLinkPlacement = ModernServerLinkPlacement.REPLACE_REPORT_B… |
| `server_rule` | Server Rule | ServerRuleModule | competitive-game: Boolean = false; competitive-commands:  = new ArrayList<>(Arrays.asList("/server", "…; disable-shaders: Boolean = false; disable-chunk-reloading: Boolean = false; disable-broadcasting: Boolean = false; anti-portal-traps: Boolean = true; override-brightness: Boolean = false; brightness: Integer = 50; override-nametag-render-distance: Boolean = false; nametag-render-distance: Integer = 64; override-max-chat-length: Boolean = false; max-chat-length: Integer = 256; crystal-optimizer: Boolean = false |
| `staff_mod` | Staff Mod | StaffModModule | — |
| `stopwatch` | Stopwatch | StopwatchModule | — |
| `team` | Team | TeamModule | — |
| `tebex` | Tebex | TebexModule | — |
| `title` | Title | TitleModule | clear-title-on-server-switch: Boolean = false |
| `tnt_countdown` | TNT Countdown | TntCountdownModule | tnt-ticks: Integer = 80; override-custom-ticks: Boolean = false |
| `totem_counter` | Totem Counter | TotemCounterModule | disable-local-tracking: Boolean = false |
| `transfer` | Transfer | TransferModule | — |
| `vignette` | Vignette | VignetteModule | — |
| `waypoint` | Waypoint | WaypointModule | default-waypoints:  = new ArrayList<>(Collections.singletonList(…; server-handles-waypoints: Boolean = false |

## Proto namespaces and top-level messages

| proto dir | top-level messages / enums |
|---|---|
| `beam` | DisplayBeaconBeamMessage, RemoveBeaconBeamMessage, ResetBeaconBeamsMessage |
| `border` | DisplayBorderMessage, RemoveBorderMessage, ResetBordersMessage |
| `button` | ButtonShape (enum), ButtonClientAction (enum), SelectChatTabAction, ButtonSize, ButtonContentPart, ButtonTooltip, ButtonContent, Button, ButtonUpdate |
| `chat` | DisplayLiveChatMessageMessage, RemoveLiveChatMessageMessage, ChatButton, DisplayChatButtonsMessage, RemoveChatButtonMessage, ResetChatButtonsMessage, UpdateChatButtonMessage, ChatTab, UpdateChatTabMessage, DisplayChatTabsMessage, RemoveChatTabMessage, ResetChatTabsMessage, ChatPopupOption, ChatPopup, DisplayChatPopupMessage, RemoveChatPopupMessage, ResetChatPopupsMessage, ChatPopupResponseMessage, Status (enum) |
| `coloredfire` | OverrideColoredFireMessage, ResetColoredFireMessage, ResetColoredFiresMessage |
| `common` | Color, Component, TextDecorator (enum), Cuboid2D, Cuboid3D, EntityId, ItemStackIcon, SimpleResourceLocationIcon, AdvancedResourceLocationIcon, ResourceLocationIcon, Icon, CustomModelData, BlockLocation, PlayerLocation, Location, TextPattern, Profile, SimpleResourceLocationSound, Sound, Uuid, MinecraftVersion, LunarClientVersion |
| `configurable` | ConfigurableSettings, OverrideConfigurableSettingsMessage |
| `cooldown` | DisplayCooldownMessage, RemoveCooldownMessage, ResetCooldownsMessage, CooldownStyle |
| `cosmetic` | EquipNpcCosmeticsMessage, UnequipNpcCosmeticsMessage, ResetNpcCosmeticsMessage, Cosmetic, HatOptions, CloakOptions, PetOptions, BodyOptions, StartNpcEmoteMessage, StopNpcEmoteMessage, ResetNpcEmotesMessage, Emote, DisplaySprayMessage, RemoveSprayMessage, ResetSpraysMessage |
| `entity` | OverrideRainbowSheepMessage, ResetRainbowSheepMessage, FlipEntityMessage, ResetFlipedEntityMessage |
| `evnt` | CharacterType (enum), CharacterAbilityMessage, OverrideCharacterCosmeticMessage, OverrideCharacterAbilityMessage, OverrideCharacterMessage, OverrideCosmeticResourcesMessage, UpdateCosmeticsMessage, OverrideCharacterSuitResourcesMessage, EventPlayerStatusMessage, EventStatusOverviewMessage, EventTeamStatusMessage, EventGameOverviewMessage, EventPlayerMessage, EventOverviewMessage, GuiType (enum), OpenGuiMessage, CloseGuiMessage, OverrideHeartTextureMessage, ResetHeartTextureMessage |
| `glow` | OverrideGlowEffectMessage, ResetGlowEffectMessage, ResetGlowEffectsMessage |
| `heightlimit` | OverrideHeightLimitMessage, RemoveHeightLimitMessage, ResetHeightLimitsMessage |
| `hologram` | DisplayHologramMessage, RemoveHologramMessage, ResetHologramsMessage |
| `hud` | HudPosition |
| `inventory` | InventoryButtonBox (enum), InventoryType (enum), InventoryButton, DisplayInventoryButtonsMessage, RemoveInventoryButtonMessage, ResetInventoryButtonsMessage, UpdateInventoryButtonMessage |
| `limb` | ArmorPiece (enum), BodyPart (enum), HideArmorPiecesMessage, ResetArmorPiecesMessage, HideBodyPartMessage, ResetBodyPartMessage |
| `marker` | DisplayMarkerMessage, RemoveMarkerMessage, ResetMarkersMessage, MarkerFlag, NormalMarker, DangerMarker, InfoMarker, InterestMarker, MarkerTarget, ItemTarget, BlockTarget, EntityTarget, PlayerTarget, MarkerStyle, MarkerDisplayCondition (enum), MarkerOwnerDisplay (enum), MarkerDescriptionDisplay (enum) |
| `modsetting` | InstalledModsRequest, InstalledModsResponse, ModStatusRequest, ModStatusResponse, ModOptionStatus, ModGroup, Type (enum), Mod |
| `nametag` | NametagVisibilityOverride (enum), OverrideNametagMessage, ResetNametagMessage, ResetNametagsMessage |
| `nickhider` | OverrideNickHiderMessage, ResetNickHiderMessage |
| `notification` | DisplayNotificationMessage, ResetNotificationsMessage |
| `packetenrichment` | PlayerChatOpenMessage, PlayerChatCloseMessage, PlayerInventoryOpenMessage, PlayerInventoryCloseMessage, PlayerAttackMessage, PacketInfo, PlayerInfo, RayTraceResult, BlockHit, EntityHit, Miss, Direction (enum), PlayerUseItemMessage, PlayerUseItemBucketMessage |
| `paynow` | OpenPayNowEmbeddedCheckoutMessage |
| `pingmarker` | SetPingMarkerTypeMessage, SetPingMarkerTypesMessage, RemovePingMarkerTypeMessage, ResetPingMarkerTypesMessage, RequestPlayerPingMessage, DisplayPlayerPingMessage, RemovePlayerPingMessage, ResetPlayerPingMessage |
| `player` | ModMessage, Type (enum), EmbeddedCheckoutSupport (enum), PlayerHandshakeMessage, UpdatePlayerWorldMessage |
| `richpresence` | OverrideServerRichPresenceMessage, ResetServerRichPresenceMessage |
| `serverlink` | OverrideServerLinkResourceMessage, ResetServerLinkResourceMessage, AddServerLinkMessage, RemoveServerLinkMessage, ResetServerLinksMessage, ServerLink |
| `staffmod` | StaffMod (enum), EnableStaffModsMessage, DisableStaffModsMessage |
| `stopwatch` | AddStopwatchMessage, RemoveStopwatchMessage, StartStopwatchMessage, StopStopwatchMessage, ResetStopwatchMessage, ResetStopwatchesMessage, AddTimerMessage, RemoveTimerMessage, StartTimerMessage, StopTimerMessage, ResetTimerMessage, ResetTimersMessage |
| `team` | TeamMember, UpdateTeamMembersMessage, ResetTeamMembersMessage |
| `tebex` | OpenTebexEmbeddedCheckoutMessage |
| `title` | TitleType (enum), DisplayTitleMessage, ResetTitlesMessage |
| `tntcountdown` | SetTntCountdownMessage |
| `totemcounter` | TotemCounter, OverrideTotemCountersMessage, ResetTotemCounterMessage, ResetTotemCountersMessage |
| `transfer` | PingData, Status (enum), PingRequest, PingResponse, TransferRequest, TransferResponse |
| `vignette` | DisplayVignetteMessage, ResetVignetteMessage |
| `waypoint` | DisplayWaypointMessage, ShowWaypointMessage, HideWaypointMessage, RemoveWaypointMessage, ResetWaypointsMessage, WaypointTextStyle |

## Notes

- Wire channels: ``lunar:apollo`` (protobuf `Any`), ``apollo:json`` (JSON with `@type`); detection via `lunar:apollo` channel registration; both plus `lunarclient:pm` present in the 2.23.41 `lunar.jar`.
- Enabling modules and setting module options both ride on `lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage` (`ConfigurableSettings{target oneof lunar_client_mod|apollo_module, enable, properties map<string, google.protobuf.Value>}`). There is no separate `configurable` module.
- `border` is documented as supported on MC 1.7–1.12 only. `cosmetic` is a private, approval-gated module whose protos are public (`cosmetic/v1/schema.proto`). `heightlimit`, `marker`, `pingmarker` have proto dirs; confirm their module-id enable strings against live `APOLLO_MODULES` docs before shipping config.
- Per-mod client option override data: `research/apollo/mod-options-full.json`, `mod-options.docs.json`, `catalog.json` (see `research/apollo/SOURCES.md`).
