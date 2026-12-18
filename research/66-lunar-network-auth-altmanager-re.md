# 66 - Lunar network/auth, alt manager, replay, multiversion, loader/forge/ichor RE
Desk: `research/66`. Read-only pass over the readable Reversal tree
`%TEMP%\swarm\web\Lunar-Client-Reversal` (packages `network`, `altmanager`, `bridge`, `loader`,
`ichor`, `replaymod`, `forge`, `v1_7`, `v1_12`, plus the named `src/reference` mirrors), the
installed jar `%TEMP%\lunar-re` (Vineflower), and prior desks 01/37/41/43/44/46/53/63.
Scratch decompiles: `%TEMP%\swarm\network\dec*`.

Tags: **[LOCAL]** = read from the decompiled jar / local sources; **[INFERRED]** = derived,
not directly observed in bytecode. Obfuscated names are given as they appear; stable
third-party names (protobuf, Java-WebSocket, OkHttp) are kept.

---

## 0. TL;DR
- Two WebSocket channels, both `<host>/game`: `wss://authenticator.lunarclientprod.com` for
  the JWT exchange and `wss://websocket.lunarclientprod.com` for the service RPC bus. A
  single `Handshake` protobuf is the first frame on the asset socket; everything after is a
  `request_id/service/method/input` envelope with `rpc_response` or `push_notification`
  coming back. **[LOCAL]**
- Auth is Minecraft-session-based: the client RSA-encrypts a fresh AES key and the server's
  random bytes, calls Mojang `joinServer` with the SHA-1 server hash, and gets back an
  AES-GCM-encrypted JWT. **[LOCAL]**
- Reconnect is exponential with a **120 s cap and no jitter**; the server can pin the first
  delay via `WebSocketRichClosePush` (15 s normal / 1 s immediate) and hand back a
  pre-minted reconnect JWT. Heartbeat is a 30 s fixed-rate `gameHeartbeat`, only off the
  Genesis platform. **[LOCAL]**
- There is **no certificate pinning** in either the OkHttp API client or the WebSocket
  clients; default JVM trust store, plus a dev-only trust-all switch. **[LOCAL]**
- `crates/ojbs-accounts` already covers the Microsoft/Xbox/Minecraft chain, Lunar
  `accounts.json` import/upsert/active-account handling, JWT claims, skins and cookie/SISU.
  It does **not** cover the asset-server WebSocket, the authenticator exchange, the device
  code flow, Lunar's `altmanager.json`, or skin upload. `crates/ojbs-agent/src/apollo_client.rs`
  is the in-game Apollo plugin channel, not this socket. **[LOCAL]**
- Alt manager in the client is a separate add-on (`libs/lunar-altmanager.jar`, 25 KB) with
  its own plaintext JSON store and Microsoft auth; the core `AccountManager` instead reads
  the launcher-written `accounts.json` and refreshes through the launcher over game IPC. **[LOCAL]**
- Replay ("Rewind") is a ReplayMod/ReplayStudio-shaped `.mcpr` zip: `metadata.json`,
  `packets.dat`, `snapshots/<name>/packets.dat`, `packs/`; packet stream is
  varint length + zlib/zstd/lz4 payload, each payload a varint registry id + body. **[LOCAL]**
- `v1_7` and `v1_12` packages are OptiFine-1.7.10 and Forge-1.12.2 seams. The 1.8.9 build
  does not depend on them: mixin configs are selected per version (`*_v1_8.json` on 1.8.9),
  and the `*_combined.json` variants are `required:false` / `defaultRequire:0`. **[LOCAL]**

---

## 1. NETWORK / AUTH

### 1.1 Service endpoints

Class: `com.moonsworth.lunar.client.util.rvrrvkveijpmcc` (mirror
`src/reference/.../client/util/net/ServiceEndpoints.java`). Every URL is a static field built
once in a static block. **[LOCAL]**

| Getter role | Prod value | Dev value (`devServices=yes`) | Override key |
|---|---|---|---|
| Api | `https://api.lunarclientprod.com` | `https://api.lunarclientdev.com` | `serviceOverrideApi` |
| AssetServer | `wss://websocket.lunarclientprod.com` | `wss://websocket.lunarclientdev.com` | `serviceOverrideAssetServer` |
| Authenticator | `wss://authenticator.lunarclientprod.com` | `wss://authenticator.lunarclientdev.com` | `serviceOverrideAuthenticator` |
| ThirdPartyCache | `https://thirdpartycache.lunarclientprod.com` | `https://thirdpartycache.lunarclientdev.com` | `serviceOverrideThirdPartyCache` |
| Skins | `https://skins.mcstats.com` | `https://skins.mcstats.cloud` | `serviceOverrideSkins` |
| Styngr | `https://api.styngr.com/api` | `https://stg.api.styngr.com/api` | `serviceOverrideStyngr` |
| Textures (constant) | `https://textures.lunarclientcdn.com/file/` | same | - |
| Store (constant) | `https://store.lunarclient.com/` | same | - |

Selection logic, exact:

```java
String var0 = System.getenv("devServices");           // "yes" -> dev
if ((LunarBuildData.field4 || !var0.equals("yes")) && !System.getProperty("devServices", "no").equals("yes")) {
   String var3 = "lunarclientprod.com";  // production
} else {
   String var1 = "lunarclientdev.com";   // development
}
```

`LunarBuildData.field4` is the `production` key from `lunarBuildData.txt`, read at startup
(`BuildDataKey.PRODUCTION`). The per-service override is:

```java
String var2 = System.getenv("serviceOverride" + name);
return var2 != null ? var2 : System.getProperty("serviceOverride" + name, defaultValue);
```

and is **ignored** when the runtime is an official build (`hskmlagfdmqnqj.ufnttptypbvcol` is
true in `ocsvsbroycckuz`). This is the levers a test rig needs: `serviceOverrideAssetServer`
points the client at a local socket, `devServices=yes` switches the whole set. **[LOCAL]**

Other absolute URLs read out of the jar's constant pools: `api.lunarclientprod.com/game/skyblock/lowest-bins`,
`thirdpartycache.lunarclientprod.com/hypixel/{skyblock/profile,ursa-minor/player,ursa-minor/v2/{election,garden,items,profiles}}`,
`api.styngr.com/api`, `api.klipy.com/api/v1/<key>/gifs` (GIF provider key is embedded in the jar),
`advent.lunarclient.com/calendar`, `textures.lunarclientcdn.com/file/`. **[LOCAL]**

### 1.2 WebSocket transport

Client: `com.moonsworth.lunar.client.ydptiubsdwnvdh.bwpwajiczcwmzt` (asset bus) and
`...ydptiubsdwnvdh.uzevifljxxjari` (authenticator). Both extend
`org.java_websocket.client.WebSocketClient` with `new Draft_6455()` and a connect timeout of
`30000` ms. **[LOCAL]**

```java
super(URI.create(rvrrvkveijpmcc.oiwlrtshotpctg() + "/game"),   // wss://websocket.<base>/game
      new Draft_6455(),
      Map.of("sentry-trace", monjzjrugmbasm.cifvhnyvgindcn,
             "User-Agent", "Lunar Client " + hskmlagfdmqnqj.bdvmexjbwcbldn()),
      30000);
```

Authenticator headers add two:

```java
Map.of("Accept", "application/x-protobuf",
       "sentry-trace", monjzjrugmbasm.cifvhnyvgindcn,
       "User-Agent", "Lunar Client " + hskmlagfdmqnqj.bdvmexjbwcbldn(),
       "X-Initiator", var2);
```

`X-Initiator` is the string passed to `uzevifljxxjari.fhokxqwwkflesl(...)`; the connection
manager passes `"GAME_WEBSOCKET"` (`lsgphfcvccrohx.umfzjxxhnmzqzs`). **[LOCAL]**

DNS is resolved through a custom resolver with a hard 30 s cap on a 2-thread pool named
`AssetsClient-DNS`, and only one lookup may be in flight (`AtomicReference<Future<InetAddress>>`):

```java
var3 = blwybjvzvhkkys.submit(() -> InetAddress.getByName(var1.getHost()));
if (!this.qihebhqvrqtzca.compareAndSet(null, var3)) throw new UnknownHostException("Another AssetServer DNS lookup is already active");
InetAddress var4 = (InetAddress)var3.get(30L, TimeUnit.SECONDS);
```

### 1.3 Handshake frame

First frame on the asset socket is the bare `Handshake` protobuf (`send(this.mvdlewnijodzev.toByteArray())`,
no envelope). Built by `bwpwajiczcwmzt.aceoaajtdnvylf(lsgphfcvccrohx)`. **[LOCAL]**

`com.lunarclient.websocket.handshake.v1.Handshake` fields:

| # | Field | # | Field |
|---|---|---|---|
| 1 | `identity` (MinecraftIdentity) | 8 | `game_handshake` (GameHandshake) |
| 2 | `launcher_version` (LauncherVersion) | 9 | `launcher_handshake` (LauncherHandshake) |
| 3 | `installation_id` | 10 | `canary_token` |
| 4 | `hwid` | 11 | `operating_system_release` |
| 5 | `operating_system` | 12 | `overwolf_muid` |
| 6 | `cpu_architecture` | | |
| 7 | `language` (Language{minecraft_code}) | | |

`MinecraftIdentity`: 1 `player` (UuidAndUsername), 2 `type`, 3 `authenticator_jwt`,
4 `skins`, 5 `capes`, 6 `attributes`, 8 `created_at` (Timestamp), 9 `name_change`,
10 `owns_bedrock_edition`. `Type` enum used by the client: `TYPE_MOJANG` (legacy) and
`TYPE_MICROSOFT`; the asset client always sets `TYPE_MICROSOFT`. **[LOCAL]**

`GameHandshake` (the game-specific half):

| # | Field | # | Field |
|---|---|---|---|
| 1 | `minecraft_version` (MinecraftVersion{enum}) | 8 | `launch_id` |
| 2 | `lunar_client_version` (LunarClientVersion{git_branch,git_commit,semver}) | 9 | `nvidia_memory` (NvidiaGpuMemory) |
| 3 | `location` (InboundLocation) | 10 | `mesa_memory` (MesaGpuMemory) |
| 4 | `ichor_modules` (repeated string) | 11 | `settings` (repeated ClientSetting) |
| 5 | `installed_mods` (repeated InstalledMod{id,name,version,type}) | 12 | `lunar_client_ui_version` (LunarClientUiVersion) |
| 6 | `modpack` (PlayerModpack) | 13 | `gpu_name` |
| 7 | `gl_extensions` (repeated string) | 14 | `processor_name` |

`LauncherHandshake` covers launcher-only state: 1 `environment`, 2 `session_id`,
3 `updater_stream`, 4 `electron_binaries_type`, 5 `elevated`, 6 `silent_start`,
7 `uptime_since_start`, 8 `started_at`, 9 `build_number`, 10 `git_commit_hash`,
11 `git_short_commit_hash`, 12 `radio_info`, 13 `optimized_ads`, 14 `analytics`,
15 `owahe`, 16 `settings` (repeated LauncherSetting), 17 `safe_storage`. **[LOCAL]**

`SessionIdentifyPush` is the only field of interest for identity bookkeeping: 1 `session_id`
(Uuid). The handler `enrnlywlpvwgrp` stores it on the connection
(`bwpwajiczcwmzt.zmxsfntdobvekb(nykqsalbhkawzg.bhumzptvxvwfnq(sessionId))`). **[LOCAL]**

What a local mock must accept: any `Handshake` with a valid `identity.player`, a
`game_handshake.minecraft_version` and a plausible `lunar_client_version`; everything else is
logged/ignored by the real service. **[INFERRED]**

### 1.4 Authenticator exchange (crypto)

Protocol: `com.lunarclient.authenticator.v1` (`MessageProto`, `ProtocolProto`). Messages:
`HelloMessage{1 identity: UuidAndUsername, 2 initiator}`, `EncryptionRequestMessage{1 public_key, 2 random_bytes}`,
`EncryptionResponseMessage{1 secret_key, 2 public_key}`, `EncryptionFailMessage{1 reason}`,
`AuthSuccessMessage{1 jwt, 2 encrypted_jwt}`. Both directions are wrapped in
`ServerboundWebSocketMessage` / `ClientboundWebSocketMessage` oneofs. **[LOCAL]**

Exact sequence from `uzevifljxxjari`:

1. `onOpen` sends `HelloMessage{identity, initiator}`.
2. Server sends `EncryptionRequestMessage`. Client:
   - parses the RSA key (`oyhirgusedxrcr.kunsdgbmwommgy(publicKeyBytes)`),
   - generates a fresh AES key (`oyhirgusedxrcr.qndslnbsuuxupw()`),
   - computes the SHA-1 server hash over `"" + publicKey + secret` (`oyhirgusedxrcr.iqpyrosuzrxyxz`),
   - fetches the live `Session` (`token`, `profile`),
   - builds `EncryptionResponseMessage{secret_key = RSA(secret), public_key = RSA(random_bytes)}`
     (`oyhirgusedxrcr.qyxjjrkvpsnnxb`).
3. Before sending it, the client calls Mojang session join on a worker:

```java
vwetpqnptfdqrr var5 = hqwtsnaowyimzo.vjiwirzogjihdc().bridge$createMinecraftSessionService();
sqonmrmvogpjfp.leihscwbcnkbvl(() -> {
   if (xqjpvupnwspita.CURRENT >= 1835204627) {
      var5.bridge$joinServer(var1.bridge$getId(), var2, var3);
   } else {
      var5.bridge$joinServer(var1, var2, var3);
   }
});
```

   `var3` is the hex SHA-1 hash, `var2` the access token, `var1` the profile.
4. Server replies `AuthSuccessMessage{jwt, encrypted_jwt}`. The client decrypts
   `encrypted_jwt` with the AES key:

```java
Cipher var3 = Cipher.getInstance("AES/GCM/NoPadding");
var3.init(2, var2, new GCMParameterSpec(128, var1, 0, 12));
return new String(var3.doFinal(var1, 12, var1.length - 12), StandardCharsets.UTF_8);
```

Layout: 12-byte IV prefix, 128-bit tag, minimum 28 bytes total. The plaintext is the
authenticator JWT used on the asset socket. **[LOCAL]**

Error mapping is explicit in `gzolubdgkkidig`: `ForcedUsernameChangeException` and
`UserBannedException` -> "User Banned"/`user_banned`; `InsufficientPrivilegesException` ->
"Multiplayer is disabled. Please check your Microsoft account settings."; rate limiting ->
`"Rate Limited (<ExceptionClass>)"` and log `"Mojang is still rate limiting the session join"`.
The join runs once per connection (`AtomicReference<FutureTask> fljyxteohoobja`); a second
request while one is in flight is rejected with "Authentication is busy. Please try again." **[LOCAL]**

### 1.5 Asset-server RPC envelope

`ServerboundWebSocketMessage`: 1 `request_id` (string), 2 `service` (full protobuf service
name), 3 `method`, 4 `input` (bytes). `ClientboundWebSocketMessage` is a oneof:
1 `rpc_response`, 2 `push_notification` (`google.protobuf.Any`). `WebSocketRpcResponse`:
1 `request_id`, 2 `output`. **[LOCAL]**

RPC channel (`sahaerkfabtmlb`, implements protobuf `RpcChannel`):

```java
int var6 = this.pdmdnxzbvwmese.getAndIncrement();          // starts at 1
ByteString var7 = ByteString.copyFromUtf8(Integer.toString(var6));
ServerboundWebSocketMessage var8 = ...setRequestId(var7).setService(var1.getService().getFullName())
   .setMethod(var1.getName()).setInput(var3.toByteString()).build();
this.mclmvnbajsdmst.put(var7, new ...(service + "." + method, responsePrototype, callback));
this.laalubxwwvzmyj.send(var8.toByteArray());
```

Pending callbacks are a Guava `Cache` with `expireAfterWrite(1, TimeUnit.MINUTES)`; expiry logs
`"Timeout waiting for response to <service.method> caused by <cause>"`. Responses are matched
by `request_id`, invalidated, merged into the response prototype and dispatched. Unknown
request ids log `"Failed to find associated request with ID %s"`. **[LOCAL]**

Inbound push dispatch (`bwpwajiczcwmzt.onMessage(ByteBuffer)`): `RPC_RESPONSE` ->
channel; `PUSH_NOTIFICATION` -> `Any.unpack`:
- `WebSocketRichClosePush` is stored (`jpabkkhzwjpwkm`) and returns before handler lookup;
- `StartPerformanceProfilePush` handled directly;
- otherwise the first registered handler whose class matches is invoked; unknown type logs
  `"Failed to find handler for push notification <typeUrl>"`. Malformed frames log and drop,
  they never throw out of `onMessage`. **[LOCAL]**

### 1.6 Identity / JWT lifecycle

- `lsgphfcvccrohx` is the connection manager: a monotonically increasing `generation`
  (`wdydvkjgdcmtza`) invalidates every stale callback; it owns at most one authenticator
  connection (`jhjywzfcfrtaqx`) and one asset connection (`sqendekmlkniqt`). **[LOCAL]**
- Reconnect JWT reuse: the server may send `reconnect_authenticator_jwt`; before use the
  client checks the `exp` claim (seconds -> millis, `Math.multiplyExact`) and only reuses an
  unexpired token, otherwise it opens a fresh authenticator exchange. **[LOCAL]**
- JWT refresh (`pwnwafdakzzfid`) keeps the current authenticator JWT, refreshes it when a
  request needs a token, and guards every write with a generation check; a superseded refresh
  is closed with `"Superseded authenticator JWT refresh"`. **[LOCAL]**
- The Minecraft `Session` is the root identity: profile id is normalised to dashed form by
  `lsgphfcvccrohx.ilztnlybuzheic` before `UUID.fromString`; the username and access token are
  only used for the join call and the handshake. **[LOCAL]**

### 1.7 Timeouts, heartbeat, reconnect, backoff

| Parameter | Value | Source |
|---|---|---|
| WebSocket connect timeout | 30 000 ms | `super(..., 30000)` in both clients |
| Handshake/auth deadline | 45 s | `schedule(..., 45L, TimeUnit.SECONDS)` |
| Heartbeat period | 30 s fixed rate, first after 30 s | `scheduleAtFixedRate(..., 30L, 30L, SECONDS)` |
| Heartbeat payload | `GameHeartbeatRequest.getDefaultInstance()` | `nlultrfhioovng.gameHeartbeat(...)` |
| Heartbeat gate | only when platform != `genesis` (`lunar.platform` system property) | `rfwbozjnwsyssr(ufyebolrsqjgpg)` |
| Reconnect base (server hint normal/unspecified) | 15 000 ms | `RECONNECT_DELAY_NORMAL -> 15000L` |
| Reconnect base (server hint immediate) | 1 000 ms | `RECONNECT_DELAY_IMMEDIATE -> 1000L` |
| Backoff cap | 120 000 ms | `bkdgjsatziyyni(WebSocketRichClosePush, 120000L)` |
| Backoff growth | `delay = min(delay * 2, cap)` per attempt | `yenvdowsxebvzc()` |
| Jitter | none | no random term in `yenvdowsxebvzc` |
| Close retry | graceful `close(1000, reason)`, forced `closeConnection(1006, reason)` after 2 s | `lkxrvngcrweent` / `caqnmjrrpbxzae` |
| RPC response timeout | 1 min | Guava cache `expireAfterWrite` |
| API HTTP timeout | 10 s connect, 10 s request | `gcioqlbzgaspba` |
| Microsoft auth timeout | 15 s connect, 20 s socket | `MicrosoftAuth.client()` |

Reconnect is driven by `lsgphfcvccrohx.lfmiwyvetomoam()`: when the asset socket is
`DISCONNECTED` and the stored `bkdgjsatziyyni` says `yenvdowsxebvzc()`, it calls
`xgmooftjhdnlyf(jwtState)` and logs `"Reconnecting to the assets server..."`. On close,
`bwpwajiczcwmzt` rebuilds the delay state from the rich-close push, preserving a still-valid
reconnect JWT across the reconnect (`if (var6.znsqdrrmvxvplf().isEmpty() && var7 != null) var6.nczsunefxremcx(var7);`). **[LOCAL]**

The close codes seen in code: `1000` normal, `1006` abnormal. Java-WebSocket's own
connection-lost timeout is never overridden, so the library default (60 s ping interval)
applies. **[LOCAL]**

### 1.8 Service catalogue

All services live in `com.lunarclient.websocket.<name>.v<major>` and are protobuf RPC services
(`com.google.protobuf.Service`) multiplexed over the one socket. The client instantiates a stub
per service in `bwpwajiczcwmzt`. Extract from `javap` on each `*Service$Interface`:

| Service | RPCs | Notable methods |
|---|---|---|
| `analytics.v1.AnalyticsService` | 3 | `recordCounters`, `recordPinnedServerInteraction`, `recordEnabledMods` |
| `apollo.v1.ApolloService` | 1 | `trackFeatureAdoption` |
| `badge.v1.BadgeService` | 2 | `login`, `equipBadge` |
| `chat.v1.ChatService` | 1 | `sendChat` |
| `conversation.v1.ConversationService` | 39 | `login`, `sendConversationMessage`, `loadConversation`, `createConversation`, `getConversations`, `getUploadUrls`, `createGame`/`joinGame`/`startGame`/`makeGameMove` |
| `cosmetic.v2.CosmeticService` | 11 | `login`, `createOutfit`, `updateOutfit`, `deleteOutfit`, `selectOutfit`, `favoriteCosmetic`, `unfavoriteCosmetic`, `loadTabLogos`, `setCosmeticOwnershipVisibility`, `updateLunarPlusColor`, `updateLogoColor` |
| `emote.v1.EmoteService` | 6 | `login`, `useEmote`, `joinEmote`, `getJamPlayback`, `stopEmote`, `updateEquippedEmotes` |
| `friend.v1.FriendService` | 15 | `login`, `broadcastLocationChange`, `broadcastStatusChange`, `broadcastServerKick`, `removeFriend`, `toggleFriendRequests`, `sendFriendRequest`, `addFriendPin`, `setLastSeenVisibility`, `setCountryFlagVisibility`, `setGroupChatInvitePrivacy` |
| `heartbeat.v1.HeartbeatService` | 2 | `launcherHeartbeat`, `gameHeartbeat` |
| `hostedworld.v1.HostedWorldService` | 8 | `login`, `startHostingWorld`, `stopHostingWorld`, `hostedWorldHeartbeat`, `listHostedWorlds`, `preJoinHostedWorld`, `joinHostedWorld`, `confirmHostedWorldJoin` |
| `jam.v1.JamService` | 1 | `login` |
| `language.v1.LanguageService` | 1 | `updateLanguage` |
| `legacyapi.v1.LegacyApiService` | 1 | `recordDeprecatedApiUsage` |
| `liveexperience.v1.LiveExperienceService` | 2 | `loadLiveExperience`, `joinLiveExperience` |
| `logupload.v1.LogUploadService` | 2 | `startLogUpload`, `completeLogUpload` |
| `marker.v1.MarkerService` | 1 | `broadcastNewMarker` |
| `notification.v1.NotificationService` | 5 | `login`, `openNotification`, `markAllNotificationsAsRead`, `openAlert`, `deleteNotification` |
| `paynow.v1.PayNowService` | 2 | `payNowCheckoutOpened`, `payNowCheckoutClosed` |
| `performance.v1.PerformanceService` | 3 | `recordPerfSnapshot`, `startJfrUpload`, `completeJfrUpload` |
| `promotion.v1.PromotionService` | 6 | `login`, `startPromotionView`, `endPromotionView`, `claimOutplayedReward`, `claimRewindPuzzleReward`, `claimPendingReward` |
| `radio.v1.RadioService` | 3 | `login`, `broadcastRadioInfoChange`, `setRadioPlayingVisibility` |
| `screenshot.v1.ScreenshotService` | 3 | `login`, `recordScreenshot`, `setDefaultUploadPrivacy` |
| `server.v1.ServerService` | 4 | `getPlayerCounts`, `checkServerRecommendations`, `getServerRecommendations`, `checkAuthorizedFeatures` |
| `serverdiscovery.v1.ServerDiscoveryService` | 7 | `login`, `discoverServers`, `searchServers`, `loadAutocompleteSuggestions`, `loadServerModal`, `trackSectionNotInterested`, `trackServerJoin` |
| `setting.v1.SettingService` | 2 | `updateLauncherSetting`, `updateClientSetting` |
| `skyblock.v1.SkyblockService` | 1 | `broadcastDungeonUpdate` |
| `socials.v1.SocialsService` | 3 | `login`, `unlinkSocial`, `setSocialsVisibility` |
| `spray.v1.SprayService` | 4 | `login`, `useSpray`, `removeSpray`, `updateEquippedSprays` |
| `store.v1.StoreService` | 5 | `login`, `setIncomingGiftPrivacy`, `getGiftingCampaignProgress`, `listFriendGiftRequests`, `listAllFriendGiftRequests` |
| `subscription.v1.SubscriptionService` | 2 | `subscribeV2`, `unsubscribe` |
| `tebex.v1.TebexService` | 2 | `tebexJsCheckoutOpened`, `tebexJsCheckoutClosed` |
| `wrapped.v1.WrappedService` | 3 | `login`, `recordCounters`, `setLeaderboardVisibility` |

Payload shapes worth noting (field numbers verified in the decompiled generated classes):
- `friend.v1.LoginRequest` and `serverdiscovery.v1.LoginRequest` and `cosmetic.v2.LoginRequest`
  are **empty**: identity is the handshake JWT, not the login body. **[LOCAL]**
- `friend.v1.LoginResponse`: 1 `current_status`, 2 `offline_friends`, 3 `allow_friend_requests`,
  4/5 outbound/inbound friend requests, 6/7 outbound/inbound add requests, 8 `pinned_friends`,
  9 `last_seen_visibility`, 10 `country_flag_visibility`, 11 `online_friends`,
  12 `user_created_at`. **[LOCAL]**
- `cosmetic.v2.LoginResponse`: 1 `logo_color`, 2 `logo_always_show`, 3 `plus_color`,
  4 `available_lunar_plus_colors`, 5 `lunar_plus_free_cosmetic_ids`, 6 `owned_cosmetics`,
  7 `has_all_cosmetics_flag`, 8 `rank_name`, 9 `favorite_cosmetic_ids`, 10 `outfits`,
  11 `outfit_tree`, 12 `artist_tools`, 13 `cosmetic_ownership_visibility`, 14 `tester_tools`,
  15 `discord_rewards`, 16 `discord_tag_rewards`, 17 `available_logo_colors`,
  18 `selected_logo_color`, 19 `plus_hidden`. **[LOCAL]**
- `emote.v1.UseEmoteRequest`: 1 `emote_id`, 2 `emote_metadata`, 3 `emote_soundtrack_url`,
  4 `emote_jam_id`. `emote.v1.LoginResponse`: 1 `owned_emote_ids`, 2 `equipped_emote_ids`,
  3 `lunar_plus_free_emote_id`, 5 `has_all_emotes_flag`, 7 `owned_emotes`,
  8 `equipped_emotes`, 9 `lunar_plus_free_emote_ids`. **[LOCAL]**
- `server.v1.GetPlayerCountsRequest{1 server_ids}` -> `GetPlayerCountsResponse.Server{1 server_id, 2 status, 3 online_count, 4 max_count}`. **[LOCAL]**

### 1.9 HTTP APIs

| Call | Endpoint | Auth | Evidence |
|---|---|---|---|
| Minecraft profile | `GET https://api.minecraftservices.com/minecraft/profile` | `Bearer <mc access token>` | `MicrosoftAuth.profile` **[LOCAL]** |
| Skin upload | `POST https://api.minecraftservices.com/minecraft/profile/skins` | `Bearer <mc access token>`; JSON `{variant,url}` or multipart `variant`+`file` | `SkinUploadService` **[LOCAL]** |
| Name/UUID lookup | `api.minecraftservices.com/minecraft/profile/lookup/{name,<uuid>}` | none | constant pool **[LOCAL]** |
| Texture files | `https://textures.lunarclientcdn.com/file/<hash>` | none | constant pool **[LOCAL]** |
| User appearance | `GET /v1/user/{uuid}/appearance` | none (`x-public: true`) | desk 01 §2, not re-verified in this build **[INFERRED]** |

The jar contains an OpenAPI-generated client (`com.moonsworth.lunar.network.mixin.ApiClient`
and helpers) whose base path is `https://analytics.lunarclientprod.com`; it is the analytics
API surface, not a cosmetic/profile REST client. No generated `AppearanceApi` class exists in
this jar, so the appearance endpoint from desk 01 is either launcher-side or has moved. **[LOCAL]**

Skin response handling: `200` with optional `{message}`; `429` -> "Rate limited by Mojang.
Please try again later."; `{errorMessage: "Could not read image data."|"Invalid skin image"}`
-> invalid URL message; any other non-200 is surfaced with the body. **[LOCAL]**

### 1.10 TLS / pinning

- The generated OkHttp client (`bqylouogphvqef`, mirror `ApiClient.java`) starts with
  `field13/crrqlziclxxtza = true`, which means "use the platform default trust store and
  `OkHostnameVerifier.INSTANCE`". No `CertificatePinner` exists anywhere in the tree.
- Setting that flag false installs an empty `X509TrustManager` (accepts everything) and a
  hostname verifier that always returns true. It is a dev/test switch, not production.
- The WebSocket clients never touch `SSLContext`; Java-WebSocket uses its default
  `SSLSocketFactory`.

Conclusion: **no certificate pinning**; a local mock only needs a certificate the JVM trusts
(or the dev trust-all switch for the HTTP client; the WebSocket path needs a trusted cert).
**[LOCAL]**

### 1.11 Rate limits

No client-side rate-limit constants or token buckets exist in the protocol or socket code.
Observed throttles are server-driven and Mojang-driven: **[LOCAL]**

- RPC callbacks expire after 1 min (a slow server manifests as callback timeout, not a retry).
- One authenticator exchange at a time; one asset connection at a time; one DNS lookup in flight.
- Heartbeat is ~2 requests/min per socket.
- Mojang `joinServer` can return 429; the client logs and surfaces "Rate Limited".
- Reconnect can be throttled by the server via `reconnect_delay` on the rich-close push.

### 1.12 Coverage: our crates vs Lunar

| Capability | Lunar | Our code | Action |
|---|---|---|---|
| Microsoft -> XBL -> XSTS -> MC token -> profile | `MicrosoftAuth` (altmanager), launcher IPC in core | `crates/ojbs-accounts/src/auth.rs` (`authenticate`, `profile_from_refresh_token`, `profile_from_access_token`, SISU cookie path) | keep; add the second token endpoint + client-id detection |
| OAuth client auto-detection (12 known clients, `d`/`t` ticket prefix) | `MicrosoftAuth.KNOWN_CLIENTS` | not present | add to `auth.rs` |
| Device-code flow | `requestDeviceCode` / `pollDeviceCode` (`login.live.com/oauth20_connect.srf`) | not present | add to `auth.rs` |
| Auth proxy | `MicrosoftAuth.setProxy` | not present (ureq default) | optional |
| Lunar `accounts.json` read/write/active | `AccountManager` + `AccountSession` | `crates/ojbs-accounts/src/lunar.rs` (`LunarStore`, `resolve`, `upsert`, `set_active`, atomic save + `.ojbs.bak`) | covered |
| Our own account store | - | `crates/ojbs-accounts/src/store.rs` | covered |
| JWT payload/exp/xuid | `AuthUtil.method3`, `XboxAccountSession` | `crates/ojbs-accounts/src/jwt.rs` | covered |
| Encrypted authenticator JWT (AES-GCM) | `uzevifljxxjari.kujcngxnytcxzt` | not present | add with the socket |
| Reconnect JWT reuse by `exp` | `bkdgjsatziyyni.znsqdrrmvxvplf` | not present | add with the socket |
| Asset-server WebSocket + handshake + RPC | `bwpwajiczcwmzt`, `lsgphfcvccrohx`, `sahaerkfabtmlb`, `pwnwafdakzzfid` | not present (`crates/ojbs-core/src/cosmetics.rs` explicitly notes nothing talks to it) | largest gap |
| Service logins/pushes | 34 services | only Apollo plugin channel (`crates/ojbs-agent/src/apollo_client.rs`) | do a 3-service subset first |
| Skin profile textures | `AccountSession.method6`, `HeadTextureCache` | `crates/ojbs-accounts/src/skins.rs` (parse, download, PNG dims, SHA-256 cache) | covered |
| Skin upload | `SkinUploadService` | not present | small add to `skins.rs` |
| Cookies/SISU | launcher | `crates/ojbs-accounts/src/cookie.rs` | covered |
| Lunar alt manager store | `altmanager.AltStore` | not present | add `lunar_alt.rs` |

**Our implementation should:** keep `ojbs-accounts` as the token/identity authority; add a new
`crates/ojbs-agent/src/asset_server.rs` (or a new `ojbs-asset` crate if the agent's cdylib
constraints bite) that owns the two WebSocket clients, the handshake builder, the RPC channel
and the reconnect state machine; generate the Lunar protos into a new
`crates/ojbs-proto/src/lunar/` module (or a separate `ojbs-lunar-proto`) with `prost`, since
`ojbs-proto` is currently MC-wire-only; add `aes-gcm`, `rsa`, `sha1`, `tungstenite`/
`tokio-tungstenite` and a TLS backend to the workspace when the socket lands.

---

## 2. ALT MANAGER

### 2.1 Two different account systems

There are two, and they must not be conflated: **[LOCAL]**

1. **Launcher-managed accounts** (`com.moonsworth.lunar.client.account.AccountManager`,
   `AccountSession`, `XboxAccountSession`, `MinecraftProfile`, `AccountProfile`). The launcher
   writes the account file and performs OAuth; the game reads it, picks the active account,
   installs the `Session`, and asks the launcher over game IPC to refresh tokens.
2. **In-game alt manager add-on** (`com.moonsworth.lunar.altmanager.*`, shipped as
   `libs/lunar-altmanager.jar` 25 KB). Its own JSON store, its own MicrosoftAuth, and a
   reflection-based session swap. This is the RSHIFT menu.

### 2.2 Launcher accounts file

Primary path: `<mcDataDir>/settings/game/accounts.json`. `AccountManager.method6()` first
checks `ThreadModuleDump48.field25 + "/accounts.json"` (which is
`<.lunarclient>/settings/game`, from `field25 = var0.resolve("game")`), creating it if absent,
and falls back to `<mcDataDir>/launcher_accounts.json` (`method5()`). **[LOCAL]**

Schema (written by `AccountSession.method1` + `AccountManager.method1`):

```json
{
  "mojangClientToken": "<legacy client token>",
  "activeAccountLocalId": "<localId>",
  "accounts": {
    "<localId>": {
      "accessToken": "eyJ...",
      "accessTokenExpiresAt": "2026-12-17T22:04:26.002Z",
      "avatar": "<optional>",
      "eligibleForMigration": true,
      "hasMultipleProfiles": false,
      "legacy": false,
      "persistent": true,
      "userProperites": [],
      "localId": "<uuid-ish>",
      "minecraftProfile": { "id": "<32 hex>", "name": "<player>" },
      "refreshToken": "M.C...",
      "remoteId": "<xuid>",
      "type": "Xbox",
      "username": "<player>"
    }
  }
}
```

`AccountProfile.load` reads exactly `avatar`, `eligibleForMigration`, `hasMultipleProfiles`,
`legacy`, `persistent`, `userProperites` (sic - typo is in the product). `AccountType` is
`MOJANG("Mojang", TYPE_MOJANG)` (deprecated) or `XBOX("Xbox", TYPE_MICROSOFT)`. **[LOCAL]**

### 2.3 Session install

`AccountSession.method7()`:

```java
Ref.method3().bridge$setSession(
   Bridge.method8().method17(profile.getName(), profile.getId(), accessToken, "msa"));
```

That is, the live `Minecraft.session` is replaced with a `Session` whose session type is
`"msa"`. There is no restart; the next server join uses the new token. **[LOCAL]**

### 2.4 Refresh and lifecycle (core)

`AccountManager` subscribes to `EventEverySecond`:

- current account exists, is not loading, has not tried refreshing;
- if the access token is expired: mark tried, ask the launcher
  (`AuthUtil.method2` -> game IPC `refreshAccount(uuid)`), clear the flag on reply, reload;
- on success reload the store, on failure mark invalid.

Load-time cleanup (`method13`): every account that is not `AccountType.XBOX` is removed
("Removing %s because it is not an XBOX account."), and duplicates with the same profile id are
collapsed. Accounts whose token `iat` is more than 14 days in the future are considered invalid
(`"Account [%s] was invalid (2)"`). **[LOCAL]**

`AuthUtil.method2` builds a `RefreshAccountRequest{ uuid }` and sends it over the launcher
WebSocket; error enum: `MISSING_REFRESH_TOKEN`, `NOT_PURCHASED_MINECRAFT`,
`ACCOUNTS_FILE_EMPTY`, `LAUNCHER_NOT_OPEN`, `UNKNOWN`. **[LOCAL]**

### 2.5 In-game alt manager store

`AltStore` (`com.moonsworth.lunar.altmanager.AltStore`), path
`new File(mc.mcDataDir, "lunar/altmanager.json")`. Plain JSON array, pretty-printed, no
encryption. Entry (`AltAccount`):

| Field | Type | Meaning |
|---|---|---|
| `username` | string | Minecraft name |
| `uuid` | string | profile UUID, or offline UUID |
| `accessToken` | string | MC access token (`"0"` for cracked) |
| `refreshToken` | string | Microsoft refresh token (`""` for cracked) |
| `cracked` | boolean | offline account |
| `lastUsed` | long | epoch millis, list is sorted descending |

Offline UUID is the vanilla formula:
`UUID.nameUUIDFromBytes(("OfflinePlayer:"+name).getBytes(UTF_8)).toString().replace("-","")`.
Name validation: `^[A-Za-z0-9_]{3,16}$`. A random name generator exists
(`Adjective+Noun+2digits`, 50 attempts, then `Player<1000-9999>`). The list is guarded by
`synchronized` methods; IO failures are swallowed (`catch (IOException ignored)`). **[LOCAL]**

UI: RSHIFT toggles `GuiAltManager`; buttons add cracked, refresh login, access-token login,
device login (`GuiDeviceLogin`). `SessionSwitcher.apply`:

```java
Session session = account.isCracked()
        ? new Session(name, uuid, "0", "legacy")
        : new Session(name, uuid, accessToken, "mojang");
```

then reflects into `Minecraft.session` by name, falling back to a field whose type is
`Session`. **[LOCAL]**

### 2.6 Microsoft auth used by the alt manager

`MicrosoftAuth` constants:

- token endpoints: `https://login.live.com/oauth20_token.srf` (v1) and
  `https://login.microsoftonline.com/consumers/oauth2/v2.0/token` (v2);
- device code: `POST https://login.live.com/oauth20_connect.srf` with
  `client_id=00000000402b5328`, `scope=service::user.auth.xboxlive.com::MBI_SSL`,
  `response_type=device_code`;
- XBL: `https://user.auth.xboxlive.com/user/authenticate`, `RpsTicket=<prefix>=<msa>`,
  `RelyingParty=http://auth.xboxlive.com`, `AuthMethod=RPS`, `SiteName=user.auth.xboxlive.com`;
- XSTS: `https://xsts.auth.xboxlive.com/xsts/authorize`, `SandboxId=RETAIL`,
  `RelyingParty=rp://api.minecraftservices.com/`;
- MC: `https://api.minecraftservices.com/authentication/login_with_xbox`
  (`identityToken: "XBL3.0 x=<uhs>;<xsts>"`);
- profile: `https://api.minecraftservices.com/minecraft/profile`.

Known OAuth clients (`KNOWN_CLIENTS`, name/client_id/ticketPrefix): Mojang
`00000000402b5328` (`t`), Prism `c36a9fb6-...`, **Lunar `4358653d-21f6-4697-96bb-7963ff974196`**
(`d`), LabyMod, PolyMC, Technic, IAS `54fd49e4-...`, Rise, Essentials, HMCL, LiquidBounce, KSYZ.
Refresh tries every client against v2 then v1 until one accepts. `normalizeToken` strips a
`user:token`-style prefix when the prefix has no dot and is <= 32 chars. **[LOCAL]**

### 2.7 Compare with `crates/ojbs-accounts`

| Alt-manager capability | Lunar | Ours | Note |
|---|---|---|---|
| JSON account list | `altmanager.json` (list, plaintext) | `lunar.rs` for `accounts.json` (map, plaintext), `store.rs` for ours | different schema; ours is the launcher one |
| Offline/cracked accounts | `cracked:true`, offline UUID | `AccountKind::Offline` exists | ours has no UI/flow, only classification |
| Legacy Mojang type | `AccountType.MOJANG` deprecated | `AccountKind::Mojang` | covered as data |
| Microsoft refresh | `MicrosoftAuth.login` + core launcher refresh | `auth.rs` `profile_from_refresh_token` | ours is direct MSA, not launcher IPC |
| Device login | device code in `GuiDeviceLogin` | absent | add |
| Session swap in memory | `SessionSwitcher` reflection | absent (ours edits files) | only needed for an in-game agent |
| Token rotation | `AltStore.addPremium` updates tokens | `LunarStore::update_from_profile`, `AccountStore::update_tokens` | covered |

**Our implementation should:** add `crates/ojbs-accounts/src/lunar_alt.rs` implementing
`AltStore`'s JSON array (same field names, offline UUID, 3-16 name rule) so `ojbs-accounts`
can import and merge that file as well; keep `lunar.rs` for `accounts.json`. Add device-code
login to `auth.rs`. Session swapping belongs in `crates/ojbs-agent` (JNI field write), not in
`ojbs-accounts`.

---

## 3. REPLAY MOD ("REWIND")

### 3.1 Module layout

The replay feature in the base jar is a set of Mixins into the separate ReplayMod/ReplayStudio
libraries; the editor, export and GUI code lives in `src/reference/.../client/replay/**`.
Version-specific mixins exist for 1.8 and 1.12 (`replaymod/forge/v1_8`, `v1_12`), and the mixin
configs are per version (`mixins.ichor.replaymod.v1_8.json`). ReplayStudio itself is not in
`lunar-bundled-libs.jar`, so it ships as a separate Ichor module. **[LOCAL]**

Hook points seen in the main tree (`client/replay/replaymod/mixin/*`): `ReplayHandler`,
`CameraEntity`, `ClassicCameraController`, `GuiPathing`, `GuiRecordingOverlay`,
`VanillaGuiScreen`, `AbstractGuiElement`, `FullBrightness`, `ReplayModMixinConfigPlugin`; plus
accessors for `ConnectionEventHandler`, `PacketListener` and `ReplayHandler` in the forge
v1_8/v1_12 variants. Packet capture wraps `PacketListener` and turns packets into replay
events (`ClientboundPacketEventFactory.method1/2` builds `EventPacket(packet, null,
CLIENTBOUND, CONFIGURATION|PLAY)`). **[LOCAL]**

### 3.2 File container

A `.mcpr`-style zip. `RewindFileReader` opens it as a `ZipFile` and:

- `metadata.json` -> `Rewind2` metadata;
- `packets.dat` -> main stream (`ZipEntryLocator` finds the entry inside the zip, then
  `SeekableByteChannelLoader` exposes just that entry's bytes for seeking);
- `snapshots/<id>/packets.dat` -> keyframe streams (each snapshot has its own directory and
  metadata entry);
- `packs/` -> resource packs extracted to a cache dir under `rewind/.packs/<replay id>/`,
  with a canonical-path check against zip-slip (`"Skipping invalid pack entry "`).

Runtime directories (`RewindPaths`): `<mcDataDir>/rewind/{.record,.packs,rewinds/<mc version>,projects,videos,screenshots}`;
`rewinds/<version>/.thumbnails`; FFmpeg under the Lunar constants dir. **[LOCAL]**

### 3.3 Metadata schema

`com.moonsworth.lunar.client.framework.feature.rewind.mixin.Rewind2` (`@SerializedName` names):

| Field | Type | Default |
|---|---|---|
| `id` | UUID | random |
| `recorderVersion` | int | 0 |
| `rewindProtocolVersion` | int | 0 |
| `minecraftVersion` | string | `"Unknown"` |
| `minecraftProtocolVersion` | int | -1 |
| `duration` | long | -1 |
| `timestamp` | long | -1 |
| `markers` | List<Long> | empty |
| `snapshots` | TreeMap<Long, SnapshotData> | empty |
| `playerName` | string | `"Unknown"` |
| `playerUUID` | UUID | null |
| `locations` | Map<String,String> | ordered |
| `shadow` | boolean | false |
| `externalMods` | Map<String,String> | empty |
| `mainCompression` | RewindType | ZLIB |
| `snapshotsCompression` | RewindType | ZLIB |

An older, smaller metadata class also exists for the ReplayMod-compatible path
(`ReplayMetadata{minecraftVersion, minecraftProtocolVersion, externalMods}`), which is what a
`.mcpr` consumer expects. **[LOCAL]**

### 3.4 Packet stream framing

`RewindFileReader.method3` is the exact reader. Per packet:

```
varint  compressedLength
[varint uncompressedLength]        // only when compression type stores it
bytes   compressedLength          // compressed payload (or raw for ZLIB-less paths)
2 bytes                          // seek-back record used for reverse playback
```

then the payload is decompressed and parsed as:

```
varint  packetId                 // index into ReplayPacketRegistry group metadata.method3()
body    packetId-specific
```

Compression enum `RewindType`: `ZLIB("zlib", false)`, `ZSTD("zstd", true)`, `LZ4("lz4", true)`,
`DYNAMIC("dynamic", true, size -> size >= 2^16 ? ZSTD : LZ4)`. `RewindPaths.field14 = 65536` is
the dynamic threshold. The writer used by the base jar is `ReplayCompression`:
`new Deflater(1)` (fastest) with an 8 KB buffer, static synchronized deflater/inflater instances,
ended by a shutdown hook. **[LOCAL]**

### 3.5 Packet registry (group 0)

`ReplayPacketRegistry` group 0, ordinal = id on disk. 50 entries, in order:

`TickMarker, RawNetwork, Position, RelativePosition, Look, SnapshotStart, SnapshotEnd,
HeldItem, SwingHand, SetSprinting, OpenInventory, OpenChat, CloseScreen, MovementInput,
ScreenAlignment, CursorPosition, MouseInput, Nameplate, PlayerAnimation, UseItemOnBlock,
UseItem, SetPaused, StartUsingItem, StopUsingItem, ResetLevel, ServerPack,
ProtobufMessage, Keybind, SettingValue, ModuleConfig, ButtonState, HudPosition,
Disconnect, MouseWheel, PickBlock, DropItem, MessageSignature, WorldBorder,
ServerHologram, Waypoint, Beam, ClientPack, ServerSettingOverride, AttackStrength,
Location, SnapshotLoad, Attack, HypixelLocation, ClickHandler, ItemSwap`.

`RawNetworkPacket` is the generic Minecraft-packet carrier: `varint id`, `byte[] data`,
`PacketDirectionBridge` enum by ordinal, `ConnectionProtocol` enum by ordinal; on replay it
reconstructs the packet via `Bridge.method59().method1(direction, protocol, id, buffer)`.
**[LOCAL]**

### 3.6 `ByteBufLoader` bounds

ReplayMod's own `ByteBuf` wrapper, used for every read: string length > 32767 throws
`DecoderException("String length is longer than maximum allowed (...)")`; byte arrays capped at
`min(readableBytes, 327670000)`; varint lists/arrays capped at `min(readableBytes, 32767)`;
long arrays at `min(readableBytes/8, 32767)`; enums are read/written by ordinal through a
`ClassValue<Enum<?>[]>`. These caps are the parser's whole safety story and should be copied
verbatim in any Rust reader. **[LOCAL]**

### 3.7 Recording and playback

Recording state: `RECORDING`, `PAUSED`, `STOPPED`. Environments: `LIVE_EXPERIENCE("liveExperience")`,
`HOSTED_WORLD("hostedWorld")`, `SINGLEPLAYER("singleplayer")`, `MULTIPLAYER("multiplayer")`.
`RecorderConstants` defines five constants (0,1,2,3,3) used as stream markers. Keybinds
recorded: `TAB`, `ZOOM`, `F1`. Audio can be captured as PCM (`AudioSampleFormat`) and music
tracks are part of the timeline. Playback reconstructs the world from `RawNetworkPacket`s plus
Lunar-side events (position, look, mouse, module config, HUD position, waypoints, beams,
holograms) so the replay does not depend on the server.

### 3.8 Feature parity checklist

| Feature | Lunar | We would need |
|---|---|---|
| Replay container read/write | yes (zlib/zstd/lz4/dynamic) | zip + varint + deflate; zstd/lz4 optional |
| Packet stream seek/reverse | yes (2-byte record + snapshots) | snapshot index + per-packet length table |
| Raw MC packet capture | yes (PacketListener hook) | hook in our agent transformer for `PacketListener`/`NetworkManager` |
| Lunar event capture | ~50 dedicated packets | only if we replay Lunar HUD/cosmetics |
| Playback world reconstruction | yes | packet injection into a fake `NetHandlerPlayClient` |
| Editing timeline / keyframes | yes | out of scope initially |
| Video export (FFmpeg) | yes (`ExportSettings`, `FFmpegDownloader`) | out of scope initially |
| Audio capture | yes | out of scope initially |

**Our implementation should:** start with a read-only decoder in a new
`crates/ojbs-agent/src/replay.rs` (or `ojbs-core`) that parses `metadata.json` and
`packets.dat` and yields typed events for group 0 ids 0-5 (tick, raw packet, position,
relative position, look, snapshot markers); that alone enables a replay viewer and a test
corpus. Writing and the editor come later. Copy `ByteBufLoader`'s caps exactly.

---

## 4. MULTIVERSION: `v1_7` AND `v1_12`

### 4.1 What they are

Both packages are compatibility seams for Lunar's other Minecraft targets, not part of the
1.8.9 feature set. **[LOCAL]**

- **`com.moonsworth.lunar.v1_7`** (20 files in the reference mirror, 1 in the main tree): OptiFine
  1.7.10 seams. `@Mixin(Config.class)` overwrites `checkDisplayMode` (fullscreen/desktop
  display handling), plus `FontRendererMixin` (22 KB, the largest), `ConnectedPropertiesMixin`,
  `CustomColorizerMixin`, `CustomSkyMixin`, `ShadersMixin`, `EntityRendererMixin`,
  `GuiVideoSettingsMixin`, `ItemRendererOFMixin`, `RenderPlayerOFMixin`, `MinecraftMixin`,
  `AbstractTextureMixin`. Wrapper classes under `v1_7/optifine/wrapper` adapt OptiFine calls.
- **`com.moonsworth.lunar.v1_12`** (10 files in the main tree, more in reference): Forge 1.12.2
  seams. `NetHandlerPlayClientMixin` overwrites `handleJoinGame` (recreates
  `PlayerControllerMP`/`WorldClient`, sends `MC|Brand`), `C00HandshakeMixin`,
  `ClientBrandRetrieverMixin`, `FMLClientHandlerMixin`, `ForgeHooksClientMixin`,
  `GuiIngameForgeMixin` (17 KB), `GuiScreenMixin`, `GuiUtilsMixin`, `KeyBindingMixin`,
  `NetHandlerPlayClientMixin`, `ServerPingerMixin`, `ServerListEntryNormalMixin` (disables
  Forge's server-list description enhancement).

### 4.2 Does the 1.8.9 path depend on them?

**No.** Evidence: **[LOCAL]**

- Mixin configs are version-suffixed. Present: `mixins.legacy_bridge_{v1_7,v1_8,combined}.json`,
  `mixins.legacy_forge_{v1_12,v1_8}.json`, `mixins.legacy_lunar_{v1_7,v1_8,v1_12}.json`,
  `mixins.legacy_optifine_{v1_7,v1_8,combined}.json`, `mixins.ichor.forge_{v1_8,v1_12}.json`,
  `mixins.ichor.replaymod_{v1_8,v1_12}.json`. A 1.8.9 launch only registers the `_v1_8` sets.
- The `_combined` variants are deliberately soft: `mixins.legacy_optifine_combined.json` has
  `"required": false` and `"injectors": {"defaultRequire": 0}`, so their mixins may be absent
  without failing the launch. The per-version files set `"required": true` and
  `defaultRequire: 1`.
- `Ref.MC_VERSION` is an integer ordinal from `Config.method36(pipeline...method6()).getOrdinal()`;
  every `Ref.MC_VERSION >= N` check in shared code gates a version-specific behaviour, and
  `v1_7`/`v1_12` code is reached only through their own mixin sets.
- `YggdrasilAuthServiceFactory` branches on `Ref.MC_VERSION >= 19` (1.12+ constructor differs),
  which shows the same gating pattern rather than a cross-version dependency.

### 4.5 Version gates

`com.moonsworth.lunar.loader.mixin.VersionGateEvaluator.method1(AnnotationNode, Config)`
implements `@VersionGate` semantics: `min`/`max` are enum ordinals (or strings resolved through
`Config.get`), `value` is a list, `inverted` flips the list test, `onReturn` short-circuits to
true. The evaluator is the loader-side check that keeps a mixin from applying to the wrong
Minecraft version. **[LOCAL]**

**Our implementation should:** nothing. We target 1.8.9 only; porting `v1_7`/`v1_12` seams
would only matter if a second MC target is added. Keep the version-gate idea (a single
`mc_version` constant gating hooks) in `crates/ojbs-agent/src/transformer.rs`.

---

## 5. LOADER / FORGE / ICHOR (DELTA OVER DESK 41)

Desk 41 covers the loader chain, transformer API, mixin usage and the OptiFine xdelta path.
What is new here: exact pipeline stage order, mixin-config registration, Forge mod discovery,
binary patches, the Forge transformer hook, and what security checks do and do not exist.

### 5.1 Pipeline stage order

`com.moonsworth.lunar.loader.PipelineStage` (implements `IchorStage`), in ordinal order:
`PRE_INIT, PRE_FORGE_PATCH, PRE_OPTIFINE_PATCH, FORGE_PATCH, OPTIFINE_PATCH,
POST_FORGE_PATCH, POST_OPTIFINE_PATCH, INIT, INITIAL_REMAP, POST_REMAP, OMNIMIXIN_PROCESSING,
EXTERNAL_REMAP, ACCESS_WIDEN, PRE_META_MIXIN, META_MIXIN, POST_META_MIXIN, PRE_MIXIN,
MIXIN, POST_MIXIN, FINAL`. **[LOCAL]**

Properties: `META_MIXIN(true, true)` and `MIXIN(true, false)` have a mixin runtime;
`shouldUseClassBytes()` is true only before `POST_FORGE_PATCH` (after that the class is loaded
through the Forge/launchwrapper pipeline). `getApplicableStages(from, to)` clamps the range
(default `INIT..FINAL`).

### 5.2 Mixin config registration

`com.moonsworth.lunar.loader.mixin.MixinConfigLoader implements IchorLoader`, constructed with
`(IchorStage stage, Function<Config,String> configName, BiConsumer<IchorTransformer,Config> extra)`.
It rejects stages without a mixin runtime (`"InjectPhase must be a mixin stage"`), and on load
registers a `ConfigRegistrationTask` that, when the stage matches, calls
`mixinInternal.registerMixins(List.of(configName.apply(config)))`. This is the mechanism that
turns the version-suffixed JSON files into active mixin sets. **[LOCAL]**

### 5.3 Forge mod discovery

`com.moonsworth.lunar.forge.ForgeModMixinScanner extends Ichor5Handler_2` reads each Forge mod
jar and extracts:

- `META-INF/MANIFEST.MF`: `MixinConfigs:`, `TweakClass:` (ignored when it is
  `org.spongepowered.asm.launch.MixinTweaker`), `FMLCorePlugin:` (registered through
  `Ichor6Iterator.method4`), `ForceLoadAsMod:`, `FMLCorePluginContainsFMLMod:`, `TweakOrder:`,
  `ModSide:`;
- `META-INF/mods.toml`: `version=`;
- any `*refmap*.json`: parsed and added to the refmap list;
- every `.class`: ASM scan for the `Lnet/minecraftforge/fml/common/Mod;` annotation to find the
  main mod class (warns `"ForgeMod %s does not have a main class!"` when absent).

`ModMixinLoader` is the base class that ties a mod's mixin configs to a `PipelineStage.MIXIN`
handler. **[LOCAL]**

### 5.4 Binary patches

`com.moonsworth.lunar.forge.ClassPatch` is a patch record read from a `DataInputStream`:

```java
input.readUTF();                                  // patch name
sourceClassName = input.readUTF().replace('.', '/');
targetClassName = input.readUTF().replace('.', '/');
hasChecksum = input.readBoolean();
checksum = hasChecksum ? input.readInt() : 1;      // Adler32
int len = input.readInt(); patch = new byte[len]; input.readFully(patch);
```

`method2(byte[] original)` applies `new Bootstrap2().patch(original, patch)`. When the debug flag
`Ichor6Impl.field4` is on, it recomputes Adler32 and prints `CORRECT CHECKSUM` / `WRONG CHECKSUM`
- a diagnostic, not an enforcement gate. `ClassPatchRegistry` maps source -> target class names
and, when inner-class numeric suffixes differ (`Outer$1` vs `Outer$2`), records a re-rename so
nested classes stay consistent. **[LOCAL]**

### 5.5 Forge transformer hook

`com.moonsworth.lunar.forge.ForgeTransformerHook implements IchorInjection`, active at
`PipelineStage.POST_FORGE_PATCH`. It lazily pulls the Forge `IClassTransformer` list from the
launch classloader and re-runs each transformer over classes that Ichor is processing, with a
skip set for classes already handled (`Ichor6Iterator.field4`) and per-class dedupe
(`ConcurrentHashMap`-backed set). This is how Lunar's patches apply *inside* Forge's existing
transform chain instead of beside it. **[LOCAL]**

### 5.6 Fabric hooks

`com.moonsworth.lunar.loader.Ichor2Iterator implements IchorInjection` targets
`net/fabricmc/loader/FabricLoader`, `FabricLoaderImpl`, `ModCandidateImpl`,
`ModCandidateFinder`, `GamePatch`; it widens access (public) on the class, constructors,
`createBuiltin*`, and the `INSTANCE` field, and declares `Ichor4Type2.ADVENTURE`. This is the
Fabric-side equivalent of the Forge hook. **[LOCAL]**

### 5.7 Dependency mirrors

`com.moonsworth.lunar.config.ConfigType` is a Maven mirror list used to resolve game
libraries: `FABRIC_MAVEN(https://maven.fabricmc.net/)`,
`MOJANG_LIBRARIES(https://libraries.minecraft.net/)`,
`MAVEN_CENTRAL(https://repo1.maven.org/maven2/)`, and their Lunar caches
`https://maven-cache.lunarclientcdn.com/{maven.fabricmc.net,libraries.minecraft.net,repo1.maven.org/maven2/}`.
`download("group:artifact:version[:classifier]", root)` builds the maven path, verifies the
existing file with `FileHashUtils.method1`, and otherwise tries each mirror in order. **[LOCAL]**

### 5.8 Security checks: what exists and what does not

Exists: **[LOCAL]**
- Handshake identity and anti-abuse fields: `hwid`, `installation_id`, `canary_token`,
  `overwolf_muid`, `launch_id`, OS/arch/language, installed mods and Ichor module names.
- Mojang session `joinServer` before the authenticator will issue a JWT, and AES-GCM for the
  returned JWT.
- The `production` build flag (`lunarBuildData.txt`) that disables service overrides and
  drives the dev/prod endpoint switch.
- Mixin/version gates and `defaultRequire` counts so a wrong-version mixin cannot silently apply.

Does not exist: **[LOCAL]**
- No jar signature verification anywhere in `loader` or `ichor` (grep for
  `signature|verify|checksum|tamper` returns only ASM/type-signature hits). The binpatch
  checksum is Adler32 and only printed under a debug flag.
- No certificate pinning (see 1.10).
- No client-side rate limiting.

**Our implementation should:** mirror the stage ordering idea in
`crates/ojbs-agent/src/transformer.rs` (one ordered enum, class bytes before the Forge-style
stage, remap -> widen -> mixin), keep version gates as data, and not copy the binpatch format:
we own our patches as source. `ConfigType`'s mirror list is only useful if `ojbs-launch` ever
resolves Maven libraries.

---

## 6. Prioritized build order (top 8)

| # | Item | Size | Why first | Where |
|---|---|---|---|---|
| 1 | Lunar proto module: handshake, authenticator, protocol envelopes | S | everything else depends on the message types | new `crates/ojbs-proto/src/lunar/` or `ojbs-lunar-proto` with `prost` |
| 2 | WebSocket transport + reconnect state machine (generation counter, 15 s/1 s base, x2 to 120 s cap, no jitter, 45 s deadline, 30 s heartbeat) | M | the core of the asset bus | `crates/ojbs-agent/src/asset_server.rs` |
| 3 | Authenticator exchange: Hello -> RSA/AES -> joinServer -> AES-GCM JWT decrypt | M | required before any RPC | same module, crypto in `ojbs-accounts` (`auth.rs` helpers) |
| 4 | RPC channel + rich-close/JWT refresh | S | makes services usable | `asset_server.rs` |
| 5 | Three-service subset: `heartbeat`, `cosmetic.v2.login`, `emote.v1.login` | S | proves the bus end to end | `asset_server.rs` |
| 6 | Alt manager parity: `altmanager.json` import + device-code login | S | closes the account-management gap | `crates/ojbs-accounts/src/lunar_alt.rs`, `auth.rs` |
| 7 | Replay read-only decoder (metadata + packets.dat + group-0 ids 0-5) | M | unlocks replay viewing and a corpus | `crates/ojbs-agent/src/replay.rs` |
| 8 | Replay writer + snapshot keyframes | L | full parity; only after 7 proves the format | same |

Skin upload is a one-function add (`POST /minecraft/profile/skins`) and can ride along with #6.

## 7. Intentionally out of scope

- The complete 34-service catalogue and every push type: only a 3-service subset is planned
  here; the rest are catalogued in 1.8 for later.
- Apollo protobuf re-catalog: desks 03/53/63 already own it; `apollo_client.rs` is the in-game
  channel, not the asset server.
- Replay editor UI, keyframe timeline, video/audio export and FFmpeg download.
- Porting `v1_7`/`v1_12` seams: we target 1.8.9 only.
- Launcher internals (Electron, updater, game IPC): desk 43 owns them.
- Hosted worlds, live experiences, store/gifting, conversation/chat, SkyBlock server data.
- Live-service testing against production, protocol fuzzing, and any attempt to defeat
  server-side authorization: the Lunar JWT is issued only after a valid Minecraft session.
- Anti-cheat internals and server-side Apollo authorization: out of this desk.
