# 95 · Lunar chat pixel geometry (2.23.41 installed jar)

Read-only research. One new file only; `crates/`, `java/`, existing `research/*.md` untouched.

Sources:

| Tag | Source |
|---|---|
| `[LOCAL]` | Installed classes `%TEMP%\lunar-re` (2.23.41, 19,499 classes; sizes match `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar`), fresh Vineflower 1.11.1 extracts in `%TEMP%\swarm\chatgeom\vf`, existing decompile pack `%TEMP%\lunar-chat-src2` (same class sizes), `%TEMP%\swarm\web\Lunar-Client-Reversal` (2.22.35 sources, used only where noted) |
| `[PRIOR]` | `research/29` §2, `research/65` §1 |
| `[OURS]` | `java/ojbs-helper/src/OjbsHelper.java`, `java/ojbs-helper/src/OjbsScreen.java` (line refs current repo) |
| `[INFERRED]` | deduced from constants/control flow, not observed on screen |

Obfuscated names are quoted as-is. Every number is read from the installed 2.23.41 class named unless marked otherwise.

## 0. What changed vs `research/65` / `research/29`

| # | Surface | 2.23.41 installed `[LOCAL]` | Old doc |
|---|---|---|---|
| 1 | Apollo button Y origin | `H - (tabsActive ? 28 : 16) - 20` → **H-48 with tabs on, H-36 with tabs off** (`owfkcmzmwvmkui#jupxwpheyystpy`, `qxqqmbpibswwgd#rqxloctvirtosv = 27`) | `H-36` fixed |
| 2 | Apollo buttons | One `320x20` container at `(2, y)`; each server button has its own `position` + `size` inside that box; **no automatic upward stack**; default shape is `ROUNDED_SQUARE`, default border `0x80252525`, bg `0x28FFFFFF` | "stack upward, red 1px border" |
| 3 | Popup card | **200 px** wide, title + wrapped description (max 5 lines) + countdown + progress bar + horizontal equal-width option buttons + close `x` + `+N more` pill; **no icon slot** | 180 px (ours), no description |
| 4 | Tab row bg | Only active tab background is drawn outside chat (`qvhmzsoouiraqh`); inside chat each tab gets its own bg rect + hover overlay | one merged strip |
| 5 | Input | No visible command prefix; placeholder is drawn at the emoji-picker button's text X (`4`, or `18` when picker side LEFT); PM tab appends italic `(to name)` after the text; max length shows as `_` cursor | prefix drawn at x=4 |
| 6 | Settings sections | `visibilityOptions` (not `opacityOptions`), `nameHighlightingOptions` (not `nameOptions`); timestamps/copy/image live under `GENERAL` with no named section | four named sections |

---

## 1. Chat tab strip

### 1.1 Classes, fields `[LOCAL]`

Search/tab package `...iuribgnvrjlohh.bimwsywvsvgghp`:

| Obf class | Role |
|---|---|
| `cdzdjetwkvytkd` | **Tab strip renderer + hit test** (`#wunaphczuvuuar`, `#qvhmzsoouiraqh`, `#zjqupbrbwsdlfz`, `#jjfagbeqoxqdsq`, `#bybxlotgkidpre`, `#hksknrdnrghfaa`, `#hykbcogxeoxptd`, `#tjlxkntfaglrrs`) |
| `ugdszlucpskftm` | `CHAT_TABS_CHILD` module, tab options, `#iffouacmvrgwxb` row Y offset |
| `nmcvfunzagpggg` | Tab manager: active tab, unread clear, prefix, max-length reduction, close/switch, keybinds |
| `ifxqsrmtloogur` | Tab registry / ordering |
| `fciwkoxbtqrfrv` | Tab model: id, type, name, inputPrefix, unread count, per-tab settings |
| `fciwkoxbtqrfrv.inbwnirgyrjrnj` | `ALL, PM, BUILT_IN, PLAYER, CUSTOM` |
| `qxqqmbpibswwgd` / `xkmlwkkiefwwae` | New 2.23.41 accessor: `snnabgcjgfbdpu()` = tabs active; `rqxloctvirtosv() = 27`; `brgorwxdjowcgf()` = search active |

`cdzdjetwkvytkd` constants:

```java
private static final int pssxwipdwvcrpm = 200;      // fade ticks (unused here, see §1.5)
public  static final int cakzqvvljmmzoa = 27;       // row top = H - 27
public  static final int owwzyonvipqkgv = 15;       // row bottom = H - 15
private static final int loxeuwnpdvymuy = 4;        // label inset
private static final int ARROW_WIDTH = 11;
private static final int oousawieuvcggl = -6250336; // idle text 0xFFA0A0A0
private static final int glkzuhsxymwtvc = -96;      // hover/trough 0xFFFFFFA0
```

### 1.2 Exact geometry `[LOCAL]`

| Item | Value / formula | Method |
|---|---|---|
| Row rect | `y in [H-27, H-15)`, height **12 px** | `#rfbhuvnkbiqoxl` |
| Hit test | `mouseY >= H-27 && mouseY < H-15 && !isSuggestionOverlayVisible()`; only for the chat screen, not bed chat | `#aleoqgsdlgymru`, `#rfbhuvnkbiqoxl` |
| Start X | `2` | `#zjqupbrbwsdlfz` |
| Right limit | `W - (searchActive ? 44 : 2)`; if search result counter is drawn: `counterX - 4` | `#zjqupbrbwsdlfz` |
| Tab width | `4 + round(fontWidth(name)) - 1 + 4` = **`round(w) + 7`** | `#plqpexvfyspbmf` |
| Player tab width | tab width **`+ 9`** (close `x`) | `#zjqupbrbwsdlfz` |
| Gap | **2 px** between every tab | `#zjqupbrbwsdlfz` |
| Total width | `sum(width) + 2*(n-1)` | `#zjqupbrbwsdlfz` |
| Overflow condition | `totalWidth > rightLimit - 2` | `#zjqupbrbwsdlfz` |
| Overflow strip bounds | left `2 + 11 + 2 = 15`; right `rightLimit - 11 - 2 = rightLimit - 13` | `goyueebihmfxld#mxdldwygwynmqc/#plfaorswqbutgm` |
| Arrow rects | left arrow `[2, 13)`; right arrow `[rightLimit-11, rightLimit)`, full row height; label `<` / `>` centred horizontally at `(x + 11 - width(label))/2`, `y+2` | `#ecgbryqlsswlyr`, `ushrffzjnnwgbk` |
| Arrow colours | hover `-96` (`0xFFFFFFA0`), idle `-6250336` (`0xFFA0A0A0`), shadowed text | `#ecgbryqlsswlyr` |
| Label | `(tab.x + 4, rowY + 2)`, shadowed text; active/trough/hover colours below | `#bybxlotgkidpre` |
| Tab bg | `tab.odjplzkwsqozqf(localX + rowY, inputBg)`; default `eqojhwkjaejqay(gameSettings.textBackgroundColor(Integer.MIN_VALUE), inputFieldOpacityFactor)` | `#bybxlotgkidpre`, `uciuftploglsyt#wsgxwytteufrov` |
| Hover overlay | full tab rect, `0x33FFFFFF` (alpha not scaled) | `#bybxlotgkidpre` |
| Tab rect height | `rowY + 27 - 15` = `rowY + 12` | `#hksknrdnrghfaa` |
| Scissor clip | `x = overflow ? 15 : 2`, `y = rowY - 1`, `w = rightBound - x`, `h = 13` (scale `1/guiScale`); arrows drawn **outside** the clip | `#wunaphczuvuuar` via `guqxwzteavxnzn#lliqphvzwyqtvz` |
| Close `x` | drawn at `(tab.right - 8, rowY + 2)`; only `PLAYER` tabs; idle `0xFF808080` (`-8355712`), hover `0xFFFF5555` (`-43691`); hit test **`mouseX >= tab.right - 10`** (last 10 px, full row height) | `#bybxlotgkidpre`, `#xjtrvznlflyqhg` |
| Unread dot | filled circle **r = 2.0** at centre `(tab.right - 1, rowY + 1)`, colour `0xFFED4245` (`-1228219`); only when tab has `chatTabUnreadBadge` on, `unreadCount > 0`, and tab is **not** active | `#bybxlotgkidpre`, `guqxwzteavxnzn#rnrxdemcayqwgk` |

### 1.3 Colours, pulse, fade `[LOCAL]`

- Active tab text: `#jjfagbeqoxqdsq()` → `-1` after 1200 ms; otherwise `nfbzxywytdowxd.qqvjtgfgowmhre(-1, -96, blend)` where:
  ```java
  long e = now - xwkxlhxdqovxzz;             // set when the chat screen instance changes
  if (e >= 1200L) return -1;
  float t = (float)(e % 300L) / 300.0F; t *= t;
  boolean up = e / 300L % 2L == 1L;
  blend = up ? 1.0F - t : t;                 // 4 half-cycles, squared ease
  ```
  Result: alpha lerps `255 ↔ 160` over `0xFFFFFF`; after 1200 ms stays `0xFFFFFFFF`. Pulse triggers on opening a chat screen (new `GuiChat` instance), not on tab click.
- Non-active tab text: hover `-96` (`0xFFFFFFA0`), idle `-6250336` (`0xFFA0A0A0`); both shadowed. Text is drawn at full alpha inside chat; outside chat the active tab chip text uses `(alpha<<24)|0xFFFFFF`.
- Row alpha: `alpha = round(tabAlpha * (chatOpacity*0.9F + 0.1F) * 255)`; skip drawing when `alpha <= 3`.
- `tabAlpha`:
  - outside chat (`#xgbaxcyydzdfct`): peek active → `1.0`; if `chatTabsShowTabWithoutMessages` → `1.0`; else `age = ticks - max(lastTabOpenTick, lastLineAddedTick)`; if `-1` → `0`; `a = clamp((1 - age/200)*10, 0, 1); alpha = a*a`.
  - chat open (`#krkumvnrqnzmme`): `age = ticks - lastChatOpenTick + partialTicks`; `a = clamp(min(age/5, (100-age)/20), 0, 1); alpha = a*a` (5 ticks in, 20 ticks out).
- Row Y offset `ugdszlucpskftm#iffouacmvrgwxb`: `0` when module off; **`49.0F - chatBottom`** when Apollo `ChatModule` is active; else `27.0F - chatBottom` when `chatTabsShowTabOutsideChat && screen != chat && MC_VERSION < 5 && !chatHeightOption`; else `0`. Row top is therefore `chatBottom + offset`.
- Outside-chat pass `#qvhmzsoouiraqh` draws one rect for the **active tab only**, `[x0, x0 + width(activeTab)) × row`, colour `eq(activeTab.background, tabAlpha)` with `x0 = nxbfsiutuahzvh()` (`2` on 1.8.9), and the active name at `(x0+4, rowY+2)` in `(alpha<<24)|0xFFFFFF`.

### 1.4 Click and wheel behaviour `[LOCAL]`

`#aleoqgsdlgymru` (`sjbjwpagusiccx` event, only while a chat screen is open, not bed chat, row hovered):

- **SCROLL**: if `event.x` in `[leftVisible, rightVisible)`, cancel and accumulate `cldpycywlhyyzf += delta`; each `|acc| >= 1.0` moves `ngeaclqfukuuds` (first visible tab index) by ±1 (clamped ≥0) and resets acc.
- **CLICK**:
  - arrow hit → cancel; left button only → `ngeaclqfukuuds = max(0, + scrollStep)` (`LEFT -1`, `RIGHT +1`), click sound.
  - tab hit (`start <= x < end`) → cancel; then `iesiixuhozbfmf`:
    - `PLAYER` tab and (`button == 2` **right-click anywhere on tab** OR close hit `x >= end-10`) → remove tab, click sound.
    - otherwise `button == 0` → select tab, click sound.
    - middle click (`button == 1`) is swallowed, no action.
- Suggestion overlay visible → `#wunaphczuvuuar` returns before any strip draw/update; hit test returns false.
- Switching / close rules are in `nmcvfunzagpggg`: `chatTabsSwitchKeybind` cycles next tab, `1..9` select index, `chatTabCloseOnSwitch` closes previous player tab, `chatTabCloseInactive` removes tabs older than `chatTabInactiveMinutes` (1..120, default 10).

### 1.5 Our implementation should… (`OjbsHelper.java`)

- `chatTabLayout` (9501-9543): keep `round(w)+7`, `+9` for player, gap 2, arrows 11. Change visible-tab loop to **stop only when `tab.start >= rightLimit`** and let the scissor clip the last partial tab (`lliqphvzwyqtvz` equivalent, clip `y-1, h=13`); reserve 11+2 on both sides when overflow (already effectively done). Add search counter right-limit `counterX-4` / search active `W-44`.
- `chatDrawTabs` (9546-9588):
  - player close hit: last **10 px** of tab (currently 8 px, line 9773) and full row height; glyph stays at `x+w-8, y+2`.
  - right-click on a player tab must remove it (line 9773 only handles left click today).
  - unread dot (9584): gate on per-tab `chatTabUnreadBadge` (add helper field) and `tab != activeTab`; geometry 4×4 at `(x+w-3, y-1)` radius 2 is already exact.
  - active pulse (9598): change from free-running `now % 1200` to **1200 ms from chat-open timestamp**, then static `0xFFFFFFFF`; our alpha-only interpolation matches Lunar's ARGB lerp because only alpha differs.
  - text shadow: pass `true` at 9577/9581.
  - row background: draw active-tab chip outside chat (`qvhmzsoouiraqh`) and per-tab bg `eq(textBg, inputOpacityFactor)` inside chat; do not use `(alpha/2)<<24` per tab (9564).
  - outside-chat fade and chat-open fade: implement both curves (§1.3) instead of `fade=1` when open.
  - hover arrow colour should be `-96`, idle `-6250336`; ours uses `0xFFFFFF/0xA0A0A0` (9593).
- `chatTabClick` (9752-9782): align close box + right-click; arrow clicks only on left button; add horizontal scroll accumulation when wheel is over the strip; clamp visible scroll offset by `kyjggeetksnbef`-style active-tab-visible rule (`zjqupbrbwsdlfz` 370-390).

---

## 2. Chat popup renderer

### 2.1 Classes `[LOCAL]`

| Obf class | Role |
|---|---|
| `cvovyfzoxulyfz` | **Popup renderer + hit test** (`#oogukbwhtsaxze`, `#tfvjcxyxnkilcg`, `#qevvdasbmatuod`, `#effvlalfujmefp`, `#wblhyulxmmdpmt`, inner `gwwgazjplatnux`) |
| `gwwgazjplatnux` | Per-popup render state: `height, newuoqkxpqrwrq (button row Y), djxbkezpujlmso (button width), cfonstgxcivuhk (hidden), vrnsfnxiaktvxb (ease 0..1), thceilodmydntu (Y), x, y, alpha` |
| `pzthybxcvtqqyc` | Popup store (`LinkedHashMap`, cap 20), click/keybind dispatch (`#ueflsgsqoyluch`, `#cxhgorkvevvuqh`, `#ktwjdzyrgddfcz`) |
| `dkqlocujmrkvxp` | Popup record: `id, title, description, options, durationMillis, createdMillis`; option record `id, label, command` |
| `toculdmggrfxzq` | `CHAT_POPUPS_CHILD`: options, keybind list `[first, second, third]`, dismiss key |
| `nsdszlvuymzych` | Position enum: `TOP_CENTER("topCenter"), TOP_LEFT, TOP_RIGHT, BOTTOM_LEFT, BOTTOM_RIGHT` |

No `icon` field exists in `dkqlocujmrkvxp` and the renderer draws none. **Icon slot: none.** `[LOCAL]`

### 2.2 Anchor and stacking `[LOCAL]` (`#oogukbwhtsaxze`)

Constants: card `W = 200`, gap `4`, side inset `5`, top-center Y `50`, overflow pill `h = 12`, horizontal slide `205 px`, vertical slide `8 px`.

```java
float baseX = switch (pos) {
   TOP_CENTER -> (screenW - 200.0F) / 2.0F;
   TOP_LEFT, BOTTOM_LEFT -> 5.0F;
   TOP_RIGHT, BOTTOM_RIGHT -> screenW - 5.0F - 200.0F; };
float baseY = switch (pos) {
   TOP_CENTER -> 50.0F;
   TOP_LEFT, TOP_RIGHT -> 5.0F;
   BOTTOM_LEFT, BOTTOM_RIGHT -> xueaylqcziaqkq(); };
float bottomLimit = screenH - baseY - 5.0F;
```

`xueaylqcziaqkq()` = `max(14, max(tabRowH, apolloButtonStackH)) + 2` where `tabRowH = tabsActive ? 27 : 0` and `apolloButtonStackH = owfkcmzmwvmkui#heahibnhavsolc()` = `buttons.isEmpty() ? 0 : jupxwpheyystpy() + 20` (`28+20=48` with tabs, `16+20=36` without). So bottom anchor base Y is 50 (tabs+buttons), 38 (buttons only), 29 (tabs only), or 16 (neither).

List = first `chatPopupsMaxShown` (1..10, default 5) entries of the insertion-ordered store (oldest first). Loop:

```java
float reserve = shown < storeSize - 1 ? 16.0F : 0.0F;   // reserve 16 for every card except the last stored
hidden = shown > 0 && cursor + card.height + reserve > bottomLimit;
if (hidden) break;
float targetY = bottomAnchored
   ? screenH - baseY - cursor - card.height
   : baseY + cursor;
cursor += card.height + 4.0F;
```

Note the `16 px` reserve is keyed on `storeSize - 1`, not on the number of visible cards; with 1 stored popup reserve is 0, with ≥2 every card except the last stored reserves 16 px. Only visible count (`var15`) is returned for the `+N more` count.

### 2.3 Card layout `[LOCAL]` (`gwwgazjplatnux#chfozmujajkdkj`, `#qevvdasbmatuod`)

Card width **200**. Title/body/close local coordinates:

| Element | Geometry | Colour |
|---|---|---|
| Card | `200 × height`, radius `4`; border pass 1 px, fill inset 1 px | border `eq(0x40252525, alpha)`, fill `eq(0x20FFFFFF, alpha)`, shadow/outer pass `eq(0xAF000000, alpha)` (`smobsvdjtbtegw`) |
| Description wrap | Adventure wrapped at **188 px**, max **5 lines** (`subList(0,5)`) | — |
| Height | `bodyBottom = 16 + lines*10`; `optionRowY = bodyBottom + 2`; `height = (options == 0 ? bodyBottom : optionRowY + 12) + 6` | e.g. 0 lines no options = **22**; 0 lines 2 options = **36**; 1 line + 2 options = **46**; 5 lines + 3 options = **84** |
| Title | `(6, 6)`, `§l` bold, truncated char-by-char to `rightBound - 6`; trailing lone `§` stripped | `eq(-1, alpha)` white |
| Countdown | only if `duration != -1`: `String.format("%d:%02d", ceilRemainingSecs/60, ceilRemainingSecs%60)`; drawn at `(rightBound - textW, 6)`; then `rightBound = x - 4` | `eq(-6645094 = 0xFF9A9A9A, alpha)` |
| Close `x` | glyph at `(195 - width("x"), 5)` | hover `eq(-1, alpha)`, idle `eq(-7566196 = 0xFF8C8C8C, alpha)` |
| Description lines | `(6, 16 + i*10)` for `i in 0..lines-1`, shadowed | `eq(-2039584 = 0xFFE0E0E0, alpha)` |
| Progress bar | if `duration != -1`: rect `(4, height - 3.5, 192 * fraction, 1)`; `fraction = max(0, 1 - elapsed/duration)` | `eq(-2130706433 = 0x80FFFFFF, alpha)` |
| Option buttons | `n = options.size()`; `buttonW = (188 - 3*(n-1)) / n` (float: 1→188, 2→92.5, 3→60.667); `xLocal = 6 + i*(buttonW+3)`; `yLocal = optionRowY`; `h = 12`, radius `3` | border `eq(0x40252525, alpha)`, fill `eq(0x20FFFFFF, alpha)`, outer pass hover `eq(0x50FFFFFF, alpha)` / idle `eq(0x25FFFFFF, alpha)` |
| Option label | if `textW <= buttonW - 4`: centred at `(xLocal + (buttonW-textW)/2, yLocal+2)`; else clipped to `[xLocal+2, yLocal, buttonW-4, 12]` and marquee-scrolled horizontally | `eq(-1, alpha)` white, shadowed |
| Button key hint | appended to label only when the render is the **no-mouse pass and this card is the oldest**: `label + " " + §7 + "[" + keyName + "]"`; options 0/1/2 use `chatPopupsFirst/Second/ThirdOptionKeybind` (default `Y`, `N`, `NONE`) | grey `§7` code in string |
| `+N more` pill | `text = "+N more"` (`morePopups` lang); `w = textW + 8`; `h = 12`; radius `3`; `x = baseX + (200 - w)/2`; `y = pillY`; text `(x+4, y+2)` | border `0x40252525`, fill `0x20FFFFFF`, outer `0xAF000000`; text `-5197648 = 0xFFB0B0B0` |

Marquee math (`#wblhyulxmmdpmt`): `overflow = textW - (buttonW - 4)`; `scrollMs = overflow / 20.0F * 1000`; period `2*(1000 + scrollMs)`; first 1000 ms hold at 0, scroll to `overflow` over `scrollMs`, hold 1000 ms, scroll back over `scrollMs`. Start time is `popup.createdMillis`.

`smobsvdjtbtegw(ctx, x, y, w, h, radius, border, fill, outer)`: draws outer pass with `radius+1` and `outer` colour, border pass with `radius` and `border`, inner pass `(x+1,y+1,w-2,h-2)` radius `-2.25` with `fill`. Labels are shadowed (`lsuikqdehzkhwp` uses `mvkzlzecyfwxze(..., true)`).

### 2.4 Click hit boxes `[LOCAL]` (`#aleoqgsdlgymru`, `gwwgazjplatnux`)

- Only `sjbjwpagusiccx` **CLICK** events while current screen is the chat screen (`ntvqapeqbmmokb`) and `!isBedChat()`.
- Iterate `eskiqwbuyliyfk.values()` in `LinkedHashMap` insertion order; first hit wins. Hidden (`cfonstgxcivuhk`) cards are skipped. Cancel event immediately on any card hit; only `button == 0` acts.
- Card contains: `0 <= lx < 200 && 0 <= ly < height`.
- Close: **`186 <= lx < 200 && 0 <= ly < 16`** → remove popup, click sound.
- Option: `ly` in `[optionRowY, optionRowY+12)` and for some `i`, `rxpltd(i) <= lx < rxpltd(i)+buttonW` → remove popup and send `option.command()` if non-null, click sound.
- No hit handling on the `+N more` pill. Hover only computed when rendering with a real mouse position (chat open).

### 2.5 Fade, slide, removal timings `[LOCAL]` (`#oogukbwhtsaxze`, `#qevvdasbmatuod`, `#effvlalfujmefp`)

```java
float dt = cards.isEmpty() ? 0.0F : min(1.0F, (now - lastFrameMs) / 1000.0F);
float k  = 1.0F - (float)Math.exp(-dt * 15.0F);   // exp smoothing, tau ≈ 66.7 ms
lastFrameMs = now;
```

- First frame after the map becomes non-empty has `k = 0` (no movement). At 16 ms frames `k ≈ 0.213`; at 50 ms `k ≈ 0.528`.
- New/visible target ease `vrns` steps toward 1; hidden steps toward 0 (`ease += (target - ease) * k`). Draw skipped when `alpha < 0.05`. Remove when hidden and `ease < 0.01`. Hidden cards are still drawn first, then visible cards.
- **TOP_CENTER**: `alpha = ease`; `y = smoothedY - 8 * (1 - ease)`; fades in/out with 8 px upward offset. Card remains at same X.
- **Other anchors**: `alpha = 1`; `x = baseX + (leftAnchored ? -1 : 1) * 205 * (1 - ease)`; fades by sliding 205 px sideways. Card Y smoothing applies for all anchors (`y += (targetY - y) * k`, except first frame snaps).
- `+N more` pill: `pillY` snaps to target when no more-count was shown on the previous frame; while count stays >0 it eases with the same `k`. It is drawn after all cards (above them).
- Store/expiry: `dkqlocujmrkvxp#isExpired` = `duration != -1 && now - created >= duration`; records removed on tick event (`npaeszlzqdoncz` handler `yokfuqbayraqse`). Duration is `chatPopupsOverrideDuration ? min(serverDuration, chatPopupsDurationSeconds*1000) : serverDuration` (`toculdmggrfxzq#kaoraiqsswjamb`). Store cap 20: on new id when `size > 20`, remove first value after `skip(chatPopupsMaxShown)`. New popup plays `chatPopupsSound` (default orb). `chatPopupsHideMessage` cancels the triggering chat message.

### 2.6 Keybinds `[LOCAL]` (`pzthybxcvtqqyc#ktwjdzyrgddfcz`)

- Registered on key event at priority **101**; only when `currentScreen == null` (chat closed), `!isHideGui()`, key **DOWN**, **no modifiers** (`rghasejmfutemn.atnueqaftfwgsz()`).
- Option keybinds `[Y, N, NONE]` (defaults `KEY_Y`, `KEY_N`, `KEY_NONE`) and dismiss `X` (`KEY_X`), all registered as simple keybinds (`.txsryzwmiwczrq()`).
- First matching option of the **oldest** popup (`lruyfyknpuuzjs`) selects it: removes popup, sends its command, cancels event. If selecting opened a screen, set debounce `now + 250 ms` blocking key events up to priority 101.
- Dismiss removes oldest popup without sending anything.
- Typing an option command / sending matching command text also removes matching popups (`dqteziobdmcvkw`, case-insensitive trim compare).
- While the chat screen is open, keybinds do not fire; clicked buttons show labels without `[key]` suffix (suffix only in the closed-chat pass).

### 2.7 Our implementation should… (`OjbsHelper.java`)

Current code is a different card model: `chatPopupCardHeight` 9657, `chatPopupX/Y` 9667-9687, `chatDrawPopups` 9690-9727, `chatPopupClick` 9800-9837. Replace with §2.2-2.5:

- Width **200** (currently 180), anchors `5 / W-5-200 / (W-200)/2`; top-center Y `50`, top corners `5`; bottom anchor base `max(14, max(tabsActive?27:0, buttons.empty?0:(tabsActive?28:16)+20)) + 2`.
- Card height from description lines: `16 + 10*min(5, wrapLines(desc, 188)) + (options ? 2+12 : 0) + 6`; gap `4`; add overflow `+N more` pill at 12 px height.
- Draw title `(6,6)` bold truncated, countdown `(right-timed,6)` `m:ss`, close `x` `(195-w("x"),5)`, description lines `(6,16+10i)` max 5, progress bar `(4,h-3.5,192*fraction,1)`, option buttons equal width on **one horizontal row** at `y=16+10d+2` with `h=12`, radius 3, label centred/clipped+marquee. Drop current vertical `[Y] option` rows (9715-9724).
- Add state per popup: ease (0..1), smoothed Y, hidden flag, alpha; use `k = 1 - exp(-min(1,dt)*15)`; top-center alpha+8 px slide, side anchors ±205 px slide; skip `<0.05`, remove `<0.01` when hidden. Remove fixed end-fade at 9708-9709.
- Hit test (`chatPopupClick` 9800): card `[0,200)x[0,h)`, close `[186,200)x[0,16)`, option row `y in [16+10d+2, +12)` and x in each equal-width slot; no more-pill click; insertion order not reverse; hidden skipped.
- Key hints only on oldest when chat closed (`screen==null`); keybinds Y/N/none for options, X dismiss, 250 ms debounce; `maxShown` 1..10, store cap 20.

---

## 3. Chat input field

### 3.1 Base geometry `[LOCAL]` (vanilla 1.8.9 source in Reversal tree + Lunar mixins)

| Item | Value |
|---|---|
| `GuiTextField` | `new GuiTextField(0, font, 4, H-12, W-4, 12)`; background drawing **off**; always focused |
| Input backing rect | `drawRect(2, H-14, W-2, H-2, 0x80000000)` — 12 px tall, full width minus 2 px each side |
| Lunar alpha redirect | `GuiChatEventsMixin#lunar$applyChatAlpha`: `ThreadModuleDump23.method18(colour, Chat#method19())` where `method19()` = `isEnabled ? map(inputFieldOpacity, 0..10 -> 0..2) : 1.0F`; `method18` multiplies alpha by factor and clamps 0..255. Default `inputFieldOpacity = 5` → factor `1.0` → alpha 128; `0` → 0; `10` → factor 2 → alpha 256 clamped 255 |
| Text origin | `(4, H-12)` (background off → `l = xPosition`, `i1 = yPosition`); colour enabled `14737632 = 0xFFE0E0E0`, shadow **true**; draw width `W-4`; horizontal scroll trims from left when text wider than field |
| Cursor blink | `isFocused && cursorCounter / 6 % 2 == 0` (6 ticks on / 6 ticks off = 300 ms each at 20 TPS) |
| Cursor bar | when not at end-of-text, or at end with text ≥ max length: 1 px wide vertical rect `(xAfterPrefix-1, H-13, +1, H-3)` = **1×10 px**, colour `-3092272 = 0xFFD0D0D0` |
| End-of-text cursor | when cursor is at the end and `text.length() < maxStringLength`: draws the literal `"_"` at the cursor position in the text colour (shadowed), not the bar |
| Selection | draws vertical lines + XOR colour logic; selection colour is blue `0xFF0000FF` (`-16776961`) with GL color logic `5387` |
| Max length | vanilla `100`; Lunar `Chat#method24(singleplayer, len)` → `10000` when `longChatSingleplayer && singleplayer`, `256` when `modernChatLengthHypixel` and brand is Hypixel, else vanilla; `ServerRuleModule.OVERRIDE_MAX_CHAT_LENGTH` replaces it (`GuiChatEventsMixin#apollo$setMaxStringLength`) |
| Max-length indicator | **no numeric counter**; the only visual signal is the `"_"` cursor replacing the bar once `text.length() >= maxStringLength` |

### 3.2 Placeholder / prefix / PM suffix `[LOCAL]` (`cdzdjetwkvytkd#hykbcogxeoxptd`, `#tjlxkntfaglrrs`)

Command prefixes (`/r `, `/msg <name> `, custom) are **not painted** in the field; they are prepended on send only (`nmcvfunzagpggg#izwcyjunodwayn` when submitted trimmed text equals input trimmed) and reduce the max char budget by prefix length (`#taaofydneaorcy`: `maxInput = max(0, baseMax - prefix.length())`, then `setMaxInputLength(max(maxInput, text.length()))`).

Visible text when the active tab is not `ALL`:

- **Empty input** → placeholder at `x = vkakxigzrwqbcg#heieuyhgaskxwz()`:
  - picker side `RIGHT` (default): **x = 4**
  - picker side `LEFT`: **x = 18**
  - `y = H - 12`, colour `-2139062144 = 0x80808080`, no shadow (`drawTranslucentString`).
  - lang keys: `pmTabPlaceholder` = `"Replying to $0..."` when PM tab with locked recipient; `playerTabPlaceholder` = `"Messaging $0..."` for PLAYER tab; `tabPlaceholder` = `"Sending to $0..."` otherwise.
- **Non-empty input on PM tab with locked recipient and text not starting `/`** → italic `§o` + `pmTabRecipient` = `"(to $0)"`, colour `0x80808080`, no shadow, at:
  - `x = pickerTextX + fontWidth(inputText + "_ ")`, `y = H-12`
  - only drawn if `x + width(suffix) <= rightEdge`, where `rightEdge = W - 4 - 14` on picker `RIGHT`, `W - 4` on picker `LEFT` (`vkakxigzrwqbcg#kdmzqcjshzgogc`).
- Emoji picker button itself (when enabled, default): 12×12 at `(W-2-12, H-2-12)` for RIGHT or `(2, H-2-12)` for LEFT; glyph 8×8 at `+2`; hover bg `0x20FFFFFF`; click box same 12×12. It sits in the bottom 14 px reserved on the right when picker side RIGHT.

### 3.3 Peek and opacity `[LOCAL]` (`uciuftploglsyt`)

- `chatPeekKeybind` (default unbound): `svrackajsrtsnr()` = bound && `KEY_NONE` not equal && `currentScreen == null` && `isKeyDown()`. While held: `isHidden()` forced false; tab strip `tabAlpha = 1.0`; chat renders visually as open without creating a `GuiChat` screen (no input field, no cursor).
- `chatPeekScrolling` (default false): if true, mouse wheel while peeking scrolls chat (`7` lines/notch, `1` with Shift); `dslulllfwdnqkq` remembers scroll; when peek released with no screen open, calls `bridge$resetChatScroll()`.
- `inputFieldOpacity`: float **default 5.0**, range **0.0..10.0**, mapped `(v-0)/(10-0)*(2-0)+0`, i.e. `0..2`; multiplies alpha of the backing rect only (not the typed text/cursor). Default alpha 128; max clamped 255.
- `chatBackgroundOpacity` (default 1.0, range 0..1) affects the chat lines/big background, not the input field itself.

### 3.4 Our implementation should… (`OjbsHelper.java`)

- `chatDrawInput` 9629-9654:
  - backing rect geometry `(2, H-14, W-4, 12)` is right; replace opacity factor `clamp(chatInputOpacity/5, 0, 1)` with Lunar's `(chatInputOpacity/10)*2` and `min(255, 128*factor)` so 10 → 255 (ours caps at 128).
  - do **not** draw `chatInputPrefix` at x=4 (9635-9647). Typed text starts at x=4 (or 18 when picker side LEFT); prefix only affects send text and max length.
  - draw text colour `0xFFE0E0E0`, shadow true (currently `0xFFFFFFFF`, `chatShadow`).
  - placeholder only when `chatActiveTab != CHAT_TAB_ALL` and text empty, at x=4/18, y=H-12, colour `0x80808080`, no shadow; add PM `(to name)` suffix at `x + width(text + "_ ")` with right-edge fit checks.
  - cursor: blink on 6-tick half-period (ours 300 ms is close); draw 1×10 bar at `xAfterPrefix-1 .. +1` y `H-13..H-3`, colour `0xFFD0D0D0`; when cursor at end below max draw `_` glyph instead (max-length indicator included).
  - add `chatInputMax` / prefix-reduction logic near `setChatInputText` (8313) and key input (8370-8430); peek flag already `setChatPeekHeld` 6901 and `isChatOpen` 8305.

---

## 4. Apollo chat buttons

### 4.1 Classes and container `[LOCAL]`

| Obf class | Role |
|---|---|
| `owfkcmzmwvmkui` | Chat Apollo handler: `DisplayChatButtons/Remove/Reset/Update`, render + click + debug box |
| `lzambnlpkbubhe` | Button renderer: position/size/colors/shape/content/tooltip, hover, hit test |
| `asbvsnidsldydr` (+ inner `igmjdtwmqpfszk`) | Content-part layout: text, item stack, resource icon, scale |

Handler constants:

```java
public  static final int ycicxnhygnqkzf = 320;   // container width
public  static final int kykikoyyggcrbb  = 20;   // container height
private static final int upqrcmdfkdwdfb  = 2;    // base x
private static final int ptevyzzsstywzl  = 16;   // fallback bottom inset above input
private static final int jdmekwxsoszozi  = 25;   // max live buttons
private static final int dbzuodcvmugktj  = 100;  // max buttons processed per message
```

Origin (`owfkcmzmwvmkui`):

```java
float baseX = 2.0F;
float baseY = H - jupxwpheyystpy() - 20.0F;
private int jupxwpheyystpy() {
   xkmlwkkiefwwae t = xkmlwkkiefwwae.oqpykkwqnemkub();
   return t != null && t.snnabgcjgfbdpu() ? t.rqxloctvirtosv() + 1 : 16;
}
// qxqqmbpibswwgd#rqxloctvirtosv() == 27, #snnabgcjgfbdpu() == tabs module active
```

So the full box is **`[2, 322) × [H-48, H-28)` when tabs active**, **`[2, 322) × [H-36, H-16)` otherwise**. (Our old doc's H-36 is only the tabs-off case.)

### 4.2 Button geometry `[LOCAL]` (`lzambnlpkbubhe`)

- Server `Button` must have finite `position.x,y` and `size.width,height` with `x >= 0, y >= 0, w > 0, h > 0, x + w <= 320, y + h <= 20`; otherwise dropped with log `"Received invalid button from the server: button does not fit within the 320.0x20.0 box"`.
- A button is **not** forced to 320×20. It draws at `(2 + pos.x, baseY + pos.y)`, size `(w, h)`.
- Shape: `ButtonShape.BUTTON_SHAPE_CIRCLE` → circle; anything else → `ROUNDED_SQUARE` (default; 2.22.35 reversal tree had a duplicate-enum bug forcing CIRCLE — fixed in 2.23.41).
- Rounded square: corner radius `min(3.0F, min(w, h) / 2.0F)`, **1 px border**, fill inside.
  - Defaults: background `687865855 = 0x28FFFFFF`; border `-2145049307 = 0x80252525`; hovered bg/border = base lightened toward white by **15% per RGB channel** (alpha unchanged): default hover border `0x80464646`, default hover bg `0x28FFFFFF`.
  - Explicit hovered colours override; any supplied RGB colour with alpha 0 gets alpha forced to `0xFF` (`wfnycfcdbvnnbc`).
- Circle: `min(w, h)` square centred in the button box using `lunar:apollo/button_circle.png` and `lunar:apollo/button_circle_border.png`; hovered colours replace. Hit test = circle of radius `min(w,h)/2`; rounded-square hit test = inclusive rect `x <= mx <= x+w && y <= my <= y+h`.
- Hover is computed only when `!isSuggestionOverlayVisible()`. Debug outline (only when Apollo debug module enabled): 1 px `0xFFFF5555` around the whole **320×20 box**, not per-button.
- Render order: all backgrounds in map insertion order, then all contents in map insertion order. Click tests **reverse** insertion order; any hit cancels the event; only left button (`0`) dispatches `runCommand` / `openUrl` / `clientAction`; plays click sound. Tooltip (max 100 lines) is drawn at mouse cursor on hover during the chat render pass.

### 4.3 Button label / content layout `[LOCAL]` (`asbvsnidsldydr`, `lzambnlpkbubhe#gimjjsabxrhnvv`)

- Content is centred at the **button's** centre `(baseX + pos.x + w/2, baseY + pos.y + h/2)`.
- Up to **30** content parts per button (excess logged `"Content of 'id' truncated to 30 parts"`); valid part types: text, item stack, resource icon.
- Scale = `getContent().getScale()`, clamped `0.25..4.0`, invalid/<=0 → `1.0`; if scale != 1 push matrix, translate to centre, scale, draw relative to `(0, 0)`.
- Total content width = `sum(partWidth) + 2 * (parts.size() - 1)`; start x = `centreX - total/2` (or `- total/2` in scaled space).
- Advance per part: `x += partWidth + 2`.
- Text part: `drawString(font, component, round(x), round(centreY - fontHeight/2) + 1, -1 white, shadow = scale >= 1.0F)`.
- Item stack part: 16×16 at `(round(x), round(centreY) - 8)`.
- Resource icon part: default size 16×16 when `SimpleResourceLocationIcon` size invalid; sizes clamped `<= 128`; drawn at `(x, centreY - iconH/2)` with width/height (advanced icons use min/max UV); colour `-1`.
- Tooltip lines: max 100 `AdventureJsonLines`; drawn only on hover in the post-content pass (`LcuiScreen.method84` equivalent).

### 4.4 Caps and lifecycle `[LOCAL]`

- `DisplayChatButtonsMessage`: iterate buttons; missing `button` counts dropped; per message accepted ≤100; reject when existing map size (minus same-id overwrite) ≥25; invalid button increments dropped; log `"Dropped N invalid or over-cap chat buttons"`.
- `Remove` removes by id; `Reset` clears; `Update` patches content/tooltip if id exists.
- Only renders/handles clicks when handler enabled, buttons non-empty, current screen is chat (`ntvqapeqbmmokb`), `!bridge$isBedChat()`, `!isSuggestionOverlayVisible()`. `general.showServerChatButtons` gate is checked in `amccmrurwvkjko` (`kvmcavphcxdgtk` option `iepwxprkotzivb`, default true) `[LOCAL]`.
- `dsshuxysnmahdm()` returns `handler enabled && buttons non-empty && current screen is chat`; used by tab strip offset and `owfkcmzmwvmkui#heahibnhavsolc()` used by popup bottom inset.

### 4.5 Our implementation should… (`OjbsHelper.java`)

`chatDrawButtons` (9730-9746) and `chatButtonClick` (9785-9797) currently draw full-width 320×20 bars stacked at `H-36 - i*22`. Replace with:

- origin `y0 = sh - (chatTabsActive ? 28 : 16) - 20` (i.e. H-48 with tabs active, H-36 inactive), x0 = 2; draw one 320×20 box per button's server rect via stored `buttonX/Y/W/H` (add fields; current storage only has label/action).
- default rounded-square: bg `0x28FFFFFF`, 1 px border `0x80252525`, radius `min(3, min(w,h)/2)`; hover lighten both 15%; optional circle via PNG/approx circle; no red border except debug (9730-9743 always draws red outline — drop for normal render).
- centre content per button: compute text/icon widths, 2 px gap, text shadow if scale ≥ 1, item 16×16 at centreY-8, scale clamp 0.25..4.
- hit test reverse order on stored rects (or circle), only left click, only when chat open + not bed chat + suggestion overlay closed; keep 25/100 caps.
- Popup bottom inset needs `tabsActive ? 27 : 0` and `buttonsEmpty ? 0 : (tabsActive ? 48 : 36)`; wire into popup anchor helper.

---

## 5. Chat settings screen — delta beyond `research/65` §1.7-1.8

`research/65` already lists the option inventory for General/name/opacity/filter/timestamp/copy/image and the 492×303 `FeatureSettingsScreen` host. Delta below is what 2.23.41 adds or names differently. Widget family names are from `[PRIOR 65]`/factory calls; no new option-widget pixel geometry lives in chat classes. `[LOCAL]` for keys/defaults/ranges.

### 5.1 Section keys (source of truth)

- `rdllifgjhgpiin#kpuhbstizxdrbq`: General (`amhlxjoxpxuczg`), `visibilityOptions` (`uciuftploglsyt`), timestamps + search + copy + image under **GENERAL** (`fyneerotcsixph(pgpbjpscknnthw.GENERAL, ...)`), `nameHighlightingOptions` (`hcqascfnemlxdi`), `filterOptions` (`oxtclneydiyyuc`).
- Child modules (`ugdszlucpskftm`, `toculdmggrfxzq`, `uaejxopbmdtoqb`, `ejgdrqkhziuoxz`) append their rows to the same CHAT page.
- `visibilityOptions` contains a dynamic label `chatVisibility` (`§aON` / `§cOFF`), `chatVisibilityKeybind`, `chatPeekKeybind`, `chatPeekScrolling`, `chatBackgroundOpacity`, `inputFieldOpacity` — there is no separate `opacityOptions` section key in 2.23.41.

### 5.2 Delta option rows / widgets / defaults / ranges `[LOCAL]`

| Section / key | Widget | Default | Range / notes |
|---|---|---|---|
| **General** `chatPing` | Toggle | `true` | group with `chatPingSound` |
| `chatPingSound` | Enum/sound | `minecraft:random.orb` (version-dependent) | `ppsxwuxgaosxhc.yrxigpcpbmucbx`; hides `chatPingExactMatch` when `none` |
| `chatPingExactMatch` | Toggle | `false` | visible only when sound ≠ none |
| `chatPeekScrolling` | Toggle | `false` | in `visibilityOptions` |
| `hoverTimestamps` | Toggle | `false` | nested under `chatTimestamps` |
| `messageTimestamps` | Toggle | `true` | nested under `chatTimestamps` |
| **visibilityOptions** `chatVisibility` | Label | dynamic `§aON`/`§cOFF` | not an option |
| `chatVisibilityKeybind` | SimpleKeybind (saveable) | `NONE` | toggles hidden |
| `chatPeekKeybind` | SimpleKeybind | `NONE` | hold-to-peek |
| `chatBackgroundOpacity` | FloatOption | `1.0` | `0.0..1.0` |
| `inputFieldOpacity` | FloatOption | `5.0` | `0.0..10.0`, mapped 0..2 |
| **Tabs** `chatTabsRememberTab` | Toggle | `true` | |
| `chatTabsShowTabOutsideChat` | Toggle | `true` | |
| `chatTabsShowTabWithoutMessages` | Toggle (nested) | `false` | visible when show outside chat |
| `chatTabsSwitchOnCommand` | Toggle | `true` | `/chat` etc switches tab |
| `chatTabsSwitchKeybind` | Keybind | `TAB` | modifier allowed |
| `chatTabsSwitchKeybindOutsideChat` | Toggle | `true` | |
| per-tab `enabled` | Toggle | varies by tab | disables custom tab |
| per-tab `chatTabHideFromAll` | Toggle | `false` | |
| per-tab `chatTabSound` | Enum/sound | `"none"` | notification sound |
| per-tab `chatTabOverrideBackgroundColor` | Toggle | `false` | expands colour row |
| per-tab `chatTabBackgroundColor` | ColorOption | `0x80000000` | used when override on |
| per-tab `chatTabUnreadBadge` | Toggle | supplied by tab factory | |
| Player-tab `chatTabCloseInactive` | Toggle | `false` | |
| Player-tab `chatTabInactiveMinutes` | IntegerOption | `10` | `1..120` |
| Player-tab `chatTabCloseOnSwitch` | Toggle | `false` | |
| Tab general `chatTabLockRecipient` | Toggle | `true` | |
| Custom tabs `add` / `remove` | Button | — | opens tab editor / removes |
| **Search** `chatSearch` | Toggle | `false` | parent toggle, expands rows |
| `chatSearchKeybind` | Keybind | `F` | |
| `chatSearchKeybindOutsideChat` | Toggle | `true` | |
| `chatSearchHighlightStyle` | Enum | `BACKGROUND` | `highlightOff`, `Underline`, `Background` |
| `chatSearchUnderlineColor` | ColorOption | `-171 = 0xFFFFFF55` | |
| `chatSearchBackgroundColor` | ColorOption | `1728053077 = 0x66FFFF55` | |
| `chatSearchOnlyShowMatches` | Toggle | `false` | |
| `chatSearchDimOtherMessages` | Toggle | `true` | |
| `chatSearchCaseSensitive` | Toggle | `false` | |
| `chatSearchOperators` | Toggle | `true` | |
| `chatSearchOverrideButtonColor` | Toggle | `false` | expands colour |
| `chatSearchButtonColor` | ColorOption | `Integer.MIN_VALUE = 0x80000000` | |
| **Popups** `chatPopupsPosition` | Enum | `TOP_CENTER` | `topCenter, topLeft, topRight, bottomLeft, bottomRight` |
| `chatPopupsMaxShown` | IntegerOption | `5` | `1..10` |
| `chatPopupsHideMessage` | Toggle | `false` | cancels matching chat line |
| `chatPopupsSound` | Enum/sound | orb (`ppsxwuxgaosxhc.yrxigpcpbmucbx`) | |
| `chatPopupsOverrideDuration` | Toggle | `true` | expands duration |
| `chatPopupsDurationSeconds` | IntegerOption | `15` | `5..60`, shown when override |
| `chatPopupsFirstOptionKeybind` | SimpleKeybind | `Y` | registration `.txsryzwmiwczrq()` |
| `chatPopupsSecondOptionKeybind` | SimpleKeybind | `N` | |
| `chatPopupsThirdOptionKeybind` | SimpleKeybind | `NONE` | |
| `chatPopupsDismissKeybind` | SimpleKeybind | `X` | |
| `chatPopupsFriendRequests` | Toggle | `true` | parser gate |
| `chatPopupsPartyInvites` | Toggle | `true` | |
| `chatPopupsDuelRequests` | Toggle | `true` | |
| `chatPopupsGuildInvites` | Toggle | `true` | |
| `chatPopupsTeleportRequests` | Toggle | `true` | |
| `chatPopupsCustomPopups` | ListOption | empty | button opens editor list (80 px height hint `.rfushpnbhayujw(80.0F)`) |
| **Emoji** `chatEmojiUnicodeOnly` | Toggle | `false` | |
| `chatEmojiConvertShortcodes` | Toggle | `true` | |
| `chatEmojiSendShortcodes` | Toggle | `false` | |
| `chatEmojiPickerButton` | Toggle | `true` | hides picker side/auto-open when off |
| `chatEmojiPickerSide` | Enum | `RIGHT` | `LEFT`/`RIGHT`; hidden when button off |
| `chatEmojiPickerAutoOpen` | Toggle | `false` | hidden when button off |

Rows already in `research/65` (not repeated): `unlimitedChat`, `longChatSingleplayer`, `modernChatLengthHypixel`, `stackMessages`, `stackMessagesTimeBased`, `timeBasedStackMessagesTimeframe` 10 [1..60], `chatStackIgnoreBlank`, `chatStackIgnoreBreak`, `chatHeight`, `chatShadow`, `disableChat`, `noCloseMyChat`, `chatHeads`, `chatHeadsFetchUnknown`, `chatEmoji`, `smoothChat`, `smoothChatSpeed` 3 [1..10], `chatTimestamps` + colours, name style group, `profanity` OFF, `openFilter`/`reloadFilter`, `stopProfaneMessages`, `copyChat`/`copyChatRightClick`/`copyChatBind` LCONTROL/`copyChatDebugBind` NONE, `hoverImagePreview`, `fullscreenImage`, `customWhitelistedDomains`, `minImageSize` 0, `maxImageSize` 30 (both `DoubleOption`, 0..100 step 1).

### 5.3 Our implementation should… (`OjbsHelper.java` / `OjbsScreen.java`)

- Helper setters already exist for a subset at `OjbsHelper.java:7135-7223` (`setChatTabsActive`, `setChatShowTabOutsideChat`, `setChatTabsRemember`, `setChatTabCloseOnSwitch`, `setChatTabLockRecipient`, `setChatPopupsMaxShown`, `setChatPopupsDurationSeconds`, `setChatPopupsOverrideDuration`, `setChatPopupsPosition`; `setChatInputOpacity` 6930). Add setters for the missing delta rows (visibility label state, `chatPeekScrolling`, timestamp sub-toggles, full tab options/per-tab, popup hide/sound/keybinds/parser toggles/custom list, full search block, emoji picker extras).
- Settings UI shell is `OjbsScreen.java:4558-4668` (`drawSettingsTab`, `drawSettingsSheet`, `drawSettingsChips`, `drawSettingsPage`). There are currently **no chat-specific option rows** in `OjbsScreen`; add a CHAT page/section using the existing row widgets with the defaults/ranges above, dynamic visibility (e.g. `chatSearch*` only when `chatSearch` on; duration only when override on; picker rows hidden when picker button off; sound exact-match hidden on `none`).
- `chatPopupsPosition` storage is int 0..4 matching enum ordinal `[TOP_CENTER, TOP_LEFT, TOP_RIGHT, BOTTOM_LEFT, BOTTOM_RIGHT]`; keep JSON keys identical to the table so Lunar configs load.

---

## 6. Quick build checklist

1. **Tabs** (`OjbsHelper.java:9501-9782`): fix close hit 10 px + right-click remove + unread active/option gate + 1200 ms open-only pulse + dual fade + shadow text + scissor/partial tab + search right limit.
2. **Popups** (`OjbsHelper.java:9657-9837`): rewrite to 200×N card with description/countdown/progress/horizontal buttons/close/`+N more`, 4 px gap, anchor formulas incl. tabs/Apollo bottom inset, exp-smoothing fade/slide, insertion-order hit test, Y/N/none/X keybinds + 250 ms debounce, no icon slot.
3. **Input** (`OjbsHelper.java:9629-9654`, 8270-8440): drop painted prefix, add placeholder + PM suffix, opacity map 0..2, `_` end/max cursor + 1×10 bar, prefix max-length reduction, peek/svrack flags.
4. **Apollo buttons** (`OjbsHelper.java:9730-9797`): `H - (tabs?28:16) - 20` origin, 320×20 server box with per-button rects, rounded-square/1 px border/15% hover, centered text/icons with 2 px gaps and scale clamp, per-button hit test, reverse-order click.
5. **Settings** (`OjbsScreen.java:4558-4668`, `OjbsHelper.java:7135-7223`): add delta rows + section keys + dynamic visibility; persistence keys mirrored 1:1.
