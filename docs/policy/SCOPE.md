# Lunar One - project scope

Lunar One is a **legit client**, in the same category as Lunar Client and OneClient.
killywilly plays on real servers and does not want to get banned.

## In scope
- HUD elements, HUD editor, mod menu and settings UI
- Performance optimizations (Java patches, Rust native kernels, off-thread work)
- Cosmetics, emotes, sprays, waypoints, chat improvements
- Launcher, accounts, configs, profiles, social/QoL features
- Apollo-based server features Lunar exposes to clients
- Parity with what Lunar Client and OneClient ship as legit features

## Out of scope - do not build
- Combat cheats: kill aura, reach, hit box expansion, auto-clicker, aim assist, velocity/reach modifiers
- Movement cheats: flight, speed, no-fall, timer, step, Jesus, no-slow
- Inventory cheats: chest stealer, inventory manager automation, auto-armour
- Render cheats: ESP through walls, x-ray (server-visible), tracer wallhacks, freecam abuse
- Anything that modifies outgoing gameplay packets to gain an unfair advantage
- Anti-cheat evasion, ban bypass, alt-ban evasion, staff detection evasion

HUD-only overlays (armour status, potion effects, coordinates, keystrokes, CPS, ping, etc.)
are legit and stay in scope - they display information the player already has.

## Rule for workers
If a feature is a cheat, skip it and note it in one line. Take ideas, UI and QoL from
other clients, never their combat/movement/inventory cheats. Server-side detectable
behaviour is a ban, and a ban is the one thing the owner does not want.
