# HUD 1:1 plan (acceptance: "no difference from the original Lunar Client")

Owner's bar: look at the HUD and think "wow, there is no difference, it is really the same
Lunar HUD and everything, JUST LIKE THE ORIGINAL LUNAR CLIENT".

## Phase 1 - get Lunar's real HUD running (now, this night)
- research/116-real-lunar-hud-spike.md: drive Lunar's own HUD renderer classes offscreen
  with the proven menu bridge (research/64/96) and capture hud-real.png.
- Integration plan for running it in-game on Java 17 through Boot's parent-delegating loader,
  with our HUD as the Java 8 fallback.
- In parallel: the source-driven exact port (research/56/82/108) for the fallback path.

## Phase 2 - verify every function works (tomorrow, before porting)
- Element-by-element checklist against the real Lunar HUD: every element visible, every
  option changes the right thing, every format/rounding/colour matches, every condition
  (in-world, screen open, dimension, server) behaves.
- Evidence per element: screenshot crop from Lunar vs ours, or a constant/format check in a
  claims ledger (ojbs-decomp verify), never "looks close".

## Phase 3 - read their code and port it to Rust (tomorrow; NOT today)
- For each verified Lunar HUD class: read the full source (Reversal tree + jar), write the
  behaviour spec, then port to Rust in crates/ojbs-render / ojbs-hud / ojbs-core with tests
  that pin the ported constants and formats.
- Keep the Java helper path as the in-game renderer until the Rust port is proven; then decide
  which side draws.
- No invented content: unrecoverable values stay FILL/INERT with the exact source needed.

## Rules
- Grounded work: cite class+method+file:line, tag [LOCAL]/[WEB]/[INFERRED], run
  ojbs-decomp verify on the claims ledger before shipping.
- Ours-only elements default OFF; the out-of-box HUD is exactly Lunar's.

## Latest evidence (2026-12-20)
- Lunar's real HUD element bodies draw in-game (10 elements from Lunar's own registry; live rig 11/11, renderer=true), and Lunar's real mod menu opens through the adapter.
- Lunar's own HTML UI (WebOSR) renders /home /navigator /server_discovery /hud /locker /store_preview /rewind inside our client with zero console errors; the Locker lists 5,866 cosmetics.
- Rust HUD layer: exact 10-anchor layout, colour system, 1.8.9 bitmap font renderer, software rasterizer (55 elements, per-element golden hashes).
- Still open: per-element pixel attribution of the Lunar path, the remaining Lunar elements, and porting each verified element to Rust.
