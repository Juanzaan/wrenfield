# ROADMAP — Lunar feature parity checklist

Working name for the project: `ojbs` (placeholder — rename crates/binaries/paths/branding before
any public release; see README "Open-source rename later"). Status legend: `[x]` shipped and
verified, `[~]` partially shipped, `[ ]` not started.

Evidence and hook maps live in `ARCHITECT-CHECK.md`; house norms are in `AGENTS.md`.

## M1 — Launcher (`ojbs-launch`)

- [x] Version manifest parsing: rules (OS/arch, last match wins), library resolution, native
      classifiers, Maven fallback.
- [x] Client jar + library download with size + SHA-1 verification, atomic replace.
- [x] Native extraction (LWJGL/JInput/Twitch) with `extract.exclude`, path-traversal guard.
- [x] Asset index + object store (reuses a complete existing store via `--assets-dir`, e.g.
      Lunar's `shared\assets`; otherwise downloads the 1.8 index/objects).
- [x] Log4j config download and `-Dlog4j.configurationFile` wiring.
- [x] JVM command assembly: classpath (client jar first), `-Xmx`, `-Djava.library.path`,
      launcher brand/version, `-agentpath:<dll>=<options>`, `minecraftArguments` expansion that
      fails on unresolved placeholders.
- [x] Java discovery (`--java` → `runtime\<component>` → `JAVA_HOME` → `PATH`).
- [x] Mojang `jre-legacy` (Java 8) auto-install when no Java is found (manifest SHA-1/size
      verified, path-traversal guarded), verified downloading + installing 192 files / 143 MB.
- [x] Accounts: active/named Lunar `accounts.json` account, offline identity, explicit
      username/uuid/token.
- [~] Launcher UI: pure-Win32 `ojbs-launch-gui` (cached `windows 0.58`, no new crates) —
      1120×720 DIP dark DPI-aware double-buffered GDI window, rail (Home/Profiles/Servers/Logs/
      Settings). Day 3–4 wired: `gui/worker.rs` launch worker (GuiConfig→LaunchRequest, shared
      `accounts_flow`, build_plan progress parsing, piped JVM spawn via sibling `javaw.exe`,
      stdout/stderr readers, 100 ms waiter, cancel/Stop, logs), Play state machine + progress
      bars + elapsed clock + failure card (Copy info/Open logs/Retry), Logs tab 5k buffer,
      Accounts drawer (list/Use/Refresh/offline, no token display), Profiles tab (tolerant
      profile_manager + per-profile summaries, read-only), Servers tab (`servers.json` +
      quickplay args), installed-version picker; 101 launch tests. Remaining: drawer scrolling
      (`+N more`), tray icon + true Hide, real-network refresh/GUI-launch test, Day 5 polish.
- [x] Offline/online auth refresh flow via `ojbs-accounts` integrated into launch: access-token
      expiry from `accessTokenExpiresAt`/JWT `exp`, refresh within 5 minutes of expiry through
      the Microsoft refresh-token flow, rotated tokens written back to Lunar's
      `accounts.json` (backup kept), non-fatal while still valid, fatal when expired and
      unrefreshable; `--no-refresh` bypass (unit-tested; live refresh not run against real
      tokens).
- [~] Launch profile options: `-Xmx` and the working directory default to Lunar's
      `settings/launcher.json` (`settings.allocatedMemory`, `settings.gameDirectory`) when the
      matching flag is absent, and `--width`/`--height`/`--fullscreen` are forwarded to the
      game (unit-tested; smoke-tested against the real `launcher.json` → `-Xmx3072M`). Remaining:
      per-profile custom JVM args file, memory/resolution UI, version isolation.
- [ ] Mods/addon loader surface (see M4).
- [ ] Self-update + first-run bootstrap.
- [ ] Multi-version manifest support beyond the flat `minecraftArguments` era (inheritsFrom,
      `arguments` array) if newer versions are ever added.

## M2 — Native agent (`ojbs-agent`)

- [x] `-agentpath` Rust cdylib, JVMTI class-file-load hook, `ojbs-decomp` parsing, dump dir.
- [x] Breakpoint runtime hooks: chat (`bcy.a(fy)`), payload-in (`bcy.a(gg)`), payload-out
      (`bcy.a(ff)`/`im`), tick (`ave.s()`); counters + `VMDeath` summary.
- [~] Frame hook (`hooks=frame`): `ave.h()V` breakpoint once per frame (after world + HUD +
      screen, before `Display.update`) → JNI-defined `ojbs.ingame.Boot` (app loader) + embedded
      Java 8 helper classes (`OjbsHelper`/`OjbsScreen`, major 52) in a dedicated child loader →
      `Boot.onFrame(ave)` draws a test HUD (watermark/frame count/FPS) and opens `OjbsScreen`
      (RSHIFT). Harness verified class load + reflection + exception safety on Java 17; live
      in-game visual check pending (Java 8 `jre-legacy` helper probe passed for the two classes).
- [x] Chat waypoint extraction (`X: n, Y: n, Z: n`, `n, n, n`, `[n, n, n]`) matching Lunar's
      `waypoint-patterns.json` — `/f rally` path.
- [x] Quit/`VMDeath` counters clean (harness verified; game boot verified).
- [x] Waypoint persistence to Lunar-format `waypoints.json` (`waypoints=`, `server=`, `world=`,
      `dimension=`) via a background writer thread (harness verified: valid format-44 file).
- [x] Live state bridge: `state=<file>` writes an atomic `GameState` JSON snapshot every ~100 ms
      from the tick hook (`ave.ao` fps, `ave.Q` server/ping, `ave.h` player pos/yaw/pitch/health,
      XP `bB/bC/bD`, armor `bY()`, FoodStats `cl()` (`xg.a`/`xg.b`), active `pf` potion effects
      via `bl()`, `ave.f` world dimension + name) off the game thread (harness verified against
      the obfuscated field map).
- [ ] Live-server verification of chat/payload hooks on a real join (bcy loads lazily on world
      join; harness proved the exact obfuscated signatures).
- [ ] Class bytecode transforms (`ClassFileLoadHook` rewrite via `Allocate` + stack-map aware
      patcher) for mutation hooks not possible via breakpoints alone.
- [~] Render hooks (Option B): `ave.h()V` per-frame frame hook + Java 8 helper HUD/menu shell
      done and harness-verified; world render hooks (`bfk` EntityRenderer / `bhc`
      ActiveRenderInfo `b/c/d` camera, `g` viewEntity, `f` world / `biu` RenderManager →
      world-to-screen → in-world waypoints/ESP/cosmetics) still pending.
- [ ] Chat click/hover injection and client-side commands (`.toggle`, waypoint commands).
- [x] Packet send from native: `im` construction via `Unpooled.wrappedBuffer(byte[])` → `em` →
      `im` → `bcy.a(ff)`; injects NUL-separated `REGISTER lunar:apollo\0apollo:json\0lunarclient:pm`
      on `MC|Brand` and `PlayerHandshakeMessage` (Any type URL + protobuf body, byte-identical to
      real `lunar.jar` output) on join / server `REGISTER`; `apollo:json` payloads observed
      (`@type` logged). Typed `apollo:json` decoding pending.
- [ ] TeamView tracking, `/f rally` shared waypoint semantics, death waypoints.
- [~] Java 8 runtime target: helper classes compiled major 52 and probed on Mojang
      `jre-legacy` (1.8.0_51); agent itself still launched/tested on Zulu 17 — verify agent DLL
      against `jre-legacy` on a real launch.

## M3 — Modules & HUD

- [x] External layered HUD (`ojbs-hud`): watermark, clock, CPS, keystrokes; config + hotkeys.
- [x] Live HUD modules from the state snapshot: coordinates, direction, FPS, ping, armor status,
      potion effects, saturation (with food), potion counter, day counter, server address, memory,
      playtime (`--state`; sixteen registry modules total).
- [ ] Remaining state-driven HUD modules (reach/velocity display, scoreboard, staff/team lists,
      item counters, XP/food bars).
- [ ] Waypoint module (chat add, death waypoint, beams, box border, icons, show/hide, block
      highlight, per-server/per-world store like Lunar's `waypoints.json`).
- [ ] PvP/modules set (reach, velocity, sprint, keystrokes HUD parity, toggle sprint/sneak,
      item counters, cooldown/effects, damage tint, armor HUD).
- [~] Cosmetics (Route A): public `GET /v1/user/{uuid}/appearance` client with 60 s cache / 429
      backoff, local Lunar catalogue parser (5866 entries, 1518 GeckoLib) + safe local asset
      resolver, `ojbs-cosmetics` CLI; live probe succeeded. Agent worker (`cosmetics=on`) now
      collects local + nearby UUIDs (verified `pk.aq`, `adm.f`, `wn.bH`), writes
      `AppearanceSnapshot` (`%APPDATA%\ojbs\appearance-resolved.json`) off-thread, and derives
      revisioned HUD line + Cosmetics-tab panel text pushed to the Java helper
      (`Boot.setHudCosmetics`/`setCosmeticsPanel`); harness-verified. `ojbs-render` decodes
      WebP VP8L/VP8 + `.mcmeta` animated strips offline (611/611 local Lunar WebPs, 0 failures).
      In-world renderer phase 1 done and harness-verified: background worker builds a bounded
      `RenderScene` (decoded `cloak`/`dragon_wings` WebP textures + player attachments, animation
      frame cap) and the render thread pushes it to `OjbsWorld`, which draws textured cloak/wing
      quads for self/nearby players in a saved/restored GL pass at `ave.h()`. Molang evaluator +
      GeckoLib `.geo/.anim/.gek` posing (bone hierarchy, box/face UV unwrap) landed in
      `ojbs-render` (see `research/10-gecko-molang.md`). Remaining: upload GeckoLib quads to the
      in-world pass, OBJ/BOBJ, other slots, own emote/spray system.
- [ ] Config system shared between launcher/HUD/agent (per-profile, atomic save, BOM tolerant —
      `ojbs-core` already has the base).
- [ ] Module registry expansion in `ojbs-core` so HUD/agent modules are declared once and
      rendered wherever needed.

## M4 — Client features & protocol compatibility

- [x] Research phase: Lunar jar class index, `lunar:apollo`, `apollo:json`, `lunarclient:pm`
      channels, readable Apollo API (`com.lunarclient.apollo.*` protobuf waypoint module),
      `waypoint-patterns.json`, `hypixel\*.json`, `lunar-platform-mappings` scope index.
- [~] Lunar/Apollo plugin channel compatibility: `ojbs-core::apollo` now has the full official
      codec from BSR protos — waypoint, beam, border, cooldown, notification, title, configurable
      (`OverrideConfigurableSettingsMessage` + `Value` maps), team, staff mod, cosmetic
      (NPC cosmetics/emotes/sprays), player handshake/world — with 8/9 official fixtures
      byte-identical (OverrideConfigurableSettings map-entry order differs) and 39 apollo tests.
      Agent applies waypoint messages + snapshot; applying/rendering other modules pending.
- [x] Channel registration (`REGISTER` via `im`) and `apollo:json` interop: NUL-separated 3-channel
      REGISTER + `PlayerHandshakeMessage` on `MC|Brand`/server `REGISTER`; `apollo:json` packets
      read + `@type` logged (typed JSON decode pending).
- [ ] Hypixel data integration (`hypixel\*.json` game data, TeamView allow/blacklist).
- [ ] OptiFine-era client features (zoom, fullbright, chunks, etc.) if needed for parity.
- [ ] Global cosmetic/account sync via Lunar's in-game switcher flow (`ojbs-accounts`).
- [ ] Performance: OpenGL call hooks, chunk rendering tweaks (after feature parity core).

## Open-source release prep (later)

- [ ] Rename crates/binaries/branding from `ojbs`-placeholders to the public name; update
      config paths, window titles, `Cargo.toml` metadata, README.
- [ ] Keep research constants (Mojang obfuscated class/member names, Lunar channel strings)
      in isolated tables, not spread through UI/branding code.
- [ ] Ensure no Lunar jar contents are vendored/redistributed; only original Rust code ships.
- [ ] License files, contributing guide, CI, reproducible build instructions, `cargo test`.
