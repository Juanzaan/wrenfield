# 29 - Lunar chat UI reverse engineering (1.8.9)

Read-only research. Sources: the extracted Lunar 1.8.9 classes at `%TEMP%\lunar-re`
(19,499 classes), fresh Vineflower output of the chat packages (`%TEMP%\lunar-chat-src2`,
160 files from 259 classes, plus src3/src4/src5 for the bridge and filter hits),
`research/17/lunar-harvest` assets, `%USERPROFILE%\.lunarclient\settings\game\Default\mods.json`,
`lunar-lang.jar` (`lang/lunar/en_US.json`), `research/21`, `research/27`.
No repo code was touched. [LOCAL] = read from the jar or a local file; [INFERRED] = deduced, not observed.

Notation: `class#method`. Obfuscated names quoted as-is.

**Coverage caveat.** Lunar's chat HUD is a *patched Minecraft class*. The jar ships Lunar's
bridge interfaces (`lgjoztdiemxlpw` = GuiNewChat bridge, `hbikqjaabknuyk` = GuiIngame bridge,
`ntvqapeqbmmokb` = GuiChat bridge, `fegpoiizpbvtlt` = chat-line bridge) and every chat mod
that feeds them, but not `GuiNewChat`'s own layout loop. Any claim about per-line wrapping or
vanilla line stacking below is marked `[INFERRED]` and grounded only on the bridge surface.
---
## 1. Class map

All paths under `com.moonsworth.lunar` unless stated. `[LOCAL]` unless marked.

| Obf name | Role | Evidence |
|---|---|---|
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.rdllifgjhgpiin` | **CHAT mod root** (`getId() == "CHAT"`), owns every chat feature | decompiled; `#getId`, `#anlsizlcwzjolq` |
| `client.muykmylajrcgzz.emvevqbbdjxfxr.dbbwkvcuhzvwem` | Chat feature contract (each feature is a child) | `implements` on every chat feature |
| `...iuribgnvrjlohh.amhlxjoxpxuczg` | General chat settings (height, shadow, smooth, unlimited) | option block |
| `...iuribgnvrjlohh.ppsxwuxgaosxhc` | **Mentions / chat ping** | `#iripvmvhccodmb` |
| `...iuribgnvrjlohh.uciuftploglsyt` | Visibility, peek, opacity, wheel scrolling | `#cjzvyymixbrhoi` |
| `...iuribgnvrjlohh.hcqascfnemlxdi` | Own-name highlighting | `#oidurnfrttvofh` |
| `...iuribgnvrjlohh.oxtclneydiyyuc` | **Profanity filter** | `#qpbpbzegrybcbp` |
| `...iuribgnvrjlohh.xzxmacmreuzkdq` | **Message stacking** | `#iripvmvhccodmb` |
| `...iuribgnvrjlohh.buxiztgdhbbhek` | **Chat heads** (player skins) | `#wjrxzzjxnsipqz` |
| `...iuribgnvrjlohh.zhmwxuazgwvbat` | **Timestamps** | `#iripvmvhccodmb` |
| `...iuribgnvrjlohh.izvjvulrnxxgjc` | Copy chat (right-click / keybind) | `#qmwlcbfgxrhinn`, `#wfujhctqbuysgc` |
| `...iuribgnvrjlohh.jffjothpxanyqy` | Chat command aliases | `#nayqdkistjywlp` |
| `...iuribgnvrjlohh.zhjfmhvwtnzlgl` | Link detection + hover image preview | `#315`, option block |
| `...iuribgnvrjlohh.jloveddphwmcgc` | **Drawn-line cap** (500) | `#kvlakuiapnawwd` |
| `...iuribgnvrjlohh.qtzfkryxcbhtmc.toculdmggrfxzq` | **Chat popups** module (`CHAT_POPUPS_CHILD`) | `#zbmtafaahczuys` |
| `...qtzfkryxcbhtmc.pzthybxcvtqqyc` | Popup store, cap 20, keybind actions | `#zwzikhskexxoyj` |
| `...qtzfkryxcbhtmc.dkqlocujmrkvxp` | Popup record (id, title, subtitle, options, expiry) | record fields |
| `...qtzfkryxcbhtmc.bwvhtqtbjmskbj.nmpdpvenuqyrvx` | Popup parser: friend/party/guild/duel/teleport | enum `dweftowjnonvve` |
| `...qtzfkryxcbhtmc.bwvhtqtbjmskbj.hwtccahyydasfp` | Popup parser: Essentials teleport | `#tkcauluybxikna` |
| `...iuribgnvrjlohh.qtfdtfdpjctofq.ejgdrqkhziuoxz` | **Chat search** feature | `#jfhugfazeyqfpz` |
| `...qtfdtfdpjctofq.dxqamazzmxoaea` | Search index over drawn lines | `#nkctgzvfdsdfhj` |
| `...qtfdtfdpjctofq.vqsigvypmsrogi` | Search UI (buttons, counter, highlight) | `#feeppppfiiyutg`, `#omrggdbmuaovvb` |
| `...qtfdtfdpjctofq.qxwdjbvhajasra` | Highlight style enum `highlightOff/Underline/Background` | enum constants |
| `...iuribgnvrjlohh.bimwsywvsvgghp.ugdszlucpskftm` | **Chat tabs** module (`CHAT_TABS_CHILD`) | `#iffouacmvrgwxb`, `#refreshChat` |
| `...bimwsywvsvgghp.nmcvfunzagpggg` | Tab manager (routing, unread, prefixes, switching) | `#nvrjunmbqtfnue`, `#irvgtabqwpnbjc` |
| `...bimwsywvsvgghp.cdzdjetwkvytkd` | **Tab row renderer + hit test** | `#qvhmzsoouiraqh`, `#zjqupbrbwsdlfz` |
| `...bimwsywvsvgghp.jbdqzgzjhfdbtu` | Routes incoming messages into tabs, caps history | `#iripvmvhccodmb`, `#cffbiyguzpthdq` |
| `...bimwsywvsvgghp.ifxqsrmtloogur` | Tab registry / ordering (ALL, PM, built-in, custom, player) | `#vweotkfnrpowfd` |
| `...bimwsywvsvgghp.rwnyhxxezmbuzr.fciwkoxbtqrfrv` | Tab model (id, type, name, lines, unread) | fields + `inbwnirgyrjrnj` |
| `...bimwsywvsvgghp.rwnyhxxezmbuzr.jmgyxkbdffjuxk` | Custom-rule tab (wildcards, `-` negation) | `#jjtyanvepuxcfn` |
| `...bimwsywvsvgghp.gqnbbyiyclvrkh.rflvlrllymmxxm` | Per-tab settings base | option block |
| `...iuribgnvrjlohh.wynurxdlosrpdg.apnuxpmezxerdn` | **Emoji shortcode DB** (`shortcodes.json`) | `#oegvfyqwpsxrpj` |
| `...wynurxdlosrpdg.yqsgumctyrjkks` | Adventure **emoji transformer** (font `lunar:emoji`) | `#transform`, `#mftkrujcrkwntg` |
| `...wynurxdlosrpdg.yyvachggocozav` | Shortcode <-> unicode conversion, glyph scan | `#cuwoizryfhfehw`, `#mzgkkloxkorloa` |
| `...wynurxdlosrpdg.rrlognwswbtqwe` | Emoji search / ranking | `#wqpgwzhjheyzyq` |
| `...wynurxdlosrpdg.qcowcztsagudtj` | Emoji usage + favourites (`chat_emoji.json`) | `#iyxoujeowjuhax` |
| `...wynurxdlosrpdg.uclzwlvutkwych` | Extracts emoji font + sheets to disk | `#llusaapdtbruxk` |
| `...wynurxdlosrpdg.vkakxigzrwqbcg` | Picker button draw/click geometry | `#nxuqpcaddqcupu`, `#oexknwbdojcjrz` |
| `...wynurxdlosrpdg.rfytxbuwsvnyas` | Picker screen payload + insertion | `#glbucppmuzloyw`, `#hqcuhtorxqbckw` |
| `...wynurxdlosrpdg.uaejxopbmdtoqb` | `CHAT_EMOJI_CHILD` module | `#getId`, `#isActive` |
| `...wynurxdlosrpdg.vyvabcxqtbwkpo` | Registers the `chatEmoji` settings page | `#xkfugjdyhxvvuk` |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.rgilyhosqgvrlc` | **Chat channel filters** | `#lsewyiitlycasu`, `#yowdylscquqdgn` |
| `client.fezrnkshcocqyz.ptqluowbnpxkso.cshcrrpvgblxcz` | Loads `lunar:profanity/profanity_filter.json` | `#init` |
| `client.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv.owfkcmzmwvmkui` | Apollo chat module accessor | `#dsshuxysnmahdm` |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.lgjoztdiemxlpw` | **GuiNewChat bridge interface** | method list |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.{hbikqjaabknuyk, ntvqapeqbmmokb, fegpoiizpbvtlt}` | GuiIngame / GuiChat / chat-line bridges | method lists, §2.1 |
| `com.lunarclient.apollo.chat.v1.*` | Server-pushed chat UI protos | class list |
---
## 2. Rendering and layout

### 2.1 What the bridge exposes `[LOCAL]`

`lgjoztdiemxlpw` (GuiNewChat bridge) is the whole draw model: `bridge$addMessage`,
`bridge$addMessageWithLunarId`, `bridge$deleteMessageByLunarId`, `bridge$clearChatMessages`,
`bridge$rescaleChat`, `bridge$scrollChat(int)`, `bridge$resetChatScroll`,
`bridge$getDrawnLines`, `bridge$getOldestMessage`, `bridge$getScrollPosition`,
`bridge$getChatBottom`, `bridge$isNewMessageSinceScroll`, `bridge$setNewMessageSinceScroll`,
`bridge$getLinesPerPage`, `bridge$messageAddedByApollo`, `bridge$getPercentageTranslated`,
`bridge$setPercentageTranslated`, `bridge$getChatOpen`.
`[INFERRED]` `bridge$getPercentageTranslated` is the smooth-chat animation state: the tick
lerp from a new line's target position to its rest position.

Input bridge `ntvqapeqbmmokb`: `bridge$getInputText`, `bridge$setInputText`,
`bridge$getInputCursor`, `bridge$setInputCursor`, `bridge$getInputSelectionStart/End`,
`bridge$getInputMaxLength`, `bridge$setMaxInputLength`, `bridge$insertText`,
`bridge$selectAllInput`, `bridge$isSuggestionOverlayVisible`, `bridge$isShiftKeyDown`,
`bridge$isBedChat`, `bridge$getWidth/Height`.

### 2.2 Tab row geometry `[LOCAL]` (`cdzdjetwkvytkd`)

Constants: `cakzqvvljmmzoa = 27` (row top offset from screen bottom), `owwzyonvipqkgv = 15`
(input line top offset), `loxeuwnpdvymuy = 4` (text inset), `ARROW_WIDTH = 11`.

- Row occupies `y in [H-27, H-15)` -> **12 px tall**; hit test `#rfbhuvnkbiqoxl`:
  `y >= H-27 && y < H-15 && !isSuggestionOverlayVisible()`.
- Each tab: `width = 4 + round(fontWidth(name)) - 1 + 4` = `round(w)+7`; player tabs `+9`
  for the close `x` (`#plqpexvfyspbmf`). Tabs separated by **2 px** (`#zjqupbrbwsdlfz`).
- Row starts at `x = 2`; right limit `W - (chatSearch ? 44 : 2)`; when the result counter is
  drawn, right limit becomes `counterX - 4` (`#zjqupbrbwsdlfz`).
- Overflow: `<` / `>` arrows, 11 px wide, at `x=start` and `x=right-11`; tab strip shrinks by
  `11+2` on each side; arrow click scrolls one tab (`ushrffzjnnwgbk.LEFT(-1)/RIGHT(+1)`).
- Tab label at `(x+4, y+2)`; tab rect `[y, y+12)`; active tab pulse over 1200 ms, 300 ms
  period, squared easing between `0xFFFFFFFF` and `0xFFFFFFA0` (`#jjfagbeqoxqdsq`).
- Player-tab close `x` at `right-8`, `y+2`; hover colour `0xFFFF5555`, idle `0xFF808080`.
- Unread dot: filled circle radius `2.0` at `(right-1, y+1)`, colour `0xFFED4245`
  (`#bybxlotgkidpre` -> `zgwgfzqpddrsea.rnrxdemcayqwgk`).
- Hover overlay on a tab: `0x33FFFFFF` (`#hksknrdnrghfaa`).

### 2.3 Tab bar Y and fade `[LOCAL]`

`ugdszlucpskftm#iffouacmvrgwxb` returns an offset added to `bridge$getChatBottom()`:

```
if (!tabsActive or chatOpacity==0)          -> 0
if (Apollo ChatModule active)              -> 49.0F - chatBottom
else if (showTabOutsideChat && screen != chat && MC_VERSION < 5 && !chatHeight)
                                           -> 27.0F - chatBottom
else                                       -> 0
```

`[INFERRED]` when the chat screen is open the row resolves to `H-27` (the hit test is fixed
at `H-27`), so `chatBottom` is 27 while open; the Apollo case lifts the row 22 px to clear
server chat buttons.

Two fade modes (`#vcumtcitzxopbl` -> `#xgbaxcyydzdfct` / `#krkumvnrqnzmme`):

```
outside-chat (showTabOutsideChat on):
  age = ticks - messageAddedTime;  a = clamp((1 - age/200) * 10, 0, 1);  alpha = a*a   // 200-tick fade
chat-open:
  age = ticks - lastMessage + partialTicks
  a = clamp(min(age/5, (100-age)/20), 0, 1);  alpha = a*a                       // in 5, out 80..100
```

Background alpha `#qvhmzsoouiraqh`:

```
alpha = tabAlpha * (mc.gameSettings.chatOpacity * 0.9F + 0.1F)
argb  = (round(alpha*255) << 24) | 0xFFFFFF      // skip draw when alpha <= 3
```

### 2.4 Search row `[LOCAL]` (`vqsigvypmsrogi`)

Buttons 12x12 in the same `[H-27, H-15)` row, right-aligned by `x = W - offset` with
`SEARCH=14`, `DOWN=27`, `UP=40`; icons are 8x8 drawn at `+2`
(`lunar:icons/assets/magnifying-glass-12x12.png`, `arrow-down-17x17.png`,
`arrow-up-17x17.png`). Button background = chat text background (or `chatSearchButtonColor`),
hover `0x33FFFFFF`, disabled icon `0x60FFFFFF`. Active search paints a red diagonal slash
(10 one-pixel steps, `0xFFFF5555`).

- Result counter at `x = W-43-fontWidth(text)`, `y = H-27+2`; red `0xFFFF5555` when the
  query is empty, else white.
- Highlight rectangles (`#omrggdbmuaovvb`): match span `[x1,x2)`; UNDERLINE fills
  `[y+8, y+9)`, BACKGROUND fills `[y-1, y+8)`.
- Non-matching messages dim to **0.18** alpha multiplier (`#qetelloltsziqp`), only when
  `chatSearchDimOtherMessages` and the query is non-empty.

### 2.5 Line storage, caps and scroll `[LOCAL]`

- Per drawn line list: hard cap **500** entries while not scrolled / not searching / not on a
  tab (`jloveddphwmcgc#kvlakuiapnawwd`, `var2 = 500`); the full list is restored on scroll.
- Per tab message history: **8192** when `unlimitedChat` (default true), else 100
  (`amhlxjoxpxuczg#xkrrmujyurijdc`); trim also keeps a working set of 100 (2048 when
  `unlimitedChat`) around the oldest drawn line (`jbdqzgzjhfdbtu#cffbiyguzpthdq`).
- Displayed line budget from `#fyezzyopovypfu`: 10000 singleplayer (`longChatSingleplayer`),
  256 on Hypixel (`modernChatLengthHypixel`), else the vanilla value `[INFERRED]` (100).
- Chat-head map cap: `vmbwotcjtxnppe() = max(1000, 8192) * 5 / 4 = 10240` ids.
- Wheel scroll: `7` lines per notch, `1` with Shift (`uciuftploglsyt#cjzvyymixbrhoi`);
  `chatPeekScrolling` gates it. Scroll resets when the chat screen closes
  (`#gkdfpzkqsnydzu` -> `bridge$resetChatScroll`).
- Smooth chat: `smoothChatSpeed` 1..10 maps to lerp `0.001..0.01`
  (`amhlxjoxpxuczg#sjrtfsnxtvzlxg`); input field opacity 0..10 (default 5) maps to `0..2`
  (`uciuftploglsyt#wxcjsmizimrqwa`, both via `mlrchuglmitnky.jwpkeylzqbzlmq`).

### 2.6 Colours `[LOCAL]`

| Value | ARGB | Use |
|---|---|---|
| `-1` | `FFFFFFFF` | active tab text peak, enabled icon |
| `-96` | `FFFFFFA0` | active tab text trough, hovered tab |
| `-6250336` | `FFA0A0A0` | idle tab text |
| `872415231` | `33FFFFFF` | tab / button hover overlay |
| `-1228219` | `FFED4245` | unread badge |
| `-43691` | `FFFF5555` | close-x hover, empty search counter, SEARCH slash |
| `-8355712` | `FF808080` | idle close-x |
| `-2139062144` | `80808080` | input placeholder text |
| `1627389951` | `60FFFFFF` | disabled search icon |
| `553648127` | `20FFFFFF` | picker-button hover background |
| `-855638017` | `CCFFFFFF` | picker emoji idle |
| `1728053077` | `66FFFF55` | default search background highlight |
| `-171` | `FFFFFF55` | default search underline |

Chat line text colour = `(alpha << 24) | 0xFFFFFF` where `alpha` is the tab/search background
alpha (`cdzdjetwkvytkd#qvhmzsoouiraqh`).
---
## 3. Emoji

`[LOCAL]` Font definition `assets/lunar/font/emoji.json`: **8 bitmap providers**, each
`{"file":"lunar:font/emoji_<n>.png","height":8,"ascent":7,"chars":[16 rows x 16 chars]}`.
Sheets are `assets/lunar/textures/font/emoji_<0..7>.png`, all **512x512 RGBA8** (verified
from PNG IHDR). 16x16 grid -> 32x32 px per cell, drawn at 8x8 (1/4 scale), ascent 7.

- Glyph code points are Private Use Area from **U+E000**: sheet `n` covers
  `U+E000+256n .. +255`; column `= (cp % 256) % 16`, row `= (cp % 256) / 16`.
  `emoji.json` lists them in that exact order.
- `apnuxpmezxerdn#oegvfyqwpsxrpj` reads `assets/lunar/emoji/shortcodes.json`. Sections:
  `twemoji` (17.0.3), `emojibase` (17.0.0), `shortcodes` (**1912** name -> glyph),
  `unicodeAll` (**1377** glyph -> unicode), `unicode` (56 legacy), `unicodeModern`
  (1377, used when `Ref.MC_VERSION >= 17`), `characters` (1328 unicode -> glyph),
  `textSymbols` (49 glyphs that are safe as plain text). Highest used glyph is
  `U+E74C` (1869 distinct, fits 8 sheets of 256).
- Shortcode regex: `:([A-Za-z0-9_+-]+):` (`apnuxpmezxerdn#bktphwtzwddpba`).
- Unicode matching (`yqsgumctyrjkks#rbzqfolzhphdhx`) builds a character-class regex from
  `characters`, appends `\uFE0F?` and skin tones `U+1F3FB..U+1F3FF`; the functor strips
  trailing variation selectors / skin tones before looking the base glyph up.
- The transformer emits `Component.text(glyph).font(Key.key("lunar","emoji"))
  .color(NamedTextColor.WHITE).shadowColor(ShadowColor.none())` (`#mftkrujcrkwntg`).
  So emoji are ordinary `avn` text with a font swap - no custom vertex path.
- `chatEmojiUnicodeOnly` restricts conversion; `chatEmojiConvertShortcodes` (default true)
  enables it; `chatEmojiSendShortcodes` converts glyphs back to `:name:` on send
  (`yyvachggocozav#mzgkkloxkorloa`). Emoji active only when `MC_VERSION >= 7` and the font
  extracted (`uaejxopbmdtoqb#isActive`, `uclzwlvutkwych#isAvailable`).
- Font extraction target: `<gameDir>/emoji-font/assets/lunar/font/emoji.json` plus
  `textures/font/emoji_<n>.png` for every sheet present; deletes
  `assets/minecraft/font/{default,uniform}.json` so vanilla font providers do not shadow it
  (`uclzwlvutkwych#llusaapdtbruxk`).
- Picker button: 12x12 at `(2, H-2-12)` for LEFT or `(W-2-12, H-2-12)` for RIGHT, glyph 8x8
  at `+2`, UV `0.0625` (1/16) cell, colour white on hover else `0xCCFFFFFF`
  (`vkakxigzrwqbcg#nxuqpcaddqcupu`). Click opens the `emojiPicker` screen.
- Emoji search (`rrlognwswbtqwe#wqpgwzhjheyzyq`): tiers 0 exact, 1 prefix, 2 after `_`/`-`,
  3 substring (min 3 chars); sort tier, then usage desc, then a curated ~105-entry order;
  limit **20**. `chat_emoji.json` stores `uses` and `favorites` (`qcowcztsagudtj#save`).
---
## 4. Mentions, highlights, filters, search, profanity

**Mentions** `[LOCAL]` (`ppsxwuxgaosxhc#iripvmvhccodmb`). Options `chatPing` (default true),
`chatPingSound` (default `minecraft:random.orb`; `minecraft:entity.experience_orb.pickup` on
newer MC), `chatPingExactMatch` (default false, hidden when sound is `none`).
Match against `Ref.player().getName()` and the account nickname; exact mode uses
`doesComponentContainWord`, loose mode `doesComponentContain`. Suppressed for lobby messages
containing `"spooked into the lobby!"`, `"joined the lobby!"`, `"has joined"`, and for the
message that repeats the last pinged name (`utgvgoufhdjgya` cleared -> no ping). Sound plays
through `ixeovkyjwepmep.rlzgctcsgqzvfd(sound, mod)`.

**Name highlighting** `[LOCAL]` (`hcqascfnemlxdi#oidurnfrttvofh`): `chatNameColor`
(default OFF) plus bold/italic/underline/strikethrough/obfuscated; replaces every literal
occurrence of the player name via `ComponentTransformer.replaceLiteral`.

**Channel filters** `[LOCAL]` (`rgilyhosqgvrlc`): `shortChannelNames` rewrites
`^Party` -> `P`, `^Guild >` -> `G >`, `^Friend >` -> `F >`, `^Officer >` -> `O >`;
`removeLobbyStatuses`; `removeGuildMotd` (default true, collapses a 5-line AQUA block);
`hideTeamChat`, `hideGuildChat`, `hidePartyChat`, `hideShout`, `hideSpectatorChat`,
`hideJoinMessages`, `hideLeaveMessages`, `hidePrivateMessages`,
`hideSoulWellAnnouncements`, `hideMysteryBoxAnnouncements`. Join/leave match
`joined\.$` / `left\.$` in YELLOW; team chat uses `.*\[TEAM] .*: .*`, other servers `.*: .*`.

**Search** `[LOCAL]` (`ejgdrqkhziuoxz`): keybind default `F`; `chatSearchKeybindOutsideChat`
(default true) opens chat and enters search; `chatSearchOperators` (default true) enables
`xlqulgqzsevbsw` query syntax (terms, quoted groups, `-` negation); `chatSearchCaseSensitive`
(default false); `chatSearchOnlyShowMatches`; `chatSearchDimOtherMessages` (default true);
`chatSearchHighlightStyle` default BACKGROUND; colours in §2.6. Input is debounced at
**150 ms** (`#nxuqpcaddqcupu`), ESC restores the previous text and cursor, Enter/Tab/Up/Down
step results (`#jfhugfazeyqfpz`), and the typed query is kept per chat screen.

**Profanity** `[LOCAL]` (`oxtclneydiyyuc`, resource `cshcrrpvgblxcz#init`): option `profanity`
= `OFF|NORMAL|HIGH|CUSTOM` (default OFF), `stopProfaneMessages` cancels instead of masking.
Built-in resource `lunar:profanity/profanity_filter.json` has `regex{normal:11, high:72}` and
`words{normal:14, high:34}`, compiled with flags `2` (CASE_INSENSITIVE|UNICODE_CASE), words
wrapped as `\b(w1|w2|...)\b`. Matches are replaced by `"*".repeat(match.length)`
(`ComponentTransform.textFunctor`). `CUSTOM` uses `<profileDir>/profanity_filter.txt`, one
literal per line, joined as `((w1)|(w2)|...)`; `openFilter` opens the file,
`reloadFilter` re-reads it and toasts `Reloaded custom filter!`.

**Stacking** `[LOCAL]` (`xzxmacmreuzkdq#iripvmvhccodmb`): `stackMessages`,
`stackMessagesTimeBased` (default true), `timeBasedStackMessagesTimeframe` (10 s, 1..60),
`chatStackIgnoreBlank`, `chatStackIgnoreBreak` (lines of only spaces, `-` or `▬`).
Consecutive equal `Component`s get a gray ` [xN]` suffix and the previous line is deleted by
Lunar id; time-based mode deletes + re-adds the older line.

**Popups** `[LOCAL]`: store capped at 20, displayed `chatPopupsMaxShown` (default 5, 1..10),
duration `chatPopupsDurationSeconds` (default 15, 5..60) when `chatPopupsOverrideDuration`,
position `chatPopupsPosition` (default `TOP_CENTER`, enum `topCenter,topLeft,topRight,
bottomLeft,bottomRight`), keybinds Y/N/X for options 1/2/3 and X to dismiss, sound default
orb. Parsers cover friend/party/guild/duel requests (defaults 300/60/300/60 s) and
Essentials `/tpaccept` (120 s), and read the real timeout out of the message when present.
---
## 5. Chat input

`[LOCAL]` The input field itself is the GuiChat bridge (`ntvqapeqbmmokb`) - Lunar's jar
contributes tab logic and overlays around it:

- Per-tab prefix (`nmcvfunzagpggg#hktmkjqwkmplcv`): PM tab `/r `, player tab `/msg <name>`,
  custom tab's `chatTabCustomInputPrefix`. Prefix is applied on send when the typed text
  equals the box content, and the max input length is reduced by the prefix length
  (`#taaofydneaorcy`).
- Tab switching: `chatTabsSwitchKeybind` (default TAB) cycles; `1..9` select the nth tab;
  `chatTabsSwitchKeybindOutsideChat` allows it with the chat closed. On switching away from
  a player tab, `chatTabCloseOnSwitch` can close it.
- `chatTabsRememberTab` (default true) restores the last tab when chat reopens; otherwise
  it snaps back to ALL (`#rbpvagltrfeqam`).
- PM recipient lock: `chatTabLockRecipient` (default true) keeps the last PM partner as the
  `/r` target while the chat screen instance is unchanged (`#eoigvlskfbxjbd`).
- Command aliases (`jffjothpxanyqy#nayqdkistjywlp`): any typed `/alias ...` is rewritten to
  `/command ...` before send, with per-alias case sensitivity and loop prevention.
- Emoji insertion: picker writes through `bridge$insertText(glyph)` after checking
  `bridge$getInputMaxLength` (`rfytxbuwsvnyas#hqcuhtorxqbckw`).
- Search overlay steals the input while active, stores `chatSearch` text separately, and
  restores the draft on ESC (`ejgdrqkhziuoxz#vkwfhwtvvysdmf`, `#esoafesddfzwxl`).

`[INFERRED]` / not in jar: **input history**, **tab completion**, **multi-line** and
**saved drafts** are vanilla GuiChat behaviour - grepping the whole class set for
`sentMessages`, `chatHistory`, `historyIndex`, `tabComplete`, `multiline` and `savedDraft`
returns no Lunar chat class. Lunar contributes the prefix/length adjustment above, not a history store.
---
## 6. Match it - 10 items for the Ojbs build

| # | Lunar behaviour | Evidence | Where we put it |
|---|---|---|---|
| 1 | Tab strip 12 px tall at `[H-27,H-15)`, tab `round(w)+7`, 2 px gaps, 11 px arrows, 4 px label inset | `cdzdjetwkvytkd#zjqupbrbwsdlfz`, `#hksknrdnrghfaa` | `OjbsScreen` chat tab strip |
| 2 | Row alpha `tabAlpha*(chatOpacity*0.9+0.1)`, skip `<=3`; text `alpha<<24\|0xFFFFFF`, idle `FFA0A0A0`, hover `FFFFFFA0`, unread `FFED4245` | `#qvhmzsoouiraqh`, `#bybxlotgkidpre` | `OjbsScreen` colour block |
| 3 | 8x512 emoji sheets, 16x16 grid, 8x8 glyph, ascent 7, PUA base `U+E000` | `emoji.json`; PNG IHDR | `OjbsHelper` text draw + font assets |
| 4 | Shortcode regex `:([A-Za-z0-9_+-]+):`, `\uFE0F?` + skin-tone trimming, unicode<->shortcode maps | `apnuxpmezxerdn#bktphwtzwddpba`, `yqsgumctyrjkks#rbzqfolzhphdhx` | `ojbs-core::chat_patterns` (new emoji kind) |
| 5 | Mention match: loose `contains` vs exact `containsWord`, self-name exclusion, lobby-join suppression | `ppsxwuxgaosxhc#iripvmvhccodmb` | `chat_patterns` + agent chat hook |
| 6 | Stacking: merge equal lines, gray ` [xN]`, 10 s window, ignore blank and `---`/`▬` lines | `xzxmacmreuzkdq#iripvmvhccodmb`, `#lzdahpaunupmdz` | `chat_patterns` |
| 7 | Profanity: two tiers, `\b(...)\b`, case-insensitive, mask with `*` x length, optional cancel | `oxtclneydiyyuc#dbkniqevupcimt`, `cshcrrpvgblxcz#init` | `chat_patterns` |
| 8 | Search: 150 ms debounce, dim non-matches to 0.18, background/underline highlight, F key | `ejgdrqkhziuoxz#nxuqpcaddqcupu`, `vqsigvypmsrogi#omrggdbmuaovvb` | `OjbsScreen` search overlay |
| 9 | Tab routing: sender patterns (vanilla + Hypixel PM), `/r ` and `/msg <name>` prefixes, max input length reduced by prefix | `nmcvfunzagpggg#nvrjunmbqtfnue`, `#taaofydneaorcy` | `OjbsHelper` |
| 10 | Channel filters: `Party >`->`P`, `Guild >`->`G >`, hide team/guild/party/shout/spectator/PM/join/leave, MOTD collapse | `rgilyhosqgvrlc#lsewyiitlycasu`, `#yowdylscquqdgn` | `chat_patterns` + chat config |
---
## 7. Evidence and coverage

- All class roles above come from decompiled source, not names: `[LOCAL]` at
  `%TEMP%\lunar-chat-src2` (Vineflower 1.11.1 on the Lunar JRE 17).
- Exact numbers were read from bytecode constants (`200`, `500`, `8192`, `10240`, `27`, `15`,
  `4`, `11`, `12`, `0.18`, `0.0625`, `1912`, `1377`, `1328`, `169/65039/127995..127999`,
  `57344`).
- `[INFERRED]` claims: `chatBottom == 27` while chat is open; per-line height and wrapping;
  the exact meaning of `chatHeight` (used as a gate for showing tabs above chat on 1.8 and
  registered as a chat-height service via `tvmezeskvgcnti`); `fyezzyopovypfu` being called
  from the patched renderer.
- Not in the jar: `GuiNewChat`'s layout loop, vanilla `GuiChat` history/completion, and the
  final chat-line compositor. They ship inside the patched Minecraft, so this report can
  only pin their Lunar-side inputs (bridges + mods) - which it does.
- Live settings corroboration: `Default/mods.json` has `CHAT` (`panelIndex 26`) with
  `CHAT_TABS_CHILD.CHAT_TAB_CUSTOM.tabs = []`; the `hypixel_skyblock` profile sets
  `stackMessages: true`, `timeBasedStackMessagesTimeframe: "60"`, `copyChat: true`.
