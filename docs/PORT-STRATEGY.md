# Port strategy - exact Lunar in Java first, Rust after

Owner's plan (2026-12-19): reverse engineer all of Lunar, keep the exact build in
their language, verify everything works, then port all of it to Rust.

This is the right order. Recorded here so the swarm follows it.

## Step 0 - we already own the exact build
Lunar's own code IS the exact build. We do not need to rewrite it in Java first:
we load and run the real Lunar classes (mod menu proven offscreen: research/64/96;
HUD proven offscreen: research/116; in-game loader: Boot.openLunarMenu and
Boot.lunarHudFrame). The installed client is the oracle.

## Step 1 - make the exact build run inside our client (Java 17 path)
- Install Lunar's platform bridge (its mixin bootstrap) before the menu opens.
- Apply Lunar's bridge interface to the game class so the real HUD can draw
  (worker on the bench: rules + ojbs.Hooks + Boot).
- Acceptance: the real Lunar menu opens on RSHIFT and the real Lunar HUD draws,
  captured by tools/live-test.ps1 -Java <zulu17> -LunarMenu.

## Step 2 - verify everything works
Per subsystem (HUD elements, menu tabs, widgets, colour picker, HUD editor,
cosmetics locker, emote wheel, chat settings, waypoints, Apollo pages):
- drive it in the real build, capture pixels/state,
- record expected outputs as fixtures (screenshots, option values, wire bytes),
- run the claims verifier (ojbs-decomp verify) for any constant we assert.
No subsystem is "done" on looks alone.

## Step 3 - port to Rust, one verified subsystem at a time
- Port only what Step 2 verified.
- Keep the Java oracle until the Rust port passes the same fixtures.
- Parity harness: feed identical inputs to both implementations, diff the
  outputs (quads, bytes, option values, layout rects).
- Swap consumers to Rust when parity holds; Java stays as fallback until the
  live test passes with Rust in charge.

## Rules
- 1:1 first (AGENTS.md substrate rule): never invent design, defaults or formats.
- Unreachable values are INERT/FILL, never guessed.
- Rust owns all Lunar logic over time; Java only keeps the obfuscated-Minecraft
  types and GL calls the JVM forces (see research/122-rust-port-architecture.md).

## Current position
- Java oracle running: menu + HUD offscreen proven; in-game bridge job in flight.
- Rust already owns: launcher, agent/transformer, Apollo + game protocol, replay,
  world state, config, cosmetics math, HUD layout math, server data, keybinds,
  options, mappings toolchain, commands logic (Java implementation now).
