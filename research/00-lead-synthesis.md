# 00 — Lead synthesis: team reports, cross-checks, month plan

Date: 2026-12-17. Baseline: `8ae7713` (Apollo waypoint codec + `lunar:apollo` decode + REGISTER injection).
All four engineering desks have filed; this file reconciles them and fixes the build order.

## 1. Reports on the shelf

| Desk | File | Main deliverable |
|---|---|---|
| Protocol Research Lead | `research/01-protocol-dossier.md` | Cosmetics/emote/Apollo/legacy/WebSocket facts, feasibility verdicts, 99-mod catalogue + 1,312 config keys, probes P1–P10 |
| Render & Injection Architect | `research/02-render-ui-architecture.md` | Verified 1.8.9 render/GUI/input class map, in-game render architecture (Option B), world-to-screen formula, loader trick |
| Apollo Protocol Engineer | `research/03-apollo-protos.md` + `research/apollo/` | 60 official `.proto` files vendored from BSR, descriptor set, 239-symbol catalogue, 9 fixtures, mod/module option indexes, codec extension plan |
| Launcher UX & GUI Engineer | `research/04-launcher-ux.md` | Offline crate inventory (pure Win32 route), Lunar launcher UX flow, real profile/config schemas, GUI wireframes/state machine, 5-day slice |

## 2. Cross-desk checks

### Confirmed
- Apollo protos are public (BSR `buf.build/lunarclient/apollo`, 60 files; `apollo-protos 0.2.10` descriptors **0 diffs** against BSR).
- Our `crates/ojbs-core/src/apollo.rs` waypoint schema matches official field-for-field; `JAVA_DISPLAY` fixture re-encodes byte-identically.
- Real player cosmetics/emotes are **account-WebSocket data** (`websocket.lunarclientprod.com/game`, authenticator JWT + protobuf Handshake + RPC/push), not Minecraft-server packets.
- Apollo `cosmetic` module is NPC-only (`uuid.low64 == 0`), private, server-allowlisted, and current Lunar clients gate it behind `checkAuthorizedFeatures(serverIp)` + `CosmeticRenderFilter`.
- Public HTTP appearance endpoint: `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` — no auth, 60 s cache, metadata only (no options/emotes/sprays/owned).
- Legacy `lunarclient:pm` emote_broadcast (id 26) = `1A` + UUID(16) + i32 emoteId; marked deprecated/unhandled by current clients — probe only.
- In-game rendering route: **Option B** — JVMTI breakpoint on `ave.h()V` (once per frame, after world+HUD+screen, before `Display.update`), Java 8 helper via JNI, `axu` (`GuiScreen`) subclass for the mod menu/HUD editor via `ave.a(axu)`. Option C (bytecode transform) later for per-entity 3D cosmetics. Option A (`SwapBuffers` detour, not `wglSwapBuffers`) fallback only.
- Launcher: **no offline GUI crates** — pure Win32 `windows 0.58` + GDI DIB + child `EDIT`s; no new crates, no lock change.

### Conflicts / corrections
1. **REGISTER payload separator.** Report 03 says comma-separated (`ASSUMED`); report 01 says NUL-separated (community `LCPlayer` uses `lunarclient:pm\0`; vanilla protocol REGISTER is a NUL-separated channel list). **Decision: `\0`-separated** (`lunar:apollo\0apollo:json\0lunarclient:pm`). Add as live probe P0 and verify against a real join; keep a config flag if needed.
2. **Player position fields.** Existing state hook reads `bew.p/q/r` = prev-tick copy; live position is `bew.s/t/u` (and `bhc.b/c/d` for camera/render origin). Fix `read_game_state`.
3. **Handshake timing.** Lunar sends `REGISTER lunar:apollo` + `PlayerHandshakeMessage` after join; server replies with `OverrideConfigurableSettingsMessage` + `UpdatePlayerWorldMessage{world}`. We currently only send REGISTER on outbound `MC|Brand`; add handshake send (once per join, right after REGISTER) and handle server `REGISTER` list on inbound `gg`.
4. **JSON channel.** `apollo:json` is UTF-8 JSON `Any` with top-level `"@type"` + snake_case fields; client replies on whichever channel it last received. Register it and observe it in the agent.

### Strategic decision on cosmetics/emotes (from 01 §6)
The original dream (see other players' real Lunar cosmetics, use own Lunar cosmetics, emotes visible to Lunar users) is **not reachable through any public current protocol**; the only paths are the authenticated Lunar WebSocket (account-bound, Terms prohibit third-party clients) or an approved Apollo server's private NPC module. The clean, buildable version:
1. **Apollo public modules** (binary `lunar:apollo` + `apollo:json`) so servers running Apollo interoperate with us (waypoints, beam, border, cooldown, notification, title, team, staff mod, hologram, nametag, server rule / mod setting, roundtrips).
2. **Our own original cosmetic / emote / spray system** (own assets, own UI, own sync among ojbs users). Seed display from `/appearance` metadata (cosmetic IDs/names/categories + rank/badge) with 60 s cache and backoff on 429; render our own equivalent visuals — never Lunar models/textures.
3. Optional probes only: legacy `emote_broadcast` id 26 on old 1.8.9 clients; Apollo cosmetic NPC messages if ever granted private access.

## 3. Month plan (4 weeks, updated with the reports)

### Week 1 — foundation locks + render POC + launcher shell
- Agent fixes: `s/t/u` position; REGISTER payload `lunar:apollo\0apollo:json\0lunarclient:pm`; send `PlayerHandshakeMessage` after REGISTER; watch `apollo:json`; handle server REGISTER list.
- Apollo core (from 03): extend `apollo.rs` → `apollo/{wire,common}.rs` + module codecs; wire primitives fixed64/double, packed repeated, enums, maps, oneof, Duration/Value/Struct; order: wire+common → beam → border → cooldown → notification → title + UpdatePlayerWorld + configurable → team + staff_mod → cosmetic/emote/spray; fixtures from `research/apollo/fixtures.json`.
- Render POC: `ave.h()V` breakpoint + default-package Java 8 helper loaded via dedicated `ClassLoader.defineClass`; draw a test watermark/text in-game; verify on local 1.8.9.
- Launcher GUI Day 1–2: `ojbs-launch-gui` bin + `windows 0.58` features; `gui/{theme,render,win32,app}.rs` window shell, rail, Home/Settings placeholders.

### Week 2 — in-game HUD/mod UI + working launcher
- In-game HUD base: move the 16 state-driven HUD modules inside the game (helper reads Rust state via JNI/JNI static fields); HUD drag editor as `axu` subclass; mod menu grid/search shell with our own art.
- Launcher GUI Day 3–5: worker → `build_plan` progress + piped `java.exe` logs; accounts drawer (LunarStore + refresh); Profiles tab (read Lunar profile schema); Servers tab; settings persistence `%APPDATA%\ojbs\launcher.json`.
- Apollo: `apollo:json` typed decoder/encoder (serde_json); mod options table from `mod-options.json` / `module-options.json`.

### Week 3 — cosmetics layer 1 + waypoints in-world
- Own cosmetic/emote/spray system v1: wardrobe UI, emote wheel, local render (start with 2D/billboard/attached markers; 3D model attachments via Option C later), original placeholder assets.
- Appearance metadata: async lookup for players in view (UUID → `/appearance`, 60 s cache, 429 backoff), show rank/badge/cosmetic names in UI; map ids/categories to our own visuals.
- In-world rendering: waypoint beam/box/label/distance via Option B projection formula; waypoint manager + chat commands; death waypoint.

### Week 4 — sync experiment, remaining mods, live smoke, package
- Own emote sync experiment: our own plugin channel (e.g. custom channel) or local test server relay so ojbs users see each other's emotes; vanilla-compatible fallback (particles/chat).
- Remaining high-value HUD mods: scoreboard, item counter, reach display, cooldown, staff/team lists, keystrokes parity.
- Live hardening: Java 8 `jre-legacy` run; real server join; fix breakpoint payload/tick issues; performance pass on `ave.h()` breakpoint.
- Rename + package: GUI exe, agent DLL, launcher config; README/ROADMAP/ARCHITECT-CHECK updated.

## 4. Open probes (live/harness) — from 01 §8 + P0
- P0: exact REGISTER payload separator + server response sequence on a real 1.8.9 server with Apollo plugin/test harness.
- P1–P10 as listed in `01-protocol-dossier.md` §8 (channel REGISTER bytes, legacy id 26, handshake capture, `apollo:json` roundtrip, per-module Apollo coverage, cosmetic gating, emote IDs, HTTP rate-limit behaviour, etc.).

## 5. Next action (this week)
Start with the non-JNI-green work in parallel: fix agent hooks/REGISTER/handshake/apollo:json + Apollo wire extension (tests from fixtures), then render POC once a live local launch is wired.
