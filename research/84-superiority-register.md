# 84 - Superiority register: where Lunar One is better than Lunar Client, with evidence

Date: 2026-12-18. Read-only audit; this is the only file created. Scope: the other half of the
parity work. `research/46` and `research/81` establish what Lunar has that we do not; this
document establishes what we have that Lunar does not, what is merely equal, and what is still
worse.

Inputs read for this pass: `research/46`, `50`, `53`, `54`, `56`, `57`, `58`, `60`, `61`, `62`,
`63`, `64`, `66`, `68`, `69`, `70`, `71`, `72`, `73`, `75`, `76`, `77`, `79`, `80`, `81`,
`crates/ojbs-core/src/modules.rs`, `crates/ojbs-core/src/mods_spec.rs`,
`crates/ojbs-core/src/apollo/*`, `crates/ojbs-agent`, `crates/ojbs-accounts`,
`crates/ojbs-hud`, `crates/ojbs-launch`, `java/ojbs-helper`, `docs/SCOPE.md` and
`tools/native-bench/RESULTS.md`.

Tags: **[LOCAL]** read directly from this repo or an artifact on this machine; **[INFERRED]**
reasoned from the artifact, not directly measured. All counts are [LOCAL] unless tagged otherwise.

Working-tree caveat: the tree moved while this audit read it. At one point `cargo test
--workspace --offline` passed every reported suite; later runs failed to compile `ojbs-agent`
tests while another worker edited `apollo_modules.rs` (`ApolloModules` missing fields, then
`uuid_key`/`insert_capped` unresolved). Counts here are pinned to the files as read; a moving
working tree is not a property of the design.

---

## 0. One-line verdict

We are not yet a better player product than Lunar Client. We are better at the substrate -
Rust core, test surface, declared module breadth, measured native-kernel headroom, account
breadth and native launcher architecture - and we are equal on the HUD look layer. On the
surface that players touch, Lunar still wins: 16 of its 102 modules draw on our side (15.7%),
0 are fully option-complete, and cosmetics, emotes, chat tabs, performance transformers and the
launcher services are behind.

---

## 1. Feature-by-feature table

Verdict is about **us versus Lunar**, not about the feature existing somewhere in the market.

| capability | Lunar has it? | we have it? | we are better? | evidence |
|---|---|---|---|---|
| HUD elements (drawing) | Yes - 30 HUD-category modules, 592 options | Partial - 23 implemented HUD rows, 70 HUD rows declared | **No** | 81 §2-3 (16/102 draw = 15.7%); 71 §1 (23 elements); 46 |
| HUD editor | Yes - drag, snap, handles, 50-step undo, 8-profile rail | Yes - in-game editor: 50-step undo, multi-select, 5/2 px snap, 8 profiles, 4 presets, plus external `ojbs-hud` editor | **Equal in-game; edge: second external editor** | `OjbsScreen.java` L233-244, L518-561, L4858; 12, 27, 35, 56 |
| HUD look layer (anchors, radius, alpha, chroma, shadow) | Yes - 10 anchors, PAD 2, radius 4.0, alpha floor 4, per-char chroma | Yes - same model ported | **No - equal** | 56 §0-1; 71 §1 |
| HUD caching / inner text caches | Yes - full-HUD FBO at 20 Hz, font display-list cache, measure cache | Partial - full-HUD FBO at 20 Hz, but no font/measure cache, per-character substring, 12 `glGet*` per frame | **No** | 70 R1-R2; 73 §0.3-0.4, §6 |
| Chat | Yes - chat tabs, popup, emoji, filters, history, buttons | Partial - plain chat lines; no tab strip, popup or emoji provider | **No** | 56 §2 (CHAT); 65; 46 UI rows |
| Mod menu | Yes - card grid, search, favourites, 2-column options, HSV picker, profile rail, per-option reset | Partial - tabbed row list, 3 sort modes, key capture, HUD editor, option snapshot; no card grid/HSV/favourites/rail | **No** | 42 §6; 46 UI rows; 58 §1.1 |
| Cosmetics | Yes - 5,866 catalogue entries, full renderer, locker, outfits, preview | Partial - catalogue parser, 266/266 textures decoded, partial GeckoLib posing, rigid in-world quads; no preview/equip/outfits | **No** | 46 cosmetics; 62; 54 §0 |
| Emotes | Yes - 182 emotes, skeletal clips, playback, prop attachment, wheel, sync | Partial - BOBJ parser, catalogue, clip index, wheel drawing; no playback or render hook | **No** | 54 §0; 62; 46 emotes |
| Sprays | Yes - local spray catalogue plus world placement | No | **No** | 08 §4.1; 46 |
| Waypoints | Yes - full model, groups, server-shared, Apollo, minimap, importers, manager UI | Partial - chat add, store, beam/box/label render; no manager/groups/import/minimap | **No** | 68; 46 menu/HUD rows |
| Apollo codecs | Yes - all 237 generated message/enum symbols in the jar | Yes in breadth - all 38 schema packages referenced, 167 message type constants, 40 Apollo source files, 27 fixture tests | **Comparable breadth; not more behaviour** | 53 §0; 63 §Module list; `crates/ojbs-core/src/apollo/*` [LOCAL] |
| Apollo module behaviour (apply + render) | Yes - ~239 symbols across 36 modules, most rendered | Partial - 11 decoded families at 46's snapshot; beam/border/cooldown/notification/title/team/staff/cosmetic/player applied; no per-entity 3D hook | **No** | 46 Apollo; 50; 53; 81 |
| Apollo `apollo:json` path | Yes - schema-driven `JsonFormat` registry | Partial - 17 JSON arms, 5 lossy at 53's snapshot | **No** | 53 §1.3, §7 |
| Team HUD / staff mod | Yes - team view, staff mod, markers | Partial - team names only; staff-mod state decoded; no rows/markers | **No** | 46 render/HUD; 81 |
| Tooling (mappings, transformers, decompiler) | Yes - `.kin` mappings, Ichor/Mixin pipeline, ASM-tree transforms | Partial - class graph done, constant-pool transformer, MCP mappings, Apollo fixtures, 8,457-line decompiler; no `.kin`, no ASM-tree IR, no method-body writer | **Mixed - open tooling yes, transformer maturity no** | 46 tooling; 60; `crates/ojbs-decomp` [LOCAL] |
| Performance (chunk/entity/tile culling, font cache) | Yes - 20 `PerformanceSettings`, chunk visibility, lazy chunks, entity/tile culling, HUD and font caches | Partial - HUD FBO only; no chunk/entity/tile culling transformers | **No** | 70 §0-1; 73; 76 §0 |
| Native acceleration | No - Java-only client | Yes in the bench - 7 kernels; transform 3.70x, mesh 1.25x, hash 1.20x, collision 1.05x, frustum 1.00x, light 0.72x, deflate 0.82x | **Yes in measured kernel headroom; not integrated** | `tools/native-bench/RESULTS.md` [LOCAL]; no crate depends on it [LOCAL] |
| Launcher | Yes - Electron: profiles, accounts, Mission Control logs, server tiles, deep links, updater, tray, signing | Partial - native Win32 shell, launch worker, progress, logs, accounts, profiles, servers; missing OAuth, single instance, signing, crash handler, tray, apply-on-exit updater | **Architecture yes (native, no Chromium); feature set no** | 04; 43; 46 launcher; `crates/ojbs-launch` (22,132 lines) [LOCAL] |
| Accounts | Yes - launcher-managed accounts, alt manager add-on, account WebSocket/authenticator | Partial - MSA/XBL/XSTS/Minecraft, SISU cookie chain, Lunar `accounts.json` import/upsert, JWT claims, skins, redaction, limits in one crate; no asset-server WS/authenticator/altmanager store | **Breadth and Lunar import yes; service integration no** | 66 §0; `crates/ojbs-accounts/src/*` (14,525 lines) [LOCAL] |
| Config / profiles | Yes - 8-profile rail, per-mod files, file locks, coalesced saves | Partial - per-module config, atomic save, 250 ms debounce, HUD profiles/presets, launcher profiles; no mod-menu profile rail | **No - behind on rail, close on save integrity** | 42 §6; 46 UI; `crates/ojbs-core/src/config.rs` [LOCAL] |
| Module count (declared) | 102 installed modules; 176 top-level in the 2.22.35 harvest | 121 registry rows (23 implemented + 98 inert); 99/102 Lunar ids matched | **Yes versus the 102 shipped catalog; no versus the 176 harvest; no on depth** | 57; 61; 81 §0 |
| Option types representable | 28 runtime kinds, 23 driver field types, 6 JSON shapes | 9 `OptionKind` variants (8 named + unknown passthrough); Java bridge accepts 5 (`boolean/int/float/enum/color`); 1,287/1,553 installed options reachable through the bridge, 1,553/1,553 in the model | **No** | 69 §0; 81 §4.1; `mods_spec.rs` L78-118 [LOCAL] |
| Closed-source-inspired features | n/a (they are the closed clients) | Spec only - Rise 181 modules, Vape 50+/56+, Augustus ~209; our top-15 are documented, not built | **No** | 79 §1, §4, §7 |
| OneClient-inspired features | n/a (OneClient is the peer) | Spec only - 11 HUD elements to add, 10 to hybridise, 12 rejected; 20 performance mods named; 30 extra modules specified | **No - not built** | 58 §1.2, §4; 71 §0 |
| Extra modules beyond both | n/a | Partial - 30 designed (58 §4); 7 implemented HUD ids without an exact Lunar twin (`watermark`, `direction`, `velocity`, `reach`, `staff_list`, `xp_bar`, `food_bar`) | **Partial** | 58 §4 (30 items); 81 §2.1 |
| Sound engine | Yes - wraps SoundHandler, MP3/WAV, Lunar sounds, settings | No | **No** | 75 |
| Shaders / post | Yes - 10 GUI shaders, cloak shaders, post chain | Partial - own Rust render path, no shader cloak or Lunar post chain | **No** | 72; 46 render |
| Low-latency mode | Yes - performance settings, FPS/vsync controls | Launcher already owns 8 low-latency properties (`ojbs.lowLatency`, `fpsCap`, `vsync`, `prerenderedFrames`, `exclusiveFullscreen`, `timerResolution`, `rawInput`, `gcPreset`); no game-side consumer | **Design yes; unshipped** | 80 §0.8 |
| Test surface | Closed source; no public test evidence | 1,337 `#[test]` attributes in `crates/` + `tools/`; `ojbs-core` alone runs 351 tests, all green | **Yes - verifiability** | `cargo test -p ojbs-core --offline modules` -> 14 passed, 337 filtered; full run observed; counts [LOCAL] |
| Core architecture | Closed Java client | Open Rust core plus a thin Java bridge: 117,589 Rust lines in 179 files / 10 crates, 17,079 Java lines | **Design yes [INFERRED]; no runtime benchmark** | line counts [LOCAL] |

---

## 2. Quantified scoreboard

| metric | Lunar Client | Lunar One | who leads | source |
|---|---:|---:|---|---|
| Modules, installed catalog | 102 | 121 registry rows | us on declared rows | 57, 81 |
| Modules, readable harvest | 176 | 121 registry rows | Lunar | 61, 81 |
| Installed module options | 1,553 | 25 registry option pairs | Lunar | 81 |
| Matched module ids | 102 | 99 matched (97.1%) | Lunar by 3 ids | 81 |
| Modules that draw | 102 | 16 of Lunar's 102 (15.7%); 23 of 121 rows (19.0%) | Lunar | 81 |
| Fully option-complete modules | 102 | 0 | Lunar | 81 |
| HUD elements implemented | 30 HUD-category modules / 592 options | 23 elements | Lunar | 81 §3; 71 |
| HUD rows declared | 30 | 70 (23 + 47) | us on breadth | 71 §1 |
| HUD editor undo depth | 50 | 50 | equal | 12, 56; `OjbsScreen` |
| Apollo schema packages | 38 (237 symbols) | 38 referenced | equal breadth | 53, 63 |
| Apollo message type constants | 237 symbols | 167 | Lunar | 53; tree [LOCAL] |
| Apollo fixture tests | n/a | 27 | - | `fixture_tests.rs` [LOCAL] |
| Option runtime kinds | 28 (23 driver types) | 9 `OptionKind` variants; 5 bridge types | Lunar | 69, 81 |
| Installed options reachable | 1,553 | 1,287 through bridge / 1,553 in model | Lunar on bridge | 81 §4.1 |
| Rust test attributes | closed | 1,337 | us | tree [LOCAL] |
| `ojbs-core` tests | closed | 351, all passing | us | `cargo test` [LOCAL] |
| Rust lines | closed (Java) | 117,589 in 179 files / 10 crates | - | tree [LOCAL] |
| Java lines | closed | 17,079 total; 16,570 in the 3 helper sources | - | tree [LOCAL] |
| Native kernels with measured win | 0 | 3 of 7 (transform 3.70x, mesh 1.25x, hash 1.20x) | us, in the bench | `native-bench/RESULTS.md` |
| Native kernels at parity / loss | - | 2 parity (collision 1.05x, frustum 1.00x), 2 loss (light 0.72x, deflate 0.82x) | - | same |
| OneClient bundle entries | 102 entries / 84 unique | - | - | 54, 58 |
| EvergreenHUD elements | 43 | - | - | 71 §0 |
| Extra modules specified beyond both | - | 30 | us on design breadth | 58 §4 |
| HUD merge spec | - | 11 add, 10 hybrid, 12 reject | us on design breadth | 71 §0 |

The two numbers that matter most: **15.7% of Lunar's drawing modules have a draw path on our
side**, and **1.6% of Lunar's options are declared** (25 pairs vs 1,553). Breadth of rows is
not depth of feature.

---

## 3. "Better" list, with concrete proof

Only defensible wins are here. Each names its proof and its caveat.

1. **Measured native-kernel headroom.** Seven kernels are verified against a Java 8 baseline
   before timing. `transform` is a clear win at 3.70x median (range 2.35x-5.50x), `mesh` 1.25x
   and `hash` 1.20x are modest wins; `collision` 1.05x and `frustum` 1.00x are parity; `light`
   0.72x and `deflate` 0.82x lose. JNI fixed cost is 24-32 ns, so crossover is transform 256
   points, mesh 1 section, hash 768 bytes. Lunar has no native kernel layer at all.
   *Caveat:* the kernels live in `tools/native-bench` and no game crate depends on them yet.

2. **Test surface.** 1,337 `#[test]` attributes across `crates/` and `tools/`; `ojbs-core` runs
   351 tests and all pass. The full workspace run observed during this audit passed every
   reported suite (at least 1,151 tests across the 30 suites visible in the tail) before a
   concurrent edit broke the `ojbs-agent` test build. Lunar is closed source with no public
   test evidence.

3. **Rust core scale.** 117,589 Rust lines across 179 files and 10 crates, against 17,079 Java
   lines. The protocol, config, HUD canvas, agent, decompiler, launcher and account logic are
   Rust; Java is the in-game bridge. This is an architectural advantage (memory safety, no GC
   in the core), not a measured FPS claim. [INFERRED for performance; line counts LOCAL]

4. **Declared module breadth.** 121 registry rows against Lunar's 102 installed modules, with
   99 of 102 Lunar ids matched (97.1%) and 7 implemented HUD rows that have no exact Lunar twin.
   *Caveat:* the Reversal harvest has 176 top-level ids, so we are the middle of the three.

5. **Account breadth and Lunar import.** One crate covers Microsoft OAuth -> Xbox Live -> XSTS ->
   Minecraft login, the SISU cookie chain, Lunar `accounts.json` import/upsert, JWT claims,
   skins, redaction and size limits (14,525 lines). Lunar splits this across launcher, core
   `AccountManager` and a separate 25 KB alt-manager add-on (66 §0). Importing Lunar accounts is
   a concrete capability Lunar does not have in the other direction.

6. **Native launcher architecture.** The launcher is a Win32 GUI over a 22,132-line Rust
   pipeline (version manifest, assets, JRE discovery, natives, launch, profiles, accounts,
   servers, deeplink, updater, packaging). Lunar ships an Electron app. [INFERRED] lower
   footprint and no Chromium runtime; no measurement was taken.

7. **Apollo codec breadth in pure Rust.** All 38 Apollo schema packages are referenced by the
   codec set, with 167 message type constants and 27 fixture tests. Lunar generates Java
   protobuf classes from the same schemas. Ours needs no protobuf runtime and bounds every
   decode by hand. *Caveat:* message-level completeness (237 symbols) is not proven.

8. **HUD editor surface.** The in-game editor has 50-step undo, Ctrl multi-select (cap 64),
   5 px centre / 2 px edge snapping, right-click reset, per-element hide, 8 profiles and 4
   presets. The separate `ojbs-hud` overlay editor remains available as a second surface.
   Lunar's editor is in-game only (12, 27, 35, 56).

9. **Low-latency profile contract.** The launcher already exposes eight named system properties
   for vsync, FPS cap, prerendered frames, exclusive fullscreen, timer resolution, raw input and
   GC preset (80 §0.8). No game-side consumer exists yet, so this is a design win only.

10. **Extra module designs beyond both peers.** 30 modules are specified with options and work
    type (58 §4); the OneClient HUD merge adds 11 elements and hybridises 10 more (71 §0).
    Seven HUD ids without an exact Lunar twin are implemented today (81 §2.1). This is breadth
    of design, not breadth of shipped behaviour.

---

## 4. "Not better yet" - honest gaps and fix priority

Priority is parity value per unit of work, not the parent ticket's order.

| # | gap | Lunar has | we have | priority | first concrete step |
|---|---|---|---|---|---|
| 1 | Numeric options are dropped by the Java bridge | 266 numeric options fully typed | `sanitizeOptionSpec` maps `number` to boolean; 266 options unusable | **P0** | pass `number` through, or map to int/float by `java_type` (81 §4.1) |
| 2 | Only 16 of Lunar's 102 modules draw | all 102 | 16 draw, 83 row-only, 3 missing | **P0** | the 11 helper-draw modules in 81 §5 (`overlay-mod`, `attack-indicator`, `view-angles`, ...) |
| 3 | No per-entity 3D render hook | entity hook drives nametag/hologram/marker/limb/glow/cosmetics | no per-entity hook; billboard/outline/mask passes absent | **P0** | arm a breakpoint on `biu.a(pk,DDDFFZ)Z`, draw one test box (46, 50) |
| 4 | HUD inner caches missing | font display-list, measure cache, dirty-owner tracking | FBO only; per-character substring, width re-measure, 12 `glGet*` | **P0** | width cache + per-element version cache + solid batch (73 §6) |
| 5 | Cosmetics/emotes are parsers, not features | renderer, playback, locker, preview, outfits, sync | catalogue and parsing only | **P1** | wire parsed GeckoLib quads into the in-world pass; build the emote `Playback` animator |
| 6 | Chat, mod menu, main menu, pause menu trail | full chat UI, card-grid menu, profile rail, main/pause screens | plain chat; row list; no main/pause menu | **P1** | chat tab strip; card grid + HSV picker; pause-menu injection |
| 7 | Launcher services trail | OAuth, single instance, signing, crash dump, updater, tray, server tiles | native shell and launch pipeline only | **P1** | single-instance mutex + `WM_COPYDATA`; OAuth loopback; crash handler |
| 8 | Performance transformers absent | chunk/entity/tile culling, lazy chunks, font cache | HUD FBO only | **P1** | HUD caches first, then entity distance culling (46 performance) |
| 9 | Apollo behaviour is codec-heavy | all modules applied and rendered | codecs broad; renderers narrow; JSON path lossy | **P1** | typed `apollo:json` decoders; serverbound roundtrips; mock server |
| 10 | Waypoint manager and team HUD | full manager, groups, minimap, Apollo, team rows | chat add + world render + names-only team | **P2** | waypoint manager screen; team HUD rows + markers (58 §2) |
| 11 | Sound engine and shaders | full sound wrapper and shader/post chain | none / partial render path | **P2** | decide sound engine scope after cosmetics; shader cloak last |
| 12 | Native kernels are not integrated | n/a (Lunar has none) | bench-only | **P2** | integrate only transform/mesh/hash; keep light and deflate in Java (RESULTS) |
| 13 | OneClient and closed-client extras | n/a | specs only | **P3** | HUD-only batch first (58 §4 items 1-6, 18, 28); GUI search/themes after |

The three P0 items are the whole argument in miniature: we have the rows, the model and the
codecs, but the option bridge, the draw depth and the entity hook are what turn them into
features a player can see.

---

## 5. Net verdict

Lunar One is **like Lunar Client in shape and better than it in substrate, not in surface**.
The HUD look layer is a genuine port - 10 anchors, 2 px padding, radius 4, alpha floor 4,
per-character chroma, 50-step editor undo - and the registry declares more modules (121 rows)
than Lunar's shipped catalog (102). The substrate is stronger: a 117,589-line Rust core against
17,079 lines of Java, 1,337 test attributes with `ojbs-core` at 351 green, the only measured
native-kernel headroom in the comparison (transform 3.70x, mesh 1.25x, hash 1.20x), one account
crate that also imports Lunar's own account file, and a native launcher instead of Electron.

But a player does not see substrate. They see that 16 of Lunar's 102 modules draw, that 0 are
option-complete, that only 25 option pairs exist against 1,553, that cosmetics and emotes parse
but do not play, that chat has no tabs, that the mod menu is a row list, and that chunk/entity
culling and the launcher's account/update/tray services are still missing. Lunar wins the
surface today; we win the foundation and the testability. The exact crossover point is the P0
list: option-number bridge, 11 helper-draw modules, the per-entity hook and HUD inner caches.
Clear those and the comparison becomes real rather than architectural.

---

## 6. Machine-readable summary

```json
{
  "doc": "84-superiority-register",
  "date": "2026-12-18",
  "verdict": "substrate-better-surface-behind",
  "modules": {
    "registry_rows": 121,
    "implemented": 23,
    "inert": 98,
    "lunar_installed": 102,
    "lunar_reversal": 176,
    "matched_lunar_ids": 99,
    "name_coverage_pct": 97.1,
    "drawing_lunar_modules": 16,
    "draw_pct_of_lunar": 15.7,
    "drawing_registry_rows_pct": 19.0,
    "fully_option_complete": 0,
    "registry_option_pairs": 25,
    "lunar_installed_options": 1553,
    "lunar_reversal_options": 1484
  },
  "hud": {
    "implemented_elements": 23,
    "declared_hud_rows": 70,
    "lunar_hud_category_modules": 30,
    "lunar_hud_options": 592,
    "editor_undo": 50,
    "editor_multi_select_cap": 64,
    "editor_snap_center_px": 5,
    "editor_snap_edge_px": 2,
    "editor_profile_cap": 8,
    "editor_presets": 4
  },
  "apollo": {
    "schema_packages": 38,
    "lunar_generated_symbols": 237,
    "our_type_constants": 167,
    "our_apollo_source_files": 40,
    "fixture_tests": 27
  },
  "options": {
    "rust_option_kinds": 9,
    "java_bridge_types": 5,
    "lunar_runtime_kinds": 28,
    "lunar_driver_field_types": 23,
    "installed_reachable_bridge": 1287,
    "installed_reachable_model": 1553
  },
  "tests": {
    "rust_test_attributes": 1337,
    "ojbs_core_tests": 351,
    "ojbs_core_passed": 351,
    "workspace_full_run_observed": ">=1151 passed across 30 reported suites in the visible tail; tree later failed to compile ojbs-agent tests during concurrent edits"
  },
  "code": {
    "rust_lines": 117589,
    "rust_files": 179,
    "rust_crates": 10,
    "java_lines": 17079,
    "java_helper_main_lines": 16570,
    "rust_to_java_line_ratio": 6.9
  },
  "native": {
    "kernels": 7,
    "measured_wins": 3,
    "measured_parity": 2,
    "measured_losses": 2,
    "transform_speedup_median": 3.7,
    "transform_speedup_range": "2.35-5.50",
    "mesh_speedup_median": 1.25,
    "hash_speedup_median": 1.2,
    "collision_speedup_median": 1.05,
    "frustum_speedup_median": 1.0,
    "light_speedup_median": 0.72,
    "deflate_speedup_median": 0.82,
    "jni_fixed_cost_ns": "24-32",
    "integrated_into_client": false
  },
  "peer_context": {
    "oneclient_bundle_entries": 102,
    "oneclient_unique_entries": 84,
    "evergreenhud_elements": 43,
    "closed_client_module_range": "Rise 181, Vape 50+/56+, Augustus ~209",
    "extra_modules_specified": 30,
    "hud_merge_add": 11,
    "hud_merge_hybrid": 10,
    "hud_merge_reject": 12
  },
  "better": [
    "measured native kernel headroom (transform 3.70x, mesh 1.25x, hash 1.20x)",
    "test surface (1337 test attributes, ojbs-core 351 green)",
    "Rust core scale and memory safety (117589 Rust lines, 10 crates)",
    "declared module breadth (121 rows vs 102 installed)",
    "account breadth plus Lunar accounts.json import",
    "native Win32 launcher architecture over a 22132-line Rust pipeline",
    "Apollo codec breadth in pure Rust (all 38 packages, 167 type constants)",
    "HUD editor surface (in-game 50-undo/multi-select/snap plus external editor)",
    "low-latency profile property contract in the launcher (unshipped)",
    "30 extra module designs beyond both peers"
  ],
  "not_better": [
    "P0 numeric option bridge (266 options dropped to boolean)",
    "P0 draw depth (16/102 Lunar modules, 0 option-complete)",
    "P0 per-entity 3D render hook missing",
    "P0 HUD inner caches and font display-list cache",
    "P1 cosmetics and emote playback/render",
    "P1 chat tabs, card-grid mod menu, main/pause menu",
    "P1 launcher OAuth, single instance, signing, crash dump, updater, tray",
    "P1 performance transformers (chunk/entity/tile culling)",
    "P1 Apollo JSON typed decoders and serverbound roundtrips",
    "P2 waypoint manager, team HUD, sound engine, shaders",
    "P2 native kernel integration (only where measured to win)",
    "P3 OneClient-inspired HUD extras and closed-client-inspired GUI features"
  ]
}
```
