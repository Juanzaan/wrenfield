# 98 · Chat geometry fix list — delta of `research/95` vs repo

Read-only delta. One new file; `crates/`, `java/`, existing docs untouched.
Refs: `H` = `java/ojbs-helper/src/OjbsHelper.java`, `S` = `java/ojbs-helper/src/OjbsScreen.java` (current lines).
Rank: **P0** wrong on every screen · **P1** wrong in normal use · **P2** wrong in edge use · **P3** polish. Effort S/M/L.

## P0 — visible mismatch every frame

| # | Surface | Lunar 2.23.41 | Ours | Fix | Eff |
|---|---|---|---|---|---|
| 1 | Popup card width | 200 | 180 (`chatPopupX` H12602-12614, H12635, H12749) | width 200; x = 5 / `W-5-200` / `(W-200)/2` | S |
| 2 | Popup card content | title + wrapped desc (188 px, ≤5 lines) + countdown + progress + close `x` + `+N more` | title + one text row per option, no desc/countdown/progress/close (H12592-12600, H12625-12662) | add `description` to store (H9520-9529, `addChatPopup` H11646-11715); height `16+10*min(5,wrap(desc,188))+(opts?14:0)+6` | M |
| 3 | Popup options | one horizontal row, `buttonW=(188-3*(n-1))/n`, `h=12`, `y=16+10d+2`, gap 3 | vertical `[Y] label` text rows (H12650-12659; hit rows H12757-12768) | equal-width rounded buttons + per-slot hit test | M |
| 4 | Popup anchors | topCenter Y 50; corners inset 5; gap 4; bottom base `max(14,max(tabs?27:0,buttons?(tabs?28:16)+20))+2` = 50/38/29/16 | top `24+shown*(cardH+2)`; bottom `sh-40-…` (H12616-12622) | rewrite `chatPopupY`; gap 4 | S |
| 5 | Apollo origin | `H - (tabs?28:16) - 20` → **H-48 / H-36**, x 2, no stacking | `sh-36-i*22`, stacked (H12665-12681, H12720-12732) | one 320×20 box per button at the formula Y | S |
| 6 | Apollo button rects | server `pos/size` inside 320×20, validated `x+w<=320,y+h<=20`; content centred per button | full-width bar, label left at (6,y+6); store has only label+action (H9540-9541) | add `buttonX/Y/W/H`; draw at `(2+x, baseY+y,w,h)`; centre content, 2 px gaps | M |
| 7 | Input prefix | never painted; text starts x=4 (18 with picker LEFT) | `getChatInputPrefix()` drawn at x=4, text shifted by prefix width (H12570-12584) | drop prefix draw; x = 4 (or 18); keep prefix for send/max only (`getChatInputPrefix` H11288-11303 already correct) | S |
| 8 | Input text | colour `0xFFE0E0E0`, shadow true | `0xFFFFFFFF`, `chatShadow` (H12584) | fixed colour + shadow | S |

## P1 — normal use

| # | Surface | Lunar | Ours | Fix | Eff |
|---|---|---|---|---|---|
| 9 | Popup motion | `k=1-exp(-min(1,dt)*15)` per card; topCenter alpha=ease + 8 px up; sides ±205 px; skip `<0.05`, remove hidden `<0.01` | fixed end fade only, no ease/slide (H12643-12646) | per-popup `ease/smoothedY/hidden`; drop end fade | M |
| 10 | Popup overflow pill | `+N more`, `w=textW+8`, `h=12`, centred, above cards, no hit box | none | draw after cards; count = visible cards | S |
| 11 | Popup hit test | insertion order; close `[186,200)×[0,16)`; option row `[optRowY,+12)`; hidden skipped; any card hit cancels | no close box, no hidden state, 180 wide (H12735-12772) | rewrite hit boxes; return option/close distinctly | M |
| 12 | Popup keys | `Y`,`N`,`NONE` + dismiss `X`; chat closed, no modifiers, key down; oldest popup only; 250 ms debounce after opening a screen | none; `!popupsKeybinds` inert (S611) | key handler + 4 options; suffix `§7 [key]` only in closed-chat pass, oldest only | M |
| 13 | Popup count | `maxShown` 1..10 (5) of insertion order; reserve 16 px for every card except last **stored**; `hidden` breaks the loop; visible count returned | `shown` increments even for skipped/off-screen cards (H12629-12642, H12743-12753) | count only drawn cards; add reserve/break | S |
| 14 | Input opacity | `factor=(v/10)*2`, alpha `min(255,128*f)` → 10 ⇒ 255 | `clamp(v/5,0,1)` → max 128 (H12565-12569) | Lunar map | S |
| 15 | Placeholder / PM suffix | placeholder only non-ALL + empty, x 4/18, y `H-12`, `0x80808080`, no shadow; PM appends italic `(to name)` at `width(text+"_ ")`, right-edge fit | neither | add both in `chatDrawInput` | M |
| 16 | Cursor | end-of-text below max → literal `_`; else 1×10 bar at `caret-1` | always bar at caret (H12585-12588) | branch on cursor position/length | S |
| 17 | Tab close hit | last **10 px**, full row height; right-click anywhere on a PLAYER tab removes it | 8 px, `y+2..y+10`, left only (H12514-12515, H12708) | widen hit; add `button` param to `chatTabClick` | S |
| 18 | Tab pulse | 1200 ms from chat-open timestamp, then static `0xFFFFFFFF` | free-running `now%1200` (H12533-12544) | store open timestamp; stop after 1200 ms | S |
| 19 | Tab row Y | row top = `chatBottom + offset`; offset `49-chatBottom` (Apollo active), `27-chatBottom` (show-outside case), else 0 | fixed `sh-27`, no offset (H12484, H12688) | one `chatTabRowY(sh)` helper used by draw and click | S |
| 20 | Click wiring | click/key dispatch in chat screen | `chatTabClick`/`chatPopupClick`/`chatButtonClick` have **no caller in `java/`** | verify the agent bridge calls them (H12687, H12735, H12720) | S |

## P2 — edge use

| # | Surface | Lunar | Ours | Fix | Eff |
|---|---|---|---|---|---|
| 21 | Tab fade | open: `clamp(min(age/5,(100-age)/20))²`; outside: age from `max(lastTabOpen,lastLineAdded)`, `clamp((1-age/200)*10)²` | `open ? 1 : newest-message curve` (H12485, H12547-12561) | both curves + `lastTabOpen` field | M |
| 22 | Tab background | active chip outside chat; inside chat per-tab `eq(textBackgroundColor, inputOpacityFactor)` | `(alpha/2)<<24` flat (H12499) | add outside active chip + per-tab bg | S |
| 23 | Unread dot | gated by per-tab `chatTabUnreadBadge` **and** tab not active; r=2 at `(x+w-1,y+1)` | count>0 only, active too (H12519) | add per-tab flag; skip active | S |
| 24 | Tab text | shadowed; no truncation | `fitText` + no shadow (H12512, H12516) | shadow true; drop truncation | S |
| 25 | Tab overflow | stop only when `tab.start >= rightLimit`, last partial tab clipped (`y-1,h=13`) | drops partial tab (H12459) | add scissor clip, change stop condition | M |
| 26 | Tab right limit | `W-(searchActive?44:2)`, or `counterX-4` | `sw-2` (H12441) | add search/counter limits | S |
| 27 | Apollo style | bg `0x28FFFFFF`, 1 px border `0x80252525`, radius `min(3,min(w,h)/2)`, hover +15 % RGB, circle shape | `0xC010141A` + red 1 px outline (H12677-12678) | colours/radius/hover; circle optional | M |
| 28 | Apollo click | only chat open, not bed chat, overlay closed; reverse order | reverse order ok, no gates (H12720-12732) | gate on `isChatOpen()` + bed/overlay flags | S |
| 29 | Apollo content | centred, 2 px gaps, item 16×16, text shadow if scale ≥ 1 | left label (H12679) | centred layout | S |
| 30 | Settings section keys | timestamps/copy/image under **GENERAL**, no named section | `#\|timestampOptions`, `#\|copyOptions`, `#\|imageOptions` (S549-591) | merge into General | S |
| 31 | `visibilityOptions` | dynamic `chatVisibility` label, `chatVisibilityKeybind`, `chatPeekKeybind`, `chatPeekScrolling`, `chatBackgroundOpacity`, `inputFieldOpacity` | `chatPeek` boolean; also holds chatOpacity/scale/width/height/maxLines (S529-539) | rename peek row to keybind, add peek-scrolling + visibility keybind; scale/width/height are not in 95's `visibilityOptions` list — relocate or verify | M |
| 32 | Popup rows | 4 keybind rows, hide-message, sound, 5 parser toggles, custom list, override+duration | one inert `!popupsKeybinds` (S604-611) | add rows + helper setters (H10076-10165 pattern) | M |
| 33 | Missing option blocks | search (13 rows), per-tab (enabled/hideFromAll/sound/overrideBackgroundColor/backgroundColor/unreadBadge/closeInactive/inactiveMinutes), `chatTabsShowTabWithoutMessages`, `chatTabsSwitchKeybind` | absent or inert (S593-620) | add rows; `chatOptionValue` S6170, `applyChatOption` S6257, `buildChatOptions` S6074-6121 | L |

## P3 — polish

| # | Surface | Lunar | Ours | Fix | Eff |
|---|---|---|---|---|---|
| 34 | Tab width | `round(w)+7`, `+9` player, no floor | `+7`, `+9`, floor 7 (H12473-12477) | drop floor | S |
| 35 | Arrow colour | hover `-96` (`0xFFFFFFA0`), idle `-6250336` | hover `0xFFFFFF` (H12528) | exact colours | S |
| 36 | Strip wheel/click | wheel accumulation over strip, active-tab-visible clamp, click sound | arrows only (H12687-12717) | add wheel + clamp | M |
| 37 | Popup title/countdown | `§l` bold, truncated to `rightBound-6`; countdown `m:ss` at right; progress `(4,h-3.5,192*f,1)` | plain title, no countdown/progress (H12647-12648) | add all three | M |

## Notes

- No icon slot in either build — already matches.
- `CHAT_MAX_POPUPS` = 20 (H9335), `maxShown` clamp 1..10 (H10121), position ordinals 0..4 (H9375-9377) — already match 95.
- `getChatInputMaxLength` (H11282-11285) already reduces by prefix; only the paint path is wrong (#7).
- `chatTabLayout` gap 2, arrows 11, player `+9`, close glyph `x+w-8,y+2`, unread 4×4 at `x+w-3,y-1` — already match.
- Row 20 is the only item that may already work outside this tree; check the bridge before editing geometry.
