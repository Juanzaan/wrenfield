---
name: lunar-runtime-hud
description: Run Lunar Client's real HUD classes inside our 1.8.9 client on Java 17 - Boot.lunarHudFrame, the parent-delegating loader, the bridge event/context/mouse, overlay ortho, the -Dojbs.lunarHud toggle and the failure-counter fallback. Use when wiring, debugging or verifying the real Lunar HUD path, or deciding what still needs a live Java 17 run.
---

# Lunar runtime HUD (real Lunar HUD in-game)

Our HUD is a port; Lunar's is the reference. `research/116` proved Lunar's own HUD
element render path runs offscreen through the menu bridge (`research/96`), and
`docs/plan/HUD-1TO1-PLAN.md` makes running the real HUD Phase 1. `Boot.lunarHudFrame` is
the in-game integration: Lunar's element objects are built over the live platform
and Lunar's own registry handler draws them after our 2D HUD pass. The seeding
ladder behind that path is in the `lunar-hud-bridge` skill.

Code: `java/ojbs-helper/src/ojbs/ingame/Boot.java`, section
`// ---- Lunar HUD (research/116)` (the `LUNAR_HUD_*` constants, `lunarHudFrame`,
`initLunarHud`, `buildLunarHudEvent`, `lunarGuiSize`, `lunarHudPushGuiOrtho`,
`lunarKeystrokesGuard`). Built by `java\ojbs-helper\build.ps1`
(`javac --release 8`, every class asserted major 52).

## The 1:1 plan (`docs/plan/HUD-1TO1-PLAN.md`)

1. **Get the real HUD running** (this path): drive Lunar's own renderer offscreen with the
   menu bridge (`research/116`), integrate it in-game on Java 17 through Boot's
   parent-delegating loader, keep our HUD as the Java 8 fallback, and port the exact source in
   parallel.
2. **Verify every function**: every element visible, every option changing the right thing,
   every format/rounding/colour and every condition (in-world, screen open, dimension,
   server). Evidence per element is a Lunar-vs-ours screenshot crop or a claims-ledger
   constant check - never "looks close".
3. **Port verified classes to Rust** (`ojbs-render`/`ojbs-hud`/`ojbs-core`) with tests pinning
   the constants and formats. Keep the Java path until the Rust port passes the same fixtures
   and the live test passes with Rust in charge. Unrecoverable values stay FILL/INERT.

Ours-only elements default OFF; the out-of-box HUD is exactly Lunar's.

Latest evidence (2026-12-20): 10 real Lunar element bodies draw in-game from Lunar's own
registry, the real mod menu opens, WebOSR routes render with zero console errors, and the
Rust rasterizer covers 55 elements with per-element golden hashes
(`ELEMENT_GOLDEN` in `crates/ojbs-render/tests/hud_raster.rs`). Settings persistence landed
(`0bbc5f4`): per-element settings are a versioned, bounded JSON document seeded from Lunar's
defaults, saved atomically with a backup and debounced editor writes; `--settings` names the
file (170 tests). `a12cbdf` brought the helper to 73 elements with the parity harness green.
Still open: per-element pixel attribution, the remaining Lunar elements,
and the Rust port.

## Where our HUD stands (`research/82`, `84`; `java/ojbs-helper/src/OjbsHelper.java:360-434`)

`HUD_ELEMENT_COUNT` is **73** after `a12cbdf` (media-player 71, toggle-sprint 72).
The second parity pass (`d968036`) counted 70 ids: 27 DRAW, 25 PARTIAL, 0 MISSING,
17 OURS (+1 alias) against a 52-row Lunar inventory. The live split is the
mapping-table comment beside the count - re-read it, never quote it from here.
DRAW is content only - a row's editor/option surface can still be PARTIAL, which
is the matrix's "none reaches FULL". Treat the real Lunar HUD as the oracle,
never our port.

Two vocabularies, both in the mapping table comment:

- Inventory table: DRAW / PARTIAL / MISSING / OURS.
- Source map: **EXACT** (format/geometry ported from the named source method), **INERT**
  (source behaviour known but its data is not reachable from the helper - the draw path
  exists, the value stays at Lunar's default/zero, and the exact helper getter still needed
  is named), **OURS** (no Lunar counterpart; default DISABLED).

Never upgrade an INERT row by inventing a plausible value; name the getter instead. New rows
go in both tables with the Lunar source method and our draw function.

## Newest element pair (`a12cbdf`, `research/125` §9)

- `media-player` (71), Lunar `MEDIA_PLAYER` (`slpyrramhaxoby` -> `zbfrgyckrmghzw`), anchored
  topLeft. The media session is not reachable from the helper, so the row is fed through
  `setHudMedia(title, artist, duration, progress)` into the element's option slots; a null or
  empty title clears it and hides the element, and the idle string is `Nothing playing`.
  Progress colour default `0xFF00D465`, track `0x24FFFFFF`.
- `toggle-sprint` (72), Lunar `ToggleSneakHud` (`erlpxjrnmblzdp`), anchored topRight. It ships
  **enabled** because Lunar's own element does (`super(true)`) - do not "fix" that to off.
  Sprint/sneak state comes from `GameSettings#keyBindSprint` / `#keyBindSneak` (`avh#ae` / `#ad`).
- Tab-list row icon: `Tab#hpejqecewdwynp` (showLunarIconsOnRight) draws a 4x7 pixel glyph in
  `#FF5555` at each row's right edge, beside the ping text.
- Any element change is a harness change: rebuild the helper classes
  (`java\ojbs-helper\build.ps1`), regenerate the parity dumps, and run
  `cargo test -p ojbs-render --test hud_parity --offline`. "Harness OK" means it passed;
  floors only go up, never down.

Changelog-ranked gaps (`research/149`, the 2023-2026 archive cross-checked with 81/82/84):
skyblock (600 mentions, ROW-ONLY), rewind (320, no recorder), chat (106, PARTIAL overlay
only), waypoints (52, ROW-ONLY), nametag (31, HUD MISSING), minimap (30), inventory-mod (26),
bossbar (26), waila (20), nick-hider (32, ROW-ONLY), crosshair (18). SkyBlock and Rewind
aggregate many sub-features, so per-module gaps matter more than the raw family rank.
2.23.42 (latest) added exactly two options - Cobweb Outline and Hide Spawner Mobs - both
docs-only in our 2.23.41 artifacts.

## Rust-vs-Java parity harness (`cce818a`)

`crates/ojbs-render/tests/hud_parity.rs` compares our Rust HUD against the real
1.8.9 helper's recorded draw ops, per element. The Java side is the headless
harness in `java/ojbs-helper/harness`; its JSON dumps are the fixtures under
`crates/ojbs-render/tests/data/hud_parity/` (`guiScale0_fontHeight9.json`,
`guiScale2_fontHeight9.json`, `guiScale3_fontHeight9.json`).

- Regenerate fixtures (repo root, helper classes built first by
  `java\ojbs-helper\build.ps1`):
  `powershell -ExecutionPolicy Bypass -File harness/run-harness.ps1 --dump crates/ojbs-render/tests/data/hud_parity`
  (run from `java/ojbs-helper`; the harness needs JDK 21, the 1.8.9 jar, lwjgl
  2.9.4 and guava 17, strips `META-INF` from the client/lwjgl jars for
  signing/sealing, and puts the stub dir first on the classpath).
- Run: `cargo test -p ojbs-render --test hud_parity --offline`. With no
  fixtures it prints `SKIP hud_parity` and returns.
- Screen is fixed at **854x480** (the Java harness display size). The Rust side
  uses `HudLayoutConfig::new(1.0, 1.0, w, h)` and sets `conf.scale` to the
  Java element scale (`option/guiScale`), so both land in the same space.
- Compared elements today: `coordinates`, `direction`, `saturation`,
  `scoreboard`, `bossbar` (`map_kind`). Unknown ids are ignored.
- Java scenario state: coords `(0.5, 100.0, 0.5)`, yaw `117.5`, saturation
  `20`, scoreboard title `Lunar Client`, bossbar `Boss` at `1.0` white.
  Config comes from `research/data/lunar-hud-defaults.json`.
- What counts as a match, per element: rect rounded to 0.5 px; text ops in
  order with position rounded to 0.5 px, exact ARGB, exact string, exact
  shadow; pixel frame equal to the FNV-1a hash of the replayed Java op stream
  (text is re-drawn with the Rust font so glyph differences are held constant
  and only layout/painter geometry is compared).
- Floors are committed and only fail on regression: `EXPECTED_MATCHED_OPS = 3`,
  `EXPECTED_MATCHED_RECTS = 3`. Raise them when a parity fix lands; never lower.
- Mismatches print as `scenario[element]: rect=… pixels=… matched=…/…` with
  causes (`text`, `pos`, `argb`, `shadow`, `count`, or "pixel frame differs …
  (geometry/fill)"), so one element's remaining gap is attributable without a
  screenshot.

### Text metrics parity (`research/auto-intel-20261220-2155-font-metrics-parity.md`)

- ASCII advance is 1.8.9's hand-measured bitmap table from `ascii.png` ink columns
  (`f = 8.0F / (textureWidth / 16)`, `charWidth = (int)(0.5 + lastInkColumnPlus1 * f) + 1`),
  space fixed at 4 - **never** TTF `hmtx` advances. We ship the same 95-entry table
  (`font.rs` `ASCII_WIDTHS`, `RecordingFont.java`); the TTF supplies ink only.
- `getCharWidth`: `§` = -1, space = 4, ASCII via `charWidth`, everything else
  from `glyph_sizes.bin` as `(k - j) / 2 + 1` integer division - a half-pixel
  advance for odd spans. Our `FontMetrics` hard-codes 9 for all unicode and
  never produces fractions; only visible when drawing unicode.
- Vanilla truncates per glyph (`posX += (int)f`), draws each cell
  `advance - 0.01` wide and 7.99 high, shadows at +1,+1 with
  `(colour & 0xFCFCFC) >> 2` (alpha kept), and gives unicode shadows an extra
  -0.5 so they land at +0.5,+0.5. Bold = second pass at +1 (default) or +0.5
  (unicode); colour codes keep bold, only `§r` clears it.
- `FONT_HEIGHT` is a mutable public field - mods change it; read it, never
  assume 9 for pitch/underline/strike rows.
- `ScaledResolution`: guiScale 0 means auto, bounded by
  `display/(scale+1) >= 320x240`; unicode font with odd scale > 1 drops one
  scale. At the harness size **854x480 every fixture collapses to scale 2**
  (284 < 320 clamps 3) - a 1280x720 fixture set is needed to actually exercise
  guiScale 3 and the unicode odd-decrement.

## Content model (Rust side)

`crates/ojbs-core/src/hud_content/` owns what an element prints - `TextLine`, `Bar`,
`Icon`, `Rows`, `HudContent` - plus the typed `HudData` inputs and the formatter
(commit `09e3426`). It covers 20 elements: 16 Recovered, 2 Partial (`keystrokes`,
`teamview`), 2 Unreachable (`chat`, `fov`). A formatter returns `None` when its data is
absent or its body was not recovered; it never substitutes a plausible value - the same
rule as INERT. `SPECS` in `hud_content/spec.rs` names the Lunar source class per element.
Tests: `cargo test -p ojbs-core hud_content --offline`.

HUD textures (`research/129`): elements draw from ~40 named textures; `lunar:icons/icons.png`
is the only true atlas and its UV space is 256x256 logical even though the file is 512x512.
The helper already ships vanilla's `icons.png` byte-identical, so real bossbar, attack,
armour and food sprites need no new asset.

## The six P0s from the HUD visual diff (`research/115`)

These are why our HUD still does not read as Lunar; fix them before any polish:

1. **Half size.** `hudGetScale` divides by the Minecraft GUI scale while drawing in a raw
   framebuffer ortho. Lunar draws inside the scaled overlay and divides by its HUD-scale
   option (default 2): `s = element scale * gui / 2.0` (and `gui / 2.0` on the MC-scale branch).
   Do not change the anchor math - the origin is already raw px.
2. **23 elements on by default.** Lunar ships a sparse set; seed a per-id default table
   (FPS/CPS/PING/COORDINATES/SCOREBOARD/DIRECTION/COOLDOWNS/BOSSBAR on; watermark, staff list,
   xp/food bars, extra counters off) in both the helper and `modules.rs`.
3. **Invented anchors.** Use Lunar's real anchors: FPS/CPS/PING top-left, armor bottom-right,
   scoreboard middle-right, potion effects middle-left, direction/potion/day counters
   top-center. The overlay's own Lunar importer prints the mapping.
4. **Watermark.** Lunar has no watermark element; disable or make it opt-in.
5. **Panel 8 px small.** When the background is on, Lunar adds 8 to width and height
   (`TypedHudRenderer.java:406-414`); keep the 4 px text inset.
6. **Alignment and fixed boxes.** Default CENTER, sizes FPS/CPS/PING 56x18, reach 65x18,
   day 46x18, potion counter 56x18; honour explicit background width/height options.
   Brackets default true and apply whenever the background is off, not just to ping.

## GL parity constants (`research/intel-future-gl-rendering`)

1.8.9 asks for **no GL version**, no multisampling, no sRGB, depth 24, no stencil; on a modern
driver it lands in a compatibility profile and only uses 2.1-era calls. Any helper context or
draw must stay compatibility, never core. The vanilla main FBO is `GL_RGBA8` with `GL_NEAREST`
and legacy `GL_CLAMP`, depth `GL_DEPTH_COMPONENT24`, no stencil; present is a textured quad that
does **not** write alpha to the window. GUI coordinates are logical pixels at an integer scale
factor - fractional scaling changes every glyph edge. Texture uploads are `GL_RGBA` / `GL_BGRA` /
`GL_UNSIGNED_INT_8_8_8_8_REV`, and mipmaps are generated in software (sRGB-ish `^2.2` averaging),
so never turn on driver mip generation for parity. Restore all touched GL state after an
overlay; that is the top real bug source.

## Crash classifier (helper, `research/111`)

`Boot.logCrashSignature(site, t)` prints one line per distinct signature, capped at 32:
deepest cause (depth <= 4), class + 160-char message + top frame + family. Families:
`memory` (OutOfMemoryError), `native-link` (UnsatisfiedLinkError), `static-init`
(ExceptionInInitializerError), `missing-class` (NoClassDefFoundError/ClassNotFoundException),
`linkage-shape` (NoSuchMethodError/AbstractMethodError), `linkage` (other LinkageError),
`cast`, `gl` (message contains opengl/gl_invalid/1281/1282/1285), `npe`, `other`. Log-only:
never let the classifier change behaviour. Full signatures are in `research/111`.

## Enable and toggle

- `-Dojbs.lunarHud=on|off` wins (`on`/`true`/`1`/`yes`, `off`/`false`/`0`/`no`).
- Otherwise it is on only when Java is 17+ **and** Lunar jars are on `java.class.path`
  (`lunar.jar`, `lunar-lang.jar`, `genesis-*`, `common-*`, `legacy-*`,
  `lunar-platform-mappings-*`). The default 1.8.9 lane is Java 8, so there it is off.
- Pass it through the launcher: `--jvm-arg -Dojbs.lunarHud=off`. The off reason is
  logged once: `[ojbs-helper] Lunar HUD off (ojbs.lunarHud=..., java=...)`.
- `tools\live-test.ps1` has no extra-JVM-arg parameter today; use a manual launch (or
  `-DryRun` to read the resolved command) when the toggle matters.

## Loader

`lunarLoader()` returns `new URLClassLoader(lunarJarUrls(), Boot.class.getClassLoader())`.
It is **parent-first**: the game's own loader already holds Lunar's classes, so the
URLs are only a second source for the same names. Never put Lunar classes on the
helper's `Boot$ByteLoader` child loader - vanilla/Lunar classes cannot see it.

`Framework` (`vcpaphjctnfutn`) declares the module-level trait slots (research/135):
`hud_renderer, staff_mod, ichor_keybind, intercept, children, enabled, load_state, index,
panel, page, events, details, options, display, child, label, support, dynamic, restriction,
toggle_keybind`. Resolve by the constant, never by id - ids are per-build declaration order.

## Per-frame sequence

`Boot.onFrame` runs `OjbsHelper.onFrame`, `lunarInputTick`, `logMenuState`, then
`lunarHudFrame(minecraft)`. Each frame `lunarHudFrame` skips if:

- a screen is open (`currentScreenField` non-null) - the vanilla GUI pass owns it;
- F1 hide-GUI is set (`Minecraft.t` -> `GameSettings.aA`);
- the world is not loaded (`bridge$getWorld` on the MC bridge returns null);
- a previous init failed and the failure counter reached 3.

Then it gets the GUI-space size, builds the event, pushes the overlay ortho, invokes
Lunar's handler, pops the ortho, resets the failure counter and runs the keystrokes
guard.

## The event objects

| Piece | How Boot builds it |
|---|---|
| handler | `fffhzjqphggrtu.kgbmejgwxxfzyq(Object)` - invoked directly, not through the event bus, so a throwing element reaches the failure counter; it is the same handler the bus dispatches to |
| event | `getssrglmerver(poviz, ctx, mouse)` - constructor found by parameter compatibility |
| poviz | `povizmdrmipxwd.vyttibbnekrmnq(float partialTick)` when present, else the legacy `mmsgztdcwgslzo(float)` constructor |
| ctx | `ozjbauwgdiyvzb(live jaulzgjknckmal renderer)` when the renderer resolves, else `xtdubqtyfagkfe(poviz)` |
| mouse | `hwlvbzukbwyzzc$jwrfjzbrxnwvrj(double, double)` in GUI units: `x = Mouse.getX()*w/displayW`, `y = h - Mouse.getY()*h/displayH - 1` |
| partial tick | `bridge$getGamePartialTick()`, else `bridge$getTimer().bridge$partialTick()`, else 0 |

The live renderer is resolved from the platform handle
(`fahpcbegjwhcpj.dcimwkxwvahmke()`), trying `awdmkmviinpjpl`, `qhscbplsfphnft`, then any
no-arg accessor whose return type is the renderer interface.

GUI size comes from Lunar's scaled resolution
(`dvrqlycmoiurbq.jilskpldzgnnuu()` -> `qpasbndpcabich.dnilcivniimlsq()` /
`akiorblhdyrcty()`), else `display / guiScale`, else display size.

## Overlay GL state

`lunarHudPushGuiOrtho` reproduces Minecraft's overlay ortho (`bfk.j()`):
`glOrtho(0, w, h, 0, 1000, 3000)`, modelview translated `-2000` on Z, depth/lighting/
alpha-test/cull/scissor disabled, blend `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`, colour white.
`lunarHudPopGuiOrtho` restores both matrices and the blend state. Lunar elements
expect that space; drawing them into a raw framebuffer ortho is the `research/115`
P0 scale bug in another form.

## Failure counter and fallback

`MAX_LUNAR_HUD_FAILURES = 3`. Every throwable increments the counter; a successful
frame resets it to 0. The first failure logs
`[ojbs-helper] Boot lunar HUD failed, falling back to the ojbs HUD after 3 errors: ...`;
at 3 it logs `[ojbs-helper] Lunar HUD disabled after 3 consecutive failures; the ojbs HUD stays`
and stops trying for the session. `initLunarHud` is retried on later frames until then,
because the platform may not be ready on the first one. Never remove the counter: a
per-release class rename must degrade to our HUD, not crash the frame.

## Keystrokes guard (`research/116` ladder #6)

The KEYSTROKES element's width/height come from its key-renderer manager and editor
bounds. Boot resolves the mod from Lunar's registry
(`rcbefujmxdxvps.rinmafwnklutqs(ymcojylhbgyccw.class)`, `getId() == "KEYSTROKES"`,
iteration capped at 5,000), the element via `eabkrsiqksurjn(vcpaphjctnfutn.lkslfrrzcsmmci)`,
and the manager field `ptohyquxmhrttz`. If width/height are non-positive it retries
the manager `init()` (max 3 attempts), then forces `tpbylmlnywwnpg(54, 72)`
(18x3, 18x4) only when the manager still has no keys.

## Java 8 safety

Everything is reflective and uses no Java 9+ API: the file compiles with
`javac --release 8` and the helper still loads on the Java 8 game lane where Lunar's
jars are absent. `Class.forName` failures are caught; a missing Lunar class means
"feature off", never a `NoClassDefFoundError` at Boot load. Keep it that way - do not
import a Lunar or Java 17 type into the source.

## HUD performance references (`research/auto-intel-20261219-2018-189-performance-native`)

- **HUD cache v2** (Polydium 1.4.46, PolyPatcher HUD Caching): cache only HUD-occupied regions,
  keep a rolling measurement and self-disable when the cache is slower than redrawing, never
  cache transparent "glass" elements that must show the world, and invalidate the FPS counter on
  value change. This is the one performance win reachable without a transformer.
- **Font cache** (PolyPatcher Optimized Font Renderer / Cache Font Data, Argentum): per-string
  display lists plus a width/measure cache keyed by (text, scale). Attacks the per-character
  substring and re-measure cost.
- **Entity distance/occlusion culling**: PolyPatcher ships interval-based culling with
  per-category render distances; cache cull boxes per entity.
- Vendor FPS claims (Polydium 40%, Argentum 2-5x, legacy-lwjgl3 +20) have no published rig or
  method - treat them as claims, not measurements.

Exact current counts (`research/auto-intel-20261220-1934-renderer-gl-state-churn.md` §5 `[LOCAL]`):

- Helper text caches: display-list cache **512 entries / 4 MiB**, 200-tick TTL, 50-tick trim,
  plus a width cache (`OjbsHelper.java:594-608`); HUD FBO throttle **50 ms** (line 241).
- Rust raster cache: **64 entries / 2 MiB** (`DEFAULT_MAX_ENTRIES` / `DEFAULT_MAX_BYTES` in
  `crates/ojbs-hud/src/hud_cache.rs`), keyed by content and style revisions.
- Still missing: the geometry batcher. **31 immediate-mode `glBegin`/`glEnd` blocks**
  (`OjbsWorld` 18, `OjbsHelper` 11, `Hooks` 2), exactly **one** `glNewList`/`glCallList` pair,
  **33** `glGet*` occurrences. Each filled rect is its own begin/end pair.
- `research/84`'s HUD row claiming "no font/measure cache" is stale - the caches above exist.
  The culling-transformer gap in `46`/`84`/`86` is still real.
- PolyPatcher ships Optimized Font Renderer and Cache Font Data default-on, independent
  external confirmation that the font display-list + measure cache is the right direction.

## What still needs a live Java 17 run

Read `research/116` §7-8 and `research/115` first. Unverified in-game:

- which platform accessor is actually the live 2D renderer (the source comment marks
  it `[INFERRED]`);
- whether the `ozjbauwgdiyvzb(renderer)` context works or the legacy
  `xtdubqtyfagkfe(poviz)` path is the one taken;
- whether Lunar's handler draws at the right scale/anchor and the pixels match Lunar
  (the reason for this whole path);
- whether the keystrokes manager initialises from the loaded `mods.json`;
- whether the per-release class names match the running Lunar build (they are from
  the installed 2.23.41 read).

A run is proof only when the log shows `[ojbs-helper] Lunar HUD ready (renderer=true)`
with no `Lunar HUD disabled` line and the capture shows Lunar's panels.

## Rules

- Do not reimplement element bodies. This path exists to use Lunar's.
- Every name lives in one `LUNAR_HUD_*` constant block; a rename is one edit.
- Never throw into the game frame; catch `Throwable`, count, fall back.
- The offscreen harness (`HudPixels`, `research/116`) is a research tool, never shipped.
- Cite `research/96` for the bridge services and `research/116` for the HUD path.
