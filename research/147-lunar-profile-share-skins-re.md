# 147 - Lunar profile sharing, skin changer, account/profile metadata

- Date: 2026-12-20
- Corpus: `%TEMP%\lunar-full-src-named-v3` (12,238 `.java`, Lunar `2.23.41-2651`, gitHash `76adddb`)
- Installed class tree used for verification: `%TEMP%\lunar-re` (19,465 `.class`)
- Language file: `java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json`
- UI bundle: `%USERPROFILE%\.lunarclient\ui\871bdc42f9274379617b17be3714a1ec562eba0b\static\profile-share-view.js`
  and `...\static\index5.js` (cosmetics / skin-changer screen)
- Prior research reused: 33, 78, 114, 124, 134

Tags: `[LOCAL]` = read directly in an artifact on this machine; `[INFERRED]` = derived from
evidence, with the premise stated. Line numbers are from this read pass and can drift when
the tree is regenerated or another worker edits the repo.

## 0. Sources and method

- Class shapes, methods and constants were read from the named-v3 decompile.
- 27 claims (class / method / string) were then machine-checked with
  `ojbs-decomp verify %TEMP%\lunar-re claims.json` against the installed class files:
  **27 PASS, 0 FAIL, 0 UNKNOWN**. The named tree is decompiled source, and `verify` only
  loads `.class` files, so the class tree is the verification artifact.
- Lang keys were read from the harvested `en_US.json`, and the share UI behaviour from the
  shipped `profile-share-view.js` bundle. Both are independent of the decompile.

---

## 1. Profile sharing (LCPS codes)

### 1.1 Class map

| Role | Class | Notes |
|---|---|---|
| Profile share service (static entry points, auth, upload, import) | `com.moonsworth.lunar.client.kflpdlsnedgziu.vbehtdvonobkom.xfnreccgbuixsy` | `[LOCAL]`; constants `GAME_PROFILE_SHARE`, share/import/list/delete helpers |
| Profile share HTTP client | `...vbehtdvonobkom.mwcxczkftgsfrw` | `[LOCAL]`; five REST routes |
| Archive import/export + path and size rules | `...vbehtdvonobkom.alqlrsbtzbuumk` | `[LOCAL]`; caps and path sanitiser |
| Shared-content filter (sensitive settings) | `...vbehtdvonobkom.tbmhsjppsmcami` | `[LOCAL]`; key sets for `general.json` / `mods.json` |
| Share-code parser | `...vbehtdvonobkom.vvvciorukvbcdh` | `[LOCAL]`; the only `LCPS` consumer in the corpus |
| Profile manager | `com.moonsworth.lunar.client.config.profile.wqplyigusdcloy` | `[LOCAL]`; `profile_manager.json`, 8-profile cap |
| Profile record | `...config.profile.wfogtbicsdcfjj` | `[LOCAL]`; `toString()` says `ProfileImpl(...)` |
| Profile interface | `...config.profile.vgtmeapnznebcn` | `[LOCAL]`; includes `shareCode` / `shareHash` accessors |
| Profile-manager interface | `...config.profile.vcgpckbrrqrisb` | `[LOCAL]`; constant `cpoayrsjlkyzjl = 8` |
| WebOSR bridge for the share page | `com.moonsworth.lunar.client.ui.penjjvosmquucc.jkyluhzjuxblpx` | `[LOCAL]`; 8 `@CallbackJS` methods |
| WebOSR screen payload | `...ui.penjjvosmquucc.kftilxnslekfwu` | `[LOCAL]`; `mode` + `code` |
| Clipboard | `com.moonsworth.lunar.client.util.net.gtftioyaqbavnj` | `[LOCAL]`; used by code copy/paste |
| Authenticator JWT socket | `com.moonsworth.lunar.client.ydptiubsdwnvdh.uzevifljxxjari` | `[LOCAL]`; `X-Initiator` header, `/game` websocket |

Name trap: `...fptvuzeilaqkvu.uwehowwacsuslz.ProfileShareWidget` is **not** profile sharing.
It extends `OptionWidget<CrosshairDrawOption>` and its language path is `gui.crosshair_edit`
(`[LOCAL]` ProfileShareWidget.java:27, :456). It is the crosshair editor.

### 1.2 Share code format

`[LOCAL]` `vvvciorukvbcdh.java:10`:

```java
Pattern.compile("(?<![A-Za-z0-9])LCPS-[A-Za-z]{12}(?![A-Za-z0-9])", 2)
```

- Prefix `LCPS-`, then exactly 12 ASCII letters (`[A-Za-z]`), no digits.
- Flag `2` is `Pattern.CASE_INSENSITIVE`; `raoutjerwhloue` then uppercases the match
  (`vvvciorukvbcdh.java:13-19`).
- Word-boundary rule: the code must not be preceded or followed by an alphanumeric, so it can
  be extracted from arbitrary text such as a chat line or a URL.
- The shipped JS uses the same shape, case-insensitively:
  `/(?:^|[^a-z0-9])(lcps-[a-z]{12})(?![a-z0-9])/i`
  (`[LOCAL]` profile-share-view.js, `he` constant).
- Displayed placeholder: `LCPS-ABCDEFGHIJKL` (`[LOCAL]` en_US.json:8124, and the JS `pe` constant).

`[INFERRED]` The code is generated server-side and opaque. The client only parses it
(`vvvciorukvbcdh` is the sole `LCPS` hit in the corpus), `POST /game/profile/share` returns the
`id`, and no client encoder exists. The alphabet beyond "letters" and the collision scheme are
server-side and not recoverable from this corpus. The code is the access secret: view and
download are unauthenticated.

### 1.3 Share hash

`[LOCAL]` `xfnreccgbuixsy.qmpogitdstygrl(String, List)` at `xfnreccgbuixsy.java:323-333`:

```java
Hasher h = Hashing.sha256().newHasher();
h.putString(displayName, StandardCharsets.UTF_8).putChar('\0');
for (file : files) {
   h.putString(file.path(),  StandardCharsets.UTF_8).putChar('\0');
   h.putString(file.content(), StandardCharsets.UTF_8).putChar('\0');
}
return h.hash().toString();   // 64 lowercase hex chars (SHA-256)
```

The hashed name is the profile's **display name**, not its folder name.

- Input order is the sorted file list (`Files.walk(...).sorted()` in `fphtfllfiwraqs`,
  `xfnreccgbuixsy.java:335-339`).
- `path` is relative with `/` separators (`File.separatorChar` replaced,
  `xfnreccgbuixsy.java:345`).
- `content` is the text that would be uploaded (JSON re-serialised after filtering).
- `[LOCAL]` The hash is stored as `shareHash` in `profile_manager.json` and is **never sent**
  to the server: the upload body is only `{name, files:[{path,content}]}`
  (`mwcxczkftgsfrw.java:47-65`).
- `[LOCAL]` Reuse rule (`xfnreccgbuixsy.java:89-97`): if the recomputed hash equals the stored
  `shareHash` **and** the server's share list still contains the stored `shareCode`, the
  existing share is reused. Otherwise a full slot list raises
  `409 PROFILE_SHARE_LIMIT_REACHED`, else a new share is uploaded.

### 1.4 What gets shared

`[LOCAL]` `xfnreccgbuixsy.fphtfllfiwraqs(Path)` at `xfnreccgbuixsy.java:335-371` walks the
profile directory and includes regular files (`NOFOLLOW_LINKS`) that pass
`alqlrsbtzbuumk.mfxhwzwiiflfvx(path)` and are not `mods/<id>.json`
(`tbmhsjppsmcami.jxkzojwxiendcz`).

Path rules `[LOCAL]` `alqlrsbtzbuumk.mfxhwzwiiflfvx` (`alqlrsbtzbuumk.java:403-421`) and
`ppkkxrmketbjgi` (:423-433):

- non-empty, at most 256 characters, at most 8 `/`-separated segments;
- each segment: non-empty, not `.`/`..`, ASCII 32..126, no `[\\x00-\\x1f\\x7f<>:"/\\\\|?*]`,
  no leading/trailing space, no trailing dot, not a Windows device name
  (`CON PRN AUX NUL COM<n> LPT<n>`, optional extension);
- extension must be `json` or `txt` (`uqqkasdkioklvf = Set.of("json", "txt")`, :57).

Size caps `[LOCAL]` `alqlrsbtzbuumk.java:46-51` and `xfnreccgbuixsy.java:349-350`:

| Constant | Value | Meaning |
|---|---|---|
| `kwvigldkrggrmj` | 20 | max profile name length |
| `ttomipcxrioids` | 200 | max files in one share |
| `lfathzvurmmgtv` | 1,048,576 | max bytes per file (1 MiB) |
| `inhyclvedopggx` | 8,388,608 | max bytes total (8 MiB) |
| `qsriimdprwtkdi` | 256 | max path length |
| `mnfvmewkswfpvp` | 8 | max path segments |

Exceeding a cap throws `413 PROFILE_TOO_LARGE` (`xfnreccgbuixsy.java:350`). The same three
upload caps are enforced again on import (`alqlrsbtzbuumk.java:247-251`).

Sensitive-setting filter `[LOCAL]` `tbmhsjppsmcami.java:23-66`:

- `general.json`: `verifyTransfers`, `promptOnApolloLinkOpens`,
  `maliciousServerIpWhitelist`, `maliciousUrlWhitelist`, `apolloButtonCommandWhitelist`,
  `apolloButtonUrlWhitelist`, `serverCommandPermissionWhitelist`,
  `serverCommandPermissionBlacklist`.
- `mods.json`: `CHAT_COMMAND_ALIASES_CHILD`, `AUTO_TEXT_HOTKEY`, `SKYBLOCK_CHAT_COMMANDS`,
  `STICKY_NOTES`, `autoGGMessage`, `customWhitelistedDomains`, `sbUserDefinedSubCommands`,
  `melodyStart`, `melody25`, `melody50`, `melody75`, `melodyComplete`, `leapMessage`,
  `announce270Message`, `announce300Message`, `announceDoneMessageCavern`,
  `announceDoneMessageForest`, `announceDoneMessageHaunted`, `announceDoneMessageIcy`,
  `recordingPath`, `cachePath`, `renderPath`.
- `mods.json` staff keys: `SKYBLOCK_INVENTORY_BUTTONS`.

Sensitive keys, on export (`xfnreccgbuixsy.java:356-359`, where `local = null`): **removed**
from the shared JSON. On import (`alqlrsbtzbuumk.java:256-263`): the importer's **local**
values are merged back in (or the key is removed when the importer has none), so a shared
profile never carries the sender's hotkey/aliases/whitelists into the receiver's settings.
The staff key behaves differently: the filter only *adds* it to the incoming JSON from the
importer's local value when it is missing; it is not in the removal set (`[LOCAL]`
`tdjzwqgcanfued`, `tbmhsjppsmcami.java:104-125`).

File categories shown by the UI `[LOCAL]` profile-share-view.js, `xe` map:

| File | Lang key |
|---|---|
| `mods.json` | `profileShare.fileMods` |
| `general.json` | `profileShare.fileGeneral` |
| `controls.json` | `profileShare.fileControls` |
| `performance.json` | `profileShare.filePerformance` |
| `sound_settings.txt` | `profileShare.fileSounds` |
| `profanity_filter.txt` | `profileShare.fileProfanityFilter` |
| `staff_mods.json` | `profileShare.fileStaffMods` |

The Java walk accepts any `.json`/`.txt` path (§1.4), so this table is the UI's label set for
the files Lunar normally writes, not an allow-list of its own.

### 1.5 Transport and auth

`[LOCAL]` API base is `ServiceEndpoints.bxcdwajhcilytd()` = `https://api.lunarclientprod.com`
in production, `https://api.lunarclientdev.com` when `devServices=yes`
(`ServiceEndpoints.java:63-88`). A `serviceOverrideApi` env var or system property wins.

`[LOCAL]` The `Authorization` value is a Lunar-authenticator JWT:

- `xfnreccgbuixsy.izgogcvahavmfy` (`xfnreccgbuixsy.java:243-273`) requires a signed-in account
  whose session profile UUID is the current one, then obtains a token for the service name
  `GAME_PROFILE_SHARE` (constant at :54).
- First try uses the cached token provider (`qvzfbfwnvijvic`); on `HTTP_401` it forces a fresh
  authenticator connection (`uzevifljxxjari.cmedmpcyigswvh("GAME_PROFILE_SHARE", false, ...)`,
  :262) and retries once.
- The authenticator socket is `wss://authenticator.lunarclientprod.com/game` and sends
  `X-Initiator: GAME_PROFILE_SHARE` (`uzevifljxxjari.java:157-168`).
- The token is sent **raw** in `Authorization` (`mwcxczkftgsfrw.java:62`, :69, :100), not
  `Bearer <jwt>`.
- Request timeout 30 s, connect timeout 10 s (`mwcxczkftgsfrw.java:41-42`); authenticator
  connect timeout 45 s (`uzevifljxxjari.java:187`); token future timeout 30 s
  (`xfnreccgbuixsy.java:253`).

Download bound `[LOCAL]` `mwcxczkftgsfrw.java:43-44`, :303-369: success bodies are capped at
`9,437,184` bytes (9 MiB, zip overhead above the 8 MiB upload cap); error bodies at `65,536`
bytes. `Content-Length` above the cap aborts before reading.

### 1.6 REST surface

`[LOCAL]` `mwcxczkftgsfrw.java`:

| Method | Path | Auth | Request body | Response |
|---|---|---|---|---|
| `POST` | `/game/profile/share` | yes | `{"name":displayName,"files":[{"path":..,"content":..}]}` | `{"id":"LCPS-..."}` |
| `GET` | `/profile-share/list` | yes | - | `{"shares":[{"id","name","uploadedAt"}],"limit":int}` |
| `DELETE` | `/profile-share/delete` | yes | `{"id":"LCPS-..."}` | `{"success":true}` |
| `GET` | `/profile-share/view?id=<urlencoded>` | no | - | `{"id","name","uploader":{"username"},"uploadedAt","files":[{"path",...}]}` |
| `GET` | `/profile-share/download?id=<urlencoded>` | no | - | raw zip bytes |

- `uploadedAt` is parsed with `Instant.parse` (ISO-8601).
- `limit` must be a positive integer; a missing/invalid value is an `IOException`
  (`mwcxczkftgsfrw.java:77-91`).
- `id` is URL-encoded with `URLEncoder.encode(..., UTF_8)`.
- Error envelope on non-200: `{"errorCode":..,"error":..}` -> `vtgahhlclhpdcp(status, code, msg)`;
  if the body is not that shape the code becomes `HTTP_<status>` (`mwcxczkftgsfrw.java:213-224`).

Error-code to lang mapping `[LOCAL]` `xfnreccgbuixsy.java:291-301`:
`PROFILE_NOT_FOUND` -> `profileImportNotFound`, `PROFILE_DELETED` -> `profileImportRemoved`,
`NAME_CONTAINS_PROFANITY` -> `profileShareProfanity`, `PROFILE_SHARE_LIMIT_REACHED` ->
`profileShareLimitReached` / `profileShareLimitReachedGetPlus` (Lunar+), `PROFILE_EMPTY` ->
`profileShareEmpty`, `PROFILE_TOO_LARGE` -> `profileShareTooLarge`, `PLAYER_NOT_FOUND` ->
`profileSharePlayerNotFound`, `HTTP_401` -> `profileShareOffline`, `HTTP_404` ->
`profileShareUnavailable`.

`[LOCAL]` `PROFILE_NOT_FOUND` and `PROFILE_DELETED` are treated as success when deleting a
share (`torqbpmxkrvrjt`, `xfnreccgbuixsy.java:56`, :120-143): the local profile keeps its
settings and only the share fields are cleared.

### 1.7 UI

Entry points `[LOCAL]`:

- `ModMenuWidget.java:247-249` - the profile rail share button calls
  `vcgpckbrrqrisb.wdqzazfinjiftb()`, which calls `xfnreccgbuixsy.shzmthyiflbbue()`.
- `xfnreccgbuixsy.shzmthyiflbbue()` (`:150-158`) reads the clipboard; if it holds an `LCPS`
  code already shared by this install it is cleared, and the page opens in `IMPORT` or
  `MANAGE` mode.
- `ProfileEditorScreen.java:161-170` - the "Share" button calls
  `xfnreccgbuixsy.vflgizhktrulkc(profile)`; its label toggles between `shareProfile` and
  `profileSharing` while a share is in flight (`ProfileEditorScreen.java:405`).
- `ekiyzwcrdacvov.java:15` - WebOSR route registration:
  `.zhjomtngftcwoz("profileShare", jkyluhzjuxblpx.class, jkyluhzjuxblpx::new)`.

Screen payload `[LOCAL]` `kftilxnslekfwu.java:22-27`: `{"mode":"manage"|"import","code":<code|null>}`.

Bridge payload `[LOCAL]` `jkyluhzjuxblpx.provide()` (:61-78):

```json
{"profiles":[{"name":..,"displayName":..,"active":..}],"maxProfiles":8}
```

Bridge callbacks `[LOCAL]` `jkyluhzjuxblpx.java` (confirmed by research/134 §3):

| Callback | Java signature | Behaviour |
|---|---|---|
| `share` | `void share(PromiseJS<String>, String profile)` | upload; resolve code |
| `list` | `void list(PromiseJS<JsonObject>)` | `{shares,limit}` |
| `stopSharing` | `void stopSharing(PromiseJS<Void>, String code)` | delete share, clear local fields |
| `copyCode` | `void copyCode(String code)` | clipboard + notification |
| `clipboardCode` | `String clipboardCode()` | first `LCPS` code in clipboard, else `""` |
| `preview` | `void preview(PromiseJS<JsonObject>, String code)` | `view`, cached by id |
| `importShared` | `void importShared(PromiseJS<JsonObject>, String code, String pathsJson, @Nullable String sourceProfile)` | download + import |
| `close` | `void close()` | closes the WebOSR screen |

Shipped JS behaviour `[LOCAL]` profile-share-view.js:

- Two tabs: `Shared Profiles` (`manage`) and `Import Profile` (`import`); payload default
  `{profiles:[],maxProfiles:8}`.
- Manage tab: profile dropdown + Share button, then the shared list (code, `Shared on <date>`,
  Copy Code, Stop Sharing with a confirm step), slot usage `$0 of $1 share slots used`.
- Import tab: code input + Paste button (uses `clipboardCode`), auto-preview on a changed code,
  uploader/date card, file checkboxes, and "Import as" `New Profile` or `Copy of Mine`
  (copy mode adds a profile picker). Import is disabled when the local profile list is full.
- File labels come from the `xe` map in §1.4.

Lang keys `[LOCAL]` `en_US.json:8101-8143` (`gui.components.profileShare.*`), `:8149-8152`
(`shareProfile`, `profileSharing`, `profileShareContents`), `:9256-9274` (notification text),
`:9380` (`profileListFull`).

### 1.8 Import pipeline

`[LOCAL]` `alqlrsbtzbuumk.java` + `xfnreccgbuixsy.java`:

1. `preview(code)` calls `GET /profile-share/view`, caches the `etchwlbqbrsgdk` record by id
   (`jkyluhzjuxblpx.java:114-125`, :129-131). Import without a cached preview rejects with
   `PREVIEW_REQUIRED`.
2. `importShared` intersects the requested paths with the server's list, then calls
   `GET /profile-share/download`.
3. Destination name: `nouiqgysgwklvu(shared.name)` strips everything outside
   `[A-Za-z0-9 ._-]`, collapses whitespace, caps at 20, trims trailing dots, falls back to
   `Shared Profile` for empty or Windows-reserved names (`alqlrsbtzbuumk.java:435-451`);
   collisions get ` (2)`, ` (3)`, ... (`:453-463`).
4. Two modes: `New Profile` creates a directory and extracts into it (`:60-81`); `Copy of
   Mine` copies the chosen profile first and overlays the selected files (`:83-109`).
5. Zip extraction (`lytefdbiscmdsj`, `:214-293`) validates every entry:
   selected path, valid path rules, `normalize()` stays under the destination (zip-slip),
   no duplicate entry (case-insensitive), no symlink in the destination chain,
   per-file/total/count caps re-checked, JSON parsed, sensitive keys filtered, non-ASCII
   escaped to `\uXXXX`, then written.
6. Every selected file must be present or the import fails
   (`The archive is missing selected profile files`).
7. Missing config-manager files are backfilled with
   `{"version":<>, "coreVersion":<>}`. `mods.json` / `staff_mods.json` are backdated relative
   to the newest `mods/*.json`, and imported mod files are timestamped newer than their
   `mods.json`, so the newer record wins (`lficvhsyyvgisz`, :133-169;
   `cndcrnerzbbavx`, :171-201).
8. Import is refused when the profile list already has 8 entries (`qvpoyboxtkucrr`,
   `xfnreccgbuixsy.java:395-402`) or when no file was selected (`profileImportNoFiles`).

### 1.9 Adjacent: profile import from other clients

Not share codes, but the same "Import Profile" family:

- `[LOCAL]` `abuzhjdbnjcpcd` (WebOSR `profileImport`) exposes `feather`, `badlion` and `dawn`
  profile files, `maxImports = max(0, 8 - profileCount)` (`abuzhjdbnjcpcd.java:40-47`), and
  `importProfiles(source, pathsJson)` (`:80-117`).
- `[LOCAL]` `FeatherProfileImporter` reads a Feather JSON, maps mods/options through
  `buenvifhuzgdnr`, clamps numeric options to their `NumberRule`, writes
  `mods.json`/`general.json`/`controls.json`/`performance.json` into a new Lunar profile and
  registers it (`FeatherProfileImporter.java:34-114`).

### 1.10 `SharedProfileChangedPush` is a different feature

`[LOCAL]` `com.lunarclient.websocket.sharedprofile.v1.SharedProfileChangedPush` has
`shared_profile_id` (field 1), `head_revision` (field 2) and `kind` (field 3), with
`ChangeKind` = `UNSPECIFIED, REVISION_PUBLISHED, MEMBERSHIP_CHANGED, ROLE_CHANGED, REMOVED,
DELETED, QUARANTINED, RELEASED` (`SharedProfileChangedPush.java:29-34`, :554-563).

`[LOCAL]` negative finding: no class in the corpus references `SharedProfileChangedPush` or
the `sharedprofile` package outside the generated proto files themselves. The `LCPS` flow is
the separate REST surface above. `[INFERRED]` The push belongs to a collaborative/team
profile backend that this client build does not consume.

---

## 2. Skin changer

### 2.1 Saved-skin store

`[LOCAL]` `pujjcdwcanomqa` (SavedSkinDataProvider) extends `lswegndsayogmp`
(String -> `dxdbnrkqlovdpz`) and implements `iqhqbbhellicit`, `ttcbokqrwkigpz` and the
WebOSR payload interface.

- File name: `saved_skins.json` (`pujjcdwcanomqa.java:64-66`), under
  `~/.lunarclient/settings/game` (`yuwbictomkpqsz.tevthjnkazqhem`, resolved at
  `yuwbictomkpqsz.java:132-133`).
- Map key: texture URL. Value `dxdbnrkqlovdpz` = `{url, skinType, name}` with
  `hash = FilenameUtils.getBaseName(url)` (`dxdbnrkqlovdpz.java:18-23`, :42-50).
- Persisted record `adikhdsmrnrgid` = `{type, name, favoriteIndex?}`; the codec tolerates a
  legacy non-object entry as `CLASSIC, "unnamed skin"` (`pujjcdwcanomqa.java:319-346`).
- Favourite ring is capped at 8 (`cebngkferxixui`, :76-84). Non-favourites keep
  `favoriteIndex = -1`.
- When the file is absent, one default entry is seeded per skin-type enum value
  (`init`, :174-183). Observed oddity: `qgwhbeuwcfwkfs` always stores the entry with
  `SLIM` even for the `CLASSIC` default texture (`:165-168`).
- Payload `grxjnzdzzrhuha` (:226-247): `{actual, skinTypes, savedSkins}`; each saved skin is
  `{url, skinType, name, hash, favoriteIndex}` and each skin type is
  `{name, userFriendlyName, defaultSkinUrl}`.
- Model detection `[LOCAL]` `kxotdxbauiutgm(UUID)` = `(uuid.hashCode() & 1) == 1` -> `SLIM`,
  else `CLASSIC` (:261-263) - the vanilla UUID-parity rule.

`[LOCAL]` Skin type enum `fioztshokqbtpx`:

| Name | Friendly | Default texture |
|---|---|---|
| `CLASSIC` | `Steve` | `http://textures.minecraft.net/texture/1a4af718455d4aab528e7a61f86fa25e6a369d1768dcb13f7df319a713eb810b` |
| `SLIM` | `Alex` | `http://textures.minecraft.net/texture/3b60a1f6d562f52aaebbf1434f1de147933a3affe0e764fa49ea057536623cd3` |

### 2.2 UI bridge

`[LOCAL]` The `savedSkins` provider is part of the cosmetics WebOSR screen
(`ggiklkyijfxfej.java:15`, `yvjkcnbtugubgp.java:23`). The JS calls these bridge methods
(`[LOCAL]` index5.js: `savedSkin.add|apply|delete|rename|save|setFavorite|updateSkinType`),
matching the `@CallbackJS` table:

| Callback | Java signature | Behaviour |
|---|---|---|
| `add` | `void add(String input)` | username or URL; saves/upload |
| `apply` | `void apply(String hash)` | make a saved skin current, upload it |
| `delete` | `void delete(String hash)` | remove; switch away if current |
| `rename` | `void rename(String hash, String name)` | rename |
| `save` | `void save()` | persist; re-upload if model changed |
| `setFavorite` | `void setFavorite(String hash, Boolean fav)` | reorder the 8-slot favourite ring |
| `updateSkinType` | `void updateSkinType(String hash, String type)` | classic/slim |

`[LOCAL]` Lang block `skinchanger` (`en_US.json:8912-8917`): `hint`, `apply`,
`editSkinNamePlaceholder`, `btnClassic`, `btnSlim`. Notifications at `:9198-9222` and
`:9281-9283`.

### 2.3 Texture upload

`[LOCAL]` `umberbgjrmpqbb.java` - this is Mojang's skin API, not a Lunar endpoint:

- Endpoint constant: `https://api.minecraftservices.com/minecraft/profile/skins`
  (`:206-212`).
- `POST` multipart/form-data with `variant=<classic|slim>` and
  `file=("skin.png","image/png",bytes)`; header `Authorization: Bearer <accessToken>`
  (`:96-116`).
- Access token comes from the selected account (`ymdirrspcitexb.kfkmwqlgjwaiol()` ->
  `xtzdrikyhabogn.getAccessToken()`); no account or expired token logs and aborts
  (`:82-95`).
- One upload at a time: static `AtomicBoolean kdsabhwgusjqeb`; a second call notifies
  `skinChangerBusy` (`:91-95`, :47-49).
- Timeouts: 15 s connect, 30 s request (`:42-44`).
- Error mapping (`:173-195`): HTTP 429 -> rate-limited message; `errorMessage`
  `Could not read image data.` / `Invalid skin image` -> invalid-URL message; anything else
  -> `Non-200 status code ...`.
- The image bytes come either from a direct URL download (15 s timeout, `:152-158`) or from
  the saved texture in the local map.
- After a successful upload the session profile is refreshed
  (`Bridge3_28.bridge$refresh`, :61-67).

### 2.4 Apply, save, delete

`[LOCAL]` `gqltuanwwlhfez.java`:

- `apply(hash)` (:164-197): set the selected skin as current, update every outfit that used
  the old skin, upload the texture to Mojang, then push the texture location to the player
  (`bridge$setSkinLocation`).
- `save()` (:329-358): persists; if the model changed it re-uploads and updates the type.
- `delete(hash)` (:199-238): busy guard; if it is the current skin, revert to the session
  profile's skin (`dguqjbuumylauw`), upload that, update outfits, then remove the entry.
- `add(input)` (:240-313): `http(s)://` inputs download and upload the image; anything else
  is resolved as a username through the session service and saved.
- `setFavorite` reorders and persists the 8-entry ring.
- Drag-drop accepts one `.png`/`.jpg`/`.jpeg` at a time (`ysgjurlshuefep`, :48-135).

Skin resource cache `[LOCAL]` `jkxotunvswnhvx` (`util/net`): texture location per hash,
primary-skin resolution from the session profile, cape texture lookup
(`getSkinLocation(profile, Type.CAPE)`, :61), and a 30 s retry backoff when the primary skin
cannot be resolved yet (`:38`, :161-176).

### 2.5 Capes and cloaks

`[LOCAL]` Capes are cosmetics, not part of the saved-skin file:

- `CosmeticCategoryType.CLOAK("cloak", ..., "lunar")` (`CosmeticCategoryType.java:24`).
- `OutfitManager.xyjbojfbaapksw(UUID)` returns the equipped `CLOAK` cosmetic from that
  player's outfit (`OutfitManager.java:406-417`).
- `Outfit` carries `skin_hash` in its proto form, tying an outfit to a saved skin
  (`Outfit.java:48-76`, proto field 7).
- Cloth cloaks: `ClothCloakUpdater` builds a 22x17-cell cloth mesh with physics
  (`ydiaerigoioaux = 22`, `ClothCloakUpdater.java:53-59`); flat cloaks use the vanilla
  `bipedCloak` box. Full render detail is in `research/114-lunar-cosmetic-render-categories.md`.
- The session's own vanilla cape texture is looked up separately
  (`jkxotunvswnhvx.kgzaalwdysxfaq`, `Type.CAPE`).

Our repo already models the wire half: `crates/ojbs-accounts/src/skins.rs`
`Cape { id, state, url, alias }` (max 8 capes, https URLs) and
`crates/ojbs-cosmetics/src/equip.rs` handles backpack-vs-cloak conflicts.

---

## 3. Account and profile metadata

### 3.1 `accounts.json`

`[LOCAL]` `ymdirrspcitexb` (AccountManager) reads/writes
`~/.lunarclient/settings/game/accounts.json` (fallback `launcher_accounts.json` in the
Minecraft data dir when the file cannot be created; `ymdirrspcitexb.java:146-163`).

Document shape `[LOCAL]` (`ymdirrspcitexb.tuegjxmbfauouv`, :594-605;
`xtzdrikyhabogn.djjzrttvgwvcss`, :79-98):

```json
{
  "mojangClientToken": "...",
  "activeAccountLocalId": "...",
  "accounts": {
    "<localId>": {
      "accessToken": "...",
      "accessTokenExpiresAt": "ISO-8601",
      "localId": "...",
      "refreshToken": "...",
      "remoteId": "...",
      "type": "Xbox",
      "username": "...",
      "minecraftProfile": { "id": "<32 hex>", "name": "..." },
      "avatar": "...",
      "eligibleForMigration": false,
      "hasMultipleProfiles": false,
      "legacy": false,
      "persistent": true,
      "userProperites": []
    }
  }
}
```

- `userProperites` is Lunar's spelling, not a transcription error
  (`[LOCAL]` `ttolieltbyztkm.java:25`, :37; verified as a constant-pool string).
- Only `Xbox` accounts are loaded; `Mojang` entries are skipped
  (`ymdirrspcitexb.java:375-425`).
- An `accessTokenExpiresAt` more than 14 days in the future marks the account invalid
  (`:388-392`).
- JWT `iat` / `exp` are decoded for ordering and last-used display (`xtzdrikyhabogn.java:104-112`).
- Switching account sets the game session as
  `bridge$setSession(name, uuid, accessToken, "msa")` (`xtzdrikyhabogn.java:114-128`).
- The `accounts` UI payload exposes `uuid, username, accountType, validSession, loading,
  invalid, localId, lastUsedAt, lastUsedAtReadable, createdAt`
  (`xtzdrikyhabogn.provide`, :130-151).

### 3.2 `profile_manager.json` and profile folders

`[LOCAL]` `wqplyigusdcloy` (ProfileManager) owns
`~/.lunarclient/settings/game/profile_manager.json` and one folder per profile under
`settings/game/<name>/`.

Entry shape `[LOCAL]` (`yqdqcfderwauzc`, `wqplyigusdcloy.java:199-216`):

```json
{"name":..,"displayName":..,"default":..,"active":..,"iconName":..,"server":..,
 "shareCode":..,"shareHash":..}
```

- `shareCode` / `shareHash` are nullable. A profile copied inside Lunar starts unshared:
  `kehuirftdomfkc` copies the folder but builds a fresh `ProfileImpl` whose share fields are
  null (`wqplyigusdcloy.java:142-160`). Our launcher also drops them on copy (`raw_for_copy`)
  while preserving every other unknown key (§5).
- Profile limit is the interface constant `vcgpckbrrqrisb.cpoayrsjlkyzjl = 8`
  (`vcgpckbrrqrisb.java:9`).
- Built-in profiles when the file is missing: `Default` plus `Arena PvP`,
  `Hypixel Skyblock`, `UHC` (`wqplyigusdcloy.java:218-263`), with icons `crossed-swords`,
  `hypixel`, `apple` and default files copied from
  `assets/profiles/<lower_snake_name>/{controls,general,mods,performance}.json`
  (`ModProfileManager.java:12`, :21-35).
- Profile icons are `lunar:icons/profiles/<iconName>.png` (`wfogtbicsdcfjj.java:37-39`, :62-69).
- The four default settings files are `controls.json`, `general.json`, `mods.json`,
  `performance.json`; profile folders can also contain `mods/*.json`, `sound_settings.txt`,
  `profanity_filter.txt` and `staff_mods.json` (the share UI's file map, §1.4).
- The WebOSR `profile` payload exposes `activeProfile`, `defaultProfiles`, `profiles`
  (`wqplyigusdcloy.provide`, :297-314), mirrored by our helper's `webUiProfilesJson`.

### 3.3 Session identity

`[LOCAL]` `lxaewevwrnmfde` (session facade):
`bridge$getPlayerID()`, `bridge$getUsername()`, `bridge$getToken()`, `bridge$getProfile()`,
and `bridge$getId()` = `getProfile().bridge$getId()` (`lxaewevwrnmfde.java:8-29`).
`kqeksvoyfvymvd` is the persisted `MinecraftProfile {id, name}` pair used by `accounts.json`.
`roawjtmznsdcew` is the GameProfile bridge; `xqjpvupnwspita.CURRENT` gates the legacy vs
modern profile-texture API.

### 3.4 Protobuf metadata surfaces

| Proto | Fields | Evidence |
|---|---|---|
| `lunarclient.common.v1.MinecraftSkin` | `texture_id=1` (string), `model=2` (`UNSPECIFIED=0, CLASSIC=1, SLIM=2`) | `[LOCAL]` `research/data/lunar-protocol-protos/.../lunarclient_common_v1_skin.proto`; `MinecraftSkin.java:26-29` |
| `lunarclient.apollo.common.v1.Profile` | `id=1` (Uuid), `texture=2`, `signature=3` | `[LOCAL]` `research/apollo/protos/.../profile.proto`; `com/lunarclient/apollo/common/profile/Profile.java:7-18` |
| `lunarclient.websocket.cosmetic.v2.Outfit` | `id=1, name=2, cosmetics=3, favorite=4, created_at=5, updated_at=6, skin_hash=7, badge_id=8` | `[LOCAL]` `lunarclient_websocket_cosmetic_v2_common.proto:41-57` |
| `lunarclient.websocket.sharedprofile.v1.SharedProfileChangedPush` | `shared_profile_id=1, head_revision=2, kind=3` | `[LOCAL]` `SharedProfileChangedPush.java:29-34` |

---

## 4. What the launcher / UI does

- `[LOCAL]` Sharing is an **in-game WebOSR page** (`profileShare` route), not a launcher page.
  The launcher bundle `profile.js` contains no `LCPS` or `profileShare` strings.
- `[LOCAL]` The page has two tabs (manage/import); manage uploads a whole profile and lists
  your shares with copy/stop; import previews a code, shows uploader/date/files, lets the
  user pick files and import as a new profile or a copy of one of theirs.
- `[LOCAL]` The launcher-side skin changer is a separate page, `/skin-changer`
  (`skin-changer.js`, Three.js), with Skin / Cape / Preset tabs, variant, cape cards,
  history and presets, driven by `window.lunar.skin.*` -> `auth:*skin*` IPC
  (research/124 §6.5). Our launcher does not have it (research/124 §8.1 marks it `lack`).
- `[LOCAL]` The in-game skin changer lives under the cosmetics WebOSR screen as the
  `savedSkins` bridge, with the seven callbacks in §2.2.

---

## 5. Our delta

| Area | Lunar | Ours | Evidence |
|---|---|---|---|
| Profile share REST client | share/list/delete/view/download | **lack** | no `profile-share` endpoint in repo; `rg` over `crates`/`java` |
| Share token | `GAME_PROFILE_SHARE` authenticator JWT | **lack** | `crates/ojbs-launch/src/game_ipc/services.rs:27-57` has no profile-share service |
| Share page payload | `profileShare {profiles,maxProfiles}` | **lack** | `java/ojbs-helper/src/OjbsHelper.java` `webUiPayload` has no `profileShare` case |
| Share button in profile rail | opens share/import page | **toast** | `java/ojbs-helper/src/OjbsScreen.java:2738` `toast("Profile sharing is not wired")` |
| Share code parser | `LCPS-[A-Za-z]{12}` | **lack** | no `LCPS` in repo sources |
| `shareCode`/`shareHash` persistence | in `profile_manager.json`; copies start unshared | **have (pass-through)** | `crates/ojbs-launch/src/gui/profiles.rs:41-52`, `:99-108`; copy strips them at `:953-961` |
| Local profile import | Feather/Badlion/Dawn + Lunar folder | **partial** | launcher `profiles.rs` import-from-Lunar; helper has no Feather/Badlion/Dawn bridge |
| Saved skins payload | `{actual,skinTypes,savedSkins}` with url/type/hash/index | **partial** | `OjbsHelper.webUiSavedSkinsJson` (`:24542-24580`) returns `{savedSkins,actual:null}`, no `skinTypes`, no `url`/`skinType` |
| Skin changer write path | add/apply/delete/rename/save/favorite/model | **lack** | no `savedSkin.*` bridge in helper |
| Skin texture upload | Mojang `/minecraft/profile/skins` | **lack** | no upload call in `java`/`crates` |
| Launcher skin-changer page | `/skin-changer` (Skin/Cape/Preset) | **lack** | research/124 §8.1 |
| Capes | cosmetic `CLOAK` + outfit + cloth cloak | **partial** | `crates/ojbs-accounts/src/skins.rs` parses capes; `crates/ojbs-cosmetics/src/equip.rs` cloak conflicts; renderer per 114 |

---

## 6. Top-6 build order

| # | Size | Build | Deliverable | Evidence |
|---|---|---|---|---|
| 1 | **S** | `profileShare` payload + code parser/clipboard | Serve `{profiles,maxProfiles:8}`; implement `clipboardCode`, `copyCode`, `close`; shared `LCPS` regex with boundary + uppercase normalisation | `jkyluhzjuxblpx.provide` :61-78; `vvvciorukvbcdh` :10-19 |
| 2 | **M** | Profile share REST client + `GAME_PROFILE_SHARE` token | Five routes, raw-JWT auth, 30 s timeout, 9 MiB download cap, error-code envelope, 401 retry | `mwcxczkftgsfrw`; `xfnreccgbuixsy` :216-321; `uzevifljxxjari` :157-168 |
| 3 | **M** | Share and import pipeline | Upload walk + SHA-256 hash reuse; zip import with path rules, 200/1 MiB/8 MiB caps, zip-slip and symlink guards, sensitive-key filter, new/copy modes, default-file backfill | `xfnreccgbuixsy` :323-371; `alqlrsbtzbuumk` :214-293; `tbmhsjppsmcami` |
| 4 | **S** | Saved-skins payload parity | Add `url`, `skinType`, `favoriteIndex`, `actual`, `skinTypes`; keep the read-only source (`saved_skins.json`) and an explicit cap | `pujjcdwcanomqa` :226-247; `dxdbnrkqlovdpz.provide` :42-50; `fioztshokqbtpx` |
| 5 | **M** | Skin-changer write path | Mojang texture upload with Bearer token, busy flag, error mapping; `add/apply/delete/rename/save/setFavorite/updateSkinType`; 8-favourite ring | `umberbgjrmpqbb`; `gqltuanwwlhfez`; `pujjcdwcanomqa` |
| 6 | **L** | Launcher `/skin-changer` page | 3D preview + Skin/Cape/Preset tabs, history, presets, cape cards, upload IPC; uses the same saved-skin and Mojang upload core as #5 | research/124 §6.5, §8.1 |

Order rationale: #1 is the read-only UI slice and proves the bridge; #2 unblocks all network
ops; #3 is the payload path; #4 is a small parity fix; #5 and #6 share the upload core, so
#5 lands first and #6 builds the full surface on it.

---

## 7. Negative findings

- No `LCPS` code generator exists in the corpus; only the parser `vvvciorukvbcdh`.
- No consumer of `SharedProfileChangedPush` / `sharedprofile` outside generated protos.
- `ProfileShareWidget` is the crosshair editor, not profile sharing (`gui.crosshair_edit`).
- `MaskedProfileResponse` is a SkyBlock profile wrapper, not account/profile sharing.
- The launcher UI bundle `profile.js` has no share strings; sharing is in-game WebOSR only.
- No local file export of a profile exists in the corpus; "export" is the server upload.
- The share code alphabet beyond `[A-Za-z]` and the code generation scheme are not recoverable
  from the client.
- Our helper has no `profileShare` payload provider and no `savedSkin.*` bridge callbacks.

---

## 8. Verification

Claims ledger (27 claims) against `%TEMP%\lunar-re`:

```
summary: 27 pass, 0 fail, 0 unknown (27 total)
```

Covered: `xfnreccgbuixsy`, `vvvciorukvbcdh`, `mwcxczkftgsfrw`, `tbmhsjppsmcami`,
`pujjcdwcanomqa`, `dxdbnrkqlovdpz`, `gqltuanwwlhfez`, `jkyluhzjuxblpx`,
`umberbgjrmpqbb`, `xtzdrikyhabogn`, `ttolieltbyztkm`, `wfogtbicsdcfjj`,
`wqplyigusdcloy`, `SharedProfileChangedPush`, plus the key string constants
(`GAME_PROFILE_SHARE`, the `LCPS` regex, `saved_skins.json`, `shareCode`,
`AUTO_TEXT_HOTKEY`, the Mojang skin endpoint, `/game/profile/share`,
`/profile-share/view?id=\u0001`, `\u0001\u0001profile_manager.json`).

Two initial claims failed and were corrected, not waived: Java string concatenation in the
class file stores `/profile-share/view?id=\u0001` and `\u0001\u0001profile_manager.json`
(the `\u0001` are concat placeholders), so the exact claim strings must include them.

Caveat: `ojbs-decomp verify` loads `.class` files only, so it ran against the installed class
tree, not the named source tree; the named tree supplied the class/member shapes and the lang
and UI bundle supplied the user-facing behaviour.
