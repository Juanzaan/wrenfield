# 34 — Lunar Apollo rendering/handling RE (1.8.9 client jar)

Read-only research desk, 2026-12-18. Sources mined offline: `%TEMP%\lunar-re` (19,499 classes
from the multiver `lunar.jar`), `%TEMP%\lunar-src`, `research/09/apollo-surface.md`,
`research/14-apollo-render-map.md`, `research/21-lunar-mod-framework-re.md`, vendored protos
`research/apollo/protos/lunarclient/apollo/*/v1/schema.proto`, and our own
`crates/ojbs-core/src/apollo*` + `crates/ojbs-agent/src/apollo_modules.rs` (read only).
No code or file in this repo was modified. Tags: **[LOCAL]** = read on this machine from the jar
via `javap`; **[INFERRED]** = deduced from names/signatures/options, not observed running.

Method: `javap -p -constants` / `javap -c -constants` on every hit, string sweeps with ripgrep
over the class files. Obfuscated names are written as-is with a role label.

Important split inside the jar: `com.lunarclient.apollo.module.*` (e.g. `MarkerModuleImpl`,
`HologramModuleImpl`) is the **server-side Apollo Java API** that builds protobuf and sends it.
It is not the render path. The client-side consumer is obfuscated under
`com.moonsworth.lunar.client.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv.*` (one handler per
module) and renders through the HUD/world mod framework. Most handlers exist twice (multiversion
pairs); the 1.8.9 one is listed first where it was identifiable, both otherwise. **[LOCAL]**

## 1. Per-module table

| module id | client handler (obf) | what it renders/does | where | data cached |
|---|---|---|---|---|
| auto_text_hotkey | none in Apollo set (`com.lunarclient.apollo.module.autotexthotkey.AutoTextHotkeyModule` is server side) | hotkey sends chat text; no render | chat input | option list only **[INFERRED]** |
| beam | `lhnernscpkclgw` | colored beacon beam at a block location | world 3D | beam list keyed by id **[INFERRED from remove/reset]** |
| border | `egnbtulrvppeuj` | colored cuboid wall from `Cuboid2D`, shrink/expand over `duration_ticks` | world 3D | border map by id |
| chat | `owfkcmzmwvmkui` (+ button widget `svaxwtalsguyuo.lzambnlpkbubhe`) | live chat lines into Lunar chat; button row above input | chat screen | live messages + button map |
| colored_fire | `dilncbhvotjklm` | recolors the fire quads of a player | world 3D (entity) | `UUID -> int color` |
| combat | none (local `CombatModule`) | no visual | none | option flags |
| cooldown | `kbzzquhpbygmto` | HUD icon + arc + seconds per `CooldownStyle` | HUD 2D | map name -> timed cooldown |
| cosmetic | `oyojnqzkhnamqs` | NPC hats/cloaks/pets/bodywear, emotes, world sprays | world 3D | npc uuid -> cosmetic set |
| entity | `jaerypggrlqaux` | rainbow sheep + flipped entity overrides | world 3D (entity) | `IntSet` ids + `Set<UUID>` per override |
| glint | none (option-only, rides `configurable`) | recolored enchant glint | inventory/world items | color option |
| glow | `somapurnbyezcx` | entity glow outline color | world 3D | `Object2IntMap<UUID>`, sentinel `-2147483648` |
| height_limit | `ttzkihagbbooso` / `vllexrcsfwlhbg` -> HUD mod `plnlhmvjzbszyw.apylipmkzyomcv` | HUD box + world overlay at per-world limit | HUD 2D + world 3D | per-map `JsonObject`, `int limit`, `mapName`, `ggkxoetiausxcb(limit, displayName)` |
| hologram | `znoroxhkluucjq` -> store `fezrnkshcocqyz.ptqluowbnpxkso.ghybybxlklbwfw`, renderer `pxxdmchpdogivc.hjluqvdfpijurq.pwqodmcustedio` | multi-line billboard text, optional bg/shadow/through-walls | world 3D | `Map<String, eckxdxkenottcy>` (id -> lines, xyz, 4 flags) |
| inventory | `blaqksqagslerc` (buttons `lzambnlpkbubhe`) | buttons around the inventory GUI, left/right boxes | inventory screen | button map per inventory type |
| limb | `epcsgsgzhkcavy` | hides armor pieces / body parts per player | world 3D (model) | `UUID -> armor mask`, `UUID -> bodypart mask` |
| marker | `aihbrfitcveggn.ibkygrwpnwrvsp` / `afepmqawdvktml` | world billboard (icon, owner, coords, distance, description), middle-click remove | world 3D (+ HUD list mod) | `crlwyxbtjdckbg` list of `uehgkdhrbwnukv`, style `lchmaljpxkimzb` |
| mod_setting | `ugufmthsevlfvb.yyzcokonllbcau` + `ugufmthsevlfvb.jecwkjihrfhpva` | applies server mod options to mods via `ConfigurableSettings` | none | mod/option registry |
| nametag | `ssnxqhbwbcjoij` -> store `kpihgownctcijn`, renderer `awfpdlasvsovvz.lulbodvwgaxcmm` | replaces nametag lines per player, can force show/hide | world 3D above head | `Map<UUID, List<Component>>` |
| nick_hider | `ppwtvdwsztbhrl` / `tqjbkjfaspymgt` -> `nevpaekpiitxpu.ahwcfzvucglgiq` | rewrites nicks/skins across chat, tab, nametag | chat + tab + nametag | override strings + regex patterns |
| notification | `fakxpsidbyhmzo` | toast card | screen 2D | `DisplayNotification` queue with expiry |
| packet_enrichment | `guzqgoqsvrddit` | enriches serverbound packet info; no render | none | per-event data |
| presence | `wlsynavbpjgicn` | Discord rich presence | external | presence state |
| saturation | none (local `SaturationModule`) | saturation HUD / tooltips | HUD 2D | option flags |
| server_link | `lnxexbehgmnywx` | "Server Links…" rows in the pause menu | menu screen | `ServerLink` map + resource icon |
| server_rule | none (local `ServerRuleModule`) | shader/brightness/nametag distance/chat length/portal traps | settings + screen | rule struct |
| staff_mod | `sxytydccnmimjf` | XRAY / BHOP / nametags through walls | world 3D + movement | enabled `StaffMod` set |
| stopwatch | `oulduzdaylkjqr` / `ummwilklhsnpsg` -> HUD mods `vwmohhsaupnejo.dipunthbaxraxb` (stopwatch) and `pnalzmljkpwvhk` (timer) | one text line per entry at `HudPosition`, per-entry color | HUD 2D | stopwatch/timer maps, start/stop/running state |
| team | `itswfltdtynfaj` -> `caohahxiqhmijn` -> HUD mod `bjxfceymkxzugs.xlcokvfdwwrlbz.qdgrgmgyzirtly` | teammate list rows, markers, direction | HUD 2D + world 3D | `Map<UUID, fqyxmtwaasfwcn>` |
| tebex | `vamxfzhbfhuvts` | embedded Tebex checkout | checkout screen | open request |
| title | `yeldiswcuzpzaa` | centered title/subtitle with fade timings | screen 2D | per `TitleType` slot |
| tnt_countdown | `onlhvfujnfyrur` / `zabzeoywfnrpno` -> `cfvgouqnicegfh.bmfritgxidonze` | fuse number above TNT | world 3D | entity uuid -> fuse ticks |
| totem_counter | `fvcdlvnezczuyn` / `ikwgkrxyzmclgj` -> HUD mod `svnzxomkyfcljg.lfihlrvavxwbwc` | pops beside nametag, tab list, HUD | HUD 2D + nametag + tab | `Map<UUID, Integer>` |
| transfer | `vnkbbwesvournp.gswxugqbkmmkti` | transfer/ping request + confirm dialog | screen | request/response |
| vignette | `bcuhbnuygjvkpw` | fullscreen texture overlay at opacity | screen 2D | `Vignette` proto + `ResourceLocation` + bool |
| waypoint | `cchvmviwscfycd` / `ncmclmetpqojas` | beam + block outline + label | world 3D | waypoint map by name |
| pingmarker | **no handler in this jar** | protos exist, client does not register them | — | — |

Absent from the 1.8.9 client: `chat` tabs and popups. The handler set only covers
`DisplayLiveChatMessageMessage`/`RemoveLiveChatMessageMessage` and the chat button messages
(`UpdateChatButtonMessage`); `DisplayChatTabsMessage`, `DisplayChatPopupMessage` and their
removals appear only in the proto package, never as a client reference. **[LOCAL]**
`pingmarker` is the same: protos only, no client handler. **[LOCAL]**

## 2. The five richest renderers

**marker** (`aihbrfitcveggn.ibkygrwpnwrvsp` + `vqfczgqwqhxwyp.dtjnlfykkcrtie` + `lchmaljpxkimzb`
+ `sabbwwrjswxkby`). The handler converts each message into a `uehgkdhrbwnukv` record (owner uuid,
owner name, color, `Vector3d` location, style, icon `dzosuptqmkgobt`) and pushes it into
`crlwyxbtjdckbg` (a list capped at 12, `bmdwrcqlausqfn = 12`) keyed by id; a second map path accepts
WebSocket markers (`com.lunarclient.websocket.marker.v1.Marker`). The HUD module `sabbwwrjswxkby`
owns the style, keybinds (middle-click remove, toggle), per-field booleans and four
`MarkerDisplayCondition` enums, plus a `Set<Long>` of recently-seen ids. The 3D renderer
`dtjnlfykkcrtie` draws in `dtjnlfykkcrtie(...)`: billboard from the entity render dispatcher,
icon quad, then text lines through the font. Constants read out of the render method:
`325.0f` (distance cull), `9.5f` icon, `8.0f`/`10.0f` text sizes, `0.05f`/`0.25f` hover lerp,
`1000L` ms, `0.8f`/`0.9f`/`1.5f` alpha/scale factors, `0.5f` centering. **[LOCAL]** constant values,
role labels **[INFERRED]**.

**hologram** (`pwqodmcustedio`). This is the cleanest geometry to copy. Each hologram is a line
array drawn bottom-up; for line index `i` of `n` (loop `i = n-1 .. 0`), world position is
`x = loc.x - renderPosX`, `z = loc.z - renderPosZ`, `y = loc.y + 1.0 + i * 0.25` (0.25 blocks per
line), minus `renderPosY`. Rendering: `push()`, `translate(x,y,z)`, billboard by
`rotate(-playerViewY, 0,1,0)` then `rotate(playerViewX, 1,0,0)`, `scale(-s, -s, s)` with
`s = 1.6f * 0.016666668f` (1.6 × 1/60 = 0.02666667), then centered text at `x = -fontWidth/2`.
When a background is requested it draws a black quad at `(0,0,0,0.25)` alpha covering
`x ∈ [-w/2-1, +w/2+1]`, `y ∈ [-1, +8]`, `z = 0.05`. Through-walls is handled by skipping the
depth-tested pass (the mod renders twice, pre- and post-world event, filtered by
`isShowThroughWalls()`). **[LOCAL]** all values from `javap -c`.

**chat** (`owfkcmzmwvmkui` + `lzambnlpkbubhe`). Live messages are turned into Lunar `Component`s
(`ppckzthfmazhnv.oofdiymammovzn.wdcejdjcerzvkk`) and appended to the chat component
(`kvmcavphcxdgtk`); no tabs exist on 1.8.9. Chat buttons are widgets: the serializer validates
`id`, position/size, "missing position or size", "non-finite position or size", "no valid content
parts"; the widget constant pool has `24` height, `16` icon, `8` padding, background alphas `0.15`
and a max width near `300`/`400` (two clamps, `400.0f` and `-400.0f`). Button action is
`ButtonClientAction` (run command / open URL / select tab / run defaults). Content parts are
text or `common/v1/Icon` (item stack, simple/advanced resource location, custom model data).
**[LOCAL]** strings/constants; exact pixel roles **[INFERRED]**.

**nametag** (`ssnxqhbwbcjoij` + `kpihgownctcijn` + `lulbodvwgaxcmm`). The handler writes
`Map<UUID, List<Component>>` (with a `NametagVisibilityOverride` per entry) and the HUD mod
subscribes to the nametag render event (`vxnamlsmmajwuk.rxwokxqylhvcll`): if not cancelled, it
replaces `event.getLines()` with the stored list. So it is a full replacement of the vanilla
nameplate lines, not an append, and a `ResetNametags` clears the whole map. **[LOCAL]**
`lulbodvwgaxcmm#cyzvexmvojvshd`.

**team** (`qdgrgmgyzirtly`). A HUD panel over `Map<UUID, fqyxmtwaasfwcn>` (name, server,
`Location`, rank, online state, avatar file, duration). Options: `scale` (default 1.0, slider from
0.5 with a ×2 factor), `teamColors`, `showHealth`, `dynamicHealthColor`, `healthHighColor`
`-11141291`, `healthMediumColor` `-171`, `lowHealthColor` `-43691`, `showDistance`, `showInvisibilityPrefix`
(`&b&o[I]`), `showSneakingPrefix` (`&6&o[S]`), `showTeamViewMarker`. Layout constants: `2` px
padding (twice), default white `16777215`, prefix slot `16`, a `2.3d` distance factor and
`0.5`/`0.25` lerps in the marker draw. Rows are built by `rbyzotwifzornc(renderer, font, name,
extra, ...)` and measured by `htriwaitdupcde(lines, font)`; the panel is drawn on the 2D render
event and the marker on the world event. **[LOCAL]** values, layout role **[INFERRED]**.

## 3. How Apollo messages arrive and toggle rendering

- **Channels.** `jfsirfzndwwttr` (the client plugin-message listener) registers `lunar:apollo`,
  `apollo:json` and `lunarclient:pm` (`ApolloManager.PLUGIN_MESSAGE_CHANNEL = "lunar:apollo"`).
  `lunar:apollo` is binary: `Any.parseFrom(bytes)` then `pdertxeyjaxaec(Any)`. `apollo:json` is
  JSON: `JsonFormat.parser().usingTypeRegistry(typeRegistry).merge(json, Any.Builder)` then the
  same dispatch. The type registry comes from `knhbakrabtjpmx.ibfwozknkqofbu.krierfzcdffyme()`;
  a `JsonFormat.Printer` with `preservingProtoFieldNames().includingDefaultValueFields()` is used
  for outbound. No `Any` payload above 1 MiB: handlers carry `1048576.0d` frame guards.
  **[LOCAL]**
- **Dispatch.** `Any.getTypeUrl()` is stripped of `type.googleapis.com/`, looked up in
  `qcnnugebhfwhks.jhdnmyjehlbklj` (a `HashMap<String, Entry<?>>`), and handed to the registered
  consumer. Each module handler is a `omfzrcblxqmhyp` (extends `mzxmbyidgvhqcc`, a module) that
  calls `qcnnugebhfwhks.renpsqzejgthgv(MessageClass, consumer)` in `kefpofpqmjreip`. Unknown type
  is dropped, not an error. **[LOCAL]**
- **Enable/options.** `ConfigurableSettings{oneof target {lunar_client_mod|apollo_module},
  enable, properties map<string, Value>}` arrives in `hcmzeruvmczetl` ->
  `xqtpfkqyrrocdb(list)` -> `lfojhbmnbjgdzb`. `jecwkjihrfhpva` is the client-side applier: it
  resolves the target option registry, unwraps each protobuf `Value` to the option type, and
  writes through the option's own setter (`lqilvyhcfenbpd`, `mtirenhmvoxiyn`, `uoaduhwuvytcao`).
  Because it is the same setter the mod menu uses, server values persist in the profile JSON.
  Every module is a `rryjgwqvmdohei` with an `enabled` option; HUD modules publish their element
  into `vcpaphjctnfutn.lkslfrrzcsmmci` and the effective state is
  `parent && server-integration gate && server allow-list && explicit override && enabled`.
  Render code checks `isEnabled()` (marker does it in the handler before adding a marker, so a
  disabled module also stops caching). **[LOCAL]** (`jfsirfzndwwttr`, `jecwkjihrfhpva`,
  `somapurnbyezcx`, `sabbwwrjswxkby.isEnabled`), effective-state formula from
  `research/21` (`rryjgwqvmdohei#biyhegalkxkgxk`).

## 4. Frameworks

**HUD / 2D.** `szqtukmelnhzeu.bxnpicdzzudabz`: element interface `qmxysybkamgmac`
(`getX/Y/Width/Height`, `getScale/setScale`, anchors, `medjksdegoufvr` render, properties JSON),
base `fffhzjqphggrtu`, anchor enum `pvwphlfjzuztll` (10 anchors, `PAD = 2.0f`,
`BOTTOM_CENTER_REACH = 30.0f`), registry `vcpaphjctnfutn.lkslfrrzcsmmci`, per-mod panel order
`fxusgpcgbaixqy` (`panelIndex`). 2D render event `nmqvdnitcdvjmw.kxjubzidqipprk` carries
`MatrixStack` + `GuiGraphics` (`nizdlfnttqxnlg`) + `Screen` + post flag. Text is drawn with
`rkpqyrmmjgnvwb.eomtonnmmiwwjc`. **[LOCAL]**

**World / 3D.** Events `nmqvdnitcdvjmw.ezvdycctocufau` (pre) and `atmkqejldwehou` (post) carry
`MatrixStack` (`povizmdrmipxwd`), `Level` (`ulzhmlljkffund`) and partial tick. Billboard uses
`tlvrtqfpxbycdb.aqcpomurybsblm.ciclyxmgdfdiwx` (`playerViewX/Y`, render pos). Quads are built
with `nybxyniccmstbj.youhtxgafxknht.azugbvfyqgoesq` (buffer builder), `rmlrjopgeicwcm` (render
type) and `cszdpchdezdxsv.BATCHED` draw mode; text in world uses
`eomtonnmmiwwjc.bridge$drawString3D(...)`. Entity/model hooks are the `bmhjjtqifzftvw` events
(entity + `MatrixStack`), used by limb/entity/colored-fire. **[LOCAL]**

## 5. Build order for us (12 items)

Mapped to `research/14` §1 priority table and our `ApolloEventBus`
(`crates/ojbs-core/src/apollo/event_bus.rs`) / `ApolloModules`
(`crates/ojbs-agent/src/apollo_modules.rs`). Each item is shippable alone.

1. **Hologram cache + billboard text.** MVP: id -> lines/xyz/flags in `ApolloModules`; draw at
   `y + 1 + i*0.25`, scale 0.0266667, centered, optional 0.25-alpha bg quad. (§14: world 3D.)
2. **Nametag replacement.** MVP: `uuid -> Vec<Component>` in the bus; hook the nametag render event
   and replace lines; reset clears. (§14: needs deeper hooks.)
3. **Marker cache + icon billboard.** MVP: id -> location/owner/color/style, 12-entry cap, icon
   quad + owner/distance lines, 325-block cull. (§14: needs deeper hooks.)
4. **Team view panel.** MVP: teammate rows (name, distance) on the HUD from the existing
   `TeamView`; prefixes `[S]`/`[I]`, health colors. (§14: HUD text list.)
5. **Stopwatch / timer HUD.** MVP: one text line per entry at `HudPosition`, formatted mm:ss,
   start/stop/reset. (§14: HUD text line.)
6. **Totem counter.** MVP: `uuid -> pops`; suffix on nametag + tab row; HUD variant. (§14: HUD.)
7. **TNT countdown.** MVP: fuse ticks above the TNT entity, text scale 0.5, green default
   `-16711936`, prefix option, clamp 0..80. (§14: world 3D.)
8. **Height limit.** MVP: HUD text "Height Limit: N" + world plane at `y = limit` for the
   current map, per-world store. (§14: needs deeper hooks / HUD.)
9. **Glow + limb masks.** MVP: `Object2IntMap<UUID>` glow (sentinel `i32::MIN`) and body-part /
   armor masks consumed in the model event. (§14: needs deeper hooks.)
10. **Entity overrides + colored fire.** MVP: rainbow-sheep id set, flipped id set, fire color per
    uuid. (§14: world 3D.)
11. **Inventory buttons + chat buttons.** MVP: button map keyed by id, 24 px tall, 16 px icon,
    8 px padding, hit test on the inventory/chat screen anchors (176×166 inventory, 92/166 boxes).
    (§14: screen widgets.)
12. **Vignette + server links.** MVP: fullscreen textured quad at opacity, and pause-menu rows
    from the server-link map. (§14: screen widgets.)

Chat tabs/popups and ping markers are not implemented by the 1.8.9 client; keep decoding them in
the envelope (they already land in `Unsupported`) and revisit only if a server needs it.

## 6. Evidence index

- `jfsirfzndwwttr`: channels `lunar:apollo` / `apollo:json` / `lunarclient:pm`, `Any.parseFrom`,
  `JsonFormat` printer/parser, `hcmzeruvmczetl`, `lfojhbmnbjgdzb`, `pdertxeyjaxaec`. **[LOCAL]**
- `qcnnugebhfwhks#renpsqzejgthgv`, `#ifqbgphoxulqod`; `omfzrcblxqmhyp#kefpofpqmjreip`,
  `#handle`, `#sendPacket`; `mzxmbyidgvhqcc`. **[LOCAL]**
- `ibkygrwpnwrvsp#mfrdkeorekegrg`, `#jtkshsrzatgylh`; `crlwyxbtjdckbg#iuraxemlnpprfd`,
  `bmdwrcqlausqfn = 12`; `dtjnlfykkcrtie#ixxiwrngibrvrb`, `#ttyzlmjwftxjru`, `#jbvgpthbmvmdmr`,
  `#lkgczrpsdwwufz`, `#xeokcrkslznepw`. **[LOCAL]**
- `pwqodmcustedio#dnbpwawldosrnu` (hologram math), `#ilhwwunisgrxbs` (y = +1 + i*0.25).
  **[LOCAL]**
- `lulbodvwgaxcmm#cyzvexmvojvshd` (nametag lines), `kpihgownctcijn#gistuzrcgmbfvh`.
  **[LOCAL]**
- `qdgrgmgyzirtly` (team HUD constants/options), `caohahxiqhmijn#gistuzrcgmbfvh`.
  **[LOCAL]**
- `lzambnlpkbubhe#putbcoknyksloo`, `#scbdcxhojwjwpc`, `#xazlrslvnxbqit`; `blaqksqagslerc`
  constants `176`, `195`, `92`, `166`, `4`, `25`, `100`. **[LOCAL]**
- `bcuhbnuygjvkpw` (vignette state), `somapurnbyezcx` (`Object2IntMap<UUID>`, sentinel
  `-2147483648`), `jaerypggrlqaux` (`IntSet` + `Set<UUID>`), `blaqksqagslerc`, `ahwcfzvucglgiq`.
  **[LOCAL]**
- Handler duplicates (`fvcdlvnezczuyn`/`ikwgkrxyzmclgj`, `oulduzdaylkjqr`/`ummwilklhsnpsg`,
  `ttzkihagbbooso`/`vllexrcsfwlhbg`, `ppwtvdwsztbhrl`/`tqjbkjfaspymgt`,
  `ibkygrwpnwrvsp`/`afepmqawdvktml`): same message sets, multiversion pair; which one binds on
  1.8.9 is **[INFERRED]** from the `dqzijtbjmcqnnv` 1.8 bridge references.
- `com.lunarclient.apollo.module.*` classes are the server API (builders/toProtobuf), not the
  client renderer. **[LOCAL]**
- Open threads: exact roles of marker constants (9.5/8/10/325/1000), chat button pixel anchors,
  border/beam draw calls, glow pass implementation, and whether team HUD markers draw in world
  space. All **[INFERRED]** until a live check.
