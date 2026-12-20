---
name: lunar-hud-bridge
description: Run Lunar's real HUD in-game on our 1.8.9 client - the platform seeding ladder (version registry, GPU/pose record, client singleton, item registry, static sweep), manager registry init, world gate ave.f, per-element drive, failure isolation, renderer proxy and how to verify. Use when the real Lunar HUD does not draw, a manager NPEs during seeding, or a live run needs checking.
---

# Lunar HUD bridge (real Lunar HUD in-game)

Commit `9a64ee5` made Lunar's own HUD element bodies draw inside our client:
full platform seeding ladder, 80 managers, per-element drive, a GL-backed 2D
renderer proxy; live rig 11/11 with the Lunar menu and HUD. Code:
`java/ojbs-helper/src/ojbs/ingame/Boot.java` (section start ~line 226,
`seedLunarPlatform` ~1319, `drawLunarHudElements` ~3154) and
`java/ojbs-helper/src/Hooks.java` (service proxies).

## The seeding ladder (order matters)

`seedLunarPlatform(loader)` runs once, wrapped in `try/catch Throwable`; each
rung is its own try/catch so one failure never stops the next:

1. **Ref preparation.** `Hooks.prepareLunarRef()` defines a JUnit frame so
   `Ref.<clinit>` runs without the Ichor pipeline.
2. **Version registry.** Call `fwhuthfvcmyekr(Path)` with `null` before any
   manager constructs: a manager built before the first bridge version call
   reads a null entry (`ymcojylhbgyccw` NPEs on `inbrlcbzrsvdpb.getOrdinal`).
3. **Pose stack + atlas uploader.** Fill the platform holder's two statics with
   service proxies if null (the font atlas path reads them directly).
4. **Resource-pack registry.** `qintandzcxfdxy`'s constructor iterates the list,
   so a null is an NPE during manager load.
5. **Client singleton.** Call the real factory `xpytmpjiunyhom()` if
   `dqgwmtgnuyenvh()` is null; several managers and nametag initialisers need it.
6. **Item registry.** Concrete class, so the generic interface sweep cannot
   fill it: build it with `(int 2, itemProvider)` and install it.
7. **Item predicate statics.** Proxy each null interface static; a proxy answers
   `false`, which only disables a filter.
8. **Platform static sweep.** For every no-arg static getter on the platform
   holder whose return type is a `com.moonsworth.lunar` interface and is null,
   find the one-arg setter with the exact same parameter type and install a
   `Hooks.service(type)` proxy. One failing pair stays null; the ladder continues.
9. **WebOSR seeding.** `seedWebOsr` sets ui/natives/textures/jit dirs and
   `lunar.webosr.renderer=CUSTOM` (the OpenGL probe reads GPU strings off the
   pose service, which a proxy cannot answer).

Then load the manager registry: `rcbefujmxdxvps.bzsncmafntdwmv(loader)` when
`isLoaded()` is false, and check the WebOSR manager is present. Expected log:
`[ojbs-helper] Lunar managers loaded: 80` followed by
`[ojbs-helper] Lunar platform seeded (pose=..., uploader=..., packs=..., client=..., items=..., predicates=..., services=...)`.

## World gate

`lunarWorldLoaded` asks the Lunar Minecraft bridge (`bridge$getWorld`, invoked
on the bridge object, never on `ave` - `ave` does not implement the interface,
and `Method.invoke` on a non-instance is the `IllegalArgumentException` the
Java 17 run reported). If that answers null or throws, read the public World
field `ave.f` directly (`public bdb f` in 1.8.9). No world -> skip the HUD.

## Per-element drive

`drawLunarHudElements(event)` gets the HUD window registry
(`...zhftjzvlzdoeyj.buzrpqnfvndhic()`), resolves `isEnabled(element)` and the
per-element draw `weuzcolpbkacmn(event, element, false)` (declared, so
`setAccessible(true)`), then iterates windows with a `BiConsumer`. This bypasses
the mod-manager gate that keeps returning early while a manager fails to
construct. `drawLunarHudElement` checks `isEnabled`, draws, logs the element
name, and catches `Throwable` per element: one bad element disables nothing but
itself for that frame.

## Failure isolation and fallback

`lunarHudFrame` catches `Throwable` around the whole frame, increments
`lunarHudFailures`, logs the first error, and at `MAX_LUNAR_HUD_FAILURES = 3`
stops trying for the session:
`[ojbs-helper] Lunar HUD disabled after 3 consecutive failures; the ojbs HUD stays`.
A successful frame resets the counter. Never remove the counter: a per-release
class rename must degrade to our HUD, not crash the frame.

## Renderer proxy

`resolveLunarRenderer` gets the platform handle (`dcimwkxwvahmke`), tries the
two known 2D accessors (`awdmkmviinpjpl`, `qhscbplsfphnft`), then any no-arg
accessor whose return type is the renderer interface. Which accessor is the live
one is `[INFERRED]` from source and confirmed only by a live run. Context
construction uses `(renderer)` when resolved, else the legacy `(poviz)`
constructor. The event is `poviz` (live partial tick), `ctx`, mouse in GUI units
(`x = Mouse.getX()*w/displayW`, `y = h - Mouse.getY()*h/displayH - 1`).

## HUD overlay CLI (`ojbs-hud`)

`crates/ojbs-hud` is the external Rust overlay (hotkeys F6/F7/F8/END, layout editor):

| Flag | Use |
|---|---|
| `--check` | scan visible windows, print the match and module states, exit - the first tool when the overlay attaches to the wrong window |
| `--import-lunar [root]` | import the HUD layout from a Lunar install (default `%USERPROFILE%\.lunarclient`) and exit; `--dry-run` prints the changes and writes nothing |
| `--list-registry` | every registry module: id, name, category, implemented, enabled |
| `--window-title <text>` | attach to any visible window whose title contains the text, overriding the process/class/title rule |
| `--config <path>` / `--state <path>` | config (default `%APPDATA%\ojbs\config.json`) / agent state (`state.json`) |

Run `--import-lunar --dry-run` first: the dry run prints the changes, the real import rewrites the config at `--config`.

## How to verify

- Offscreen is not proof; a live run is. Use `tools\genesis-live.ps1` (real
  Lunar through Genesis) or `tools\live-test.ps1` for our client.
- Success is the log line `[ojbs-helper] Lunar HUD ready (renderer=true)` with
  no `Lunar HUD disabled` line, plus captures showing Lunar's panels.
- Check the seeding line field by field; a `false` names the rung to fix.
- Per-element lines `[ojbs-helper] HUD element <name>` say what drew.
- Keep every Lunar name in the `LUNAR_HUD_*` constant block; a rename is one edit.
- All of it is reflective and Java 8 - never import a Lunar or Java 17 type into
  the helper source.
