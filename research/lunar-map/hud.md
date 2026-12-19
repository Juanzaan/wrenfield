# Lunar HUD area map

Area: `hud` - HUD framework, HUD editor, HUD element owners and the HUD-bearing module registry in Lunar Client 2.23.41 (the 1.8.9 jar).

## How these classes were found

- Corpus: `%TEMP%\lunar-re` (19,499 extracted classes of `lunar.jar` 2.23.41). Class headers and constant pools were read with `javap -p`; no class was decompiled for this map.
- Needle set: `HudElement`, `panelIndex`, `anchor`, `chroma`, `scoreboard`, `keystrokes`, `bossbar`, `FPS`, `CPS`, `coordinates`, `potion`, plus every module id in `research/data/lunar-hud-defaults.json` (99 ids).
- Closure: every class referencing the HUD base `fffhzjqphggrtu` (60) or the HUD element interface `qmxysybkamgmac` (166) was added, then the whole framework package `client.szqtukmelnhzeu.bxnpicdzzudabz`.
- Classification: superclass/interface chain, field types and method descriptors from the header; id string constants from the constant pool. Reversal matches are the named HUD classes in `%TEMP%\swarm\web\Lunar-Client-Reversal` (2.22.35) and the class names recorded in `research/data/lunar-hud-defaults.json`.
- Obf names are dotted paths with the common `com.moonsworth.lunar.client.` prefix removed; `$` marks an inner class.
- Confidence: `[LOCAL]` = role read directly from a local artifact (dossier or header naming the exact class); `[INFERRED]` = matched through an id constant, superclass chain or structural similarity.

## HUD framework, renderer, editor and registry

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `fffhzjqphggrtu` | HUD element base: anchor + offset, scale option, rounded corners, 2D render hook | implements qmxysybkamgmac; fields pvwphlfjzuztll anchor, x/y, scale; methods setScale/getScale/nhqgtclquvcaud (corner radius) | HudElementBase | [LOCAL] |
| `qmxysybkamgmac` | HUD element interface: size, position, scale, render contract | extends hfxzeslmarxmyn,dbbwkvcuhzvwem,nlsjhkzigxdwde; getWidth/getHeight/getX/getY/setScale/medjksdegoufvr | MovableHudElement | [LOCAL] |
| `pvwphlfjzuztll` | HUD anchor enum + origin and scale-pivot maths | enum TOP_LEFT..BOTTOM_RIGHT implements zjwodbnplscerm; PAD; BOTTOM_CENTER_REACH; anchorOriginX/Y; scalePivotX/Y; edgeRateX | HudAnchor | [LOCAL] |
| `zrdnggrxntpeoa` | Typed HUD renderer: background, border, text rows, typed options | extends fffhzjqphggrtu; 8px and 16px constants; colour options; inner codecs otcooupckvqgty; prjtjijvwboibk/kbwxtgfiycztmf | TypedHudRenderer | [LOCAL] |
| `ervtdafitiwape` | Panel occlusion and clipping engine for background/border drawing | static rect caches; gzevfshyczmaxf/acpbkmmvjuxyzd/tewufobrvkprfa; Record clip rects | - | [LOCAL] |
| `ijesvhwlvbtksz` | Chroma declaration tracker per frame | static Set; begin/aemptqmiqviwpk/cudssblvuyhdaa/skyqchdgvuierf | - | [LOCAL] |
| `pzcrjembbczauf` | HUD size model: min/current/max width and height | minWidth/width/maxWidth/height fields; static ldyzgoplpoaqcn; getWidth/getMaxWidth | HudSize | [LOCAL] |
| `mllgjvmcryyjqj` | HUD geometry, rounding and scale maths + font handle | static rounding/scaling helpers; FontRenderer field | - | [LOCAL] |
| `lnkltnprczmdlt` | Multi-line HUD renderer over a list of lines | extends fffhzjqphggrtu; List<kdfwywzanglnoz>; abstract bsfhwogaauotwv; neiozdvqtnmigd | HudRowLayout (structural) | [INFERRED] |
| `yibiagxnxgzfgz` | HUD component base with content and padding factories | extends fffhzjqphggrtu; content/padding mgpgbcoxvxxssq fields; static factories ofrtqcohsmcdrm/dtkmupsrbtbiyt/apsjcdrhtejysi | PaddedHudComponent / BackgroundHudComponent | [INFERRED] |
| `qeziseormlwclu` | Interactive HUD element contract (hit test, edit, char input) | isEditing; ywubloiwzeihzf(float,float,int); goodcbxdxgkoek(char,...); hvboeqlpynowop/aamubrkcufmjwt | MovableHudElementImpl | [INFERRED] |
| `brqnjztxjemctl` | Orientation enum for HUD rows | enum VERTICAL/HORIZONTAL implements zjwodbnplscerm | HudRowAlignment | [INFERRED] |
| `fzhjivamyksfoz` | HUD text alignment enum | enum implements zjwodbnplscerm | HudAlignment | [INFERRED] |
| `nrrlgkkkxmqipu` | Tri-state HUD visibility condition enum | ANY/TRUE/FALSE; isConditional/isTrue/isFalse/orDefault | HudConditionSet | [INFERRED] |
| `nrrlgkkkxmqipu$xatwocsnvoeauq` | Condition abstraction | abstract ngnmmpvkesrmvu(); static igvozcmsludnzx | HudConditionSet | [INFERRED] |
| `nrrlgkkkxmqipu$fxhssxjffufezs` | Typed condition base | extends xatwocsnvoeauq; abstract gmrwtavunhkleg(T) | HudConditionSet | [INFERRED] |
| `nrrlgkkkxmqipu$pfuwrysdwywqxe` | Function-backed condition | extends fxhssxjffufezs; Function<T,Boolean> | HudConditionSet | [INFERRED] |
| `nrrlgkkkxmqipu$sbuvylheqcecnx` | BooleanSupplier-backed condition | extends xatwocsnvoeauq; BooleanSupplier | HudConditionSet | [INFERRED] |
| `dfpboechwsanxo` | Visibility predicate registry | static List<BooleanSupplier>; ibnqbbvyndapah/cnvshlvwxtwznm | HudConditionSet | [INFERRED] |
| `yuukmisiqcsgmu` | Four-slot HUD condition set | four xatwocsnvoeauq fields; per-slot getters; static kuclqcstuizvpd | HudConditionSet | [INFERRED] |
| `yuukmisiqcsgmu$vmrrdymnhtenzg` | Condition set builder | static kuclqcstuizvpd() | HudConditionSet | [INFERRED] |
| `pcizpudaiziexa` | Text builder helper | default methods appending to StringBuilder | HudLine (builder) | [INFERRED] |
| `oiqbbrmbrchonp` | Codec type token used by zrdnggrxntpeoa$7 | plain class | - | [INFERRED] |
| `usyidqymlbvgki` | HUD text line model | font field and text accessors | HudLine | [INFERRED] |
| `dndpfavewpbpel` | Marker interface | no members | - | [INFERRED] |
| `zrdnggrxntpeoa$otcooupckvqgty` | Typed value codec for the renderer | interface tczlhmgjmcaljy/slctjzsirwsric/lsuiwnbjpnijll/lbzzinmzhlmhtt | HudRowElement | [INFERRED] |
| `zrdnggrxntpeoa$5` | String codec | implements otcooupckvqgty<String> | HudRowElement | [INFERRED] |
| `zrdnggrxntpeoa$6` | Adventure Component codec | implements otcooupckvqgty<Component> | HudRowElement | [INFERRED] |
| `zrdnggrxntpeoa$1` | Renderer variant | extends zrdnggrxntpeoa<T> | TypedHudRenderer variant | [INFERRED] |
| `zrdnggrxntpeoa$2` | Renderer variant | extends zrdnggrxntpeoa<T> | TypedHudRenderer variant | [INFERRED] |
| `zrdnggrxntpeoa$3` | Renderer variant | extends zrdnggrxntpeoa<T> | TypedHudRenderer variant | [INFERRED] |
| `zrdnggrxntpeoa$4` | Renderer variant | extends zrdnggrxntpeoa<T> | TypedHudRenderer variant | [INFERRED] |
| `zrdnggrxntpeoa$7` | Codec for oiqbbrmbrchonp | implements otcooupckvqgty<oiqbbrmbrchonp> | HudRowElement | [INFERRED] |
| `zrdnggrxntpeoa$8` | Enum switch map | holds int[] switch table | - | [INFERRED] |
| `fpqywwyqyukyvd.mgpgbcoxvxxssq` | HUD component interface | getWidth/getHeight/clearCache/pxogwbkaprflgl | HudComponent | [LOCAL] |
| `fpqywwyqyukyvd.zwphpseiqiiyrq` | Fluent HUD component base | implements mgpgbcoxvxxssq | HudComponent | [INFERRED] |
| `fpqywwyqyukyvd.ptgriuwispdykd` | Delegating component base | wraps mgpgbcoxvxxssq in tkiyminjfjbeno | HudComponentDecorator | [INFERRED] |
| `fpqywwyqyukyvd.fwcrsetdqrishl` | Cached value supplier | supplier field; get/clearCache/xoxpkntnjjtkuy | - | [LOCAL] |
| `fpqywwyqyukyvd.izlzbmjpbotreu` | Render context: font, alignment, scale, coordinates, lines | FontRenderer, alignment enum, scale, double x/y, List<Component> | HudRenderContext | [LOCAL] |
| `fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc` | Row/group layout component | implements mgpgbcoxvxxssq; vertical flag; alignment enum; child list | HudRowLayout | [LOCAL] |
| `fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc$wbuahlpwnsikla` | Row alignment enum | enum | HudRowAlignment | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc$euyrvfybctwqdq` | Row layout accessor | extends zwphpseiqiiyrq<...> | HudRowLayout | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc$lhcetspohcbgjb` | Row layout child component | implements mgpgbcoxvxxssq | HudRowLayout | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.cmqwjjvbxjzsrd` | Boolean HUD component | fwcrsetdqrishl<Boolean> | ToggleHudComponent | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.zhdywrxvrdzimk` | Text/list/click HUD component | List<Component>; Runnable click handlers | TextHudComponent | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.nehuzaaisbslon` | Text style and format component | String/Double/Boolean/colour suppliers | TextHudRow | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.wfhaqnwpqntctf` | Spacer HUD component | empty fluent subclass | SpacerHudRow | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.iprnyeweyalyiw` | Scrollable HUD component | scroll offset and resetScroll | ScrollableHudComponent | [LOCAL] |
| `fpqywwyqyukyvd.mezurqhzaimjso.dystvcbqyprrno` | Font/icon HUD component | Font field and int supplier | TextHudComponent | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.kdznrtdgepnncp` | Item stack HUD component | item stack supplier | ItemStackHudComponent | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.tehzirshlmagii` | Texture/image HUD component | implements mgpgbcoxvxxssq | TextureHudComponent | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.pktpyroafeqzyo` | Placeholder HUD component | extends zwphpseiqiiyrq | PlaceholderHudComponent | [INFERRED] |
| `fpqywwyqyukyvd.mezurqhzaimjso.blpwrhvbzmlrsp` | Component with a component capability | implements mpmixqpvgplyme.jypvotxubclumm | - | [INFERRED] |
| `fpqywwyqyukyvd.mpmixqpvgplyme.jypvotxubclumm` | Component capability marker | interface | - | [INFERRED] |
| `fpqywwyqyukyvd.zyeggrhnhtmljt.sqlaugeitxrwmg` | Two-column HUD component | extends ptgriuwispdykd | TwoColumnHudComponent | [INFERRED] |
| `fpqywwyqyukyvd.zyeggrhnhtmljt.dsjefocvbgtdae` | Toggle HUD component | extends ptgriuwispdykd | ToggleHudComponent | [INFERRED] |
| `cwsdtuoplgpgnr.gicvkbpdmuwwmv` | HUD component settings widget base | extends yibiagxnxgzfgz; colour option fields; abstract mgpgbcoxvxxssq vepieqdsxafjxg; gtuwinhsybhgkc | HudComponentSettings | [INFERRED] |
| `rryjgwqvmdohei` | HUD module base class | every mapped element owner extends it; module id and hud element list | LunarMod (hud module base) | [LOCAL] |
| `kflpdlsnedgziu.xwwnkvlikgyops.wlyizrobmjjeup` | HUD module registry (23 id constants) | constant-pool ids FPS,CPS,COORDINATES,KEYSTROKES,SCOREBOARD,... | HudElementRegistryImpl | [LOCAL] |
| `kflpdlsnedgziu.xwwnkvlikgyops.wlyizrobmjjeup$xivsfwnsnrfyxg` | Secondary HUD registry (27 id constants) | ids TOGGLE_SNEAK_HUD_CHILD,...SKYBLOCK_DUNGEON_TIMER | HudElementRegistryImpl | [INFERRED] |
| `kflpdlsnedgziu.cqxqkllrosqdvj.buenvifhuzgdnr` | HUD registry / settings aggregator (24 id constants) | ids FPS,CPS,KEYSTROKES,COORDINATES,...ATTACK_INDICATOR | HudElementRegistryImpl | [LOCAL] |
| `fezrnkshcocqyz.ptqluowbnpxkso.ymcojylhbgyccw` | Mod manager and mods.json owner | hwpdpvggmueads() returns "mods.json" | ModManager | [LOCAL] |
| `vahllbxkllsmdw.rdlpmogbrpgzma` | Mod-list grid that assigns panelIndex | grid cell -> panelIndex | - | [LOCAL] |
| `vahllbxkllsmdw.feomieedcqcsmp` | panelIndex de-duplication and dense renumbering | - | - | [LOCAL] |
| `muykmylajrcgzz.tywpacxvzklnav` | Colour option: ARGB value + chroma flag + speed + type | nested lkuaegqtgsdyle; used by every HUD colour option | ColorOption | [LOCAL] |
| `fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp` | HUD settings carrier for BOSSBAR/ACTION_BAR/SCOREBOARD | id constants only | - | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qmkwyeyntufqrx` | HUD settings carrier for SCOREBOARD/ITEM_COUNTER/DIRECTION_HUD | id constants only | - | [INFERRED] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.ifirnvugklvfem` | HUD editor widget: hit test, selection, drag, snap, undo, handles | qzbjnrdyqowzlg/hnvmqcsayzoqgi/opnwgmyvprqpur/cdmcfjjdugdpnb; 8px handle; 50-step undo | HudEditorWidget | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.dykyhzwcbyeqzz` | HUD editor screen host | extends zgwgfzqpddrsea; kyutmjznbhychp() returns HUD_EDITOR | HudEditorScreen | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.bxqmrbymfyrtov` | Editor element wrapper implementation | delegates to qmxysybkamgmac | MovableHudElementImpl | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.nwzrpnlopcbeqi` | Editor element enumerator | hrkwungyvlkwtq enumerates enabled modules with a hud element | HudElementRegistryImpl | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.cskjxxxizavugn` | Editor command sink (save, settings, disable) | - | - | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.yqirvmlhnjicmk` | Scale-handle state: pivot and drag delta | update computes rounded scale | - | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.hrcmlocdngdbol` | Editor wrapper interface | - | HudComponentWrapper | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.caelilrkygjgvv` | Editor wrapper implementation | - | HudComponentWrapper | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.tpsrxsarvphqvy` | Editor element list model | - | - | [LOCAL] |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.mcdtemauvkmiia` | Scale-handle state (pivot, drag delta) | - | - | [LOCAL] |

## HUD element owners and renderers

One row per class that owns a HUD module id or directly extends the HUD element base. Ids in a row are all module ids found in that class's constant pool; a class can carry more than one when the module hosts several children.

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh` | HUD id carrier: FPS | constant-pool id(s) FPS | Fps.java | [INFERRED] |
| `com.moonsworth.lunar.dqzijtbjmcqnnv.wlglfpwnovgxok.raiypaxeyuubdr.bzppmcaaejvdcn` | HUD id carrier: CLOCK | constant-pool id(s) CLOCK | Clock.java | [INFERRED] |
| `com.moonsworth.lunar.jjbrofqfjlpkvq.hxfygmagqegeef` | HUD id carrier: MINIMAP | constant-pool id(s) MINIMAP | Minimap.java | [INFERRED] |
| `fezrnkshcocqyz.ptqluowbnpxkso.jfsfavtqueierb` | HUD id carrier: RADIO | constant-pool id(s) RADIO; public class fezrnkshcocqyz.ptqluowbnpxkso.jfsfavtqueierb implements szqtukmelnhzeu.puvcbrhkvfoofp { | Radio.java | [INFERRED] |
| `fezrnkshcocqyz.ptqluowbnpxkso.nrxcntfjewqqvc` | HUD id carrier: FPS | constant-pool id(s) FPS; public final class fezrnkshcocqyz.ptqluowbnpxkso.nrxcntfjewqqvc implements fezrnkshcocqyz.nkduuhipfowbcr { | Fps.java | [INFERRED] |
| `fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.kxfmgdpjgwwpnv` | HUD id carrier: MEMORY | constant-pool id(s) MEMORY; public class fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.kxfmgdpjgwwpnv extends fezrnkshcocqyz.wvijravwwsuivj implements bxsnzbdupcdlde.iqhqbbhellicit,ui.osr.ofrhfjxikaotcn.ruqozytktnspky,ui.osr.ofrhfjxikaotcn.otqoevakugofzj,fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.hcvxhistecuoav { | Memory.java | [INFERRED] |
| `fezrnkshcocqyz.ptqluowbnpxkso.xtylmayfvnteio` | HUD id carrier: FPS | constant-pool id(s) FPS; public class fezrnkshcocqyz.ptqluowbnpxkso.xtylmayfvnteio implements bxsnzbdupcdlde.iqhqbbhellicit,fezrnkshcocqyz.ptqluowbnpxkso.yeecbwjcclumci { | Fps.java | [INFERRED] |
| `fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.fzpabuphiduemu` | HUD id carrier: BOSSBAR | constant-pool id(s) BOSSBAR; public class fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.fzpabuphiduemu implements fezrnkshcocqyz.iwafezflajhikl,fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.utqezvonmidoct.xbovcoomfiused,fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gtopnmhznvsvlj { | Bossbar.java | [INFERRED] |
| `fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp` | HUD id carrier: BOSSBAR, ACTION_BAR, SCOREBOARD | constant-pool id(s) BOSSBAR, ACTION_BAR, SCOREBOARD; public final class fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp extends java.lang.Enum<fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp> { | Bossbar.java | [INFERRED] |
| `fezrnkshcocqyz.szvjcqnpruxbxx.eirjocrylvjmlm` | HUD id carrier: MEMORY | constant-pool id(s) MEMORY; public final class fezrnkshcocqyz.szvjcqnpruxbxx.eirjocrylvjmlm extends java.lang.Enum<fezrnkshcocqyz.szvjcqnpruxbxx.eirjocrylvjmlm> { | Memory.java | [INFERRED] |
| `fezrnkshcocqyz.szvjcqnpruxbxx.tujyiuzyozflqx` | HUD id carrier: RADIO | constant-pool id(s) RADIO; public final class fezrnkshcocqyz.szvjcqnpruxbxx.tujyiuzyozflqx extends java.lang.Enum<fezrnkshcocqyz.szvjcqnpruxbxx.tujyiuzyozflqx> { | Radio.java | [INFERRED] |
| `kflpdlsnedgziu.vbehtdvonobkom.vvvciorukvbcdh` | HUD id carrier: CPS | constant-pool id(s) CPS; public final class kflpdlsnedgziu.vbehtdvonobkom.vvvciorukvbcdh { | Cps.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.blihaatnbfbcpj` | HUD id carrier: BOSSBAR | constant-pool id(s) BOSSBAR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.blihaatnbfbcpj implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | Bossbar.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.dstnmlfndjtdlk` | HUD id carrier: BOSSBAR | constant-pool id(s) BOSSBAR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.dstnmlfndjtdlk implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | Bossbar.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.inpcrfjeqwnikj` | HUD id carrier: COORDINATES | constant-pool id(s) COORDINATES; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.inpcrfjeqwnikj implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | Coordinates.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.mnvizndzcsdpep` | HUD id carrier: BOSSBAR | constant-pool id(s) BOSSBAR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.mnvizndzcsdpep implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | Bossbar.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.oskdaflmsrlvpj` | HUD id carrier: SKYBLOCK_FLOOR_FOUR | constant-pool id(s) SKYBLOCK_FLOOR_FOUR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.oskdaflmsrlvpj implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | SkyblockFloorFour.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.pbhhjjzzsnydah` | HUD id carrier: GECKOLIB_DEBUG_MOD, COMPANION_DEBUG | constant-pool id(s) GECKOLIB_DEBUG_MOD, COMPANION_DEBUG; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.pbhhjjzzsnydah implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | GeckolibDebugMod.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qgfbhsmislgbot` | HUD id carrier: PING_HUD | constant-pool id(s) PING_HUD; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qgfbhsmislgbot implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | PingHud.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qmkwyeyntufqrx` | HUD id carrier: SCOREBOARD, ITEM_COUNTER, DIRECTION_HUD | constant-pool id(s) SCOREBOARD, ITEM_COUNTER, DIRECTION_HUD; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qmkwyeyntufqrx implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | Scoreboard.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.tzxvprvgvblhgb` | HUD id carrier: PING_HUD | constant-pool id(s) PING_HUD; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.tzxvprvgvblhgb implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | PingHud.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zpltypwciiuucx` | HUD id carrier: ATTACK_INDICATOR | constant-pool id(s) ATTACK_INDICATOR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zpltypwciiuucx implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | AttackIndicator.java | [INFERRED] |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zwvffqsnsbkhlg` | HUD id carrier: ITEM_COUNTER | constant-pool id(s) ITEM_COUNTER; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zwvffqsnsbkhlg implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk { | ItemCounter.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.akrabeoqhgqqls.hjdcssvcitguxt` | HUD module owner: PLAYTIME | constant-pool id(s) PLAYTIME; public class szqtukmelnhzeu.nfqkzzifmvsonp.akrabeoqhgqqls.hjdcssvcitguxt extends szqtukmelnhzeu.rryjgwqvmdohei { | Playtime.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.bpuoycnxvfixlo.zmsfqqerbmjmfo` | HUD module owner: POTION_COUNTER | constant-pool id(s) POTION_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.bpuoycnxvfixlo.zmsfqqerbmjmfo extends szqtukmelnhzeu.rryjgwqvmdohei { | PotionCounter.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.bsdlglkvwlpncv.eqktphddpwkbqg` | HUD module owner: MOMENTUM | constant-pool id(s) MOMENTUM; public class szqtukmelnhzeu.nfqkzzifmvsonp.bsdlglkvwlpncv.eqktphddpwkbqg extends szqtukmelnhzeu.rryjgwqvmdohei { | Momentum.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ccocnywsihiusg.lisvfaytudiztj` | HUD module owner: RADIO | constant-pool id(s) RADIO; public class szqtukmelnhzeu.nfqkzzifmvsonp.ccocnywsihiusg.lisvfaytudiztj extends szqtukmelnhzeu.rryjgwqvmdohei { | Radio.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.irfgnxnpdjslmk` | HUD module owner: CLOCK | constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.irfgnxnpdjslmk extends szqtukmelnhzeu.rryjgwqvmdohei { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.qhztlvhersqjsg` | HUD module owner: TICK_DEBUG | constant-pool id(s) TICK_DEBUG; public class szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.qhztlvhersqjsg extends szqtukmelnhzeu.rryjgwqvmdohei { | TickDebug.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.czusuwippleoys.lvyrsiqmsslffw` | HUD module owner: COOLDOWNS | constant-pool id(s) COOLDOWNS; public class szqtukmelnhzeu.nfqkzzifmvsonp.czusuwippleoys.lvyrsiqmsslffw extends szqtukmelnhzeu.rryjgwqvmdohei { | Cooldowns.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ddcuddjayxtpib.havrntcxnhcbwd` | HUD module owner: SATURATION_HUD_CHILD | constant-pool id(s) SATURATION_HUD_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.ddcuddjayxtpib.havrntcxnhcbwd extends szqtukmelnhzeu.rryjgwqvmdohei { | SaturationHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.pmhydujojcjtvs` | HUD id carrier: ACTION_BAR | constant-pool id(s) ACTION_BAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.pmhydujojcjtvs implements fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.vrdxjevioexyvq { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.shptnjaeeksexy` | HUD module owner: ACTION_BAR | constant-pool id(s) ACTION_BAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.shptnjaeeksexy extends szqtukmelnhzeu.rryjgwqvmdohei { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.dpluyuehzoaanj.gktcomurpshwhd.wabslslnfmxjlz` | HUD module owner: INVENTORY_HUD | constant-pool id(s) INVENTORY_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.dpluyuehzoaanj.gktcomurpshwhd.wabslslnfmxjlz extends szqtukmelnhzeu.rryjgwqvmdohei { | InventoryHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.vsqwwunemgmecc` | HUD id carrier: BOSSBAR | constant-pool id(s) BOSSBAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.vsqwwunemgmecc implements fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.vrdxjevioexyvq { | Bossbar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.xcdlploxmymghb` | HUD module owner: BOSSBAR | constant-pool id(s) BOSSBAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.xcdlploxmymghb extends szqtukmelnhzeu.rryjgwqvmdohei { | Bossbar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.igxzrzyhcqdyev` | HUD id carrier: COORDINATES | constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.igxzrzyhcqdyev extends szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov { | Coordinates.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.kymyzycscnmeux` | HUD id carrier: COORDINATES | constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.kymyzycscnmeux extends szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov { | Coordinates.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.lihnjxamuuxrmj` | HUD module owner: COORDINATES | constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.lihnjxamuuxrmj extends szqtukmelnhzeu.rryjgwqvmdohei { | Coordinates.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov` | HUD module owner: COORDINATES | constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov extends szqtukmelnhzeu.rryjgwqvmdohei { | Coordinates.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.jntugsxbxyaamk` | HUD module owner: KNOCKBACK_GROUND_GRAPH | constant-pool id(s) KNOCKBACK_GROUND_GRAPH; public class szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.jntugsxbxyaamk extends szqtukmelnhzeu.rryjgwqvmdohei { | KnockbackGroundGraph.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.moyhmtfgwimaan` | HUD module owner: KNOCKBACK_STATS | constant-pool id(s) KNOCKBACK_STATS; public class szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.moyhmtfgwimaan extends szqtukmelnhzeu.rryjgwqvmdohei { | KnockbackStats.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.htaulkyybkbeik` | HUD module owner: SHADER_PACK_DISPLAY | constant-pool id(s) SHADER_PACK_DISPLAY; public class szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.htaulkyybkbeik extends szqtukmelnhzeu.rryjgwqvmdohei { | ShaderPackDisplay.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.mrmtrezborxvmm` | HUD module owner: PACK_DISPLAY | constant-pool id(s) PACK_DISPLAY; public class szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.mrmtrezborxvmm extends szqtukmelnhzeu.rryjgwqvmdohei { | PackDisplay.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.gtsytwlbifmrwl` | HUD module owner: SCOREBOARD | constant-pool id(s) SCOREBOARD; public class szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.gtsytwlbifmrwl extends szqtukmelnhzeu.rryjgwqvmdohei { | Scoreboard.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.ksaxiucweeswnr` | HUD id carrier: SCOREBOARD | constant-pool id(s) SCOREBOARD; public class szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.ksaxiucweeswnr implements fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.vrdxjevioexyvq { | Scoreboard.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.cibyztqrfiugaa` | HUD id carrier: ITEM_COUNTER | constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.cibyztqrfiugaa extends szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.phnwbhomnwuhey implements crwuxefghvvjuy.vggzhqcnimnagm { | ItemCounter.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.lskpdigquwhran` | HUD id carrier: ITEM_COUNTER | constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.lskpdigquwhran extends szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.phnwbhomnwuhey implements crwuxefghvvjuy.vggzhqcnimnagm { | ItemCounter.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.jxbzqwrovxueld` | HUD module owner: ITEM_COUNTER | constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.jxbzqwrovxueld extends szqtukmelnhzeu.rryjgwqvmdohei { | ItemCounter.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.thzhpblvczzbfc` | HUD module owner: ITEM_COUNTER | constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.thzhpblvczzbfc extends szqtukmelnhzeu.rryjgwqvmdohei { | ItemCounter.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.irnadqzvnvvbgl.ofktyszcmlkiig` | HUD module owner: DEBUG_TIMER_HUD | constant-pool id(s) DEBUG_TIMER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.irnadqzvnvvbgl.ofktyszcmlkiig extends szqtukmelnhzeu.rryjgwqvmdohei { | DebugTimerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.djvarccbcflkgs` | HUD module owner: ACTION_BAR, SKYBLOCK_SKILL_GLOBE_HUD | constant-pool id(s) ACTION_BAR, SKYBLOCK_SKILL_GLOBE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.djvarccbcflkgs extends szqtukmelnhzeu.rryjgwqvmdohei { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.oaxsshsqtcnsnx` | HUD module owner: SKYBLOCK_SKILL_PROGRESS_BAR_HUD | constant-pool id(s) SKYBLOCK_SKILL_PROGRESS_BAR_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.oaxsshsqtcnsnx extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockSkillProgressBarHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.ucqotzxpmhzuom` | HUD module owner: ACTION_BAR, SKYBLOCK_SKILL_PROGRESS_HUD | constant-pool id(s) ACTION_BAR, SKYBLOCK_SKILL_PROGRESS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.ucqotzxpmhzuom extends szqtukmelnhzeu.rryjgwqvmdohei { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.urbagwrhameyem` | HUD module owner: SKYBLOCK_SKILL_XP_TRACKER_HUD | constant-pool id(s) SKYBLOCK_SKILL_XP_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.urbagwrhameyem extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockSkillXpTrackerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.ovzbtnilezpdjt` | HUD module owner: SKYBLOCK_HOPPITY_EGG_HUD | constant-pool id(s) SKYBLOCK_HOPPITY_EGG_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.ovzbtnilezpdjt extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockHoppityEggHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.slrqeadgegyipw` | HUD module owner: CLOCK | constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.slrqeadgegyipw extends szqtukmelnhzeu.rryjgwqvmdohei { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.crrtpbmpamsexc` | HUD module owner: CLOCK | constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.crrtpbmpamsexc extends szqtukmelnhzeu.rryjgwqvmdohei implements szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.grujdjhngfurmt.snpifbijmvzons { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.ksczfmlfibyrvv.hnlghousbwicvr` | HUD id carrier: ACTION_BAR | constant-pool id(s) ACTION_BAR; public abstract class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.ksczfmlfibyrvv.hnlghousbwicvr { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ferwykonhkjcpf.ymcvtmdngctqco` | HUD module owner: SKYBLOCK_RAFFLE_TASKS_HUD | constant-pool id(s) SKYBLOCK_RAFFLE_TASKS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ferwykonhkjcpf.ymcvtmdngctqco extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockRaffleTasksHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.niusvqnynfzrkl` | HUD module owner: SKYBLOCK_SPIDER_DEN_RAIN_HUD | constant-pool id(s) SKYBLOCK_SPIDER_DEN_RAIN_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.niusvqnynfzrkl extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockSpiderDenRainHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.qjusdgwctpmfcg` | HUD module owner: SKYBLOCK_FISHING_INFO_HUD | constant-pool id(s) SKYBLOCK_FISHING_INFO_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.qjusdgwctpmfcg extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockFishingInfoHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.sjeywwnqooepxg` | HUD module owner: SKYBLOCK_TROPHY_FISH_EXCHANGE_RATE | constant-pool id(s) SKYBLOCK_TROPHY_FISH_EXCHANGE_RATE; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.sjeywwnqooepxg extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockTrophyFishExchangeRate.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.suqjvizyezaukk` | HUD module owner: SKYBLOCK_FISHING_REEL_TIMER_HUD | constant-pool id(s) SKYBLOCK_FISHING_REEL_TIMER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.suqjvizyezaukk extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockFishingReelTimerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.wpeesaahsqcyym` | HUD module owner: SKYBLOCK_FISHING_BAIT_HUD | constant-pool id(s) SKYBLOCK_FISHING_BAIT_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.wpeesaahsqcyym extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockFishingBaitHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.mbngejmgaafwuu.hwdvmeuaryqjan` | HUD module owner: SKYBLOCK_NETHER_BOSS_HUD | constant-pool id(s) SKYBLOCK_NETHER_BOSS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.mbngejmgaafwuu.hwdvmeuaryqjan extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockNetherBossHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.dxvotxuqoicrkj` | HUD id carrier: CLOCK | constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.dxvotxuqoicrkj extends szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.plhkechmpopcry { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.lbfhbdfepdciyu` | HUD id carrier: CLOCK | constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.lbfhbdfepdciyu extends szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.plhkechmpopcry { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.amsfkuujhrpqmt` | HUD module owner: SKYBLOCK_CROP_TRACKER_HUD | constant-pool id(s) SKYBLOCK_CROP_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.amsfkuujhrpqmt extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockCropTrackerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.bvhwrtmsdkwzqt` | HUD module owner: SKYBLOCK_GARDEN_PESTS | constant-pool id(s) SKYBLOCK_GARDEN_PESTS; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.bvhwrtmsdkwzqt extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockGardenPests.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.ibsyoxpomrjwqq` | HUD module owner: SKYBLOCK_VISITOR_TRACKER_HUD | constant-pool id(s) SKYBLOCK_VISITOR_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.ibsyoxpomrjwqq extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockVisitorTrackerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.mzncdgthgmalwd` | HUD module owner: SKYBLOCK_COMPOSTER_HUD | constant-pool id(s) SKYBLOCK_COMPOSTER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.mzncdgthgmalwd extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockComposterHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.naiwrrstecdyhv` | HUD module owner: SKYBLOCK_LOCK_MOUSE | constant-pool id(s) SKYBLOCK_LOCK_MOUSE; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.naiwrrstecdyhv extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockLockMouse.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.nsgaihukrwkwrx` | HUD module owner: ACTION_BAR, SKYBLOCK_FARMING_HUD | constant-pool id(s) ACTION_BAR, SKYBLOCK_FARMING_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.nsgaihukrwkwrx extends szqtukmelnhzeu.rryjgwqvmdohei { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.oekfbzhcxcggmd` | HUD module owner: SKYBLOCK_HARVEST_FEAST_TRACKER_HUD | constant-pool id(s) SKYBLOCK_HARVEST_FEAST_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.oekfbzhcxcggmd extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockHarvestFeastTrackerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qczdwbbohrolze` | HUD module owner: SKYBLOCK_VISITOR_SHOPPING_LIST_HUD | constant-pool id(s) SKYBLOCK_VISITOR_SHOPPING_LIST_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qczdwbbohrolze extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockVisitorShoppingListHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qecnlulmszqzny` | HUD module owner: SKYBLOCK_ANGLE_HUD | constant-pool id(s) SKYBLOCK_ANGLE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qecnlulmszqzny extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockAngleHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.rogvwmddsjxvnx` | HUD module owner: SKYBLOCK_VISITOR_HUD | constant-pool id(s) SKYBLOCK_VISITOR_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.rogvwmddsjxvnx extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockVisitorHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.swmmgpzsijffpi.exhlnuirrjqlnw` | HUD module owner: SKYBLOCK_SPEED_HUD | constant-pool id(s) SKYBLOCK_SPEED_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.swmmgpzsijffpi.exhlnuirrjqlnw extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockSpeedHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.dudiajzjfceuvm` | HUD module owner: SKYBLOCK_ARROW_POISON_HUD | constant-pool id(s) SKYBLOCK_ARROW_POISON_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.dudiajzjfceuvm extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockArrowPoisonHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.ylxgsqxouaptwj` | HUD module owner: SKYBLOCK_QUIVER_HUD | constant-pool id(s) SKYBLOCK_QUIVER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.ylxgsqxouaptwj extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockQuiverHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.zksuuztzoupvhj.ozdrujdpztbtlx` | HUD module owner: RADIO | constant-pool id(s) RADIO; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.zksuuztzoupvhj.ozdrujdpztbtlx extends szqtukmelnhzeu.rryjgwqvmdohei { | Radio.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.bsnoluhyiflmxu` | HUD module owner: SKYBLOCK_DUNGEON_MILESTONE_HUD | constant-pool id(s) SKYBLOCK_DUNGEON_MILESTONE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.bsnoluhyiflmxu extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockDungeonMilestoneHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.cyqnhgedewlasi` | HUD module owner: SKYBLOCK_LIVID_SOLVER_HUD | constant-pool id(s) SKYBLOCK_LIVID_SOLVER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.cyqnhgedewlasi extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockLividSolverHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.dyypsfvzpfshpx` | HUD module owner: SKYBLOCK_STORM_HUD | constant-pool id(s) SKYBLOCK_STORM_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.dyypsfvzpfshpx extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockStormHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ertxntcirhvppr` | HUD module owner: SKYBLOCK_INVINCIBILITY_HUD | constant-pool id(s) SKYBLOCK_INVINCIBILITY_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ertxntcirhvppr extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockInvincibilityHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.gwnazupuqagqkz` | HUD module owner: SKYBLOCK_DEATH_COUNTER_HUD | constant-pool id(s) SKYBLOCK_DEATH_COUNTER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.gwnazupuqagqkz extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockDeathCounterHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ibdocgqqjxiwml` | HUD module owner: SKYBLOCK_TERMINAL_STATUS | constant-pool id(s) SKYBLOCK_TERMINAL_STATUS; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ibdocgqqjxiwml extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockTerminalStatus.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.liaiwkoaaghtxk` | HUD module owner: SKYBLOCK_DUNGEON_TIMER | constant-pool id(s) SKYBLOCK_DUNGEON_TIMER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.liaiwkoaaghtxk extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockDungeonTimer.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ofpsdrhdslcjqc` | HUD module owner: SKYBLOCK_DRAGON_FEATURES | constant-pool id(s) SKYBLOCK_DRAGON_FEATURES; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ofpsdrhdslcjqc extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockDragonFeatures.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.qknajlmdivrwag` | HUD module owner: SKYBLOCK_TICK_TIMER_HUD | constant-pool id(s) SKYBLOCK_TICK_TIMER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.qknajlmdivrwag extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockTickTimerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.rdmtudizecvyaq` | HUD module owner: SKYBLOCK_SKELETON_HELMET_HUD | constant-pool id(s) SKYBLOCK_SKELETON_HELMET_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.rdmtudizecvyaq extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockSkeletonHelmetHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vciyatfvzadjxq` | HUD module owner: SKYBLOCK_FLOOR_FOUR | constant-pool id(s) SKYBLOCK_FLOOR_FOUR; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vciyatfvzadjxq extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockFloorFour.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vhktbwltmwcnpf` | HUD module owner: CLOCK, SKYBLOCK_DUNGEON_BLESSING_HUD | constant-pool id(s) CLOCK, SKYBLOCK_DUNGEON_BLESSING_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vhktbwltmwcnpf extends szqtukmelnhzeu.rryjgwqvmdohei { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.xdtinhnjyjrqox` | HUD module owner: SKYBLOCK_WITHER_HEALTH_HUD | constant-pool id(s) SKYBLOCK_WITHER_HEALTH_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.xdtinhnjyjrqox extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockWitherHealthHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ygttbimjsogwkl` | HUD module owner: SKYBLOCK_REVIVE_HUD | constant-pool id(s) SKYBLOCK_REVIVE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ygttbimjsogwkl extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockReviveHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.zoxsrinflgwvye` | HUD module owner: SKYBLOCK_DUNGEON_BREAKER | constant-pool id(s) SKYBLOCK_DUNGEON_BREAKER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.zoxsrinflgwvye extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockDungeonBreaker.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.findaumywtvhyo` | HUD module owner: SKYBLOCK_ENDERMAN_SLAYER | constant-pool id(s) SKYBLOCK_ENDERMAN_SLAYER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.findaumywtvhyo extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockEndermanSlayer.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.ltokdhmyhagsig` | HUD module owner: SKYBLOCK_BLAZE_SLAYER | constant-pool id(s) SKYBLOCK_BLAZE_SLAYER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.ltokdhmyhagsig extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockBlazeSlayer.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.amjagerxusceuf` | HUD module owner: SKYBLOCK_WHISPER_TRACKER_HUD | constant-pool id(s) SKYBLOCK_WHISPER_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.amjagerxusceuf extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockWhisperTrackerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.gxlaewmhlrtapm.hjwctchhcnylvh` | HUD module owner: SKYBLOCK_CAUGHT_CRITTERS_HUD | constant-pool id(s) SKYBLOCK_CAUGHT_CRITTERS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.gxlaewmhlrtapm.hjwctchhcnylvh extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockCaughtCrittersHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yttdgpnidrxwmv.kcchhnicmabhri` | HUD module owner: SKYBLOCK_DIANA_MOB_HUD | constant-pool id(s) SKYBLOCK_DIANA_MOB_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yttdgpnidrxwmv.kcchhnicmabhri extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockDianaMobHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.eobwptqaplefak` | HUD module owner: SKYBLOCK_SCATHA_TRACKER_HUD | constant-pool id(s) SKYBLOCK_SCATHA_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.eobwptqaplefak extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockScathaTrackerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.snhjrfqbxlynww` | HUD module owner: SKYBLOCK_CRYSTAL_HOLLOWS_MAP | constant-pool id(s) SKYBLOCK_CRYSTAL_HOLLOWS_MAP; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.snhjrfqbxlynww extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockCrystalHollowsMap.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xfbrvcxevufatl` | HUD module owner: SKYBLOCK_POWDER_TRACKER_HUD | constant-pool id(s) SKYBLOCK_POWDER_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xfbrvcxevufatl extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockPowderTrackerHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xxkeidoxkjoczm` | HUD module owner: SKYBLOCK_GEMSTONE_PROFIT | constant-pool id(s) SKYBLOCK_GEMSTONE_PROFIT; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xxkeidoxkjoczm extends szqtukmelnhzeu.rryjgwqvmdohei { | SkyblockGemstoneProfit.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.axeqpyaqsljwal.nouuaivuaexgwj.ppqpkgibrfyrmg` | HUD id carrier: ACTION_BAR | constant-pool id(s) ACTION_BAR; public final class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.axeqpyaqsljwal.nouuaivuaexgwj.ppqpkgibrfyrmg extends java.lang.Enum<szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.axeqpyaqsljwal.nouuaivuaexgwj.ppqpkgibrfyrmg> { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.pduoqonmrtcths.yvtumgakzseqsc.hlcexuntkgmufg.gszwvrewmuovbb` | HUD id carrier: FPS | constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.pduoqonmrtcths.yvtumgakzseqsc.hlcexuntkgmufg.gszwvrewmuovbb extends szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.pduoqonmrtcths.yvtumgakzseqsc.xuwbhxunufpulj { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.ytzpnaatbsbjhg.qmwzjoytbdprxn.kfmskmhwpjihya` | HUD id carrier: CLOCK | constant-pool id(s) CLOCK; public final class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.ytzpnaatbsbjhg.qmwzjoytbdprxn.kfmskmhwpjihya extends java.lang.Enum<szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.ytzpnaatbsbjhg.qmwzjoytbdprxn.kfmskmhwpjihya> { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.qcrcmopeamtfml.emdvhuqjijhozs.vphmqaykuhhfge` | HUD id carrier: ACTION_BAR | constant-pool id(s) ACTION_BAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.qcrcmopeamtfml.emdvhuqjijhozs.vphmqaykuhhfge extends lqsdfpiyuvohnv.ykxxfxsdrevkdq { | ActionBar.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ikyhayuwskuacp.ycmnnbdinlrmdb` | HUD module owner: REACH_DISPLAY | constant-pool id(s) REACH_DISPLAY; public class szqtukmelnhzeu.nfqkzzifmvsonp.ikyhayuwskuacp.ycmnnbdinlrmdb extends szqtukmelnhzeu.rryjgwqvmdohei { | ReachDisplay.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ilsmdzftggkrtu.hadjrtjisvdgqk` | HUD module owner: FPS | constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.ilsmdzftggkrtu.hadjrtjisvdgqk extends szqtukmelnhzeu.rryjgwqvmdohei { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.jojkonqtojdptz.twqtqippfmptdf` | HUD module owner: ITEM_TRACKER | constant-pool id(s) ITEM_TRACKER; public class szqtukmelnhzeu.nfqkzzifmvsonp.jojkonqtojdptz.twqtqippfmptdf extends szqtukmelnhzeu.rryjgwqvmdohei { | ItemTracker.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.jzgzmfwljrgbaq.deipurofucbldj` | HUD module owner: CLOCK | constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.jzgzmfwljrgbaq.deipurofucbldj extends szqtukmelnhzeu.rryjgwqvmdohei { | Clock.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.kcafpybarszhjn.hvlmqfirnfitgs` | HUD module owner: TOGGLE_SNEAK_HUD_CHILD | constant-pool id(s) TOGGLE_SNEAK_HUD_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.kcafpybarszhjn.hvlmqfirnfitgs extends szqtukmelnhzeu.rryjgwqvmdohei { | ToggleSneakHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.kevyywnskfndlr.ebukhhqzgxfotw` | HUD module owner: SERVER_ADDRESS | constant-pool id(s) SERVER_ADDRESS; public class szqtukmelnhzeu.nfqkzzifmvsonp.kevyywnskfndlr.ebukhhqzgxfotw extends szqtukmelnhzeu.rryjgwqvmdohei { | ServerAddress.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.knmklfyteoyfwy.boglqosobphnuj` | HUD module owner: DIRECTION_HUD | constant-pool id(s) DIRECTION_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.knmklfyteoyfwy.boglqosobphnuj extends szqtukmelnhzeu.rryjgwqvmdohei implements bhpewoijxhvutg.qzmwfojdxldbqb.qrqxczmjrulwhu$ildxcacyokasui { | DirectionHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.lobxkaimrkmfyh.atxgmroisokfuu` | HUD module owner: DAY_COUNTER | constant-pool id(s) DAY_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.lobxkaimrkmfyh.atxgmroisokfuu extends szqtukmelnhzeu.rryjgwqvmdohei { | DayCounter.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.mcbprrhorsyjvs.qbktdjeawytlvh` | HUD module owner: CPS, KEYSTROKES | constant-pool id(s) CPS, KEYSTROKES; public class szqtukmelnhzeu.nfqkzzifmvsonp.mcbprrhorsyjvs.qbktdjeawytlvh extends szqtukmelnhzeu.rryjgwqvmdohei { | Cps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.nhaqkwuvqwyubv.mgrcfmypzbujdx` | HUD module owner: MEMORY | constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.nhaqkwuvqwyubv.mgrcfmypzbujdx extends szqtukmelnhzeu.rryjgwqvmdohei { | Memory.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.ogfqushcdmvqdh.sbatrrddxlyhkw.eghptkqqagqmnc` | HUD module owner: ARMORSTATUS_PROTECTION_CHILD | constant-pool id(s) ARMORSTATUS_PROTECTION_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.ogfqushcdmvqdh.sbatrrddxlyhkw.eghptkqqagqmnc extends szqtukmelnhzeu.rryjgwqvmdohei { | ArmorstatusProtection.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ldapfgvjaytxgm` | HUD module owner: HYPIXEL_TPS | constant-pool id(s) HYPIXEL_TPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ldapfgvjaytxgm extends szqtukmelnhzeu.rryjgwqvmdohei { | HypixelTps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.phthzboijltadx.tqtvufchfjvpzy` | HUD module owner: PING_HUD | constant-pool id(s) PING_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.phthzboijltadx.tqtvufchfjvpzy extends szqtukmelnhzeu.rryjgwqvmdohei { | PingHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.pzmbdqqofajdgd.agzsgpstemgnos.kylmssshnybner` | HUD module owner: REPLAYMOD_RECORDING_INDICATOR_CHILD | constant-pool id(s) REPLAYMOD_RECORDING_INDICATOR_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.pzmbdqqofajdgd.agzsgpstemgnos.kylmssshnybner extends szqtukmelnhzeu.rryjgwqvmdohei { | ReplayModRecordingIndicator.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.qkketbrlpwmoqh.wtttmiwgyjpvdi` | HUD module owner: ATTACK_INDICATOR | constant-pool id(s) ATTACK_INDICATOR; public class szqtukmelnhzeu.nfqkzzifmvsonp.qkketbrlpwmoqh.wtttmiwgyjpvdi extends szqtukmelnhzeu.rryjgwqvmdohei { | AttackIndicator.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mkwnchgicbppdl` | HUD module owner: TOTEM_ANIMATION_OVERLAY_CHILD | constant-pool id(s) TOTEM_ANIMATION_OVERLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mkwnchgicbppdl extends szqtukmelnhzeu.rryjgwqvmdohei { | OverlayTotemAnimation.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mlxdwczowfzavm` | HUD module owner: TOTEM_ANIMATION_OVERLAY_CHILD | constant-pool id(s) TOTEM_ANIMATION_OVERLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mlxdwczowfzavm extends szqtukmelnhzeu.rryjgwqvmdohei { | OverlayTotemAnimation.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.sptyvufvqlakkf.taikdofidwjfgo` | HUD module owner: COMBO | constant-pool id(s) COMBO; public class szqtukmelnhzeu.nfqkzzifmvsonp.sptyvufvqlakkf.taikdofidwjfgo extends szqtukmelnhzeu.rryjgwqvmdohei { | Combo.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.svnzxomkyfcljg.dzfuzqaqfcwfjm` | HUD module owner: TOTEM_COUNTER_HUD_CHILD | constant-pool id(s) TOTEM_COUNTER_HUD_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.svnzxomkyfcljg.dzfuzqaqfcwfjm extends szqtukmelnhzeu.rryjgwqvmdohei { | TotemCounterHud.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.swcrpyqofshfpj.qljfkeophvctkx` | HUD module owner: MINIMAP | constant-pool id(s) MINIMAP; public class szqtukmelnhzeu.nfqkzzifmvsonp.swcrpyqofshfpj.qljfkeophvctkx extends szqtukmelnhzeu.rryjgwqvmdohei { | Minimap.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.synckasigeeemw.wjmcbencrjuuwo` | HUD module owner: CPS | constant-pool id(s) CPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.synckasigeeemw.wjmcbencrjuuwo extends szqtukmelnhzeu.rryjgwqvmdohei { | Cps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.tbkqvzopesfmsl.pitjymrlvsqfbn` | HUD module owner: TITLES | constant-pool id(s) TITLES; public class szqtukmelnhzeu.nfqkzzifmvsonp.tbkqvzopesfmsl.pitjymrlvsqfbn extends szqtukmelnhzeu.rryjgwqvmdohei { | Titles.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.delncmnowumjlp.mmamdnxmsgtpwr` | HUD module owner: HYPIXEL_BEDWARS_TIMERS_CHILD_HUD | constant-pool id(s) HYPIXEL_BEDWARS_TIMERS_CHILD_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.delncmnowumjlp.mmamdnxmsgtpwr extends szqtukmelnhzeu.rryjgwqvmdohei { | HypixelBedwarsTimers.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.irzbviipztvabm.dwvnijsfxkhkkd` | HUD module owner: HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD | constant-pool id(s) HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.irzbviipztvabm.dwvnijsfxkhkkd extends szqtukmelnhzeu.rryjgwqvmdohei { | HypixelBedwarsTeamDisplay.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.jszsmsekdyevcq.bcbjuyhlmmxept` | HUD module owner: HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD | constant-pool id(s) HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.jszsmsekdyevcq.bcbjuyhlmmxept extends szqtukmelnhzeu.rryjgwqvmdohei { | HypixelBedwarsUpgradeDisplay.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.uiyweebetwilcg` | HUD module owner: HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD, HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD | constant-pool id(s) HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD, HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.uiyweebetwilcg extends szqtukmelnhzeu.rryjgwqvmdohei { | HypixelBedwarsUpgradeDisplay.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.arxgatmzeleccy` | HUD module owner: MEMORY | constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.arxgatmzeleccy extends szqtukmelnhzeu.rryjgwqvmdohei { | Memory.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.grayobsyivyihu` | HUD module owner: FPS, MEMORY | constant-pool id(s) FPS, MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.grayobsyivyihu extends szqtukmelnhzeu.rryjgwqvmdohei implements szqtukmelnhzeu.bxnpicdzzudabz.pcizpudaiziexa { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.iecblwailxjswk.tehdqgbmtgrrpj` | HUD id carrier: FPS | constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.iecblwailxjswk.tehdqgbmtgrrpj extends szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.iecblwailxjswk.acdeetoeyypwzf { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mwmzunbarpkpsn` | HUD id carrier: FPS | constant-pool id(s) FPS; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mwmzunbarpkpsn { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mzxiyamerwloip` | HUD id carrier: FPS, MEMORY | constant-pool id(s) FPS, MEMORY; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mzxiyamerwloip extends java.lang.Enum<szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mzxiyamerwloip> implements muykmylajrcgzz.zjwodbnplscerm { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.dbqkebwrxnhhso` | HUD module owner: HUD_DEBUG | constant-pool id(s) HUD_DEBUG; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.dbqkebwrxnhhso extends szqtukmelnhzeu.rryjgwqvmdohei { | HudDebug.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.fonbvtttpykhdh.iphtbspoiwuzfe` | HUD id carrier: FPS | constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.fonbvtttpykhdh.iphtbspoiwuzfe implements ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.eyqxftpisseelx { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.szkocemrjcbvoi.qefqzqkqlftzai.jlkmzfifdlyahi` | HUD id carrier: MEMORY | constant-pool id(s) MEMORY; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.szkocemrjcbvoi.qefqzqkqlftzai.jlkmzfifdlyahi implements szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.szkocemrjcbvoi.qefqzqkqlftzai.tkhhklrotkuxgj { | Memory.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.ubimdszgqpkiyp` | HUD module owner: FPS | constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.ubimdszgqpkiyp extends szqtukmelnhzeu.rryjgwqvmdohei { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.bisxavgzogrewy` | HUD id carrier: MEMORY | constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.bisxavgzogrewy extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo { | Memory.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.lckzoaruqrivtm` | HUD id carrier: MEMORY | constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.lckzoaruqrivtm extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo implements szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo$smjqcrzbfgerpf { | Memory.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.pmnoftnfozimea` | HUD id carrier: MEMORY | constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.pmnoftnfozimea extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo implements szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo$smjqcrzbfgerpf { | Memory.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.auifyuomnayymr` | HUD id carrier: WAILA | constant-pool id(s) WAILA; class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.auifyuomnayymr extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.pqcrnhfxhxjvxt implements szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bwainoyaigqbtg.akxyimhuafiwal$mocywcuytqzdcu { | Waila.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.sznghrefugzsnw.wyawujdxxdrfom` | HUD id carrier: MEMORY | constant-pool id(s) MEMORY; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.sznghrefugzsnw.wyawujdxxdrfom { | Memory.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ydkhvujnxchxas` | HUD module owner: COSMETIC_DEBUG_MOD | constant-pool id(s) COSMETIC_DEBUG_MOD; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ydkhvujnxchxas extends szqtukmelnhzeu.rryjgwqvmdohei { | CosmeticDebugMod.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fyqbehzsjtummo` | HUD module owner: FPS | constant-pool id(s) FPS; public abstract class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fyqbehzsjtummo extends szqtukmelnhzeu.rryjgwqvmdohei { | Fps.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fysgjolgimeecb` | HUD module owner: TURBO_RENDERING_DEBUG_MOD | constant-pool id(s) TURBO_RENDERING_DEBUG_MOD; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fysgjolgimeecb extends szqtukmelnhzeu.rryjgwqvmdohei { | TurboRenderingDebugMod.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.sabbwwrjswxkby` | HUD module owner: SCOREBOARD | constant-pool id(s) SCOREBOARD; public class szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.sabbwwrjswxkby extends szqtukmelnhzeu.rryjgwqvmdohei { | Scoreboard.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.tghhlqieofvrpb.sbuuqxqccermmc` | HUD id carrier: SCOREBOARD | constant-pool id(s) SCOREBOARD; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.tghhlqieofvrpb.sbuuqxqccermmc extends java.lang.Enum<szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.tghhlqieofvrpb.sbuuqxqccermmc> implements muykmylajrcgzz.zjwodbnplscerm { | Scoreboard.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.wniwydwpjfymaa.nxgtkwgckiuzca` | HUD module owner: AUDIO_SUBTITLES | constant-pool id(s) AUDIO_SUBTITLES; public class szqtukmelnhzeu.nfqkzzifmvsonp.wniwydwpjfymaa.nxgtkwgckiuzca extends szqtukmelnhzeu.rryjgwqvmdohei { | AudioSubtitles.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.sttblyxwbmcwpp` | HUD id carrier: WAILA | constant-pool id(s) WAILA; public class szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.sttblyxwbmcwpp { | Waila.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.wyzkyfrnfymfdg` | HUD id carrier: WAILA | constant-pool id(s) WAILA; public class szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.wyzkyfrnfymfdg { | Waila.java | [INFERRED] |
| `szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.gndpksscojhwor` | HUD module owner: WAILA | constant-pool id(s) WAILA; public class szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.gndpksscojhwor extends szqtukmelnhzeu.rryjgwqvmdohei implements szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bwainoyaigqbtg.akxyimhuafiwal$mocywcuytqzdcu { | Waila.java | [INFERRED] |
| `ui.adqgroibudgrny` | HUD id carrier: CLOCK | constant-pool id(s) CLOCK; public final class ui.adqgroibudgrny extends java.lang.Enum<ui.adqgroibudgrny> { | Clock.java | [INFERRED] |
| `ui.osr.kmhsznsyrakkbi` | HUD id carrier: RADIO | constant-pool id(s) RADIO; public final class ui.osr.kmhsznsyrakkbi extends java.lang.Enum<ui.osr.kmhsznsyrakkbi> { | Radio.java | [INFERRED] |
| `xaoehfjlvlvess.wfdydhzzpdzkmp.mgdgpajtseises` | HUD id carrier: FPS | constant-pool id(s) FPS; public final class xaoehfjlvlvess.wfdydhzzpdzkmp.mgdgpajtseises implements xaoehfjlvlvess.otbknmumlxhowo { | Fps.java | [INFERRED] |
| `zbyormkebtwscz.jlwjtrrmspauos.ubzvoqyswzngpg.sjstjpkradtxsk.zvpyaeqnubkhtz.emsosneolhxmcv.yqdqsckmvimeqc` | HUD id carrier: CLOCK | constant-pool id(s) CLOCK; public final class zbyormkebtwscz.jlwjtrrmspauos.ubzvoqyswzngpg.sjstjpkradtxsk.zvpyaeqnubkhtz.emsosneolhxmcv.yqdqsckmvimeqc extends java.lang.Enum<zbyormkebtwscz.jlwjtrrmspauos.ubzvoqyswzngpg.sjstjpkradtxsk.zvpyaeqnubkhtz.emsosneolhxmcv.yqdqsckmvimeqc> { | Clock.java | [INFERRED] |

## Counts

| Metric | Value |
|---|---:|
| Classes mapped | 240 |
| High confidence [LOCAL] | 30 |
| Medium confidence [INFERRED], extends a HUD base/interface | 111 |
| Low confidence [INFERRED], id constant only | 99 |
| Classes decompiled | 0 (all classified from headers and constant pools) |
| HUD module ids given an owning class | 99 |

Negative findings: `TypedHudRowLayout` does not exist in the jar (the layout is `HudRowLayout` / `lnkltnprczmdlt` structural match); most element owners are inner classes, so the same module id appears in an outer owner and in registry aggregators. Registry aggregators (`wlyizrobmjjeup`, `buenvifhuzgdnr`, `wotaeivrlixitu`) are mapped once as registries, not expanded into 100 element rows.

## JSON index

```json
[
    {
        "obf":  "fffhzjqphggrtu",
        "role":  "HUD element base: anchor + offset, scale option, rounded corners, 2D render hook",
        "evidence":  "implements qmxysybkamgmac; fields pvwphlfjzuztll anchor, x/y, scale; methods setScale/getScale/nhqgtclquvcaud (corner radius)",
        "reversal":  "HudElementBase",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "qmxysybkamgmac",
        "role":  "HUD element interface: size, position, scale, render contract",
        "evidence":  "extends hfxzeslmarxmyn,dbbwkvcuhzvwem,nlsjhkzigxdwde; getWidth/getHeight/getX/getY/setScale/medjksdegoufvr",
        "reversal":  "MovableHudElement",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "pvwphlfjzuztll",
        "role":  "HUD anchor enum + origin and scale-pivot maths",
        "evidence":  "enum TOP_LEFT..BOTTOM_RIGHT implements zjwodbnplscerm; PAD; BOTTOM_CENTER_REACH; anchorOriginX/Y; scalePivotX/Y; edgeRateX",
        "reversal":  "HudAnchor",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "zrdnggrxntpeoa",
        "role":  "Typed HUD renderer: background, border, text rows, typed options",
        "evidence":  "extends fffhzjqphggrtu; 8px and 16px constants; colour options; inner codecs otcooupckvqgty; prjtjijvwboibk/kbwxtgfiycztmf",
        "reversal":  "TypedHudRenderer",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "ervtdafitiwape",
        "role":  "Panel occlusion and clipping engine for background/border drawing",
        "evidence":  "static rect caches; gzevfshyczmaxf/acpbkmmvjuxyzd/tewufobrvkprfa; Record clip rects",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "ijesvhwlvbtksz",
        "role":  "Chroma declaration tracker per frame",
        "evidence":  "static Set; begin/aemptqmiqviwpk/cudssblvuyhdaa/skyqchdgvuierf",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "pzcrjembbczauf",
        "role":  "HUD size model: min/current/max width and height",
        "evidence":  "minWidth/width/maxWidth/height fields; static ldyzgoplpoaqcn; getWidth/getMaxWidth",
        "reversal":  "HudSize",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "mllgjvmcryyjqj",
        "role":  "HUD geometry, rounding and scale maths + font handle",
        "evidence":  "static rounding/scaling helpers; FontRenderer field",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "lnkltnprczmdlt",
        "role":  "Multi-line HUD renderer over a list of lines",
        "evidence":  "extends fffhzjqphggrtu; List\u003ckdfwywzanglnoz\u003e; abstract bsfhwogaauotwv; neiozdvqtnmigd",
        "reversal":  "HudRowLayout (structural)",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "yibiagxnxgzfgz",
        "role":  "HUD component base with content and padding factories",
        "evidence":  "extends fffhzjqphggrtu; content/padding mgpgbcoxvxxssq fields; static factories ofrtqcohsmcdrm/dtkmupsrbtbiyt/apsjcdrhtejysi",
        "reversal":  "PaddedHudComponent / BackgroundHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "qeziseormlwclu",
        "role":  "Interactive HUD element contract (hit test, edit, char input)",
        "evidence":  "isEditing; ywubloiwzeihzf(float,float,int); goodcbxdxgkoek(char,...); hvboeqlpynowop/aamubrkcufmjwt",
        "reversal":  "MovableHudElementImpl",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "brqnjztxjemctl",
        "role":  "Orientation enum for HUD rows",
        "evidence":  "enum VERTICAL/HORIZONTAL implements zjwodbnplscerm",
        "reversal":  "HudRowAlignment",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fzhjivamyksfoz",
        "role":  "HUD text alignment enum",
        "evidence":  "enum implements zjwodbnplscerm",
        "reversal":  "HudAlignment",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "nrrlgkkkxmqipu",
        "role":  "Tri-state HUD visibility condition enum",
        "evidence":  "ANY/TRUE/FALSE; isConditional/isTrue/isFalse/orDefault",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "nrrlgkkkxmqipu$xatwocsnvoeauq",
        "role":  "Condition abstraction",
        "evidence":  "abstract ngnmmpvkesrmvu(); static igvozcmsludnzx",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "nrrlgkkkxmqipu$fxhssxjffufezs",
        "role":  "Typed condition base",
        "evidence":  "extends xatwocsnvoeauq; abstract gmrwtavunhkleg(T)",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "nrrlgkkkxmqipu$pfuwrysdwywqxe",
        "role":  "Function-backed condition",
        "evidence":  "extends fxhssxjffufezs; Function\u003cT,Boolean\u003e",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "nrrlgkkkxmqipu$sbuvylheqcecnx",
        "role":  "BooleanSupplier-backed condition",
        "evidence":  "extends xatwocsnvoeauq; BooleanSupplier",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "dfpboechwsanxo",
        "role":  "Visibility predicate registry",
        "evidence":  "static List\u003cBooleanSupplier\u003e; ibnqbbvyndapah/cnvshlvwxtwznm",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "yuukmisiqcsgmu",
        "role":  "Four-slot HUD condition set",
        "evidence":  "four xatwocsnvoeauq fields; per-slot getters; static kuclqcstuizvpd",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "yuukmisiqcsgmu$vmrrdymnhtenzg",
        "role":  "Condition set builder",
        "evidence":  "static kuclqcstuizvpd()",
        "reversal":  "HudConditionSet",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "pcizpudaiziexa",
        "role":  "Text builder helper",
        "evidence":  "default methods appending to StringBuilder",
        "reversal":  "HudLine (builder)",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "oiqbbrmbrchonp",
        "role":  "Codec type token used by zrdnggrxntpeoa$7",
        "evidence":  "plain class",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "usyidqymlbvgki",
        "role":  "HUD text line model",
        "evidence":  "font field and text accessors",
        "reversal":  "HudLine",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "dndpfavewpbpel",
        "role":  "Marker interface",
        "evidence":  "no members",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$otcooupckvqgty",
        "role":  "Typed value codec for the renderer",
        "evidence":  "interface tczlhmgjmcaljy/slctjzsirwsric/lsuiwnbjpnijll/lbzzinmzhlmhtt",
        "reversal":  "HudRowElement",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$5",
        "role":  "String codec",
        "evidence":  "implements otcooupckvqgty\u003cString\u003e",
        "reversal":  "HudRowElement",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$6",
        "role":  "Adventure Component codec",
        "evidence":  "implements otcooupckvqgty\u003cComponent\u003e",
        "reversal":  "HudRowElement",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$1",
        "role":  "Renderer variant",
        "evidence":  "extends zrdnggrxntpeoa\u003cT\u003e",
        "reversal":  "TypedHudRenderer variant",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$2",
        "role":  "Renderer variant",
        "evidence":  "extends zrdnggrxntpeoa\u003cT\u003e",
        "reversal":  "TypedHudRenderer variant",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$3",
        "role":  "Renderer variant",
        "evidence":  "extends zrdnggrxntpeoa\u003cT\u003e",
        "reversal":  "TypedHudRenderer variant",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$4",
        "role":  "Renderer variant",
        "evidence":  "extends zrdnggrxntpeoa\u003cT\u003e",
        "reversal":  "TypedHudRenderer variant",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$7",
        "role":  "Codec for oiqbbrmbrchonp",
        "evidence":  "implements otcooupckvqgty\u003coiqbbrmbrchonp\u003e",
        "reversal":  "HudRowElement",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zrdnggrxntpeoa$8",
        "role":  "Enum switch map",
        "evidence":  "holds int[] switch table",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mgpgbcoxvxxssq",
        "role":  "HUD component interface",
        "evidence":  "getWidth/getHeight/clearCache/pxogwbkaprflgl",
        "reversal":  "HudComponent",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "fpqywwyqyukyvd.zwphpseiqiiyrq",
        "role":  "Fluent HUD component base",
        "evidence":  "implements mgpgbcoxvxxssq",
        "reversal":  "HudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.ptgriuwispdykd",
        "role":  "Delegating component base",
        "evidence":  "wraps mgpgbcoxvxxssq in tkiyminjfjbeno",
        "reversal":  "HudComponentDecorator",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.fwcrsetdqrishl",
        "role":  "Cached value supplier",
        "evidence":  "supplier field; get/clearCache/xoxpkntnjjtkuy",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "fpqywwyqyukyvd.izlzbmjpbotreu",
        "role":  "Render context: font, alignment, scale, coordinates, lines",
        "evidence":  "FontRenderer, alignment enum, scale, double x/y, List\u003cComponent\u003e",
        "reversal":  "HudRenderContext",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc",
        "role":  "Row/group layout component",
        "evidence":  "implements mgpgbcoxvxxssq; vertical flag; alignment enum; child list",
        "reversal":  "HudRowLayout",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc$wbuahlpwnsikla",
        "role":  "Row alignment enum",
        "evidence":  "enum",
        "reversal":  "HudRowAlignment",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc$euyrvfybctwqdq",
        "role":  "Row layout accessor",
        "evidence":  "extends zwphpseiqiiyrq\u003c...\u003e",
        "reversal":  "HudRowLayout",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.hrowrdzqebyrcc$lhcetspohcbgjb",
        "role":  "Row layout child component",
        "evidence":  "implements mgpgbcoxvxxssq",
        "reversal":  "HudRowLayout",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.cmqwjjvbxjzsrd",
        "role":  "Boolean HUD component",
        "evidence":  "fwcrsetdqrishl\u003cBoolean\u003e",
        "reversal":  "ToggleHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.zhdywrxvrdzimk",
        "role":  "Text/list/click HUD component",
        "evidence":  "List\u003cComponent\u003e; Runnable click handlers",
        "reversal":  "TextHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.nehuzaaisbslon",
        "role":  "Text style and format component",
        "evidence":  "String/Double/Boolean/colour suppliers",
        "reversal":  "TextHudRow",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.wfhaqnwpqntctf",
        "role":  "Spacer HUD component",
        "evidence":  "empty fluent subclass",
        "reversal":  "SpacerHudRow",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.iprnyeweyalyiw",
        "role":  "Scrollable HUD component",
        "evidence":  "scroll offset and resetScroll",
        "reversal":  "ScrollableHudComponent",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.dystvcbqyprrno",
        "role":  "Font/icon HUD component",
        "evidence":  "Font field and int supplier",
        "reversal":  "TextHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.kdznrtdgepnncp",
        "role":  "Item stack HUD component",
        "evidence":  "item stack supplier",
        "reversal":  "ItemStackHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.tehzirshlmagii",
        "role":  "Texture/image HUD component",
        "evidence":  "implements mgpgbcoxvxxssq",
        "reversal":  "TextureHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.pktpyroafeqzyo",
        "role":  "Placeholder HUD component",
        "evidence":  "extends zwphpseiqiiyrq",
        "reversal":  "PlaceholderHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mezurqhzaimjso.blpwrhvbzmlrsp",
        "role":  "Component with a component capability",
        "evidence":  "implements mpmixqpvgplyme.jypvotxubclumm",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.mpmixqpvgplyme.jypvotxubclumm",
        "role":  "Component capability marker",
        "evidence":  "interface",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.zyeggrhnhtmljt.sqlaugeitxrwmg",
        "role":  "Two-column HUD component",
        "evidence":  "extends ptgriuwispdykd",
        "reversal":  "TwoColumnHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fpqywwyqyukyvd.zyeggrhnhtmljt.dsjefocvbgtdae",
        "role":  "Toggle HUD component",
        "evidence":  "extends ptgriuwispdykd",
        "reversal":  "ToggleHudComponent",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "cwsdtuoplgpgnr.gicvkbpdmuwwmv",
        "role":  "HUD component settings widget base",
        "evidence":  "extends yibiagxnxgzfgz; colour option fields; abstract mgpgbcoxvxxssq vepieqdsxafjxg; gtuwinhsybhgkc",
        "reversal":  "HudComponentSettings",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "rryjgwqvmdohei",
        "role":  "HUD module base class",
        "evidence":  "every mapped element owner extends it; module id and hud element list",
        "reversal":  "LunarMod (hud module base)",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "kflpdlsnedgziu.xwwnkvlikgyops.wlyizrobmjjeup",
        "role":  "HUD module registry (23 id constants)",
        "evidence":  "constant-pool ids FPS,CPS,COORDINATES,KEYSTROKES,SCOREBOARD,...",
        "reversal":  "HudElementRegistryImpl",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "kflpdlsnedgziu.xwwnkvlikgyops.wlyizrobmjjeup$xivsfwnsnrfyxg",
        "role":  "Secondary HUD registry (27 id constants)",
        "evidence":  "ids TOGGLE_SNEAK_HUD_CHILD,...SKYBLOCK_DUNGEON_TIMER",
        "reversal":  "HudElementRegistryImpl",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "kflpdlsnedgziu.cqxqkllrosqdvj.buenvifhuzgdnr",
        "role":  "HUD registry / settings aggregator (24 id constants)",
        "evidence":  "ids FPS,CPS,KEYSTROKES,COORDINATES,...ATTACK_INDICATOR",
        "reversal":  "HudElementRegistryImpl",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.ymcojylhbgyccw",
        "role":  "Mod manager and mods.json owner",
        "evidence":  "hwpdpvggmueads() returns \"mods.json\"",
        "reversal":  "ModManager",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "vahllbxkllsmdw.rdlpmogbrpgzma",
        "role":  "Mod-list grid that assigns panelIndex",
        "evidence":  "grid cell -\u003e panelIndex",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "vahllbxkllsmdw.feomieedcqcsmp",
        "role":  "panelIndex de-duplication and dense renumbering",
        "evidence":  "-",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "muykmylajrcgzz.tywpacxvzklnav",
        "role":  "Colour option: ARGB value + chroma flag + speed + type",
        "evidence":  "nested lkuaegqtgsdyle; used by every HUD colour option",
        "reversal":  "ColorOption",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp",
        "role":  "HUD settings carrier for BOSSBAR/ACTION_BAR/SCOREBOARD",
        "evidence":  "id constants only",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qmkwyeyntufqrx",
        "role":  "HUD settings carrier for SCOREBOARD/ITEM_COUNTER/DIRECTION_HUD",
        "evidence":  "id constants only",
        "reversal":  "-",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.ifirnvugklvfem",
        "role":  "HUD editor widget: hit test, selection, drag, snap, undo, handles",
        "evidence":  "qzbjnrdyqowzlg/hnvmqcsayzoqgi/opnwgmyvprqpur/cdmcfjjdugdpnb; 8px handle; 50-step undo",
        "reversal":  "HudEditorWidget",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.dykyhzwcbyeqzz",
        "role":  "HUD editor screen host",
        "evidence":  "extends zgwgfzqpddrsea; kyutmjznbhychp() returns HUD_EDITOR",
        "reversal":  "HudEditorScreen",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.bxqmrbymfyrtov",
        "role":  "Editor element wrapper implementation",
        "evidence":  "delegates to qmxysybkamgmac",
        "reversal":  "MovableHudElementImpl",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.nwzrpnlopcbeqi",
        "role":  "Editor element enumerator",
        "evidence":  "hrkwungyvlkwtq enumerates enabled modules with a hud element",
        "reversal":  "HudElementRegistryImpl",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.cskjxxxizavugn",
        "role":  "Editor command sink (save, settings, disable)",
        "evidence":  "-",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.yqirvmlhnjicmk",
        "role":  "Scale-handle state: pivot and drag delta",
        "evidence":  "update computes rounded scale",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.hrcmlocdngdbol",
        "role":  "Editor wrapper interface",
        "evidence":  "-",
        "reversal":  "HudComponentWrapper",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.caelilrkygjgvv",
        "role":  "Editor wrapper implementation",
        "evidence":  "-",
        "reversal":  "HudComponentWrapper",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.tpsrxsarvphqvy",
        "role":  "Editor element list model",
        "evidence":  "-",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.mcdtemauvkmiia",
        "role":  "Scale-handle state (pivot, drag delta)",
        "evidence":  "-",
        "reversal":  "-",
        "confidence":  "LOCAL"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qmkwyeyntufqrx",
        "role":  "HUD id carrier: SCOREBOARD, ITEM_COUNTER, DIRECTION_HUD",
        "evidence":  "constant-pool id(s) SCOREBOARD, ITEM_COUNTER, DIRECTION_HUD; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qmkwyeyntufqrx implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "Scoreboard.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp",
        "role":  "HUD id carrier: BOSSBAR, ACTION_BAR, SCOREBOARD",
        "evidence":  "constant-pool id(s) BOSSBAR, ACTION_BAR, SCOREBOARD; public final class fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp extends java.lang.Enum\u003cfezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gkyexjzgalwemp\u003e {",
        "reversal":  "Bossbar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.pbhhjjzzsnydah",
        "role":  "HUD id carrier: GECKOLIB_DEBUG_MOD, COMPANION_DEBUG",
        "evidence":  "constant-pool id(s) GECKOLIB_DEBUG_MOD, COMPANION_DEBUG; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.pbhhjjzzsnydah implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "GeckolibDebugMod.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.djvarccbcflkgs",
        "role":  "HUD module owner: ACTION_BAR, SKYBLOCK_SKILL_GLOBE_HUD",
        "evidence":  "constant-pool id(s) ACTION_BAR, SKYBLOCK_SKILL_GLOBE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.djvarccbcflkgs extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mzxiyamerwloip",
        "role":  "HUD id carrier: FPS, MEMORY",
        "evidence":  "constant-pool id(s) FPS, MEMORY; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mzxiyamerwloip extends java.lang.Enum\u003cszqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mzxiyamerwloip\u003e implements muykmylajrcgzz.zjwodbnplscerm {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.nsgaihukrwkwrx",
        "role":  "HUD module owner: ACTION_BAR, SKYBLOCK_FARMING_HUD",
        "evidence":  "constant-pool id(s) ACTION_BAR, SKYBLOCK_FARMING_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.nsgaihukrwkwrx extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.grayobsyivyihu",
        "role":  "HUD module owner: FPS, MEMORY",
        "evidence":  "constant-pool id(s) FPS, MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.grayobsyivyihu extends szqtukmelnhzeu.rryjgwqvmdohei implements szqtukmelnhzeu.bxnpicdzzudabz.pcizpudaiziexa {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.mcbprrhorsyjvs.qbktdjeawytlvh",
        "role":  "HUD module owner: CPS, KEYSTROKES",
        "evidence":  "constant-pool id(s) CPS, KEYSTROKES; public class szqtukmelnhzeu.nfqkzzifmvsonp.mcbprrhorsyjvs.qbktdjeawytlvh extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Cps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.uiyweebetwilcg",
        "role":  "HUD module owner: HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD, HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD",
        "evidence":  "constant-pool id(s) HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD, HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.uiyweebetwilcg extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "HypixelBedwarsUpgradeDisplay.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.ucqotzxpmhzuom",
        "role":  "HUD module owner: ACTION_BAR, SKYBLOCK_SKILL_PROGRESS_HUD",
        "evidence":  "constant-pool id(s) ACTION_BAR, SKYBLOCK_SKILL_PROGRESS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.ucqotzxpmhzuom extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vhktbwltmwcnpf",
        "role":  "HUD module owner: CLOCK, SKYBLOCK_DUNGEON_BLESSING_HUD",
        "evidence":  "constant-pool id(s) CLOCK, SKYBLOCK_DUNGEON_BLESSING_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vhktbwltmwcnpf extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.kymyzycscnmeux",
        "role":  "HUD id carrier: COORDINATES",
        "evidence":  "constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.kymyzycscnmeux extends szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov {",
        "reversal":  "Coordinates.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.kcafpybarszhjn.hvlmqfirnfitgs",
        "role":  "HUD module owner: TOGGLE_SNEAK_HUD_CHILD",
        "evidence":  "constant-pool id(s) TOGGLE_SNEAK_HUD_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.kcafpybarszhjn.hvlmqfirnfitgs extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ToggleSneakHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.lihnjxamuuxrmj",
        "role":  "HUD module owner: COORDINATES",
        "evidence":  "constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.lihnjxamuuxrmj extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Coordinates.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.zoxsrinflgwvye",
        "role":  "HUD module owner: SKYBLOCK_DUNGEON_BREAKER",
        "evidence":  "constant-pool id(s) SKYBLOCK_DUNGEON_BREAKER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.zoxsrinflgwvye extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockDungeonBreaker.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ygttbimjsogwkl",
        "role":  "HUD module owner: SKYBLOCK_REVIVE_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_REVIVE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ygttbimjsogwkl extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockReviveHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.kevyywnskfndlr.ebukhhqzgxfotw",
        "role":  "HUD module owner: SERVER_ADDRESS",
        "evidence":  "constant-pool id(s) SERVER_ADDRESS; public class szqtukmelnhzeu.nfqkzzifmvsonp.kevyywnskfndlr.ebukhhqzgxfotw extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ServerAddress.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.dpluyuehzoaanj.gktcomurpshwhd.wabslslnfmxjlz",
        "role":  "HUD module owner: INVENTORY_HUD",
        "evidence":  "constant-pool id(s) INVENTORY_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.dpluyuehzoaanj.gktcomurpshwhd.wabslslnfmxjlz extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "InventoryHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vciyatfvzadjxq",
        "role":  "HUD module owner: SKYBLOCK_FLOOR_FOUR",
        "evidence":  "constant-pool id(s) SKYBLOCK_FLOOR_FOUR; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.vciyatfvzadjxq extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockFloorFour.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.rdmtudizecvyaq",
        "role":  "HUD module owner: SKYBLOCK_SKELETON_HELMET_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_SKELETON_HELMET_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.rdmtudizecvyaq extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockSkeletonHelmetHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.qknajlmdivrwag",
        "role":  "HUD module owner: SKYBLOCK_TICK_TIMER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_TICK_TIMER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.qknajlmdivrwag extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockTickTimerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.moyhmtfgwimaan",
        "role":  "HUD module owner: KNOCKBACK_STATS",
        "evidence":  "constant-pool id(s) KNOCKBACK_STATS; public class szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.moyhmtfgwimaan extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "KnockbackStats.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.xdtinhnjyjrqox",
        "role":  "HUD module owner: SKYBLOCK_WITHER_HEALTH_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_WITHER_HEALTH_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.xdtinhnjyjrqox extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockWitherHealthHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.lobxkaimrkmfyh.atxgmroisokfuu",
        "role":  "HUD module owner: DAY_COUNTER",
        "evidence":  "constant-pool id(s) DAY_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.lobxkaimrkmfyh.atxgmroisokfuu extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "DayCounter.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.xcdlploxmymghb",
        "role":  "HUD module owner: BOSSBAR",
        "evidence":  "constant-pool id(s) BOSSBAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.xcdlploxmymghb extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Bossbar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.igxzrzyhcqdyev",
        "role":  "HUD id carrier: COORDINATES",
        "evidence":  "constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.igxzrzyhcqdyev extends szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov {",
        "reversal":  "Coordinates.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.vsqwwunemgmecc",
        "role":  "HUD id carrier: BOSSBAR",
        "evidence":  "constant-pool id(s) BOSSBAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.ebxfsodkcdkaas.vsqwwunemgmecc implements fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.vrdxjevioexyvq {",
        "reversal":  "Bossbar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.jxbzqwrovxueld",
        "role":  "HUD module owner: ITEM_COUNTER",
        "evidence":  "constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.jxbzqwrovxueld extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ItemCounter.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.thzhpblvczzbfc",
        "role":  "HUD module owner: ITEM_COUNTER",
        "evidence":  "constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.thzhpblvczzbfc extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ItemCounter.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.phthzboijltadx.tqtvufchfjvpzy",
        "role":  "HUD module owner: PING_HUD",
        "evidence":  "constant-pool id(s) PING_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.phthzboijltadx.tqtvufchfjvpzy extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "PingHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.cibyztqrfiugaa",
        "role":  "HUD id carrier: ITEM_COUNTER",
        "evidence":  "constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.cibyztqrfiugaa extends szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.phnwbhomnwuhey implements crwuxefghvvjuy.vggzhqcnimnagm {",
        "reversal":  "ItemCounter.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.lskpdigquwhran",
        "role":  "HUD id carrier: ITEM_COUNTER",
        "evidence":  "constant-pool id(s) ITEM_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.lskpdigquwhran extends szqtukmelnhzeu.nfqkzzifmvsonp.goaoombpagxigl.bdnjzuktxfgonu.phnwbhomnwuhey implements crwuxefghvvjuy.vggzhqcnimnagm {",
        "reversal":  "ItemCounter.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.nhaqkwuvqwyubv.mgrcfmypzbujdx",
        "role":  "HUD module owner: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.nhaqkwuvqwyubv.mgrcfmypzbujdx extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.findaumywtvhyo",
        "role":  "HUD module owner: SKYBLOCK_ENDERMAN_SLAYER",
        "evidence":  "constant-pool id(s) SKYBLOCK_ENDERMAN_SLAYER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.findaumywtvhyo extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockEndermanSlayer.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.ltokdhmyhagsig",
        "role":  "HUD module owner: SKYBLOCK_BLAZE_SLAYER",
        "evidence":  "constant-pool id(s) SKYBLOCK_BLAZE_SLAYER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.xvodfwenlzxvas.ltokdhmyhagsig extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockBlazeSlayer.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.pduoqonmrtcths.yvtumgakzseqsc.hlcexuntkgmufg.gszwvrewmuovbb",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.pduoqonmrtcths.yvtumgakzseqsc.hlcexuntkgmufg.gszwvrewmuovbb extends szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.pduoqonmrtcths.yvtumgakzseqsc.xuwbhxunufpulj {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.pzmbdqqofajdgd.agzsgpstemgnos.kylmssshnybner",
        "role":  "HUD module owner: REPLAYMOD_RECORDING_INDICATOR_CHILD",
        "evidence":  "constant-pool id(s) REPLAYMOD_RECORDING_INDICATOR_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.pzmbdqqofajdgd.agzsgpstemgnos.kylmssshnybner extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ReplayModRecordingIndicator.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.qkketbrlpwmoqh.wtttmiwgyjpvdi",
        "role":  "HUD module owner: ATTACK_INDICATOR",
        "evidence":  "constant-pool id(s) ATTACK_INDICATOR; public class szqtukmelnhzeu.nfqkzzifmvsonp.qkketbrlpwmoqh.wtttmiwgyjpvdi extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "AttackIndicator.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.ksaxiucweeswnr",
        "role":  "HUD id carrier: SCOREBOARD",
        "evidence":  "constant-pool id(s) SCOREBOARD; public class szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.ksaxiucweeswnr implements fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.vrdxjevioexyvq {",
        "reversal":  "Scoreboard.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.jojkonqtojdptz.twqtqippfmptdf",
        "role":  "HUD module owner: ITEM_TRACKER",
        "evidence":  "constant-pool id(s) ITEM_TRACKER; public class szqtukmelnhzeu.nfqkzzifmvsonp.jojkonqtojdptz.twqtqippfmptdf extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ItemTracker.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.jzgzmfwljrgbaq.deipurofucbldj",
        "role":  "HUD module owner: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.jzgzmfwljrgbaq.deipurofucbldj extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ogfqushcdmvqdh.sbatrrddxlyhkw.eghptkqqagqmnc",
        "role":  "HUD module owner: ARMORSTATUS_PROTECTION_CHILD",
        "evidence":  "constant-pool id(s) ARMORSTATUS_PROTECTION_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.ogfqushcdmvqdh.sbatrrddxlyhkw.eghptkqqagqmnc extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ArmorstatusProtection.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.knmklfyteoyfwy.boglqosobphnuj",
        "role":  "HUD module owner: DIRECTION_HUD",
        "evidence":  "constant-pool id(s) DIRECTION_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.knmklfyteoyfwy.boglqosobphnuj extends szqtukmelnhzeu.rryjgwqvmdohei implements bhpewoijxhvutg.qzmwfojdxldbqb.qrqxczmjrulwhu$ildxcacyokasui {",
        "reversal":  "DirectionHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov",
        "role":  "HUD module owner: COORDINATES",
        "evidence":  "constant-pool id(s) COORDINATES; public class szqtukmelnhzeu.nfqkzzifmvsonp.ejoyfeojgbrsmp.oibqowmelvhfov extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Coordinates.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.ylxgsqxouaptwj",
        "role":  "HUD module owner: SKYBLOCK_QUIVER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_QUIVER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.ylxgsqxouaptwj extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockQuiverHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.mrmtrezborxvmm",
        "role":  "HUD module owner: PACK_DISPLAY",
        "evidence":  "constant-pool id(s) PACK_DISPLAY; public class szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.mrmtrezborxvmm extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "PackDisplay.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.gtsytwlbifmrwl",
        "role":  "HUD module owner: SCOREBOARD",
        "evidence":  "constant-pool id(s) SCOREBOARD; public class szqtukmelnhzeu.nfqkzzifmvsonp.giltpdfyoaucdx.gtsytwlbifmrwl extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Scoreboard.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ldapfgvjaytxgm",
        "role":  "HUD module owner: HYPIXEL_TPS",
        "evidence":  "constant-pool id(s) HYPIXEL_TPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.oviaglhduxflaa.ldapfgvjaytxgm extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "HypixelTps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.zksuuztzoupvhj.ozdrujdpztbtlx",
        "role":  "HUD module owner: RADIO",
        "evidence":  "constant-pool id(s) RADIO; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.zksuuztzoupvhj.ozdrujdpztbtlx extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Radio.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.htaulkyybkbeik",
        "role":  "HUD module owner: SHADER_PACK_DISPLAY",
        "evidence":  "constant-pool id(s) SHADER_PACK_DISPLAY; public class szqtukmelnhzeu.nfqkzzifmvsonp.gcowwmhbccusmj.htaulkyybkbeik extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ShaderPackDisplay.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.wpeesaahsqcyym",
        "role":  "HUD module owner: SKYBLOCK_FISHING_BAIT_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_FISHING_BAIT_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.wpeesaahsqcyym extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockFishingBaitHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.dyypsfvzpfshpx",
        "role":  "HUD module owner: SKYBLOCK_STORM_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_STORM_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.dyypsfvzpfshpx extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockStormHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.cyqnhgedewlasi",
        "role":  "HUD module owner: SKYBLOCK_LIVID_SOLVER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_LIVID_SOLVER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.cyqnhgedewlasi extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockLividSolverHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.bsnoluhyiflmxu",
        "role":  "HUD module owner: SKYBLOCK_DUNGEON_MILESTONE_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_DUNGEON_MILESTONE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.bsnoluhyiflmxu extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockDungeonMilestoneHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.swmmgpzsijffpi.exhlnuirrjqlnw",
        "role":  "HUD module owner: SKYBLOCK_SPEED_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_SPEED_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.swmmgpzsijffpi.exhlnuirrjqlnw extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockSpeedHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ertxntcirhvppr",
        "role":  "HUD module owner: SKYBLOCK_INVINCIBILITY_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_INVINCIBILITY_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ertxntcirhvppr extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockInvincibilityHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ofpsdrhdslcjqc",
        "role":  "HUD module owner: SKYBLOCK_DRAGON_FEATURES",
        "evidence":  "constant-pool id(s) SKYBLOCK_DRAGON_FEATURES; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ofpsdrhdslcjqc extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockDragonFeatures.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.mbngejmgaafwuu.hwdvmeuaryqjan",
        "role":  "HUD module owner: SKYBLOCK_NETHER_BOSS_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_NETHER_BOSS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.mbngejmgaafwuu.hwdvmeuaryqjan extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockNetherBossHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.oaxsshsqtcnsnx",
        "role":  "HUD module owner: SKYBLOCK_SKILL_PROGRESS_BAR_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_SKILL_PROGRESS_BAR_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.oaxsshsqtcnsnx extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockSkillProgressBarHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.niusvqnynfzrkl",
        "role":  "HUD module owner: SKYBLOCK_SPIDER_DEN_RAIN_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_SPIDER_DEN_RAIN_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.niusvqnynfzrkl extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockSpiderDenRainHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ferwykonhkjcpf.ymcvtmdngctqco",
        "role":  "HUD module owner: SKYBLOCK_RAFFLE_TASKS_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_RAFFLE_TASKS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ferwykonhkjcpf.ymcvtmdngctqco extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockRaffleTasksHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.ksczfmlfibyrvv.hnlghousbwicvr",
        "role":  "HUD id carrier: ACTION_BAR",
        "evidence":  "constant-pool id(s) ACTION_BAR; public abstract class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.ksczfmlfibyrvv.hnlghousbwicvr {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.qjusdgwctpmfcg",
        "role":  "HUD module owner: SKYBLOCK_FISHING_INFO_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_FISHING_INFO_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.qjusdgwctpmfcg extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockFishingInfoHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.suqjvizyezaukk",
        "role":  "HUD module owner: SKYBLOCK_FISHING_REEL_TIMER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_FISHING_REEL_TIMER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.suqjvizyezaukk extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockFishingReelTimerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.liaiwkoaaghtxk",
        "role":  "HUD module owner: SKYBLOCK_DUNGEON_TIMER",
        "evidence":  "constant-pool id(s) SKYBLOCK_DUNGEON_TIMER; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.liaiwkoaaghtxk extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockDungeonTimer.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.gwnazupuqagqkz",
        "role":  "HUD module owner: SKYBLOCK_DEATH_COUNTER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_DEATH_COUNTER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.gwnazupuqagqkz extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockDeathCounterHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.sjeywwnqooepxg",
        "role":  "HUD module owner: SKYBLOCK_TROPHY_FISH_EXCHANGE_RATE",
        "evidence":  "constant-pool id(s) SKYBLOCK_TROPHY_FISH_EXCHANGE_RATE; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.koxvykyribfctt.sjeywwnqooepxg extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockTrophyFishExchangeRate.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ibdocgqqjxiwml",
        "role":  "HUD module owner: SKYBLOCK_TERMINAL_STATUS",
        "evidence":  "constant-pool id(s) SKYBLOCK_TERMINAL_STATUS; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.tttmdfqdbyuxhz.ibdocgqqjxiwml extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockTerminalStatus.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qecnlulmszqzny",
        "role":  "HUD module owner: SKYBLOCK_ANGLE_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_ANGLE_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qecnlulmszqzny extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockAngleHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qczdwbbohrolze",
        "role":  "HUD module owner: SKYBLOCK_VISITOR_SHOPPING_LIST_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_VISITOR_SHOPPING_LIST_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.qczdwbbohrolze extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockVisitorShoppingListHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.irnadqzvnvvbgl.ofktyszcmlkiig",
        "role":  "HUD module owner: DEBUG_TIMER_HUD",
        "evidence":  "constant-pool id(s) DEBUG_TIMER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.irnadqzvnvvbgl.ofktyszcmlkiig extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "DebugTimerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.ibsyoxpomrjwqq",
        "role":  "HUD module owner: SKYBLOCK_VISITOR_TRACKER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_VISITOR_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.ibsyoxpomrjwqq extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockVisitorTrackerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.ovzbtnilezpdjt",
        "role":  "HUD module owner: SKYBLOCK_HOPPITY_EGG_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_HOPPITY_EGG_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.ovzbtnilezpdjt extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockHoppityEggHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.jntugsxbxyaamk",
        "role":  "HUD module owner: KNOCKBACK_GROUND_GRAPH",
        "evidence":  "constant-pool id(s) KNOCKBACK_GROUND_GRAPH; public class szqtukmelnhzeu.nfqkzzifmvsonp.ekrywjljthmaqc.ksrjzxlvraahtu.jntugsxbxyaamk extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "KnockbackGroundGraph.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.slrqeadgegyipw",
        "role":  "HUD module owner: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bujufcjbltiytl.slrqeadgegyipw extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.crrtpbmpamsexc",
        "role":  "HUD module owner: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.crrtpbmpamsexc extends szqtukmelnhzeu.rryjgwqvmdohei implements szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.dtcqlzavfmjnjk.grujdjhngfurmt.snpifbijmvzons {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.rogvwmddsjxvnx",
        "role":  "HUD module owner: SKYBLOCK_VISITOR_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_VISITOR_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.rogvwmddsjxvnx extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockVisitorHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.lbfhbdfepdciyu",
        "role":  "HUD id carrier: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.lbfhbdfepdciyu extends szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.plhkechmpopcry {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.dxvotxuqoicrkj",
        "role":  "HUD id carrier: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.dxvotxuqoicrkj extends szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nhzednvyssthjd.plhkechmpopcry {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.urbagwrhameyem",
        "role":  "HUD module owner: SKYBLOCK_SKILL_XP_TRACKER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_SKILL_XP_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.bcxqpgzqzboieb.urbagwrhameyem extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockSkillXpTrackerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.mzncdgthgmalwd",
        "role":  "HUD module owner: SKYBLOCK_COMPOSTER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_COMPOSTER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.mzncdgthgmalwd extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockComposterHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.bvhwrtmsdkwzqt",
        "role":  "HUD module owner: SKYBLOCK_GARDEN_PESTS",
        "evidence":  "constant-pool id(s) SKYBLOCK_GARDEN_PESTS; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.bvhwrtmsdkwzqt extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockGardenPests.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.oekfbzhcxcggmd",
        "role":  "HUD module owner: SKYBLOCK_HARVEST_FEAST_TRACKER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_HARVEST_FEAST_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.oekfbzhcxcggmd extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockHarvestFeastTrackerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.amsfkuujhrpqmt",
        "role":  "HUD module owner: SKYBLOCK_CROP_TRACKER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_CROP_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.amsfkuujhrpqmt extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockCropTrackerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.dudiajzjfceuvm",
        "role":  "HUD module owner: SKYBLOCK_ARROW_POISON_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_ARROW_POISON_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.ttieehzvisybhy.dudiajzjfceuvm extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockArrowPoisonHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.naiwrrstecdyhv",
        "role":  "HUD module owner: SKYBLOCK_LOCK_MOUSE",
        "evidence":  "constant-pool id(s) SKYBLOCK_LOCK_MOUSE; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.nirvnuakhgflfq.naiwrrstecdyhv extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockLockMouse.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.auifyuomnayymr",
        "role":  "HUD id carrier: WAILA",
        "evidence":  "constant-pool id(s) WAILA; class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.auifyuomnayymr extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ohfpycadpwrbrt.pqcrnhfxhxjvxt implements szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bwainoyaigqbtg.akxyimhuafiwal$mocywcuytqzdcu {",
        "reversal":  "Waila.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.jfsfavtqueierb",
        "role":  "HUD id carrier: RADIO",
        "evidence":  "constant-pool id(s) RADIO; public class fezrnkshcocqyz.ptqluowbnpxkso.jfsfavtqueierb implements szqtukmelnhzeu.puvcbrhkvfoofp {",
        "reversal":  "Radio.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.pmnoftnfozimea",
        "role":  "HUD id carrier: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.pmnoftnfozimea extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo implements szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo$smjqcrzbfgerpf {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.bisxavgzogrewy",
        "role":  "HUD id carrier: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.bisxavgzogrewy extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.lckzoaruqrivtm",
        "role":  "HUD id carrier: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.lvipuzhyjxrfxj.fjszjmjljrwqfu.lckzoaruqrivtm extends szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo implements szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.xyajineatkmbvo$smjqcrzbfgerpf {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ui.adqgroibudgrny",
        "role":  "HUD id carrier: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public final class ui.adqgroibudgrny extends java.lang.Enum\u003cui.adqgroibudgrny\u003e {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ydkhvujnxchxas",
        "role":  "HUD module owner: COSMETIC_DEBUG_MOD",
        "evidence":  "constant-pool id(s) COSMETIC_DEBUG_MOD; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.ydkhvujnxchxas extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "CosmeticDebugMod.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "xaoehfjlvlvess.wfdydhzzpdzkmp.mgdgpajtseises",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS; public final class xaoehfjlvlvess.wfdydhzzpdzkmp.mgdgpajtseises implements xaoehfjlvlvess.otbknmumlxhowo {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.sznghrefugzsnw.wyawujdxxdrfom",
        "role":  "HUD id carrier: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.sznghrefugzsnw.wyawujdxxdrfom {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.fonbvtttpykhdh.iphtbspoiwuzfe",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.fonbvtttpykhdh.iphtbspoiwuzfe implements ssmpdelqclmntm.ygkraympifupqu.oxuuwxdlwcakrq.kwzukuxgegywxv.eyqxftpisseelx {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ddcuddjayxtpib.havrntcxnhcbwd",
        "role":  "HUD module owner: SATURATION_HUD_CHILD",
        "evidence":  "constant-pool id(s) SATURATION_HUD_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.ddcuddjayxtpib.havrntcxnhcbwd extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SaturationHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.czusuwippleoys.lvyrsiqmsslffw",
        "role":  "HUD module owner: COOLDOWNS",
        "evidence":  "constant-pool id(s) COOLDOWNS; public class szqtukmelnhzeu.nfqkzzifmvsonp.czusuwippleoys.lvyrsiqmsslffw extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Cooldowns.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.dbqkebwrxnhhso",
        "role":  "HUD module owner: HUD_DEBUG",
        "evidence":  "constant-pool id(s) HUD_DEBUG; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.dbqkebwrxnhhso extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "HudDebug.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.pmhydujojcjtvs",
        "role":  "HUD id carrier: ACTION_BAR",
        "evidence":  "constant-pool id(s) ACTION_BAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.pmhydujojcjtvs implements fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.vrdxjevioexyvq {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.ubimdszgqpkiyp",
        "role":  "HUD module owner: FPS",
        "evidence":  "constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.ubimdszgqpkiyp extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.szkocemrjcbvoi.qefqzqkqlftzai.jlkmzfifdlyahi",
        "role":  "HUD id carrier: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.szkocemrjcbvoi.qefqzqkqlftzai.jlkmzfifdlyahi implements szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.kkdqaucngkvigm.szkocemrjcbvoi.qefqzqkqlftzai.tkhhklrotkuxgj {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.shptnjaeeksexy",
        "role":  "HUD module owner: ACTION_BAR",
        "evidence":  "constant-pool id(s) ACTION_BAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.dlifbdjfennrjl.shptnjaeeksexy extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.nrxcntfjewqqvc",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS; public final class fezrnkshcocqyz.ptqluowbnpxkso.nrxcntfjewqqvc implements fezrnkshcocqyz.nkduuhipfowbcr {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.xtylmayfvnteio",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS; public class fezrnkshcocqyz.ptqluowbnpxkso.xtylmayfvnteio implements bxsnzbdupcdlde.iqhqbbhellicit,fezrnkshcocqyz.ptqluowbnpxkso.yeecbwjcclumci {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "zbyormkebtwscz.jlwjtrrmspauos.ubzvoqyswzngpg.sjstjpkradtxsk.zvpyaeqnubkhtz.emsosneolhxmcv.yqdqsckmvimeqc",
        "role":  "HUD id carrier: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public final class zbyormkebtwscz.jlwjtrrmspauos.ubzvoqyswzngpg.sjstjpkradtxsk.zvpyaeqnubkhtz.emsosneolhxmcv.yqdqsckmvimeqc extends java.lang.Enum\u003czbyormkebtwscz.jlwjtrrmspauos.ubzvoqyswzngpg.sjstjpkradtxsk.zvpyaeqnubkhtz.emsosneolhxmcv.yqdqsckmvimeqc\u003e {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.wyzkyfrnfymfdg",
        "role":  "HUD id carrier: WAILA",
        "evidence":  "constant-pool id(s) WAILA; public class szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.wyzkyfrnfymfdg {",
        "reversal":  "Waila.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.gndpksscojhwor",
        "role":  "HUD module owner: WAILA",
        "evidence":  "constant-pool id(s) WAILA; public class szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.gndpksscojhwor extends szqtukmelnhzeu.rryjgwqvmdohei implements szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bwainoyaigqbtg.akxyimhuafiwal$mocywcuytqzdcu {",
        "reversal":  "Waila.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.jjbrofqfjlpkvq.hxfygmagqegeef",
        "role":  "HUD id carrier: MINIMAP",
        "evidence":  "constant-pool id(s) MINIMAP",
        "reversal":  "Minimap.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.wlglfpwnovgxok.raiypaxeyuubdr.bzppmcaaejvdcn",
        "role":  "HUD id carrier: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.szvjcqnpruxbxx.tujyiuzyozflqx",
        "role":  "HUD id carrier: RADIO",
        "evidence":  "constant-pool id(s) RADIO; public final class fezrnkshcocqyz.szvjcqnpruxbxx.tujyiuzyozflqx extends java.lang.Enum\u003cfezrnkshcocqyz.szvjcqnpruxbxx.tujyiuzyozflqx\u003e {",
        "reversal":  "Radio.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.fzpabuphiduemu",
        "role":  "HUD id carrier: BOSSBAR",
        "evidence":  "constant-pool id(s) BOSSBAR; public class fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.fzpabuphiduemu implements fezrnkshcocqyz.iwafezflajhikl,fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.utqezvonmidoct.xbovcoomfiused,fezrnkshcocqyz.ptqluowbnpxkso.zusfvipnmzsibl.gtopnmhznvsvlj {",
        "reversal":  "Bossbar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.szvjcqnpruxbxx.eirjocrylvjmlm",
        "role":  "HUD id carrier: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public final class fezrnkshcocqyz.szvjcqnpruxbxx.eirjocrylvjmlm extends java.lang.Enum\u003cfezrnkshcocqyz.szvjcqnpruxbxx.eirjocrylvjmlm\u003e {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ui.osr.kmhsznsyrakkbi",
        "role":  "HUD id carrier: RADIO",
        "evidence":  "constant-pool id(s) RADIO; public final class ui.osr.kmhsznsyrakkbi extends java.lang.Enum\u003cui.osr.kmhsznsyrakkbi\u003e {",
        "reversal":  "Radio.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.kxfmgdpjgwwpnv",
        "role":  "HUD id carrier: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public class fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.kxfmgdpjgwwpnv extends fezrnkshcocqyz.wvijravwwsuivj implements bxsnzbdupcdlde.iqhqbbhellicit,ui.osr.ofrhfjxikaotcn.ruqozytktnspky,ui.osr.ofrhfjxikaotcn.otqoevakugofzj,fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.hcvxhistecuoav {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fysgjolgimeecb",
        "role":  "HUD module owner: TURBO_RENDERING_DEBUG_MOD",
        "evidence":  "constant-pool id(s) TURBO_RENDERING_DEBUG_MOD; public class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fysgjolgimeecb extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "TurboRenderingDebugMod.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fyqbehzsjtummo",
        "role":  "HUD module owner: FPS",
        "evidence":  "constant-pool id(s) FPS; public abstract class szqtukmelnhzeu.nfqkzzifmvsonp.vjmlmvvwvmyuts.yzyximzgeotukv.fyqbehzsjtummo extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "kflpdlsnedgziu.vbehtdvonobkom.vvvciorukvbcdh",
        "role":  "HUD id carrier: CPS",
        "evidence":  "constant-pool id(s) CPS; public final class kflpdlsnedgziu.vbehtdvonobkom.vvvciorukvbcdh {",
        "reversal":  "Cps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.sttblyxwbmcwpp",
        "role":  "HUD id carrier: WAILA",
        "evidence":  "constant-pool id(s) WAILA; public class szqtukmelnhzeu.nfqkzzifmvsonp.yunjccnjbtnaoa.bfmijxmnbwrzcp.sttblyxwbmcwpp {",
        "reversal":  "Waila.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.wniwydwpjfymaa.nxgtkwgckiuzca",
        "role":  "HUD module owner: AUDIO_SUBTITLES",
        "evidence":  "constant-pool id(s) AUDIO_SUBTITLES; public class szqtukmelnhzeu.nfqkzzifmvsonp.wniwydwpjfymaa.nxgtkwgckiuzca extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "AudioSubtitles.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.sabbwwrjswxkby",
        "role":  "HUD module owner: SCOREBOARD",
        "evidence":  "constant-pool id(s) SCOREBOARD; public class szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.sabbwwrjswxkby extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Scoreboard.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.tghhlqieofvrpb.sbuuqxqccermmc",
        "role":  "HUD id carrier: SCOREBOARD",
        "evidence":  "constant-pool id(s) SCOREBOARD; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.tghhlqieofvrpb.sbuuqxqccermmc extends java.lang.Enum\u003cszqtukmelnhzeu.nfqkzzifmvsonp.vqfczgqwqhxwyp.tghhlqieofvrpb.sbuuqxqccermmc\u003e implements muykmylajrcgzz.zjwodbnplscerm {",
        "reversal":  "Scoreboard.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mwmzunbarpkpsn",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS; public final class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.mwmzunbarpkpsn {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mlxdwczowfzavm",
        "role":  "HUD module owner: TOTEM_ANIMATION_OVERLAY_CHILD",
        "evidence":  "constant-pool id(s) TOTEM_ANIMATION_OVERLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mlxdwczowfzavm extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "OverlayTotemAnimation.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.sptyvufvqlakkf.taikdofidwjfgo",
        "role":  "HUD module owner: COMBO",
        "evidence":  "constant-pool id(s) COMBO; public class szqtukmelnhzeu.nfqkzzifmvsonp.sptyvufvqlakkf.taikdofidwjfgo extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Combo.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mkwnchgicbppdl",
        "role":  "HUD module owner: TOTEM_ANIMATION_OVERLAY_CHILD",
        "evidence":  "constant-pool id(s) TOTEM_ANIMATION_OVERLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.rnfgbjdpoihxdm.mkwnchgicbppdl extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "OverlayTotemAnimation.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.ytzpnaatbsbjhg.qmwzjoytbdprxn.kfmskmhwpjihya",
        "role":  "HUD id carrier: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public final class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.ytzpnaatbsbjhg.qmwzjoytbdprxn.kfmskmhwpjihya extends java.lang.Enum\u003cszqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.ytzpnaatbsbjhg.qmwzjoytbdprxn.kfmskmhwpjihya\u003e {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.qcrcmopeamtfml.emdvhuqjijhozs.vphmqaykuhhfge",
        "role":  "HUD id carrier: ACTION_BAR",
        "evidence":  "constant-pool id(s) ACTION_BAR; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.qcrcmopeamtfml.emdvhuqjijhozs.vphmqaykuhhfge extends lqsdfpiyuvohnv.ykxxfxsdrevkdq {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.svnzxomkyfcljg.dzfuzqaqfcwfjm",
        "role":  "HUD module owner: TOTEM_COUNTER_HUD_CHILD",
        "evidence":  "constant-pool id(s) TOTEM_COUNTER_HUD_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.svnzxomkyfcljg.dzfuzqaqfcwfjm extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "TotemCounterHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.synckasigeeemw.wjmcbencrjuuwo",
        "role":  "HUD module owner: CPS",
        "evidence":  "constant-pool id(s) CPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.synckasigeeemw.wjmcbencrjuuwo extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Cps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.tbkqvzopesfmsl.pitjymrlvsqfbn",
        "role":  "HUD module owner: TITLES",
        "evidence":  "constant-pool id(s) TITLES; public class szqtukmelnhzeu.nfqkzzifmvsonp.tbkqvzopesfmsl.pitjymrlvsqfbn extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Titles.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.swcrpyqofshfpj.qljfkeophvctkx",
        "role":  "HUD module owner: MINIMAP",
        "evidence":  "constant-pool id(s) MINIMAP; public class szqtukmelnhzeu.nfqkzzifmvsonp.swcrpyqofshfpj.qljfkeophvctkx extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Minimap.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.akrabeoqhgqqls.hjdcssvcitguxt",
        "role":  "HUD module owner: PLAYTIME",
        "evidence":  "constant-pool id(s) PLAYTIME; public class szqtukmelnhzeu.nfqkzzifmvsonp.akrabeoqhgqqls.hjdcssvcitguxt extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Playtime.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.eobwptqaplefak",
        "role":  "HUD module owner: SKYBLOCK_SCATHA_TRACKER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_SCATHA_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.eobwptqaplefak extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockScathaTrackerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.gxlaewmhlrtapm.hjwctchhcnylvh",
        "role":  "HUD module owner: SKYBLOCK_CAUGHT_CRITTERS_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_CAUGHT_CRITTERS_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.gxlaewmhlrtapm.hjwctchhcnylvh extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockCaughtCrittersHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.amjagerxusceuf",
        "role":  "HUD module owner: SKYBLOCK_WHISPER_TRACKER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_WHISPER_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yiwgkyxbxufwru.amjagerxusceuf extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockWhisperTrackerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.axeqpyaqsljwal.nouuaivuaexgwj.ppqpkgibrfyrmg",
        "role":  "HUD id carrier: ACTION_BAR",
        "evidence":  "constant-pool id(s) ACTION_BAR; public final class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.axeqpyaqsljwal.nouuaivuaexgwj.ppqpkgibrfyrmg extends java.lang.Enum\u003cszqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ojdxxjfwudlnim.axeqpyaqsljwal.nouuaivuaexgwj.ppqpkgibrfyrmg\u003e {",
        "reversal":  "ActionBar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xfbrvcxevufatl",
        "role":  "HUD module owner: SKYBLOCK_POWDER_TRACKER_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_POWDER_TRACKER_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xfbrvcxevufatl extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockPowderTrackerHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xxkeidoxkjoczm",
        "role":  "HUD module owner: SKYBLOCK_GEMSTONE_PROFIT",
        "evidence":  "constant-pool id(s) SKYBLOCK_GEMSTONE_PROFIT; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.xxkeidoxkjoczm extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockGemstoneProfit.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yttdgpnidrxwmv.kcchhnicmabhri",
        "role":  "HUD module owner: SKYBLOCK_DIANA_MOB_HUD",
        "evidence":  "constant-pool id(s) SKYBLOCK_DIANA_MOB_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yttdgpnidrxwmv.kcchhnicmabhri extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockDianaMobHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.snhjrfqbxlynww",
        "role":  "HUD module owner: SKYBLOCK_CRYSTAL_HOLLOWS_MAP",
        "evidence":  "constant-pool id(s) SKYBLOCK_CRYSTAL_HOLLOWS_MAP; public class szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.ivmkrtebtmitip.yzjgewbjymesvr.snhjrfqbxlynww extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "SkyblockCrystalHollowsMap.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zwvffqsnsbkhlg",
        "role":  "HUD id carrier: ITEM_COUNTER",
        "evidence":  "constant-pool id(s) ITEM_COUNTER; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zwvffqsnsbkhlg implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "ItemCounter.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zpltypwciiuucx",
        "role":  "HUD id carrier: ATTACK_INDICATOR",
        "evidence":  "constant-pool id(s) ATTACK_INDICATOR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zpltypwciiuucx implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "AttackIndicator.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.tzxvprvgvblhgb",
        "role":  "HUD id carrier: PING_HUD",
        "evidence":  "constant-pool id(s) PING_HUD; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.tzxvprvgvblhgb implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "PingHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.irfgnxnpdjslmk",
        "role":  "HUD module owner: CLOCK",
        "evidence":  "constant-pool id(s) CLOCK; public class szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.irfgnxnpdjslmk extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Clock.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.qhztlvhersqjsg",
        "role":  "HUD module owner: TICK_DEBUG",
        "evidence":  "constant-pool id(s) TICK_DEBUG; public class szqtukmelnhzeu.nfqkzzifmvsonp.criahtmvtyfpbk.owqkgmvrbajbuv.qhztlvhersqjsg extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "TickDebug.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.arxgatmzeleccy",
        "role":  "HUD module owner: MEMORY",
        "evidence":  "constant-pool id(s) MEMORY; public class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.arxgatmzeleccy extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Memory.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.iecblwailxjswk.tehdqgbmtgrrpj",
        "role":  "HUD id carrier: FPS",
        "evidence":  "constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.iecblwailxjswk.tehdqgbmtgrrpj extends szqtukmelnhzeu.nfqkzzifmvsonp.vfrxaxkelaugtr.iecblwailxjswk.acdeetoeyypwzf {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ccocnywsihiusg.lisvfaytudiztj",
        "role":  "HUD module owner: RADIO",
        "evidence":  "constant-pool id(s) RADIO; public class szqtukmelnhzeu.nfqkzzifmvsonp.ccocnywsihiusg.lisvfaytudiztj extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Radio.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.bpuoycnxvfixlo.zmsfqqerbmjmfo",
        "role":  "HUD module owner: POTION_COUNTER",
        "evidence":  "constant-pool id(s) POTION_COUNTER; public class szqtukmelnhzeu.nfqkzzifmvsonp.bpuoycnxvfixlo.zmsfqqerbmjmfo extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "PotionCounter.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.bsdlglkvwlpncv.eqktphddpwkbqg",
        "role":  "HUD module owner: MOMENTUM",
        "evidence":  "constant-pool id(s) MOMENTUM; public class szqtukmelnhzeu.nfqkzzifmvsonp.bsdlglkvwlpncv.eqktphddpwkbqg extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Momentum.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.blihaatnbfbcpj",
        "role":  "HUD id carrier: BOSSBAR",
        "evidence":  "constant-pool id(s) BOSSBAR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.blihaatnbfbcpj implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "Bossbar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.irzbviipztvabm.dwvnijsfxkhkkd",
        "role":  "HUD module owner: HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD",
        "evidence":  "constant-pool id(s) HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.irzbviipztvabm.dwvnijsfxkhkkd extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "HypixelBedwarsTeamDisplay.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.delncmnowumjlp.mmamdnxmsgtpwr",
        "role":  "HUD module owner: HYPIXEL_BEDWARS_TIMERS_CHILD_HUD",
        "evidence":  "constant-pool id(s) HYPIXEL_BEDWARS_TIMERS_CHILD_HUD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.delncmnowumjlp.mmamdnxmsgtpwr extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "HypixelBedwarsTimers.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ikyhayuwskuacp.ycmnnbdinlrmdb",
        "role":  "HUD module owner: REACH_DISPLAY",
        "evidence":  "constant-pool id(s) REACH_DISPLAY; public class szqtukmelnhzeu.nfqkzzifmvsonp.ikyhayuwskuacp.ycmnnbdinlrmdb extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "ReachDisplay.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.ilsmdzftggkrtu.hadjrtjisvdgqk",
        "role":  "HUD module owner: FPS",
        "evidence":  "constant-pool id(s) FPS; public class szqtukmelnhzeu.nfqkzzifmvsonp.ilsmdzftggkrtu.hadjrtjisvdgqk extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "Fps.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.dstnmlfndjtdlk",
        "role":  "HUD id carrier: BOSSBAR",
        "evidence":  "constant-pool id(s) BOSSBAR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.dstnmlfndjtdlk implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "Bossbar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.oskdaflmsrlvpj",
        "role":  "HUD id carrier: SKYBLOCK_FLOOR_FOUR",
        "evidence":  "constant-pool id(s) SKYBLOCK_FLOOR_FOUR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.oskdaflmsrlvpj implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "SkyblockFloorFour.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qgfbhsmislgbot",
        "role":  "HUD id carrier: PING_HUD",
        "evidence":  "constant-pool id(s) PING_HUD; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.qgfbhsmislgbot implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "PingHud.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.mnvizndzcsdpep",
        "role":  "HUD id carrier: BOSSBAR",
        "evidence":  "constant-pool id(s) BOSSBAR; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.mnvizndzcsdpep implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "Bossbar.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.jszsmsekdyevcq.bcbjuyhlmmxept",
        "role":  "HUD module owner: HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD",
        "evidence":  "constant-pool id(s) HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD; public class szqtukmelnhzeu.nfqkzzifmvsonp.uaebbnzervpafu.jszsmsekdyevcq.bcbjuyhlmmxept extends szqtukmelnhzeu.rryjgwqvmdohei {",
        "reversal":  "HypixelBedwarsUpgradeDisplay.java",
        "confidence":  "INFERRED"
    },
    {
        "obf":  "ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.inpcrfjeqwnikj",
        "role":  "HUD id carrier: COORDINATES",
        "evidence":  "constant-pool id(s) COORDINATES; public class ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.inpcrfjeqwnikj implements ruwjotouvkybqe.xbfzsefmomgacn.appfyzpnxyvfnk {",
        "reversal":  "Coordinates.java",
        "confidence":  "INFERRED"
    }
]
```
