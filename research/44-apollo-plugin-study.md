# 44 — Apollo server-plugin study and local mock-server plan

Read-only research desk, 2026-12-18. Goal: derive module semantics from Lunar's public
Apollo plugin (MIT, `github.com/LunarClient/Apollo`) and design a local 1.8.9 mock server
that can exercise our client's Apollo modules without a real Lunar-enabled server.

**Tags.** `[WEB]` = `https://github.com/LunarClient/Apollo` (master, MIT), file path cited
inline, accessed 2026-12-18. `[WEB-docs]` = `https://lunarclient.dev/apollo/...`, accessed
2026-12-18. `[LOCAL]` = our tree (`research/apollo/protos/...`, `crates/ojbs-core/src/apollo*`,
`research/01`, `09`, `14`, `34`). `[INFERRED]` = my deduction, not verified on a live server.

## 1. What the plugin is

- Apollo is a **server-side** Bukkit/Folia/Minestom/Bungee/Velocity plugin; the 1.8.9 game client
  is the consumer. It registers exactly one plugin channel: `lunar:apollo`. `[WEB]`
  `common/.../ApolloManager.java` (`PLUGIN_MESSAGE_CHANNEL`), `platform/bukkit/.../ApolloBukkitPlatform.java`
  (`registerOutgoingPluginChannel` + `registerIncomingPluginChannel`).
- A Lunar player is registered when the **client sends `REGISTER lunar:apollo`** (Bukkit
  `PlayerRegisterChannelEvent`), not on `PlayerJoinEvent`. `[WEB]` `platform/bukkit/.../listener/ApolloPlayerListener.java`;
  `[WEB-docs]` developers/general ("Do not rely on the PlayerJoinEvent").
- On registration Apollo sends, in order: (1) one `OverrideConfigurableSettingsMessage` containing
  a `ConfigurableSettings` entry for **every** module (enable flag + every notify-able option),
  (2) `UpdatePlayerWorldMessage`, (3) module defaults that subscribe to registration (waypoints,
  height limits, chat/inventory default buttons when enabled). `[WEB]`
  `common/.../player/ApolloPlayerManagerImpl.java#addPlayer` → `NetworkOptions.sendOptions`;
  `platform/bukkit/.../listener/ApolloWorldListener.java`; `common/.../module/waypoint/WaypointModuleImpl.java#onPlayerRegister`.
- `config.yml` is generated from module metadata: `modules.<module-id>.enable` plus each option,
  under the `modules` node (`ConfigTarget.GENERAL_SETTINGS`). Lunar Client mod overrides go to
  `mods.yml` (`MOD_SETTINGS`). `[WEB]` `api/.../util/ConfigTarget.java`,
  `common/.../module/ApolloModuleManagerImpl.java#saveConfiguration`.
- `ConfigurableSettings.enable` is the **module's** enabled state (global), not a per-player
  toggle. `[WEB]` `common/.../network/NetworkOptions.java#module`.

## 2. Per-module table

Columns: `module` · `S→C messages` · `when sent` · `option defaults (notify-able)` · `our ApolloAnyMessage` ·
`what we draw`. Message names shortened (`Display*`/`Remove*`/`Reset*` from the module's proto package).
Unless noted, messages are API-driven: the plugin developer calls the module method; Apollo does nothing
on its own. Message sets: `[LOCAL]` vendored protos + `research/09/apollo-surface.md`, `14`, `34`;
send paths spot-checked in `[WEB]` module impls.

| module | S→C messages | when sent | defaults | our variant | draw |
|---|---|---|---|---|---|
| auto_text_hotkey | none of its own | options only; hotkey is client-side | `block-text-inputs=false`, `blocked-text-inputs=["/sellall","/msg","/pay",…]`, `block-chat-message-text-inputs=false` | `Configurable` | none |
| beam | `DisplayBeaconBeam`, `RemoveBeaconBeam`, `ResetBeaconBeams` | API | none (enable only) | `Beam` | colored beacon beam column at BlockLocation; docs say through blocks |
| border | `DisplayBorder`, `RemoveBorder`, `ResetBorders` | API | none | `Border` | translucent colored walls on Cuboid2D; shrink/expand over `duration_ticks`; entry/exit cancel; MC 1.7–1.12 only |
| chat | `DisplayLiveChatMessage`, `RemoveLiveChatMessage`, `DisplayChatButtons`, `Remove/Reset/UpdateChatButton`, tabs/popups (0.2.10) | API + button broadcast task | `buttons.live-broadcast=false`, `buttons.send-defaults=false`, `buttons.defaults=<built-ins>` | `Unsupported` | chat lines + button row; 1.8.9 client has no tabs/popups |
| colored_fire | `OverrideColoredFire`, `ResetColoredFire`, `ResetColoredFires` | API | `persist-colors-on-unload=false` | `Unsupported` | recolor a player's burning overlay |
| combat | none | options only | `disable-miss-penalty=false`, `disable-block-miss-penalty=false`, `allow-dig-and-use=false` | `Configurable` | none (combat behavior) |
| cooldown | `DisplayCooldown`, `RemoveCooldown`, `ResetCooldowns` | API | none | `Cooldown` | HUD icon + ring + seconds per CooldownStyle |
| cosmetic | NPC cosmetics/emotes, sprays | API; private module | none | `Cosmetic` | NPC hat/cloak/pet/body, emote, world spray; NPC uuid LSB must be 0 |
| entity | `OverrideRainbowSheep`, `ResetRainbowSheep`, `FlipEntity`, `ResetFlipedEntity` | API | none | `Unsupported` | rainbow wool / flipped model |
| glint | none | options only | none (color option) | `Configurable` | recolored enchant glint |
| glow | `OverrideGlowEffect`, `ResetGlowEffect`, `ResetGlowEffects` | API | none | `Unsupported` | colored outline per player uuid |
| height_limit | `OverrideHeightLimit`, `RemoveHeightLimit`, `ResetHeightLimits` | API + on-register defaults | `default-height-limits=[overworld/nether/end presets]` | `Unsupported` | HUD box + world overlay at per-world limit |
| hologram | `DisplayHologram`, `RemoveHologram`, `ResetHolograms` | API | none | `Unsupported` | multi-line billboard text at Location |
| inventory | `DisplayInventoryButtons`, `RemoveInventoryButton`, `ResetInventoryButtons`, `UpdateInventoryButton` | API | `buttons.live-broadcast=false`, `buttons.send-defaults=false`, `buttons.defaults=<built-ins>` | `Unsupported` | buttons around the inventory screen |
| limb | `HideArmorPieces`, `ResetArmorPieces`, `HideBodyPart`, `ResetBodyPart` | API | none | `Unsupported` | hide armor/body parts per uuid |
| marker | `DisplayMarker`, `RemoveMarker`, `ResetMarkers` | API | none | `Unsupported` | world billboard (icon, owner, coords, distance); 12-entry client cap |
| mod_setting | `InstalledModsRequest/Response`, `ModStatusRequest/Response` (RT) + `ConfigurableSettings` | API request; replies C→S | none | `Unsupported` | none; applies mod options |
| nametag | `OverrideNametag`, `ResetNametag`, `ResetNametags` | API | none | `Unsupported` | replaces a player's nametag lines |
| nick_hider | `OverrideNickHider`, `ResetNickHider` | API | none | `Unsupported` | rename self/others in chat, tab, nametag |
| notification | `DisplayNotification`, `ResetNotifications` | API | none | `Notification` | toast card, upper right, `display_time` |
| pay_now | `OpenPayNowEmbeddedCheckout` | API; private | none | `Unsupported` | embedded checkout surface |
| packet_enrichment | 7 C→S messages (`PlayerAttack`, chat/inventory open/close, use item, bucket) | only when `<event>.send-packet` enabled | all 14 flags `false` | `Unsupported` | none (serverbound enrichment) |
| rich_presence | `OverrideServerRichPresence`, `ResetServerRichPresence` | API | none | `Unsupported` | Discord presence only |
| saturation | none | options only | none | `Configurable` | saturation HUD / tooltips |
| server_link | `Override/ResetServerLinkResource`, `Add/Remove/ResetServerLinks` | API | `legacy-button-placement=NEW_ROW`, `modern-button-placement=REPLACE_REPORT_BUGS` | `Unsupported` | pause-menu "Server Links…" rows |
| server_rule | none | options only | `competitive-game=false`, `competitive-commands=[/server,/servers,/hub]`, `disable-shaders=false`, `disable-chunk-reloading=false`, `disable-broadcasting=false`, `anti-portal-traps=true`, `override-brightness=false`, `brightness=50`, `override-nametag-render-distance=false`, `nametag-render-distance=64`, `override-max-chat-length=false`, `max-chat-length=256`, `crystal-optimizer=false` | `Configurable` | settings effects + competitive-leave screen |
| staff_mod | `EnableStaffMods`, `DisableStaffMods` | API | none | `StaffMod` | XRAY, BHOP, NAMETAGS through walls |
| stopwatch | 6 stopwatch + 6 timer messages | API | none | `Unsupported` | HUD text lines at HudPosition |
| team | `UpdateTeamMembers`, `ResetTeamMembers` | API; examples re-send every tick | none | `Team` | team-view HUD rows, markers, direction |
| tebex | `OpenTebexEmbeddedCheckout` | API | none | `Unsupported` | embedded checkout (basket id + locale) |
| title | `DisplayTitle`, `ResetTitles` | API | `clear-title-on-server-switch=false` | `Title` | centered title/subtitle with fade timings |
| tnt_countdown | `SetTntCountdown` | API + platform TNT listener `[INFERRED]` | `tnt-ticks=80`, `override-custom-ticks=false` | `Unsupported` | fuse number above TNT |
| totem_counter | `OverrideTotemCounters`, `ResetTotemCounter`, `ResetTotemCounters` | API | `disable-local-tracking=false` | `Unsupported` | pop count on HUD, nametag, tab |
| transfer | `PingRequest/Response`, `TransferRequest/Response` (RT) | API request; replies C→S | none | `Unsupported` | transfer confirmation dialog |
| vignette | `DisplayVignette`, `ResetVignette` | API | none | `Unsupported` | fullscreen texture at `opacity` |
| waypoint | `DisplayWaypoint`, `Show/Hide/RemoveWaypoint`, `ResetWaypoints` | API + on-register defaults | `default-waypoints=[spawn]`, `server-handles-waypoints=false` | `Waypoint` | beam + block outline + styled label |

Not modules in the Bukkit plugin: `pingmarker` (protos exist, no public module, no 1.8.9 handler)
`[LOCAL]` 34; `evnt` (event-server only, not registered in `ApolloBukkitPlatform`) `[WEB]`.

## 3. Wire details the docs omit

- **Envelope.** Every `lunar:apollo` payload is a serialized `google.protobuf.Any`:
  `Any.pack(message).toByteArray()`, `type_url="type.googleapis.com/"+fqn`, body in field 2.
  No extra header, no length prefix beyond Minecraft's plugin-message framing. `[WEB]`
  `common/.../network/ApolloNetworkManager.java#sendPacket(Recipients, Message)`.
- **Protocol choice.** The plugin uses protobuf `Any` on `lunar:apollo` for **every** module.
  `apollo:json` is only the "lightweight" integration path for servers not running the plugin;
  the Bukkit plugin never registers or sends it. `[WEB]` `ApolloManager.java`,
  `ApolloBukkitPlatform.java`; `[WEB-docs]` developers/lightweight/json.
- **Batching.** None at the transport: one `Any` per plugin message. The only aggregation is the
  registration packet, where one `OverrideConfigurableSettingsMessage` carries one
  `ConfigurableSettings` per module. `[WEB]` `NetworkOptions.sendOptions`.
- **Rate limits.** None in the plugin: no throttle in `ApolloNetworkManager`, no per-player queue.
  Limits are client-side (1 MiB `Any` guard, per-module caps such as 12 markers) `[LOCAL]` 34, and
  the platform's plugin-message size limit (Bukkit: 32767 bytes) `[INFERRED]`.
- **Ordering on register.** REGISTER → `OverrideConfigurableSettingsMessage` → `UpdatePlayerWorldMessage`
  → module register defaults. Apollo's own docs only guarantee "after registration", not this exact
  order; treat it as observed source order, not a contract `[INFERRED]`.
- **`UpdatePlayerWorldMessage`.** `lunarclient.apollo.player.v1.UpdatePlayerWorldMessage { string world = 1; }`
  is S→C and is sent (a) when the Apollo player registers, with `player.getWorld().getName()`, and
  (b) on every `PlayerChangedWorldEvent`. It is the world key used by world-scoped modules (border,
  height limit, waypoint/hologram/marker locations, world-filtered rendering). A mock must send it
  before world-space display messages or the client may drop/misplace them. `[WEB]` `ApolloWorldListener.java`;
  `[LOCAL]` `research/03` §2.28.
- **Handshake.** `PlayerHandshakeMessage` is C→S (`minecraft_version`, `lunar_client_version`,
  `installed_mods`, `embedded_checkout_support`, `mod_status`). It is parsed for version/checkout
  features; player registration itself is channel-based, so the plugin can send config before the
  handshake arrives. `[WEB]` `ApolloPlayerListener.java#onApolloReceivePacket`,
  `ApolloPlayerManagerImpl#handlePlayerHandshake`; `[LOCAL]` 03 §1.2.
- **Options encoding.** Only options with `isNotify()` are sent. Values are `google.protobuf.Value`:
  enum→string name, number→`number_value` (double), string→`string_value`, bool→`bool_value`,
  list→`list_value`, color→hex string, null→`null_value`. `[WEB]` `NetworkOptions#wrapValue`;
  `[LOCAL]` 03 §1.4.

## 4. Local mock server plan (`crates/ojbs-apollo-mock`, later)

**Shape.** One TCP listener on `127.0.0.1:25565`, vanilla 1.8.9 protocol 47, offline mode, one
client, stdin command loop. It is a test rig, not a server: no auth, no encryption, no compression,
no chunk generation beyond a flat void/flat world.

**Framing.** `VarInt length | VarInt packet id | payload`. No `Set Compression`, no `Encryption
Request`/`Response`, so every packet stays plaintext and uncompressed. Both are optional in 1.8.9
and neither is required by Apollo. If compression is ever added: threshold in `Set Compression`
(0x03, login), then each packet is `VarInt dataLength` (0 = uncompressed) + zlib body. `[LOCAL]`
`research/39` §login; `[INFERRED]` for the mock's choice to omit both.

**Exact sequence.**

| # | dir | id | payload |
|---|---|---|---|
| 1 | C→S | 0x00 handshake | VarInt 47, String host, u16 port, VarInt 2 (login) |
| 2 | C→S | 0x00 login start | String username |
| 3 | S→C | 0x02 login success | String uuid (dashed, 1.8 format), String username |
| 4 | S→C | 0x01 join game | i32 entityId=0, u8 gamemode=0, i8 dimension=0, u8 difficulty=0, u8 maxPlayers=1, String levelType="flat", bool reducedDebug=false |
| 5 | S→C | 0x05 spawn position | packed BlockPos (0,64,0) |
| 6 | S→C | 0x39 player abilities | u8 flags=0, f32 flySpeed=0.05, f32 fov=0.1 |
| 7 | S→C | 0x08 position/look | f64 x,y,z, f32 yaw,pitch, u8 flags=0 |
| 8 | S→C | 0x3F plugin message | channel `REGISTER`, data `lunar:apollo\0apollo:json\0lunarclient:pm` (NUL-separated, no trailing NUL) |
| 9 | C→S | 0x17 plugin message | channel `REGISTER`, data = client's channel list |
| 10 | C→S | 0x17 plugin message | channel `lunar:apollo`, data = `Any(PlayerHandshakeMessage)` |
| 11 | S→C | 0x3F plugin message | channel `lunar:apollo`, data = `Any(OverrideConfigurableSettingsMessage)` |
| 12 | S→C | 0x3F plugin message | channel `lunar:apollo`, data = `Any(UpdatePlayerWorldMessage{world:"world"})` |
| 13 | S→C | 0x3F plugin message | one `Any` per command, repeatable |

Serverbound play plugin message is **0x17**; clientbound is **0x3F**; payload after the channel
string is the raw `Any` bytes. Send Keep Alive (clientbound 0x00, i32 id) every ~15 s and read the
serverbound 0x00 echo, or the client's read timeout will eventually drop.

**Command loop.** `beam`, `border`, `cooldown`, `notification`, `title`, `team`, `waypoint`,
`hologram`, `marker`, `glow`, `coloredfire`, `nametag`, `vignette`, `stopwatch`, `tnt`, `totem`,
`heightlimit`, `chat`, `serverlink`, `staffmod`, `cosmetic`, `config <module> <enable>`,
`reset <module>`, `raw <hex>`. Each command builds one `Any` from a fixture (we already have
encoders in `crates/ojbs-core/src/apollo/*.rs` and canonical fixtures in
`research/apollo/fixtures.json`), logs the type URL, and sends one 0x3F packet. `config` sends
`OverrideConfigurableSettingsMessage`; `raw` injects a hand-built payload for negative tests.
One module per command is the whole point: it isolates a renderer from its neighbours.

**Client-side requirements to test against.** Our client registers `lunar:apollo\0apollo:json\0lunarclient:pm`
and sends `PlayerHandshakeMessage` when the server REGISTER names any of the three `[LOCAL]`
`crates/ojbs-agent/src/apollo_client.rs`. The mock therefore only needs step 8 to elicit steps 9–10.

**Build order for the mock.** (1) framing + login + join; (2) REGISTER/plugin read-write loop;
(3) handshake decode log; (4) configurable + world; (5) fixture-backed commands; (6) negative
cases (unknown type URL, 0-byte body, oversized frame, truncated varint).

## 5. Testability without a real server

| bucket | modules |
|---|---|
| Fully testable with the mock (HUD/screen/text only) | cooldown, notification, title, stopwatch, team (synthetic members), totem_counter HUD, height_limit HUD, chat lines/buttons, inventory buttons, server_link, vignette, transfer dialog, configurable-only (combat, glint, saturation, server_rule, auto_text_hotkey), mod_setting requests |
| Needs world state (chunks, entities, other players) | beam, border, marker, hologram, waypoint, nametag, glow, limb, entity, colored_fire, tnt_countdown, height_limit overlay, cosmetic (NPC), staff_mod XRAY/NAMETAGS |
| Needs a real server or external service | packet_enrichment (real client events), mod_setting roundtrip (client reply), transfer/ping responses, pay_now/tebex (real checkout token), rich_presence (Discord) |
| Cannot be tested on 1.8.9 at all | pingmarker, chat tabs/popups (no 1.8.9 handler) `[LOCAL]` 34 |

Our codec currently decodes only waypoint, beam, border, cooldown, notification, title,
configurable, team, staff_mod, cosmetic, player world/handshake; everything else lands in
`Unsupported` `[LOCAL]` `crates/ojbs-core/src/apollo.rs`. The mock can send all of them today;
the client will only render the ten families until the codecs grow.

## 6. Open questions for a real Apollo server

1. Does the deployed Apollo version still send an enable entry for every module on register, or only enabled ones?
2. Are display messages ignored by the client when the module's `ConfigurableSettings.enable` is false?
3. What exact `MinecraftVersion.enum` string does a 1.8.9 Lunar client send (`V1_8`, `v1_8`, `v1_8_9`), and does Apollo validate it?
4. Is `UpdatePlayerWorldMessage` always sent before the first world-space module message, and is `world` the Bukkit world name or a dimension id?
5. Does a production server ever send `apollo:json` alongside `lunar:apollo`, and must the client REGISTER it first?
6. What is the practical plugin-message size cap and compression threshold on a real server?
7. Can one plugin message carry several concatenated `Any` messages, or is it strictly one?
8. Are there server-side throttles for high-frequency modules (team every tick, stopwatch updates)?
9. Which modules ship with `enable: false` by default (`ENABLE_OPTION_OFF`) in a stock `config.yml`?
10. Does the client require `PlayerHandshakeMessage` before honoring `ConfigurableSettings`, or is registration alone enough?

## Sources

- `[WEB]` <https://github.com/LunarClient/Apollo> (MIT), master: `common/.../ApolloManager.java`, `ApolloConfig.java`, `network/ApolloNetworkManager.java`, `network/NetworkOptions.java`, `player/ApolloPlayerManagerImpl.java`, `player/AbstractApolloPlayer.java`, `module/ApolloModuleManagerImpl.java`, `world/ApolloWorldManagerImpl.java`, `platform/bukkit/.../ApolloBukkitPlatform.java`, `listener/ApolloPlayerListener.java`, `listener/ApolloWorldListener.java`, `wrapper/BukkitApolloPlayer.java`, `module/waypoint/WaypointModuleImpl.java`, `module/heightlimit/HeightLimitModuleImpl.java`, `module/chat/ChatModuleImpl.java`, `api/.../module/ApolloModule.java`, `api/.../util/ConfigTarget.java`, `docs/internals/protocol-buffers.mdx`. Accessed 2026-12-18.
- `[WEB-docs]` <https://lunarclient.dev/apollo/developers/modules> (module index), <https://lunarclient.dev/apollo/developers/modules/border>, <https://lunarclient.dev/apollo/developers/general>, <https://lunarclient.dev/apollo/developers/lightweight/json>, <https://lunarclient.dev/apollo/internals/protocol-buffers>. Accessed 2026-12-18.
- `[LOCAL]` `research/01-protocol-dossier.md`, `research/03-apollo-protos.md`, `research/09/apollo-surface.md`, `research/14-apollo-render-map.md`, `research/34-lunar-apollo-rendering-re.md`, `research/apollo/protos/**`, `research/apollo/module-options.json`, `crates/ojbs-core/src/apollo{,.rs}`, `crates/ojbs-agent/src/apollo_client.rs`.
