# Auto-intel: 1.8.9 chat component model and Lunar's Adventure text stack

Date: 2026-12-20 22:28
Scope: the chat text pipeline we have to match - the S02/C01 wire shape, the JSON
component grammar, style inheritance, the chat overlay's numbers, and how Lunar
converts all of it to Kyori Adventure. Bounded dossier: exact facts with tags,
then a ranked top-5. Nothing here is a skill edit; the next improver pass decides
what sticks.

Legend: `[LOCAL]` read from this repo or this machine, `[WEB]` from the named
public source, `[INFERRED]` my reasoning over both.

## Sources

- Local: `crates/ojbs-core/src/chatmodel/{mod,text}.rs` (working tree),
  `crates/ojbs-core/src/serverdata/colour.rs`, `research/lunar-map/chat-social.md`,
  `research/29-lunar-chat-ui-re.md`, `research/65-lunar-chat-mainmenu-ui-re.md`,
  `research/95-lunar-chat-geometry-re.md`, `research/98-chat-geometry-fix-list.md`,
  `research/auto-intel-20261220-2155-font-metrics-parity.md`,
  `%USERPROFILE%\.lunarclient\offline\multiver\user-message-patterns.json`,
  `%TEMP%\lunar-full-src-named-v3` (Lunar 2.23.41 decompile).
- Web: MCP 1.8.9 sources read verbatim from
  `Marcelektro/MavenMCP-1.8.9` (branch `master`, `src/main/java/`):
  `net/minecraft/util/{IChatComponent,ChatStyle,ChatComponentStyle,ChatComponentText,EnumChatFormatting,ChatAllowedCharacters}.java`,
  `net/minecraft/network/{PacketBuffer,NetHandlerPlayServer}.java`,
  `net/minecraft/network/play/{server/S02PacketChat,client/C01PacketChatMessage}.java`,
  `net/minecraft/client/network/NetHandlerPlayClient.java`,
  `net/minecraft/client/gui/{GuiNewChat,GuiUtilRenderComponents,FontRenderer}.java`.

## 1. Wire shape

- `[WEB]` `S02PacketChat` (clientbound) is `ChatComponent chatComponent` then one
  `byte type`. `handleChat` sends `type == 2` to `ingameGUI.setRecordPlaying`
  (the action bar) and everything else to `getChatGUI().printChatMessage`.
- `[WEB]` `isChat()` is `type == 1 || type == 2`, and the server's `sendPacket`
  drops S02 entirely when chat visibility is `HIDDEN`; with `SYSTEM` it drops
  only `!isChat()` - i.e. type 0 - so action-bar (2) and system (1) still go out.
  Type 0 is a player chat line, 1 is system, 2 is action bar.
- `[WEB]` `PacketBuffer.readChatComponent()` is
  `IChatComponent.Serializer.jsonToComponent(readStringFromBuffer(32767))`;
  `writeChatComponent` is `writeString(componentToJson(component))`. So the JSON
  string is capped at 32767 chars, and `readStringFromBuffer` first reads a
  VarInt byte length, rejects `len > maxLength * 4` before allocating, decodes
  UTF-8, then rejects a decoded length over `maxLength`.
- `[WEB]` `C01PacketChatMessage` (serverbound) truncates to 100 chars in its
  constructor and reads with `readStringFromBuffer(100)`. The server then
  `normalizeSpace`s it, kicks on any `ChatAllowedCharacters.isAllowedCharacter`
  failure ("Illegal characters in chat"), runs `/`-prefixed text as a command,
  and otherwise broadcasts `chat.type.text` (sender display name, message).
- `[WEB]` `isAllowedCharacter(c)` is `c != 167 && c >= 32 && c != 127` - `§`
  itself is illegal on the wire, but any other non-control Unicode is fine.
- `[WEB]` Spam: each serverbound message adds 20 to `chatSpamThresholdCount`,
  one decays per tick, and a non-op is kicked past 200 ("disconnect.spam").

## 2. JSON component grammar (`IChatComponent.Serializer`)

- `[WEB]` Input shapes: a JSON primitive becomes a plain `ChatComponentText`;
  a JSON array deserializes each element and appends them as siblings of the
  first (an empty array returns `null`); a JSON object must carry one of
  `text`, `translate`, `score`, `selector` or it throws `JsonParseException`.
- `[WEB]` `translate` may carry `with` (an array). Plain `ChatComponentText`
  arguments with an empty style and no siblings are unwrapped to raw strings so
  `%s` formatting works; styled ones stay components.
- `[WEB]` `score` needs both `name` and `objective` (throws otherwise); `value`
  is optional. `extra` is appended as siblings and an empty `extra` array throws
  `"Unexpected empty array of components"`.
- `[WEB]` Style keys are **inline on the component object**, not nested under a
  `style` key: `bold italic underlined strikethrough obfuscated color insertion
  clickEvent{action,value} hoverEvent{action,value}`. The serializer flattens
  `ChatStyle.Serializer`'s output into the same object
  (`serializeChatStyle` copies every entry).
- `[WEB]` Serialization of a `ChatComponentText` with an empty style and no
  siblings is a bare JSON **string primitive**; anything else becomes an
  object with style keys, then `extra`, then `text` / `translate`+`with` /
  `score` / `selector`.
- `[WEB]` `clickEvent`/`hoverEvent` are only accepted when the action is known,
  the value is non-null and `action.shouldAllowInChat()` is true; unknown
  actions are silently dropped, not errors.

## 3. Style inheritance

- `[WEB]` `ChatStyle` keeps a `parentStyle` and tri-state fields (`Boolean`
  bold/italic/underlined/strikethrough/obfuscated, nullable color/events/
  insertion). Every getter walks the parent when its own field is null; the
  static root returns `null` color, `false` formats and `null` events.
- `[WEB]` `ChatComponentStyle.appendSibling` sets the sibling's parent style to
  the component's style; `setChatStyle` re-parents existing siblings, and
  `getChatStyle` lazily creates a style and re-parents them again. Sibling order
  is the rendering order, depth-first (`createDeepCopyIterator`).
- `[WEB]` `getFormattingCode` emits `color, bold, italic, underlined,
  obfuscated, strikethrough` in that order (note: obfuscated before
  strikethrough), and when the style is empty it re-emits the parent's code.
- `[WEB]` `getFormattedText` is, per component in the deep iterator:
  `style.getFormattingCode() + getUnformattedTextForChat() + §r`. Every component
  therefore starts fully specified and ends with a reset - a renderer that
  concatenates formatted text never carries state across components.
- `[WEB]` `ChatStyle.Serializer` writes only locally set fields, so an
  inherited value is not re-serialized on the child; `isEmpty()` styles
  serialize to `null` and are omitted.

## 4. Chat overlay and wrapping (`GuiNewChat`)

- `[WEB]` `chatLines` and `drawnChatLines` each cap at **100** entries; a message
  is kept 200 ticks (10 s at 20 tps) then fades: `f = 1 - age/200`, `f *= 10`,
  clamp 0..1, square, `alpha = 255 * f * (chatOpacity * 0.9 + 0.1)`.
- `[WEB]` Draw origin is `translate(2, 20)`, line pitch `FONT_HEIGHT` (9),
  text drawn with shadow at `y - 8`, background rect `width + 4` by 9 at
  `alpha/2 << 24`.
- `[WEB]` Width is `floor(scale * (320 - 40) + 40)` from `chatWidth`; height
  `floor(scale * (180 - 20) + 20)` from `chatHeightFocused`/`Unfocused`; line
  count is `height / 9`. The wrap width is `floor(chatWidth / chatScale)`.
- `[WEB]` `GuiUtilRenderComponents.splitText` splits each component's text on
  `\n`, measures `formattingCode + text` per piece, and wraps by pixel width.
  On overflow it trims to the remaining width, backs off to the last space only
  when that prefix has positive width, and if the line already has content and
  the segment contains no space it moves the whole segment to the next line -
  a long word is **not** hard-split.
- `[WEB]` `FontRenderer.getStringWidth` tracks bold separately from the
  renderer: `§l` sets a flag, `§r` clears it, and any other code (including a
  colour) leaves it alone. The renderer, by contrast, clears bold/italic/
  underline/strikethrough/obfuscated on every colour code and on `§r`.

## 5. Lunar's text stack (Adventure, shaded)

- `[LOCAL]` Lunar shades Kyori Adventure as
  `com.moonsworth.lunar.lib.adventure.text`: **631** files in the named-v3
  corpus reference it, **61** reference an Adventure serializer and **75**
  reference `TextDecoration`.
- `[LOCAL]` `com/moonsworth/lunar/bridge/alfbkdksdiguac.java` (454 lines) is the
  chat bridge: `LegacyComponentSerializer.legacySection()` with
  `SectionSigns.INTERPRET`, a `ComponentFlattener` with a
  `TranslatableComponent` mapper, and a `PlainTextComponentSerializer` variant.
  Styled rendering is gated by the system property `lunar.legacyStyledText`
  (default **on**; only `"false"` disables it), with `needsStyledRendering` and
  `isObfuscated` helpers and `asAdventure(bridgeComponent)`.
- `[LOCAL]` `com/lunarclient/apollo/common/ApolloComponent.java` is the Apollo
  boundary: JSON via `GsonComponentSerializer.gson()`, `toLegacy` via
  `LegacyComponentSerializer.legacySection()`, and
  `fromLegacyAmpersand` via `legacyAmpersand()`.
- `[LOCAL]` `research/lunar-map/chat-social.md` maps **124** chat classes; chat
  UI, geometry and main-menu behaviour are already in `research/29`, `65`, `95`,
  `98` - this dossier does not repeat them.
- `[LOCAL]` `%USERPROFILE%\.lunarclient\offline\multiver\user-message-patterns.json`
  ships six named regexes with named groups
  `username, contents, tag, lvl, rank, guildRank, direction, emblem`.
- `[LOCAL]` Our `chatmodel` bounds: `MAX_MESSAGES 500` (matches Lunar's 500
  drawn-line cap, not vanilla's 100), `MAX_MESSAGE_CHARS 4096`,
  `MAX_SEGMENTS 64`; `text.rs` is a wrapper over `serverdata::colour`, which
  parses `§` and `&` runs with `MAX_RENDER_CHARS 256` and `MAX_STYLED_RUNS 64`,
  turns control characters into spaces and consumes unknown codes.

## 6. Parity notes

- `[LOCAL]` `serverdata/colour.rs` resets formatting when it sees a colour code
  (`formatting = Formatting::default()`), which matches the 1.8.9 **renderer**
  but not `getStringWidth`, where colour codes leave bold set. A width
  measurement driven off our runs will differ from vanilla for
  `§l...§c...` sequences. `[WEB]`+`[LOCAL]`
- `[LOCAL]` Our model resolves styles into `StyledRun`s and drops unset vs.
  explicitly-false. That is lossy for re-serialization (a child with
  `bold:false` under a bold parent must keep the explicit false) even though it
  is fine for drawing. `[INFERRED]`
- `[LOCAL]` `plain_text` strips `&x` as a code too; vanilla only treats `§` as a
  code (`isAllowedCharacter` rejects `§` on the wire). `&` handling is a
  deliberate Lunar-style convenience, not vanilla semantics. `[INFERRED]`

## Ranked top-5

1. Model style as tri-state (`Option<bool>` per decoration plus inherited
   color/click/hover/insertion) and resolve at draw time - that is exactly
   `ChatStyle`'s parent chain, and it keeps re-serialization faithful.
   `[WEB]`
2. Keep click/hover/insertion on the model: 1.8.9 accepts them on the wire and
   Lunar (Adventure) preserves them; dropping them loses the only interactive
   chat payload. `[WEB]`+`[LOCAL]`
3. Enforce the real caps at entry: 32767 chars of JSON per S02 component
   (`readStringFromBuffer` also checks bytes `> max*4` before allocating) and
   100 chars per serverbound C01 line, not a single generic 4 KiB line cap.
   `[WEB]`+`[LOCAL]`
4. Distinguish positions by the byte: 0 player chat, 1 system, 2 action bar -
   and drive the action bar off `type == 2`, not off a text heuristic. `[WEB]`
5. If we draw wrapped chat, mirror `splitText`: pixel measurement of the
   formatting-coded text, space back-off only when the prefix is non-empty, and
   no hard split of a long word. `[WEB]`

## Negative findings

- `[LOCAL]` No `IChatComponent` string exists in the Lunar corpus - Minecraft is
  not in `lunar.jar` (same reason `net/minecraft` is absent), so vanilla chat
  classes can only be read from MCP, never from the corpus.
- `[WEB]` There is no nested `"style"` object in 1.8.9's wire format; a parser
  that looks for one finds nothing.
- `[WEB]` `getFormattedText` output is not round-trippable through the JSON
  serializer as style: it is a legacy string with a `§r` after every component.
