# Wrenfield

**A Rust-first Minecraft 1.8.9 client. Native core, thin Java adapter, and a bench that measures everything it claims.**

Wrenfield is a 1.8.9 client built around one rule: the Rust side owns the logic, the data and as many pixels as it can, and Java only holds what the JVM forces it to hold. The launcher, the JVMTI agent, the bytecode transformer, the protocol codecs, the replay engine, the HUD layout model, the colour system, the font renderer and every config file are Rust. The in-game draw calls and the obfuscated Minecraft types are the adapter.

It is a legitimate client: HUD, performance, cosmetics, chat, waypoints and quality-of-life. No combat, movement or inventory cheats, no anti-cheat evasion. The scope is written down in [`docs/policy/SCOPE.md`](docs/policy/SCOPE.md).

## How it fits together

```
                    ┌─────────────────────────────┐
                    │  ojbs-launch  (Rust, Win32)  │
                    │  accounts · profiles · JVM  │
                    └──────────────┬──────────────┘
                                   │ spawns 1.8.9 with
                                   │ -agentpath:ojbs_agent.dll
                    ┌──────────────▼──────────────┐
                    │  ojbs_agent.dll  (Rust)     │
                    │  JVMTI · breakpoints ·      │
                    │  ClassFileLoadHook · JNI    │
                    └───────┬─────────────┬───────┘
             patches game   │             │  pushes state
             classes as they│             │  to the helper
             load           │             │
                    ┌───────▼──────┐  ┌───▼──────────────────┐
                    │  Minecraft   │  │  Java 8 adapter      │
                    │  1.8.9 (JVM) │  │  HUD · menu · world  │
                    └──────────────┘  └──────────────────────┘
```

The Rust half also runs on its own: protocol tools, replay, corpus tooling, the HUD rasterizer, and the launcher.

## The workshop

| Crate | Binary | Job |
|---|---|---|
| `ojbs-core` | library | Options, modules, keybinds, commands, HUD layout, colour, server data, Apollo and 1.8.9 protocol models, config. |
| `ojbs-modules` | library | `Module` lifecycle, registry with a single enable path, per-module config. |
| `ojbs-agent` | `ojbs_agent.dll` | JVMTI: breakpoints, class loading hooks, transformer with Mixin-equivalent rules, JNI bridges. |
| `ojbs-launch` | `ojbs-launch`, `ojbs-launch-gui` | Launcher: accounts, profiles, servers, settings, JVM tuning, low-latency mode, Genesis mode, GameIPC. |
| `ojbs-render` | library | HUD layout resolution and a software HUD rasterizer, colour/chroma, 1.8.9 bitmap font, model posing, cosmetics math. |
| `ojbs-cosmetics` | `ojbs-cosmetics` | Cosmetic catalogue, compatibility, equip reconcile, wardrobe, emotes, sprays. |
| `ojbs-accounts` | `ojbs-accounts` | Account import/refresh/switch, the client's auth and social protocol, the public HTTP API. |
| `ojbs-proto` | library | 1.8.9 protocol: registry, typed packets, framing, client connection, world tracker, mock server, captures. |
| `ojbs-replay` | `ojbs-replay` | `.mcpr` and Rewind containers, event codecs, playback, capture conversion. |
| `ojbs-hud` | `ojbs-hud` | External overlay using the same Lunar-compatible tokens and the shared rasterizer. |
| `ojbs-decomp` | `ojbs-decomp` | Class-file parser, graph, diff, mappings, remap, search, verify, source-tree naming. |
| `ojbs-apollo-mock` | library, binary | Apollo server mock with fixtures and scripted scenarios. |

Alongside the crates: `java/ojbs-helper/` (the Java 8 adapter, compiled major 52), `tools/` (the live rig, window capture, screen recorder), and `research/` (the reverse-engineering dossiers and harvested data - the evidence base).

## What is actually proven

Claims in this repo carry their evidence. These have been observed, not inferred:

- **The agent runs inside the real game.** The live rig boots 1.8.9, joins a server, arms the frame hook, and asserts the HUD on screen and the menu opening from captured pixels and log markers: 8/8 checks.
- **The reference client's own HUD code runs in our process.** Ten of its HUD element bodies draw from its own registry, and its mod menu screen opens, on Java 17.
- **Its HTML interface runs on its own engine.** The browser bundle loads and renders `/home`, `/navigator`, `/server_discovery`, `/hud`, `/locker`, `/rewind` with our payloads and zero console errors.
- **The real client boots through our launcher.** `ojbs-launch genesis` reproduces the official launch recipe; a real account has joined a server from it with our agent attached.
- **The protocol is complete enough to talk 1.8.9.** All 100 play packet ids are typed both ways, a mock server accepts an encrypted login, and captures replay byte-for-byte.
- **The Rust HUD renders and is regression-tested.** 55 HUD elements with per-element golden hashes; layout, text and colour match the Java implementation on shared fixtures.
- **The launcher works.** Sign-in, account switching, profile import/export, server ping, settings, tray, and a low-latency JVM mode verified against the actual Java 8 runtime.

What this does not claim: that the client is indistinguishable from the reference yet. The player-facing surface is behind the substrate, and `research/81`, `82`, `84`, `85` and `86` say exactly where.

## Parity snapshot

Measured against the reference 1.8.9 client installed on the bench machine. Full matrices in `research/`.

| Area | Ours | Reference | State |
|---|---|---|---|
| Feature names in the registry | 99 of 102 | 102 | parity by name |
| Features with a real draw/behaviour path | a minority | all | the main gap |
| Options modelled | 1,553 | 1,553 | model complete, bridge partly wired |
| HUD element ids | 70 | 52 | mapped; exactness still being closed |
| HUD elements in the Rust rasterizer | 55 | 52 | golden-hash tested |
| Apollo/plugin protocol families | 38 | 38 | breadth complete |
| Launcher features audited | 71 | - | 24 parity, 9 better, 14 partial, 15 missing |
| Code | 156k Rust lines, 25k Java | closed | Rust-first |
| Test attributes | 2,586 | closed | |

## Quick start

```powershell
# build everything
cargo build --release

# run the test suite (offline)
cargo test --workspace --offline

# build the Java adapter (needs JDK 21 + the 1.8.9 jar)
powershell -ExecutionPolicy Bypass -File java\ojbs-helper\build.ps1

# launch 1.8.9 with the agent
.\target\release\ojbs-launch.exe launch --account lunar `
    --agent .\target\release\ojbs_agent.dll `
    --agent-options "hooks=frame|render|hud|entity,cosmetics=on"

# automated in-game verification (screen capture + log assertions)
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc
```

Requirements: Windows 10/11, a Rust toolchain, and for the adapter a JDK 21 plus the vanilla 1.8.9 jar.

## Documentation

- [`docs/README.md`](docs/README.md) - the documentation index (policy, plan, reference, status).
- [`ROADMAP.md`](ROADMAP.md) - the feature-parity checklist.
- [`ARCHITECT-CHECK.md`](ARCHITECT-CHECK.md) - verified hook map, telemetry and protocol findings.
- [`research/`](research) - the dossiers: protocol, renderer, launcher, Apollo, HUD, menu, cosmetics, mappings, intel sweeps.
- [`AGENTS.md`](AGENTS.md) - the house guide every agent follows.

## Scope

Wrenfield is for playing, not for gaining an unfair advantage. It does not ship combat, movement or inventory cheats, wall-hacks, or anything that evades anti-cheat. HUD overlays that display information the player already has are in scope.


<!-- STATUS:BEGIN -->
<!-- Generated by tools/status.ps1 from status.json; edit status.json and regenerate. -->

![Rust](https://img.shields.io/badge/Rust-2021-000000?logo=rust&logoColor=white) ![Java 8 helper](https://img.shields.io/badge/Java%208-in--game%20helper-b07219?logo=openjdk&logoColor=white) ![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d6?logo=windows&logoColor=white) ![tests](https://img.shields.io/badge/tests-1758-2ea44f) ![status](https://img.shields.io/badge/status-59%25-yellow)

**Overall: 59%** - 25 done, 15 in progress, 15 planned across 55 tracked ROADMAP items.

`█████████████████░░░░░░░░░░░` 59%

| Area | Progress | State | Note |
|---|---|---|---|
| M1 - Launcher | `████████████░░░░` 77% | 🟡 partial | 10 done, 3 partial, 2 planned: launcher CLI + Win32 GUI shell, accounts, jre-legacy install |
| M2 - Native agent | `███████████░░░░░` 71% | 🟡 partial | 9 done, 2 partial, 3 planned: JVMTI hooks, frame hook, Java 8 helper, payload injection |
| M3 - Modules & HUD | `████████░░░░░░░░` 50% | 🟡 partial | 3 done, 2 partial, 3 planned: HUD overlay + registry, Route A cosmetics, remaining Lunar modules |
| M4 - Client features & protocol | `███████░░░░░░░░░` 43% | 🟡 partial | 2 done, 2 partial, 3 planned: Apollo codec + channels, Hypixel data, in-game rendering of applied modules |
| M5 - New workstreams | `█████████░░░░░░░` 57% | 🟡 partial | 1 done, 6 partial: transformer rules, emotes, sprays, Lunar-style HUD/menu, import, original art |
| Open-source release prep | `░░░░░░░░░░░░░░░░` 0% | ⬜ planned | 0 done, 4 planned: rename, research-constant isolation, no Lunar redistribution, licenses + CI |

| Milestone | Done | In progress | Planned | Progress |
|---|---|---|---|---|
| M1 - Launcher (ojbs-launch) | 10 | 3 | 2 | `█████████░░░` 77% |
| M2 - Native agent (ojbs-agent) | 9 | 2 | 3 | `█████████░░░` 71% |
| M3 - Modules & HUD | 3 | 2 | 3 | `██████░░░░░░` 50% |
| M4 - Client features & protocol compatibility | 2 | 2 | 3 | `█████░░░░░░░` 43% |
| M5 - New workstreams | 1 | 6 | 0 | `███████░░░░░` 57% |
| Open-source release prep | 0 | 0 | 4 | `░░░░░░░░░░░░` 0% |

**Tests:** 1758 workspace tests | **Crates:** 10 | **Code:** 156,190 Rust lines + 24,974 Java helper lines

Numbers trace back to [ROADMAP.md](ROADMAP.md) checkboxes, the README test paragraph and the crate tree; [status.json](status.json) records the sources, and the [HTML dashboard](docs/status.html) is generated from the same file.
<!-- STATUS:END -->

## House rules

The repo is built by agents under [`AGENTS.md`](AGENTS.md), and the rules are short:

- **Evidence or it did not happen.** Every claim cites a class, method or file, tagged `[LOCAL]`, `[WEB]` or `[INFERRED]`, and machine-checked with `ojbs-decomp verify` before it ships.
- **Never invent design.** Values, formats and defaults come from the artifacts; unreachable data is marked `INERT` with exactly what is missing, never guessed.
- **One owner per file.** Workers commit green work immediately and never revert each other.
- **Ours-only extras default off.** The out-of-box experience is the reference client's.

## Credits

Wrenfield is not affiliated with Mojang or Microsoft. It runs a locally installed copy of Minecraft 1.8.9 that the user owns, and reads a locally installed copy of a reference client for interoperability research; no game or client binaries are distributed here. See [`DISCLAIMER.txt`](DISCLAIMER.txt).
