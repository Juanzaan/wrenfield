# Chat / social - Lunar corpus map

Area: chat overlay, chat tabs, popups, search, emoji, chat filters, chat bridges,
Apollo chat integration, conversations, notifications and friends/social UI.
Jar: Lunar Client 2.23.41 (`%TEMP%\lunar-re`, 19,499 extracted classes; `lunar-re.jar` for decompile).

## How these were found

- **Needles in the constant pool.** Every class file under the jar was searched for
  `ChatLine`, `GuiNewChat`, `ChatTab`, `ChatPopup`, `Friend`, `Conversation`, `Notification`,
  `emoji`, `party`, `message` with ripgrep in binary mode; 765 raw hits, 83 inside the
  obfuscated `com.moonsworth.lunar` tree.
- **Known names from the dossiers.** `research/29` (chat UI), `research/65` (chat/main-menu),
  `research/95`/`98` (chat geometry) supplied the CHAT module tree, the chat bridges and the
  popup/tab/emoji families; those classes were re-located in the jar and re-used.
- **Package sweep.** The chat feature package `iuribgnvrjlohh` (90 classes), its filter
  sibling `oviaglhduxflaa` (18), the chat bridge package `rkpqyrmmjgnvwb` (60) and the
  social packages (`ssmpdelqclmntm` 125, `ydptiubsdwnvdh` 43, social UI 102) were scanned
  class by class.
- **Constant-pool classification.** For each class the printable constant-pool strings were
  extracted and filtered (option ids, enum labels, resource paths, push/proto type names).
  That is the Evidence column; a role is only [LOCAL] when the artifact itself shows it.
- **Superclass / interface chains.** `extends rryjgwqvmdohei` (mod), `implements dbbwkvcuhzvwem`
  (chat feature contract), `ruqozytktnspky` (UI page payload), `soeigjzhrmhhib` (push handler).
- **Reversal matching.** Each obf class string set was intersected with the readable
  2.22.35 Reversal tree (`%TEMP%\swarm\web\Lunar-Client-Reversal`); only a token that
  occurs in exactly one Reversal file was accepted as a match. Bridge classes were matched
  by their un-obfuscated `bridge$` method names instead.

Conventions:

- Obf names in the table are relative to `com.moonsworth.lunar.`; the JSON index stores the full binary name.
- Inner classes and records are folded into their outer class row unless they carry a distinct role.
- `[LOCAL]` = read directly from the jar artifact (decompiled source, header or constant pool).
- `[INFERRED]` = role deduced from structure/strings, not confirmed by source.
- Reversal names are simple class names from the 2.22.35 readable tree; `-` means no structural match was established.

## Class map (124 classes)

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.rdllifgjhgpiin` | CHAT mod root; owns every chat child feature | getId()=="CHAT"; extends rryjgwqvmdohei; registers CHAT_EMOJI_CHILD/CHAT_TABS_CHILD/CHAT_POPUPS_CHILD | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.amhlxjoxpxuczg` | General chat settings (height, shadow, smooth scroll, unlimited, line budgets) | unlimitedChat, chatHeight, chatShadow, disableChat, noCloseMyChat, smoothChat, smoothChatSpeed, longChatSingleplayer, modernChatLengthHypixel | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.ppsxwuxgaosxhc` | Mentions / chat ping detection and ping sound | chatPing, chatPingSound, chatPingExactMatch; "spooked into the lobby!", "joined the lobby!", "has joined" | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.uciuftploglsyt` | Chat visibility / peek / opacity / wheel-scroll options | chatVisibilityKeybind, chatPeekKeybind, chatPeekScrolling, chatBackgroundOpacity, inputFieldOpacity | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.hcqascfnemlxdi` | Own-name highlighting and restyle | chatNameColor, chatNameBold/Italic/Underline/Strikethrough/Obfuscated | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.oxtclneydiyyuc` | Profanity filter (tiers + custom filter file) | profanity, stopProfaneMessages, openFilter, reloadFilter, profanity_filter.txt | Chat (ProfanityFilter) | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.xzxmacmreuzkdq` | Message stacking with [xN] suffix | stackMessages, stackMessagesTimeBased, timeBasedStackMessagesTimeframe, chatStackIgnoreBlank/Break; " [x"; Data(stackSize,timestamp) | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.buxiztgdhbbhek` | Chat heads (player-skin avatars beside lines) | chatHeads, chatHeadsFetchUnknown, bridge$getGuiIngame, bridge$getChatGUI, bridge$messageAddedByApollo | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.zhmwxuazgwvbat` | Timestamp prefix on chat lines | chatTimestamps, timestampColor, showBrackets, bracketsColor, twelveHourClock, showAmPm, showSeconds | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.izvjvulrnxxgjc` | Copy-chat (right click / keybind) | copyChat, copyChatRightClick, copyChatBind, copyChatDebugBind, copiedMessage | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.jffjothpxanyqy` | Chat command aliases (/alias -> /command) | CHAT_COMMAND_ALIASES_CHILD, aliases, caseSensitive, add, remove | ChatCommandAliases | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.zhjfmhvwtnzlgl` | Hover link image preview (URL whitelist, cache, thread) | hover_image, "Hover Image Preview Downloader #%d", lunr.pics, imgur.com, max size 10, expire 5 min | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.jloveddphwmcgc` | Drawn-line cap (500) and chat line slicing | bridge$getDrawnLines, subList, bridge$getLinesPerPage, bridge$rescaleChat | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.mklvsdzjxvppul` | Chat-height service registration | implements tvmezeskvgcnti; "mod-chat" | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wjzfoflmxrhrev` | Chat listener registration | implements rvrmqimyicjsuy; "mod-chat" | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.mcotvievxqlyvd.wxqwrjgrchhykg` | Chat service registration | implements synzhncznyfcsf; "mod-chat" | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qihlopkgrkuaws.qxqqmbpibswwgd` | Chat service registration (xkmlwkkiefwwae) | "mod-chat"; rdllifgjhgpiin | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.mknaewfcvgtglk` | Chat service bound to GuiChat bridge | implements pykoahktnnvhni; ntvqapeqbmmokb | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.ugdszlucpskftm` | CHAT_TABS_CHILD module: options and tab-bar Y offset | chatTabsRememberTab, chatTabsShowTabOutsideChat, chatTabsShowTabWithoutMessages, chatTabsSwitchOnCommand, chatTabsSwitchKeybind (KEY_TAB), CHAT_TABS_CHILD | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.nmcvfunzagpggg` | Tab manager: routing, per-tab prefix, switching, input rewrite | "/msg ", "player:", startsWith, bridge$getInputText, bridge$getCurrentScreen | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.cdzdjetwkvytkd` | Tab strip renderer, hit test and overflow arrows | ARROW_WIDTH, bridge$isBedChat, bridge$isChatHidden, scrollStep enum, getStartX | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.jbdqzgzjhfdbtu` | Routes incoming lines into tabs and caps history | bridge$getLunarID, bridge$isAddedByApollo, bridge$getScrollPosition, removeLast, getUnreadCount | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.ifxqsrmtloogur` | Tab registry and ordering (ALL, PM, built-in, custom, player) | tabAll, tabPrivate, tabPlaceholder, BUILT_IN, removeIf | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.fciwkoxbtqrfrv` | Tab model base (id, type, name, lines, unread, input prefix) | getInputPrefix, getUnreadCount, getId, currentTimeMillis | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.fciwkoxbtqrfrv$inbwnirgyrjrnj` | Tab kind enum | BUILT_IN | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.jmgyxkbdffjuxk` | Custom-rule tab (wildcards, negation) | getId, getInputPrefix, xlqulgqzsevbsw query matcher | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.jxdzbotdyseewr.lritxotvzixfss` | Tab type enum (ALL, PM, PARTY, GUILD, COOP, SOCIAL, players, custom) | PARTY, CHAT_TAB_PARTY, tabParty, guild, tabGuild, coop, social, BUILT_IN | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.jxdzbotdyseewr.wwedggpmxldnhn` | Party/guild/coop/social tab routing | /pc, /pchat, /gc, /gchat, /oc, /cc; "You are AFK. "; "Friends (Page %d of %d)" | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.rflvlrllymmxxm` | Per-tab settings base | chatTabHideFromAll, chatTabSound, chatTabOverrideBackgroundColor, chatTabBackgroundColor, chatTabUnreadBadge | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.dewchtwnsufbfu` | Custom-tab settings | chatTabCustomName, chatTabCustomRule, chatTabCustomInputPrefix | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.llgrwqhecgbbqy` | Private-message tab settings | chatTabLockRecipient, CHAT_TAB_PRIVATE | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.nehceoqtqkiszg` | Player-tab settings | chatTabCloseInactive, chatTabInactiveMinutes, chatTabCloseOnSwitch, CHAT_TAB_PLAYERS | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.xoqcurlzuotdxp` | Custom-tab registry and options | CHAT_TAB_CUSTOM, CHAT_TAB_CUSTOM_, tabs, add, remove, randomUUID | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.daigjicihyptfk` | PM/whisper sender detector (regex set + click events) | "^From ...", "whispers to you:", "^To ...", SUGGEST_COMMAND, commands.message.display.incoming/outgoing | GuiChat (helper) | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.toculdmggrfxzq` | CHAT_POPUPS_CHILD options | chatPopupsPosition, chatPopupsMaxShown, chatPopupsHideMessage, chatPopupsSound, chatPopupsOverrideDuration, chatPopupsDurationSeconds, keybinds | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.pzthybxcvtqqyc` | Popup store, cap 20, keybind actions, click handling | bridge$sendCommand, findFirst, ifPresent | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.cvovyfzoxulyfz` | Popup overlay renderer | TOP_CENTER..BOTTOM_RIGHT, bridge$getWidth/Height, bridge$wrapLines, "%d:%02d", morePopups | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.dkqlocujmrkvxp` | Popup record (id, title, subtitle, options, expiry) | isExpired, monotonicTimeMillis | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.nsdszlvuymzych` | Popup anchor enum | topCenter, topLeft, topRight, bottomLeft, bottomRight | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.cnajsyoieobjgg` | Popup parser base | isActive | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.nmpdpvenuqyrvx` | Friend/party/guild/duel popup parser | "You are now friends with", "You have joined ... party!", "has requested to join the Guild!", /friend deny, "seconds to accept" | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.nmpdpvenuqyrvx$dweftowjnonvve` | Popup request kind enum | FRIEND, PARTY, acceptCommand, defaultSeconds, titleKey | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.hwtccahyydasfp` | Essentials /tpaccept popup parser | "^To teleport, type /tpaccept.", "This request will timeout after (\\d{1,6}) seconds.", essentials-teleport- | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.arkzpxlcaetixe` | CHAT_POPUPS_DEBUG simulator (friend/party/guild/duel spoof) | chatPopupsDebugFriendRequest, chatPopupsDebugPartyInvite, chatPopupsDebugGuildInvite, chatPopupsDebugDuelRequest, "You are now friends with" | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.ejgdrqkhziuoxz` | Chat search feature and options | chatSearch, chatSearchKeybind (KEY_F), chatSearchHighlightStyle, chatSearchUnderlineColor, chatSearchBackgroundColor, chatSearchOnlyShowMatches | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.dxqamazzmxoaea` | Search index over drawn chat lines and match spans | bridge$getDrawnLines, bridge$getText, bridge$getTextWidth, firstKey | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.vqsigvypmsrogi` | Search UI row: icons, counter, placeholder, highlight rects | icons/assets/magnifying-glass-12x12.png, arrow-down-17x17.png, resultCounter, noResults, searchPlaceholder | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.qxwdjbvhajasra` | Search highlight style enum | highlightOff, highlightUnderline, highlightBackground | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.apnuxpmezxerdn` | Emoji shortcode database loader (shortcodes.json) | /assets/lunar/emoji/shortcodes.json, shortcodes, unicodeAll, unicodeModern, characters, textSymbols | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.yqsgumctyrjkks` | Emoji Adventure component transformer (font lunar:emoji) | "emoji", ComponentTransform, \\uFE0F, appendCodePoint, Key | ChatEmojiTransformer | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.yyvachggocozav` | Shortcode <-> unicode conversion | appendReplacement, appendTail, codePointAt, quoteReplacement | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.rrlognwswbtqwe` | Emoji search and ranking | joy, sob, heart, skull, fire, pray, "+1", sparkles, eyes, tada, rofl | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.qcowcztsagudtj` | Emoji usage and favourites store (chat_emoji.json) | chat_emoji.json, chat_emoji.json.corrupt, uses, favorites | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.uclzwlvutkwych` | Extracts emoji font definition and sheets to disk | assets/lunar/font/emoji.json, assets/lunar/textures/font/emoji_, assets/minecraft/font/default.json, "Extracting chat emoji font" | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.vkakxigzrwqbcg` | Emoji picker button draw/click geometry | textures/font/emoji_, smile, setCancelled | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.rfytxbuwsvnyas` | Emoji picker screen state and insertion | glyphs, frequent, favorites, side, focusSearch, anchorX, bridge$insertText | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.uaejxopbmdtoqb` | CHAT_EMOJI_CHILD module | CHAT_EMOJI_CHILD, chatEmojiUnicodeOnly, chatEmojiConvertShortcodes, chatEmojiSendShortcodes, chatEmojiPickerButton, chatEmojiPickerSide | Chat | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.vyvabcxqtbwkpo` | Registers the chatEmoji settings page | "chatEmoji"; implements jffkdndbsimhup | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.pktglvsehgxbri` | Emoji entry record | Entry | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.zsrppmdcoscqpr` | Emoji name string helper | startsWith, lastIndexOf, substring | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.rgilyhosqgvrlc` | Chat channel filters (short names, hide party/guild/team/PM/join/leave, MOTD collapse) | shortChannelNames, "Party > ", removeGuildMotd, hideGuildChat, "Guild: Message Of The Day" | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.txvqooevketdlo` | AutoFriend (accept friend requests) | autoFriend, "Friend request from ", bridge$sendCommand | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.zivjkqjnubdwwa` | AutoGG / anti-GG | autoGG, antiGG, autoGGMessage, "good game" | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.wygqypskptxdhg` | Removes guild tag from tab list | removeGuildOnTab, replaceLiteral | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.twyneblmxdsden` | Hypixel mods registry (AutoGG, LevelHead ids) | HYPIXEL_MOD, AutoGG, "Auto GG", Level Head | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ckvgoamlferzdw` | AutoWho command | autoWho, bridge$sendCommand, bridge$getPlayer | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.iwrbcyvtomgnlw` | LevelHead display | levelHead, levelHeadSource, levelAbove, levelColor | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ldapfgvjaytxgm` | Hypixel TPS HUD | HYPIXEL_TPS, rollingAverageWindow, "TPS: 20.0" | HypixelTps | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.jkhddlbksblbzk` | AutoTip | autoTip, autoTipMessages | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ouxerqgegrdbwv` | AutoTip message display enum | SHOW_ALL, HIDE_ERRORS, HIDE_ALL, autoTipMessagesShowAll | - | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.miuehwfixbiekl` | Hypixel command autocomplete | hypixelAutocomplete, startsWith, endsWith | HypixelMods | LOCAL |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.bhlabadjlhrojn` | Chat/rank symbol map enum | getByCode, getSymbol, charAt | - | INFERRED |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.fctajqimovjwoj` | Nametag prefix manager | nametagPrefix, randomLevelMin, randomLevelMax | - | INFERRED |
| `client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.iryaqtsznofbdz` | User-list whitelist | getValues | UserListWhitelist | INFERRED |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.lgjoztdiemxlpw` | GuiNewChat bridge (whole chat draw model) | bridge$addMessage(WithLunarId), bridge$deleteMessageByLunarId, bridge$getDrawnLines, bridge$getLinesPerPage, bridge$scrollChat, bridge$getChatBottom | GuiNewChatBridge | LOCAL |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.ntvqapeqbmmokb` | GuiChat input bridge | bridge$getInputText/SelectionStart/End/MaxLength, bridge$insertText, bridge$isSuggestionOverlayVisible, bridge$isBedChat | - | LOCAL |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.hbikqjaabknuyk` | GuiIngame bridge (chat GUI access, titles) | bridge$getChatGUI, bridge$renderGameOverlay, bridge$displayTitle, bridge$getTitleScale | GuiIngameBridge | LOCAL |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.fegpoiizpbvtlt` | Chat-line bridge | chat line extension methods | ChatLineBridge | INFERRED |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.ebytfucgycmqrj.uduacgcaojqnjw.ewnpmjqovdwswa.shcbndivczlhxf` | Chat message get/set bridge | bridge$getChatMessage, bridge$setChatMessage | ChatLineBridge (helper) | INFERRED |
| `dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.qdjjoevkelbyjr` | Overlay message bridge | lunar$wroteOverlayMessage, lunar$clearOverlayMessage | - | INFERRED |
| `client.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv.owfkcmzmwvmkui` | Apollo chat module accessor | bridge$getChatGUI; imports lgjoztdiemxlpw | - | LOCAL |
| `com.lunarclient.apollo.mods.impl.ModChat` | Apollo-facing chat mod object | class name | Chat module | LOCAL |
| `com.lunarclient.apollo.chat.v1 family` | Server-driven chat tab/popup/button protos | ChatTab, ChatPopup, ChatPopupOption, ChatButton, DisplayChatPopupMessage, DisplayChatTabsMessage, DisplayChatButtonsMessage, Remove/Reset/Update messages | Apollo chat models | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.eskltbwdcoskoi` | Conversation message-embed base (JSON provider) | provide(), ctor(ConversationMessageEmbed) | MessageEmbed | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.eskltbwdcoskoi$iidsiglworovog` | Embed type enum | EmbedType | EmbedType | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.yvidfqzbmaavem` | Conversation limits + sticker packs + emoji categories model | participantLimit, totalConversations, maxMessageLength, stickerPacks, emojiCategories | StickerStore | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj` | System-event model (sealed event/sender cases) | EventCase, SenderCase, hasActor, getPinned | SystemEvent | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$oqqrolelqtwnqc` | Name-change event | NAME_CHANGE, "changed conversation name", newName | NameChangeEvent | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$wuzzuclbdiygcq` | Icon-change event | ICON_CHANGE, "changed conversation icon to", newIconUrl | IconChangeEvent | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$wjajvwrcgrmgbx` | Pinned-message event | "pinned a message", pinnedMessageId | PinnedEvent | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$jghfwcoawxxjpl` | Participant-left event | "left the conversation", leftMember | LeaveEvent | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$kvqskemxaksmcn` | System-event kind enum | SystemEventType (event-kind field) | SystemEventType | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.tacudupzvtnmal` | Conversation settings/policies model | INVITE_POLICY_UNSPECIFIED, NAME_POLICY_UNSPECIFIED, ICON_POLICY_UNSPECIFIED, participantLimit | Conversation | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax` | Message contents base | MessageContents; implements ruqozytktnspky | MessageContents | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax$ksklqfvpynopnb` | Message content type enum | MessageContentType | MessageContentType | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax$sxoovcopndybpi` | Message content type enum (second half) | MessageContentType | MessageContentType | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax$mkeobgjwkkxvgj` | System-event contents | SystemEventContents | SystemEventContents | LOCAL |
| `client.ssmpdelqclmntm.abobsuhlnfztem.ampmhxkprqextr` | Message content variant (plain text) | implements ruqozytktnspky | PlainTextContents | INFERRED |
| `client.ssmpdelqclmntm.abobsuhlnfztem.fqpdpmbusweppk` | Message content variant | implements ruqozytktnspky | - | INFERRED |
| `client.ssmpdelqclmntm.tjixtywkzcfmfd.sjvdlnsxytsefy` | Friend gift-request entry | friendUuid, packageId, packageImageUrl, bonusPoints | - | LOCAL |
| `client.ssmpdelqclmntm.tjixtywkzcfmfd.twyytcifgtycaf` | Friend gift-request list model | ListFriendGiftRequestsResponse, campaign, requests, limitReached | FriendApi | LOCAL |
| `client.ssmpdelqclmntm.qjjiqaqkupayru.dmwdyewdbsadfu` | Discovery section (cards) | DiscoverySection, cardSize, getId, getName, getEmoji | DiscoverySection | LOCAL |
| `client.ssmpdelqclmntm.qjjiqaqkupayru.zmrnnbzhkbpzkz` | Discovery card entry | getName, getEmoji | - | LOCAL |
| `client.ydptiubsdwnvdh.dfoqofzwphurjv` | Conversation websocket push router (all Conversation*Push) | ConversationMessagePush, ConversationAddParticipantsPush, RefreshConversationsPush, ConversationUpdateIconPush | ConversationManager | LOCAL |
| `client.ydptiubsdwnvdh.tmjdwlweknnwct` | Chat + desktop notification push handler | DisplayChatMessagePush, DisplayNotificationPush, getNotificationTitle, bridge$addMessage | NotificationManager | LOCAL |
| `client.ydptiubsdwnvdh.wccyylbmxmtvqm` | Online-friend presence model | FriendCase, ONLINE_FRIEND, getOnlineFriend, getUsername | FriendStatus | LOCAL |
| `client.ydptiubsdwnvdh.mhbzawwgcephoz` | Notification display settings enum | showNotifications, protobufToEnum, fromProtobuf | NotificationType | LOCAL |
| `client.ydptiubsdwnvdh.imouxumxxibufw` | Notification model (time, player, lunarPlus) | timeSent, timeSentMs, lunarPlus, getPlayer | Notification | LOCAL |
| `client.ydptiubsdwnvdh.sahaerkfabtmlb` | Websocket RPC channel implementation | RpcChannel, WebSocketRpcResponse, callMethod, ServiceDescriptor | RpcChannelImpl | LOCAL |
| `client.ydptiubsdwnvdh.bwpwajiczcwmzt` | Asset-server websocket client | WebSocketClient, ContentsCase, AbortPolicy | AssetServerClient | LOCAL |
| `client.ydptiubsdwnvdh.eqirmgagqsspdb` | Websocket handshake/auth handler | AUTH_SUCCESS, ENCRYPTION_REQUEST, setIdentity, setInitiator | WebSocketClientHandler | LOCAL |
| `client.ydptiubsdwnvdh.lsgphfcvccrohx` | Asset-server handshake/auth bootstrap | "Unable to create AssetServer handshake", "Superseded authenticator connection" | AssetServerClient | LOCAL |
| `client.ydptiubsdwnvdh.soeigjzhrmhhib` | Push-handler service interface | rkbikpkvgvadnj | - | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ggttmuflhhnotn` | Registers the friends and friendsChat UI pages | @AutoService; "friends", "friendsChat", vjgqnlapmpdngb::new, ttyjaphujvygzd::new | FriendsGuiExtension | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ecywvtrfblplkz` | Conversation client: list, refresh, send message | refreshConversations, getConversations, sendConversationMessage, unfocusConversations | ConversationManager | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ecywvtrfblplkz$eirtlsrwdwcxlj` | Conversation/message id record | conversationId, clientMessageId | - | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.vjgqnlapmpdngb` | Friend list and add-friend API + status enum | addFriend, STATUS_OK, STATUS_ALREADY_FRIENDS, STATUS_FRIEND_LIST_FULL, STATUS_FRIEND_REQUEST_NOT_FOUND | FriendRequestManager | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ttyjaphujvygzd` | Sends a friend chat message | sendFriendMessage, currentTimeMillis, newBuilder | FriendChatMessage | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.mgubupixapjegk` | Conversation icon picking/upload | conversation:iconPicked, conversation:iconUpload, conversation:chatImagesPicked | ConversationImageUploader | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.dsaciavnddenam` | HTTP utility for the social API | HttpUtil (weak auto-match) | - | INFERRED |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.shftkejpsgyluz` | Hosted-world invite-friend modal | inviteFriend, gui.hostedWorldInvite, bridge$getPlayers | HostedWorldNotification | INFERRED |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.qvztktrzawnxly` | Popup action dispatcher | invokeAction, "Ignoring popup with unknown type %s" | NotificationManager | LOCAL |
| `client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.iglvjzftqepjcn` | Friend gift privacy setting | setIncomingGiftPrivacy, friend-gift-requests URL | FriendApiLegacy | LOCAL |
| `client.ui.osr.aoxzbkdoqtmttp.phjkbfrvdsnnpg` | UI page/route descriptor for "friends" (and locker/emoji/account pages) | "friends", hostedWorldsConfirmation, emojiPicker, accountSettings, themeSelector | - | LOCAL |

## Proto / API families (generated, folded)

These are generated protobuf/API surfaces, listed as families instead of one row per
message/OrBuilder/Builder companion:

- `com.lunarclient.apollo.chat.v1.*` - `ChatTab`, `ChatPopup`, `ChatPopupOption`, `ChatPopupResponseMessage`, `ChatButton`, `DisplayChatPopupMessage`, `DisplayChatTabsMessage`, `DisplayChatButtonsMessage`, `RemoveChatPopupMessage`, `RemoveChatTabMessage`, `ResetChatPopupsMessage`, `ResetChatTabsMessage`, `UpdateChatTabMessage`, `SchemaProto`. [LOCAL]
- `com.lunarclient.apollo.button.v1.SelectChatTabAction` - chat-tab button action. [LOCAL]
- `com.lunarclient.apollo.notification.v1.*` - `DisplayNotificationMessage`, `ResetNotificationsMessage`, `SchemaProto`; `com.lunarclient.apollo.module.notification.Notification(Module/Impl)`. [LOCAL]
- `com.lunarclient.websocket.conversation.v1.*` - friend/group conversation pushes, requests and responses (`ConversationMessagePush`, `RefreshConversationsPush`, `AddConversationParticipantsRequest`, ...). [LOCAL]
- `com.lunarclient.websocket.notification.v1.*` - `DisplayNotificationPush`, `DisplayChatMessagePush`. [LOCAL]

## Counts

- classes mapped: **124**
- high confidence `[LOCAL]`: **114**
- medium confidence `[INFERRED]`: **10**
- low confidence: **0** (uncertain classes were left out rather than guessed)
- decompiled for this map: **4** (`yvidfqzbmaavem`, `twyytcifgtycaf`, `ggttmuflhhnotn`, `dfoqofzwphurjv`), plus 207 already-decompiled chat classes in `%TEMP%\lunar-chat-src2..5` read as source. The rest were classified from headers/constant pool.
- corpus searched: 19,499 classes in `%TEMP%\lunar-re`; Reversal tree 2.22.35 for name matching.

## JSON index

```json
[
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.rdllifgjhgpiin",
        "role":  "CHAT mod root; owns every chat child feature",
        "evidence":  "getId()==\"CHAT\"; extends rryjgwqvmdohei; registers CHAT_EMOJI_CHILD/CHAT_TABS_CHILD/CHAT_POPUPS_CHILD",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.amhlxjoxpxuczg",
        "role":  "General chat settings (height, shadow, smooth scroll, unlimited, line budgets)",
        "evidence":  "unlimitedChat, chatHeight, chatShadow, disableChat, noCloseMyChat, smoothChat, smoothChatSpeed, longChatSingleplayer, modernChatLengthHypixel",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.ppsxwuxgaosxhc",
        "role":  "Mentions / chat ping detection and ping sound",
        "evidence":  "chatPing, chatPingSound, chatPingExactMatch; \"spooked into the lobby!\", \"joined the lobby!\", \"has joined\"",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.uciuftploglsyt",
        "role":  "Chat visibility / peek / opacity / wheel-scroll options",
        "evidence":  "chatVisibilityKeybind, chatPeekKeybind, chatPeekScrolling, chatBackgroundOpacity, inputFieldOpacity",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.hcqascfnemlxdi",
        "role":  "Own-name highlighting and restyle",
        "evidence":  "chatNameColor, chatNameBold/Italic/Underline/Strikethrough/Obfuscated",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.oxtclneydiyyuc",
        "role":  "Profanity filter (tiers + custom filter file)",
        "evidence":  "profanity, stopProfaneMessages, openFilter, reloadFilter, profanity_filter.txt",
        "reversal":  "Chat (ProfanityFilter)",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.xzxmacmreuzkdq",
        "role":  "Message stacking with [xN] suffix",
        "evidence":  "stackMessages, stackMessagesTimeBased, timeBasedStackMessagesTimeframe, chatStackIgnoreBlank/Break; \" [x\"; Data(stackSize,timestamp)",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.buxiztgdhbbhek",
        "role":  "Chat heads (player-skin avatars beside lines)",
        "evidence":  "chatHeads, chatHeadsFetchUnknown, bridge$getGuiIngame, bridge$getChatGUI, bridge$messageAddedByApollo",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.zhmwxuazgwvbat",
        "role":  "Timestamp prefix on chat lines",
        "evidence":  "chatTimestamps, timestampColor, showBrackets, bracketsColor, twelveHourClock, showAmPm, showSeconds",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.izvjvulrnxxgjc",
        "role":  "Copy-chat (right click / keybind)",
        "evidence":  "copyChat, copyChatRightClick, copyChatBind, copyChatDebugBind, copiedMessage",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.jffjothpxanyqy",
        "role":  "Chat command aliases (/alias -\u003e /command)",
        "evidence":  "CHAT_COMMAND_ALIASES_CHILD, aliases, caseSensitive, add, remove",
        "reversal":  "ChatCommandAliases",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.zhjfmhvwtnzlgl",
        "role":  "Hover link image preview (URL whitelist, cache, thread)",
        "evidence":  "hover_image, \"Hover Image Preview Downloader #%d\", lunr.pics, imgur.com, max size 10, expire 5 min",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.jloveddphwmcgc",
        "role":  "Drawn-line cap (500) and chat line slicing",
        "evidence":  "bridge$getDrawnLines, subList, bridge$getLinesPerPage, bridge$rescaleChat",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.mklvsdzjxvppul",
        "role":  "Chat-height service registration",
        "evidence":  "implements tvmezeskvgcnti; \"mod-chat\"",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wjzfoflmxrhrev",
        "role":  "Chat listener registration",
        "evidence":  "implements rvrmqimyicjsuy; \"mod-chat\"",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.mcotvievxqlyvd.wxqwrjgrchhykg",
        "role":  "Chat service registration",
        "evidence":  "implements synzhncznyfcsf; \"mod-chat\"",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qihlopkgrkuaws.qxqqmbpibswwgd",
        "role":  "Chat service registration (xkmlwkkiefwwae)",
        "evidence":  "\"mod-chat\"; rdllifgjhgpiin",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.mknaewfcvgtglk",
        "role":  "Chat service bound to GuiChat bridge",
        "evidence":  "implements pykoahktnnvhni; ntvqapeqbmmokb",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.ugdszlucpskftm",
        "role":  "CHAT_TABS_CHILD module: options and tab-bar Y offset",
        "evidence":  "chatTabsRememberTab, chatTabsShowTabOutsideChat, chatTabsShowTabWithoutMessages, chatTabsSwitchOnCommand, chatTabsSwitchKeybind (KEY_TAB), CHAT_TABS_CHILD",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.nmcvfunzagpggg",
        "role":  "Tab manager: routing, per-tab prefix, switching, input rewrite",
        "evidence":  "\"/msg \", \"player:\", startsWith, bridge$getInputText, bridge$getCurrentScreen",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.cdzdjetwkvytkd",
        "role":  "Tab strip renderer, hit test and overflow arrows",
        "evidence":  "ARROW_WIDTH, bridge$isBedChat, bridge$isChatHidden, scrollStep enum, getStartX",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.jbdqzgzjhfdbtu",
        "role":  "Routes incoming lines into tabs and caps history",
        "evidence":  "bridge$getLunarID, bridge$isAddedByApollo, bridge$getScrollPosition, removeLast, getUnreadCount",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.ifxqsrmtloogur",
        "role":  "Tab registry and ordering (ALL, PM, built-in, custom, player)",
        "evidence":  "tabAll, tabPrivate, tabPlaceholder, BUILT_IN, removeIf",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.fciwkoxbtqrfrv",
        "role":  "Tab model base (id, type, name, lines, unread, input prefix)",
        "evidence":  "getInputPrefix, getUnreadCount, getId, currentTimeMillis",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.fciwkoxbtqrfrv$inbwnirgyrjrnj",
        "role":  "Tab kind enum",
        "evidence":  "BUILT_IN",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.jmgyxkbdffjuxk",
        "role":  "Custom-rule tab (wildcards, negation)",
        "evidence":  "getId, getInputPrefix, xlqulgqzsevbsw query matcher",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.jxdzbotdyseewr.lritxotvzixfss",
        "role":  "Tab type enum (ALL, PM, PARTY, GUILD, COOP, SOCIAL, players, custom)",
        "evidence":  "PARTY, CHAT_TAB_PARTY, tabParty, guild, tabGuild, coop, social, BUILT_IN",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.rwnyhxxezmbuzr.jxdzbotdyseewr.wwedggpmxldnhn",
        "role":  "Party/guild/coop/social tab routing",
        "evidence":  "/pc, /pchat, /gc, /gchat, /oc, /cc; \"You are AFK. \"; \"Friends (Page %d of %d)\"",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.rflvlrllymmxxm",
        "role":  "Per-tab settings base",
        "evidence":  "chatTabHideFromAll, chatTabSound, chatTabOverrideBackgroundColor, chatTabBackgroundColor, chatTabUnreadBadge",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.dewchtwnsufbfu",
        "role":  "Custom-tab settings",
        "evidence":  "chatTabCustomName, chatTabCustomRule, chatTabCustomInputPrefix",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.llgrwqhecgbbqy",
        "role":  "Private-message tab settings",
        "evidence":  "chatTabLockRecipient, CHAT_TAB_PRIVATE",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.nehceoqtqkiszg",
        "role":  "Player-tab settings",
        "evidence":  "chatTabCloseInactive, chatTabInactiveMinutes, chatTabCloseOnSwitch, CHAT_TAB_PLAYERS",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.gqnbbyiyclvrkh.xoqcurlzuotdxp",
        "role":  "Custom-tab registry and options",
        "evidence":  "CHAT_TAB_CUSTOM, CHAT_TAB_CUSTOM_, tabs, add, remove, randomUUID",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.bimwsywvsvgghp.daigjicihyptfk",
        "role":  "PM/whisper sender detector (regex set + click events)",
        "evidence":  "\"^From ...\", \"whispers to you:\", \"^To ...\", SUGGEST_COMMAND, commands.message.display.incoming/outgoing",
        "reversal":  "GuiChat (helper)",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.toculdmggrfxzq",
        "role":  "CHAT_POPUPS_CHILD options",
        "evidence":  "chatPopupsPosition, chatPopupsMaxShown, chatPopupsHideMessage, chatPopupsSound, chatPopupsOverrideDuration, chatPopupsDurationSeconds, keybinds",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.pzthybxcvtqqyc",
        "role":  "Popup store, cap 20, keybind actions, click handling",
        "evidence":  "bridge$sendCommand, findFirst, ifPresent",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.cvovyfzoxulyfz",
        "role":  "Popup overlay renderer",
        "evidence":  "TOP_CENTER..BOTTOM_RIGHT, bridge$getWidth/Height, bridge$wrapLines, \"%d:%02d\", morePopups",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.dkqlocujmrkvxp",
        "role":  "Popup record (id, title, subtitle, options, expiry)",
        "evidence":  "isExpired, monotonicTimeMillis",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.nsdszlvuymzych",
        "role":  "Popup anchor enum",
        "evidence":  "topCenter, topLeft, topRight, bottomLeft, bottomRight",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.cnajsyoieobjgg",
        "role":  "Popup parser base",
        "evidence":  "isActive",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.nmpdpvenuqyrvx",
        "role":  "Friend/party/guild/duel popup parser",
        "evidence":  "\"You are now friends with\", \"You have joined ... party!\", \"has requested to join the Guild!\", /friend deny, \"seconds to accept\"",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.nmpdpvenuqyrvx$dweftowjnonvve",
        "role":  "Popup request kind enum",
        "evidence":  "FRIEND, PARTY, acceptCommand, defaultSeconds, titleKey",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtzfkryxcbhtmc.bwvhtqtbjmskbj.hwtccahyydasfp",
        "role":  "Essentials /tpaccept popup parser",
        "evidence":  "\"^To teleport, type /tpaccept.\", \"This request will timeout after (\\\\d{1,6}) seconds.\", essentials-teleport-",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.arkzpxlcaetixe",
        "role":  "CHAT_POPUPS_DEBUG simulator (friend/party/guild/duel spoof)",
        "evidence":  "chatPopupsDebugFriendRequest, chatPopupsDebugPartyInvite, chatPopupsDebugGuildInvite, chatPopupsDebugDuelRequest, \"You are now friends with\"",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.ejgdrqkhziuoxz",
        "role":  "Chat search feature and options",
        "evidence":  "chatSearch, chatSearchKeybind (KEY_F), chatSearchHighlightStyle, chatSearchUnderlineColor, chatSearchBackgroundColor, chatSearchOnlyShowMatches",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.dxqamazzmxoaea",
        "role":  "Search index over drawn chat lines and match spans",
        "evidence":  "bridge$getDrawnLines, bridge$getText, bridge$getTextWidth, firstKey",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.vqsigvypmsrogi",
        "role":  "Search UI row: icons, counter, placeholder, highlight rects",
        "evidence":  "icons/assets/magnifying-glass-12x12.png, arrow-down-17x17.png, resultCounter, noResults, searchPlaceholder",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.qtfdtfdpjctofq.qxwdjbvhajasra",
        "role":  "Search highlight style enum",
        "evidence":  "highlightOff, highlightUnderline, highlightBackground",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.apnuxpmezxerdn",
        "role":  "Emoji shortcode database loader (shortcodes.json)",
        "evidence":  "/assets/lunar/emoji/shortcodes.json, shortcodes, unicodeAll, unicodeModern, characters, textSymbols",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.yqsgumctyrjkks",
        "role":  "Emoji Adventure component transformer (font lunar:emoji)",
        "evidence":  "\"emoji\", ComponentTransform, \\\\uFE0F, appendCodePoint, Key",
        "reversal":  "ChatEmojiTransformer",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.yyvachggocozav",
        "role":  "Shortcode \u003c-\u003e unicode conversion",
        "evidence":  "appendReplacement, appendTail, codePointAt, quoteReplacement",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.rrlognwswbtqwe",
        "role":  "Emoji search and ranking",
        "evidence":  "joy, sob, heart, skull, fire, pray, \"+1\", sparkles, eyes, tada, rofl",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.qcowcztsagudtj",
        "role":  "Emoji usage and favourites store (chat_emoji.json)",
        "evidence":  "chat_emoji.json, chat_emoji.json.corrupt, uses, favorites",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.uclzwlvutkwych",
        "role":  "Extracts emoji font definition and sheets to disk",
        "evidence":  "assets/lunar/font/emoji.json, assets/lunar/textures/font/emoji_, assets/minecraft/font/default.json, \"Extracting chat emoji font\"",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.vkakxigzrwqbcg",
        "role":  "Emoji picker button draw/click geometry",
        "evidence":  "textures/font/emoji_, smile, setCancelled",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.rfytxbuwsvnyas",
        "role":  "Emoji picker screen state and insertion",
        "evidence":  "glyphs, frequent, favorites, side, focusSearch, anchorX, bridge$insertText",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.uaejxopbmdtoqb",
        "role":  "CHAT_EMOJI_CHILD module",
        "evidence":  "CHAT_EMOJI_CHILD, chatEmojiUnicodeOnly, chatEmojiConvertShortcodes, chatEmojiSendShortcodes, chatEmojiPickerButton, chatEmojiPickerSide",
        "reversal":  "Chat",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.vyvabcxqtbwkpo",
        "role":  "Registers the chatEmoji settings page",
        "evidence":  "\"chatEmoji\"; implements jffkdndbsimhup",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.pktglvsehgxbri",
        "role":  "Emoji entry record",
        "evidence":  "Entry",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.iuribgnvrjlohh.wynurxdlosrpdg.zsrppmdcoscqpr",
        "role":  "Emoji name string helper",
        "evidence":  "startsWith, lastIndexOf, substring",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.rgilyhosqgvrlc",
        "role":  "Chat channel filters (short names, hide party/guild/team/PM/join/leave, MOTD collapse)",
        "evidence":  "shortChannelNames, \"Party \u003e \", removeGuildMotd, hideGuildChat, \"Guild: Message Of The Day\"",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.txvqooevketdlo",
        "role":  "AutoFriend (accept friend requests)",
        "evidence":  "autoFriend, \"Friend request from \", bridge$sendCommand",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.zivjkqjnubdwwa",
        "role":  "AutoGG / anti-GG",
        "evidence":  "autoGG, antiGG, autoGGMessage, \"good game\"",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.wygqypskptxdhg",
        "role":  "Removes guild tag from tab list",
        "evidence":  "removeGuildOnTab, replaceLiteral",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.twyneblmxdsden",
        "role":  "Hypixel mods registry (AutoGG, LevelHead ids)",
        "evidence":  "HYPIXEL_MOD, AutoGG, \"Auto GG\", Level Head",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ckvgoamlferzdw",
        "role":  "AutoWho command",
        "evidence":  "autoWho, bridge$sendCommand, bridge$getPlayer",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.iwrbcyvtomgnlw",
        "role":  "LevelHead display",
        "evidence":  "levelHead, levelHeadSource, levelAbove, levelColor",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ldapfgvjaytxgm",
        "role":  "Hypixel TPS HUD",
        "evidence":  "HYPIXEL_TPS, rollingAverageWindow, \"TPS: 20.0\"",
        "reversal":  "HypixelTps",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.jkhddlbksblbzk",
        "role":  "AutoTip",
        "evidence":  "autoTip, autoTipMessages",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ouxerqgegrdbwv",
        "role":  "AutoTip message display enum",
        "evidence":  "SHOW_ALL, HIDE_ERRORS, HIDE_ALL, autoTipMessagesShowAll",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.miuehwfixbiekl",
        "role":  "Hypixel command autocomplete",
        "evidence":  "hypixelAutocomplete, startsWith, endsWith",
        "reversal":  "HypixelMods",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.bhlabadjlhrojn",
        "role":  "Chat/rank symbol map enum",
        "evidence":  "getByCode, getSymbol, charAt",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.fctajqimovjwoj",
        "role":  "Nametag prefix manager",
        "evidence":  "nametagPrefix, randomLevelMin, randomLevelMax",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.iryaqtsznofbdz",
        "role":  "User-list whitelist",
        "evidence":  "getValues",
        "reversal":  "UserListWhitelist",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.lgjoztdiemxlpw",
        "role":  "GuiNewChat bridge (whole chat draw model)",
        "evidence":  "bridge$addMessage(WithLunarId), bridge$deleteMessageByLunarId, bridge$getDrawnLines, bridge$getLinesPerPage, bridge$scrollChat, bridge$getChatBottom",
        "reversal":  "GuiNewChatBridge",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.ntvqapeqbmmokb",
        "role":  "GuiChat input bridge",
        "evidence":  "bridge$getInputText/SelectionStart/End/MaxLength, bridge$insertText, bridge$isSuggestionOverlayVisible, bridge$isBedChat",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.hbikqjaabknuyk",
        "role":  "GuiIngame bridge (chat GUI access, titles)",
        "evidence":  "bridge$getChatGUI, bridge$renderGameOverlay, bridge$displayTitle, bridge$getTitleScale",
        "reversal":  "GuiIngameBridge",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.fegpoiizpbvtlt",
        "role":  "Chat-line bridge",
        "evidence":  "chat line extension methods",
        "reversal":  "ChatLineBridge",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.ebytfucgycmqrj.uduacgcaojqnjw.ewnpmjqovdwswa.shcbndivczlhxf",
        "role":  "Chat message get/set bridge",
        "evidence":  "bridge$getChatMessage, bridge$setChatMessage",
        "reversal":  "ChatLineBridge (helper)",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.qdjjoevkelbyjr",
        "role":  "Overlay message bridge",
        "evidence":  "lunar$wroteOverlayMessage, lunar$clearOverlayMessage",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.client.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv.owfkcmzmwvmkui",
        "role":  "Apollo chat module accessor",
        "evidence":  "bridge$getChatGUI; imports lgjoztdiemxlpw",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.com.lunarclient.apollo.mods.impl.ModChat",
        "role":  "Apollo-facing chat mod object",
        "evidence":  "class name",
        "reversal":  "Chat module",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.com.lunarclient.apollo.chat.v1 family",
        "role":  "Server-driven chat tab/popup/button protos",
        "evidence":  "ChatTab, ChatPopup, ChatPopupOption, ChatButton, DisplayChatPopupMessage, DisplayChatTabsMessage, DisplayChatButtonsMessage, Remove/Reset/Update messages",
        "reversal":  "Apollo chat models",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.eskltbwdcoskoi",
        "role":  "Conversation message-embed base (JSON provider)",
        "evidence":  "provide(), ctor(ConversationMessageEmbed)",
        "reversal":  "MessageEmbed",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.eskltbwdcoskoi$iidsiglworovog",
        "role":  "Embed type enum",
        "evidence":  "EmbedType",
        "reversal":  "EmbedType",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.yvidfqzbmaavem",
        "role":  "Conversation limits + sticker packs + emoji categories model",
        "evidence":  "participantLimit, totalConversations, maxMessageLength, stickerPacks, emojiCategories",
        "reversal":  "StickerStore",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj",
        "role":  "System-event model (sealed event/sender cases)",
        "evidence":  "EventCase, SenderCase, hasActor, getPinned",
        "reversal":  "SystemEvent",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$oqqrolelqtwnqc",
        "role":  "Name-change event",
        "evidence":  "NAME_CHANGE, \"changed conversation name\", newName",
        "reversal":  "NameChangeEvent",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$wuzzuclbdiygcq",
        "role":  "Icon-change event",
        "evidence":  "ICON_CHANGE, \"changed conversation icon to\", newIconUrl",
        "reversal":  "IconChangeEvent",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$wjajvwrcgrmgbx",
        "role":  "Pinned-message event",
        "evidence":  "\"pinned a message\", pinnedMessageId",
        "reversal":  "PinnedEvent",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$jghfwcoawxxjpl",
        "role":  "Participant-left event",
        "evidence":  "\"left the conversation\", leftMember",
        "reversal":  "LeaveEvent",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.migktbgjkfaroj$kvqskemxaksmcn",
        "role":  "System-event kind enum",
        "evidence":  "SystemEventType (event-kind field)",
        "reversal":  "SystemEventType",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.tacudupzvtnmal",
        "role":  "Conversation settings/policies model",
        "evidence":  "INVITE_POLICY_UNSPECIFIED, NAME_POLICY_UNSPECIFIED, ICON_POLICY_UNSPECIFIED, participantLimit",
        "reversal":  "Conversation",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax",
        "role":  "Message contents base",
        "evidence":  "MessageContents; implements ruqozytktnspky",
        "reversal":  "MessageContents",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax$ksklqfvpynopnb",
        "role":  "Message content type enum",
        "evidence":  "MessageContentType",
        "reversal":  "MessageContentType",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax$sxoovcopndybpi",
        "role":  "Message content type enum (second half)",
        "evidence":  "MessageContentType",
        "reversal":  "MessageContentType",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.kudontsussogax$mkeobgjwkkxvgj",
        "role":  "System-event contents",
        "evidence":  "SystemEventContents",
        "reversal":  "SystemEventContents",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.ampmhxkprqextr",
        "role":  "Message content variant (plain text)",
        "evidence":  "implements ruqozytktnspky",
        "reversal":  "PlainTextContents",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.abobsuhlnfztem.fqpdpmbusweppk",
        "role":  "Message content variant",
        "evidence":  "implements ruqozytktnspky",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.tjixtywkzcfmfd.sjvdlnsxytsefy",
        "role":  "Friend gift-request entry",
        "evidence":  "friendUuid, packageId, packageImageUrl, bonusPoints",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.tjixtywkzcfmfd.twyytcifgtycaf",
        "role":  "Friend gift-request list model",
        "evidence":  "ListFriendGiftRequestsResponse, campaign, requests, limitReached",
        "reversal":  "FriendApi",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.qjjiqaqkupayru.dmwdyewdbsadfu",
        "role":  "Discovery section (cards)",
        "evidence":  "DiscoverySection, cardSize, getId, getName, getEmoji",
        "reversal":  "DiscoverySection",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ssmpdelqclmntm.qjjiqaqkupayru.zmrnnbzhkbpzkz",
        "role":  "Discovery card entry",
        "evidence":  "getName, getEmoji",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.dfoqofzwphurjv",
        "role":  "Conversation websocket push router (all Conversation*Push)",
        "evidence":  "ConversationMessagePush, ConversationAddParticipantsPush, RefreshConversationsPush, ConversationUpdateIconPush",
        "reversal":  "ConversationManager",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.tmjdwlweknnwct",
        "role":  "Chat + desktop notification push handler",
        "evidence":  "DisplayChatMessagePush, DisplayNotificationPush, getNotificationTitle, bridge$addMessage",
        "reversal":  "NotificationManager",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.wccyylbmxmtvqm",
        "role":  "Online-friend presence model",
        "evidence":  "FriendCase, ONLINE_FRIEND, getOnlineFriend, getUsername",
        "reversal":  "FriendStatus",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.mhbzawwgcephoz",
        "role":  "Notification display settings enum",
        "evidence":  "showNotifications, protobufToEnum, fromProtobuf",
        "reversal":  "NotificationType",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.imouxumxxibufw",
        "role":  "Notification model (time, player, lunarPlus)",
        "evidence":  "timeSent, timeSentMs, lunarPlus, getPlayer",
        "reversal":  "Notification",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.sahaerkfabtmlb",
        "role":  "Websocket RPC channel implementation",
        "evidence":  "RpcChannel, WebSocketRpcResponse, callMethod, ServiceDescriptor",
        "reversal":  "RpcChannelImpl",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.bwpwajiczcwmzt",
        "role":  "Asset-server websocket client",
        "evidence":  "WebSocketClient, ContentsCase, AbortPolicy",
        "reversal":  "AssetServerClient",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.eqirmgagqsspdb",
        "role":  "Websocket handshake/auth handler",
        "evidence":  "AUTH_SUCCESS, ENCRYPTION_REQUEST, setIdentity, setInitiator",
        "reversal":  "WebSocketClientHandler",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.lsgphfcvccrohx",
        "role":  "Asset-server handshake/auth bootstrap",
        "evidence":  "\"Unable to create AssetServer handshake\", \"Superseded authenticator connection\"",
        "reversal":  "AssetServerClient",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ydptiubsdwnvdh.soeigjzhrmhhib",
        "role":  "Push-handler service interface",
        "evidence":  "rkbikpkvgvadnj",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ggttmuflhhnotn",
        "role":  "Registers the friends and friendsChat UI pages",
        "evidence":  "@AutoService; \"friends\", \"friendsChat\", vjgqnlapmpdngb::new, ttyjaphujvygzd::new",
        "reversal":  "FriendsGuiExtension",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ecywvtrfblplkz",
        "role":  "Conversation client: list, refresh, send message",
        "evidence":  "refreshConversations, getConversations, sendConversationMessage, unfocusConversations",
        "reversal":  "ConversationManager",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ecywvtrfblplkz$eirtlsrwdwcxlj",
        "role":  "Conversation/message id record",
        "evidence":  "conversationId, clientMessageId",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.vjgqnlapmpdngb",
        "role":  "Friend list and add-friend API + status enum",
        "evidence":  "addFriend, STATUS_OK, STATUS_ALREADY_FRIENDS, STATUS_FRIEND_LIST_FULL, STATUS_FRIEND_REQUEST_NOT_FOUND",
        "reversal":  "FriendRequestManager",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.ttyjaphujvygzd",
        "role":  "Sends a friend chat message",
        "evidence":  "sendFriendMessage, currentTimeMillis, newBuilder",
        "reversal":  "FriendChatMessage",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.mgubupixapjegk",
        "role":  "Conversation icon picking/upload",
        "evidence":  "conversation:iconPicked, conversation:iconUpload, conversation:chatImagesPicked",
        "reversal":  "ConversationImageUploader",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.sfidvonzbueoio.dsaciavnddenam",
        "role":  "HTTP utility for the social API",
        "evidence":  "HttpUtil (weak auto-match)",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.shftkejpsgyluz",
        "role":  "Hosted-world invite-friend modal",
        "evidence":  "inviteFriend, gui.hostedWorldInvite, bridge$getPlayers",
        "reversal":  "HostedWorldNotification",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.qvztktrzawnxly",
        "role":  "Popup action dispatcher",
        "evidence":  "invokeAction, \"Ignoring popup with unknown type %s\"",
        "reversal":  "NotificationManager",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.iglvjzftqepjcn",
        "role":  "Friend gift privacy setting",
        "evidence":  "setIncomingGiftPrivacy, friend-gift-requests URL",
        "reversal":  "FriendApiLegacy",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "com.moonsworth.lunar.client.ui.osr.aoxzbkdoqtmttp.phjkbfrvdsnnpg",
        "role":  "UI page/route descriptor for \"friends\" (and locker/emoji/account pages)",
        "evidence":  "\"friends\", hostedWorldsConfirmation, emojiPicker, accountSettings, themeSelector",
        "reversal":  "-",
        "confidence":  "LOCAL"
    }
]
```

