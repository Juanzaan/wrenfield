---
name: lunar-network
description: Lunar's own network surface - the launcher-v3 and game websocket namespaces, the authenticator exchange, the /launcher HTTP route table, Microsoft sign-in, updater, status, translations, analytics and Discord RPC, with exact hosts, ports and field numbers. Use when implementing or mocking any Lunar endpoint, debugging auth, or wiring launcher services.
---

# Lunar network (launcher, authenticator, HTTP)

Evidence: `research/auto-intel-20261220-0020-launcher-network-internals.md`
(`app.asar` 3.8.9-ow, 1,066 files) and `research/66` / `142` for the game side.
Values are `[LOCAL]` from the bundle; roles marked `[INFERRED]` are from
neighbourhood, not proven.

## Hosts and sockets

| Host | Role |
|---|---|
| `api.lunarclientprod.com` | HTTP API root (`/launcher`, `/styngr`, `/{fabric,forge,neoforge,optifine,quilt}/v2/versions/loader/{version}`) |
| `websocket.lunarclientprod.com` | `/launcher-v3` launcher asset socket; game uses `/game` |
| `authenticator.lunarclientprod.com` | `/launcher-v3` for the launcher (`X-Initiator: LAUNCHER_WEBSOCKET`); `/game` + `GAME_WEBSOCKET` for the game |
| `thirdpartycache.lunarclientprod.com` | CurseForge `curseforge/v1`, Modrinth `modrinth/v2`, `modmeta/fabric-manifests` |
| `analytics.lunarclientprod.com` | `POST /launcher/event/batch` |
| `launcher-releases.lunarclientprod.com` | electron-updater feed |
| `translations.lunarclientcdn.com` | `/launcher/<code>.json` |
| `status-api.lunarclient.com` | `/services` status panel |
| `skins.mcstats.com`, `serverpinger.mcstats.com`, `skinviewer.lunarclientcdn.com`, `launcherimages.lunarclientcdn.com` | skins, ping, viewer and module art |
| `store.lunarclient.com`, `pay.tebex.io`, `checkout.paynow.gg` | store windows |
| `api.styngr.com` | radio SDK/docs; radio RPC is `${API}/styngr` |
| `ws://127.0.0.1:{6463..6472}/?v=1&client_id=<id>` | Discord RPC |

`LAUNCHER_API_ROOT` overrides the API root only in a development build
(`NODE_ENV === 'development'`); packaged builds ignore it. `HTTP(S)_PROXY` is
honoured (`proxy-from-env`).

## HTTP routes under `/launcher`

16 recovered routes: `launch`, `launch/licenses`, `launch/standalone-mods`,
`launch/vanilla`, `log-upload`, `metadata/crash-classifications`,
`metadata/layout`, `metadata/misc`, `metadata/radio`,
`metadata/versions/{badlion,lunar,vanilla}`, `metadata/versions/vanilla/{id}`,
`moderation/nsfw`, `server/{id}`, `servers`.

`POST /launcher/launch` body (Moonlight `VersionFetcher.java`, `research/142`):
`{hwid:"0", hwid_private:"0", os, arch, launcher_version, version:"1.8.9",
branch:"master", launch_type:"OFFLINE", installation_id:<uuid>, os_release,
module:"lunar"}` with `User-Agent: LunarClient/<version>`. The response's
`launchTypeData.artifacts[]` names `lunar.jar`; `lunarBuildData.txt` can be read
out of it with a HEAD for length plus HTTP Range reads over the ZIP EOCD,
central directory and local header (no full download).

- The route needs **no account**: Celestial posts with `"launch_type": "OFFLINE"`
  and reads the full manifest - `launchTypeData{mainClass, artifacts[]}`,
  `jre.{extraArguments, folderChecksum, executablePathInArchive}`,
  `ui.{sourceSha1, sourceUrl, assets}`, `textures.{indexUrl, indexSha1, baseUrl}`,
  `canaryToken` (`research/150` §2.4-2.5). `os` must be the Node-style `win32`;
  `windows` is rejected with `NO_JRE_FOUND`. `GET /launcher/metadata/versions/lunar`
  is public too.
- The legacy game auth server on **28189** is deprecated - Celestial's source says
  Moonsworth changed the auth method in 2024-04; current auth is the GameIPC
  `AuthService` (see `gameipc-auth`).

## Profile sharing (`research/147`)

Five game REST routes, implemented in `crates/ojbs-accounts/src/profile_share/`:

| Method | Path | Auth | Body / reply |
|---|---|---|---|
| `POST` | `/game/profile/share` | yes | `{name, files:[{path, content}]}` -> `{id:"LCPS-..."}` |
| `GET` | `/profile-share/list` | yes | the caller's shares |
| `POST` | `/profile-share/delete` | yes | delete one share |
| `GET` | `/profile-share/view` | no | shared profile preview |
| `GET` | `/profile-share/download` | no | zip download |

- The code is `LCPS-` plus 12 ASCII letters, parsed case-insensitively with an
  alphanumeric boundary rule; it is the access secret (view/download need no auth).
- The authenticator request is service `GAME_PROFILE_SHARE` over the `/game` websocket,
  and the token goes on the wire **raw** (no `Bearer`) with `X-Initiator:
  GAME_PROFILE_SHARE`. A `401` forces a token refresh and one retry.
- Share caps: 200 files, 1 MiB per file, 8 MiB total, 256-char path, 8 segments,
  extensions `json`/`txt`; the download cap is 9 MiB (8 MiB plus zip overhead).

## Websocket envelope and services

Transport: the `ws` package (8.21.3), `Accept: application/x-protobuf`,
15 s handshake timeout, 30 s heartbeat `[INFERRED]`, backoff cap 300 s with
0.2 jitter `[INFERRED]`. The game socket uses the same envelope, so one codec
serves both:

- `ServerboundWebSocketMessage{1 request_id bytes, 2 service string, 3 method string, 4 input bytes}`
- `ClientboundWebSocketMessage{1 rpc_response, 2 push_notification Any}`
- `WebSocketRpcResponse{1 request_id, 2 output}`
- `WebSocketRichClosePush{1 reconnect_delay int32, 2 reason string, 3 reconnect_authenticator_jwt string}`

25 services in `main.js`: `lunarclient.websocket.*` `Auth, Badge, Chat, Conversation,
Cosmetic, Emote, Friend, Heartbeat, Language, Notification, PayNow, Promotion, Radio,
Screenshot, Server, Setting, Socials, Store, Tebex, Wrapped`, plus game-IPC
`Browser, Launch, Location, Profile, StyngrRadio`.

`Handshake` (v1): 1 `identity` (MinecraftIdentity: 1 player, 2 type,
3 authenticator_jwt, 4 skins, 5 capes, 6 attributes, 8 created_at,
9 name_change, 10 owns_bedrock_edition), 2 `launcher_version`, 3 `installation_id`,
4 `hwid`, 5 `operating_system`, 6 `cpu_architecture`, 7 `language`, 8 `game_handshake`,
9 `launcher_handshake`, 10 `canary_token`, 11 `operating_system_release`,
12 `overwolf_muid`.

`LauncherHandshake`: 1 environment, 2 session_id, 3 updater_stream,
4 electron_binaries_type, 5 elevated, 6 silent_start, 7 uptime_since_start,
8 started_at, 9 build_number, 10 git_commit_hash, 11 git_short_commit_hash,
12 radio_info, 13 optimized_ads, 14 analytics, 15 owahe, 16 settings (repeated
LauncherSetting), 17 safe_storage.

`LauncherHeartbeatRequest`: 1 focused, 2 game_currently_launched,
3 running_instances, 4 open_renderers, 5 badlion_connected. `RunningInstanceLoader`:
1 loader, 2 loader_version, 3 loader_version_recommended. Build values:
`21618`, commit `40815c1c1f7b50aa2e9e0e61eff3b8a7fa843865`, branch `master`,
channel `latest-ow`, UA `lunarclient@3.8.9-ow`.

## Authenticator exchange

Messages `lunarclient.authenticator.v1`: `Hello{1 identity, 2 initiator}`,
`EncryptionRequest{1 public_key DER, 2 random_bytes}`,
`EncryptionResponse{1 secret_key, 2 public_key}`,
`AuthSuccess{1 jwt, 2 encrypted_jwt}`, `EncryptionFail{1 reason}`.

1. Send `Hello`, receive `EncryptionRequest`.
2. Generate a **16-byte** shared secret; wrap the DER key as PEM.
3. Compute the Minecraft server hash `SHA-1("" + secret + random_bytes)` as
   signed hex, then call Mojang `session/minecraft/join` with the access token.
4. Send `EncryptionResponse` with both values RSA PKCS#1 v1.5 encrypted.
5. Decrypt `encrypted_jwt` with AES-128-GCM (secret, 12-byte IV, 16-byte tag).
   The JWT becomes `MinecraftIdentity.authenticator_jwt`.

The launcher hashes `"" + secret + random_bytes`; the game-client site in
`research/66` §1.4 hashes public key + secret instead. Confirm argument order
against a live mock before relying on it.

## Accounts

`~/.lunarclient/settings/game/accounts.json`:
`{activeAccountLocalId?, accounts:{[localId]: Account}}`, where `Account` has
`accessToken`, `accessTokenExpiresAt`, `localId`, `refreshToken?`,
`minecraftProfile{id, name}`, `remoteId`, `type: Xbox|Mojang`, `username`,
`eligibleForMigration?`, `hasMultipleProfiles?`, `legacy?`, `persistent?`,
`userProperties[]`. Refresh inside a **12 h** pre-launch margin; a 401 triggers
one retry after refresh, then invalidation. Reads/writes are serialised; a
corrupt file is logged and replaced. Our store code:
`crates/ojbs-accounts/src/lunar.rs`.

## Microsoft sign-in

| Piece | Value |
|---|---|
| OAuth client | `4358653d-21f6-4697-96bb-7963ff974196` |
| Authorize / token | `https://login.microsoftonline.com/consumers/oauth2/v2.0/{authorize,token}` |
| Redirect | `https://login.microsoftonline.com/common/oauth2/nativeclient` |
| Scope / PKCE | `XboxLive.signin offline_access`, S256, `prompt=select_account` |
| Device code | client `00000000402b5328`, `login.live.com/oauth20_connect.srf` / `oauth20_token.srf`, scope `service::user.auth.xboxlive.com::MBI_SSL` |
| Xbox / XSTS | `user.auth.xboxlive.com/user/authenticate`, `xsts.auth.xboxlive.com/xsts/authorize` (RP `rp://api.minecraftservices.com/`) |
| Minecraft | `api.minecraftservices.com/authentication/login_with_xbox`, then profile, entitlements, skins and capes |
| Session | `sessionserver.mojang.com/session/minecraft/join` |

## Auxiliary services

- Updater: `https://launcher-releases.lunarclientprod.com/master/6e18b5a4f4ebbd4c7ecff572f1700cedce1f248bcb157adce5ec49be9e081a23`.
- Status: `/services`, poll 120 s, stale 900 s, timeout 10 s; 10 services
  (`lunar-authentication`, `lunar-launching`, `lunar-metadata`, `lunar-friends`,
  `minecraft-session`, `minecraft-downloads`, `minecraft-textures`, `mod-downloads`,
  `modrinth`, `curseforge`).
- Translations: GET, cache under `launcher-cache/lang`, SHA-1 compared to the
  metadata `latestHash`.
- Analytics envelope: `{type, data}` with `event_id, timestamp, installation_id,
  player_uuid?, session_id, assetserver_session_id?, cpu_architecture,
  operating_system, operating_system_release, launcher_version, updater_stream,
  online`; offline queue `offline-analytics.cache`, 15 s flush.
- Hosts tamper check: the launcher reads the OS hosts file and raises
  `hosts-file-override` if any Lunar/Microsoft/Mojang host is mapped.

## Rules

- Tokens never reach a log, an error string or a summary. Log display name,
  success and error enum only.
- Exact constants are evidence; `[INFERRED]` roles are not. Keep the tag.
- The launcher namespace is `/launcher-v3`, the game's is `/game`; do not reuse
  one initiator for the other.
- Dev-only overrides must stay dev-only; never widen them in a packaged path.
