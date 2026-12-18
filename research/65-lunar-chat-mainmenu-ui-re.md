# 65 · Lunar chat, main-menu, server-ping and settings UI (implementation-grade)

Read-only research. One new file only; no repo code, no other docs touched.

Sources read for this doc:

| Tag | Source |
|---|---|
| `[SRC]` | Reversal tree `%TEMP%\swarm\web\Lunar-Client-Reversal\src` (Lunar 2.22.35): `main/java/com/moonsworth/lunar/...`, `reference/java/com/moonsworth/lunar/...`, `main/java/net/minecraft/...` |
| `[JAR]` | Installed 2.23.41 classes at `%TEMP%\lunar-re` (class names obfuscated; role names from prior decompiles) |
| `[PRIOR]` | `research/29`, `30`, `31`, `35`, `46` |
| `[OURS]` | This repo: `java/ojbs-helper/src/{OjbsScreen,OjbsHelper,OjbsWorld}.java`, `crates/ojbs-launch/src/gui/{app,servers,theme}.rs`, `crates/ojbs-proto/src/status.rs`, `crates/ojbs-core/src/{chat_patterns,commands}.rs`, `crates/ojbs-agent/src/{lib,render}.rs`, `crates/ojbs-launch/src/packaging.rs` |

Obfuscated names are quoted as-is. `class#method` notation. Every number below is read from the named file unless it is marked `[PRIOR]` or `[INFERRED]`.

**Why this doc exists next to 29/30/31/35.** The earlier chat doc could only see Lunar's bridge interfaces because `GuiNewChat` ships inside the patched Minecraft jar. This tree contains the actual mixin and feature sources, so the chat pipeline, render maths and every chat option are now readable end to end. Main menu and ping likewise gain a Java-side layer that 30 and 31 did not have. 35 already covers the settings Web UI; its section here is only the Java shell and the delta.

---

## 0. Where the gaps are

| Surface | Lunar has | We have `[OURS]` | Size |
|---|---|---|---|
| Chat overlay (tabs, filters, stacking, timestamps, heads, search, popups, buttons) | a full product (§1) | pattern engine only (`chat_patterns.rs`); no chat UI | **L** |
| Main menu shell | Java host + WebOSR HTML + themes + panorama (§2) | Rust launcher Home screen; no in-game main menu | **L** |
| Server list ping visuals | vanilla row + Lunar timeout/pin/drag (§3) | `ojbs-proto::status::ping` exists; launcher list has no ping column | **M** |
| Settings screen | 26-page settings tree in a 492x303 panel (§4) | flat Settings tab in `OjbsScreen` | **S-M** |

---

# 1. CHAT

## 1.1 Class map `[SRC]`

| Class | Role |
|---|---|
| `net.minecraft.client.gui.GuiNewChat` | Patched vanilla chat list. Owns `sentMessages`, `chatLines`, `drawnChatLines`, `scrollPos`, `isScrolled`. |
| `net.minecraft.client.gui.ChatLine` | One drawn line: `updateCounterCreated`, `IChatComponent`, `chatLineID`. |
| `net.minecraft.client.gui.GuiChat` | Input screen: `inputField` at `(4, height-12, width-4, 12)`, max length 100, autocomplete, sent history. |
| `client.mod.misc.chat.Chat` | The `CHAT` module. Owns every option and the five sub-features. |
| `framework.feature.chat.Chat` | Player-head/skin tracker keyed by Lunar message id (`Int2ObjectLinkedOpenHashMap`, cap 1200). |
| `framework.feature.chat.Chat2` | Emoji: shortcode/unicode ↔ glyph, font `lunar:emoji`, 20-suggestion search. |
| `framework.feature.chat.Chat3` | Message stacking (`[xN]`, time window). |
| `framework.feature.chat.Chat4` | Profanity filter + own-name restyle + `disableChat`. |
| `framework.feature.chat.Chat5` | Hover image preview: URL whitelist, 1 daemon thread, 10-entry cache, 5 min access expiry. |
| `framework.feature.chat.ChatMessageStacker`, `ChatFilter`, `ChatPlayerTracker`, `ChatImagePreview` | Modern-MC twins of Chat3/4/Chat/5; same logic, Adventure event instead of bridge event. |
| `mod.misc.chat.ChatCommandAliases` | `/alias ...` → `/command ...` rewrite. |
| `network.apollo.ChatApolloHandler` | Server-pushed chat buttons (and live chat messages by Lunar id). |
| `bridge.GuiNewChatBridge` | `bridge$addMessage`, `bridge$addMessageWithLunarId`, `bridge$deleteMessageByLunarId`, `bridge$getMessageContentByLunarId(id)`, `bridge$getChatOpen`, `bridge$getLunarId`, `bridge$clearChatMessages`, `bridge$rescaleChat`, `bridge$messageAddedByApollo`; default title `"New Chat"`. |
| `legacy.mixin.GuiNewChatMessageMixin` | The render/ID/head/lift/cap mixin (§1.3). |
| `legacy.mixin.GuiNewChatMixin`, `...Mixin2` | Lunar-id stamping, delete/clear, `getChatComponent` hooks. |
| `legacy.mixin.GuiChatEventsMixin` | Input alpha, hover suppression, send event, max length, peek. |
| `client.chat.ConversationManager` / `Conversation` / `ChatMessage` | Friend/group **conversation** system (social chat), not the in-game chat overlay. Do not port as chat UI. |
| `apollo.chat.v1.ChatTab`, `ChatButton`, `ChatPopup`, `ChatPopupOption` | Server-driven chat UI models (§1.4-1.5). |

## 1.2 The inbound message pipeline

`Chat` registers its handlers in the constructor `[SRC]`:

```java
handle(EventChatMessageLegacy.Data.class, this::method8);      // chat features
handle(EventChatMessageLegacy.Data2.class, ... field69);        // profanity/filter twin
handle(EventChatSendLegacy.class, this::method7);               // alias rewrite
handle(EventComponentMessageLegacy.class, this::method10);      // copy-chat click
handle(MarkerInputEvent.class, this::method1);                   // right-click copy
```

`Chat#method8` is the order of operations, and it is the spec for our pipeline:

1. **Marker notify bypass** — if the Markers mod is enabled and notifying chat, skip everything.
2. **Profanity/filter** (`Chat4#method1`): own-name restyle → profanity mask → `disableChat` cancel.
3. If the line was not consumed:
   - `disableChat` (`field22`) → cancel the message.
   - `chatPingSound` (`field33`) → mention detection + sound (`Chat#method9`).
   - `method26()` (emoji active) → `Chat2#method1` transform.
   - `chatTimestamps` (`field37`) → `Chat#method13` prepends the timestamp component.
   - `stackMessages` (`field14`) → `Chat3#method1`.
   - `method24()` (chat heads active) → player-head tracker `Chat#method1`.
4. `GuiNewChat` turns the component into `ChatLine`s and draws them.

### 1.2.1 Mention / ping sound `[SRC]`

```java
// Chat#method9
var3 = field34.get()                                  // chatPingExactMatch
   ? AdventureTextBridge.doesComponentContainWord(component, player.getName(), nickHider.name)
   : AdventureTextBridge.doesComponentContain(component, player.getName(), nickHider.name);
if (var3 && !AdventureTextBridge.doesComponentContain(component, field10)) {
   mc.getSoundHandler().playSound(field9);             // lunar sound
}
```

- Sound: `minecraft:random.orb` on 1.8 (`entity.experience_orb.pickup` on newer).
- Lobby suppress list (`field10`): `"spooked into the lobby!"`, `"joined the lobby!"`, `"has joined"`.
- Repeating the same pinged name is suppressed by clearing `field12` when the last name is seen again.
- Exact mode is a word match; loose mode is a substring match.

### 1.2.2 Stacking `[SRC]` (`Chat3#method1`)

```java
long window = chat.method34().get() * 1000L;   // timeBasedStackMessagesTimeframe, seconds
removeIfValue(map, data -> data.method2(window));
// ignore filters
if (chatStackIgnoreBlank  && text.isEmpty()) return;
if (chatStackIgnoreBreak  && isOnly(' ', '-', '▬')) return;

Data data = map.get(component);
if (component.equals(last)) {
   int n = data != null ? data.bump(id) : ++count;
   event.replace(component.append(Component.text(" [x" + n + "]")
        .style(Style.empty().color(NamedTextColor.GRAY))));
   event.markChanged(true);
} else {
   last = component; count = 1;
   if (chatStackTimeBased.get()) {              // stackMessagesTimeBased
      if (data != null) {                       // time-based mode
         chatGui.deleteMessageByLunarId(data.id);
         int n = data.bump(id) + (count - 1);
         event.replace(component.append(Component.text(" [x" + n + "]")...));
         map.put(component, data);
      } else map.put(component, new Data(id));
   }
}
```

`Data` holds `stackSize`, `timestamp = System.currentTimeMillis()`, `id`. Default window 10 s (range 1..60).

### 1.2.3 Timestamps `[SRC]` (`Chat#method13`)

Pattern built in `method13()`:

```
12h: "h:mm"  + (showSeconds ? ":ss" : "") + (showAmPm ? " a" : "")
24h: "HH:mm" + (showSeconds ? ":ss" : "") + (showAmPm ? " a" : "")
```

Component = `[` (bracketsColor) + time (timestampColor) + `]` + space, then italic/bold decorations, prepended to the line. Defaults: `chatTimestamps=false`, `timestampColor=GRAY`, `showBrackets=true`, `bracketsColor=GRAY`, `twelveHourClock=true`, `showAmPm=false`, `showSeconds=false`, `timestampItalics=true`, `timestampBold=false`.

### 1.2.4 Own-name restyle `[SRC]` (`Chat4#method1`)

If `chatNameColor != OFF` or any of bold/italic/underline/strikethrough/obfuscated is on, every literal occurrence of the player name is replaced by a styled copy (`ComponentTransformer.replaceLiteral(name, styled)`).

### 1.2.5 Emoji `[SRC]` (`Chat2`)

- Shortcode regex `:([A-Za-z0-9_+-]+):`.
- Unicode regex is built from the `characters` map, plus `\uFE0F?` and skin tones `U+1F3FB..U+1F3FF`; trailing variation selectors/skin tones are stripped before lookup.
- Glyph rendering: `Component.text(glyph).font(Key.key("lunar","emoji")).color(WHITE).shadowColor(ShadowColor.none())`.
- Sending converts glyphs back to `:name:` with a length budget `Math.max(256, text.length())`.
- Font extraction: `emoji-font/assets/lunar/font/emoji.json` + `textures/font/emoji_<n>.png`; deletes `assets/minecraft/font/{default,uniform}.json`.
- Suggestion list: `Chat2#method5(prefix)` returns at most **20** `:name:` → glyph pairs.
- Asset numbers (8 sheets, 16x16 grid, U+E000 base, 1912 shortcodes) are in `research/29` §3 `[PRIOR]`.

### 1.2.6 Hover image preview `[SRC]` (`Chat5`)

| Constant | Value |
|---|---|
| Downloader | 1 daemon thread, `"Hover Image Preview Downloader #%d"` |
| Cache | max 10 entries, expire after access 5 min, soft values |
| Texture | `lunar:hover_image` |
| URL regex | `https://[^\s"']+` |
| Default hosts | `lunr.pics, imgur.com, i.imgur.com, discordapp.com, discordapp.net, media.discordapp.net, hypixel.net, prnt.sc, ibb.co, wixmp.com, fbcdn.net, cdninstagram.com, redd.it, gyazo.com, twimg.com, mcstats.com, lunarclientcdn.com, moonsworth.store` |
| Hover animation | `HoverAnimation(250L)` |
| Min/max size | `minImageSize` 0..100 (default 0), `maxImageSize` 0..100 (default 30); Shift expands toward max |
| Request | `GET`, `Accept: image/*`, `User-Agent: LunarClient-Java` |

`lunr.pics/x` → `lunr.pics/i/x.png`; `imgur.com/x` → `i.imgur.com/x.png`. Position clamps to the screen and to `[0, screenHeight - imageHeight]`. Ctrl cycles through multiple URLs in the hovered line.

## 1.3 Render model `[SRC]` (`GuiNewChatMessageMixin`)

### 1.3.1 Base metrics

| Thing | Value | Source |
|---|---|---|
| Line height | `fontRenderer.FONT_HEIGHT` = **9** | `GuiNewChat#getLineCount` = `chatHeight / 9` |
| Chat width | `calculateChatboxWidth(chatWidth)` = `scale*(320-40)+40` | `GuiNewChat` |
| Chat height | `f(s) = s*(180-20)+20`; focused uses `chatHeightFocused` (default 1.0 → 180), unfocused uses `chatHeightUnfocused` (default 0.5 → 100) | `GuiNewChat` |
| Defaults | `chatWidth=1.0`, `chatHeightFocused=1.0`, `chatHeightUnfocused=0.5`, `chatScale=1.0`, `chatOpacity=1.0` | `GameSettings` |
| Default lines | 20 focused / 11 unfocused | derived |
| Origin | `translate(2, 20, 0)` then `scale(chatScale)` | vanilla `drawChat` |
| Line cap | 100 → **1000** when `unlimitedChat` | `@ModifyConstant(constant = intValue = 100)` |
| Wheel | 1 notch, x7 unless Shift | `GuiChat#handleMouseInput` |
| Input box | `(4, H-12, W-4, 12)`, max 100 | `GuiChat#initGui` |
| Input backing | `drawRect(2, H-14, W-2, H-2, 0x80000000)` | `GuiChat#drawScreen` |

### 1.3.2 Per-line fade and alpha (vanilla loop, Lunar alpha redirect)

```java
int age = updateCounter - line.getUpdatedCounter();
if (age < 200 || open) {
    double d = age / 200.0; d = 1.0 - d; d *= 10.0;
    d = clamp(d, 0.0, 1.0); d *= d;
    int a = (int)(255.0 * d);
    if (open) a = 255;
    a = (int)(a * f);                 // f = chatOpacity * 0.9F + 0.1F
    if (a > 3) {
        drawRect(0, -i*9 - 9, width + 4, -i*9, a / 2 << 24);
        fontRenderer.drawStringWithShadow(text, 0, -i*9 - 8, 0xFFFFFF + (a << 24));
    }
}
```

- `chatBackgroundOpacity` (default 1.0, range 0..1) multiplies the per-line background alpha and the big background fill: `(int)(opacity * vanillaAlpha) << 24`.
- The big background fill (`lunar$drawChat$getChatOpen`) is `drawRect(0, lifted ? -12 : 0, ceil(chatWidth/scale)+4, bottom, (int)(127F * opacity) << 24)`.
- `chatShadow` (default true) decides whether text is drawn with shadow in the text path (`LcuiScreen`'s `method19(..., shadow)`).

### 1.3.3 Smooth chat (`smoothChat`, default true; `smoothChatSpeed` 1..10, default 3)

```java
percent += speedLerp * deltaMs;          // speedLerp = map(speed, 1..10 -> 0.001..0.01)
percent = clamp(percent, 0, 1);
eased   = 1 - (1 - percent)^4;           // ease-out quart
if (smoothChat && !isScrolled)
    translate(0, (9F - 9F * percent) * chatScale, 0);
```

New lines start 9 px low and rise; each drawn line's alpha is multiplied by `eased` while it is among the newest `newLines` (`newLines = splitText(...).size()-1` captured at `setChatLine` HEAD).

### 1.3.4 Chat lift (`chatHeight`, default false)

When the option is on (or Apollo's Chat module asks), the whole chat and its hit test move up **12 px**:

```java
translate/rect/hover y' = y - (lifted ? 12 : 0)
```

### 1.3.5 Chat heads (`chatHeads`, default false; `chatHeadsFetchUnknown`)

- Head drawn only on the top line of a multi-line message: `next.lineId != this.lineId`.
- 8x8 face at `(x, y-1)` plus 8x8 hat overlay from the 64x64 skin (`LcuiScreen#method50` draws UV `(8,8)` then `(40,8)`), shadow pass at +1 with darkened colour.
- Text is shifted right **12 px** and the wrap width is reduced by 12.
- Head lookup: `framework.feature.chat.Chat#method5(lunarId)` (modern twin `ChatPlayerTracker#method5`); the tracker parses a name out of the message (`[A-Za-z0-9_]{3,16}`, ignore after column 40, rank/prefix heuristics, 1200-entry cap).
- Only when `chatHeads` and `MC_VERSION != 6`; hover width compensation adds 12.

### 1.3.6 Scrollbar (vanilla, inside the chat matrix)

```
total  = lines.size()*9 + lines.size()
shown  = drawn*9 + drawn
pos    = scrollPos * shown / total
thumb  = shown * shown / total
x: 0..2 and 2..3
colour = (isScrolled ? 0xCC3333 : 0x3333AA) | ((pos>0 ? 170 : 96) << 24)
        0xCCCCCC | (same alpha) for the 1 px highlight
```

### 1.3.7 Line IDs and deletion

- Every `ChatLine` carries a `lunarId`. Apollo lines get the server id and `addedByApollo=true`; local lines get an incrementing `impl$idCounter` starting at 1.
- `deleteMessageByLunarId(id, apolloOnly)` removes from both `chatLines` and `drawnChatLines` with a predicate on id + flag.
- `bridge$getMessageContentByLunarId(id)` is what copy-chat and image preview read.
- Hovering a line records its id (`Chat.method83(id)`), used by Ctrl+C copy.
- `noCloseMyChat` (default true) cancels `clearChatMessages(true)`.

## 1.4 Chat tabs

The tab classes are obfuscated in `[JAR]`; geometry below is from `research/29` §2.2-2.3 `[PRIOR]`, re-used here because it is the only measurement of the strip and the source tree does not contain the tab package.

### 1.4.1 Geometry `[PRIOR 29]`

```
CHAT_TAB_ROW_TOP = 27      // row is [H-27, H-15), 12 px tall
INPUT_TOP        = 15      // input line starts at H-15
TEXT_INSET       = 4
ARROW_WIDTH      = 11
tabWidth         = 4 + round(fontWidth(name)) - 1 + 4   // round(w) + 7
playerTabWidth   = tabWidth + 9                          // close "x"
gap              = 2
startX           = 2
rightLimit       = W - (chatSearchOpen ? 44 : 2)
```

- Hit test: `y >= H-27 && y < H-15 && !suggestionOverlayVisible`.
- Overflow arrows are 11 px at `x=start` and `x=right-11`; the strip shrinks by 13 on each side; clicking scrolls one tab.
- Label at `(x+4, y+2)`; tab rect `[y, y+12)`.
- Active tab pulse: 1200 ms span, 300 ms period, squared easing, `0xFFFFFFFF` ↔ `0xFFFFFFA0`.
- Player-tab close at `right-8, y+2`; idle `0xFF808080`, hover `0xFFFF5555`.
- Unread dot: filled circle r=2 at `(right-1, y+1)`, `0xFFED4245`.
- Hover overlay `0x33FFFFFF`.
- Background alpha `tabAlpha * (chatOpacity*0.9+0.1)`; skip when `<= 3`.
- Text: active `-1`, hovered `-96`, idle `-6250336`.

Two fade modes: outside-chat, 200-tick fade (`a = clamp((1-age/200)*10,0,1); alpha=a*a`); chat-open, `a = clamp(min(age/5, (100-age)/20), 0, 1); alpha=a*a`.

### 1.4.2 Tab model `[SRC]` proto + `[PRIOR 29]`

`apollo.chat.v1.ChatTab` getters (extracted from the class constant pool): `id`, `displayName`, `patterns` (repeated), `inputPrefix`, `hideFromAll`, `tooltip`, `backgroundColor`.

Client tab types from `[PRIOR 29]`:

| Type | Routing |
|---|---|
| `ALL` | every message |
| `PM` | private messages |
| player tab | per-sender tab, opened from chat |
| custom rule | wildcard patterns, `-` negation, optional per-tab settings |

Tab manager behaviours `[PRIOR 29]`: per-tab input prefix (`/r ` for PM, `/msg <name>` for player, `chatTabCustomInputPrefix` for custom); prefix is applied on send and the max input length is reduced by its length; `chatTabsSwitchKeybind` (default TAB) cycles; `1..9` select the nth tab; `chatTabsSwitchKeybindOutsideChat`; `chatTabsRememberTab` (default true); `chatTabCloseOnSwitch`; `chatTabLockRecipient` (default true).

Creation/editing UX: custom tabs live in the settings list `CHAT_TAB_CUSTOM.tabs` (`[PRIOR 29]`, live `mods.json` shows `tabs = []`), and Apollo can push `DisplayChatTabsMessage`, `UpdateChatTabMessage`, `RemoveChatTabMessage`, `ResetChatTabsMessage` at runtime.

## 1.5 Apollo chat buttons and popups

### 1.5.1 Chat buttons `[SRC]` (`ChatApolloHandler`)

```java
public static final int field4 = 320;   // button width
public static final int field5 = 20;    // button height
private static final int field6 = 2;    // x
private static final int field7 = 16;   // bottom inset above input
private static final int field8 = 25;   // max buttons
private static final int field9 = 100;  // max buttons per message
float x = 2.0F;
float y = screenHeight - 16 - 20;        // H - 36
```

- Buttons stack upward; hit test runs top-most first (`for` from last to first).
- Cap: 25 live buttons, 100 processed per message; overflow logged as `"Dropped N invalid or over-cap chat buttons"`.
- Border colour `-43691` = `0xFFFF5555`, 1 px.
- Click dispatch: `runCommand` → `Rewindhandlers2.method3`; `openUrl` → `method4`; `clientAction` → `method5`.
- Only rendered when the current screen is a chat screen (`Bridge5Extension612`) and not bed chat, and `general.showServerChatButtons` is on (default true).

### 1.5.2 Popups `[SRC]` proto + `[PRIOR 29]`

`ChatPopup` getters: `id`, `titleAdventureJsonLines`, `displayTime`, `options`.
`ChatPopupOption` getters: `id`, `labelAdventureJsonLines`, and one-of `runCommand | openUrl | clientAction | selectChatTab`.

Client-side `[PRIOR 29]`: store capped at **20**; shown `chatPopupsMaxShown` default **5** (1..10); duration `chatPopupsDurationSeconds` default **15** (5..60) when `chatPopupsOverrideDuration`; position `chatPopupsPosition` default `TOP_CENTER` (`topCenter, topLeft, topRight, bottomLeft, bottomRight`); keybinds Y/N/X for options 1/2/3 and X to dismiss; default sound orb. Replies go back to the server as `ChatPopupResponseMessage` with a `Status`.

## 1.6 Input field

Vanilla `GuiChat` `[SRC]`:

- Field `(4, H-12, W-4, 12)`, max string length 100 (raised by Lunar, §1.6.1), no background drawing, always focused.
- Up/Down walk sent history (`sentMessages`), PageUp/PageDown scroll the chat by `lineCount-1`.
- Tab completes player names via `C14PacketTabComplete`.
- Enter sends and closes; Esc closes; mouse wheel scrolls chat (x7 unless Shift).
- `sentMessages` is in-memory only; no chat-history file exists in the source tree (§1.9).

Lunar additions `[SRC]`:

| Addition | Detail |
|---|---|
| Tab prefix | Prefix is prepended on send; max length reduced by prefix length (`[PRIOR 29]`). |
| Max length | `Chat#method24(singleplayer, len)`: 10000 when `longChatSingleplayer` and singleplayer; 256 when `modernChatLengthHypixel` and the brand is Hypixel; else vanilla. Applied to `GuiTextField#setMaxStringLength` and `C01PacketChatMessage`. |
| Server rule override | `ServerRuleModule.OVERRIDE_MAX_CHAT_LENGTH` can replace the cap. |
| Visibility toggle | `chatVisibilityKeybind` flips a hidden flag; hidden cancels `drawChat`; label shows `§aON` / `§cOFF`. |
| Peek | `chatPeekKeybind`: holding it opens the chat visually (`getChatOpen` returns true) without the input screen. |
| Input opacity | `inputFieldOpacity` 0..10 (default 5) maps 0..2; applied to the input backing rect (`GuiChatEventsMixin#lunar$applyChatAlpha`). |
| Emoji insert | Picker writes via `bridge$insertText` after checking max length. |
| Copy chat | Ctrl+C copies the hovered line; right-click cancels the click event when `copyChatRightClick`; debug modifier copies compact JSON. |
| Command aliases | `/alias ...` rewritten before send, case sensitivity per alias, loop prevention. |
| Apollo open/close packets | `PlayerChatOpenMessage` / `PlayerChatCloseMessage` sent on `initGui` / `onGuiClosed` when the enrichment module asks. |

## 1.7 Chat settings inventory `[SRC]` (`Chat#method2` + option fields)

### GENERAL page

| Key | Default | Range | Effect |
|---|---|---|---|
| `unlimitedChat` | true | bool | line cap 100 → 1000 |
| `modernChatLengthHypixel` | false | bool | 256-char cap on Hypixel |
| `longChatSingleplayer` | false | bool | 10000-char cap in singleplayer |
| `stackMessages` | false | bool | merge equal lines |
| `stackMessagesTimeBased` | true | bool | time-window stacking |
| `timeBasedStackMessagesTimeframe` | 10 | 1..60 s | stack window |
| `chatStackIgnoreBlank` | false | bool | do not stack empty lines |
| `chatStackIgnoreBreak` | false | bool | do not stack `-`/`▬` separator lines |
| `chatHeight` | false | bool | lift chat 12 px |
| `chatShadow` | true | bool | text shadow |
| `disableChat` | false | bool | cancel incoming chat |
| `noCloseMyChat` | true | bool | keep chat when the game clears it |
| `chatPingSound` | true | bool | mention sound |
| `chatPingExactMatch` | false | bool | word vs substring |
| `chatHeads` | false | bool | player-head avatars (needs `refreshChat`) |
| `chatHeadsFetchUnknown` | false | bool | resolve unknown senders |
| `chatEmoji` | true | bool | emoji transform |
| `chatEmojiUnicodeOnly` | false | bool | convert unicode only |
| `chatEmojiConvertShortcodes` | true | bool | `:name:` conversion |
| `smoothChat` | true | bool | rising-line animation |
| `smoothChatSpeed` | 3 | 1..10 | lerp 0.001..0.01 |
| `chatVisibilityKeybind` | unbound | key | toggle chat |
| `chatPeekKeybind` | unbound | key | hold to peek |

### nameOptions (section)

`chatNameColor` (OFF), `chatNameBold`, `chatNameItalic`, `chatNameUnderline`, `chatNameStrikethrough`, `chatNameObfuscated`.

### opacityOptions (section)

`chatBackgroundOpacity` 1.0 (0..1), `inputFieldOpacity` 5 (0..10).

### filterOptions (section)

`profanity` = `OFF|NORMAL|HIGH|CUSTOM` (OFF), `openFilter` (button), `reloadFilter` (button, toast "Reloaded custom filter!"), `stopProfaneMessages` (false).

### timestampOptions (section)

`chatTimestamps`, `timestampColor` (GRAY), `showBrackets` (true), `bracketsColor` (GRAY), `twelveHourClock` (true), `showAmPm`, `showSeconds`, `timestampItalics` (true), `timestampBold`.

### copyOptions (section)

`copyChat`, `copyChatRightClick` (true), `copyChatBind` (LCONTROL), `copyChatDebugBind` (NONE).

### imageOptions (section)

`hoverImagePreview`, `fullscreenImage` (true), `customWhitelistedDomains`, `minImageSize` (0), `maxImageSize` (30).

## 1.8 Chat settings screen structure

- `SettingsPage.CHAT("chat", PI_CHAT_DEFAULT_SOLID)` `[SRC]`.
- The Chat module registers page `GENERAL` and four named sections `nameOptions`, `opacityOptions`, `filterOptions`, `timestampOptions` (`Chat#method2`).
- Option widgets used: `ToggleOption`, `IntegerOption`, `FloatOption`, `EnumOption`, `TextOption`, `SimpleKeybindOption`, `ModifierKeybindOption`, `LabelOption` (dynamic `chatVisibility` ON/OFF).
- The host panel is `FeatureSettingsScreen` = **492 x 303** at screen centre, containing one `ModMenuWidget` `[SRC]`:

```java
float w = 492.0F, h = 303.0F;
this.field19.method2(width/2 - w/2, height/2 - h/2, w, h);
```

`ModMenuWidget` owns `ModSearchWidget`, `SearchResultsWidget`, `ModListWidget`, editable profile labels and a progress bar; icons `lunar:icons/pencil-64.png`, `lunar:icons/exit-17x17.png`.

## 1.9 Persistence

| Data | Persisted? | Where |
|---|---|---|
| Chat options | yes | per-mod config (`mods/CHAT.json` equivalent) via `JsonFileConfig` |
| Custom profanity list | yes | `<profileDir>/profanity_filter.txt`, one literal per line |
| Custom tab list | yes | `CHAT_TAB_CUSTOM.tabs` in the mod's JSON `[PRIOR 29]` |
| Emoji usage/favourites | yes | `chat_emoji.json` |
| Command aliases | yes | `aliases` array in `CHAT_COMMAND_ALIASES_CHILD` JSON |
| Chat lines / sent history | **no** | in-memory only: `chatLines`, `drawnChatLines`, `sentMessages`. No chat-log file exists in the source tree. |

## 1.10 Delta table - Lunar vs ours

| # | Surface | Lunar | Ours today `[OURS]` | Port into |
|---|---|---|---|---|
| 1 | Chat list model (lines, ids, caps, scroll) | `GuiNewChat` + `GuiNewChatMessageMixin` | none | new `java/ojbs-helper/src/OjbsChat.java` (or a chat mode inside `OjbsScreen`) |
| 2 | Per-line fade / background alpha / lift / heads / scrollbar | §1.3 | none | same |
| 3 | Stacking `[xN]` | `Chat3` | none | same |
| 4 | Timestamps | `Chat#method13` | none | same |
| 5 | Mentions + ping sound | `Chat#method9` | none | `crates/ojbs-agent` chat hook + helper sound call |
| 6 | Emoji | `Chat2` + 8 glyph sheets | none | helper text draw + new assets |
| 7 | Profanity / channel filters | `Chat4` | pattern engine only: `crates/ojbs-core/src/chat_patterns.rs` | extend patterns; mask in helper |
| 8 | Chat search | `[PRIOR 29]` §2.4 | none | helper chat strip |
| 9 | Chat tabs | §1.4 | none | helper chat strip + tab model |
| 10 | Apollo buttons | `ChatApolloHandler` | none | `crates/ojbs-core` apollo chat module + helper renderer |
| 11 | Popups | §1.5.2 | none | same |
| 12 | Copy chat | `Chat#method10/14` | none | helper clipboard |
| 13 | Image preview | `Chat5` | none | helper + Rust fetch/cache |
| 14 | Input extras (prefix, max length, peek) | §1.6 | vanilla input only | agent hook in `crates/ojbs-agent/src/lib.rs` |
| 15 | Command aliases | `ChatCommandAliases` | `..` escape/prefix in `crates/ojbs-core/src/commands.rs` | add alias table to `commands.rs` |
| 16 | Chat history persistence | none | none | no work |

### Concrete port steps (chat)

1. **Line model first.** Add a bounded `ChatLine` model (component text, lunar id, counter, stack count) with caps 1000 drawn / 8192 history, and the fade + alpha maths from §1.3.2. Draw with `avp` rects and `avn` text inside the existing `OjbsScreen` frame contract (never throw, `MAX_ERRORS`).
2. **Stacking + timestamps.** Port `Chat3` exactly (`[xN]` gray suffix, 10 s window, blank/`▬` filters) and the DateTimeFormatter pattern builder. These two make the chat look Lunar with no new assets.
3. **Mention sound + hide/peek.** The agent already intercepts inbound chat; detect the local player name there, then call the MC sound handler from the helper (or send a HUD flag the helper reads).
4. **Tab strip.** Implement the model (`ALL`, `PM`, player, custom rule) and the strip with the exact geometry from §1.4.1. Input prefix and max-length adjustment need the agent's outbound-chat hook.
5. **Filters + search.** Extend `chat_patterns.rs` for channel filters/profanity; add the search boxes and the 0.18 dim rule; 150 ms debounce.
6. **Apollo buttons/popups.** Decode the protos we already carry in `crates/ojbs-proto` (or add them), store 25 buttons / 20 popups, render 320x20 at `(2, H-36)` with the red border, dispatch runCommand/openUrl/clientAction.
7. **Options page.** Add a `CHAT` section to `OjbsScreen`'s Settings tab with the §1.7 groups; persist through the existing settings mechanism (`crates/ojbs-launch/src/gui/config.rs` / per-mod JSON).
8. **New class caveat.** `OjbsScreen` deliberately has no nested classes because `ojbs.ingame.Boot` defines exactly `OjbsScreen`, `OjbsHelper` and `OjbsWorld` (plus `Boot`/`ByteLoader`). A separate `OjbsChat.class` requires updating `java/ojbs-helper/src/ojbs/ingame/Boot.java`, `crates/ojbs-agent/src/render.rs` (`include_bytes!`), and `crates/ojbs-launch/src/packaging.rs` (`HELPER_CLASSES`). A chat mode inside `OjbsScreen` avoids all three.

---

# 2. MAIN MENU

## 2.1 Class map `[SRC]`

| Class | Role |
|---|---|
| `ui.mainmenu.MainMenuScreen` | `LcuiScreen` host; full-screen theme texture + panorama; empty widget list. |
| `ui.mainmenu.MainMenuHomeScreen` | Concrete home; owns theme list, seasonal selection, theme ids, `LunarTheme` default. |
| `ui.mainmenu.MainMenuButton` | Wraps a vanilla `GuiScreen` (singleplayer, multiplayer, options, ...) inside the Lcui host and forwards every input. |
| `ui.mainmenu.MainMenuBackground` | Cubemap panorama capture/blur/blit. |
| `ui.mainmenu.MainMenuTheme` | Interface: `method1` splash icon, `method2` panorama, `method3` `[INFERRED: theme active flag]`, `method4` `[INFERRED: show in picker]`, `method5` `[INFERRED: HTML/WebOSR surface]`, `name()`, `additions()`. |
| `ui.mainmenu.MainMenuThemeManager` | Theme selection + `main_menu_theme_manager.json`. |
| `ui.mainmenu.MainMenuThemeId` / `ThemeCondition` | Conditional home-screen additions. |
| `ui.mainmenu.SeasonalTheme` / `SeasonalThemeHandler` | Date-window predicates for themes. |
| `ui.mainmenu.{Lunar,Christmas,Halloween,NewYear,Spring,Summer,Japan,Tournament,Anniversary,Classic,Vanilla,Bedrock}Theme` | Theme implementations. |
| `ui.mainmenu.AnimatedLogoWidget` | 8-layer animated logo (also used by `HudEditorScreen`). |
| `driver.core.gui.mixin.HomeThemeBridgeLegacy` | JS RPC for the theme picker (`selectTheme`, `selectDefaultTheme`, sounds, wrapped/advent/store callbacks). |
| `legacy.mixin.GuiMainMenuMixin` | Wrap `renderSkybox` → Lunar panorama; tick panorama. |
| `legacy.mixin.GuiMainMenuMixin2` / `GuiMainMenuLinkMixin` | Keep splash colour; redirect the OpenGL warning link through the browser helper. |
| `net.minecraft.client.gui.GuiMainMenu` | Vanilla host, unchanged structure. |
| `ui.LcuiScreen`, `ui.widget.GuiWidget`, `ui.widget.MenuButtonWidget` | Widget/render kit. |
| `ui.LcuiPopupScreen`, `ui.ScreenStack` | Screen stack over the menu. |

`research/30` `[PRIOR]` covers the WebOSR HTML layer (browser host, providers, CSS tokens, home navigation and the radio/blog column).

## 2.2 How Lunar replaces the vanilla main menu

It does not replace `GuiMainMenu`; it wraps it and draws its own screen on top/inside.

1. `GuiMainMenuMixin#lunar$swapVanillaPanorama` wraps `GuiMainMenu#renderSkybox(IIF)` and, when a theme is active, calls `MainMenuBackground.method3(ctx, scaledW, scaledH, partialTicks)` instead.
2. `GuiMainMenuMixin#lunar$tickLunarPanorama` advances the panorama counter from `GuiMainMenu#updateScreen`.
3. `GuiMainMenuMixin2#lunar$keepSplashColor` wraps `drawCenteredString` for the splash so the yellow is preserved.
4. `GuiMainMenuLinkMixin` routes the OpenGL warning link through `BrowserUtils`.
5. `MainMenuScreen` (an `LcuiScreen`) is the Lunar surface: `init()` picks the theme splash texture (or `lunar:backgrounds/splash.png`); `method1(...)` draws the splash full-screen and then the panorama, or hands off to the WebOSR browser when the theme is HTML (`method5()`) or on modern MC (`MC_VERSION >= 22`); then `super.method1` draws widgets. A panorama-capture mode (`PanoramaMaker.field12`) skips the widgets instead.
6. `MainMenuButton` is how a vanilla screen is hosted inside that surface: it forwards `setWorldAndResolution`, `initGui`, `updateScreen`, `drawScreen`, mouse, key, scroll and `onGuiClosed` to the wrapped screen, temporarily swapping the current screen with `bridge$setCurrentScreenSilent`.

Screen stack: `GuiMainMenu` (vanilla) → `MainMenuScreen`/`MainMenuHomeScreen` (`LcuiScreen`) → `MainMenuButton` (wraps `GuiMultiplayer`, `GuiSelectWorld`, `GuiOptions`, HTML browser screens) → `ScreenStack` popups.

## 2.3 Panorama renderer `[SRC]` (`MainMenuBackground`)

Constants and geometry:

| Thing | Value |
|---|---|
| Capture target | 256 x 256 dynamic texture `background` |
| Tiles | 64 (`8 x 8` grid), each with 6 cube faces |
| Projection | `perspective(120.0F, 1.0F, 0.05F, 10.0F)` |
| Face quads | `(-1,-1,1)..(1,1,1)` with UV 0..1 |
| Per-tile alpha | `255 / (tile + 1)` |
| Tile offset | `((i%8)/8 - 0.5)/64`, `((i/8)/8 - 0.5)/64` |
| Tilt | `rotate(sin(t/400)*25 + 20, X)`, then `rotate(-(t*0.1 % 360), Y)` |
| Face order | 0 front, 1 +90 Y, 2 180 Y, 3 -90 Y, 4 +90 X, 5 -90 X |
| Blur passes | 3, alpha `1/(pass+1)`, x offset `(pass - 3/2)/256` |
| Final blit | `f = 120 / max(w,h)`; `u = 0.5 ± h*f/256`, `v = 0.5 ± w*f/256` (exactly as vanilla writes it: the axis terms are crossed) |
| Time | `(panoramaTicks + partialTicks) * GameSettings.getPanoramaSpeed()` |

Textures: `<theme panorama base>_<face>.png`, e.g. `lunar:backgrounds/panorama_0.png` .. `_5.png`.

Pseudo-structure (exact method body is 120 lines of GL state; this is the control flow):

```java
// MainMenuBackground#method6
framebuffer.unbind();
viewport(0, 0, 256, 256);
method8(ctx, time);                 // projection/modelview, 120 deg
for (int tile = 0; tile < 64; tile++) {
    push();
    float ox = (tile % 8 / 8.0F - 0.5F) / 64.0F;
    float oy = (tile / 8 / 8.0F - 0.5F) / 64.0F;
    translate(ox, oy, 0);
    rotate(sin(time / 400.0) * 25 + 20, 1, 0, 0);
    rotate(-(time * 0.1 % 360.0), 0, 1, 0);
    for (int face = 0; face < 6; face++) { rotate face; draw quad; }
    pop();
}
framebuffer.bind();
viewport(0, 0, displayWidth, displayHeight);
// final scaled quad from the 256 texture
```

`MainMenuBackground#method3` wraps it in a matrix push/pop; `method2` is the same without the speed multiplier (used by other screens). `init()` swaps the current screen's panorama when the theme changes (modern MC only).

## 2.4 Themes

### 2.4.1 Theme interface `[SRC]`

```java
interface MainMenuTheme {
    default ResourceLocationBridge splash()  { return null; }   // method1
    default ResourceLocationBridge panorama(){ return null; }   // method2
    default boolean method3() { return false; }                  // [INFERRED] theme active flag
    default boolean method4() { return true; }                   // [INFERRED] show in picker
    default boolean method5() { return false; }                  // [INFERRED] HTML/WebOSR surface
    String name();
    default List<String> additions() { return List.of(); }
}
```

Only the two resource getters and `name()` are proven by call sites; the three boolean roles come from how `MainMenuScreen`, `HomeThemeBridgeLegacy` and `MainMenuHomeScreen` use them (`[INFERRED]`).

`LunarTheme`: splash `lunar:backgrounds/splash.png`, panorama `lunar:backgrounds/panorama`, name `"lunar"`.

### 2.4.2 Automatic theme list `[SRC]` (`MainMenuHomeScreen.field21`, evaluated in order)

| Theme | Window |
|---|---|
| Tournament | `ThreadModuleDump80.field14 != null` (`[INFERRED]` live tournament) |
| Halloween | 2025-10-24 00:00 .. 2025-11-03 00:00 |
| New Year | 2025-12-31 00:00 .. 2026-01-07 00:00 |
| Christmas | month DECEMBER |
| Anniversary | APRIL 6 |
| Spring | MAR, APR, MAY, JUN |
| Japan | JULY |
| Summer | JUL, AUG, SEP |
| Vanilla | always (gated true) |
| Classic | always (gated true) |

The first match wins; default is `LunarTheme`. The 2025/2026 dates are hard-coded and will need updating yearly.

### 2.4.3 Selection algorithm `[SRC]` (`MainMenuThemeManager`)

```
auto = first SeasonalTheme whose date predicate matches, else LunarTheme
if auto != lastAuto:
    lastAuto = auto
    selected = ""            // the season changed: drop the manual pick
if selected != "":
    return the theme named `selected` from the full seasonal list, else LunarTheme
return auto
```

The manual branch does **not** re-check the date predicate inside one season, but the season flip clears `selected` (the `field2`/`field1` pair in `MainMenuThemeManager#method3`). The picker only lists currently eligible themes plus LunarTheme (`HomeThemeBridgeLegacy#provide`).

Persisted in `main_menu_theme_manager.json`:

```json
{ "selected": "", "automatic": "", "balloonHighscore": 0 }
```

`selected` = manual override (empty = automatic), `automatic` = last auto theme name (when it changes, `selected` is cleared), `balloonHighscore` = the balloon mini-game score.

### 2.4.4 Theme picker payload `[SRC]` (`HomeThemeBridgeLegacy#provide`)

```json
{
  "themes": [{ "id": "lunar", "name": "...", "splash": "backgrounds/panorama",
               "isSelected": true, "additions": [] }],
  "theme": "lunar",
  "additions": ["memeLogo", "blog", "..."],
  "year": 2026,
  "balloonHighscore": 0
}
```

Two quirks worth keeping when we port: the JSON key is `"splash"` but the value is `theme.panorama().path()` (`HomeThemeBridgeLegacy` line 57), and `"year"` is `LocalDate.now().getYear()` minus 1 when the month is January or February (static initialiser, lines 183-187).

JS callbacks: `selectTheme(name)`, `selectDefaultTheme()`, `playSound()`, `playSuccessSound()`, `playFailSound()`, `openWrapped()`, `openAdvent()`, `setBalloonHighscore(int)`, `openStoreCoins()`.

Home-screen addition ids `[SRC]`: `memeLogo` (1 in 1,000,000,000 chance), `blog`, `trailer`, `wrapped`, `liveExperience`, `advent`, `discordCta`.

## 2.5 Animated logo `[SRC]` (`AnimatedLogoWidget`)

| Thing | Value |
|---|---|
| Layers | 8 star sprites |
| Base | `lunar:animatedlogo/128/logo_128_no_stars.png` (anniversary hat variant when the event chest is active) |
| Stars | `lunar:animatedlogo/128/logo_128_star_<1..8>.png` |
| Cycle | random 4000..12000 ms per layer |
| First-cycle floor | random >= 0.8 alpha |
| Minimum alpha | 0.15 |
| Fade-in duration | `min(cycle*0.2, 3000)`, floor 1500 ms |
| Fade-out duration | `min(cycle*0.4, 5000)` |
| Star brightness | `1 - 0.85 * fadeOutProgress` |
| Shadow | +1 px offset, `0x33000000`, when the shadow flag is set |
| Base tint | theme accent colour (`method66().method14(0.0F) | 0xFF000000`) or `-1` |

Same widget is used by the HUD editor, so porting it pays twice.

## 2.6 Widget metrics `[SRC]`

| Thing | Value |
|---|---|
| `FeatureSettingsScreen` panel | 492 x 303 |
| `LcuiScreen` button fill | `0x40252525` |
| `LcuiScreen` button border | `0x20FFFFFF` |
| `MenuButtonWidget` text left pad | 4 px (plus 12 when an icon is present) |
| `MenuButtonWidget` default max length | 256 |
| Caret blink | `tick / 6 % 2 == 0` |
| Selection colour | `0xFF0000FF` (`-16776961`); text `0x90FFFFFF`, placeholder `0x30FFFFFF` |
| Screen scale | `LcuiScreen#method17` = `GuiResolution.scaleFactor * getScale()` |
| Panorama speed source | `GameSettings.getPanoramaSpeed()` |

## 2.7 Delta table - Lunar vs ours

| # | Surface | Lunar | Ours today `[OURS]` | Port into |
|---|---|---|---|---|
| 1 | In-game main menu shell | `MainMenuScreen` + WebOSR HTML | none in the Java helper | `java/ojbs-helper/src/OjbsScreen.java` (add a menu mode) or new `OjbsMainMenu` |
| 2 | Panorama cubemap | `MainMenuBackground` | none | helper (needs texture binds; today the helper draws `avp` quads and `avn` text only) |
| 3 | Theme table + seasonal picker | §2.4 | palette only: `crates/ojbs-launch/src/gui/theme.rs` | `theme.rs` + helper |
| 4 | Animated logo | 8 layers | none | helper |
| 5 | Button/window kit | `MenuButtonWidget`, `LcuiScreen` | `OjbsScreen` own kit | `OjbsScreen` |
| 6 | HTML home (buttons, account, news, radio) | providers + React bundle | Rust launcher Home in `crates/ojbs-launch/src/gui/app.rs` | reuse palette/strings, not the browser |
| 7 | `GuiMainMenu` hook | mixin panorama/splash/link | none (helper draws after the frame) | agent transformer in `crates/ojbs-agent` if the vanilla menu must be suppressed |

### Concrete port steps (main menu)

1. Add a `MainMenu` mode to `OjbsScreen` (no new class → no Boot/packaging change): full-screen gradient backdrop, centre button stack, left icon rail, right info column.
2. Port the theme table (`name`, splash path, panorama base, HTML flag) into `crates/ojbs-launch/src/gui/theme.rs` as data plus the seasonal predicate; keep `main_menu_theme_manager.json`-equivalent keys in the launcher config.
3. Implement the panorama if the helper can bind textures (it cannot today): either add one texture path to `OjbsHelper` (a single `ResourceLocation` blit) or render the panorama Rust-side into the HUD texture slot (`crates/ojbs-launch/src/gui/render.rs`). The 64-tile/6-face/3-blur algorithm is §2.3.
4. Port `AnimatedLogoWidget` with the exact timings; it also upgrades the HUD editor.
5. Reuse the existing `OjbsScreen` widget kit for buttons; match the 492x303 panel language when opening sub-screens.
6. Wire the vanilla menu buttons through the existing screen-opening path (`OjbsHelper#openMenu` / `ave.a(axu)`), and only add a `GuiMainMenu` transformer if we need to hide the vanilla buttons.

---

# 3. SERVER PING

## 3.1 Class map

| Class | Role |
|---|---|
| `net.minecraft.client.gui.ServerListEntryNormal` `[SRC]` | One row: ping submit, MOTD, icon, hover, double-click. |
| `net.minecraft.client.gui.ServerSelectionList` `[SRC]` | List host; width +85, scrollbar +30, slot area 32..height-64. |
| `net.minecraft.client.gui.GuiMultiplayer` `[SRC]` | Screen, buttons, LAN scan, 250 ms click debounce lives in the row. |
| `net.minecraft.client.multiplayer.ServerData` `[SRC]` | `pingToServer`, `field_78841_f` (pinged), `serverMOTD`, `populationInfo`, `playerList`, `gameVersion`, `version`, base64 icon. |
| `...ServerPinger` `[SRC]` | Status protocol ping, 5 daemon `Server Pinger #n` threads. |
| `legacy.mixin.ServerListEntryNormalPingMixin` `[SRC]` | 3 s timeout around the vanilla ping submit; calls Lunar's ping renderer at `drawEntry` HEAD. |
| `legacy.mixin.ServerPingerLunarServerMixin` `[SRC]` | Stores the Lunar server identity from the status response. |
| `legacy.mixin.ServerListEntryNormalMixin2/3`, `ServerPingerMixin2`, `ServerListMixin`, `ServerSelectionListMixin`, `GuiMultiplayerMixin/2`, `GuiMultiplayerBlocklistMixin` `[SRC]` | Pin/drag/reorder, blocklist, ping callback, executor accessor. |
| `network.server.{PingEntry, PingEntryRegistry, PinnedServer, ResolvedServerAddress}` `[SRC]` | Lunar ping model. |
| `research/31` `[PRIOR]` | Wire protocol, discovery WebSocket, launcher Servers tab. |

## 3.2 Row geometry (1.8.9, exact)

| Constant | Value |
|---|---|
| Row height | 36 px |
| Icon | 32 x 32 at `(x, y)`, texture `servers/<ip>/icon`, fallback `textures/misc/unknown_server.png` |
| Server name | `(x+35, y+1)`, white `16777215` |
| MOTD | wrapped to `listWidth-34`, max 2 lines, `(x+35, y+12+9*i)`, gray `8421504` |
| Player count | right aligned `x + listWidth - textWidth - 15 - 2`, `y+1`, gray |
| Ping sprite | `(x+listWidth-15, y)`, 10 x 8, sheet `Gui.icons` 256, `u = k*10` (`k`=0 idle, 1 pinging), `v = 176 + bars*8` |
| Ping bars | `<150` 5, `<300` 4, `<600` 3, `<1000` 2, else 1; negative = "(no connection)" 5-bar crossed icon |
| Pinging animation | `index = (int)(System.currentTimeMillis()/100 + slot*2) & 7; if (index > 4) index = 8 - index` |
| Ping tooltip | `"<ms>ms"` or `"Pinging..."`; hit box x `[w-15, w-5]`, y 0..8 |
| Version tooltip | hit box x `[w-textWidth-17, w-17]` |
| Hover overlay | `server_selection.png` tinted `-1601138544` |
| Join arrow | 32x32 region at `(x,y)`, hover UV `(0,32)`, idle `(0,0)` |
| Pin / refresh | 16x16 hit boxes on the icon's top-left and bottom-left halves, hover swaps V from 0 to 32 |
| Double-click | two presses within **250 ms** connect |
| List width | `super.getListWidth() + 85` |
| Scrollbar | `super.getScrollBarX() + 30` |
| List viewport | top 32, bottom `height - 64` |

Ping state: `field_78841_f` = has pinged; `pingToServer = -2` while pending; `-1` on failure (UnknownHost → `§4Can't resolve hostname`, other → `§4Can't connect to server.`).

## 3.3 Lunar additions `[SRC]`

```java
// ServerListEntryNormalPingMixin
@Redirect(... ThreadPoolExecutor.submit(Runnable) ...)
private Future<?> lunar$removeOldSubmit(ThreadPoolExecutor ex, Runnable r, @Share LocalRef<Runnable> ref) {
   ref.set(r);
   return null;                       // suppress the vanilla submit
}
@Inject(... shift = AFTER ...)
private void lunar$addPingTimeout(CallbackInfo ci, @Share LocalRef<Runnable> ref) {
   Runnable r = ref.get();
   if (r != null) {
      Future f = TIMEOUT_EXECUTOR.submit(r);
      EXECUTOR.submit(() -> { try { f.get(3L, TimeUnit.SECONDS); } catch (Exception ignored) {} });
   }
}
```

- Effective ping deadline: **3 s**.
- Lunar renders its own ping row at `drawEntry` HEAD (`Ref.method78().method2(serverData, ctx, x, y)`), then vanilla draws underneath.
- `ServerData` gains `getLunarServer()/setLunarServer`, `pingCallback`, `isPinned`, `pinnedClicked`, resource-pack toggle.
- Pin/drag reorder and per-row resource-pack/chat/inventory buttons come from the Lunar server feature (`[PRIOR 31]` §4).

## 3.4 Delta table - Lunar vs ours

| # | Surface | Lunar | Ours today `[OURS]` | Port into |
|---|---|---|---|---|
| 1 | Ping measurement | `ServerPinger`, 5 threads, 3 s deadline | `ojbs_proto::status::ping(host, port, timeout)` already measures pong round-trip into `latency_ms` | `crates/ojbs-launch/src/gui/worker.rs` or a new ping worker |
| 2 | Per-row ping state | `ServerData.pingToServer` `-2/-1/ms` | `ServerEntry` has no ping field | `crates/ojbs-launch/src/gui/servers.rs` (`#[serde(skip)] ping`) |
| 3 | MOTD | 2 wrapped lines | `StatusInfo.description_plain` exists but unused in the list | `crates/ojbs-launch/src/gui/app.rs` Servers tab |
| 4 | Favicon | 32x32 from base64, exact 64x64 | `StatusInfo.favicon` parsed, unused | same |
| 5 | Player count / version | right aligned text | none | same |
| 6 | Ping bars | 5-step sprite, thresholds 150/300/600/1000 | none | draw 5 rects in `app.rs` |
| 7 | Pending/failed states | animated "Pinging...", "(no connection)" | none | same |
| 8 | Pin/drag/reorder | yes | none | `servers.rs` order is already the list order; add pin flag |

### Concrete port steps (server ping)

1. Add `#[serde(skip)] pub ping: Option<PingState>` to `ServerEntry` with `PingState { latency_ms: Option<u64>, error: Option<String>, motd: String, players: String, favicon: Option<String> }`; keep the file format unchanged.
2. Add a bounded ping worker (max 10 concurrent, 3 s timeout each) that calls `ojbs_proto::status::ping`; cache results by `address:port`; refresh every 30 s while the Servers tab is visible.
3. Render rows at 36 px: 32x32 favicon (decode base64, reject non-64x64), name at +35/+1, MOTD two lines at +35/+12+9i, player count right aligned at `w-17`, five ping bars at the right.
4. Use the exact thresholds `150/300/600/1000`; show a crossed icon for failure and an animated bar while pending.
5. Hover tooltips: `<ms>ms` over the bars, player sample over the count.
6. Persist only the address/name/note (as today); ping is runtime state.

---

# 4. SETTINGS UI

## 4.1 Java structure `[SRC]`

`SettingsPage` is a 26-value enum, each with a lang key and a Phosphor icon:

```
GENERAL generalOptions, COLOR colorOptions, SETTINGS settings, CONTROLS controls,
OTHER otherOptions, HUD hudOptions, RENDER renderOptions, AUDIO audioOptions,
STOPWATCHES stopwatches, TIMERS timers, INVENTORY inventory, CHAT chat,
DUNGEONS dungeons, FARMING farming, MINING mining, FISHING fishing, SLAYER slayer,
CRIMSON_ISLE crimsonIsle, END end, FORAGING foraging, TAB_WIDGETS tabWidgetsOptions,
EVENT eventOptions, LOTUS_ATOLL lotusAtoll, SPIDERS_DEN spidersDen, SKILLS skills, ITEMS items
```

Icons: `PI_SETTINGS02_SOLID` (general/settings/other), `PI_COLOR_PALETTE_SOLID`, `PI_KEYBOARD_WIRELESS_SOLID`, `PI_MONITOR01_SOLID`, `PI_CAMERA_DEFAULT_SOLID`, `PI_SPEAKER_ON_SOLID`, `PI_TIMER_DEFAULT_SOLID`, `PI_BAG_SACK_POUCH_SOLID`, `PI_CHAT_DEFAULT_SOLID`, `PI_DANGER_SKULL_SOLID`, `PI_AC_LEAF_SOLID`, `PI_DIAMOND_COMPONENT_SOLID`, `PI_WATER_DOUBLE_DROPLET_SOLID`, `PI_FIRE_DEFAULT_SOLID`, `PI_EYE_ON_SOLID`, `PI_CAMP_FIRE_SOLID`, `PI_REPEAT_RECTANGULAR_SOLID`, `PI_CALENDAR_CHECK_SOLID`, `PI_BEACH_UMBRELLA_SOLID`, `PI_BUG_SOLID`, `PI_TOOLS_SOLID`, `PI_SHIELD_SOLID`.

The screen host is `FeatureSettingsScreen` (492x303) with one `ModMenuWidget`; the option tree is assembled from `RootSettingsAssembler` pages/sections/groups, and every mod registers its own options into it (Chat does this in §1.7). The settings Web UI is driven from the launcher side through the `settings` provider; `research/35` `[PRIOR]` has the full CSS/widget geometry and option inventory.

## 4.2 Delta table - Lunar vs ours

| # | Surface | Lunar | Ours today `[OURS]` | Port into |
|---|---|---|---|---|
| 1 | Category rail | 26 pages with icons | flat Settings tab | `java/ojbs-helper/src/OjbsScreen.java` |
| 2 | Search across settings | `Search N settings...` | mod search only | same |
| 3 | Collapsible sections | chevron, 200 ms animation | none | same |
| 4 | Advanced shield | 18x18 toggle | none | same |
| 5 | Keybind chips | modifier chips, conflict state | keybind capture exists in the mod menu | extend |
| 6 | Toggle/slider/dropdown/colour | 40x20 toggle etc. | present (toggle 12x6, colour picker 114x60) | keep; align sizes |
| 7 | Per-mod option files | `mods/<MOD>.json` | per-mod edits ring | already close |

### Concrete port steps (settings)

1. Split the Settings tab into a left rail (only the pages we actually have: General, Chat, HUD, Controls, Performance, Advanced) and a content column; reuse `SettingsPage`-style enum + icon names in a new helper table.
2. Add the search box and filter rows by label/key.
3. Add collapsible section headers and the advanced-only shield; keep option rows at the existing 24 px height.
4. Reuse the existing keybind capture for a chip renderer (modifier chips + red conflict state).
5. Persist page/section expand state with the rest of the screen state.

---

# 5. Prioritised build order

| # | Build | Size | Why first |
|---|---|---|---|
| 1 | Chat overlay core: line model, fade/alpha, stacking, timestamps, lift, scrollbar | **L** | Biggest visible gap; no new assets; reuses `avp`/`avn` only. |
| 2 | Chat tabs + search + channel filters | **L** | Turns the overlay into Lunar's chat; needs the agent's inbound hook. |
| 3 | Chat settings page + persistence (all §1.7 groups) | **M** | Makes 1-2 configurable; extends the existing Settings tab. |
| 4 | Apollo chat buttons + popups | **M** | Server-driven chat UI; protos already exist in our Apollo set. |
| 5 | Server-list ping column: latency, MOTD, player count, favicon, 5-bar sprite | **M** | `ojbs-proto::status` already does the hard part; launcher-only change. |
| 6 | Main menu shell: theme table, panorama (if texture path added), animated logo | **L** | First impression; the logo also upgrades the HUD editor. |

Sized by the §1.10 / §2.7 / §3.4 / §4.2 step lists: S = one file and < 150 lines, M = 2-4 files, L = new subsystem or new class.

---

# 6. Evidence index

- Chat module/options: `[SRC]` `reference/.../client/mod/misc/chat/Chat.java` lines 66-350.
- Chat pipeline: `[SRC]` `Chat.java#method8`, `Chat3.java#method1`, `Chat4.java#method1`, `Chat2.java#method1-5`, `Chat5.java#method3/6`.
- Chat render maths: `[SRC]` `legacy/mixin/GuiNewChatMessageMixin.java` lines 226-470.
- Chat heads/hover: `[SRC]` same file 275-353 and `LcuiScreen.java#method49/50` (line 724).
- Chat input: `[SRC]` `net/minecraft/client/gui/GuiChat.java`; `legacy/mixin/GuiChatEventsMixin.java`.
- Chat max length: `[SRC]` `Chat.java#method24(boolean,int)`, `C01PacketChatMessageChatLengthMixin.java`.
- Apollo buttons: `[SRC]` `network/apollo/ChatApolloHandler.java` (constants lines 34-39, geometry 128-145).
- Chat tabs/popups: `[PRIOR]` `research/29` §2.2-2.4, §4; proto names from `[JAR]` `com/lunarclient/apollo/chat/v1/*.class` constant pools.
- Main menu: `[SRC]` `ui/mainmenu/{MainMenuScreen,MainMenuHomeScreen,MainMenuBackground,MainMenuButton,AnimatedLogoWidget,MainMenuTheme,MainMenuThemeManager,LunarTheme}.java`; `legacy/mixin/GuiMainMenuMixin.java`, `GuiMainMenuMixin2.java`; `driver/core/gui/mixin/HomeThemeBridgeLegacy.java`.
- WebOSR/CSS/providers: `[PRIOR]` `research/30`.
- Server list row: `[SRC]` `net/minecraft/client/gui/ServerListEntryNormal.java` lines 48-229, `ServerSelectionList.java` lines 17-102.
- Ping timeout: `[SRC]` `legacy/mixin/ServerListEntryNormalPingMixin.java` lines 68-96.
- Ping wire + launcher: `[PRIOR]` `research/31`.
- Settings: `[SRC]` `config/option/SettingsPage.java`, `ui/menu/FeatureSettingsScreen.java`, `ui/menu/ModMenuWidget.java`; `[PRIOR]` `research/35`.
- Our code: `[OURS]` `crates/ojbs-proto/src/status.rs` (`ping`, `parse_status`, `motd_plain`), `crates/ojbs-launch/src/gui/servers.rs`, `crates/ojbs-launch/src/gui/app.rs`, `java/ojbs-helper/src/OjbsScreen.java`.

Open items: chat tab strip and popup pixel geometry are from the 2.23.41 jar decompile in `research/29`, not this source tree; the popup renderer's exact layout was not re-measured. Main-menu HTML widget geometry remains minified in the WebOSR bundle (`research/30` §7). The chat-history persistence question is settled negatively for the Java tree, but a launcher-side conversation database (`ConversationManager`) does persist friend chat separately.
