# Auto-intel: 1.8.9 chat component pipeline (style tree, JSON shape, GuiNewChat layout)

Date: 2026-12-20 22:35
Scope: how 1.8.9 represents one chat line as an `IChatComponent` tree and how
`GuiNewChat` turns it into wrapped, fading, scrollable lines - the vanilla half of
our `crates/ojbs-core/src/chatmodel` port. Bounded dossier - facts with tags, then a
ranked top-5. Nothing here is a skill edit; the next improver pass decides what sticks.

Legend: `[LOCAL]` read from this repo/machine, `[WEB]` from the named public source,
`[INFERRED]` my reasoning over both.

## Sources

- Local: `research/mcp/1.8.9/joined.srg` (obf -> MCP names),
  `research/mcp/mcp_stable-22-1.8.9/{methods,fields}.csv`, `research/65-lunar-chat-mainmenu-ui-re.md`
  §1.2-1.3 (Lunar's patched chat tree), `crates/ojbs-core/src/chatmodel/{mod,text,message}.rs`,
  `java/ojbs-helper/src/Hooks.java`.
- Web: `mc-packet-reference.netlify.app/1.8.9/source/net/minecraft/...` - verbatim MCP 1.8.9
  from Marcelektro/MavenMCP-1.8.9 - for `util/ChatStyle`, `util/ChatComponentStyle`,
  `util/IChatComponent`, `client/gui/GuiNewChat`, `client/gui/GuiUtilRenderComponents`,
  `client/gui/ChatLine`.
- Class names in the obfuscated jar `[LOCAL]` (`joined.srg`): `eu` = `IChatComponent`,
  `es` = `ChatComponentStyle`, `ez` = `ChatStyle`, `fa` = `ChatComponentText`,
  `fb` = `ChatComponentTranslation`, `et`/`ew` = `ClickEvent`/`HoverEvent`,
  `avt` = `GuiNewChat`, `ava` = `ChatLine`, `avu` = `GuiUtilRenderComponents`,
  `fy` = `S02PacketChat`, `bcy` = `NetHandlerPlayClient`.

## 1. The component tree (`ChatComponentStyle`)

- `[WEB]` `ChatComponentStyle` is the abstract base every component extends. It holds
  `List<IChatComponent> siblings` and one `ChatStyle style`.
- `[WEB]` `appendSibling(component)` calls `component.getChatStyle().setParentStyle(this.getChatStyle())`
  before adding it - style inheritance is established at append time, down the tree.
  `setChatStyle` re-parents every existing sibling, and `getChatStyle` lazily creates a
  style and does the same on first access.
- `[WEB]` `iterator()` is `Iterators.concat(forArray(this), createDeepCopyIterator(siblings))` -
  a depth-first pre-order walk of self then siblings. `createDeepCopyIterator` copies each
  component (`createCopy`) and deep-copies its style on the way out, so consumers never
  mutate the tree.
- `[WEB]` `getUnformattedText()` concatenates `getUnformattedTextForChat()` over that
  iterator; `getFormattedText()` emits, per element,
  `style.getFormattingCode() + text + EnumChatFormatting.RESET` - the string GuiNewChat
  draws.
- `[LOCAL]` Our `chatmodel` has no component tree: `text.rs` is a flat
  `§`-code -> `StyledRun` parser over `serverdata::colour`, capped at 64 runs / 256 render
  chars (`[LOCAL]` `text.rs` docs), and `ChatMessage` stores `raw`, `plain` and `segments`
  (`[LOCAL]` `message.rs`).

## 2. The style object (`ChatStyle`)

- `[WEB]` Every property is stored tri-state: `Boolean bold/italic/underlined/strikethrough/obfuscated`,
  `EnumChatFormatting color`, `ClickEvent`, `HoverEvent`, `String insertion`, plus a
  `parentStyle`. A getter falls back to the parent when the field is `null`; a private
  static `rootStyle` terminates the chain returning `null`/`false`.
- `[WEB]` `isEmpty()` is true only when all eight fields are `null` - it decides both
  `getFormattingCode` and JSON serialization.
- `[WEB]` `getFormattingCode()` returns the parent's code when empty; otherwise appends in
  this exact order: colour, **BOLD, ITALIC, UNDERLINE, OBFUSCATED, STRIKETHROUGH**.
- `[WEB]` JSON keys on deserialize: `bold`, `italic`, `underlined`, `strikethrough`,
  `obfuscated`, `color` (enum name), `insertion`, `clickEvent{action,value}`,
  `hoverEvent{action,value}`. `clickEvent` is dropped unless `action.shouldAllowInChat()`;
  `hoverEvent`'s `value` is itself deserialized as an `IChatComponent`.
- `[WEB]` Serialization writes only non-null fields, and returns `null` for an empty style.
- `[LOCAL]` Our `StyledRun` carries colour + formatting only (`message.rs`/`text.rs`);
  click/hover/insertion have no representation, so a clickable line (links, `/msg`
  suggest-command) cannot round-trip through `chatmodel` today.

## 3. The JSON wire shape (`IChatComponent.Serializer`)

- `[WEB]` `PacketBuffer.readChatComponent` is `IChatComponent.Serializer.jsonToComponent(string)`
  - one JSON document per component.
- `[WEB]` Deserialize: a JSON **primitive** becomes `ChatComponentText`; a JSON **array**
  deserializes each element and chains them - first element is the root, the rest are
  `appendSibling` - an empty array is an error only through the `"extra"` path; a JSON
  **object** picks by key: `text` -> `ChatComponentText`, `translate` (+ optional `with`
  array) -> `ChatComponentTranslation`, `score{name,objective[,value]}` ->
  `ChatComponentScore`, `selector` -> `ChatComponentSelector`, else a parse error.
- `[WEB]` After the node is built, `extra` is appended as siblings (an empty `extra` array
  throws `"Unexpected empty array of components"`) and the object's own style keys are
  applied via `setChatStyle(deserialize(..., ChatStyle.class))`.
- `[WEB]` Serialize mirrors it: a `ChatComponentText` with empty style and no siblings
  becomes a bare JSON string; otherwise style entries are flattened into the same object
  as the node, `extra` holds the siblings, and `translate` carries `with` where non-component
  args are stringified.

## 4. `GuiNewChat`: wrapping, fading, scrolling

- `[WEB]` `setChatLine(component, id, updateCounter, displayOnly)` first deletes an existing
  line with the same non-zero id, then wraps at
  `floor(getChatWidth() / getChatScale())` with
  `GuiUtilRenderComponents.splitText(component, width, fontRenderer, false, false)` and
  pushes each wrapped piece to the front of `drawnChatLines`. Only the unwrapped original
  goes into `chatLines` when `displayOnly` is false.
- `[WEB]` Both lists are capped at **100** entries (`while (size > 100) remove(last)`).
  `[LOCAL]` Lunar raises the drawn cap to **1000** when `unlimitedChat` is on
  (`research/65` §1.3.1, `@ModifyConstant intValue = 100`), while ours is
  `MAX_MESSAGES = 500` citing Lunar's renderer (`chatmodel/mod.rs:67`) - three different
  numbers, only two of them sourced.
- `[WEB]` Layout: `getLineCount() = getChatHeight() / 9` (9 = `FONT_HEIGHT` at that point in
  the source); `calculateChatboxWidth(s) = floor(s*(320-40)+40)`,
  `calculateChatboxHeight(s) = floor(s*(180-20)+20)`; focused uses `chatHeightFocused`
  (default 1.0 -> 180 px, 20 lines), unfocused `chatHeightUnfocused` (0.5 -> 100 px, 11 lines).
  `[LOCAL]` the same formulas appear in `research/65` §1.3.1.
- `[WEB]` Draw loop: translate `(2, 20)`, scale `chatScale`; per line `age = updateCounter - line.getUpdatedCounter()`,
  kept if `age < 200 || open`; `d = clamp(1 - age/200 * 10, 0, 1)^2`, `alpha = 255*d`
  (255 when open), then `alpha *= f` with `f = chatOpacity*0.9 + 0.1`; skip if `alpha <= 3`;
  background `drawRect(0, -i*9-9, width+4, -i*9, alpha/2 << 24)`; text
  `drawStringWithShadow(text, 0, -i*9-8, 0xFFFFFF + (alpha << 24))`.
  `[INFERRED]` 200 ticks at 20 tps = 10 s fade.
- `[WEB]` Scrollbar (only while open): `l2 = total*9 + total`, `i3 = drawn*9 + drawn`,
  `j3 = scrollPos * i3 / total`, `k1 = i3 * i3 / l2`; track colour `0x13382451` scrolled /
  `0x03355562` not, plus a 1 px highlight rect `0xCCCCCC`. `scroll(amount)` clamps to
  `[0, drawn - lineCount]` and resets `isScrolled` at 0.
- `[WEB]` Hover hit-test: `j = mouseX/scaleFactor - 3`, `k = mouseY/scaleFactor - 27`,
  both divided by `chatScale`; line index `k / FONT_HEIGHT + scrollPos`; then walk the line's
  components and accumulate `getStringWidth` per `ChatComponentText` child, returning the
  first whose running width exceeds `j`.

## 5. Wrapping (`GuiUtilRenderComponents.splitText`)

- `[WEB]` Greedy word wrap over the flattened iterator, one accumulated output component per
  line. For each piece: a `\n` splits at char 10 and queues the remainder as a new sibling
  with a shallow-copied style; the measured string is `style.getFormattingCode() + text`
  (formatting codes count toward width); if adding it overflows, `trimStringToWidth(s, remaining, false)`
  cuts at the width, then backs up to the last space when one exists in the cut, else - when
  the line already has content and the piece has no space - pushes the whole piece to the
  next line.
- `[WEB]` Every produced piece gets `style.createShallowCopy()`; the fresh line gets a
  `ChatComponentText("")` root, and the final `list.add(ichatcomponent)` runs unconditionally
  - so the result always has at least one (possibly empty) trailing component.
- `[INFERRED]` A faithful port must reproduce that trailing empty component and the
  per-piece style copy; a `textwrap`-style wrapper that skips them changes line counts and
  therefore scroll heights.

## Ranked top-5

1. **Port the component tree into `chatmodel`** (`style` parent chain + `siblings` +
   iterator) and keep the `§` run parser as the cheap display path. Without it, click and
   hover events parsed off the wire are dropped. `[WEB]`+`[LOCAL]`
2. **Settle the line cap**: vanilla 100 `[WEB]`, Lunar 100 (1000 with `unlimitedChat`) `[LOCAL]`,
   ours 500 `[LOCAL]`. Pick Lunar's behaviour since it is the substrate, and fix the comment
   that claims 500 is Lunar's cap. `[LOCAL]`+`[INFERRED]`
3. **Wrap with vanilla semantics** for the chat HUD element: greedy, formatting codes count
   toward width, last-space break, shallow style copy per piece, unconditional trailing
   component. `[WEB]`
4. **Hover hit-test parity** when chat interaction lands: `-3/-27` offsets, divide by
   `chatScale`, per-`ChatComponentText` width accumulation. `[WEB]`
5. **Fade/alpha exactness** for the overlay: 200-tick window, squared curve,
   `opacity*0.9+0.1`, skip `alpha <= 3`, background at `alpha/2 << 24`. Our element draws the
   text but has no age-based fade. `[WEB]`+`[LOCAL]`

## Negative findings

- `[WEB]` The JSON component is not a plain nested tree: arrays deserialize into sibling
  chains on the first element, and style keys live on the same object as the node.
- `[WEB]` `ChatStyle` is tri-state (`Boolean null` = inherit), not a resolved flat struct; a
  flat `Style` loses the unset-vs-false distinction `getFormattingCode` depends on.
- `[WEB]` `getFormattingCode` order is colour, bold, italic, underline, obfuscated,
  strikethrough - not the order the fields are declared in.
- `[LOCAL]` No local source reads `S02PacketChat`'s routing; `joined.srg` only maps
  `fy/a()Leu;` (`func_148915_c`, the component getter), `fy/b()Z` (`func_148916_d`) and
  `fy/c()B` (`func_179841_c`, the type byte), and `bcy/a(Lfy;)V` (`NetHandlerPlayClient.func_147251_a`).
  The action-bar branch is unverified here.
- `[WEB]` `GuiNewChat` hit-testing only considers `ChatComponentText` children, so a
  translated or selector node is not clickable through it.

## Open questions

- How much of `GuiNewChat` does Lunar's `GuiNewChatMessageMixin` replace vs wrap? `research/65`
  §1.3 has the source lines; the wrapping loop is the part that matters for the cap.
- Does `S02PacketChat` type 1/2 reach the action bar instead of the chat list in 1.8.9? Read
  `NetHandlerPlayClient.handleChat` before implementing.
- Should `chatmodel` accept `&` codes? We do today (`[LOCAL]` `text.rs` tests), vanilla does
  not - keep it as an input-side convenience only if the display path stays `§`-exact.
