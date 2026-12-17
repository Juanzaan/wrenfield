# RECON — Lunar Client, reference repositories, and design findings

Date: 2026-12-17. Scope: inspect the local Lunar Client installation and two public reference
repositories, then use the findings to build the Rust workspace in this folder. No proprietary
Lunar code was copied into this workspace; nothing in the Lunar installation was modified.

## 1. Local Lunar Client installation

Root: `%USERPROFILE%\.lunarclient`

Top level: `db`, `game-cache`, `jit`, `jre`, `launcher-cache`, `licenses`, `logs`, `mx-cache`,
`offline`, `profiles`, `settings`, `shared`, `sounds`, `textures`, `ui`, `running-instances.json`.

### `offline\multiver\` (the 1.8 game payload)

| File | Size | Notes |
|---|---:|---|
| `lunar.jar` | 70,770,282 | Main Lunar client jar (obfuscated, proprietary). |
| `legacy-0.1.0-SNAPSHOT-all-nomappings.jar` | 33,414,196 | Legacy layer bundle, "nomappings". |
| `genesis-0.1.0-SNAPSHOT-all.jar` | 12,032,548 | Launcher/genesis bundle. |
| `common-0.1.0-SNAPSHOT-all-nomappings.jar` | 80,289 | Shared bundle. |
| `optifine-0.1.0-SNAPSHOT-all.jar` | 93,438 | OptiFine integration shim. |
| `OptiFine_v1_8.jar` | 2,584,186 | OptiFine 1.8. |
| `lunar-lang.jar` | 3,732,399 | Language strings. |
| `lunar-platform-mappings-v1_8.jar` | 17,748,244 | Platform mapping data for 1.8. |
| `client-natives-win-x86-v1_8.zip` | 7,085,272 | Native libraries (x86). |
| `ul-natives-x86-win.zip` | 20,150,368 | Ultralight/WebCore native bundle. |
| `ul-resources.zip` | 2,455,080 | Ultralight resources. |
| `webosr-natives-x86-win.zip` | 371,835 | Web OSR natives. |
| JSON data | — | `kill-sound-chat-patterns.json`, `tier-tagger.json`, `user-message-patterns.json`, `vanilla_capes.json`, `waypoint-patterns.json`. |

Other subdirectories: `natives\0e4661c1c807b877\`, `cache\72c13d03\`, `cache\jna\`, `hypixel\`.

### Other state

- `jre\c4515e204454410ef90d7ae04b36057d35ca66f7\` — bundled JRE used for the game.
- `profiles\1.8\` — profile data/logs.
- `db\profiles.db` (+ `-shm`, `-wal`) — SQLite profile database.
- `settings\` — `launcher.json`, `cache.json`, `game.lock`, `game\`, `game-backup\`,
  `game-backups\`.
- `settings\game\` — game profile settings, including `accounts.json` (4,074 bytes at recon),
  `features.json`, `global_options.json`, `internal.json`, `jams.json`, `mods\`,
  `profile_manager.json`, `saved_skins.json`, `statistics.json`, `waypoints.json`, and
  per-mode folders (`Arena PvP`, `Default`, `Hypixel Skyblock`, `UHC`).
- `running-instances.json` — list of running game instances with `pid`, `profileId`,
  `accountUuid`, etc.

### `settings\game\accounts.json` layout

```json
{
  "activeAccountLocalId": "<32 hex localId>",
  "accounts": {
    "<32 hex localId>": {
      "accessToken": "eyJ...",
      "accessTokenExpiresAt": "2026-12-17T22:04:26.002Z",
      "eligibleForMigration": false,
      "hasMultipleProfiles": false,
      "legacy": false,
      "localId": "<32 hex>",
      "minecraftProfile": { "id": "<32 hex UUID, no dashes>", "name": "<player>" },
      "persistent": true,
      "refreshToken": "M.C...",
      "remoteId": "<xuid>",
      "type": "Xbox",
      "username": "<player>"
    }
  }
}
```

Key finding: the file is plaintext JSON and holds the active-account pointer. A third-party tool
can read it, switch `activeAccountLocalId`, or upsert a refreshed session without touching the
Lunar binary. The ojbs accounts crate models this exact shape and preserves unknown fields; its
writer backs up the file (`accounts.json.ojbs.bak`) and replaces atomically. The live file in
this workspace was only read during recon; interop tests ran on a temporary copy.

### Observation on decompiling Lunar

- The game jars are large, obfuscated, and mixed Java/native (Ultralight, lwjgl, custom native
  zips). `lunar-platform-mappings-v1_8.jar` is mapping data for the platform, not readable Java
  source.
- No mapping dump or deobfuscation toolchain (e.g. a matching mapping set plus a Java
  decompiler) was available in this session, and copying Lunar's code into a new project would
  be a derivative of proprietary software regardless. A 1:1 source recovery was not attempted;
  the workspace instead reimplements observable, documented behaviour in Rust.
- The launcher-side launch shape (classpath, offline flags) is documented by the open-source
  `lunar-client-qt` project (below), which is enough to reason about how the client is started
  without distributing Lunar code.

---

## 2. `Nilsen84/lunar-client-qt`

Metadata at recon: 228 stars, C++, GPL-3.0, last push 2023-08-01, description "Lightweight
launcher for lunar client"; author points to a rewrite at `Nilsen84/lcqt2`.

What it is: a Qt desktop launcher that starts an already-installed Lunar Client offline. It does
not contain Lunar client source. Useful findings:

- Launch entry point is `com.moonsworth.lunar.genesis.Genesis`.
- Offline launch passes `--accessToken 0`, `--version`, `--assetIndex`, `--gameDir`,
  `--ichorClassPath`, `--ichorExternalFiles`, `--texturesDir`; classpath is assembled from the
  jars under the Lunar installation; natives are extracted from the Lunar native zips.
- Supports custom JRE selection and JVM arguments, `-javaagent:` agents (the repo ships an
  `UnlockCosmetics.jar` agent example), and a join-server option.
- Removes the `windir` environment variable from the child process.

Takeaway for this workspace: a future native Rust launcher would follow the same shape (locate
Lunar install, build classpath from `offline\multiver`, extract natives, pass the account's
access token). The account file it would feed is exactly what `ojbs-accounts` reads and writes.

---

## 3. `naczo5/Account-Switcher-with-Cookies`

Metadata at recon: 11 stars, Java, LGPL-3.0, last push 2026-12-07. It is a fork of The-Fireplace's
In-Game Account Switcher that adds cookie/Localts import, working on Lunar's Fabric/Forge/Fabric
1.8.9 setups. Useful findings came from `CookieAuth.java`, `CookieParser.java`, and
`TokenImporter.java` under `src\1.8.9-shared\java\ru\vidtu\iasfork\cookie\`, plus the skill notes
in `.agents\skills\refresh-and-cookie-alts\`.

### Cookie → Minecraft flow

1. `GET https://sisu.xboxlive.com/connect/XboxLive/?state=login&cobrandId=8058f65d-ce06-4c30-9559-473c9275a65d&tid=896928775&ru=https%3A%2F%2Fwww.minecraft.net%2Fen-us%2Flogin&aid=1142970254` without cookies.
2. Follow the returned `Location` with the session cookies attached, then follow again; send
   cookies only to HTTPS `live.com` / `*.live.com` and `sisu.xboxlive.com`. Redirects are followed
   manually (`Location` header, or 200 + `Location`, or an HTML meta-refresh).
3. Extract `code=` from the final URL with a parameter-boundary check (`?`, `&`, `;`, `#` or
   start) so `error_code=` cannot match; percent-decode.
4. `POST https://login.live.com/oauth20_token.srf` form-encoded:
   `client_id=00000000402b5328`, `code=...`, `grant_type=authorization_code`,
   `redirect_uri=https://sisu.xboxlive.com/connect/XboxLive/`,
   `scope=service::user.auth.xboxlive.com::MBI_SSL`.
5. Continue with MSA access token → Xbox chain below. The response's `refresh_token` (if any) is
   saved.

Fallback inside the Java tool: if the OAuth code exchange fails but a third SISU redirect
carries `accessToken=` (base64), decode it, locate the relying-party claim
`"rp://api.minecraftservices.com/",`, then find the XSTS object's
`{"DisplayClaims":{"xui":[{"uhs":"` and `"Token":"` fields and call `login_with_xbox` directly.
The Rust implementation has both paths (`parse_sisu_access_token`, `cookies_to_mca_via_sisu`).

### Refresh-token flow

`POST https://login.live.com/oauth20_token.srf` with `grant_type=refresh_token`:

- Primary (official launcher client): `client_id=00000000402b5328`, scope
  `service::user.auth.xboxlive.com::MBI_SSL`, `redirect_uri=https://login.live.com/oauth20_desktop.srf`,
  RPS ticket prefix `t=`.
- Fallback (in-game switcher client): `client_id=54fd49e4-2103-4044-9603-2b028c814ec3`, scope
  `XboxLive.signin XboxLive.offline_access`, no redirect, RPS ticket prefix `d=`.
- Microsoft rotates refresh tokens; when a `refresh_token` comes back it replaces the stored
  one, otherwise the old token is kept. The Java tool unified its cookie flow on the launcher
  client because the older in-game client rotated tokens the refresh path could not reuse.

### MSA → XBL → XSTS → Minecraft

1. `POST https://user.auth.xboxlive.com/user/authenticate`
   `{ "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": "t=<msa>" }, "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT" }` → `Token`.
2. `POST https://xsts.auth.xboxlive.com/xsts/authorize`
   `{ "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl] }, "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT" }`
   → `Token`, `DisplayClaims.xui[0].uhs`. HTTP 401 carries an `XErr` header:
   `2148916233` = no Xbox profile, `2148916238` = child account, `2148916235` = region blocked.
3. `POST https://api.minecraftservices.com/authentication/login_with_xbox`
   `{ "identityToken": "XBL3.0 x=<uhs>;<xsts>" }` → Minecraft `access_token`.
4. `GET https://api.minecraftservices.com/minecraft/profile` with `Authorization: Bearer <mca>` →
   `{ "name", "id" }`.

Other notes from the Java project: HTTP 429 is treated as rate limiting; 401/403 on the profile
means the token was rejected; the tool deliberately avoids printing cookies in exceptions
(HttpURLConnection echoes rejected header values) and masks access/refresh tokens in logs.

### Import formats (TokenImporter / CookieParser)

- Netscape cookie jars, `#HttpOnly_` lines, semicolon cookie headers; auth cookies are
  `__Host-MSAAUTHP`, `__Host-MSAAUTH`, `MSPAuth`; some jars embed a refresh token in a cookie
  value, which the parser extracts.
- Localts token files (`M.C...`, optionally `username:M.C...` with a header) and bare refresh
  tokens; `mcToken` JSON exports; multi-line token lists; `MCToken `/`Bearer `/`username:`
  prefixes; quoted values; JWT detection (`eyJ...`, two dots); refresh token heuristics
  (`M.C`/`M.`/`0.` longer than 40 chars, or 80+ allowed characters).

The Rust parser (`cookie.rs`) covers all of these plus UTF-16/UTF-8 BOM/cp1252 decoding and
multi-record splitting (`Source:` blocks, repeated Netscape headers, `---` separators). One
deliberate difference: only a file with a Localts header is labelled `localts-token`; a bare or
`username:M.C...` token is labelled `refresh-token`. Both extract the same token and use the
same refresh flow.

---

## 4. How the reference findings map to the Rust workspace

| Finding | Implementation |
|---|---|
| Netscape/Localts/token/mcToken import parsing | `crates/ojbs-accounts/src/cookie.rs` — 15 unit tests |
| JWT claim reads + ISO-8601 expiry (Lunar format) | `crates/ojbs-accounts/src/jwt.rs` — 5 tests |
| SISU cookie chain, OAuth code/refresh exchange, XBL/XSTS/Minecraft, XErr handling, redirect allowlist, SISU access-token fallback | `crates/ojbs-accounts/src/auth.rs` — 10 tests (pure helpers/parsers/errors) |
| ojbs account store (`%APPDATA%\ojbs\accounts.json`) | `crates/ojbs-accounts/src/store.rs` — 7 tests |
| Lunar `accounts.json` read/switch/upsert/refresh with `.ojbs.bak` backup and atomic rename | `crates/ojbs-accounts/src/lunar.rs` — 15 tests |
| CLI (`check`, `import`, `list`, `use`, `remove`, `refresh`, `pull`, `push`, `token`; `--json`, `--lunar`, `--stdin`, `--store`, `--lunar-dir`) | `crates/ojbs-accounts/src/main.rs` |
| HUD modules/config/hotkeys/overlay from `ojbs-core` + `ojbs-hud` | watermark, clock, CPS, keystrokes; layered click-through overlay verified over a fake window |

## 5. Verification evidence

- `cargo test --workspace`: 88 passed (26 core, 10 hud, 52 accounts).
- `cargo build --workspace --release`: clean, no warnings.
- `ojbs-accounts check` on the four synthetic example files from the reference repo: all parsed
  (cookie jar with 14 cookies and 14 SISU-eligible; JWT access token with xuid/expiry; direct and
  Localts refresh tokens).
- `ojbs-accounts import` on a synthetic refresh token: reached `login.live.com`, got HTTP 400,
  printed a clean combined error and exited 1 without saving.
- `ojbs-accounts list --lunar`: read the real Lunar file (2 accounts, active marker correct).
- Temp-copy run: `pull`, `list`, `use`, `push`, `remove`, JSON output, Lunar backup created; the
  real Lunar `accounts.json` hash was unchanged.
- `ojbs-hud --check`: matched the running Lunar window (`javaw.exe`, class `LWJGL`, title
  `Lunar Client 1.8.9 (v2.23.41-2651)`) with all four modules reported.
- Earlier live overlay verification: a fake WinForms target window with title
  `Minecraft 1.8.9 - ojbs test`; screen captures showed watermark, clock, CPS and keystrokes
  drawn over the client area, and the overlay hid/showed on focus changes.

## 6. What was not verified / not done

- No full live account import or refresh was run against the machine's real accounts, to avoid
  rotating/invalidating their Microsoft refresh tokens. The auth code paths were tested through
  unit tests, the synthetic negative request, and protocol comparison with the reference.
- Live desktop input injection (synthetic WASD/space/clicks via `keybd_event`/`mouse_event` and
  F6/F7 toggles) was left optional because the real desktop had active user windows; the overlay
  logic and rendering were verified with the fake window instead.
- No Lunar binary patching, no Java agent, no in-game module injection, no launcher GUI. A native
  launcher using the `lunar-client-qt` launch shape and the ojbs account store is the natural
  next ticket.
- No decompiled Lunar source exists in this workspace.
