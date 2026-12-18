# 37 - Lunar networking RE (1.8.9): plugin channels, Apollo, AssetServer WebSocket, HTTP
Desk: `research/37`. Read-only pass over `%TEMP%\lunar-re` (19,499 classes), `%TEMP%\lunar-src`,
`lunar-lang.jar`, prior desks 09/21/22 and the live `crates/ojbs-*` sources.

Tags: **[LOCAL]** = read from the decompiled jar / local sources; **[INFERRED]** = derived,
not directly observed in bytecode. Method names are the obfuscated originals; classes are
given fully qualified so a later pass can re-run `javap`.

## 0. TL;DR
- Three game plugin channels matter: `lunar:apollo` (binary `google.protobuf.Any`),
  `apollo:json` (the same `Any` printed as JSON) and `lunarclient:pm` (legacy registration
  only). The client does **not** blind-announce them: it replies to the server's `REGISTER`
  with the **intersection** of what it wants and what the server listed. **[LOCAL]**
- Apollo handshake is sent once per join, only after the server's `REGISTER` names one of
  those channels, via whichever format (binary/JSON) the server last used. **[LOCAL]**
- The account WebSocket ("AssetServer") is `wss://websocket.<base>/game`; the first frame
  is a raw `Handshake` protobuf, everything after is a gRPC-like RPC envelope. **[LOCAL]**
- Auth is a separate `wss://authenticator.<base>/game` exchange: Hello -> RSA/AES
  challenge -> Minecraft session join -> JWT. **[LOCAL]**
- Apollo module authorisation (which modules a server may use) comes over the account
  WebSocket (`ServerService.checkAuthorizedFeatures`), not the plugin channel. **[LOCAL]**

## 1. Class map
| Role | Class | Notes |
|---|---|---|
| Plugin-channel manager | `com.moonsworth.lunar.client.vlspwwxersubbc.mobdkczbazfcjd` | Owns desired/known channel sets, sends `REGISTER`, queues server channels until join. **[LOCAL]** |
| Known-channel catalog | `...vlspwwxersubbc.ovgjspnoepvruf` | Static list: `lunar:apollo`, `apollo:json`, `lunarclient:pm`, `badlion:timers`; map `worldedit:cui -> worldeditcui`. **[LOCAL]** |
| `lunarclient:pm` facade | `...onhbhmvgdlusaw.ssjkmhglnxnvhc` | `public static final String jtnzsqrafsprpk = "lunarclient:pm"`; mirrors the server channel list and forwards registration to the manager. **[LOCAL]** |
| Server brand enum | `...vlspwwxersubbc.gwghcqmggrujkw` | `HYPIXEL`, `TEST` with brand/address fields. **[LOCAL]** |
| Apollo manager/handler | `...knhbakrabtjpmx.jfsirfzndwwttr` | Both `lunar:apollo` and `apollo:json` inbound/outbound, JSON printer/parser, handshake, configurable settings, feature adoption. **[LOCAL]** |
| Any type registry + dispatch | `...knhbakrabtjpmx.qcnnugebhfwhks` (+ `$zbexwuswyfpvwt`) | `type.googleapis.com/<full name>` map, per-class parser and consumer lists. **[LOCAL]** |
| JSON TypeRegistry | `...knhbakrabtjpmx.ibfwozknkqofbu` | Builds `TypeRegistry` from every Apollo message descriptor. **[LOCAL]** |
| Handshake gate | `...knhbakrabtjpmx.sdsepimecbmfue` | Ensures one handshake per join generation. **[LOCAL]** |
| Authorised-features model | `...knhbakrabtjpmx.mmkxmesenjovkj.zlfeckgqaisnyy` | Feature set + three int lists from `CheckAuthorizedFeaturesResponse`. **[LOCAL]** |
| Apollo error logger | `...knhbakrabtjpmx.ppckzthfmazhnv.oofdiymammovzn` | `tozhbyjooadlzo(Exception, String)` for malformed payloads. **[LOCAL]** |
| Apollo core bootstrap | `com.lunarclient.apollo.ApolloManager` | `PLUGIN_MESSAGE_CHANNEL = "lunar:apollo"`, `PLUGIN_ROOT_MODULE = "apollo"`; builds module/world/player/HTTP/network managers. **[LOCAL]** |
| Apollo network API | `com.lunarclient.apollo.network.ApolloNetworkManager` | `sendPacket(Message)`, `receivePacket(UUID, byte[])`: packs/unpacks `Any` and fires send/receive events. **[LOCAL]** |
| Apollo HTTP client | `com.lunarclient.apollo.api.ApolloHttpManager` | `HttpURLConnection`, JSON, 5 s connect/read. **[LOCAL]** |
| Apollo service bases | `com.lunarclient.apollo.api.ApiServiceType` | `API("api.lunarclientprod.com/apollo/")`, `ANALYTICS("analytics.lunarclientprod.com/apollo/")`. **[LOCAL]** |
| Account WS client | `com.moonsworth.lunar.client.ydptiubsdwnvdh.bwpwajiczcwmzt` | Extends `org.java_websocket.client.WebSocketClient`; owns one gRPC stub per service. **[LOCAL]** |
| Account WS manager | `...ydptiubsdwnvdh.lsgphfcvccrohx` | Connect/auth/reconnect lifecycle, handshake builder. **[LOCAL]** |
| RPC channel over WS | `...ydptiubsdwnvdh.sahaerkfabtmlb` | Implements `RpcChannel`; request-id cache, send/response. **[LOCAL]** |
| Authenticator WS client | `...ydptiubsdwnvdh.uzevifljxxjari` | Hello/EncryptionResponse/AuthSuccess exchange. **[LOCAL]** |
| Auth crypto | `...ydptiubsdwnvdh.oyhirgusedxrcr` | AES-128 secret, SHA-1 server hash, RSA encryption. **[LOCAL]** |
| Reconnect state | `...ydptiubsdwnvdh.bkdgjsatziyyni` | Rich-close reconnect delay, backoff, reconnect JWT. **[LOCAL]** |
| Service host table | `...client.util.rvrrvkveijpmcc` | `wss://websocket.`, `wss://authenticator.`, `https://api.`, `https://skins.`, `https://thirdpartycache.`, Styngr. **[LOCAL]** |
| HTTP helper | `...client.util.gcioqlbzgaspba` | `java.net.http.HttpClient`, 10 s, JSON body helpers, `wss://` normaliser. **[LOCAL]** |

## 2. Plugin-channel flow
### 2.1 Registration on join
- Desired set `mobdkczbazfcjd.xdeiphptiyczqh` is a `HashSet<String>`. `jfsirfzndwwttr`'s
  static block adds `lunar:apollo` and `apollo:json`. `ssjkmhglnxnvhc` owns the
  `lunarclient:pm` constant and forwards registration, but `lunarclient:pm` reaches the
  outbound reply only when the server already listed it (below). **[LOCAL]**
- On join (`...sbbpwufovebdax.mqriviiefshnzs` -> `mobdkczbazfcjd.bvhwnpygamoezn` ->
  `rrwckugzrhprss`): `nuwfbdhhkyjjti = true`, `tunzhjiittuwtl++` (join generation), and if a
  server channel list was queued, it is flushed. No `REGISTER` is sent before that. **[LOCAL]**
- On an inbound `REGISTER` (`xhlblpbyomhtpb` in the manager): read UTF-8, `split("\u0000")`
  (Java drops trailing empties), queue with `sftqehavjmbmaj(list, clear?)`. If not in game
  the list is only stored in `pozkslcvtrhpux`. **[LOCAL]**
- `uktzilwzsmtkjj(listener, serverChannels)` builds `new ArrayList<>(desiredSet)`, adds
  `lunarclient:pm` or the listener's `bridge$getLCChannelName()` **only if the server listed
  it**, filters to channels the server has, joins with `"\u0000"` and sends a custom payload
  on `bridge$getRegisterPacketName()` (`REGISTER` in 1.8.9). Empty result = nothing sent.
  The joined string is cached in `xzmyvsxqjemjys`. **[LOCAL]**
- The server's list is also handed to `dnkhfvxqqpyomb` (mod settings UI) and to
  `sdsepimecbmfue.neovhuvgmhkigg(...)`. **[LOCAL]**

### 2.2 Inbound dispatch
- `lgyrynduhxnqdf.duoiufskwwikar(packet)` normalises the channel: if the resource domain is
  not `minecraft`, channel becomes `domain:path`; data is copied out of the Netty buffer.
  The event is cancellable. **[LOCAL]**
- `mobdkczbazfcjd` handles only the `REGISTER` channel (above).
- `jfsirfzndwwttr.xhlblpbyomhtpb(lgyrynduhxnqdf)`:
  1. channel must equal `lunar:apollo` or `apollo:json`, else return;
  2. `mxamsnlifsqumc = true` (Apollo is live this session), event `cancel()`;
  3. `shmgqpkyjvobgs = channel.equals("apollo:json")` - **the inbound channel selects the
     outbound format**;
  4. JSON mode: `JsonFormat.Parser.usingTypeRegistry(...).merge(new String(data), Any.newBuilder())`;
     binary: `Any.parseFrom(data)`;
  5. `pdertxeyjaxaec(any)` -> `qcnnugebhfwhks.ifqbgphoxulqod(any)`. **[LOCAL]**
- Parse failures are logged through `oofdiymammovzn.tozhbyjooadlzo(exception, hex)`; they
  do not disconnect. **[LOCAL]**

### 2.3 Outbound send path
- `jfsirfzndwwttr.sendPacket(msg)` -> `ryhlmokyrksmmj(msg, name)`:
  `Any.pack(msg)`; if `shmgqpkyjvobgs` print with
  `JsonFormat.printer().usingTypeRegistry(TYPE_REGISTRY).preservingProtoFieldNames().includingDefaultValueFields()`
  to UTF-8 and send on `apollo:json`; else `any.toByteArray()` on `lunar:apollo`; then
  `addToSendQueue` via the client packet listener. **[LOCAL]**
- The second argument is *not* used to choose the channel; only the sticky format flag is.
  When non-null it feeds feature-adoption tracking (`jfnjjrkaglicyq` -> `cgrsdgnptoadaz`).
  **[LOCAL]**

### 2.4 Payload caps and error handling
- No explicit length check exists on either inbound or outbound Apollo payloads or on
  `REGISTER` in Lunar's code. **[LOCAL]**
- Effective cap for all three channels is the 1.8.9 custom-payload short length:
  **32,767 bytes** **[INFERRED - vanilla 1.8.9 protocol; the wrapper reads `readableBytes()`]**.
  The 1 MiB allowance in our codec is therefore only meaningful for the WebSocket channel.
- Error modes: unknown `Any` type -> `ifqbgphoxulqod` returns `false` (logged, ignored);
  malformed payload -> `InvalidProtocolBufferException` caught -> `false`;
  duplicate full type name with a different class -> `IllegalArgumentException`
  ("Multiple protobuf classes use the type name %s"); consumer exceptions are not caught
  in the wrapper. **[LOCAL]**

## 3. Apollo message handling
### 3.1 Bootstrap
`ApolloManager.bootstrap(ApolloPlatform)` is one-shot (`IllegalStateException("Cannot bootstrap
Apollo more than once!")`) and constructs `ApolloModuleManagerImpl`, `ApolloWorldManagerImpl`,
`ApolloPlayerManagerImpl`, `ApolloRoundtripManager`, `ApolloHttpManager`,
`ApolloNetworkManager`, `ApolloVersionManager`, `ApolloStatsManager`, `ApolloModsManager`,
`CommonSerializers`. **[LOCAL]**

### 3.2 `Any` unpacking and type registry
- `qcnnugebhfwhks.renpsqzejgthgv(Class<T>, Consumer<T>)` keys entries by
  `"type.googleapis.com/" + descriptor.getFullName()` (verified in the BootstrapMethods:
  recipe `type.googleapis.com/\u0001`). **[LOCAL]**
- `ifqbgphoxulqod(any)` looks up `any.getTypeUrl()` exactly; on a miss it takes the substring
  after the last `/`, re-prefixes `type.googleapis.com/`, and looks up again. It then parses
  `any.getValue()` with the per-class parser and runs every registered consumer.
  **[LOCAL]**
- Module registration passes the module id (`cafvwyrleptmqk`) which is only used for debug
  logging (`moduleId`, message simple name). Multiple consumers per message class are
  allowed. **[LOCAL]**
- JSON uses a parallel `TypeRegistry` (`ibfwozknkqofbu.krierfzcdffyme()`) built from every
  Apollo descriptor referenced by the client; it is what lets `JsonFormat` resolve
  `@type` inside `Any`. **[LOCAL]**

### 3.3 Module dispatch
Every `ApolloModule` registers its message classes with the registry; the consumer callbacks
drive the module implementations (beam, border, cooldown, chat, cosmetic, waypoint, team,
staff mod, mod settings, configurable ...). `ModSettingModule` additionally receives
`OverrideConfigurableSettingsMessage` and `ConfigurableSettings` directly
(`wpvwlydxeqxjek`). `UpdatePlayerWorldMessage` is registered in the manager constructor.
**[LOCAL]**

### 3.4 JSON vs protobuf decision
- Protocol: `apollo:json` carries an `Any` in JSON, `lunar:apollo` carries the binary `Any`.
- Format is decided per session by the **last inbound** Apollo channel (`shmgqpkyjvobgs`);
  it flips back when a binary frame arrives. Initial value is false (binary). **[LOCAL]**
- JSON printer settings: type registry, **preserving proto field names** (snake_case),
  including default-value fields. Parser: type registry only (unknown fields are an error,
  not ignored). **[LOCAL]**
- Inbound JSON is decoded with `new String(data)` (platform default charset); outbound JSON
  is explicitly UTF-8. **[LOCAL]**

### 3.5 Handshake and world sync
- `fophhnrtxnrwyu()` builds `PlayerHandshakeMessage` with
  `minecraft_version.enum = <MC version id>`, `lunar_client_version {git_branch, git_commit,
  semver}`, optional `embedded_checkout_support`, then `sendPacket`. **[LOCAL]**
- Trigger (`izpwpuswskvdgp`, on join packet): only if the Apollo mod is enabled and
  `sdsepimecbmfue.neovhuvgmhkigg(serverChannels, active, generation)` returns true - i.e.
  the server listed one of the three channels and no handshake was sent for this join
  generation (a stored `Integer.MIN_VALUE` marks "none"). **[LOCAL]**
- The constant `v1_8_9` for `minecraft_version.enum` is **[INFERRED]** here: the referenced
  version-enum class is outside the decompiled tree, but it matches the Apollo docs and our
  existing `ojbs-core` constant.
- World sync: server -> client `UpdatePlayerWorldMessage{world}` -> `femmoxkfvbpbve.nuyfxxvprujpov(world)`
  (registered in the constructor). **[LOCAL]**

### 3.6 Module configuration
`OverrideConfigurableSettingsMessage` / `ConfigurableSettings` are applied per entry:
target oneof `lunar_client_mod | apollo_module`, `enable`, `properties map<string, Value>`.
Values are unwrapped (`NetworkOptions.unwrapValue`) and written into the module option map;
the update path logs `[Apollo] [%s] %s updated to '%s'` for non-restricted modules. **[LOCAL]**
(The `ApolloUpdateModOptionEvent` surface is from desk 21.)

### 3.7 Server authorisation
On server connect (`landwslgtzodkc` -> `hndjkqdgmvmvts(serverAddress)`): bump generation
`dzrshggzylzjpr`, clear cached features, then call
`ServerService.checkAuthorizedFeatures(server_ip)` on the account WebSocket. The callback is
discarded if the generation moved; otherwise the response is stored as `zlfeckgqaisnyy` and
the mod-settings module refreshed. `test.lunarclient.com` short-circuits to all features
enabled. **[LOCAL]**

## 4. Account WebSocket ("AssetServer")
### 4.1 URL and handshake frame
- Base hosts are built by `rvrrvkveijpmcc`: `wss://websocket.<base>` for the AssetServer,
  `wss://authenticator.<base>` for auth, `<base>` = `lunarclientprod.com` in prod and
  `lunarclientdev.com` in dev. **[LOCAL]**
- `bwpwajiczcwmzt` constructor: `URI.create(AssetServerBase + "/game")`, `Draft_6455`, headers
  `sentry-trace`, `User-Agent: Lunar Client <version>`, connect timeout 30,000 ms. **[LOCAL]**
  => `wss://websocket.lunarclientprod.com/game`.
- `onOpen` sends `Handshake.toByteArray()` as a **raw first binary frame**, then marks the
  connection `READY`, logs in to the services and starts the heartbeat. **[LOCAL]**
- `Handshake` fields: `identity {player: UuidAndUsername, type: MICROSOFT,
  authenticator_jwt}`, `launcher_version`, `installation_id`, `hwid`, `operating_system`,
  `operating_system_release`, `cpu_architecture`, `language`, `canary_token`,
  `overwolf_muid`, oneof `client {game_handshake | launcher_handshake}`. `GameHandshake`
  carries `minecraft_version`, `lunar_client_version`, `location`, `ichor_modules`,
  `installed_mods`, `modpack`, `gl_extensions`, `launch_id`, GPU/mesa memory,
  `settings`, `lunar_client_ui_version`, `gpu_name`, `processor_name`. **[LOCAL]**

### 4.2 Authentication (authenticator exchange)
- `wss://authenticator.<base>/game`, same `Draft_6455`, headers `Accept: application/x-protobuf`,
  `sentry-trace`, `User-Agent`, `X-Initiator: GAME_WEBSOCKET`. **[LOCAL]**
- First frame: `ServerboundWebSocketMessage{hello: HelloMessage{identity: UuidAndUsername,
  initiator: "GAME_WEBSOCKET"}}`. **[LOCAL]**
- Server -> client `EncryptionRequestMessage{public_key, random_bytes}`:
  1. RSA public key from X.509 `SubjectPublicKeyInfo`;
  2. fresh **AES-128** secret key;
  3. server hash = `SHA-1(serverId ISO-8859-1 || secret || publicKeyEncoded)`;
  4. Minecraft session join with the player's access token + profile + hash;
  5. `EncryptionResponseMessage{secret_key: RSA(secret), public_key: RSA(random_bytes)}`
     (cipher string `"RSA"` **[LOCAL]**; SunJCE resolves it to RSA/ECB/PKCS1Padding **[INFERRED]**).
- Server -> client `AuthSuccessMessage{jwt, encrypted_jwt}`: decrypt with AES/GCM/NoPadding,
  12-byte IV prefix, 128-bit tag, no AAD; minimum ciphertext length 28. The plaintext is the
   authenticator JWT, stored in `identity.authenticator_jwt`. **[LOCAL]**
- JWT `exp` is checked (`exp*1000 > now`) before a reconnect JWT is reused; otherwise a fresh
  Authenticator exchange is requested. **[LOCAL]**

### 4.3 Framing and RPC
- One binary protobuf message per WebSocket frame (`parseFrom(ByteBuffer)`); text frames are
  ignored. No length prefix beyond the WS frame. **[LOCAL]**
- Client -> server `ServerboundWebSocketMessage{request_id: bytes, service: string,
  method: string, input: bytes}`. `request_id` is the decimal ASCII of an `AtomicInteger`
  starting at 1; `service` is the gRPC service full name; `method` the rpc name; `input` the
  serialized request. **[LOCAL]**
- Server -> client `ClientboundWebSocketMessage{ oneof: rpc_response {request_id, output} |
  push_notification: Any }`. **[LOCAL]**
- Responses are matched through a Guava cache keyed by request id, `expireAfterWrite(1 min)`;
  a late response logs "Failed to find associated request with ID %s". Push `Any` is unpacked
  against the registered class->consumer map. **[LOCAL]**
- Each service stub is a standard protobuf `Service.newStub(rpcChannel)` over this channel.
  **[LOCAL]**

### 4.4 Services and message types
Services exposed by `bwpwajiczcwmzt`: `ApolloService`, `ConversationService`, `CosmeticService`,
`RadioService`, `StoreService`, `EmoteService`, `SprayService`, `BadgeService`, `FriendService`,
`HeartbeatService`, `NotificationService`, `SubscriptionService`, `LegacyApiService`,
`PerformanceService`, `HostedWorldService`, `AnalyticsService`, `LiveExperienceService`,
`ScreenshotService`, `ServerService`, `SocialsService`, `JamService`, `SkyblockService`,
`PromotionService`, `MarkerService`, `ServerDiscoveryService`. **[LOCAL]**

Representative message families (proto packages `com.lunarclient.websocket.*.v1`):

| Family | Examples |
|---|---|
| protocol | `ServerboundWebSocketMessage`, `ClientboundWebSocketMessage`, `WebSocketRpcResponse`, `WebSocketRichClosePush` |
| handshake | `Handshake`, `SessionIdentifyPush`, `MinecraftIdentity` |
| apollo | `TrackFeatureAdoptionRequest/Response` |
| server | `CheckAuthorizedFeaturesRequest/Response`, `CheckServerRecommendations`, `GetPlayerCounts`, `GetServerRecommendations` |
| friend | `LoginRequest/Response`, `FriendRequest*`, `Accept/Deny/Cancel/Remove`, `BroadcastLocationChange`, `BroadcastServerKick`, `FriendStatusPush`, pins |
| emote | `Login`, `UseEmote`, `StopEmote`, `UpdateEquippedEmotes`, `SharedEmoteCompletePush`, jams |
| cosmetic v2 | `Login`, outfit CRUD, `FavoriteCosmetic`, `SetCosmeticOwnershipVisibility`, `RefreshCosmeticsPush` |
| spray | `Login`, `UseSpray`, `RemoveSpray`, `UpdateEquippedSprays`, `RefreshSpraysPush` |
| badge / socials | `Login`, `EquipBadge`, `RefreshBadgesPush`; `Login`, `SetSocialsVisibility`, `UnlinkSocial`, `RefreshSocialsPush` |
| conversation / chat | full messenger API (`CreateConversation`, `SendConversationMessage`, games, reactions, pins) and `SendChatRequest` |
| heartbeat | `GameHeartbeatRequest/Response`, `LauncherHeartbeat*`, `CheckForUpdatesPush`, `RefreshMetadataPush` |
| others | store, radio, jam, promotion, notification, subscription, server discovery, marker, analytics, performance (JFR), screenshot, hosted world, live experience, paynow, tebex, settings, shared profile, skyblock, wrapped, log upload, language |

The login requests inspected (friend, emote, cosmetic, store, spray ...) are default
instances with no token field: authorisation rides the
`Handshake.identity.authenticator_jwt`. **[LOCAL]**

### 4.5 Reconnect and keepalive
- 30,000 ms WebSocket connect timeout, plus a 45 s watchdog scheduled at connect start ("AssetServer
  connection timed out"). **[LOCAL]**
- On close: a reconnect check is scheduled 2 s later. `WebSocketRichClosePush
  {reconnect_delay, reason, reconnect_authenticator_jwt}` selects the base delay:
  `IMMEDIATE` = 1 s, `NORMAL` / `UNSPECIFIED` / unrecognised = 15 s. Each failed attempt
  doubles the delay, capped at 120 s by default. If a valid reconnect JWT is present the
  Authenticator round is skipped. **[LOCAL]**
- Keepalive is application level: every 30 s after open, if `READY`,
  `HeartbeatService.gameHeartbeat(GameHeartbeatRequest.getDefaultInstance())`; the response
  is ignored. **[LOCAL]**
- Connection state is `rfrnzlzcrtngbr{DISCONNECTED, READY}`. **[LOCAL]**

## 5. HTTP endpoints and clients
Base table (`rvrrvkveijpmcc`, prod / dev):

| Purpose | Prod | Dev |
|---|---|---|
| API | `https://api.lunarclientprod.com` | `https://api.lunarclientdev.com` |
| Skins | `https://skins.lunarclientprod.com` | `https://skins.lunarclientdev.com` |
| Third-party cache | `https://thirdpartycache.lunarclientprod.com` | `https://thirdpartycache.lunarclientdev.com` |
| Authenticator / AssetServer | `wss://authenticator...`, `wss://websocket...` | same with `lunarclientdev.com` |
| Styngr radio | `https://api.styngr.com/api` | `https://stg.api.styngr.com/api` |

Apollo HTTP:
- `ApiServiceType.API` = `https://api.lunarclientprod.com/apollo/`; routes observed:
  `updates` (`VersionRequest`), `event/server.start` (`ServerStartRequest`),
  `event/server.heartbeat` (`ServerHeartbeatRequest`). `DownloadFileRequest` uses a
  server-supplied absolute URL.
- `ApiServiceType.ANALYTICS` = `https://analytics.lunarclientprod.com/apollo/`.
- `ApolloHttpManager` uses `HttpURLConnection`, `Content-Type: application/json`,
  5 s connect and 5 s read timeout, JSON response parsing.

Other clients:
- `ApiUtils` (`com.lunarclient.ApiUtils`) uses `java.net.http.HttpClient`, 30 s request
  timeout, `Accept-Encoding: gzip` and manual gzip decode for `Content-Encoding: gzip`.
- `gcioqlbzgaspba` uses `java.net.http.HttpClient` with 10 s connect/request timeouts,
  JSON helpers and multipart bodies.
- `com.moonsworth.lunar.speuoirgwynezt.efxfegtndononx.bqylouogphvqef` is an
  OpenAPI-generated OkHttp client (`OpenAPI-Generator/0.1.0-SNAPSHOT/java`) for
  `https://analytics.lunarclientprod.com` (dev: `analytics.lunarclientdev.com`).
- Other hosts seen in the local jar: `textures.lunarclientcdn.com/file/`,
  `store.lunarclient.com`, `support.lunarclient.com`, `advent.lunarclient.com/calendar`,
  `wrapped.lunarclient.com`, `rewind.lunarclientcdn.com/music/`,
  `ffmpeg-releases.lunarclientprod.com`, `thirdpartycache.../hypixel/...`,
  Sentry ingest. **[LOCAL]**

## 6. "Match it" list (our code -> Lunar behaviour)
1. **REGISTER is a reply, not an announcement.** `crates/ojbs-agent/src/apollo_client.rs`
   `REGISTER_PAYLOAD` / `REGISTER_CHANNELS` are fixed; Lunar sends only the intersection with
   the server list, and only after the server's `REGISTER`, adding `lunarclient:pm` only if
   the server listed it. Change to a function over the parsed server list. **[LOCAL]**
2. **Detection set stays three channels.** `register_mentions_apollo` already checks
   `lunar:apollo`, `apollo:json`, `lunarclient:pm`, matching `hfpxtvcbntqupg`. Keep it. **[LOCAL]**
3. **Handshake once per join generation.** Mirror `sdsepimecbmfue`: send `PlayerHandshakeMessage`
   only when the server listed an Apollo channel and nothing was sent for this join;
   reset on disconnect/reconnect. **[LOCAL]**
4. **Sticky per-session format.** Track `Binary | Json` from the last inbound Apollo channel
   in the agent; `apollo::decode`/`encode` should switch all outbound traffic, not just sniff
   `@type` (`MAX_JSON_BYTES` stays).
5. **JSON profile.** Encode proto field names (snake_case), include default-valued fields,
   resolve `@type` through the vendored TypeRegistry, and reject unknown fields on decode
   (Google's parser default). **[LOCAL]**
6. **Type URL lookup order.** Exact `type.googleapis.com/<full name>` first, then the last
   path segment re-prefixed; unknown types are ignored, not fatal
   (`ojbs-core::apollo::decode_any_ext` should keep returning `Unsupported`). **[LOCAL]**
7. **Cap the plugin channel at 32,767 bytes.** `MAX_MESSAGE_BYTES = 1 MiB` is fine for the
   WebSocket, but unreachable on `lunar:apollo`/`apollo:json`/`REGISTER` in 1.8.9; add a
   `MAX_PLUGIN_PAYLOAD = 32767` and keep the larger cap for WS frames. **[INFERRED]**
8. **World sync is state, not a log line.** `decode_update_player_world` exists in
   `ojbs-core`; the agent should apply `UpdatePlayerWorldMessage.world` to the world context
   used by waypoint/block-location rendering. **[LOCAL]**
9. **Handshake content.** Keep field numbers 1/2/4; add `embedded_checkout_support` when
   relevant; `minecraft_version.enum = "v1_8_9"` is **[INFERRED]** (the enum class is not in
   the decompiled tree) and should stay a named constant.
10. **`ojbs-accounts` needs a WS module.** Today it has the Lunar `accounts.json` store,
    JWT claims and Microsoft/Minecraft auth only. Plan `ws.rs` with: `wss://websocket.<base>/game`,
    raw `Handshake` first frame, `Serverbound/ClientboundWebSocketMessage` envelopes with
    decimal request ids and a 1-minute pending map, `GameHeartbeat` every 30 s, rich-close
    reconnect (1 s immediate / 15 s normal, doubling to 120 s, reconnect JWT), and the
    Authenticator RSA/AES exchange from section 4.2. **[LOCAL]**

## 7. Evidence index
- `%TEMP%\lunar-re` classes cited above, inspected with `javap -p -c -constants` (`-v` for BootstrapMethods).
- Key BootstrapMethods recipes: `wss://websocket.\u0001`, `wss://authenticator.\u0001`,
  `https://api.\u0001`, `https://skins.\u0001`, `https://thirdpartycache.\u0001`,
  `\u0001/game`, `type.googleapis.com/\u0001`.
- `lunar-lang.jar`: UI strings only ("Cannot connect to Cosmetic Server.", Apollo button text); no protocol constants.
- Prior desks: `research/09-intel-sweep.md` section 4 (Apollo wire contract),
  `research/21-lunar-mod-framework-re.md`; `research/22-lunar-emotes-sprays-re.md` (WS client).
- Our sources compared: `crates/ojbs-core/src/apollo.rs` (+ `apollo/` modules),
  `crates/ojbs-agent/src/{apollo_client,apollo_modules}.rs`, `crates/ojbs-accounts/src/{lunar,jwt,auth}.rs`.
