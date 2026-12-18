# 31 · Lunar server ping & server list RE (1.8.9)

Desk: read-only reverse engineering of how 1.8.9 Lunar pings, enriches and draws servers.
Inputs: `%TEMP%\lunar-re` (lunar.jar classes), `%TEMP%\mc189` (vanilla 1.8.9), `%TEMP%\lunar-src`, `research/09`, `research/17`, `research/21`.
Tags: **[LOCAL]** = read out of shipped bytes/source on this machine; **[INFERRED]** = not directly present in bytes, derived or carried from general knowledge.

Tooling note: no `javap` on this machine; bytecode was read with Vineflower 1.11.1 (JRE 17 from `~/.lunarclient/jre`) and a constant-pool dump script. Class names below keep their obfuscated ids, with the role named.

---

## 1. Class map

### 1.1 In-game server list (lunar.jar, package `knhbakrabtjpmx`)
| Class | Role | Evidence |
|---|---|---|
| `knhbakrabtjpmx.aedvujxjqwfcdl.mzxmbyidgvhqcc` | marker interface for the "server" feature modules (`@AutoService`) | [LOCAL] cp dump |
| `...cozxcfjlhatwtv.vnkbbwesvournp.gswxugqbkmmkti` | **transfer + ping module** (`super("transfer","Transfer")`): handles `TransferRequest`, `PingRequest`, replies `TransferResponse`, `PingResponse` | [LOCAL] decompiled, `dec-servers/.../gswxugqbkmmkti.java` |
| `...vnkbbwesvournp.mqhxqmiapmfogy` | per-address ping holder: `completed`, `timedOut`, `deadlineMs`, `serverData` | [LOCAL] via `gswxugqbkmmkti` calls `mgiddadyamicsi()` (deadline), `brwqwyhapxfzvj(true)` (timeout), `ufknazwbidabow(true)` (done), `wrhicoxfjhlnqm(ServerData)` |
| `knhbakrabtjpmx.aedvujxjqwfcdl.omfzrcblxqmhyp` | base module (name, `handle(packetClass, consumer)`) | [LOCAL] decompile |
| `com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.wnbulamlzdofdx.dswasrvdbotaxy` | **ServerData** (1.8.9 `ServerData` patched): `bridge$serverIP()`, `bridge$get/setPingToServer()J`, `bridge$getServerName()/setLunarServer(String)`, `getLunarServer()`, `bridge$getBase64Icon()`, `bridge$getPopulationInfo()`, `bridge$set/getPingCallback(LongConsumer)`, `bridge$isPinned/setIsPinned/setPinnedClicked`, `bridge$disable/enableResourcePack`, `bridge$init(String)` | [LOCAL] cp dump |
| `...dqzijtbjmcqnnv.hgdaycbdwtbxyh` | game facade touching server data: `bridge$load`, `bridge$add`, `bridge$save`, `bridge$containsUnpinnedAddress`, `bridge$connect(ServerData, Screen)`, `bridge$submit` | [LOCAL] cp dump |

### 1.2 Saved-server persistence
| Class | Role | Evidence |
|---|---|---|
| `com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.huqjjwamocswtm.sqhzxbhlpiyhbb.soaabmgksjzyko.rfhyvwpofwtcwo` | reads/writes vanilla **`servers.dat`** under `bridge$getMcDataDir` | [LOCAL] cp dump (`'servers.dat'`) |
| `...ptqluowbnpxkso.milowmzucvzuhw` | server-discovery client + save/connect glue: `"Saved  to your servers!"`, `"Server is already saved"`, `bridge$setIsPinned`, `bridge$connect`, `bridge$add/save`, `bridge$containsUnpinnedAddress` | [LOCAL] decompile `dec-servers` + cp dump |

### 1.3 Custom server browser (ServerDiscovery)
| Class | Role | Evidence |
|---|---|---|
| `com.moonsworth.lunar.client.fe...ptqluowbnpxkso.vaqzwhlfjbrpde` | interface of the discovery service client | [LOCAL] cp dump |
| `...ptqluowbnpxkso.milowmzucvzuhw` | login state (`DISCONNECTED/READY`), `discoverServers`, `searchServers`, `loadAutocompleteSuggestions`, `loadServerModal`, `trackSectionNotInterested`, `trackServerJoin`, push `ServerSectionCardsPush` | [LOCAL] decompile |
| `com.lunarclient.websocket.serverdiscovery.v1.*` | generated protobuf/gRPC for the service | [LOCAL] `ServiceProto` embedded proto text |
| `com.moonsworth.lunar.client.ssmpdelqclmntm.qjjiqaqkupayru.attpxcwidgznrj` | **UI model of a server card** (`@SerializedName`) | [LOCAL] cp dump |
| `com.lunarclient.websocket.serverdiscovery.v1.ServerCard` | wire model | [LOCAL] cp dump |
| `com.lunarclient.websocket.serverdiscovery.v1.ServerGameType` | `name`, `emoji` | [LOCAL] cp dump |

### 1.4 ServerMappings identity
| Class | Role | Evidence |
|---|---|---|
| `com.moonsworth.lunar.speuoirgwynezt.ef...xqieiopegiuhib.tyidlsjfwmbqod` | `GameRewindRecordingLocation` JSON model with `server_mappings_id`, `live_experience_id`, `ip`, `name` | [LOCAL] cp dump |
| `...xqieiopegiuhib.zfrqdqtxwctsju` | `BaseGameEventLocationPublicServer` with `server_mappings_id`, rich-status fields | [LOCAL] cp dump |
| `com.moonsworth.lunar.client.util.kmwjbnglnchxtq` | friend/online status JSON: `serverMappingsId`, `serverName`, `richStatusGameName`, `colors.primary/secondary` (`#%06X`) | [LOCAL] cp dump |

### 1.5 Ping worker / thread model
| Fact | Value | Evidence |
|---|---|---|
| Transfer/ping executor | `Executors.newCachedThreadPool(new DefaultThreadFactory("lunar-client-transfer-thread", true))` (daemon) | [LOCAL] `gswxugqbkmmkti.java:46` |
| Max addresses pinged per request | `10` | [LOCAL] `:44`, `:118`, `:132` |
| Per-address deadline | `3000L` ms (`System.currentTimeMillis() + 3000`) | [LOCAL] `:45`, `:113` |
| Tick pump | `lhnfdfzmdrjlnl.bridge$tick()` on every module tick when `xqjpvupnwspita.CURRENT >= 1835204615` | [LOCAL] `:171-174` |
| Timeout/cleanup | entries past deadline marked timed-out; when none are pending the response is sent and the map entry removed | [LOCAL] `:176-198` |
| Private address guard | loopback and site-local addresses refused (timeout immediately) | [LOCAL] `:141`, `:275-277` |
| Vanilla ping pool | `ScheduledThreadPoolExecutor(5, new ThreadFactoryBuilder().setNameFormat("Server Pinger #%d").setDaemon(true))` | [LOCAL] `mc189/azk.java:19-21` |
| Vanilla ping tick | GuiMultiplayer spawns a runnable on that pool per entry (`b.submit(new 1(this))`), and clicks are debounced by `250L` ms | [LOCAL] `mc189/azk.java:46`, `:223` |

---

## 2. Wire behavior

### 2.1 Vanilla 1.8.9 multiplayer ping (still the list's ping source)
- Uses the standard 1.8.9 **status protocol** (`C00Handshake` protocol 47 → status → `C01PacketPing`/`S01PacketPong`) through `ServerPinger`. [INFERRED: classic 1.8.9 flow; `ServerData` field names `pingToServer`, `pingSent`, `pinging` are present in `dswasrvdbotaxy` [LOCAL]]
- Response JSON envelope, verified from `mc189/js$b` (decompiled):
  `{"status": {"description": <chat component>, "players": {online,max,sample}, "version": {"name","protocol"}, "favicon": <data URI>}}` [LOCAL]
- Ping result: `pingToServer` = pong time in ms; negative means failure. `"Can't resolve hostname"` and `"Can't connect to server."` set `pingToServer = -1`. [LOCAL] `mc189/azk$1.java`
- MOTD/player text is filled into `ServerData.serverMOTD`/`populationInfo` by the ping handler; the row renders them directly. [LOCAL] field names in `dswasrvdbotaxy`; exact formatting [INFERRED] `§7<online>§8/§7<max>`
- No retry loop in the entry itself: a failed ping stays at `-1` until the list refreshes. [LOCAL] `azk.java:41-47` only starts when `!serverData.pinging`

### 2.2 Lunar's own ping (Apollo `transfer` / `PingRequest`)
- Client → server packet `PingRequest{ repeated string server_ips }`; server → client `PingResponse{ bytes request_id, repeated PingData ping_data }`; `PingData{ string server_ip, Status status, int32 ping }`, `Status` = `STATUS_SUCCESS | STATUS_TIMED_OUT`. [LOCAL] `PingRequest/PingData/PingResponse` constant pools
- Client pings each address with the MC network stack (`hgdaycbdwtbxyh.beumjmvtnbmmhl(hostname, host:port, false)`), reads `bridge$getPingToServer()`, returns 0 for failures. [LOCAL] `gswxugqbkmmkti.java:139-159`, `:246-273`
- Concurrency 10, deadline 3000 ms, no retry inside a request; duplicates within one request are collapsed by address. [LOCAL]
- Deduped by request id map keyed on `ByteString` request id. [LOCAL] `:47`

### 2.3 ServerDiscovery WebSocket
- Transport: AssetServer WebSocket (`wss://websocket.<domain>`; domain `lunarclientprod.com`, dev `lunarclientdev.com` via `rvrrvkveijpmcc` service override). Path string seen in `bwpwajiczcwmzt`: `/game`. [LOCAL] host; [INFERRED] path belongs to the AssetServer endpoint
- RPCs (proto `lunarclient.websocket.serverdiscovery.v1.ServerDiscoveryService`): `Login`, `DiscoverServers`, `SearchServers`, `LoadAutocompleteSuggestions`, `LoadServerModal`, `TrackSectionNotInterested`, `TrackServerJoin`. [LOCAL] `ServiceProto` embedded proto
- Requests carry `server_mappings_id` (`LoadServerModalRequest`, `TrackServerJoinRequest.card_server_mappings_id`), `section_id`, `card_recommendation_id`. [LOCAL]
- Push: `ServerSectionCardsPush{section_id, cards}`. [LOCAL] `milowmzucvzuhw`
- No HTTP retry/TTL visible in the discovery client; reconnect is handled by the AssetServer socket. [INFERRED]

### 2.4 HTTP enrichment endpoints
| Endpoint | Consumer | Evidence |
|---|---|---|
| `https://servermappings.lunarclientcdn.com/servers.json` (~5.1 MB, 1,499 entries) | launcher | `research/09` §5-6 [LOCAL/LIVE] |
| `https://servermappings.lunarclientcdn.com/{logos,backgrounds}/...` | launcher images | `research/09` §5 [LOCAL] |
| `https://api.lunarclientprod.com/launcher/servers`, `/launcher/server/{n}` | launcher Servers tab | `research/09` §5 [LOCAL] |
| launcher metadata refresh intervals: `servers: 30000` ms | launcher | `research/09` §1.4 `misc.json` [LOCAL] |

In-game, no direct HTTP call to `servermappings.lunarclientcdn.com` was found in lunar.jar; the mappings id arrives over the WebSocket/analytics and the CDN art is a launcher (and possibly web UI) concern. [LOCAL negative + INFERRED boundary]

---

## 3. Rendering (1.8.9 list row, from `mc189/azk.java` + `azh.java`)

| Constant | Value | Line |
|---|---|---|
| Slot area | top `32`, bottom `height - 64` | `azh.java:50-53` |
| Row height | **36 px** (icon 32 + 4) | `azh.java:50` |
| Icon | 32×32 texture, drawn at row `(x, y)` | `azk.java:52`, `:159` |
| Icon cache path | `servers/<serverIP>/icon`, fallback `textures/misc/unknown_server.png` | `azk.java:22`, `:36`, `:113` |
| Favicon decode | base64 → `ImageIO` → **must be exactly 64×64** (`Must be 64 pixels wide/high`), else icon cleared and error logged | `azk.java:167-201` |
| Server name | drawn at `x+35, y+1`, white `16777215` | `azk.java:52` |
| MOTD | word-wrapped to `width-34`, **max 2 lines**, `8421504` (gray) after line 1 | `azk.java:53-57` |
| Player count | right-aligned `x + w - textWidth - 15 - 2`, `y+1`, gray `8421504` | `azk.java:59-61` |
| Ping sprite | sheet `avp.d`, at `(x+w-15, y)`, `10×8`, `u = index*10`, `v = 176 + index*8`, texture size 256 | `azk.java:103` |
| Ping bar thresholds | `<150`→5 bars, `<300`→4, `<600`→3, `<1000`→2, else 1; negative → "no connection" icon | `azk.java:73-86` |
| Pinging animation | `(int)(System.currentTimeMillis()/100 + slotIndex*2) & 7`, folded `8-x` when `>4` | `azk.java:93-96` |
| Ping text | `"<ms>ms"` tooltip under the icon; `"Pinging..."` while pending | `azk.java:88`, `:98` |
| Hover hit-box | ping text `x ∈ [w-15, w-5]`; MOTD/version text `x ∈ [w-tw-17, w-17]` | `azk.java:118-122` |
| Hover overlay | `server_selection.png` tinted `-1601138544` when hovering or debug | `azk.java:124-126` |
| Icon tint / alpha | `glColor4f(1,1,1,1)` before icon and sprites | `azk.java:101`, `:127` |

Lunar's own text stack: custom CFont renderer (`nelvhugjtbeosi` + `pyxwpjcioadmub` under `bhpewoijxhvutg.jerkmdnjhrjkte.yinisaxwlseqyh`), texture-atlas caching keyed by `lunar:<path>-cfont_default-<size>`, per-glyph `mzdnojmgjkeykk{width,height,advance,?,u,v,...}`, `getHeight() = (texHeight-8)/2`. [LOCAL] decompiled

Ping HUD (separate from the list bars), lang `pingNumber*` options: low `< 65`, medium `> 65`, high `> 120`, extreme `> 250` ms; `hidePingIfOver500`. [LOCAL] `lunar-lang.jar` `en_US.json`

---

## 4. Launcher vs in-game

| Surface | Data | Shows |
|---|---|---|
| Launcher Servers tab | `/launcher/servers` + `/launcher/server/{n}`, 30 s refresh, `layout.json` (18 servers), ServerMappings `servers.json` + CDN logos/backgrounds | tiles of popular servers with player count, online status, logo/background, "featured/CTA" ordering; click = launch with `--server/--port` [LOCAL from `research/09`, `research/04`] |
| In-game vanilla list | `servers.dat` (NBT) + 1.8.9 status ping | 32×32 favicon, 2-line MOTD, player count, 5-bar ping, ping ms tooltip, out-of-date flags [LOCAL] |
| In-game Lunar list additions | `ServerData` bridge fields + `hgdaycbdwtbxyh` persistence | pin/unpin rows, drag-to-reorder, per-row resource-pack toggle, inventory/chat quick buttons, "verify transfers", unsecure-server warning [LOCAL option ids + bridge methods] |
| In-game Lunar browser | ServerDiscovery WS | sections of server cards with `logoUrl`, `backgroundUrl`, `primaryColor`, name, address, game types with emoji, badge, announcement, region codes, search, autocomplete, modal, join tracking [LOCAL] |

Server settings exposed by the Servers feature [LOCAL] `sgoqurayaastem` constants: `dragToReorderServers`, `showServerInventoryButtons`, `showServerChatButtons`, `verifyTransfers`, `promptOnApolloLinkOpens`, `unsecureServer`, `maliciousServerIpWhitelist`, `serverCommandPermissionWhitelist/Blacklist`.

ServerCard Badge enum values come from `ServerCard.Badge` (ordinal on the wire, `UNRECOGNIZED` sentinel). [LOCAL] cp dump

---

## 5. Match-it list (our launcher Servers tab + `ojbs-core::server_mappings`)

1. **Ping model.** Store ms as signed integer; `-1` = unreachable, `-2` = not yet pinged, `0` = pinging. Mirror `ServerData.pingToServer` semantics. [LOCAL]
2. **Ping bars.** Thresholds `150/300/600/1000` → 5..1 bars, `-1` → "no connection" icon, animated ping while pending. Same numbers as 1.8.9 so the HUD and list agree. [LOCAL]
3. **Row metrics.** 36 px rows, 32×32 icon, name baseline `+1`, MOTD `2` lines max wrapped at `width-34`, player count right-aligned at `w-17`. [LOCAL]
4. **Favicon.** Accept `data:image/png;base64,` from the ping; decode to exactly 64×64; cache under a per-address key; fall back to `unknown_server.png`; never render a partial icon. [LOCAL]
5. **Address keying.** Normalize host the way `ServerMappings::find_by_address` already does (lowercase, strip `www.`, trailing dot, port parsed off) and reuse it as the cache key for icon/ping/mapping. [LOCAL our code]
6. **Mapping join.** On row build, `find_by_address(host)` → `name`, `logo`, `background`, `primary_color`, `categories` (`gameTypes`), `versions` (`minecraftVersions`); show `primaryMinecraftVersion` first and the rest as secondary chips, and keep `primaryRegion`, `inactive`, `enriched` in `extra` or promote them. [LOCAL our parser]
7. **Card visuals.** Use `images.background` as the card backdrop, `images.logo` as the avatar, `primaryColor` as the accent; `#%06X` is how Lunar itself formats the color string. [LOCAL `attpxcwidgznrj`]
8. **Status states.** Four states like Lunar's: `READY`, `DISCONNECTED`, `PINGING`, `NO_CONNECTION`; render named states, not raw ints. [LOCAL `milowmzucvzuhw` state enum includes DISCONNECTED/READY]
9. **Refresh policy.** Launcher metadata refreshes servers at 30 s; do not hammer the mapping CDN per row repaint — cache `servers.json` with a TTL and refetch only on expiry or manual refresh. [LOCAL `misc.json`]
10. **Saved list.** Persist name/address/port/note (our `servers.json`) and keep pin/order fields alongside so drag-to-reorder maps to Lunar's `isPinned` + `servers.dat` order. [LOCAL both sides]

---

## 6. Evidence index

- Decompiled classes and dumps: `%TEMP%\opencode\dec-servers`, `dec-list`, `dec-vanilla`; constant-pool dumps inline above.
- `research/09-intel-sweep.md` §1.4, §5.1-5.2, §6.3: launcher endpoints, `misc.json` refresh intervals, ServerMappings CDN, `layout.json` server count.
- `research/17/lunar-harvest/jar/META-INF/lunar/genesis/lunar_feature-server-{ping,discovery,reconnect}.json`, `lunar_feature-servers.json`, `lunar_lib-server-resolver.json`: features exist for every version `v1_7`..`v26_4_1`, PRE_INIT, no mixins declared for ping/discovery.
- `crates/ojbs-core/src/server_mappings.rs`, `crates/ojbs-launch/src/gui/servers.rs`.

Open: the exact `ServerPingHandler` population string (`§7x§8/§7y`) and the ping timeout value were not read out of `mc189` bytecode; both marked [INFERRED]. The AssetServer WS path `/game` is a string in the socket client but its routing was not traced.
