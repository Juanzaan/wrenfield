# Lunar chat emoji pack

Extracted from `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (Lunar Client).
Per-file sizes and SHA-1s: `MANIFEST.txt`. Private use only.

## Layout

Paths mirror the jar under `assets/lunar/`, rooted at this folder:

| Here | In the jar |
|---|---|
| `shortcodes.json` | `assets/lunar/emoji/shortcodes.json` |
| `font/emoji.json` | `assets/lunar/font/emoji.json` |
| `textures/font/emoji_0.png` .. `emoji_7.png` | `assets/lunar/textures/font/emoji_0.png` .. `emoji_7.png` |

## `shortcodes.json`

UTF-8 JSON object, eight top-level keys, versions first:

```json
{
  "twemoji": "17.0.3",
  "emojibase": "17.0.0",
  "shortcodes":    { "<shortcode name>": "<one glyph char>" },
  "unicodeAll":    { "<one glyph char>": "<one unicode char>" },
  "unicode":       { "<one glyph char>": "<one unicode char>" },
  "unicodeModern": { "<one glyph char>": "<one unicode char>" },
  "characters":    { "<one unicode char>": "<one glyph char>" },
  "textSymbols": "<49 glyph chars>"
}
```

Counts (unique keys after JSON parse; duplicate keys collapse):

| Key | Entries | Meaning |
|---|---:|---|
| `shortcodes` | 1,912 | display name -> glyph slot, e.g. `hash` -> `\ue000` |
| `unicodeAll` | 1,377 | glyph slot -> unicode char, e.g. `\ue00c` -> `\u00a9` (©) |
| `unicode` | 56 | legacy subset of `unicodeAll` |
| `unicodeModern` | 1,377 | identical content to `unicodeAll` |
| `characters` | 1,328 | exact inverse of `unicodeAll`: unicode char -> glyph slot, e.g. `\u{1F004}` -> `\ue00e` |
| `textSymbols` | 49 | glyph slots that are text symbols, not emoji |

Notes:

- Every value is exactly one char. `shortcodes` values are not emoji; they are
  single Private Use Area chars (`\ue000`..`\ue7ff`) that index the bitmap font.
- 1,912 names map to 1,869 distinct glyph slots: 40 slots carry more than one
  name (aliases). `unicodeAll` covers 1,377 of the 1,870 glyph slots.
- `unicodeModern` currently duplicates `unicodeAll` byte for byte in content;
  `unicode` is a 56-entry legacy subset of it.
- Rendering is a two-step lookup: name -> PUA glyph via `shortcodes`, then
  PUA glyph -> real char via `unicodeAll` when a plain-text fallback is wanted.

## `font/emoji.json`

Minecraft font provider list: `{"providers": [ ... ]}`, 8 bitmap providers.

```json
{"type": "bitmap", "file": "lunar:font/emoji_0.png",
 "height": 8, "ascent": 7,
 "chars": ["<16 chars>", ... 16 rows ...]}
```

- `height` 8, `ascent` 7 on every provider.
- Provider N lists a 16x16 grid of PUA chars; sheet 0 covers `\ue000`..`\ue0ff`,
  sheet 1 `\ue100`..`\ue1ff`, and so on. Sheets 0-6 are full (256 slots each);
  sheet 7 has 78 real glyphs and pads the rest with `\u0000`. Total 1,870 glyph slots.
- `file` uses the `lunar:font/emoji_N.png` namespace, i.e. the pack-relative path
  is `assets/lunar/textures/font/emoji_N.png`.

## Bitmap sheets

Read from the PNG IHDR headers: all 8 sheets are **512x512**, bit depth 8,
colour type 6 (RGBA, 8 bits per channel). Each sheet holds a 16x16 char grid, so
one glyph cell is **32x32 px**, rendered by the font at `height` 8 / `ascent` 7.

## Consumption in OjbsHelper (no code changes here)

Exact members in `java/ojbs-helper/src/OjbsHelper.java`:

- `OjbsHelper.isChatEmojiFontAvailable()` - currently a stub returning `false`.
  It should return `true` only when `assets/lunar-gui/emoji/font/emoji.json` and all
  eight `assets/lunar-gui/emoji/textures/font/emoji_N.png` are on the classpath.
- `OjbsHelper.registerChatEmoji(String name, String glyph)` - one shortcode at a
  time; name is cleaned to 32 chars, glyph truncated to 8 chars, existing names
  replaced case-insensitively, new names refused past `CHAT_MAX_EMOJI` (64).
  Bulk-load from `shortcodes.json` after `OjbsHelper.clearChatEmoji()`.
- `OjbsHelper.clearChatEmoji()`, `OjbsHelper.getChatEmojiCount()`,
  `OjbsHelper.getChatEmojiName(int)`, `OjbsHelper.getChatEmojiGlyph(int)` -
  list/autocomplete surface.
- Toggles: `setChatEmoji(boolean)` / `isChatEmoji()`,
  `setChatEmojiUnicodeOnly(boolean)` / `isChatEmojiUnicodeOnly()`,
  `setChatEmojiConvertShortcodes(boolean)` / `isChatEmojiConvertShortcodes()`.

Because `CHAT_MAX_EMOJI` is 64 and the pack has 1,912 names, a consumer either
registers a chosen subset (favourites / most used) through `registerChatEmoji`,
or reads the full JSON map directly for expansion instead of filling the fixed
table. Expansion itself: match `:([A-Za-z0-9_+-]+):` (Lunar's `ChatEmojiTransformer`
regex), resolve the name through `shortcodes`, and emit either the PUA glyph
(needs the emoji font) or the `unicodeAll` char (plain-text fallback).
Autocomplete should cap at 20 suggestions, matching the client.
