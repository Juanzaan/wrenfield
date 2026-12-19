# 128 - Lunar UI reference gallery

Collected 2026-12-19 from the public web for visual comparison against our build.
Images are **not** stored in this repo. Scratch copies live in `%TEMP%\swarm\lunar-ui-ref\`.
Every row is tagged `[WEB]` (fetched from the web this run) or `[LOCAL]` (already on this machine);
sources inferred from a filename rather than recorded metadata are tagged `[INFERRED]`.

Trust ranking used for comparison: **official > recent community > old community**.
Cross-reference the existing dossiers `research/16-lunar-gui-asset-inventory.md`,
`research/112-lunar-design-language.md`, `research/115-hud-visual-diff.md` and `research/125-menu-visual-diff.md`.

---

## 1. Official references - downloaded this run [WEB]

All from `lunarclient.com` article bodies (CDN: `assets.lunarclientprod.com`, `cmsassets.lunarclientcdn.com`).
These are Lunar's own marketing/guide screenshots of the real client.

| # | Scratch file | What it shows | Resolution | Bytes | Source page |
|---|--------------|---------------|------------|-------|-------------|
| 01 | `01-launcher-main.jpg` | Launcher main window, dark theme, news panel | 1920x1042 | 217481 | `https://www.lunarclient.com/news/getting-started-with-lunar-client` |
| 02 | `02-mod-menu.png` | In-game **mod menu** overlay, mod list with toggles | 1920x1080 | 656964 | same |
| 03 | `03-hud-editor.png` | **HUD editor**, draggable HUD elements over gameplay | 1920x1080 | 838763 | same |
| 04 | `04-cosmetics-lunarplus.png` | **Cosmetics locker**, Lunar+ items | 1920x1080 | 468459 | same |
| 05 | `05-cosmetics-colors.png` | Cosmetic color collection grid | 1920x1080 | 402761 | same |
| 06 | `06-hudsetup-header.jpg` | HUD arrangement hero image | 1250x250 | 58309 | `https://www.lunarclient.com/news/the-best-hud-setup-for-lunar-client` |
| 07 | `07-mods-button.jpg` | Mods button in the Lunar menu | 1250x250 | 16474 | same |
| 08 | `08-mod-settings-color.jpg` | Mod settings panel, color controls | 1250x250 | 28593 | same |
| 09 | `09-hud-customization-tips.jpg` | HUD elements laid out in game | 994x665 | 69945 | same |
| 10 | `10-keystrokes-ks1.png` | Keystrokes mod menu entry | 372x275 | 40703 | `https://www.lunarclient.com/news/lunar-clients-keystrokes-mod-explained` |
| 11 | `11-keystrokes-ks5.png` | Keystrokes mod settings | 752x510 | 105843 | same |
| 12 | `12-keystrokes-ks6.png` | Keystrokes cosmetic color settings | 680x128 | 18568 | same |
| 13 | `13-language-selector.png` | **Language selector** modal | 3000x600 | 304252 | `https://www.lunarclient.com/news/lunar-client-monthly-recap-16-july-2025` (Jul 2025) |
| 14 | `14-screenshot-upload.png` | Screenshot upload dialog (lunr.pics options) | 3087x617 | 648626 | same |
| 15 | `15-spirit-leap.png` | SkyBlock Spirit Leap overlay UI | 2560x1417 | 866694 | same |
| 16 | `16-launcher-263.png` | Launcher version picker (26.3) | 2000x1000 | 664765 | `https://www.lunarclient.com/news/lunar-client-monthly-recap-september-2026` (Sep 2026) |

Exact image URLs (re-downloadable; drop the `Accept: image/avif` header or the CDN returns AVIF):

```
01 https://assets.lunarclientprod.com/cdn-cgi/image/quality=85,format=auto/3fae25bb-1442-429e-b9bb-c2f354798e7c.png
02 https://assets.lunarclientprod.com/cdn-cgi/image/quality=85,format=auto/e4f3fea8-d2c6-427a-a214-8cfebe2634fe.png
03 https://assets.lunarclientprod.com/cdn-cgi/image/quality=85,format=auto/e53bbf2e-6692-4245-99ea-5ddad11db7ef.png
04 https://assets.lunarclientprod.com/cdn-cgi/image/quality=85,format=auto/5c41b7b9-cd1d-454d-a13b-9ec968cb6086.png
05 https://assets.lunarclientprod.com/cdn-cgi/image/quality=85,format=auto/b3fbd4f5-82db-44ec-8f49-f5959c4259fd.png
06 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/47d3ea416d-hudsetup_lunarclientsetup_header.png
07 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/fb80dc5f15-hudsetup_lunarclientmods_header.png
08 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/a5d6e4c663-hudsetup_modsettingscolor_header.png
09 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/cc49dfbfd2-hudsetup_customizationtips_image.png
10 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/166d9d2bad-ks1.png
11 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/6897f53982-ks5.png
12 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/27e4ce91b3-ks6.png
13 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/0852614c41-language-selector-revamp.png
14 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/5238f5708d-screenshot-upload-revamp.png
15 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/f7e7b964a6-bettermap-for-skyblock.png
16 https://cmsassets.lunarclientcdn.com/cdn-cgi/image/quality=85,format=auto/assets/ca7927e059-26-3-release-launcher.png
```

Article dates: recap #16 = Jul 2025, recap Sep 2026 = Sep 2026; the getting-started, HUD-setup and
keystrokes articles are undated on the page. The keystrokes article embeds one 2021 screenshot, so it
is the oldest official material in this set.

---

## 2. Community references - downloaded this run [WEB]

### 2a. Fandom wiki (old community; all uploaded 2024-12-16)

| # | Scratch file | What it shows | Resolution | Bytes | URL |
|---|--------------|---------------|------------|-------|-----|
| 17 | `17-fandom-cosmetics.webp` | Cosmetics menu screenshot | 981x598 | 61092 | `https://static.wikia.nocookie.net/lunarclient/images/f/f8/Cosmetics.png/revision/latest?cb=20241216203216` |
| 18 | `18-fandom-hud.webp` | In-game HUD screenshot | 1921x1081 | 105228 | `https://static.wikia.nocookie.net/lunarclient/images/a/a1/Untitled.png/revision/latest?cb=20241216203039` |
| 19 | `19-fandom-launcher-gif.webp` | Launcher walkthrough (animated) | 600x333 | 576248 | `https://static.wikia.nocookie.net/lunarclient/images/f/f5/Lunar-client-launcher.gif/revision/latest?cb=20241216202132` |
| 20 | `20-fandom-features-gif.webp` | Feature walkthrough (animated) | 577x485 | 862930 | `https://static.wikia.nocookie.net/lunarclient/images/c/c1/Lunar-featuress.gif/revision/latest?cb=20241216202843` |

The wiki CDN serves WebP and returns HTTP 403 without a `Referer: https://lunarclient.fandom.com/` header.

### 2b. YouTube thumbnails (community, undated)

Titles resolved via YouTube oEmbed; thumbnails are `hqdefault.jpg` 480x360 (letterboxed 16:9).

| # | Scratch file | Video title | Channel | Video |
|---|--------------|-------------|---------|-------|
| 21 | `21-yt-hud-editor-1.jpg` | Inventory HUD Mod for Lunar Client | Lunar Client | `https://www.youtube.com/watch?v=0x4TCpIre4o` |
| 22 | `22-yt-hud-editor-2.jpg` | Lunar Client's GUI Scale Mod | Lunar Client | `https://www.youtube.com/watch?v=4JDU7a1GuDY` |
| 23 | `23-yt-hud-editor-3.jpg` | Lunar Client Motion Blur V2 Comparison | skih_tzo | `https://www.youtube.com/watch?v=HwoWVGH7rVs` |
| 24 | `24-yt-mod-menu-1.jpg` | Did you know about this feature? | Lunar Client | `https://www.youtube.com/watch?v=RNw__hadYxE` |
| 25 | `25-yt-mod-menu-2.jpg` | Minecraft Lunar Client freelook mod | Not_Arushplayz | `https://www.youtube.com/watch?v=0ZKYbUzLF74` |
| 26 | `26-yt-mod-menu-3.jpg` | Best Minecraft Mods for Lunar Client | Lunar Client | `https://www.youtube.com/watch?v=BeeAe3wnOBU` |
| 27 | `27-yt-hud-settings-1.jpg` | CLEANEST settings for Lunar Client | Lunar Client | `https://www.youtube.com/watch?v=DuMbJWyjCoQ` |
| 28 | `28-yt-hud-settings-2.jpg` | The best Lunar Client settings? | Lunar Client | `https://www.youtube.com/watch?v=ZoOyFbX47t0` |

Thumbnails are low-resolution and often have overlay text; treat them as pointers to the video, not as
pixel references. Several are from Lunar's own channel but are still published as YouTube content.

---

## 3. Pre-existing scratch artifacts from the earlier run [LOCAL] [INFERRED]

The earlier failed attempt had already downloaded these into `%TEMP%\swarm\lunar-ui-ref\` before it
died. Their URLs were not recorded in that run; source is inferred from the filename prefix
(`official-` = Lunar's site/CDN, `yt-official-` = Lunar's YouTube channel, `yt-community-` = third-party
YouTube). No `.bin`/unknown-magic leftovers were found among them.

| Scratch file | Resolution | Bytes | Inferred content |
|--------------|------------|-------|------------------|
| `official-getting-started-hero-gif.gif` | 1200x246 | 119786 | Getting-started hero animation |
| `official-getting-started-hud-editor.png` | 1920x1080 | 2004231 | HUD editor (larger variant of #03) |
| `official-getting-started-launcher.png` | 1920x1042 | 977824 | Launcher main window (variant of #01) |
| `official-getting-started-lunarplus-colors.png` | 1920x1080 | 1004450 | Lunar+ color collection |
| `official-getting-started-lunarplus-cosmetics.png` | 1920x1080 | 1159282 | Lunar+ cosmetics locker |
| `official-getting-started-modmenu.png` | 1920x1080 | 1628050 | Mod menu (larger variant of #02) |
| `official-inventory-header.png` | 1436x287 | 173498 | Inventory mod header strip |
| `official-inventory-slot-locking.png` | 3700x740 | 730032 | Inventory slot locking UI |
| `official-markers-direction-hud.png` | 1920x384 | 83492 | Markers direction HUD |
| `official-markers-mod-settings.png` | 1920x384 | 117344 | Markers mod settings |
| `official-markers-wheel.png` | 1920x384 | 36330 | Markers radial wheel |
| `official-pvp-intro-modmenu.png` | 1817x781 | 327144 | PvP mod menu intro |
| `official-pvp-mods-modmenu.png` | 1816x649 | 255019 | PvP mods list |
| `official-pvp-settings.png` | 1919x1009 | 193984 | PvP settings panel |
| `official-recap-aug-action-bar-mod.png` | 1362x272 | 291105 | Action bar mod |
| `official-recap-aug-chat-buttons.png` | 770x110 | 19407 | Chat buttons |
| `official-recap-aug-inventory-buttons.png` | 998x346 | 17767 | Inventory buttons |
| `official-recap-aug-overlay-gui-color.png` | 1440x900 | 129540 | Overlay GUI color |
| `official-recap-aug-screenshots-tab.png` | 2696x539 | 392511 | Screenshots tab |
| `official-recap-aug-search-palette.png` | 2272x454 | 128767 | Search palette |
| `official-recap-nov-emoji-picker.gif` | 800x450 | 1457253 | Emoji picker (animated) |
| `official-recap-nov-keystrokes.gif` | 800x450 | 8554422 | Keystrokes HUD (animated) |
| `official-recap-nov-launcher-store.gif` | 800x450 | 1549787 | Launcher store (animated) |
| `official-recap-nov-overlay-recolor.gif` | 800x450 | 537850 | Overlay recolor (animated) |
| `official-recap-nov-potion-icons.gif` | 800x450 | 427451 | Potion icons (animated) |
| `official-recap-nov-profiles.gif` | 800x450 | 1513208 | Profiles UI (animated) |
| `official-recap-nov-skin-changer.gif` | 800x450 | 267712 | Skin changer (animated) |
| `official-recap-nov-sticky-notes.webp` | unknown | 12765536 | Sticky notes mod (WebP dims not parsed) |
| `official-recap-oct-inventory-search.gif` | 800x450 | 448274 | Inventory search (animated) |
| `official-recap-oct-profile-editor.gif` | 800x450 | 1003179 | Profile editor (animated) |
| `official-recap-oct-rounded-hud.gif` | 800x450 | 1337574 | Rounded HUD (animated) |
| `official-recap-sep-effect-duration-bars.gif` | 800x450 | 398399 | Potion effect duration bars (animated) |
| `official-recap-sep-mission-control-notes.gif` | 800x450 | 501140 | Mission Control notes (animated) |
| `official-recap-sep-saturation-colors.gif` | 800x450 | 418958 | Saturation colors (animated) |
| `official-rewind-editor.png` | 1250x250 | 70598 | Rewind editor strip |
| `official-store-preview-packages.gif` | 800x450 | 9857091 | Store package preview (animated) |
| `official-tiertagger-settings.png` | 1250x250 | 61760 | TierTagger settings |
| `yt-community-add-mods-forge-fabric-maxresdefault.jpg` | 1280x720 | 144799 | Third-party YouTube thumb |
| `yt-community-best-pvp-mods-maxresdefault.jpg` | 1280x720 | 130077 | Third-party YouTube thumb |
| `yt-community-best-settings-maxresdefault.jpg` | 1280x720 | 110071 | Third-party YouTube thumb |
| `yt-community-claim-cosmetics-hqdefault.jpg` | 480x360 | 37537 | Third-party YouTube thumb |
| `yt-community-free-cosmetics-maxresdefault.jpg` | 1280x720 | 168193 | Third-party YouTube thumb |
| `yt-community-how-open-menu-2025-maxresdefault.jpg` | 1280x720 | 119742 | Third-party YouTube thumb |
| `yt-community-ultimate-tutorial-2025-maxresdefault.jpg` | 1280x720 | 78193 | Third-party YouTube thumb |
| `yt-official-features-trailer-maxresdefault.jpg` | 1280x720 | 82962 | Lunar official trailer thumb |

---

## 4. What already exists locally [LOCAL]

`%TEMP%\lunar-ref\` - our own runtime captures, not Lunar references (use as the "ours" side of a diff):

| File | Resolution | Bytes |
|------|------------|-------|
| `capture-20261219-005244-438-001.png` | 1920x1009 | 1600229 |
| `capture-20261219-005355-041-001.png` | 1920x1009 | 1501439 |
| `capture-20261219-005357-099-002.png` | 1920x1009 | 232961 |
| `capture-20261219-005358-826-003.png` | 1920x1009 | 232928 |
| `selftest-20261219-005211-302.png` | 1424x694 | 11605 |
| `selftest-20261219-005259-188.png` | 1424x694 | 11605 |

Extracted Lunar UI assets (byte-for-byte from the Lunar jar; see `MANIFEST.txt` in each tree):

- `crates/ojbs-launch/assets/lunar-ui/` - launcher side: `ui/` (18 widgets/images), `icons/` (49 root +
  `features` 253, `cosmetics` 29, `mainmenu` 22 + 72 anniversary, `settings` 7, `stars` 6, `rewind` 8,
  `skyblock` 3, `profiles` 5, `waila` 1 ...), `logo/` 19, `backgrounds/` 9 themes x 7 panoramas,
  `animatedlogo/` 64+128, `fonts/` 14, `cursors/` 7.
- `java/ojbs-helper/assets/lunar-gui/` - in-game side: the same `ui/`/`icons/`/`fonts/` core plus
  `apollo/` 4, `emoji/` 3 + 8 font textures, `horse_stats/` 3, `markers/` 4, `misc/` 2,
  `shaders/` 10 + 6 post shaders, `textures/font/` 8.

So we own the individual widgets, icons and fonts. What the web gallery adds is **composed screens**
showing how Lunar assembles them.

---

## 5. What is still missing

Covered now: launcher main window, version picker, mod menu, HUD editor, cosmetics locker, cosmetic
colors, language selector, screenshot upload, Spirit Leap overlay, keystrokes settings, in-game HUD
(wiki), mod-menu and HUD-editor video thumbnails.

Still missing or weak:

- **Emote wheel / emote menu** - no reference image at all.
- **Chat settings and chat UI** - only the small `official-recap-aug-chat-buttons.png` strip locally.
- **Friends list / social menu, party UI, notifications/toasts** - none.
- **Settings and keybinds screen** - no full screenshot of Lunar's settings list.
- **Pause menu and main menu** - no full Lunar main-menu screenshot.
- **Cosmetics store (browse/purchase)** - locker and colors exist, store does not.
- **Rewind/Replay full UI** - only the `official-rewind-editor.png` strip locally.
- **Per-mod settings pages beyond keystrokes** - one example exists; the rest are unknown.
- **Server list / multiplayer screen** - none.
- **Launcher tabs beyond the main window** (account manager, settings, cosmetics tab) - none.
- **SkyBlock mod screens** - only Spirit Leap.
- **Emoji picker** - only an animated GIF locally, no still.

Suggested next search terms: "Lunar Client emote wheel", "Lunar Client chat settings",
"Lunar Client friends list", "Lunar Client main menu", "Lunar Client keybinds".

---

## 6. Format and measurement notes

- **Magic bytes first, always.** The CDN honours `Accept: image/avif` and silently returns AVIF for
  `.png` URLs (`00 00 00 18 66 74 79 70 61 76 69 66` = `ftypavif`). Re-request without that header to
  get real PNG/JPEG.
- **System.Drawing only for PNG/JPEG/BMP/GIF.** It throws `riff: missing RIFF chunk header` on WebP.
- **WebP dimensions are parsed from the container header**: `VP8X` canvas at offset 24 (24-bit LE
  width-1/height-1), `VP8 ` lossy at offset 26 after the `9D 01 2A` start code (14-bit LE), `VP8L`
  lossless from the 32-bit field at offset 21 (width bits 0-13, height bits 14-27).
- **PowerShell 5.1 gotcha:** `-shl` on a `[byte]` truncates back to byte width. Cast to `[int]` before
  shifting or WebP dims come out wrong (e.g. 213x86 instead of 981x598).
- **Fandom CDN** needs a `Referer: https://lunarclient.fandom.com/` header and returns WebP.
- Every download ran in its own try/catch; one bad URL never aborts the batch.
