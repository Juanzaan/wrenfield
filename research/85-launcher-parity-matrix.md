# 85 — Launcher parity matrix (Lunar Client launcher vs `ojbs-launch`)

**Desk:** audit worker subagent. **Date:** 2026-12-18. **Repo:** `C:\Users\jpzan\Downloads\ojbs-lunarclient making` (Windows).
**Inputs:** `research/43-lunar-launcher-internals-re.md`, `research/04-launcher-ux.md`,
`research/54-web-harvest-lunar-one.md` (OneLauncher), `research/58-oneclient-extra-modules-spec.md`,
`crates/ojbs-launch/src/gui/{app,accounts,profiles,servers,settings→app,theme,render,lunar_assets,config,launch_options,worker,win32,single_instance,integration}.rs`,
`crates/ojbs-launch/src/{launch,profile,accounts_flow,refresh,updater,deeplink,packaging,jre}.rs`,
`crates/ojbs-launch/assets/lunar-ui/**` (657 files) and `assets/lunar-config/**` (138 files).
**Constraint:** the GUI was not run. Everything below is source/asset evidence from this checkout.

**Evidence key.** Line numbers are from this checkout. `43:§n` / `04:§n` are the research inputs
(`research/43-lunar-launcher-internals-re.md`, `research/04-launcher-ux.md`). `[LOCAL]` = read in this repo.

**Verdict legend**

| status | meaning |
|---|---|
| `parity` | Equivalent feature; different implementation is fine. |
| `better` | Ours does more than Lunar's launcher for the same job. |
| `partial` | Exists but narrower than Lunar's. |
| `missing` | Lunar has it, we do not, and it is in scope. |
| `dropped` | Deliberately out of scope (documented in `04 §2.3`). |

**Roll-up (71 features):** 24 parity · 9 better · 14 partial · 15 missing · 9 dropped.

---

## 1. Lunar launcher feature inventory

Lunar's launcher is an Electron app (44.10.1) with a left rail, a slide-out account manager,
a server browser, a settings page, a Mission Control log window, a tray app, and an embedded
store. `43 §1` lists the process/IPC surface; `04 §2.2` lists the public UX flows. Ours is a
native Win32 GUI (`gui/mod.rs:1-24`).

### 1.1 Shell, navigation, window

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `shell.rail` | Left rail: Home, Versions, Servers, Settings (bottom) | Left rail: Home, Profiles, Servers, Logs; Settings pinned bottom | parity | `gui/app.rs:48-78`, `gui/app.rs:2382-2500`; `04:156-165` |
| `shell.chrome` | Frameless Electron window, custom chrome, `#14151C` | Native `WS_OVERLAPPEDWINDOW` caption + dark DWM, custom top bar inside the client area | partial | `gui/win32.rs:406-436`, `gui/win32.rs:839`, `gui/app.rs:2258`; `43 §1` |
| `shell.theming` | Theme supplied by launcher layout metadata; seasonal art | Fixed palette constants; only `splash.png` loaded from the Lunar asset set | missing | `gui/theme.rs:19-49`, `gui/lunar_assets.rs:834-857`; `43:288` |
| `shell.tray` | Tray app, can open launcher sections | Tray icon, Show/Hide + Exit menu, `TaskbarCreated` re-add, hide-to-tray setting | parity | `gui/win32.rs:286-373`, `gui/win32.rs:748-751`, `gui/config.rs:203`; `04:129` |
| `shell.single_instance` | Running launcher handles deeplinks | Named mutex + named-pipe forwarder, documented fallback to a second window | better | `gui/single_instance.rs:1-25` |
| `shell.deeplink` | `lunarclient://play` with `serverId`, `serverAddress`, `serverPort`, `forceRecommendedVersion` | `ojbs://play?server=host:port`, `ojbs://launch?profile=name`, strict validation + argv dispatch | parity | `deeplink.rs:1-14`, `deeplink.rs:100`, `deeplink.rs:359-394`; `04:140` |
| `shell.protocol_registration` | Installer registers `lunarclient://` | `HKCU\Software\Classes\ojbs` written from Settings | parity | `gui/integration.rs:183-211`, `gui/app.rs:191` |
| `shell.window_persistence` | Window size persisted | Window width/height persisted in DIPs with DPI round-trip | parity | `gui/config.rs:100-102`, `gui/theme.rs:109-112` |
| `shell.i18n` | 20+ languages, translation bundles from CDN | English only, hardcoded labels | dropped | `gui/app.rs:59-77`; `04:225` |
| `shell.notifications` | Notification bell, inbox, toasts | None | dropped | `04:159`; `43:50-55` |
| `shell.discord_rpc` | Discord Rich Presence toggle | None | missing | `04:130`, `04:197` |

### 1.2 Home, launch, progress

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `home.launch_hero` | Selected version card, big Launch button + dropdown | Hero card, Play button, installed-version dropdown, failure card | parity | `gui/app.rs:2634-2960`, `gui/app.rs:3508`, `gui/app.rs:3285` |
| `home.progress` | Preparing/launching/running states, Mission Control | Stage + determinate/indeterminate progress + elapsed clock in the status strip | better | `gui/app.rs:285-315`, `gui/app.rs:5298-5331`, `gui/worker.rs:1-21` |
| `home.recent_log` | Mission Control live log | Recent-log strip and Logs tab, bounded at 5,000 lines | parity | `gui/app.rs:37-43`, `gui/app.rs:3346-3448` |
| `home.first_run` | Guest welcome page: Microsoft login or continue as guest | No first-run page; account drawer offers Lunar accounts and an offline name | partial | `gui/app.rs:342-405`; `04:150-155` |
| `home.news_ads` | Blog posts, ads, carousel, announcements from layout metadata | None | missing | `43:288` |
| `home.friends_pane` | Friends list and messaging pane | None | dropped | `04:163-165` |

### 1.3 Accounts

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `accounts.drawer` | Slide-out account manager from the top-right chip | Right drawer, 340 DIP, opened by the account chip | parity | `gui/app.rs:41`, `gui/app.rs:4276-4656` |
| `accounts.list_switch` | List and switch accounts | Rows with type/expiry/active marker; switch writes Lunar's active marker with `.ojbs.bak` | parity | `gui/accounts.rs:82-110`, `gui/accounts.rs:153-190` |
| `accounts.refresh` | Token refresh around login/launch | Explicit Refresh button + background worker; 12 h pre-launch margin | better | `gui/accounts.rs:193-296`, `gui/accounts.rs:381`, `refresh.rs`; `43:239-242` |
| `accounts.offline` | Guest mode | Offline name mode, validated 1-16 chars | better | `gui/app.rs:83`, `gui/app.rs:164`, `gui/config.rs:57-61` |
| `accounts.add_ms` | Add another Microsoft account (OAuth PKCE, device code, sisu) | None — only accounts already in Lunar's `accounts.json` | missing | `gui/accounts.rs:1-10`, `gui/app.rs:146-193`; `43:217-246` |
| `accounts.import` | n/a (owns the store) | Reads and atomically writes Lunar's `accounts.json` | better | `gui/accounts.rs:1-6`; `04:462-488` |

### 1.4 Profiles and versions

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `profiles.list` | Versions/profiles with sources and loaders | Read-only Lunar profile summaries (general/controls/performance/mods counts) | partial | `gui/profiles.rs:1-7`, `gui/profiles.rs:175-263`, `gui/app.rs:3594-4004` |
| `profiles.select` | Select profile/version | `Use profile` sets our `profileName`; version picked from installed list | parity | `gui/app.rs:165-168`, `gui/launch_options.rs:154` |
| `profiles.manage` | Create-profile wizard, import, duplicate, rename, delete | Read-only | missing | `gui/profiles.rs:1-7` |
| `profiles.modpacks` | Modrinth/CurseForge/Badlion/user modpacks | None | dropped | `04:225`; `43:176-188` |

### 1.5 Servers

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `servers.list_edit` | Server tiles plus detail popover | Editable saved list with validation, upsert, notes | parity | `gui/servers.rs:69-258`, `gui/app.rs:4004-4276` |
| `servers.status` | Player count, online status, ping history | None | missing | no ping in `gui/servers.rs`; `04:186-190`; `43:286-287` |
| `servers.tiles` | ServerMappings tiles | Default saved entries only | partial | `gui/servers.rs:74-92` |
| `servers.quickplay` | Tile click launches into the server | Join passes `--server/--port` to the launch | parity | `gui/servers.rs:258`, `gui/app.rs:170` |
| `servers.deeplink_join` | `lunarclient://play` joins | `ojbs://play` fills the quickplay target | parity | `deeplink.rs:394`, `gui/app.rs:379-382` |

### 1.6 Settings

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `settings.memory` | Allocated-memory slider + Detect Recommended | Minus/plus stepper, clamped to half RAM; no Detect button | partial | `gui/app.rs:5087-5095`, `gui/app.rs:5262-5267`, `gui/launch_options.rs:92-125`, `gui/launch_options.rs:229` |
| `settings.resolution` | Per-version resolution | Width/height steppers + fullscreen toggle | parity | `gui/app.rs:5142-5164`, `gui/config.rs:22-26` |
| `settings.game_dir` | Game directory | Game directory path field | parity | `gui/app.rs:4711` |
| `settings.version` | Version settings page | Version field with installed list | parity | `gui/app.rs:4730`, `gui/versions.rs:1-2` |
| `settings.profile` | Profile settings | Profile field plus per-profile launch overrides | better | `gui/app.rs:4769`, `gui/config.rs:196`, `gui/launch_options.rs:21-60` |
| `settings.extra_jvm` | JVM args per profile | Extra JVM args, quote-aware split, 512-char cap | parity | `gui/app.rs:5166-5184`, `gui/launch_options.rs:163-178` |
| `settings.isolate` | Not exposed | Isolate versions toggle (per-version game dir) | better | `gui/app.rs:5186-5204`, `gui/launch_options.rs:154` |
| `settings.low_latency` | Not exposed (game-side options) | `LowLatencyConfig` exists but has no GUI row | partial | `gui/config.rs:119-167`, `launch.rs:267-390` |
| `settings.after_launch` | After-launch action setting | Value read at spawn; no GUI control | partial | `gui/app.rs:1019-1020`, `gui/config.rs:201` |
| `settings.update` | Auto-update settings | Check/apply update card, marker version, channel string | parity | `gui/app.rs:4818-4882`, `updater.rs` |
| `settings.folders_reset` | Open Logs button | Data/Logs/Lunar folder buttons + reset from Lunar defaults | better | `gui/app.rs:4947-4958`, `gui/config.rs:251-265` |
| `settings.search` | Search box over settings | None | missing | `04:193` |
| `settings.language` | Language selector (20+) | None | dropped | `04:197`, `04:225` |
| `settings.hw_accel` | Hardware acceleration toggle | None — native GDI renderer | missing | `04:197` |
| `settings.account_badlion_tabs` | Settings tabs include Account, Badlion | Sections: GAME, UPDATES, LAUNCHER, ABOUT | partial | `gui/app.rs:4703`, `gui/app.rs:4818`, `gui/app.rs:4940`, `gui/app.rs:5003` |

### 1.7 Logs / Mission Control

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `logs.stream` | Mission Control live logs | Live launcher and game lines in the Logs tab | parity | `gui/app.rs:3346-3448`, `gui/worker.rs:1-21` |
| `logs.filters` | Search/filter | All/Launcher/Game chips | partial | `gui/app.rs:259-281` |
| `logs.search` | Search field over the log | None | missing | `04:139` |
| `logs.open_folder` | Open log file/folder | Open logs folder | parity | `gui/app.rs:4948` |
| `logs.mission_control` | Secondary Mission Control window with placement setting | In-window tab only | partial | `gui/app.rs:3346`; `04:139` |
| `logs.relaunch` | Close/relaunch from Mission Control | Play again after exit; no explicit Relaunch action | partial | `gui/app.rs:285-315` |
| `logs.copy_info` | Copy Info on crash | Failure card with 15-line tail and clipboard report | parity | `gui/app.rs:39`, `gui/app.rs:3285-3346` |

### 1.8 Launch core

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `launch.plan` | Server-provided launch data, fixed arg order | `build_plan` assembles the argument vector locally | parity | `launch.rs:1`, `launch.rs:481`; `43:61-167` |
| `launch.spawn` | `spawn` with pipes, PID/start-time registry | Piped stdio, reader threads, 100 ms poll, kill on cancel | parity | `launch.rs:788`, `gui/worker.rs:1-21` |
| `launch.low_latency_jvm` | No launcher equivalent | GC/FPS cap/vsync/pre-render/timer/raw-input JVM preset | better | `launch.rs:267-390`, `gui/config.rs:119-128` |
| `launch.pre_post_env` | Per-profile pre/post commands, wrapper, env vars | None | missing | `43:180-185`; `gui/config.rs:184-215` |
| `launch.priority_gpu` | Process priority, GPU preference fields | None | missing | `43:185-186` |
| `launch.java` | Managed JRE per component hash | Finds Mojang runtime/JAVA_HOME/PATH; auto-download flag | partial | `jre.rs:1-5`, `gui/worker.rs:302`, `gui/config.rs:78` |

### 1.9 Updates and installation

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `update.check_apply` | electron-updater, generic feed, blockmap diff, full-download fallback | Manifest fetch, SHA-256 + size verify, plan/apply, hostile-path rejection | partial | `updater.rs:1-11`, `updater.rs:167`, `updater.rs:213`, `updater.rs:264`, `updater.rs:324`, `gui/app.rs:4818-4882`; `43:250-275` |
| `update.channel` | `channel: latest` | `update_channel` string, no channel feed logic | partial | `gui/config.rs:205` |
| `install.tree` | NSIS install + `app-update.yml` | `ojbs` install tree + `installation.json` marker, plan/verify/apply | parity | `packaging.rs:1-23`, `packaging.rs:321-409` |
| `install.shortcuts_uninstall` | Installer shortcuts/uninstaller | None | missing | `packaging.rs` has no shortcut/uninstall helper; `04:543-546` |
| `install.signing` | Publisher `CN="Moonsworth, LLC"` | None visible | missing | `43:255`; `packaging.rs` |

### 1.10 Content, social, store

| ID | Lunar | Ours | Verdict | Evidence |
|---|---|---|---|---|
| `content.store` | Tebex checkout window | None | dropped | `43:295` |
| `content.cosmetics` | Cosmetic ownership visibility and store links (wardrobe is in-game) | None | dropped | `04:200-205` |
| `content.radio` | Styngr radio stations | None | missing | `43:293-294` |
| `content.screenshots` | Screenshot IPC, upload privacy, manager | None | missing | `43:47`, `43:281`; `04:284` |
| `content.badlion` | Badlion versions/profiles | None | dropped | `04:225` |
| `content.modrinth_cf` | Modrinth/CurseForge profiles and IPC | None | dropped | `04:225`; `43:43-44` |

---

## 2. OneClient / OneLauncher extras worth taking

Sources: `54 §3.6` (OneLauncher package map), `58 §1.3` (launcher delta summary). OneLauncher is
GPL-3.0-only Rust; port architecture and ideas, not code, unless the license is accepted.

| # | Extra | Source (OneLauncher) | What it adds | Effort | Files to touch |
|---|---|---|---|---|---|
| 1 | Account flow + account prompt | `packages/oneclient_auth`, `oneclient_core/src/accounts.rs`, `oneclient_app/src/account_prompt.rs` | Add/sign-in account instead of only reading Lunar's store | L | `gui/accounts.rs`, `gui/accounts_flow.rs`, `gui/app.rs` |
| 2 | Managed Java store | `packages/oneclient_java`, `oneclient_core/src/java_store.rs` | Discovery + provisioning of the right Java per version | M | `jre.rs`, `gui/worker.rs`, `gui/config.rs` |
| 3 | Instance/bundle/session DB | `packages/oneclient_db/src/models/{cluster,cluster_bundle,cluster_optional_mod,setting_profile,game_session,java}.rs` | Real instance model instead of one flat config | M | `gui/config.rs`, `gui/profiles.rs` |
| 4 | Modpack pipeline | `packages/oneclient_content/src/modpacks/{install,mrpack,update,remove,share,duplicates,unlisted}.rs` | Install/update/dedupe/import/export modpacks | L | new `gui/modpacks.rs`, `gui/worker.rs` |
| 5 | Crash surface + updater + account prompt | `oneclient_app/src/{crash_report,updater,account_prompt}.rs` | Crash report UI, update UX, prompt flow | M | new `gui/crash.rs`, `updater.rs`, `gui/app.rs` |
| 6 | Per-version memory presets, capped at half RAM | OneLauncher changelog (`54 §3.6`) | Presets instead of a raw stepper | S | `gui/launch_options.rs:92-125` |
| 7 | Launcher crash log | changelog | Survive a launcher-side panic with a log | S | `gui/win32.rs`, `main.rs` |
| 8 | Preserve manually dropped resource packs | changelog | Don't clobber user packs on update/install | S | `gui/worker.rs`, `packaging.rs` |
| 9 | Duplicate mod handling | changelog | Detect and report duplicate mod IDs in profiles | S | `gui/profiles.rs` |
| 10 | G1 concurrent `System.gc()` | changelog | Already have a GC preset + thread count | S | `launch.rs:316-390`, `gui/config.rs:127` |
| 11 | OneConfig-aware crash dialog | changelog | Crash dialog understands mod configs | M | new `gui/crash.rs` |
| 12 | OneClient bundles on imported instances | `packages/oneclient_polyplus/src/{instances,models}.rs` | Bundle enablement for imported profiles | M | `gui/profiles.rs`, `gui/worker.rs` |

The OneConfig **HUD editor** extras in `58 §1.1` (drag-snap anchors, multi-select, undo, presets)
are in-game UI, not launcher UI; they are cross-referenced here but audited by `58 §3`.

---

## 3. Visual parity: assets available vs used

The Lunar UI asset set is extracted under `crates/ojbs-launch/assets/lunar-ui/` (657 files) with a
second set under `assets/lunar-config/` (138 files). Nothing is read from a live Lunar install at
runtime (`gui/lunar_assets.rs:11`).

**Used by code (24 files):**

- 4 fonts: `ui/assets/DMSans-{Regular,Medium,SemiBold,Bold}.ttf` (`gui/lunar_assets.rs:37-42`, `:73-91`); the renderer falls back to Segoe UI if absent (`gui/render.rs:216`, `gui/render.rs:316-321`).
- Hero art: `resources/app.asar/dist/assets/home-container.bmp` (`gui/lunar_assets.rs:94-102`, `:898-902`).
- 19 images in `LunarUi::load` (`gui/lunar_assets.rs:834-857`): `backgrounds/splash.png`, `logo/logo-branding-215x33.png`, `logo/logo-64x64.png`, `logo/logo-24x24.png`, `ui/profiles-20x20.png`, `icons/mainmenu/globe-20x20.png`, `icons/rewind/record.png`, `icons/mainmenu/cog-20x20.png`, `icons/auth/icon.png`, `icons/rewind/play.png`, `icons/stars/star-12x12.png`, `ui/setting/{general,performance,controls}-52x52.png`, `icons/profiles/{crossed-swords,hypixel,apple,clock,mouse}.png`.
- `assets/lunar-config/**`: zero code references (`grep "lunar-config|builtin-profiles"` hits only its own `README.md`/`MANIFEST.txt`).

**Unused groups:**

| Group | Files | Why it matters |
|---|---|---|
| `backgrounds/*/panorama_{0..5}.png` (bedrock, christmas, classic, japan, lunar, lunarlion, new_year, spring) | 48 | Home is a static splash, not the rotating panorama. |
| `animatedlogo/{64,128}/*.png` | ~20 | No animated logo on the rail/top bar. |
| `curtains.png` | 1 | No menu curtain transition. |
| `cursors/*.png` | 6 | System cursors only; no custom cursor art. |
| `fonts/{raleway,roboto}*` | 12 | Extracted font family not registered. |
| `icons/*` remainder, `ui/components/*`, `ui/widgets-*`, `ui/checkbox-32x16.png`, `ui/r_rect-*`, `ui/hue/alpha selector` | most of the tree | Our controls are custom vector-drawn, not Lunar art. |
| `lunar-config/**` | 138 | Built-in profile defaults and option schema are not consumed. |

**What still looks different:**

1. **Native caption.** `WS_OVERLAPPEDWINDOW` with DWM dark mode (`gui/win32.rs:406-436`, `:839`) vs Lunar's frameless custom chrome. The in-client top bar (`gui/app.rs:2258`) is not a replacement for the OS caption.
2. **No panorama / animated logo.** Only `splash.png` is loaded (`gui/lunar_assets.rs:845`); Lunar's launcher cycles seasonal panorama sets and has an animated logo.
3. **Fixed palette, no themes.** `gui/theme.rs:19-49` is a constant set; Lunar's theme comes from layout metadata (`43:288`).
4. **No custom cursors.** `cursors/*` unused; `WM_SETCURSOR` uses system cursors (`gui/win32.rs`).
5. **Font family.** We load DM Sans from `ui/assets`; the extracted `fonts/` Raleway/Roboto set is unused.
6. **Vector-drawn controls.** Menus, checkboxes, selectors and widgets are hand-drawn rather than Lunar's nine-slice/art-based widgets (`ui/widgets-*`, `ui/components/*` unused).

---

## 4. Ranked missing functionality

Ranked by impact on the core launcher loop (launch a modded 1.8.9 instance with a real account),
then breadth, then cosmetics. Effort: **S** ≤ 2 days, **M** 3-5 days, **L** 1-2 weeks.

| # | Pri | Item | Why it matters | Effort | Exact files |
|---|---|---|---|---|---|
| 1 | P0 | Microsoft sign-in in the launcher | Without Lunar installed, a fresh user has no way to add an account; Lunar's OAuth/device-code/sisu flows are documented in `43 §4` | L | `gui/accounts.rs`, `gui/app.rs:146-193` + `:4276-4656`, `accounts_flow.rs`, `gui/worker.rs`, `crates/ojbs-accounts` |
| 2 | P0 | Profile write management | Profiles are read-only; no create/duplicate/rename/delete, no import of built-in profiles | M | `gui/profiles.rs`, `gui/app.rs:3594-4004`; read `assets/lunar-config/builtin-profiles/*` |
| 3 | P0 | Server browser status | No ping, MOTD, player count, online state, or tiles | M | `gui/servers.rs`, `gui/app.rs:4004-4276`, async in `gui/worker.rs` |
| 4 | P1 | Settings breadth + search | Existing config is invisible in the UI (`after_launch`, tray, low-latency, detect-recommended) and there is no search | M | `gui/app.rs:4656-5038`, `gui/config.rs`, `gui/launch_options.rs` |
| 5 | P1 | Logs search, explicit relaunch, Mission Control window | Lunar's log surface is a separate, searchable window with relaunch | S (search/relaunch) / M (window) | `gui/app.rs:3346-3448` + `:146-193`, `gui/win32.rs` |
| 6 | P1 | Advanced per-profile launch options | Env vars, pre/post commands, wrapper, process priority, GPU preference are in Lunar's profile schema and absent from our `LaunchRequest` | M | `gui/launch_options.rs`, `gui/config.rs:184-215`, `gui/worker.rs`, `launch.rs` |
| 7 | P1 | Visual parity pass | Use the panoramas/animated logo/custom cursors and frameless chrome we already ship assets for | M | `gui/lunar_assets.rs:834-857`, `gui/theme.rs`, `gui/render.rs`, `gui/win32.rs` |
| 8 | P1 | Differential updates + install-on-quit + channel UI | Lunar uses blockmap range requests with fallback; ours is whole-file | L | `updater.rs`, `packaging.rs`, `gui/app.rs:4818-4882` |
| 9 | P2 | Installer, uninstaller, shortcuts, signing | Install tree exists but no installer lifecycle | L | `packaging.rs`, new installer script |
| 10 | P2 | Crash handler / minidump / log upload | Lunar has crash classification and log upload; ours is a failure card | M | new `gui/crash.rs`, `gui/worker.rs`, `main.rs` |
| 11 | P2 | Screenshot manager | Lunar has a screenshot IPC surface and upload privacy setting | M | new `gui/screenshots.rs`, `gui/app.rs` |
| 12 | P2 | Discord Rich Presence | One toggle, one dependency | S | `gui/config.rs`, `gui/app.rs`, new `gui/discord.rs` |
| 13 | P2 | Notifications inbox/toasts | Lunar's bell + inbox | M | `gui/app.rs`, `gui/win32.rs`, `gui/config.rs` |
| 14 | P3 | News/home carousel from Lunar layout metadata | Home parity beyond launch | M | new `gui/news.rs`, `gui/lunar_assets.rs` |
| 15 | P3 | Radio (Styngr) | Lunar has it; niche | M | new `gui/radio.rs` |
| 16 | P3 | Friends/social | Deliberately dropped in `04 §2.3`; big surface | L | new `gui/friends.rs`, protocol work |
| 17 | P3 | Store / cosmetics wardrobe | Deliberately dropped; overlaps Lunar's own store | L | new `gui/store.rs` |
| 18 | P3 | i18n | Deliberately dropped; every string is hardcoded | L | `gui/app.rs`, resource bundle infrastructure |
| 19 | P3 | Versions library with sources/loaders | We have profiles + installed versions, not Lunar's version catalogue | M | `gui/profiles.rs`, `gui/versions.rs` |
| 20 | P3 | Java provisioning UI | `auto_download` is a flag with no visible management | M | `jre.rs`, `gui/worker.rs`, `gui/app.rs` |

---

## 5. Machine-readable matrix

```json
{
  "schema": "ojbs.launcher-parity/1",
  "generated": "2026-12-18",
  "repo": "C:/Users/jpzan/Downloads/ojbs-lunarclient making",
  "lunar_reference": {
    "launcher_version": "3.8.9-ow",
    "electron": "44.10.1",
    "sources": ["research/43-lunar-launcher-internals-re.md", "research/04-launcher-ux.md"]
  },
  "legend": {
    "parity": "Equivalent feature; different implementation is fine.",
    "better": "Ours does more than Lunar's launcher for the same job.",
    "partial": "Exists but narrower than Lunar's.",
    "missing": "Lunar has it, we do not, and it is in scope.",
    "dropped": "Deliberately out of scope (research/04 §2.3)."
  },
  "features": [
    {"id":"shell.rail","area":"shell","lunar":"left rail Home/Versions/Servers/Settings","ours":"left rail Home/Profiles/Servers/Logs + Settings bottom","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:48-78,2382-2500; research/04-launcher-ux.md:156-165"},
    {"id":"shell.chrome","area":"shell","lunar":"frameless custom chrome, #14151C","ours":"native WS_OVERLAPPEDWINDOW caption + dark DWM + in-client top bar","status":"partial","evidence":"crates/ojbs-launch/src/gui/win32.rs:406-436,839; crates/ojbs-launch/src/gui/app.rs:2258"},
    {"id":"shell.theming","area":"shell","lunar":"theme from layout metadata, seasonal art","ours":"fixed palette; only splash.png from Lunar assets","status":"missing","evidence":"crates/ojbs-launch/src/gui/theme.rs:19-49; crates/ojbs-launch/src/gui/lunar_assets.rs:834-857; research/43-lunar-launcher-internals-re.md:288"},
    {"id":"shell.tray","area":"shell","lunar":"tray app, opens sections","ours":"tray icon Show/Hide/Exit, TaskbarCreated re-add, hide-to-tray setting","status":"parity","evidence":"crates/ojbs-launch/src/gui/win32.rs:286-373,748-751; crates/ojbs-launch/src/gui/config.rs:203"},
    {"id":"shell.single_instance","area":"shell","lunar":"running launcher handles deeplinks","ours":"named mutex + pipe forwarder with documented fallback","status":"better","evidence":"crates/ojbs-launch/src/gui/single_instance.rs:1-25"},
    {"id":"shell.deeplink","area":"shell","lunar":"lunarclient://play serverId/address/port/forceRecommendedVersion","ours":"ojbs://play?server= and ojbs://launch?profile= strict parser + dispatch","status":"parity","evidence":"crates/ojbs-launch/src/deeplink.rs:1-14,100,359-394; research/04-launcher-ux.md:140"},
    {"id":"shell.protocol_registration","area":"shell","lunar":"installer registers lunarclient://","ours":"HKCU Software/Classes/ojbs from Settings","status":"parity","evidence":"crates/ojbs-launch/src/gui/integration.rs:183-211; crates/ojbs-launch/src/gui/app.rs:191"},
    {"id":"shell.window_persistence","area":"shell","lunar":"window size persisted","ours":"window width/height persisted in DIPs","status":"parity","evidence":"crates/ojbs-launch/src/gui/config.rs:100-102; crates/ojbs-launch/src/gui/theme.rs:109-112"},
    {"id":"shell.i18n","area":"shell","lunar":"20+ languages from CDN","ours":"English only, hardcoded","status":"dropped","evidence":"crates/ojbs-launch/src/gui/app.rs:59-77; research/04-launcher-ux.md:225"},
    {"id":"shell.notifications","area":"shell","lunar":"bell, inbox, toasts","ours":"none","status":"dropped","evidence":"research/04-launcher-ux.md:159; research/43-lunar-launcher-internals-re.md:50-55"},
    {"id":"shell.discord_rpc","area":"shell","lunar":"Discord Rich Presence toggle","ours":"none","status":"missing","evidence":"research/04-launcher-ux.md:130,197"},
    {"id":"home.launch_hero","area":"home","lunar":"version card + Launch + dropdown","ours":"hero card, Play, version dropdown, failure card","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:2634-2960,3508,3285"},
    {"id":"home.progress","area":"home","lunar":"preparing/launching/running states","ours":"stage + determinate/indeterminate progress + elapsed clock","status":"better","evidence":"crates/ojbs-launch/src/gui/app.rs:285-315,5298-5331; crates/ojbs-launch/src/gui/worker.rs:1-21"},
    {"id":"home.recent_log","area":"home","lunar":"Mission Control live log","ours":"recent-log strip + Logs tab capped at 5000 lines","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:37-43,3346-3448"},
    {"id":"home.first_run","area":"home","lunar":"guest welcome page, MS login or guest","ours":"no first-run page; drawer has Lunar accounts + offline name","status":"partial","evidence":"crates/ojbs-launch/src/gui/app.rs:342-405; research/04-launcher-ux.md:150-155"},
    {"id":"home.news_ads","area":"home","lunar":"blog, ads, carousel, announcements","ours":"none","status":"missing","evidence":"research/43-lunar-launcher-internals-re.md:288"},
    {"id":"home.friends_pane","area":"home","lunar":"friends list + messaging","ours":"none","status":"dropped","evidence":"research/04-launcher-ux.md:163-165,225"},
    {"id":"accounts.drawer","area":"accounts","lunar":"slide-out account manager","ours":"right drawer 340 DIP from account chip","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:41,4276-4656"},
    {"id":"accounts.list_switch","area":"accounts","lunar":"list and switch accounts","ours":"rows with expiry + active switch via LunarStore with backup","status":"parity","evidence":"crates/ojbs-launch/src/gui/accounts.rs:82-110,153-190"},
    {"id":"accounts.refresh","area":"accounts","lunar":"refresh around login/launch","ours":"explicit refresh + background worker + 12h pre-launch margin","status":"better","evidence":"crates/ojbs-launch/src/gui/accounts.rs:193-296,381; crates/ojbs-launch/src/refresh.rs; research/43-lunar-launcher-internals-re.md:239-242"},
    {"id":"accounts.offline","area":"accounts","lunar":"guest mode","ours":"offline name mode, validated 1-16 chars","status":"better","evidence":"crates/ojbs-launch/src/gui/app.rs:83,164; crates/ojbs-launch/src/gui/config.rs:57-61"},
    {"id":"accounts.add_ms","area":"accounts","lunar":"add Microsoft account via OAuth/device code/sisu","ours":"none; only accounts already in Lunar accounts.json","status":"missing","evidence":"crates/ojbs-launch/src/gui/accounts.rs:1-10; crates/ojbs-launch/src/gui/app.rs:146-193; research/43-lunar-launcher-internals-re.md:217-246"},
    {"id":"accounts.import","area":"accounts","lunar":"n/a (owns store)","ours":"reads/writes Lunar accounts.json with .ojbs.bak","status":"better","evidence":"crates/ojbs-launch/src/gui/accounts.rs:1-6; research/04-launcher-ux.md:462-488"},
    {"id":"profiles.list","area":"profiles","lunar":"versions/profiles with sources and loaders","ours":"read-only Lunar profile summaries with mod counts","status":"partial","evidence":"crates/ojbs-launch/src/gui/profiles.rs:1-7,175-263; crates/ojbs-launch/src/gui/app.rs:3594-4004"},
    {"id":"profiles.select","area":"profiles","lunar":"select profile/version","ours":"Use profile sets profileName; version from installed list","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:165-168; crates/ojbs-launch/src/gui/launch_options.rs:154"},
    {"id":"profiles.manage","area":"profiles","lunar":"create wizard, import, duplicate, rename, delete","ours":"read-only","status":"missing","evidence":"crates/ojbs-launch/src/gui/profiles.rs:1-7"},
    {"id":"profiles.modpacks","area":"profiles","lunar":"Modrinth/CurseForge/Badlion/user modpacks","ours":"none","status":"dropped","evidence":"research/04-launcher-ux.md:225; research/43-lunar-launcher-internals-re.md:176-188"},
    {"id":"servers.list_edit","area":"servers","lunar":"server tiles + detail popover","ours":"editable saved list with validation, upsert, notes","status":"parity","evidence":"crates/ojbs-launch/src/gui/servers.rs:69-258; crates/ojbs-launch/src/gui/app.rs:4004-4276"},
    {"id":"servers.status","area":"servers","lunar":"player count, online status, ping history","ours":"none","status":"missing","evidence":"crates/ojbs-launch/src/gui/servers.rs (no ping); research/04-launcher-ux.md:186-190; research/43-lunar-launcher-internals-re.md:286-287"},
    {"id":"servers.tiles","area":"servers","lunar":"ServerMappings tiles","ours":"default saved entries only","status":"partial","evidence":"crates/ojbs-launch/src/gui/servers.rs:74-92"},
    {"id":"servers.quickplay","area":"servers","lunar":"tile click launches into server","ours":"join passes --server/--port","status":"parity","evidence":"crates/ojbs-launch/src/gui/servers.rs:258; crates/ojbs-launch/src/gui/app.rs:170"},
    {"id":"servers.deeplink_join","area":"servers","lunar":"lunarclient://play joins","ours":"ojbs://play fills quickplay target","status":"parity","evidence":"crates/ojbs-launch/src/deeplink.rs:394; crates/ojbs-launch/src/gui/app.rs:379-382"},
    {"id":"settings.memory","area":"settings","lunar":"memory slider + Detect Recommended","ours":"minus/plus stepper clamped to half RAM; no Detect button","status":"partial","evidence":"crates/ojbs-launch/src/gui/app.rs:5087-5095,5262-5267; crates/ojbs-launch/src/gui/launch_options.rs:92-125,229"},
    {"id":"settings.resolution","area":"settings","lunar":"per-version resolution","ours":"width/height steppers + fullscreen toggle","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:5142-5164; crates/ojbs-launch/src/gui/config.rs:22-26"},
    {"id":"settings.game_dir","area":"settings","lunar":"game directory","ours":"game directory path field","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:4711"},
    {"id":"settings.version","area":"settings","lunar":"version settings page","ours":"version field with installed list","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:4730; crates/ojbs-launch/src/gui/versions.rs:1-2"},
    {"id":"settings.profile","area":"settings","lunar":"profile settings","ours":"profile field + per-profile launch overrides","status":"better","evidence":"crates/ojbs-launch/src/gui/app.rs:4769; crates/ojbs-launch/src/gui/config.rs:196; crates/ojbs-launch/src/gui/launch_options.rs:21-60"},
    {"id":"settings.extra_jvm","area":"settings","lunar":"JVM args per profile","ours":"extra JVM args, quote-aware split, 512-char cap","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:5166-5184; crates/ojbs-launch/src/gui/launch_options.rs:163-178"},
    {"id":"settings.isolate","area":"settings","lunar":"not exposed","ours":"isolate versions toggle (per-version game dir)","status":"better","evidence":"crates/ojbs-launch/src/gui/app.rs:5186-5204; crates/ojbs-launch/src/gui/launch_options.rs:154"},
    {"id":"settings.low_latency","area":"settings","lunar":"not exposed (game-side)","ours":"LowLatencyConfig exists, no GUI row","status":"partial","evidence":"crates/ojbs-launch/src/gui/config.rs:119-167; crates/ojbs-launch/src/launch.rs:267-390"},
    {"id":"settings.after_launch","area":"settings","lunar":"after-launch action setting","ours":"value read at spawn, no GUI control","status":"partial","evidence":"crates/ojbs-launch/src/gui/app.rs:1019-1020; crates/ojbs-launch/src/gui/config.rs:201"},
    {"id":"settings.update","area":"settings","lunar":"auto-update settings","ours":"check/apply update card, marker version, channel string","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:4818-4882,189-190; crates/ojbs-launch/src/updater.rs"},
    {"id":"settings.folders_reset","area":"settings","lunar":"Open Logs button","ours":"data/logs/Lunar folder buttons + reset from Lunar defaults","status":"better","evidence":"crates/ojbs-launch/src/gui/app.rs:4947-4958; crates/ojbs-launch/src/gui/config.rs:251-265"},
    {"id":"settings.search","area":"settings","lunar":"search box","ours":"none","status":"missing","evidence":"research/04-launcher-ux.md:193"},
    {"id":"settings.language","area":"settings","lunar":"language selector 20+","ours":"none","status":"dropped","evidence":"research/04-launcher-ux.md:197,225"},
    {"id":"settings.hw_accel","area":"settings","lunar":"hardware acceleration toggle","ours":"none; native GDI renderer","status":"missing","evidence":"research/04-launcher-ux.md:197"},
    {"id":"settings.account_badlion_tabs","area":"settings","lunar":"settings tabs include Account, Badlion","ours":"sections GAME/UPDATES/LAUNCHER/ABOUT","status":"partial","evidence":"crates/ojbs-launch/src/gui/app.rs:4703,4818,4940,5003"},
    {"id":"logs.stream","area":"logs","lunar":"Mission Control live logs","ours":"live launcher/game lines in Logs tab","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:3346-3448; crates/ojbs-launch/src/gui/worker.rs:1-21"},
    {"id":"logs.filters","area":"logs","lunar":"search/filter","ours":"All/Launcher/Game chips","status":"partial","evidence":"crates/ojbs-launch/src/gui/app.rs:259-281"},
    {"id":"logs.search","area":"logs","lunar":"search field","ours":"none","status":"missing","evidence":"research/04-launcher-ux.md:139"},
    {"id":"logs.open_folder","area":"logs","lunar":"open log file","ours":"open logs folder","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:4948"},
    {"id":"logs.mission_control","area":"logs","lunar":"secondary window with placement setting","ours":"in-window tab only","status":"partial","evidence":"crates/ojbs-launch/src/gui/app.rs:3346; research/04-launcher-ux.md:139"},
    {"id":"logs.relaunch","area":"logs","lunar":"close/relaunch from Mission Control","ours":"play again after exit; no explicit relaunch","status":"partial","evidence":"crates/ojbs-launch/src/gui/app.rs:285-315"},
    {"id":"logs.copy_info","area":"logs","lunar":"Copy Info on crash","ours":"failure card with 15-line tail + clipboard report","status":"parity","evidence":"crates/ojbs-launch/src/gui/app.rs:39,3285-3346"},
    {"id":"launch.plan","area":"launch","lunar":"server-provided launch data, fixed arg order","ours":"build_plan assembles args locally","status":"parity","evidence":"crates/ojbs-launch/src/launch.rs:1,481"},
    {"id":"launch.spawn","area":"launch","lunar":"spawn with pipes, PID registry","ours":"piped stdio, reader threads, 100ms poll, kill on cancel","status":"parity","evidence":"crates/ojbs-launch/src/launch.rs:788; crates/ojbs-launch/src/gui/worker.rs:1-21"},
    {"id":"launch.low_latency_jvm","area":"launch","lunar":"no launcher equivalent","ours":"GC/FPS/vsync/pre-render/timer/raw-input JVM preset","status":"better","evidence":"crates/ojbs-launch/src/launch.rs:267-390; crates/ojbs-launch/src/gui/config.rs:119-128"},
    {"id":"launch.pre_post_env","area":"launch","lunar":"per-profile pre/post commands, wrapper, env vars","ours":"none","status":"missing","evidence":"research/43-lunar-launcher-internals-re.md:180-185; crates/ojbs-launch/src/gui/config.rs:184-215"},
    {"id":"launch.priority_gpu","area":"launch","lunar":"process priority, GPU preference","ours":"none","status":"missing","evidence":"research/43-lunar-launcher-internals-re.md:185-186"},
    {"id":"launch.java","area":"launch","lunar":"managed JRE per component hash","ours":"finds Mojang runtime/JAVA_HOME/PATH; auto-download flag","status":"partial","evidence":"crates/ojbs-launch/src/jre.rs:1-5; crates/ojbs-launch/src/gui/worker.rs:302; crates/ojbs-launch/src/gui/config.rs:78"},
    {"id":"update.check_apply","area":"update","lunar":"generic feed + blockmap diff + fallback","ours":"manifest fetch, SHA-256+size verify, plan/apply, hostile-path rejection","status":"partial","evidence":"crates/ojbs-launch/src/updater.rs:1-11,167,213,264,324; crates/ojbs-launch/src/gui/app.rs:4818-4882"},
    {"id":"update.channel","area":"update","lunar":"channel latest","ours":"update_channel string, no channel feed logic","status":"partial","evidence":"crates/ojbs-launch/src/gui/config.rs:205"},
    {"id":"install.tree","area":"update","lunar":"NSIS install + app-update.yml","ours":"ojbs install tree + installation.json, plan/verify/apply","status":"parity","evidence":"crates/ojbs-launch/src/packaging.rs:1-23,321-409"},
    {"id":"install.shortcuts_uninstall","area":"update","lunar":"installer shortcuts/uninstaller","ours":"none","status":"missing","evidence":"crates/ojbs-launch/src/packaging.rs; research/04-launcher-ux.md:543-546"},
    {"id":"install.signing","area":"update","lunar":"publisher CN=Moonsworth","ours":"none visible","status":"missing","evidence":"research/43-lunar-launcher-internals-re.md:255; crates/ojbs-launch/src/packaging.rs"},
    {"id":"content.store","area":"content","lunar":"Tebex checkout window","ours":"none","status":"dropped","evidence":"research/43-lunar-launcher-internals-re.md:295"},
    {"id":"content.cosmetics","area":"content","lunar":"cosmetic ownership visibility/store links (wardrobe in-game)","ours":"none","status":"dropped","evidence":"research/04-launcher-ux.md:200-205"},
    {"id":"content.radio","area":"content","lunar":"Styngr radio","ours":"none","status":"missing","evidence":"research/43-lunar-launcher-internals-re.md:293-294"},
    {"id":"content.screenshots","area":"content","lunar":"screenshot IPC, upload privacy, manager","ours":"none","status":"missing","evidence":"research/43-lunar-launcher-internals-re.md:47,281; research/04-launcher-ux.md:284"},
    {"id":"content.badlion","area":"content","lunar":"Badlion versions/profiles","ours":"none","status":"dropped","evidence":"research/04-launcher-ux.md:225"},
    {"id":"content.modrinth_cf","area":"content","lunar":"Modrinth/CurseForge profiles and IPC","ours":"none","status":"dropped","evidence":"research/04-launcher-ux.md:225; research/43-lunar-launcher-internals-re.md:43-44"}
  ],
  "oneclient_extras": [
    {"id":"oneclient.account_flow","source":"OneLauncher packages/oneclient_auth, oneclient_core/src/accounts.rs, oneclient_app/src/account_prompt.rs","what":"Add/sign-in account flow instead of reading Lunar's store only","effort":"L","files":["crates/ojbs-launch/src/gui/accounts.rs","crates/ojbs-launch/src/accounts_flow.rs","crates/ojbs-launch/src/gui/app.rs"]},
    {"id":"oneclient.java_store","source":"OneLauncher packages/oneclient_java, oneclient_core/src/java_store.rs","what":"Managed Java discovery and provisioning per version","effort":"M","files":["crates/ojbs-launch/src/jre.rs","crates/ojbs-launch/src/gui/worker.rs","crates/ojbs-launch/src/gui/config.rs"]},
    {"id":"oneclient.instance_db","source":"OneLauncher packages/oneclient_db/src/models/{cluster,cluster_bundle,cluster_optional_mod,setting_profile,game_session,java}.rs","what":"Instance/bundle/profile/session persistence","effort":"M","files":["crates/ojbs-launch/src/gui/config.rs","crates/ojbs-launch/src/gui/profiles.rs"]},
    {"id":"oneclient.modpack_pipeline","source":"OneLauncher packages/oneclient_content/src/modpacks/{install,mrpack,update,remove,share,duplicates,unlisted}.rs","what":"Modpack install/update/dedupe/import/export","effort":"L","files":["crates/ojbs-launch/src/gui/modpacks.rs (new)","crates/ojbs-launch/src/gui/worker.rs"]},
    {"id":"oneclient.crash_surface","source":"OneLauncher oneclient_app/src/{crash_report,updater,account_prompt}.rs","what":"Crash report UI, update UX, prompt flow","effort":"M","files":["crates/ojbs-launch/src/gui/crash.rs (new)","crates/ojbs-launch/src/updater.rs","crates/ojbs-launch/src/gui/app.rs"]},
    {"id":"oneclient.memory_presets","source":"OneLauncher changelog (research/54 §3.6)","what":"Per-version memory presets capped at half RAM","effort":"S","files":["crates/ojbs-launch/src/gui/launch_options.rs"]},
    {"id":"oneclient.launcher_crash_log","source":"OneLauncher changelog","what":"Launcher crash log","effort":"S","files":["crates/ojbs-launch/src/gui/win32.rs","crates/ojbs-launch/src/main.rs"]},
    {"id":"oneclient.preserve_packs","source":"OneLauncher changelog","what":"Preserve manually dropped resource packs","effort":"S","files":["crates/ojbs-launch/src/gui/worker.rs","crates/ojbs-launch/src/packaging.rs"]},
    {"id":"oneclient.duplicate_mods","source":"OneLauncher changelog","what":"Duplicate mod handling","effort":"S","files":["crates/ojbs-launch/src/gui/profiles.rs"]},
    {"id":"oneclient.g1_gc","source":"OneLauncher changelog","what":"G1 concurrent System.gc()","effort":"S","files":["crates/ojbs-launch/src/launch.rs","crates/ojbs-launch/src/gui/config.rs"]},
    {"id":"oneclient.oneconfig_crash_dialog","source":"OneLauncher changelog","what":"OneConfig-aware crash dialog","effort":"M","files":["crates/ojbs-launch/src/gui/crash.rs (new)"]},
    {"id":"oneclient.bundle_on_import","source":"OneLauncher packages/oneclient_polyplus/src/{instances,models}.rs","what":"Enable OneClient bundles on imported instances","effort":"M","files":["crates/ojbs-launch/src/gui/profiles.rs","crates/ojbs-launch/src/gui/worker.rs"]}
  ],
  "visual": {
    "available_files": {"lunar_ui": 657, "lunar_config": 138},
    "used_files": 24,
    "used": [
      "ui/assets/DMSans-Regular.ttf","ui/assets/DMSans-Medium.ttf","ui/assets/DMSans-SemiBold.ttf","ui/assets/DMSans-Bold.ttf",
      "resources/app.asar/dist/assets/home-container.bmp","backgrounds/splash.png",
      "logo/logo-branding-215x33.png","logo/logo-64x64.png","logo/logo-24x24.png",
      "ui/profiles-20x20.png","icons/mainmenu/globe-20x20.png","icons/rewind/record.png","icons/mainmenu/cog-20x20.png",
      "icons/auth/icon.png","icons/rewind/play.png","icons/stars/star-12x12.png",
      "ui/setting/general-52x52.png","ui/setting/performance-52x52.png","ui/setting/controls-52x52.png",
      "icons/profiles/crossed-swords.png","icons/profiles/hypixel.png","icons/profiles/apple.png","icons/profiles/clock.png","icons/profiles/mouse.png"
    ],
    "unused_groups": [
      "backgrounds/*/panorama_{0..5}.png across 8 theme sets",
      "animatedlogo/{64,128}/*.png",
      "curtains.png",
      "cursors/*.png",
      "fonts/{raleway,roboto}*",
      "most of icons/, ui/components/, ui/widgets-*",
      "assets/lunar-config/** (no code references)"
    ],
    "differences": [
      "native OS caption instead of frameless custom chrome",
      "static splash instead of rotating panorama and animated logo",
      "fixed palette instead of metadata-driven themes",
      "system cursors instead of Lunar cursor art",
      "DM Sans loaded; extracted Raleway/Roboto unused",
      "vector-drawn controls instead of Lunar nine-slice widget art"
    ]
  },
  "missing_ranked": [
    {"rank":1,"priority":"P0","id":"accounts.add_ms","title":"Microsoft sign-in in the launcher","effort":"L","files":["crates/ojbs-launch/src/gui/accounts.rs","crates/ojbs-launch/src/gui/app.rs","crates/ojbs-launch/src/accounts_flow.rs","crates/ojbs-launch/src/gui/worker.rs","crates/ojbs-accounts"]},
    {"rank":2,"priority":"P0","id":"profiles.manage","title":"Profile create/duplicate/rename/delete + import","effort":"M","files":["crates/ojbs-launch/src/gui/profiles.rs","crates/ojbs-launch/src/gui/app.rs"]},
    {"rank":3,"priority":"P0","id":"servers.status","title":"Server ping/MOTD/player counts and tiles","effort":"M","files":["crates/ojbs-launch/src/gui/servers.rs","crates/ojbs-launch/src/gui/app.rs","crates/ojbs-launch/src/gui/worker.rs"]},
    {"rank":4,"priority":"P1","id":"settings.breadth","title":"Settings breadth + search (after-launch, tray, low-latency, detect memory)","effort":"M","files":["crates/ojbs-launch/src/gui/app.rs","crates/ojbs-launch/src/gui/config.rs","crates/ojbs-launch/src/gui/launch_options.rs"]},
    {"rank":5,"priority":"P1","id":"logs.polish","title":"Log search, explicit relaunch, Mission Control window","effort":"M","files":["crates/ojbs-launch/src/gui/app.rs","crates/ojbs-launch/src/gui/win32.rs"]},
    {"rank":6,"priority":"P1","id":"launch.advanced","title":"Env vars, pre/post commands, wrapper, priority, GPU","effort":"M","files":["crates/ojbs-launch/src/gui/launch_options.rs","crates/ojbs-launch/src/gui/config.rs","crates/ojbs-launch/src/gui/worker.rs","crates/ojbs-launch/src/launch.rs"]},
    {"rank":7,"priority":"P1","id":"visual.parity","title":"Panorama, animated logo, cursors, frameless chrome","effort":"M","files":["crates/ojbs-launch/src/gui/lunar_assets.rs","crates/ojbs-launch/src/gui/theme.rs","crates/ojbs-launch/src/gui/render.rs","crates/ojbs-launch/src/gui/win32.rs"]},
    {"rank":8,"priority":"P1","id":"update.differential","title":"Differential updates, install-on-quit, channel UI","effort":"L","files":["crates/ojbs-launch/src/updater.rs","crates/ojbs-launch/src/packaging.rs","crates/ojbs-launch/src/gui/app.rs"]},
    {"rank":9,"priority":"P2","id":"install.lifecycle","title":"Installer, uninstaller, shortcuts, signing","effort":"L","files":["crates/ojbs-launch/src/packaging.rs"]},
    {"rank":10,"priority":"P2","id":"crash.handler","title":"Crash handler, minidump, log upload","effort":"M","files":["crates/ojbs-launch/src/gui/crash.rs (new)","crates/ojbs-launch/src/gui/worker.rs","crates/ojbs-launch/src/main.rs"]},
    {"rank":11,"priority":"P2","id":"screenshots.manager","title":"Screenshot manager","effort":"M","files":["crates/ojbs-launch/src/gui/screenshots.rs (new)","crates/ojbs-launch/src/gui/app.rs"]},
    {"rank":12,"priority":"P2","id":"discord.rpc","title":"Discord Rich Presence","effort":"S","files":["crates/ojbs-launch/src/gui/config.rs","crates/ojbs-launch/src/gui/app.rs","crates/ojbs-launch/src/gui/discord.rs (new)"]},
    {"rank":13,"priority":"P2","id":"notifications","title":"Notifications inbox/toasts","effort":"M","files":["crates/ojbs-launch/src/gui/app.rs","crates/ojbs-launch/src/gui/win32.rs","crates/ojbs-launch/src/gui/config.rs"]},
    {"rank":14,"priority":"P3","id":"news.carousel","title":"News/home carousel","effort":"M","files":["crates/ojbs-launch/src/gui/news.rs (new)","crates/ojbs-launch/src/gui/lunar_assets.rs"]},
    {"rank":15,"priority":"P3","id":"radio","title":"Radio (Styngr)","effort":"M","files":["crates/ojbs-launch/src/gui/radio.rs (new)"]},
    {"rank":16,"priority":"P3","id":"friends","title":"Friends/social","effort":"L","files":["crates/ojbs-launch/src/gui/friends.rs (new)"]},
    {"rank":17,"priority":"P3","id":"store.cosmetics","title":"Store/cosmetics wardrobe","effort":"L","files":["crates/ojbs-launch/src/gui/store.rs (new)"]},
    {"rank":18,"priority":"P3","id":"i18n","title":"Localization","effort":"L","files":["crates/ojbs-launch/src/gui/app.rs"]},
    {"rank":19,"priority":"P3","id":"versions.library","title":"Versions library with sources/loaders","effort":"M","files":["crates/ojbs-launch/src/gui/profiles.rs","crates/ojbs-launch/src/gui/versions.rs"]},
    {"rank":20,"priority":"P3","id":"java.ui","title":"Java provisioning UI","effort":"M","files":["crates/ojbs-launch/src/jre.rs","crates/ojbs-launch/src/gui/worker.rs","crates/ojbs-launch/src/gui/app.rs"]}
  ]
}
```

---

## 6. Notes and limits

- **Not run.** No GUI was launched; verdicts are from source and asset listings. A visual pass on a real display may move `shell.chrome`, `shell.theming` and the `visual` section.
- **Lunar-side evidence** is the extracted Electron bundle documented in `43` plus the public UX flows in `04`; no new Lunar binary was read for this audit.
- **Assets are private-use extracts.** `assets/lunar-config/README.md:3-6` (and the matching Lunar UI note) says Lunar-derived content is local-only and must be replaced with original or licensed material before a public release. That is a packaging constraint, not a parity score.
- **"Better" claims are launcher-scoped.** They mean more capability in the same job, not a claim that the whole product is better than Lunar's.
- **The biggest real gap is account creation (#1).** Everything else on the P0/P1 list is polish around a launcher that can already plan, spawn, stream and update.
