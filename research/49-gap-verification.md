# 49 - Gap verification: register 46 top-12 against the tree

Method: the twelve below are register-46 Top-25 items 1-12 (`research/46-lunar-gap-register.md:301-314`) [LOCAL], each
mapped to its register row(s). Every verdict was checked in the scoped trees only: `java/ojbs-helper/src/`,
`crates/ojbs-agent/src/`, `crates/ojbs-core/src/`, `crates/ojbs-hud/src/` [LOCAL]. `STILL OPEN` = no code path
implements the row; `PARTIAL` = some path exists but the row's named behaviour does not [LOCAL definitions].
Result: 0 of 12 `ALREADY DONE`, 6 `STILL OPEN`, 6 `PARTIAL` [LOCAL, table below].
Two register blockers/claims are stale against today's code: a frame-preserving method-body writer now exists
(`crates/ojbs-agent/src/transformer.rs:71-80`) [LOCAL], and emote sampling/Bezier solving exists even though the
playback animator does not (`crates/ojbs-render/src/emote_anim.rs:1-24`) [LOCAL].

| # | Gap | Register claims | Code actually does today | Verdict | Evidence |
|---|---|---|---|---|---|
| G-01 | Apollo codecs, remaining ~20 modules (46:141, `partial`) [LOCAL] | 11 families decoded; hologram/marker/glow/coloredfire/entity/limb/nametag/nickhider/heightlimit/stopwatch/tntcountdown/totemcounter/serverlink/richpresence/transfer/modsetting/chat/inventory/vignette/paynow/tebex missing [LOCAL] | `ApolloAnyMessage` covers Waypoint/Beam/Border/Cooldown/Notification/Title/Configurable/Team/StaffMod/Cosmetic/PlayerWorld/PlayerHandshake + `Unsupported` [LOCAL] | `PARTIAL` | `crates/ojbs-core/src/apollo.rs:45-57`, `crates/ojbs-core/src/apollo.rs:656-670`, unknown types fall to `Unsupported` at `crates/ojbs-core/src/apollo.rs:784` [LOCAL] |
| G-02 | Per-entity 3D hook `biu.a`/`bln.a`/`biv.a` (46:27, `none`) [LOCAL] | No per-entity breakpoint; blocked on "no method-body transform writer" [LOCAL] | Breakpoints arm only on `bcy` (chat/payload in/out) and `ave` (tick/frame); no `biu`/`bln`/`biv` string anywhere in `ojbs-agent/src` [LOCAL] | `STILL OPEN` | `crates/ojbs-agent/src/lib.rs:3105-3126`, hook kinds are only Chat/PayloadIn/PayloadOut/Tick/Frame at `crates/ojbs-agent/src/hooks.rs:84-91` [LOCAL] |
| G-03 | HSV colour picker (46:66, `none`) [LOCAL] | 267 colour options uneditable; no picker widget [LOCAL] | Option types are only BOOLEAN/INT/FLOAT/ENUM; an unknown type coerces to BOOLEAN, and the draw/click paths have boolean/enum/slider branches only - a colour option today renders and behaves as a boolean toggle [LOCAL] | `STILL OPEN` | `java/ojbs-helper/src/OjbsScreen.java:172-175`, coercion at `java/ojbs-helper/src/OjbsScreen.java:2218-2226`, branches at `java/ojbs-helper/src/OjbsScreen.java:1027-1049` and `java/ojbs-helper/src/OjbsScreen.java:2402-2410` [LOCAL] |
| G-04 | 2-column options + reset/search (46:64, `none`) [LOCAL] | Single-column rows; half-width rule and per-option search missing [LOCAL, register itself notes reset exists only as behaviour] | Options draw in one full-width column (`optScroll + r`, one row per option); per-option reset does exist (right-click / `resetOption`) but there is no option search and no 2-column layout [LOCAL] | `PARTIAL` | row loop `java/ojbs-helper/src/OjbsScreen.java:1008-1025`, reset `java/ojbs-helper/src/OjbsScreen.java:2413-2418` [LOCAL] |
| G-05 | Mod card grid + drag reorder `panelIndex` (46:60-61, `none`/`partial`) [LOCAL] | Single-column rows, no 115x112 cards; editor renumbers, no card drag [LOCAL] | Left rail is a single-column row list (20 px / compact 16 px rows); the only drag in the screen is slider dragging; `panelIndex` ordering exists only as +/-1 steppers in the external HUD editor, not as drag in `OjbsScreen` [LOCAL] | `PARTIAL` | `java/ojbs-helper/src/OjbsScreen.java:105-107`, `java/ojbs-helper/src/OjbsScreen.java:846-852`, `java/ojbs-helper/src/OjbsScreen.java:2407-2409`, steppers at `crates/ojbs-hud/src/editor.rs:768-773` [LOCAL] |
| G-06 | Persisted favourites as sort key (46:62, `none`) [LOCAL] | No `favorite` field, no pinning [LOCAL] | Sort modes are CUSTOM/LAST MODIFIED/ALPHABETICAL only and `compareMods` has no favourite branch; the sole "favorite" hit in `ojbs-core` is the Radio mod description text [LOCAL] | `STILL OPEN` | `java/ojbs-helper/src/OjbsScreen.java:161-165`, `java/ojbs-helper/src/OjbsScreen.java:2174-2190`, `crates/ojbs-core/src/modules.rs:536` [LOCAL] |
| G-07 | Category chips `all/new/hud/server/mechanic/dev` (46:63, `none`) [LOCAL] | No category chips; derive from category enum [LOCAL] | Chip UI exists but its four chips are All/Enabled/Disabled/Options (state filters, not categories); the core enum has only Hud/Gameplay/Misc and the category string is only displayed as detail-pane meta text [LOCAL] | `PARTIAL` | chips `java/ojbs-helper/src/OjbsScreen.java:2364-2372`, enum `crates/ojbs-core/src/modules.rs:30-34`, meta display `java/ojbs-helper/src/OjbsScreen.java:972` [LOCAL] |
| G-08 | HUD caching framebuffer (46:190, `none`) [LOCAL] | No FBO cache; redraw every frame [LOCAL] | `onFrame` calls `drawHud` unconditionally every frame and `drawHud` does the full GL state save, ortho setup and `drawHudContent` each call; no framebuffer/cache/dirty-skip path exists in `OjbsHelper.java` [LOCAL] | `STILL OPEN` | per-frame call `java/ojbs-helper/src/OjbsHelper.java:1212-1214`, full setup at `java/ojbs-helper/src/OjbsHelper.java:1343-1364` [LOCAL] |
| G-09 | Apollo mock server `ojbs-apollo-mock` (46:153, `none`) [LOCAL] | Planned crate, no implementation [LOCAL] | No such crate or binary in the tree; workspace members list nine crates without it, and the only mentions are the research-44 plan heading and register 46 itself [LOCAL] | `STILL OPEN` | `Cargo.toml:3-13`, plan heading `research/44-apollo-plugin-study.md:119` [LOCAL] |
| G-10 | Typed `apollo:json` decoders, every family (46:142, `partial`) [LOCAL] | One `decode_json_message`; real servers use the JSON path [LOCAL] | A tolerant JSON reader exists and feeds the same state machines, but `decode_json_message` handles only waypoint/beam/cooldown/notification/title/team; everything else returns `Unsupported`, and known fields are lossy (cooldown `icon`/`style` and notification `icon` forced `None`) [LOCAL] | `PARTIAL` | `crates/ojbs-agent/src/apollo_client.rs:291-298`, match arms `crates/ojbs-agent/src/apollo_client.rs:332-411`, `other => Unsupported` at `crates/ojbs-agent/src/apollo_client.rs:410`, applied at `crates/ojbs-agent/src/lib.rs:1282-1297` [LOCAL] |
| G-11 | Sticky Binary/JSON + REGISTER intersection (46:144-145, `none`/`partial`) [LOCAL] | Fixed channel list sent; no sticky format, no intersection reply [LOCAL] | Server REGISTER is parsed and used only as a handshake trigger (logged); our outgoing REGISTER is the fixed 3-channel payload built without computing any intersection, and outbound Apollo always sends on the binary channel - no last-inbound-channel state exists [LOCAL] | `PARTIAL` | fixed list `crates/ojbs-agent/src/apollo_client.rs:34-39`, parse/detect `crates/ojbs-agent/src/apollo_client.rs:577-595`, trigger-only use `crates/ojbs-agent/src/lib.rs:1312-1320`, fixed send `crates/ojbs-agent/src/lib.rs:1576-1601` [LOCAL] |
| G-12 | Emote playback animator (46:117, `none`) [LOCAL] | No `Playback {animation, started_at, duration, looping, priority}`; no start/loop/blend state [LOCAL] | Stateless sampling exists: `EmoteClip` is a static descriptor and `clip_time` wraps/clamps a raw time, plus a full Bezier solver; there is no started-at clock, priority, or one-deep blend state anywhere in the file [LOCAL] | `PARTIAL` | `crates/ojbs-render/src/emote_anim.rs:67-101`, Bezier solver `crates/ojbs-render/src/emote_anim.rs:115-158` [LOCAL] |

## Notes where evidence moved the register

- G-02's blocker changed: `MethodPatcher` now provides same-length/same-stack-effect replacement, invoke
  redirect, and frame-boundary insertion with re-verification, so "no method-body transform writer" no longer
  holds (`crates/ojbs-agent/src/transformer.rs:71-86`) [LOCAL]. The hook itself is still absent (G-02 evidence) [LOCAL].
- G-03 is worse than the row states: a colour-typed option does not merely lack a picker, it is silently coerced
  to boolean at load (`java/ojbs-helper/src/OjbsScreen.java:2224-2226`) [LOCAL].
- G-11 side-fact: handshake-once-per-join (register 46:146, `partial`) is implemented - the latch resets on
  `MC|Brand` and `swap(true)` gates re-entry (`crates/ojbs-agent/src/lib.rs:1540-1542`, `crates/ojbs-agent/src/lib.rs:1596-1599`) [LOCAL].
- G-10 side-fact: JSON payloads are applied to the same state machines as binary
  (`crates/ojbs-agent/src/lib.rs:1297`) [LOCAL], so the gap is family coverage and field loss, not wiring [INFERRED].

## Ranked five worth most [INFERRED ranking, dependency-weighted]

1. G-02 per-entity hook - unblocks hologram/marker/nametag/glow/limb/bone-anchor rows (46:28-33,42) [INFERRED];
   lands in `crates/ojbs-agent/src/lib.rs` (arming match at `crates/ojbs-agent/src/lib.rs:3105-3126`) [LOCAL].
2. G-01 Apollo codecs - every renderer row in 46:28-37 waits on a codec [INFERRED];
   lands in `crates/ojbs-core/src/apollo.rs` (dispatch enum at `crates/ojbs-core/src/apollo.rs:656-670`) [LOCAL],
   first slice as a new `crates/ojbs-core/src/apollo/hologram.rs` beside the existing family files [INFERRED].
3. G-03 HSV colour picker - also fixes the silent boolean coercion of colour options today [LOCAL, G-03];
   lands in `java/ojbs-helper/src/OjbsScreen.java` [LOCAL].
4. G-09 Apollo mock server - makes G-01, G-10 and G-11 testable without a live server [INFERRED];
   lands in a new `crates/ojbs-apollo-mock/src/main.rs`, registered in `Cargo.toml:3-13` [LOCAL absence today].
5. G-08 HUD caching - the only breakpoint-only performance row; no transformer work needed [INFERRED];
   lands in `java/ojbs-helper/src/OjbsHelper.java` (`drawHud`, `java/ojbs-helper/src/OjbsHelper.java:1287`) [LOCAL].

Not in the five: G-12 playback is close behind - sampler done, animator state missing (`crates/ojbs-render/src/emote_anim.rs:67-101`) [LOCAL];
G-04/G-05/G-06/G-07 are one screen (`java/ojbs-helper/src/OjbsScreen.java`) [LOCAL] and cheap together [INFERRED].
