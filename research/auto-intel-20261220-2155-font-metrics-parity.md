# Auto-intel: 1.8.9 text metrics parity (font advance, shadow, gui scale)

Date: 2026-12-20 21:55
Scope: how 1.8.9 lays text out, and where our Rust HUD raster can drift from it.
Bounded dossier - facts with tags, then a ranked top-5. Nothing here is a skill
edit; the next improver pass decides what sticks.

Legend: `[LOCAL]` read from this repo/machine, `[WEB]` from the named public
source, `[INFERRED]` my reasoning over both.

## Sources

- Local: `crates/ojbs-render/src/font.rs`, `crates/ojbs-render/src/hud_raster.rs`,
  `crates/ojbs-render/tests/hud_parity.rs`,
  `crates/ojbs-render/tests/data/hud_parity/guiScale{0,2,3}_fontHeight9.json`,
  `java/ojbs-helper/harness/RecordingFont.java`,
  `java/ojbs-helper/harness/HudHarness.java`,
  `java/ojbs-helper/harness/run-harness.ps1`.
- Web: MCP 1.8.9 `FontRenderer.java` and `ScaledResolution.java`, verbatim on
  mc-packet-reference.netlify.app (from Marcelektro/MavenMCP-1.8.9);
  gfzheng/mcp940 `ScaledResolution.java` for the pre-1.8.9 shape of the same
  formula.

## 1. ASCII advance is a bitmap table, not TTF metrics

- `[WEB]` `FontRenderer.readFontTexture` builds `charWidth[256]` from
  `ascii.png` ink columns: `i1 = 1`, `f = 8.0F / (textureWidth / 16)`,
  `charWidth[j] = (int)(0.5 + i2 * f) + i1` where `i2` is the last non-empty
  column index + 1. On the stock 128x128 sheet the cell is 8 px, so the
  formula reduces to rightmost ink column + 2.
- `[WEB]` Space is special-cased before the table: `charWidth[32] = 3 + 1 = 4`,
  and `getCharWidth(' ')` returns 4 regardless of the empty glyph.
- `[LOCAL]` `font.rs` ships the same 95-entry `ASCII_WIDTHS` (`32..=126`) and
  `SPACE_WIDTH = 4`; `RecordingFont.java` carries the identical table so the
  Java harness records 1.8.9 advances without a live game.
- `[LOCAL]` The Rust glyph raster loads `MinecraftRegular.ttf`
  (`tests/hud_parity.rs` `TTF`), i.e. the TTF supplies ink, not layout.
- `[INFERRED]` Any switch to TTF `hmtx` advances for layout breaks parity
  immediately: the 1.8.9 values are hand-measured bitmap widths, several are
  off by a pixel from the TTF's own advance.

## 2. `getCharWidth` branches

- `[WEB]` `§` (167) returns -1; space returns 4; otherwise the char is looked up
  in `ChatAllowedCharacters.allowedCharacters` and `charWidth[index]` is
  returned. That string is a 32-char extended-char prefix followed by ASCII
  32..126, so for ASCII the index equals the char code.
- `[WEB]` Characters outside the table fall to `glyphWidth[character]` (from
  `font/glyph_sizes.bin`): `j = gw >>> 4`, `k = gw & 15`, if `k > 7` then
  `k = 15; j = 0`, `++k`, return `(k - j) / 2 + 1`. This is integer division, so
  odd spans return a half-pixel advance (`x.5`).
- `[WEB]` Control characters reach the `glyphWidth` branch with width 0 and
  return 0; there is no explicit `isControl` test in the method.
- `[LOCAL]` `FontMetrics::char_width` hard-codes `is_control() => 0`,
  `UNICODE_WIDTH = 9` for everything non-ASCII, and never produces a fractional
  advance.
- `[INFERRED]` The two agree for `\t`/`\n` in practice, but differ for any
  non-ASCII glyph whose packed span is odd: Rust advances 9, vanilla advances
  `(k - j) / 2 + 1` (e.g. 8 or 9). Only matters when the HUD draws unicode text.

## 3. Drawing geometry and the shadow

- `[WEB]` `renderDefaultChar` draws an 8x8 texture cell at
  `(ch % 16 * 8, ch / 16 * 8)` on a 128 px sheet, quad width
  `charWidth[ch] - 0.01`, height 7.99, and returns `charWidth[ch]` as the
  advance. `renderUnicodeChar` returns `(k + 1 - j) / 2 + 1`.
- `[WEB]` `renderStringAtPos` accumulates `posX += (int)f` after every glyph -
  advance is truncated per character, not accumulated in float.
- `[WEB]` Bold draws the glyph twice: second pass at `posX + 1` (default font)
  or `posX + 0.5` (unicode font), then `++f`. `getStringWidth` mirrors this by
  adding 1 per visible char while bold, and colour codes do not clear bold -
  only `§r` does.
- `[WEB]` `drawString(..., shadow)` renders the shadow pass at `(x+1, y+1)`
  first with `color = (color & 0xFCFCFC) >> 2 | color & 0xFF000000`, then the
  normal pass, and returns the max advance. Missing alpha is filled with
  `0xFF000000` before that.
- `[WEB]` In the shadow pass, unicode/unknown glyphs get an extra `-0.5`
  (unicode) or `-1.0` (default) shift before drawing, so a unicode shadow lands
  at `+0.5,+0.5`, not `+1,+1`.
- `[LOCAL]` `font.rs`: `SHADOW_OFFSET = 1`, `BOLD_EXTRA = 1`,
  `shadow_colour` quarters RGB and keeps alpha (`0xFFFFFFFF -> 0xFF3F3F3F`,
  `0x80FF0000 -> 0x803F0000`), `UNDERLINE_Y = 8`, `STRIKE_Y = 4`,
  `ITALIC_SHEAR_DIVISOR = 4` - all matching the vanilla formulas above.
- `[LOCAL]` `hud_raster::draw_text` records the text op and then maps every
  emitted quad through `origin + (quad - pen) * scale`, so the element scale is
  applied after 1x layout.
- `[INFERRED]` The Rust path has no unicode half-pixel shadow offset and no
  fractional advance; those are the two measurement-level differences left
  once the ASCII table is shared.

## 4. Gui scale

- `[WEB]` `ScaledResolution` (1.8.9): `i = gameSettings.guiScale`, `i == 0`
  becomes 1000; `while (scaleFactor < i && displayWidth / (scaleFactor + 1) >= 320
  && displayHeight / (scaleFactor + 1) >= 240) ++scaleFactor;` then, when the
  unicode font is on and `scaleFactor` is odd and not 1, `--scaleFactor`;
  finally `scaledWidth = ceil(displayWidth / scaleFactor)` (same for height).
- `[LOCAL]` The parity harness renders at 854x480 (`SCREEN_W`, `SCREEN_H`) with
  guiScale 0, 2 and 3; element `scale` in every fixture is 0.5 because
  854/3 = 284 < 320 clamps guiScale 3 down to 2 and guiScale 0 auto-picks 2.
  The three fixture families are therefore identical for scale purposes.
- `[LOCAL]` `hud_parity.rs` treats an element's effective scale as
  `option / guiScale` ("with gui_scale = 1 the element option carries it").
- `[INFERRED]` To actually exercise guiScale 3 (and the unicode odd-decrement
  rule) the harness needs a larger display size - 1280x720 allows scale 3
  (720/3 = 240 exactly), 1920x1080 allows 4 at the 320x240 floor only if
  requested.

## 5. Current parity state

- `[LOCAL]` `EXPECTED_MATCHED_OPS = 3` and `EXPECTED_MATCHED_RECTS = 3` are
  committed floors, raised when a parity fix lands, never lowered.
- `[LOCAL]` The pixel-frame comparison replays Java's recorded ops through the
  Rust raster with the Rust font, so glyph-shape differences are held constant
  and only layout/painter geometry is compared.
- `[INFERRED]` Floors of 3 say most text ops still mismatch: the harness is a
  regression net, not yet a parity proof.

## Ranked top-5

1. Add a 1280x720 fixture set (guiScale 0/2/3, unicode off/on) so scale 3 and
   the unicode odd-decrement path are actually covered - today all fixtures
   collapse to 0.5. `[LOCAL]`+`[INFERRED]`
2. Model vanilla's unicode path exactly: fractional `(k - j) / 2 + 1` advance,
   per-char truncation of `posX`, and the 0.5 shadow offset. `[WEB]`
3. Clip glyph quads to the vanilla cell (`advance - 0.01` wide, 7.99 high) so
   TTF ink overhang cannot bleed into the next glyph and shift pixel hashes.
   `[WEB]`+`[INFERRED]`
4. Read `FONT_HEIGHT` from the game field (it is a mutable `public int`, mods
   change it) instead of assuming 9 for line pitch and underline/strike rows.
   `[WEB]`+`[LOCAL]`
5. Mirror bold semantics in one shared place: `getStringWidth` adds 1 per char
   only while bold and `k > 0`, colour codes keep bold, `§r` clears it; the
   renderer draws the second pass at +1 (default) or +0.5 (unicode). `[WEB]`

## Negative findings

- `[WEB]`+`[LOCAL]` AWT `FontMetrics` is not in 1.8.9's text path: unicode
  widths come from `glyph_sizes.bin`, ASCII from `ascii.png`. JDK 8-vs-21 font
  differences cannot move recorded advances while the harness records through
  `RecordingFont`.
- `[LOCAL]` No fixture currently distinguishes guiScale 2 from 3 at 854x480.
