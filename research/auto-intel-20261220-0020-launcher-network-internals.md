# Auto-intel 2026-12-20 00:20 - Lunar launcher network internals (rotation #8)

Scope: one focused pass on the **launcher's** network surface - hosts, HTTP path table, websocket
namespaces, handshake schema, authenticator crypto, Microsoft sign-in, updater feed, telemetry.
Legit client artifacts only; no cheats, no anti-cheat evasion; nothing downloaded was executed.
Tags: `[LOCAL]` (artifact evidence), `[WEB]` (published source), `[INFERRED]` (my reading, not
proven by the artifact).

## 0. TL;DR

- `app.asar` re-extracted by manual header walk: header 288,245 B, data at 288,264, **1,066 files** -
  an exact independent match to `research/124` §1. `[LOCAL]`
- The launcher speaks a **different websocket namespace than the game client**: `/launcher-v3`
  (game is `/game`, `research/66` §1.2). `[LOCAL]`
- The Lunar HTTP API root is env-overridable (`LAUNCHER_API_ROOT`) only in development; the path
  table under `/launcher` has **16 distinct routes** recovered from template literals. `[LOCAL]`
- The authenticator exchange is **RSA PKCS#1 v1.5 → SHA-1 server hash → Mojang session join →
  AES-128-GCM JWT**, and the launcher passes initiator `LAUNCHER_WEBSOCKET` (game passes
  `GAME_WEBSOCKET`). `[LOCAL]`
- Microsoft sign-in uses OAuth client `4358653d-21f6-4697-96bb-7963ff974196` (PKCE S256, nativeclient
  redirect, scope `XboxLive.signin offline_access`), with device-code and SISU flows beside it. `[LOCAL]`
- `accounts.json` schema recovered field by field, plus the 12 h pre-launch refresh margin. `[LOCAL]`
- The embedded protobuf surface is **577 unique type names** and **25 generated service names**
  (20 of them `lunarclient.websocket.*`, the rest game IPC) in `dist-electron/electron/main.js`
  alone. `[LOCAL]`
- Updater feed, Sentry DSNs, analytics batch endpoint, status API (10 services), translations CDN,
  Discord RPC ports and a hosts-file tamper check are all pinned below. `[LOCAL]`

## 1. Method and sources

Local artifact, read-only `[LOCAL]`:

- `C:\Users\jpzan\AppData\Local\Programs\Lunar Client\resources\app.asar` - 24,127,994 B,
  mtime 2026-12-17 17:35.
- Extraction: 16-byte pickle header, JSON header from offset 16, `data_start = align4(16 + header)`.
  1,066 files written to scratch; no binary from the archive was executed.
- Scratch: `%TEMP%\swarm\auto\launcher-net\` (`extract_asar.py`, `harvest.py`, `protos.py`,
  `fields.py`, `contexts.txt`, `proto-fields.txt`).

Cross-checks `[LOCAL]`: header/data offsets and file count match `research/124`; build constants
(`21618`, commit `40815c1c...`, branch `master`) match `124` §1 package facts.

Already covered by recent auto-intel, skipped here: metadata contract + profile store + UI bundle
(`auto-intel-20261218-2157-launcher-internals.md`), mappings ecosystem, Apollo schemas, HUD/menu
design, cosmetics/chat data, OSS client architecture, 1.8.9 native performance, renderer hot paths.
No `docs/SWARM-STOP` was present.

## 2. Host inventory

178 unique hosts appear in the bundle (most are licence/comment URLs inside bundled JS). The
Lunar-owned and identity-relevant set, all `[LOCAL]` from the extracted tree:

| Host | Role | Evidence |
|---|---|---|
| `api.lunarclientprod.com` | Lunar HTTP API root (`/launcher`, `/styngr`) | `dist-electron/electron/main.js`, `ZT=()=>...api.lunarclient${...}.com` |
| `thirdpartycache.lunarclientprod.com` | CurseForge/Modrinth proxy cache | `QT=()=>https://thirdpartycache...`, `Aq=.../curseforge/v1`, `IZ=.../modrinth/v2` |
| `websocket.lunarclientprod.com` | launcher asset socket, `/launcher-v3` | `ZMt=()=>wss://websocket.../launcher-v3` |
| `authenticator.lunarclientprod.com` | Lunar auth socket, `/launcher-v3` | `_Pt=()=>wss://authenticator.../launcher-v3` |
| `analytics.lunarclientprod.com` | `/launcher/event/batch` | `Uht=()=>https://analytics...` |
| `launcher-releases.lunarclientprod.com` | electron-updater feed root | `Nz={dev:...,prod:...}`; feed URL §8 |
| `translations.lunarclientcdn.com` | `/launcher/<code>.json` language bundles | `Ybn` fetch, SHA-1 check |
| `skins.mcstats.com` (`skins.mcstats.cloud` in dev) | skin faces/raw | `Ex=()=>https://skins.mcstats.${Tx()?'cloud':'com'}` |
| `serverpinger.mcstats.com` | server ping / openapi | URL literal + `openapi-typescript` script |
| `skinviewer.lunarclientcdn.com` | 3D skin viewer assets, panorama | `dist/assets/breadcrumbs.js` |
| `launcherimages.lunarclientcdn.com` | module/loader logos | `dist/assets/use-explore-install-state.js` |
| `status-api.lunarclient.com` | `/services` status panel | `dist/assets/main.js` |
| `status.lunarclient.com`, `img-proxy.lunarclient.com` | status page, image proxy | one occurrence each |
| `store.lunarclient.com`, `pay.tebex.io`, `checkout.paynow.gg` | store and checkout windows | renderer chunks |
| `api.styngr.com` | radio SDK/docs host; radio RPC itself goes through `${ZT()}/styngr` | URL literal + `T7e()=>`${ZT()}/styngr`` |
| `owlmessenger.badlion.net` | Badlion friends socket (socket.io 2.5.0) | `sWt=()=>wss://owlmessenger...` |

Microsoft/Mojang hosts used by account and runtime flows: `login.live.com`, `login.microsoftonline.com`,
`user.auth.xboxlive.com`, `xsts.auth.xboxlive.com`, `device.auth.xboxlive.com`,
`sisu.xboxlive.com`, `api.minecraftservices.com`, `sessionserver.mojang.com`,
`textures.minecraft.net`, `resources.download.minecraft.net`, `libraries.minecraft.net`,
`launchermeta.mojang.com`. `[LOCAL]`

## 3. Endpoint construction

Exact source, `dist-electron/electron/main.js` `[LOCAL]`:

```js
ZT=()=>Sx&&process.env.LAUNCHER_API_ROOT?process.env.LAUNCHER_API_ROOT:`https://api.lunarclient${Tx()?`dev`:`prod`}.com`
QT=()=>`https://thirdpartycache.lunarclient${Tx()?`dev`:`prod`}.com`
$T=()=>`${ZT()}/launcher`
T7e=()=>`${ZT()}/styngr`
Ex=()=>`https://skins.mcstats.${Tx()?`cloud`:`com`}`
Aq=(e=`v1`)=>`${QT()}/curseforge/${e}`
IZ=(e=`v2`)=>`${QT()}/modrinth/${e}`
```

- `Sx` is `NODE_ENV === 'development'`; `Tx()` is `DEV_SERVICES || false`. `[LOCAL]`
- The API root can only be redirected in a development build - packaged builds ignore the env var. `[LOCAL]`
- HTTP client: `nx.create({timeout:15e3, headers:{'User-Agent':cE}})` then
  `retryDelay: exponentialDelay, retries: 3, retryCondition: e => !YNt(e) && aE(e)`; launcher API
  calls use 30 s (`E7e=3e4`) and 120 s (`D7e=12e4`) timeouts, methods `POST/PATCH/DELETE`, idempotent
  retry set `[get, head, options]`. `[LOCAL]`

### 3.1 HTTP path table under `/launcher` `[LOCAL]`

`launch`, `launch/licenses`, `launch/standalone-mods`, `launch/vanilla`, `log-upload`,
`metadata/crash-classifications`, `metadata/layout`, `metadata/misc`, `metadata/radio`,
`metadata/versions/badlion`, `metadata/versions/lunar`, `metadata/versions/vanilla`,
`metadata/versions/vanilla/{id}`, `moderation/nsfw`, `server/{id}`, `servers`.

Loader provisioning hits `api.lunarclientprod.com/{fabric,forge,neoforge,optifine,quilt}/v2/versions/loader/{version}`
and `${ZT()}/styngr/jwt` for radio. `[LOCAL]`

Third-party content goes through the cache host, never direct in the launcher:
`thirdpartycache/curseforge/v1/...`, `thirdpartycache/modrinth/v2/...`,
`thirdpartycache/modmeta/fabric-manifests?...`. `[LOCAL]`

## 4. Launcher websocket

Transport, `[LOCAL]`:

```js
let n=new B.default(ZMt(),{headers:{Accept:`application/x-protobuf`},handshakeTimeout:tNt});
n.binaryType=`arraybuffer`;
```

`B` is the `ws` package (`ws` 8.21.3 in `package.json`), **not** socket.io. The only socket.io 2.5.0
use found in the bundle is the Badlion messenger socket. `[LOCAL]`

Constants sitting beside the URL `[LOCAL]` (values exact; role `[INFERRED]` from neighbourhood and
from `research/66`'s in-game findings):

```js
ZMt=()=>`wss://websocket.lunarclient${Tx()?`dev`:`prod`}.com/launcher-v3`,
QMt=3e4, $Mt=3e5, eNt=.2, tNt=15e3, nNt=4e3, rNt=3e3
```

- `tNt=15e3` is proven the connect timeout (`handshakeTimeout:tNt`). `[LOCAL]`
- `QMt=3e4` matches the 30 s heartbeat the game client uses (`66` §1.7) - `[INFERRED]`.
- `$Mt=3e5` (300 s) is the reconnect/backoff cap; `eNt=.2` a jitter factor; `nNt`/`rNt` secondary
  backoff steps - all `[INFERRED]`, the names are minified.
- Note the launcher's cap differs from the game client's 120 s cap (`66` §1.7) - if that matters to
  a mock, test the launcher separately.

### 4.1 Envelope (`lunarclient.websocket.protocol.v1`) `[LOCAL]`

Recovered from the generated encoders in `main.js`:

| Message | # | Field | Wire |
|---|---|---|---|
| `ServerboundWebSocketMessage` | 1 | `request_id` | bytes |
| | 2 | `service` | string |
| | 3 | `method` | string |
| | 4 | `input` | bytes |
| `ClientboundWebSocketMessage` | 1 | `rpc_response` | message |
| | 2 | `push_notification` | `google.protobuf.Any` |
| `WebSocketRpcResponse` | 1 | `request_id` | bytes |
| | 2 | `output` | bytes |
| `WebSocketRichClosePush` | 1 | `reconnect_delay` | int32 |
| | 2 | `reason` | string |
| | 3 | `reconnect_authenticator_jwt` | string |

The game client uses the same envelope (`66` §1.5), so one codec serves both.

### 4.2 Service catalogue on the launcher socket `[LOCAL]`

Generated `*ServiceClientImpl` classes found in `main.js` (25 names; the first 20 are
`lunarclient.websocket.*`, `Browser`/`Launch`/`Location`/`Profile`/`StyngrRadio` are game IPC):
`Auth`, `Badge`, `Chat`, `Conversation`, `Cosmetic`, `Emote`, `Friend`, `Heartbeat`, `Language`,
`Notification`, `PayNow`, `Promotion`, `Radio`, `Screenshot`, `Server`, `Setting`, `Socials`,
`Store`, `Tebex`, `Wrapped`, plus `Browser`, `Launch`, `Location`, `Profile`, `StyngrRadio`.
Each appears 2-3 times because the bundle embeds a duplicate copy of the generated registry;
treat the list as the set, not the count. `[LOCAL]`

### 4.3 Heartbeat request `[LOCAL]`

`LauncherHeartbeatRequest`: 1 `focused`, 2 `game_currently_launched`, 3 `running_instances`
(repeated `RunningInstance`), 4 `open_renderers` (repeated), 5 `badlion_connected`.
`OnlineCounts`: 1 `launcher`, 2 `game`. `RendererPosition`: 1 `position_x`, 2 `position_y`,
3 `width`, 4 `height`, 5 `display_id`, 6 `primary_display`, 7 `display_width`, 8 `display_height`,
9 `display_type`. `RunningInstanceLoader`: 1 `loader`, 2 `loader_version`,
3 `loader_version_recommended`. `CheckForUpdatesPush`: 1 `force_install`.

## 5. Handshake schema

`lunarclient.websocket.handshake.v1.Handshake` `[LOCAL]` (independently matches `66` §1.3):

| # | Field | # | Field |
|---|---|---|---|
| 1 | `identity` (MinecraftIdentity) | 7 | `language` (Language) |
| 2 | `launcher_version` (LauncherVersion) | 8 | `game_handshake` |
| 3 | `installation_id` | 9 | `launcher_handshake` |
| 4 | `hwid` | 10 | `canary_token` |
| 5 | `operating_system` | 11 | `operating_system_release` |
| 6 | `cpu_architecture` | 12 | `overwolf_muid` |

`MinecraftIdentity`: 1 `player` (UuidAndUsername), 2 `type`, 3 `authenticator_jwt`, 4 `skins`
(repeated), 5 `capes` (repeated), 6 `attributes`, 8 `created_at` (Timestamp), 9 `name_change`,
10 `owns_bedrock_edition`. Nested: `Skin` 1 `id`, 2 `state`; `Cape` 1 `id`, 2 `state`,
3 `texture_id`, 4 `alias`; `NameChange` 2 `allowed`. `[LOCAL]`

`LauncherHandshake`: 1 `environment`, 2 `session_id`, 3 `updater_stream`, 4 `electron_binaries_type`,
5 `elevated`, 6 `silent_start`, 7 `uptime_since_start`, 8 `started_at`, 9 `build_number`,
10 `git_commit_hash`, 11 `git_short_commit_hash`, 12 `radio_info`, 13 `optimized_ads`,
14 `analytics`, 15 `owahe`, 16 `settings` (repeated LauncherSetting), 17 `safe_storage`. `[LOCAL]`

`InstalledMod`: 1 `id`, 2 `name`, 3 `version`, 4 `type`. `[LOCAL]`

Build values fed into the handshake `[LOCAL]`: build number `21618`, commit
`40815c1c1f7b50aa2e9e0e61eff3b8a7fa843865`, short `40815c1`, branch `master`, updater channel
`latest-ow`, environment `production`, user agent `lunarclient@3.8.9-ow`.

## 6. Authenticator exchange

Socket `[LOCAL]`:

```js
new B.default(_Pt(),{headers:{"User-Agent":cE,Accept:`application/x-protobuf`,"X-Initiator":e}})
```

- URL `wss://authenticator.lunarclientprod.com/launcher-v3`; `X-Initiator` is
  `LAUNCHER_WEBSOCKET` (call site: `getAccountAuthenticatorJwt('LAUNCHER_WEBSOCKET', playerId)`).
  The game side passes `GAME_WEBSOCKET` (`66` §1.2, `crates/ojbs-accounts/src/lunar_net/endpoints.rs:35`). `[LOCAL]`

Messages (`lunarclient.authenticator.v1`, `[LOCAL]`, field names cross-checked with `66` §1.4):

| Direction | Message | Fields |
|---|---|---|
| client -> | `ServerboundWebSocketMessage` | 1 `hello`, 2 `encryption_response`, 3 `encryption_fail` |
| | `HelloMessage` | 1 `identity` (UuidAndUsername), 2 `initiator` |
| | `EncryptionResponseMessage` | 1 `secret_key`, 2 `public_key` |
| | `EncryptionFailMessage` | 1 `reason` |
| -> client | `ClientboundWebSocketMessage` | 1 `encryption_request`, 2 `auth_success` |
| | `EncryptionRequestMessage` | 1 `public_key` (DER), 2 `random_bytes` |
| | `AuthSuccessMessage` | 1 `jwt`, 2 `encrypted_jwt` |

Sequence and crypto, from the handler around `main.js` offset 3239430-3244304 `[LOCAL]`:

1. Open socket, send `Hello{identity, initiator}`.
2. Server sends `EncryptionRequest{public_key, random_bytes}`.
3. Client wraps the DER key as PEM (`mFt`), generates a **16-byte** shared secret.
4. Client computes the Minecraft server hash: `SHA-1("" + secret + random_bytes)` rendered as
   two's-complement signed hex (`gFt`). Note: the game-client site in `66` §1.4 hashes public key
   + secret instead - confirm the argument order against a live mock before relying on it.
5. Client calls Mojang session join with that hash, the access token and the profile - **before**
   replying.
6. Client sends `EncryptionResponse{secret_key = RSA_PKCS1(secret), public_key = RSA_PKCS1(random_bytes)}`
   (`I.default.publicEncrypt({key, padding: RSA_PKCS1_PADDING}, ...)`).
7. Server replies `AuthSuccess{jwt, encrypted_jwt}`. The client decrypts `encrypted_jwt` with
   AES-128-GCM (`createDecipheriv('aes-128-gcm', secret, iv12)`, 16-byte tag) and stores the JWT
   (`AuthSuccessMessage` field 1 carries the JWT; `_Ft(sharedSecret, encryptedJwt)` returns it).
8. That JWT is the `authenticator_jwt` inside `MinecraftIdentity` on the main socket.

### 6.1 `accounts.json` `[LOCAL]`

Path `<FM()>/accounts.json` (`FM()` resolves the launcher data dir; not decompiled further);
Zod schemas:

- File: `{ activeAccountLocalId?: string, accounts: { [localId]: Account } }`
- `Account`: `accessToken`, `accessTokenExpiresAt`, `localId`, `refreshToken?`,
  `minecraftProfile{ id: DashlessUuid, name }`, `remoteId`, `type: Xbox | Mojang`, `username`,
  `eligibleForMigration?`, `hasMultipleProfiles?`, `legacy?`, `persistent?`, `userProperties[]`.
- Refresh happens when expiry is inside **12 h** of launch; a `401`/invalid session triggers one
  retry after refresh, then invalidation.
- Reads and writes go through a serialized helper (`cU`), so concurrent account edits do not
  interleave; a corrupt file is logged and replaced.

## 7. Microsoft sign-in (launcher)

All `[LOCAL]`, constants in `main.js` around offset 3246664 and 3283933:

| Piece | Value |
|---|---|
| OAuth client id | `4358653d-21f6-4697-96bb-7963ff974196` |
| Authorize | `https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize` |
| Token | `https://login.microsoftonline.com/consumers/oauth2/v2.0/token` |
| Redirect | `https://login.microsoftonline.com/common/oauth2/nativeclient` |
| Scope | `XboxLive.signin offline_access` |
| PKCE | `code_challenge_method=S256`, `state`, `prompt=select_account` |
| Device code client | `00000000402b5328` at `https://login.live.com/oauth20_connect.srf` |
| Device code token | `https://login.live.com/oauth20_token.srf`, grant `urn:ietf:params:oauth:grant-type:device_code` |
| Device scope | `service::user.auth.xboxlive.com::MBI_SSL` |
| SISU token | `https://login.live.com/oauth20_token.srf`, redirect `oauth20_desktop.srf` |
| SISU UA | `XAL Win32 2021.11.20220411.002` |
| SISU device | `https://device.auth.xboxlive.com/device/authenticate`, `sisu.xboxlive.com/authenticate`, `/authorize` |
| Xbox user | `https://user.auth.xboxlive.com/user/authenticate` (RelyingParty `http://auth.xboxlive.com`, RPS ticket) |
| XSTS | `https://xsts.auth.xboxlive.com/xsts/authorize` (RP `rp://api.minecraftservices.com/`) |
| MC login | `https://api.minecraftservices.com/authentication/login_with_xbox`, `/launcher/login` |
| MC profile | `/entitlements/license`, `/minecraft/profile`, `/minecraft/profile/namechange`, `/minecraft/profile/skins`, `/minecraft/profile/capes/active`, `/minecraft/profile/lookup/name` |
| Session join | `https://sessionserver.mojang.com/session/minecraft/join` |

The browser popup watches `will-redirect`, `did-navigate` and `did-navigate-in-page` for the
nativeclient URL and extracts `code` from the query. Timeouts are 15 s on the Microsoft HTTP client. `[LOCAL]`

## 8. Update feed

`[LOCAL]` from `main.js`:

```js
Nz={dev:`launcher-releases.lunarclientdev.com`,prod:`launcher-releases.lunarclientprod.com`}
m$e=`https://launcher-releases.lunarclientprod.com/master/6e18b5a4f4ebbd4c7ecff572f1700cedce1f248bcb157adce5ec49be9e081a23`
```

Timer constants beside the updater: `Pz=1e4`, `UEt=1e4`, `WEt=18e4`, `qEt=6e4`, `YEt=15e3`
(10 s / 10 s / 180 s / 60 s / 15 s) - exact values `[LOCAL]`, roles `[INFERRED]`.
The same feed root appears in the Homebrew cask evidence recorded in
`auto-intel-20261218-2157-launcher-internals.md` §2 `[WEB]` - two independent sources agree on the
`master/6e18b5a4...` path.

## 9. Telemetry and auxiliary network

- **Sentry** `[LOCAL]`: prod DSN `https://2b19802000444b71b53899a26418c0ef@o923049.ingest.sentry.io/6029601`,
  non-prod `https://8b9185168214b4823f11d7c98b88a3d3@o923049.ingest.us.sentry.io/6029601`;
  release `lunarclient@3.8.9-ow`; sample constants `.01` / `1` selected by production flag.
- **Analytics** `[LOCAL]`: `POST https://analytics.lunarclientprod.com/launcher/event/batch`,
  offline queue `offline-analytics.cache`, 15 s flush / 5 s secondary timer; event envelope
  `{type, data}` with `event_id, timestamp, installation_id, player_uuid?, session_id,
  assetserver_session_id?, cpu_architecture, operating_system, operating_system_release,
  launcher_version, updater_stream, online`.
- **Status panel** `[LOCAL]`: `https://status-api.lunarclient.com/services`, poll `12e4` (120 s),
  stale `9e5` (900 s), timeout `1e4` (10 s); services watched: `lunar-authentication`,
  `lunar-launching`, `lunar-metadata`, `lunar-friends`, `minecraft-session`, `minecraft-downloads`,
  `minecraft-textures`, `mod-downloads`, `modrinth`, `curseforge`; levels `downtime`, `degraded`,
  `maintenance`.
- **Translations** `[LOCAL]`: `GET https://translations.lunarclientcdn.com/launcher/<code>.json`,
  cached under `launcher-cache/lang`, SHA-1 of the file compared to the metadata `latestHash`.
- **Discord RPC** `[LOCAL]`: `ws://127.0.0.1:{6463+tries%10}/?v=1&client_id=<id>`, origin header set -
  ports 6463-6472.
- **Proxy** `[LOCAL]`: `proxy-from-env` is a runtime dependency, so `HTTP(S)_PROXY` is honoured by
  the launcher's HTTP clients.
- **Tamper check** `[LOCAL]`: the launcher reads the OS hosts file
  (`System32/drivers/etc/hosts`) and raises `hosts-file-override` if any of these is mapped:
  `lunarclientprod.com`, `lunarclientcdn.com`, `lunarclient.com`, `moonsworth.com`, `login.live.com`,
  `login.microsoftonline.com`, `sisu.xboxlive.com`, `xsts.auth.xboxlive.com`,
  `user.auth.xboxlive.com`, `api.minecraftservices.com`, `sessionserver.mojang.com`.
  A separate CDN allowlist used for image rewriting is `lunarclientdev.com`, `lunarclientprod.com`,
  `lunarclient.com`, `lunarclientcdn.com`, `mcstats.com`, `mcstats.cloud`, `moonsworth.com`,
  `moonsworth.store`, `mymoonsworth.store`, `lunar.gg`, `lunargg.dev`.

## 10. Parity comparison

Against the matrices named in the ticket:

- **85 launcher parity** `[LOCAL]`: the rows this pass speaks to are `accounts.add_ms` missing
  (`85:70`), `shell.discord_rpc` missing (`85:49`), `update.check_apply` partial and
  `update.channel` partial (`85:139-140`), `servers.status` missing and `servers.tiles` partial
  (`85:87-88`), `content.screenshots` missing (`85:152`), `settings.language` dropped (`85:108`).
  New evidence here gives exact endpoints and schemas for the first, third and fourth.
- **46 gap register** `[LOCAL]`: `network | Account WebSocket module (ws.rs)` is recorded as
  "plan only" (`46:168`), but `crates/ojbs-accounts/src/lunar_net/ws.rs` now exists and parses
  `wss://websocket.lunarclientprod.com/game` (test at `ws.rs:832`) - **the register is stale on that
  row**. The authenticator exchange row (`46:169`, "defer") is now fully specified by §6 above.
  Launcher rows (`46:253-266`) still stand: OAuth, signing, crash handler, apply-on-exit updater.
- **86 public parity** `[LOCAL]`: rank 29 "Launcher Microsoft sign-in" MISSING, effort L
  (`86:307`) and rank 38 "launcher friends/notifications", effort L (`86:427`). This pass supplies
  the client id, redirect, scopes and token endpoints those need.
- **84 superiority register** `[LOCAL]`: "accounts breadth yes; service integration no"
  (`84:61`) is confirmed - the launcher-side services (`launcher-v3`, analytics, status,
  translations, Discord RPC) have no counterpart in our crates.
- **81 / 82** (module and HUD-editor parity) `[LOCAL]`: no launcher-network rows; unaffected.

## 11. What to steal / implement next

- **`crates/ojbs-accounts/src/lunar_net/endpoints.rs`**: add the launcher namespace and initiator -
  `LAUNCHER_WEBSOCKET`, `/launcher-v3` - beside the existing `GAME_WEBSOCKET` / `/game`
  (`endpoints.rs:33-35`). Add `analytics`, `status`, `translations` service kinds; the domain
  switch already matches the client's pattern.
- **`crates/ojbs-launch/gui/accounts_flow.rs`**: the Microsoft OAuth constants are already partly
  there (`MS_DEVICE_SCOPE` at line 280). Add PKCE S256 + nativeclient redirect + the
  `consumers/oauth2/v2.0` endpoints, then the Xbox/Minecraft chain already present in
  `ojbs-accounts`.
- **`accounts.json`**: our import/upsert exists (`crates/ojbs-accounts/src/lunar.rs`, tests at
  2669/2758); add the 12 h refresh margin and the `remoteId`/`userProperties` fields if missing.
- **Status panel + translations**: small, visible parity wins; both are plain GETs with a cache.
- **Analytics**: only if we ever ship telemetry - the schema and offline queue are documented here
  so a future client can be wire-compatible.
- **Discord RPC**: `ws://127.0.0.1:6463-6472`, small effort, closes `shell.discord_rpc` in 85.
- **Do not** clone fonts/assets or the Sentry DSNs; the DSNs are recorded only as recovered
  constants.

## 12. Ranked top-5

| # | Item | Why | Effort |
|---|---|---|---|
| 1 | Launcher-v3 socket + `LAUNCHER_WEBSOCKET` initiator + handshake fields in `ojbs-accounts` | Closes the stale 46 network row; same envelope codec as the game socket | M |
| 2 | Microsoft sign-in in our launcher (PKCE + device code) | 85 §1.3 first missing row; 86 rank 29 | L |
| 3 | `accounts.json` schema completion + 12 h refresh margin | Mostly built; small diff, real account parity | S |
| 4 | Status API panel + translations CDN fetch | Visible launcher parity, plain GETs with caches | S each |
| 5 | Discord Rich Presence on 6463-6472 | `shell.discord_rpc` missing in 85; small and self-contained | S |

## 13. Summary

1. `app.asar` re-extracted: 1,066 files, header 288,245 B, data at 288,264 - matches `124` exactly.
2. Launcher websocket is `wss://websocket.lunarclientprod.com/launcher-v3`, raw `ws` 8, `Accept: application/x-protobuf`, 15 s handshake timeout.
3. Authenticator is `wss://authenticator.lunarclientprod.com/launcher-v3` with `X-Initiator: LAUNCHER_WEBSOCKET`.
4. Envelope: request id + service + method + input; responses matched by request id; pushes are `Any`.
5. Authenticator: RSA PKCS#1 v1.5 exchange of a 16-byte secret, SHA-1 server hash + Mojang join, AES-128-GCM JWT back.
6. Handshake carries identity (with `authenticator_jwt`), installation id, hwid, OS, language, game/launcher halves, canary token.
7. Microsoft sign-in client `4358653d-21f6-4697-96bb-7963ff974196`, nativeclient redirect, `XboxLive.signin offline_access`, plus device-code and SISU flows.
8. API root `https://api.lunarclientprod.com` with `/launcher` path table, env override only in dev; cache host for CurseForge/Modrinth.
9. Updater feed `launcher-releases.lunarclientprod.com/master/6e18b5a4...`; Sentry, analytics, status (10 services), translations, Discord RPC 6463-6472, hosts-file tamper check.
10. Biggest gaps to close: launcher-v3 socket (M), Microsoft sign-in (L), `accounts.json` completion (S), status/translations (S), Discord RPC (S).
