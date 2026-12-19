# 120 — Lunar Client chat commands: complete inventory

Ticket: inventory every Lunar client command (names, aliases, arguments, behaviour, gating,
feedback, completion, implementing class), compare with `crates/ojbs-core/src/commands.rs`, and
produce a delta plus a build order.

Tags: **[LOCAL]** = read from an artifact on this machine (Reversal tree, installed `lunar.jar`
classes decompiled with Vineflower, `lunar-lang`, our repo). **[INFERRED]** = interpretation
that follows from local evidence but is not a literal string or code path.

---

## 0. Sources and method

| Source | Path | What it gave |
|---|---|---|
| Reversal tree, command package | `%TEMP%\swarm\web\Lunar-Client-Reversal\src\main\java\com\moonsworth\lunar\client\command\` | framework source: nodes, parsers, suggestions |
| Reversal tree, reference package | `...\src\reference\java\com\moonsworth\lunar\client\command\` | `ClientCommand`, `CommandParser`, `CommandCompleter`, argument parsers |
| Reversal tree, command users | `...\src\reference\java\com\moonsworth\lunar\client\framework\feature\mod\mixin\`, `...\mod\skyblock\`, `...\mod\misc\debug\` | readable versions of `warp`, `sendcoords`, `route`, `chatwaypointblacklist`, `lcitem`, `pv/lcpv`, `lcfpsdata`, `testopti`, `testcmd` |
| Installed classes | `%TEMP%\lunar-re` (extracted `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar`) | every obfuscated implementation; decompiled with `%TEMP%\lunar-tools\vineflower.jar` on JDK 21 |
| Lang | `java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json` (mirror of the Reversal tree copy) | feedback strings and usage text |
| Prior docs | `research/21`, `research/42`, `research/65`, `research/87` | mod framework, mod menu, chat UI, settings/keybinds |
| Our code | `crates/ojbs-core/src/commands.rs`, `crates/ojbs-agent/src/lib.rs` | current parser and runtime hooks |

Method: the command framework's identity was recovered structurally. `mxsqqrvhrunhbp` is
`ClientCommand` (it holds a literal node, exposes `getName`, and builds `"/" + name`), and
`pftpotnbixtepl` is `LiteralCommandNode`. Every class in `lunar.jar` whose constant pool mentions
one of those two classes was decompiled, which yields the complete set of registrations for this
framework. Legacy handlers were found through `gljaebntrzyvmv` (`EventCommand`), the event every
chat line passes through before dispatch.

---

## 1. How Lunar parses a client command

### 1.1 Entry and prefix

- The client command prefix is **fixed `/`**. `CommandParser.method1` strips exactly one leading
  `/` before feeding the cursor **[LOCAL]** (`...\client\command\CommandParser.java`; installed
  `...\dqiiamliunywij\lknihajtpwinoo\jtvozapgjqgjyu.class`).
- `ClientCommand.method1()` returns `"/" + getName()`; the dispatcher compares that against the
  first token of the chat line with `String.equals` **[LOCAL]** (`ClientCommand.java`;
  `...\vrldqrpikcsfii\gljaebntrzyvmv.class`).
- Command literals are therefore **case-sensitive**: `.equals`, not `.equalsIgnoreCase`
  **[LOCAL]** (`LiteralCommandNode.method3` uses `field3.equals(...)`).
- The SkyBlock chat-command pack is a different system with a configurable prefix,
  default `!` **[LOCAL]** (`commandPrefix` option, `...\uxxzvuohlhmcep\wpyyvsxkwgjyms.class:90`).

### 1.2 Tokenisation

- Arguments are whitespace-delimited through `StringCursor`; there is **no quote handling**
  **[LOCAL]** (`StringArgumentParser` reads to the next space). This differs from our parser,
  which supports `"two words"`.
- `GreedyStringArgumentParser` consumes the rest of the line and is terminal.
- Parsers available: string, greedy string, integer, double, duration (`s/m/h/d`), player
  **[LOCAL]** (`...\client\command\*ArgumentParser.java`).

### 1.3 Dispatch

`idxrkmcjacbvqj` (the command manager) registers each `ClientCommand` and subscribes three events
**[LOCAL]** (`...\szqtukmelnhzeu\idxrkmcjacbvqj.class:171-203`):

- `gljaebntrzyvmv` (`EventCommand`) — execute: first enabled command whose `"/" + name` equals the
  first token runs; the event is cancelled so vanilla does not also send it. On a parse failure it
  prints `"Failed to execute command: " + command` (`:176-177`).
- `gljaebntrzyvmv$jwtdcwzrnyrwwq` (`CommandInput`) — mark the line valid for tab completion.
- `kyphxnpmmuiafu` (`EventCommandRegister`) — expose enabled commands to the completer.

If no client command matches, the line goes to the server unchanged (vanilla behaviour)
**[INFERRED]** from the cancellation-only-on-match flow.

### 1.4 Quirk in command splitting

`EventCommand` splits the command token at the first space **only when the space index is > 2**
**[LOCAL]** (`gljaebntrzyvmv.class:15-19`; same in `EventCommand.java`). For `/warp hub` the token is
`/warp`; for a one-character command `/x y` the token stays `/x y`. No shipped command has a
one-character name, so this is latent.

### 1.5 Tab completion

`CommandCompleter` merges suggestions from every enabled `ClientCommand` **[LOCAL]**
(`CommandCompleter.java`; installed `...\urvlrwxpecygcz\elvpyctcqzxfrb.class`). Providers:

- `ArgumentCommandNode.method5(Iterable)` / `method6(Enum[])` register a static value list.
- `PlayerArgumentParser` suggests memory names, tab-list names and world player names, filtered
  by prefix and de-duplicated.
- `DurationArgumentParser` suggests `s`, `m`, `h`, `d` suffixes.
- `CommandSuggestionCollector` drops a suggestion equal to the remaining input and tracks the
  replacement start offset.
- During suggestion gathering `SuggestionCommandArguments` throws if a provider tries to read a
  parsed value: suggesters must use the raw builder only.

---

## 2. Modern client commands (`ClientCommand` registry)

All commands below are registered through `gpybvamqzyjjvz(ClientCommand)` in this build. There is
**no `help` command** in the framework; the table is the inventory.

| # | Command | Arguments | Implementing class (this build) | Reversal alias | Gating |
|---|---|---|---|---|---|
| 1 | `warp` | `[destination]` | `...\gwwgrpmiflwibr\xexfiobvrwtwrz.class` | `WarpCommand` | `skyblockAutocompleteWarps` = true, server gamemode ≠ NONE, not re-entrant |
| 2 | `sendcoords` | `[all\|party\|guild\|officer\|coop]` | `...\gwwgrpmiflwibr\fqfavkxfdxwibk.class` | `SendCoordsCommand` | server gamemode ≠ NONE |
| 3 | `route` | free-form args | `...\gwwgrpmiflwibr\jbnnlqnrnpbinc\ndyozxjoysoalj.class` + 17 subcommand classes | `RouteCommand` | gamemode = DUNGEON and routes mod enabled |
| 4 | `pv` | `<name>` | `...\ivmkrtebtmitip\ferwykonhkjcpf\bzeubslutorjvm.class` | `SkyblockProfileViewer` | `useLunarAlias` = false |
| 5 | `lcpv` | `<name>` | same | same | `useLunarAlias` = true |
| 6 | `lctiers` | `[username]` | `...\nfqkzzifmvsonp\twimqasypvedig\przhmexsmhpalh.class` | `TierTagger` | tier-tagger mod enabled |
| 7 | `tabsim` | `<type> [count]` | `...\vjmlmvvwvmyuts\twwgcoqcucsqzd.class` | Chat Tabs debug | chat-tabs debug mod |
| 8 | `lcfpsdata` | `[local]` | `...\vjmlmvvwvmyuts\kkdqaucngkvigm\ubimdszgqpkiyp.class` | `FpsDebugMod` | FPS-debug mod |
| 9 | `lcstartfpsdata` | `[constant\|rolling <length>]` | same | same | same |
| 10 | `lcstopfpsdata` | `[local]` | same | same | same |
| 11 | `lcheapdump` | `[all]` | same | same | same |
| 12 | `testopti` | `<opti>` | `...\vjmlmvvwvmyuts\sznghrefugzsnw\fxtouiynnapyit.class` | `OptimizationDebugMod` | optimizations-debug mod |
| 13 | `testfps` | — | same | same | same |
| 14 | `testfpscategories` | — | same | same | same |
| 15 | `disconnectprofile` | — | same | same | MC version ≥ 7 only |
| 16 | `lcitem` | `[remove\|whitelist\|<item>]` | `...\ivmkrtebtmitip\aygawcbbrgdwsr\xbzaookemaqedv$jkuhivvqqdrpcj.class` | `SkyblockVanillaItemModels` | mod enabled and server gamemode ≠ NONE |
| 17 | `lcdwp` | `[deleteall]` | `...\ivmkrtebtmitip\wbyuovgzaevyhc\jrxrzomqaoxoag\behnzhvwsgzhop\uenoencjvbjcjc$icmwntocthhwtm.class` | Dungeon Waypoints | mod enabled and server gamemode ≠ NONE |
| 18 | `chatwaypointblacklist` | `<username>` | `...\ivmkrtebtmitip\uxxzvuohlhmcep\xbhozojxseefzb.class` | `SkyblockChatWaypoints` | chat-waypoints mod |
| 19 | `testcmd` | `word\|greedy\|username\|int\|double\|time <v>` | `...\vjmlmvvwvmyuts\onbirhcxlsrjyg.class` | `BasicDebugMod` | basic-debug mod |

Count: **19 top-level names** (counting `pv` and `lcpv` separately). No command has an alias list in
the framework; `pv`/`lcpv` are two commands for one action, selected by a setting.

### 2.1 Per-command detail

**`warp [destination]`** **[LOCAL]** (`xexfiobvrwtwrz`)
- Sends `/warp` or `/warp <destination>` as a normal chat message.
- Destination completes from the server warp list (`Ref...fadkegmljoimko().hnqgzrpfnjnaaq()`).
- A recursion guard (`mvdkrorcclgluq`) prevents the command from re-triggering itself while the
  outbound `/warp` is in flight.
- Gated on the `skyblockAutocompleteWarps` option (default true) and a recognised server
  gamemode.

**`sendcoords [mode]`** **[LOCAL]** (`fqfavkxfdxwibk`)
- Mode list: `all`, `party`, `guild`, `officer`, `coop`; suggestions are exactly that list.
- Maps to `/ac `, `/pc `, `/gc `, `/oc `, `/cc ` and appends
  `x: <x>, y: <y>, z: <z>` from the player entity.
- No mode sends an empty channel prefix plus coordinates.

**`route <args>`** **[LOCAL]** (`ndyozxjoysoalj`, `...\jbnnlqnrnpbinc\ytpqsedrlanqzu\*`)
- Top-level subcommands, from the static map (`ndyozxjoysoalj.java:79-97`):
  `help`, `save`, `start`, `clone`, `cancel`, `reset`, `info`, `show`, `delete`, `select`,
  `deselect`, `section`, `list`, `meta`, `sectionmeta`, `whitelist`, `blacklist`.
- `meta`, `sectionmeta`, `whitelist`, `blacklist` are nested groups with their own children
  (`RouteMetaSubcommand`, `RouteSectionMetaSubcommand`, `RouteWhitelistSubcommand`,
  `RouteBlacklistSubcommand` in the Reversal tree).
- Completion walks the tree: subcommand names first, then the active subcommand's own suggester
  (`ndyozxjoysoalj.java:61-77`).
- Gated to the DUNGEON gamemode and the routes mod. The help text is the `help` lang string
  (listed in §7).

**`pv <name>` / `lcpv <name>`** **[LOCAL]** (`bzeubslutorjvm`)
- Opens the OSR profile-viewer route `/profile_viewer` with a player name
  (`rgzwjsopxlbbvu...dgearubbpfxpnh(yqrlxlrxzcvqku.kesqjjatnsadog, new rvgghiehbuqhio(name))`).
- `pv` is enabled when `useLunarAlias` is false, `lcpv` when true.
- Player name completes through the player argument parser.

**`lctiers [username]`** **[LOCAL]** (`przhmexsmhpalh`, inner `iqthiwcrgkewfm`)
- Looks the player up (name → UUID via the tier-tagger cache/API), fetches tiers per enabled tier
  provider, and prints Adventure components to chat:
  `[TierTagger] <name>'s tiers (<provider>):`, `Overall: #<pos> (<points>) <tier>`,
  and one line per game mode. Failures print `[TierTagger] Failed to look up <name>.` or
  `[TierTagger] Couldn't find player <name>.`
- No username argument means the local player.

**`tabsim <type> [count]`** **[LOCAL]** (`twwgcoqcucsqzd`)
- Debug command that injects fake chat lines into the chat-tab classifier. Observed types:
  `PARTY`, `GUILD`, `OFFICER`, `COOP`, `PM`, `VANILLA_PM`, `SOCIAL`, `MULTILINE_SOCIAL`,
  `GUILD_LIST`, `SYSTEM`, `LOBBY`, `NPC`, `SPOOF`, `STAFF`; `count` repeats the message.
- Type completes from the enum names; count is an integer argument.

**FPS-debug cluster** **[LOCAL]** (`ubimdszgqpkiyp`)
- `lcfpsdata [local]` — collect/upload a performance profile; `local` keeps it on disk.
- `lcstartfpsdata [constant|rolling <length>]` — start a constant window or a rolling window of
  `<length>`; length completes from the rolling-length provider and is validated.
- `lcstopfpsdata [local]` — stop and save/upload.
- `lcheapdump [all]` — heap dump; `all` forces a full dump.
- Chat feedback uses keys such as `heapDumping`, `heapDumpSaved`, `heapDumpFailed`,
  `invalidRollingLength`, `collectingConstant`, `collectingRolling`, `collectingTimed`,
  `alreadyCollecting`, `notAuthenticated`, `uploading`, `uploaded`, `uploadFailed`,
  `savedLocally`.
- Upload endpoint observed in the class: `<api>/game/performance-profile/upload`.

**Optimization-debug cluster** **[LOCAL]** (`fxtouiynnapyit`)
- `testopti <opti>` — benchmark one optimization; `opti` completes from the display names of the
  optimization enum. Feedback: `Testing <name>... (this will take ~20 seconds)`,
  `Unknown optimization <name>`, `Test failed for unknown reason!`.
- `testfps` / `testfpscategories` — FPS benchmark; feedback
  `Testing fps... (this will take ~20 seconds)`, `Fps test finished, ~<n> fps`.
- `disconnectprofile` (MC ≥ 7 only) — `profileDisconnectSuccess` /
  `profileDisconnectUnavailable` messages.

**`lcitem [remove|whitelist|<item>]`** **[LOCAL]** (`xbzaookemaqedv$jkuhivvqqdrpcj`)
- Hypixel SkyBlock item-model override. `remove` removes an override/whitelist for the held item,
  `whitelist` keeps the Hypixel model, `<item>` sets a model for the held SkyBlock item.
- Item names complete from the item registry.
- Feedback keys: `usage`, `holdToOverride`, `overrideSet`, `saveFailed`, `unknownItem`,
  `holdToWhitelist`, `whitelisted`, `whitelistRemoved`, `holdToRemove`, `overrideRemoved`,
  `noOverride`, `invalidOverride`, `unknownItemOnVersion`, `invalidSkyBlockId`.
- Usage string (lang): “Hold a SkyBlock item, then /lcitem <item> to change its model, /lcitem
  whitelist to keep its Hypixel model, or /lcitem remove to undo.”

**`lcdwp [deleteall]`** **[LOCAL]** (`uenoencjvbjcjc$icmwntocthhwtm`)
- `deleteall` clears every saved dungeon waypoint across rooms and boss floors.
- Feedback: `usage`, `nothingToDelete`, `deletedAll` (with count), `clearedDungeonWaypoints`.
- Usage string (lang): “/lcdwp deleteall deletes every saved dungeon waypoint, across all rooms
  and boss floors.”

**`chatwaypointblacklist <username>`** **[LOCAL]** (`xbhozojxseefzb`)
- Adds a user to the in-memory blacklist that stops them creating temporary chat waypoints. The
  set resets on game restart (lang says so).
- `username` completes through the player parser.
- Feedback: `chatWaypointBlacklistInvalidUsage` → “Usage: /chatwaypointblacklist <username>”;
  `chatWaypointBlacklistAdded` → “Blacklisted $0 from creating temporary waypoints, this will
  reset the next time you open your game.”
- The waypoint-created chat message is clickable and runs
  `/chatwaypointblacklist <user>` (`ClickEvent.runCommand`).

**`testcmd word|greedy|username|int|double|time <v>`** **[LOCAL]** (`onbirhcxlsrjyg`)
- Parser smoke test. Each branch prints the parsed value:
  `word: <v>`, `greedy: <v>`, `username: <v>`, `int: <v>`, `double: <v>`,
  `time: <millis>ms`.
- Exercises string, greedy, player, integer, double and duration parsers respectively.

---

## 3. Legacy `EventCommand` handlers

These are not in the `ClientCommand` registry; each mod listens to `EventCommand` and matches the
raw command string itself. All are **[LOCAL]** from decompiled handlers.

| Command root | Arguments | Class | Behaviour |
|---|---|---|---|
| `/lc_waypoint_chat` | `[x, y, z]` | `...\fezrnkshcocqyz\ptqluowbnpxkso\qjiwccushmvpvl.class` | creates a waypoint from a clicked chat coordinate; cancelled before reaching the server |
| `/lc_upload_screenshot` | `<file> [uuid]` | `...\nfqkzzifmvsonp\lmfncwjhypgqqy\bqasrkichzimfz.class` | opens the screenshot upload UI for `screenshots/<file>` |
| `/lc_upload_screenshot_tweet` | same | same | upload with “tweet” flag |
| `/lc_upload_screenshot_copy` | same | same | copy-to-clipboard upload |
| `/lc_upload_screenshot_delete` | same | same | deletes the screenshot file |
| `/locraw` | — | `...\lqsdfpiyuvohnv\jszceyrhtfascq\gnwgfrjgkwpduc.class` | sends `/locraw` and parses the server location reply |
| `/sbdm-water` | `start\|stop\|help` | `...\irnadqzvnvvbgl\jsnebksdrmpjrf.class` | dungeon-map water-board solution recorder (writes JSON) |
| `/sbdm-graph` | `add path\|<type>`, `connect`, `disconnect`, `remove`, `build`, `load`, `a`, `b`, `help` | `...\irnadqzvnvvbgl\arskfelrakzdzw\kvyibyulwdqicr.class` | dungeon-map graph builder, copies JSON to clipboard |
| `/sbdm metalDetector` | `generate\|addLookingAt` | `...\irnadqzvnvvbgl\arskfelrakzdzw\mrwtzzqywqfdwg.class` | metal-detector path debugging |
| `/publish` | — | `...\mntarioyvlzkxy\ndbgakcoipirmu.class` | opens LAN/hosted world, gated to hosted worlds |

Adjacent, not command definitions:

- **Competitive command confirmation** **[LOCAL]**
  (`...\knhbakrabtjpmx\aedvujxjqwfcdl\cozxcfjlhatwtv\shzmzubrvgcfkq.class`): on servers that mark
  themselves competitive, commands in the configured competitive list are cancelled and a
  confirmation screen is shown; confirming sends the command.
- **Server command confirmation** **[LOCAL]**
  (`...\iuribgnvrjlohh\qtzfkryxcbhtmc\pzthybxcvtqqyc.class`): server-suggested clickable
  commands are queued and confirmed before running; up to 20 entries; keybinds can run or dismiss
  them.

---

## 4. SkyBlock chat commands (`!` prefix)

A separate system that reacts to chat lines, not to `/` client commands. **[LOCAL]**
(`...\yvtumgakzseqsc\hlcexuntkgmufg\*`, driven by `wpyyvsxkwgjyms`.)

- Prefix: `commandPrefix` setting, default `!` (`wpyyvsxkwgjyms.java:90`).
- Per command: enabled toggle, “allow self command”, allowed chat types.
- The handler rejects nothing by rank; it checks the server did not disable chat, the command is
  enabled, the chat type is allowed, and for `queueinstance` that a party/dungeon context exists.
- Replies are sent as chat; `queueinstance` is queued until the server acknowledges.

| Command | Aliases | Action |
|---|---|---|
| `warp` | `w` | sends `/p warp` |
| `partytransfer` | `pt`, `ptme` | sends `/p transfer <sender>` |
| `invite` | `inv` | sends `/p invite <player>` |
| `allinvite` | `allinv` | sends `/p settings allinvite` |
| `kick` | `k` | sends `/p kick <player>` |
| `coords` | `pos` | prints current coordinates |
| `boop` | — | sends `/boop <player>` |
| `coinflip` | `cf` | prints `Heads!` / `Tails!` |
| `eightball` | `8ball` | prints one of the Magic 8 Ball answers |
| `dice` | `roll` | prints 1..N (default 6) |
| `fps` | — | prints `FPS: <n>` |
| `ping` | — | prints `Ping: <n>ms` |
| `queueinstance` | `f1`-`f7`, `m1`-`m7`, `t1`-`t5` | sends `/joininstance <id>` |
| `time` | `date` | prints localised date/time |
| `tps` | — | prints server TPS |

`queueinstance` mapping: `f1`-`f7` → `CATACOMBS_FLOOR_ONE` … `SEVEN`; `m1`-`m7` →
`MASTER_CATACOMBS_FLOOR_ONE` … `SEVEN`; `t1`-`t5` → `KUUDRA_NORMAL`, `HOT`, `BURNING`, `FIERY`,
`INFERNAL`.

The `!warp` and `/warp` commands are unrelated: one warps the party, the other sends the server
`/warp`.

---

## 5. Aliases

- **Client commands:** no alias mechanism in the framework. The only same-action pair is
  `pv`/`lcpv`, selected by `useLunarAlias` **[LOCAL]**.
- **SkyBlock chat commands:** aliases above, resolved case-insensitively after lowercasing the
  first token **[LOCAL]**.
- **User aliases:** the Chat Command Aliases mod rewrites outgoing `/…` lines from a user table:
  alias → command, optional case sensitivity, active toggle, one rewrite pass with loop prevention
  **[LOCAL]** (`ChatCommandAliases.java`; installed feature `...\iuribgnvrjlohh\jffjothpxanyqy.class`,
  data inner `$gvatnyhstbtnaa`; JSON array `aliases` under `CHAT_COMMAND_ALIASES_CHILD`).

---

## 6. UI routes, not chat commands

The brief lists categories that Lunar mostly exposes through screens/keybinds, not chat commands.
Evidence for what actually exists:

| Category | What exists | Evidence |
|---|---|---|
| toggle mods | per-mod toggle keybind and mod menu toggle; **no** `toggle` chat command | no `toggle` literal in any `LiteralCommandNode` registration; `toggleKeybind` lang keys |
| HUD editor | OSR route `/hud`; navigator “editHudLayout” button | `yqrlxlrxzcvqku.java` (`/hud` field); `fjhwqdwpadgqzi` |
| settings | navigator Settings tab, not a chat command | `fjhwqdwpadgqzi` tab list `mods`, `settings`, `waypoints`, `staff` |
| waypoints | `/lcdwp`, `/chatwaypointblacklist`, legacy `/lc_waypoint_chat`; **no** `/waypoint` | §2, §3 |
| friends | UI only (friend list/menu), **no** chat command | no friend command in any registration; `/friends` string only in UI classes |
| staff | staff mods enabled by Apollo `EnableStaffModsMessage`; navigator Staff tab | `com.lunarclient.apollo.staffmod.v1.*`; `fjhwqdwpadgqzi` |
| cosmetics | OSR route `/locker`; cosmetics menu | `yqrlxlrxzcvqku` |
| debug | real commands: `testcmd`, `testopti`, `testfps`, `testfpscategories`, `tabsim`, FPS data, heap dump, `/sbdm*` | §2, §3 |
| screenshot | legacy `/lc_upload_screenshot*`; `/screenshot_upload` UI route | §3; `yqrlxlrxzcvqku` |
| replay | OSR routes `/rewinds_list`, `/rewind_effects`; **no** chat command | `yqrlxlrxzcvqku`; no replay literal in `pftpotnbixtepl` users |
| performance | commands `lcfpsdata`, `lcstartfpsdata`, `lcstopfpsdata`, `lcheapdump` | §2 |

OSR route constants in `yqrlxlrxzcvqku` **[LOCAL]**: `/`, `/home`, `/home_wrapped`,
`/server_discovery`, `/multiplayer_wrapped`, `/hud`, `/language`, `/rewind_effects`,
`/rewinds_list`, `/locker`, `/emote_wheel`, `/spray_wheel`, `/screenshot_upload`,
`/profile_viewer`, `/marker_wheel`, `/spirit_leap`, `/profit_tracker`, `/profile_import`,
`/profile_share`.

`CommandFieldWidget` (default text `/Command`) and `RunCommandPrompt` are for **server**
commands and Apollo button commands, not client commands **[LOCAL]**
(`...\ui\widget\CommandFieldWidget.java`, `...\ui\prompt\RunCommandPrompt.java`).

---

## 7. Permissions, rank gating, feedback

### 7.1 Gating

- **No rank/permission gating was found on any client command** **[LOCAL]**. No command class
  references rank, staff, donor or permission checks; `isEnabled` only consults settings, mod
  state, server gamemode recognition, MC version, or the dungeon gamemode.
- Server gamemode recognition: `rkgsddhbhiikri.cvlzezzubxjclg()` = current server gamemode is not
  `NONE` **[LOCAL]** (`...\mieuwohzrbspue\rkgsddhbhiikri.class`).
- Staff mods (Xray, BHop, Nametags in the navigator) are Apollo staff-mod toggles, enabled by the
  server message `EnableStaffModsMessage` **[LOCAL]** (`com.lunarclient.apollo.staffmod.v1`).
- Apollo command base classes (`AbstractApolloCommand`, `ApolloCommand`, `LunarClientCommand`)
  exist in the jar but **no concrete client command extends them** **[LOCAL]**
  (`com/lunarclient/apollo/command/**`; no other constant-pool references).
- Competitive-server command confirmation and server-command allow/deny are the only
  permission-like gates on outgoing commands (§3).

### 7.2 Feedback strings

| Source | Strings |
|---|---|
| framework | `Failed to execute command: <cmd>` |
| `warp`, `sendcoords` | none (sends chat) |
| `route` | lang `help` block and `failedToRun*` keys (e.g. `failedNoRouteActive`, `failedUnknownMetaValue`, `failedToRunUsageRouteMetaHidden`) |
| `pv`/`lcpv` | opens UI |
| `lctiers` | `[TierTagger] <name>'s tiers (<provider>):`, `Overall: …`, `[TierTagger] Failed to look up <name>.`, `[TierTagger] Couldn't find player <name>.` |
| `lcitem` | `usage`, `holdToOverride`, `overrideSet`, `saveFailed`, `unknownItem`, `holdToWhitelist`, `whitelisted`, `whitelistRemoved`, `holdToRemove`, `overrideRemoved`, `noOverride`, `invalidOverride`, `unknownItemOnVersion`, `invalidSkyBlockId` |
| `lcdwp` | `usage`, `nothingToDelete`, `deletedAll`, `clearedDungeonWaypoints` |
| `chatwaypointblacklist` | `chatWaypointBlacklistInvalidUsage`, `chatWaypointBlacklistAdded` |
| FPS debug | `heapDumping`, `heapDumpSaved`, `heapDumpFailed`, `heapDumpInProgress`, `invalidRollingLength`, `collectingConstant`, `collectingRolling`, `collectingTimed`, `alreadyCollecting`, `notAuthenticated`, `uploading`, `uploaded`, `uploadFailed`, `savedLocally` |
| optimization debug | `Testing <name>... (this will take ~20 seconds)`, `Unknown optimization <name>`, `Testing fps...`, `Fps test finished, ~<n> fps`, `Test failed for unknown reason!` |
| `testcmd` | `word:`, `greedy:`, `username:`, `int:`, `double:`, `time: <ms>ms` |
| legacy `/sbdm*` | help text and per-action confirmations (e.g. `adding new path node`, `connected nodes A and B`, `Graph built and saved to your clipboard`) |

---

## 8. Class map

Installed paths are relative to `com/moonsworth/lunar/client/` in `lunar.jar`; they are obfuscated
per build and only valid for this install **[LOCAL]**. Reversal names come from the readable tree.

| Role | Installed class | Reversal name |
|---|---|---|
| command base | `szqtukmelnhzeu\dqiiamliunywij\mxsqqrvhrunhbp` | `ClientCommand` |
| literal node | `...\dqiiamliunywij\jsnjongaqnhdat\pftpotnbixtepl` | `LiteralCommandNode` |
| argument node | `...\dqiiamliunywij\jsnjongaqnhdat\cspdkkfafrtuna` | `ArgumentCommandNode` |
| parser | `...\dqiiamliunywij\lknihajtpwinoo\jtvozapgjqgjyu` | `CommandParser` |
| completer | `...\dqiiamliunywij\urvlrwxpecygcz\elvpyctcqzxfrb` | `CommandCompleter` |
| bound args | `...\dqiiamliunywij\urvlrwxpecygcz\wxuggluluhjqip` | `BoundArguments` |
| command manager | `szqtukmelnhzeu\idxrkmcjacbvqj` | command subsystem |
| chat event | `bxsnzbdupcdlde\ivkaurthiagujx\vrldqrpikcsfii\gljaebntrzyvmv` | `EventCommand` |
| tab-valid event | `...\gljaebntrzyvmv$jwtdcwzrnyrwwq` | `CommandInput` |
| register event | `...\vrldqrpikcsfii\kyphxnpmmuiafu` | `EventCommandRegister` |

---

## 9. Delta against `crates/ojbs-core/src/commands.rs`

Our parser registers five commands **[LOCAL]** (`commands.rs:203-228`): `toggle`, `waypoint`,
`hud`, `help`, `config`.

| Ours | Lunar counterpart | Delta |
|---|---|---|
| `toggle` | none (mod toggle is keybind/UI) | Lunar has no chat command; ours is an addition |
| `waypoint` | `lcdwp`, `chatwaypointblacklist`, legacy `/lc_waypoint_chat` | different verbs and data model |
| `hud` | HUD editor is a UI route `/hud` | no chat command in Lunar |
| `help` | none (no help command in the framework) | ours is an addition |
| `config` | settings UI | no chat command in Lunar |

Name overlap between our registry and Lunar's 19 modern commands: **zero**. Lunar commands we do
not parse: `warp`, `sendcoords`, `route`, `pv`, `lcpv`, `lctiers`, `tabsim`, `lcfpsdata`,
`lcstartfpsdata`, `lcstopfpsdata`, `lcheapdump`, `testopti`, `testfps`, `testfpscategories`,
`disconnectprofile`, `lcitem`, `lcdwp`, `chatwaypointblacklist`, `testcmd`; plus 8 legacy roots
and 15 `!` chat commands.

Parser differences **[LOCAL]**:

| Aspect | `commands.rs` | Lunar |
|---|---|---|
| prefix | `.` default, `CommandPrefix` configurable | `/` fixed; `!` for SkyBlock chat pack |
| escape | `..` = literal chat | none |
| quoting | `"two words"` supported | none, whitespace only |
| limits | 8 args, 64 chars/arg, 256 chars/line | no explicit caps in the command framework |
| case | command name matched case-insensitively | literal match is case-sensitive |
| help | generated from the registry | no help command |
| result | `CommandOutcome` enum rendered by caller | direct side effects/chat |
| unknown | `CommandOutcome::Unknown` | falls through to the server |

---

## 10. Build order for the helper (top 8)

Size scale: **S** = one handler + tests in `commands.rs` (≤ ~100 LOC, existing context is enough);
**M** = new state/UI or registry data (≤ ~300 LOC across `ojbs-core` + one integration point);
**L** = new subsystem or multi-file feature (> 300 LOC).

| Rank | Command | Size | Why this rank | Where it lands |
|---|---|---|---|---|
| 1 | `sendcoords [mode]` | **S** | pure function of player position + chat send; high everyday value | `commands.rs` handler; agent already has position and an outbound send hook |
| 2 | `warp [destination]` | **S** | forwards `/warp`; no local state needed beyond an optional warp list | `commands.rs`; `CommandOutcome::SendChat` |
| 3 | `lcdwp [deleteall]` | **S** | deletes from the existing waypoint store; small surface | `commands.rs` + `WaypointStore` |
| 4 | `chatwaypointblacklist <user>` | **S** | one set + one check in the chat-waypoint path | `commands.rs` + agent chat waypoint filter |
| 5 | `lcitem [remove\|whitelist\|<item>]` | **M** | needs an item-id → model mapping and held-item context | `commands.rs` + item registry table |
| 6 | `pv <name>` / `lcpv <name>` | **M** | needs a profile panel or chat card; network data optional at first | `commands.rs` + HUD/menu surface |
| 7 | `lctiers [username]` | **M** | network lookup and multi-line chat rendering; degrades offline | `commands.rs` + HTTP client + cache |
| 8 | `route <sub>` | **L** | 17 subcommands, nested groups, dungeon gating, persisted routes | new `route` module in `ojbs-core` + waypoint/render integration |

Second tier, not in the top 8: `testcmd` (S, parser conformance harness), `tabsim` (S but depends
on chat-tab rendering), FPS-debug cluster (M), optimization-debug cluster (M), `disconnectprofile`
(S, MC ≥ 7 only, irrelevant to 1.8), screenshot upload (M), `/locraw` (S), `/sbdm*` debug (S each),
and the 15-command SkyBlock `!` pack (M as one chat-command table with aliases and per-command
toggles).

---

## 11. Negative findings and open questions

- **No `/toggle`, `/hud`, `/settings`, `/friend`, `/staff`, `/cosmetics`, `/replay`, `/perf`,
  `/waypoint`, `/help` or `/config` chat command exists in this build** **[LOCAL]**: none appears
  as a `LiteralCommandNode` registration, and no other command framework is present (no
  brigadier; Apollo command classes have no concrete subclasses).
- **No rank gating on client commands** **[LOCAL]**. Staff/cosmetics/friends are UI or
  Apollo-driven.
- **No client-command aliases** beyond `pv`/`lcpv`; user aliases are a separate chat rewrite.
- `route` subcommands were inventoried by name and map entry; each subcommand's full behaviour
  lives in its own class and was not read line by line here.
- The exact semantics of a few settings (e.g. the FPS profile upload payload) are named but not
  reversed; the endpoint and field names are recorded in §2.1.
- The `!` chat-command prefix can be changed, so a user config may differ from the default `!`.

---

## 12. Claims ledger

| Claim | Evidence | Tag |
|---|---|---|
| Client command prefix is `/` | `CommandParser.java`; `jtvozapgjqgjyu.class` | [LOCAL] |
| 19 modern command names | `pftpotnbixtepl` constant-pool scan of `lunar.jar` | [LOCAL] |
| `warp` is gated by `skyblockAutocompleteWarps` | `xexfiobvrwtwrz.java:46-48`; `wornklrrxfmabw.java:303` | [LOCAL] |
| `pv`/`lcpv` selected by `useLunarAlias` | `bzeubslutorjvm.java:29-40`; `SkyblockProfileViewer.java:37-55` | [LOCAL] |
| `route` is DUNGEON-only | `ndyozxjoysoalj.java:50-53` | [LOCAL] |
| SkyBlock chat prefix defaults to `!` | `wpyyvsxkwgjyms.java:90` | [LOCAL] |
| 15 `!` commands and aliases | `...\hlcexuntkgmufg\*.java` (each `getCommand`/`getAliases`) | [LOCAL] |
| No rank gating in client commands | no rank/permission references in any command class; gating methods read settings/server state | [LOCAL] |
| No `/toggle`-style commands | complete `pftpotnbixtepl` reference set (19 classes) | [LOCAL] |
| UI routes are not chat commands | `yqrlxlrxzcvqku` is a route registry consumed by the navigator (`fjhwqdwpadgqzi`), not by `EventCommand` | [LOCAL] + [INFERRED] |
| Apollo command types are unused client-side | only their own class files reference them | [LOCAL] |
