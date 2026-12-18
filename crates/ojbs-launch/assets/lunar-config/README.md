# Lunar Client default configs

Private-use extraction of Lunar Client's own settings/defaults from this machine's
Lunar install. Nothing here is read from the Lunar install at runtime; these are
local copies. Lunar-derived content is local-only and must be replaced with
original or properly licensed material before any public release.

Sources:

- `%USERPROFILE%\.lunarclient\settings\` (the live launcher/Default-profile settings)
- `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (the shipped built-in profiles
  and the settings-conversion schema)

Every copied file is listed with size and SHA-1 in `MANIFEST.txt` (destination path,
bytes, sha1, source path).

## Layout and what each file is

```text
lunar-config/
  launcher/launcher.json            Lunar launcher-wide settings (redacted)
  game/version                      game-settings schema version (44)
  game/Default/                     the Default game profile
    general.json                    global game toggles
    controls.json                   Lunar-side keybinds (waypoints)
    performance.json                performance toggles
    cosmetic-controls.json          cosmetic keybinds
    cosmetics.json                  equipped cosmetics
    staff_mods.json                 staff-mod toggles
    sound_settings.txt              Lunar sound settings
    profanity_filter.txt            user profanity list (empty)
    mods.json                       per-mod config: toggles, HUD positions, keybinds (redacted)
    mods/*.json                     per-mod persisted options (one file per mod)
  builtin-profiles/
    arena_pvp/{controls,general,mods,performance}.json
    hypixel_skyblock/{controls,general,mods,performance}.json
    uhc/{controls,general,mods,performance}.json
  conversion/V0toV1/
    options.json                    old flat option key -> new setting key
    enumValues.json                 enum option names/values
    features.json                   feature list used by the converter
```

- `launcher/launcher.json` is the launcher's global document
  (`{ "settings": { ... } }`). Lunar's launcher reads it for heap, language, launch
  behaviour and social/privacy defaults. Our `crates/ojbs-launch/src/profile.rs`
  already reads the live copy for `allocatedMemory` and `gameDirectory`.
- `game/Default/*` is the profile Lunar starts from when a user has no override.
  `mods.json` is the aggregate mod document (each mod's toggle, HUD anchor and
  keybind); `Default/mods/<MOD>.json` is that mod's own persisted option block.
  The per-mod files that contain only `{"version":44,"coreVersion":4}` mean
  "no override - use the mod's built-in defaults".
- `builtin-profiles/*` are the three profiles bundled in `lunar.jar`
  (`assets/profiles/...`), byte-identical to the live profiles of the same name.
  They are the pristine defaults for PvP/SkyBlock/UHC, without any user edits.
- `conversion/V0toV1/*` is the settings migration schema. `options.json` maps
  legacy flat keys (`render_distance_nr`, `gui_scale_nr`, ...) onto the current
  setting names; it is the authoritative list of what Lunar considers a setting.

## Key default values

Launcher (`launcher/launcher.json`):

| Key | Default | Meaning |
|---|---|---|
| `allocatedMemory` | `3072` | JVM heap in MB (`-Xmx3072M`) |
| `language` | `en_US` | UI language (pairs with `lunar-lang`) |
| `afterLaunchAction` | `HIDE` | hide the launcher window after launch |
| `advancedMode` | `false` | simple settings UI |
| `gameBranch` | `master` | game build branch |
| `gameDirectory` | `C:\Users\jpzan\AppData\Roaming\.minecraft` | instance directory |
| `discordRichPresence.enabled` / `hideWhenIdle` | `true` / `true` | Discord presence |
| `computerStartup` | `DOCKED` | launch on startup behaviour |
| `allowFriendRequests` | `true` | social default |
| `lastSeenVisibility` / `socialsVisibility` / `radio.playingVisibility` | `1` | visibility defaults |
| `defaultScreenshotUploadPrivacy` | `2` | screenshot privacy default |
| `incomingGiftPrivacy` / `wrappedLeaderboardVisibility` / `cosmeticOwnershipVisibility` | `1` | privacy defaults |

Game (`game/Default/*`):

- Schema `version: 44`, `coreVersion: 4`.
- `general.json`: `rawMouseInput: true`, `mainMenuMuted: false`, `pollingRateWarning: false`.
- `controls.json`: `addWaypoint: KEY_NONE`, `waypointsKeybind: KEY_NONE`.
- `mods.json` explicit toggles - **off**: `BOSSBAR`, `COOLDOWNS`, `COORDINATES`,
  `DIRECTION_HUD`; **on**: `FPS`, `CPS`, `NICK_HIDER`, `AUTO_TEXT_HOTKEY`,
  `MEDIA_PLAYER`, `OVERLAY_MOD`; `LIGHT_OVERLAY.enabledToggle: true`.
- Mod keybinds in `mods.json`: `ZOOM` = `KEY_LMENU` (LAlt), `FREELOOK` = `KEY_V`,
  `WAYPOINTS.toggleWaypoints` = `KEY_RBRACKET`.
- Every mod without `"enabled"` uses the mod's own default (normally on).

Not present in Lunar's settings tree: window resolution, GUI scale, FPS limit,
render distance, FOV, gamma and vanilla keybinds. Lunar leaves those to the
instance's vanilla `options.txt`; there is no pristine default `options.txt` in
the install (the live one is user-adjusted and was not copied). The OptiFine jar
also ships no options file - its defaults are code constants. For 1:1 defaults,
our launcher should generate a default 1.8.9 `options.txt` on first run rather
than copying a user's.

## Where our launcher/helper should consume these

- `crates/ojbs-launch/src/profile.rs` - already parses the live
  `.lunarclient/settings/launcher.json`; use
  `assets/lunar-config/launcher/launcher.json` as the fallback when no Lunar
  install exists.
- `crates/ojbs-launch/src/gui/config.rs` - seeds its own config from Lunar
  settings (`allocatedMemory`, memory precedence); same fallback.
- `crates/ojbs-launch/src/gui/lunar_assets.rs` - the existing pattern for a
  local Lunar-derived asset root (`REL_ROOT` + env override). Mirror it for
  `assets/lunar-config` (e.g. `OJBS_LUNAR_CONFIG_DIR`).
- `crates/ojbs-launch/src/launch.rs` - `-Xmx` at line 271, and `display_args()`
  (line 153) for `--width` / `--height` / `--fullscreen`.
- `java/ojbs-helper` - no language reader yet. `OjbsScreen` should resolve its
  strings from `assets/lunar-lang/lang/lunar/<locale>.json` (keyed by locale,
  `en_US` fallback), matching how Lunar names its translation keys.

## Redactions and exclusions

Redacted values (kept as JSON strings, noted in `MANIFEST.txt`):

- `launcher/launcher.json`: `settings.gameProfile` (account-profile UUID) ->
  `"<redacted: account profile UUID>"`.
- `game/Default/mods.json`: `NICK_HIDER.options.ownName` (player name) ->
  `"<redacted: player name>"`.

The `gameDirectory` path is kept (paths are not treated as personal data).

Not copied: `accounts.json` and `game-backup(s)/accounts.json` (account data),
`cache.json` (session cache), `internal.json` (owned cosmetics), `saved_skins.json`,
`statistics.json`, `waypoints.json`, `jams.json`, `profile_manager.json`,
`metadata_fallback.json`, `main_menu_theme_manager.json`, locks and integrity
hashes, and the user-modified non-Default profiles (their pristine built-in
equivalents are under `builtin-profiles/`). No logs, screenshots or tokens.
