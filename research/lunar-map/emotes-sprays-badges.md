# Lunar corpus map — emotes, sprays, badges

Read-only cartography over the installed `lunar.jar` 2.23.41 corpus. Sources: 19,499
extracted classes in `%TEMP%\lunar-re`, the decompiled tree in `%TEMP%\lunar-full-src`,
the readable Reversal tree (2.22.35) for name matching, and the existing dossiers
`research/22`, `research/78`, `research/92`.

## How these were found

1. Seeds from the dossiers: `jdqsdivcadrhqo` (EmoteManager), `vlkwwbzvzhmsee`
   (SprayManager), `rhwcgqgjthjkep` (BadgeManager), `bbftfvdgqbswhg` (Badge),
   `bakdnluqxnbcqm` (OwnedBadge), `fxtykuhrhzgdox` (Outfit), `pjbodaukxgrytt`
   (OutfitTree), `rklqgcatidrwtj` (shared cosmetic manager interface).
2. Proto-import sweep: every client class importing `com.lunarclient.websocket.{emote,spray,badge}.v1`
   (the generated proto classes themselves are excluded from the table).
3. String-constant needles over the decompiled tree: `emoteWheelKeybind`,
   `joinEmoteKeybind`, `sprayWheelKeybind`, `spray1..8Keybind`, `removeSprayKeybind`,
   `editedEmotes`, `knownEmotes`, `editedSprays`, `knownSprays`, `renderEmotes`,
   `renderEmoteParticles`, `useSimpleEmoteModels`, `lunar:emotes/models/*.bobj`,
   `emotes.json`, `sprays.json`, `badges.json`, `sprayOptions`, `sprayKeys`.
4. Reverse dependency hops from the seeds (`rcbefujmxdxvps.rinmafwnklutqs(<class>.class)`
   service lookups) to catch the data holders and UI pages that never name the feature.
5. `BOBJ` string sweep for the emote model pipeline (`props.bobj`, `default.bobj`, IK
   modifier message, `BOBJRenderState`).

All classes live under `com.moonsworth.lunar.client`; package prefixes are abbreviated
below (`fezrnkshcocqyz.ptqluowbnpxkso` = the cosmetics package, `...` elides it).
`Lc` = `com.moonsworth.lunar.client`.

## Map

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `...ptqluowbnpxkso.jdqsdivcadrhqo` | EmoteManager — owned/equipped emotes, use/stop, partner+shared emotes, render hook | imports emote.v1 Login/Use/Stop/Join/UpdateEquipped; strings `ownedEmotes`, `equippedEmotes`, `freeLunarPlusEmote`, `ownsLunarPlusEmote`, `enableEmotes`; methods `cdsnyatxuxderc`, `durdzjpgecnzew`, `lyhwzlcdadmrfv`, `umyttpbvnbdrke`, `lsqomoxhfmztta` | `EmoteManager` | [LOCAL] |
| `...ptqluowbnpxkso.aozncicuvvxzny` | one emote definition/instance (id, metadata) | return type of `jdqsdivcadrhqo.qesmhuibuazwnc(int)`; generic value of `rklqgcatidrwtj` | `EmoteImpl` / `Emote` | [INFERRED] |
| `Lc.davigbfagmmsdp.tsclxgqaqqnmou` | equipped emote record (emote id, slot, jam id) | ctor `(int,int,int)`, `getEmoteId()`; built from `EquippedEmote` and `UpdateEquippedEmotesRequest` | `EquippedEmote` (proto) | [LOCAL] |
| `...ptqluowbnpxkso.rklqgcatidrwtj` | shared manager interface for emotes and sprays | `extends aiwnpaxkcvnqhk<UUID, aozncicuvvxzny>, nwquzoekthblej`; `qesmhuibuazwnc(int)`, `durdzjpgecnzew(...)`, `lyhwzlcdadmrfv(int,int)` | `EmoteController`-style interface | [LOCAL] |
| `...ptqluowbnpxkso.zcllunsjumkzwd` | provider registration: binds `rklqgcatidrwtj` to EmoteManager | `undapnfobqimoj(25000, rklqgcatidrwtj.class, jdqsdivcadrhqo::new)` | `EmoteManager` registration | [LOCAL] |
| `...ptqluowbnpxkso.jmkmslxjuxulpd` | cosmetics model manager — owns emote model map, props, sync | `tniyyjpzorocqt<wybdbbojwkneor>`; static `fdrcspwuqckfsh()`, `kropfeqvwfqoyk(...)`, `sync()`; used by cloth + emote renderers | `EmoteModel` manager | [INFERRED] |
| `...wospsvkpidfirw.uamwahtjxsovzt` | OutfitManager (owned outfits, equipped, OutfitTree, badge link) | `extends lswegndsayogmp<UUID, fxtykuhrhzgdox>`; imports Outfit/OutfitTree/UpdateOutfitRequest; field `nrgbkhsfckvexd` (pjbodaukxgrytt) | `OutfitManager` | [LOCAL] |
| `...wospsvkpidfirw.fxtykuhrhzgdox` | Outfit model (name, cosmetics, favorite, timestamps, badge) | `implements ruqozytktnspky`; `Outfit.Builder`; `tgypykhpcgsjei(Outfit)`, `ohurehwdewptbj(OutfitTree)`; field `pgxzfknqvfysbu` (Badge) | `Outfit` | [LOCAL] |
| `...wospsvkpidfirw.pjbodaukxgrytt` | ConditionalOutfitTree — maps conditions to outfits | imports `OutfitTree.ConditionalOutfit`; inner `bcdmalrfiknonv(mbypwgkprkpvsp<?>, fxtykuhrhzgdox)`; `uzieaastodozvz(rjabclwhrdhrtb)` | `ConditionalOutfitTree` | [LOCAL] |
| `...ptqluowbnpxkso.pujjcdwcanomqa` | outfit / equipped-cosmetics option list with codec | `Codec<Map<String, pujjcdwcanomqa.adikhdsmrnrgid>>`; fields `xjjsgzogutwdlq`, `List<dxdbnrkqlovdpz>`; registered at 39000 | `Outfit` options | [INFERRED] |
| `...ptqluowbnpxkso.ufbpuhaowqhbkz` | emote options interface | `extends lgdnbmqqgpxbho<Integer>, nwquzoekthblej`; `uahmzfbuhjazza()` boolean read by outfit code | emote options | [LOCAL] |
| `...ptqluowbnpxkso.seypqcxzpncmde` | emote options implementation and UI list | `extends tniyyjpzorocqt<Integer>`; inner `record blzndgyojbwjxj`; reads `jmkmslxjuxulpd` emote map | emote options screen | [LOCAL] |
| `...ptqluowbnpxkso.yeecbwjcclumci` | interface exposing rendered emote count | `int getRenderedEmotes();` | HUD counter | [LOCAL] |
| `...ptqluowbnpxkso.xtylmayfvnteio` | emote render statistics (windowed FPS-ish counters) | `implements ...yeecbwjcclumci`; constants 300, 30, 270; `setRenderedEmotes(...)` | HUD/debug overlay | [LOCAL] |
| `...ptqluowbnpxkso.xydcqjzbovxjgc` | emote settings/reset page | `extends tniyyjpzorocqt<Void>`; static ints 2 and 4; field `xjjsgzogutwdlq`; reads `jmkmslxjuxulpd`, `uamwahtjxsovzt` | settings UI page | [INFERRED] |
| `...ptqluowbnpxkso.witpntmnmvjldu.prabrtxcglnrif` | emote + spray wheel input and keybinds | strings `emoteWheelKeybind`, `joinEmoteKeybind`, `sprayWheelKeybind`, `spraySnapKeybind`, `sprayAlwaysSnap`, `spray1..8Keybind`, `removeSprayKeybind`, `sprayKeys` | wheel controller | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.qkooxqgixkfyvd` | emote/spray keybind options model | `editedEmotes`, `knownEmotes`, `editedSprays`, `knownSprays` | options model | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.isabrxzubkzdsf` | emote/spray render settings | `renderEmotes`, `renderEmoteParticles`, `pairedEmoteJoinRadius`, `groupEmoteJoinRadius`, `pairedEmoteJoinRadiusColor`, `groupEmoteJoinRadiusColor`, `useSimpleEmoteModels`, `renderSprays`, `sprayRenderMode` | settings model | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.rkvvkvpgbhixig` | spray settings page | string `sprayKeys`; implements `powivkqmgbqahz` | spray options page | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.sgoqurayaastem` | spray options page (wheel settings) | string `sprayOptions`; implements `jiisrrsfutmvgh` | spray options page | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.hcvxhistecuoav` | spray render mode enum holder | enum constants `NORMAL("offVanilla",1,2)`, `HIGHEST("highest",2,6)`, `HIGH("high",5,3)` | `sprayRenderMode` values | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.jiisrrsfutmvgh` | sort mode enum interface | `LAST_MODIFIED("lastModified")`, `ALPHABETICAL("alphabetical")`, `CUSTOM("custom")` | list sort modes | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.stypmclwdsrmeg` | wheel controller interface (implemented by `prabrtxcglnrif`) | `prabrtxcglnrif extends zzwxaftwjuscdq implements stypmclwdsrmeg` | wheel interface | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.yhoetreyratdes` | keybind options interface (implemented by `qkooxqgixkfyvd`) | `qkooxqgixkfyvd extends wvijravwwsuivj implements yhoetreyratdes` | options interface | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.noskzayixfchmi` | settings extension interface | `isabrxzubkzdsf extends zzwxaftwjuscdq implements noskzayixfchmi` | settings interface | [LOCAL] |
| `...ptqluowbnpxkso.vlkwwbzvzhmsee` | SprayManager/renderer — registry, placed sprays per player, ray trace, quad build, sounds, max active | `extends tniyyjpzorocqt<rhavwbsnjdzhvh>`; imports spray.v1; `sprays.json`, `sound/spray/spraySound1..4.ogg`, `ownedSprays`, `equippedSprays`, `freeLunarPlusSprays`; `inmutefokcxrby()`, `getMaxActiveSprays()` | `SprayManager` | [LOCAL] |
| `...ptqluowbnpxkso.dscllssadqnsuf.rhavwbsnjdzhvh` | spray definition from `sprays.json` | 12-arg ctor (id, name, resource, w, h, offsets, flags, duration); `toString` = `SprayEntry{id=, name=}` | `SprayEntry` | [LOCAL] |
| `...ptqluowbnpxkso.dscllssadqnsuf.wgjdrjcomfmdfh` | placed spray instance | `implements ctkcwonrpxcuve`; fields spray, `Vector3f`, facing `zifrcqwlcvegnq`, rotation; `lifpgthpnjbpqi()`, `getRotation()`, `hrxepupngmefda()` | `SprayPlacementImpl` | [INFERRED] |
| `...ptqluowbnpxkso.dscllssadqnsuf.nmuoumlijnzojy` | spray placement tracker/quad model | `implements ctkcwonrpxcuve`; field `rhavwbsnjdzhvh tjvcmrwnxixihc`; returned by `vlkwwbzvzhmsee.aqcpszgiaxnyeu()` | `SprayPlacementTracker` | [INFERRED] |
| `...ptqluowbnpxkso.dscllssadqnsuf.ctkcwonrpxcuve` | spray placement interface + matrix helper | `extends kozjbgnrujkvle`; `giueeghnvtkste(Vector3f, zifrcqwlcvegnq, float)` matrix build | `SprayPlacement` | [LOCAL] |
| `...hwdscavertvvwl.qccdxpqhmqnydm` | jam (music) playback manager | `implements ttcbokqrwkigpz<List<odxppssmqhomlu>>`; imports `GetJamPlaybackRequest`; `xumthyjwnuallf().get(id)` in EmoteManager | jam manager | [LOCAL] |
| `...hwdscavertvvwl.odxppssmqhomlu` | one jam entry | element type of `qccdxpqhmqnydm`; `getId()` used by EmoteManager | jam entry | [LOCAL] |
| `...ptqluowbnpxkso.rhwcgqgjthjkep` | BadgeManager — `badges.json`, id→badge, equipped per UUID, draw, reload | `extends lswegndsayogmp<Integer, bbftfvdgqbswhg>`; `implements asdlukzsygdwfk`; `lunar:badges.json`; `hkftdmcojqzaid(UUID)` | `BadgeManager` | [LOCAL] |
| `Lc.iioyalhcmtfotd.bbftfvdgqbswhg` | Badge record (id, name, description, resource, animated resource, released, animated) | record fields `int,String,String,ResourceLocation,ResourceLocation,Instant,boolean`; `provide()` writes `id,name,resource,resourceUi,animated,description` | `Badge` | [LOCAL] |
| `Lc.iioyalhcmtfotd.bakdnluqxnbcqm` | Owned badge (expiry, expiration reason, gifted) | `ptsujpqcymqmgk(OwnedBadge)`, `shmgsbkakosdjw(badge)`; uses `asdlukzsygdwfk` registry | `OwnedBadge` | [LOCAL] |
| `...ptqluowbnpxkso.asdlukzsygdwfk` | badge registry interface | `extends aiwnpaxkcvnqhk<Integer, bbftfvdgqbswhg>, nwquzoekthblej`; `jgxuxmqdoweheb()` map | `BadgeManager` interface | [LOCAL] |
| `Lc.ssmpdelqclmntm.abobsuhlnfztem.fqpdpmbusweppk` | per-player cosmetic state carrying the badge | fields `bbftfvdgqbswhg pgxzfknqvfysbu`; resolves `var0.getBadgeId()` through the registry | player badge state | [LOCAL] |
| `Lc.giyalgpffdomdb.fqyxmtwaasfwcn` | cosmetic/outfit entry carrying badge | field `pgxzfknqvfysbu` (Badge); `ibpkugtrjchzkz(Badge)` setter | outfit entry | [LOCAL] |
| `...spuyblqbnfqkja.fzcuunqozkeujk` | emote model/action registry and props loader | `lunar:emotes/models/entity/{default,default_simple,slim,slim_simple,legacy}.bobj`, `props.bobj`/`props_simple.bobj`, `entity/<name>.json`; logs `Emotes`/`Loaded common actions in %d ms` | `EmoteModel` loader | [LOCAL] |
| `...spuyblqbnfqkja.oapmkhdjhgwffe.avmlbhbuaxfhzg.tixtkdomyolljz.fcjfnmaaspjyjw` | BOBJ parser | `sfprurqrlzxjyd(InputStream)`; string `Found IK modifier in BOBJ, but bone ... doesn't exist` | BOBJ parser | [LOCAL] |
| `Lc.ssmpdelqclmntm.sqjflpppibolpu.uhjvgbektnzwvm` | BOBJ render state (+builder) | `toString` `BOBJRenderState.BOBJRenderStateBuilder(super=...)` | BOBJ render state | [LOCAL] |
| `...yqrwstsiilttzh.gjzzlwimdbuffp.ezjqaxfsubulkf` | emote definition metadata manager (`emotes.json`) | `lunar:emotes/emotes.json`; parses `particleEffect`, `stopOnMove`, `renderCloak`, `meshes[].show_at` | `EmoteDefinition` (gecko) | [LOCAL] |
| `...yqrwstsiilttzh.gjzzlwimdbuffp.gxrmprckhvsbxt` | emote metadata record base | superclass of `arlizwyrtpcqtr`, `mhlkfezdkbwqvk`, `xqxqeuzkbvrxtw` | `EmoteDefinition` base | [INFERRED] |
| `...yqrwstsiilttzh.gjzzlwimdbuffp.arlizwyrtpcqtr` | emote metadata variant | `extends gxrmprckhvsbxt` | `EmoteDefinition` variant | [INFERRED] |
| `...yqrwstsiilttzh.gjzzlwimdbuffp.mhlkfezdkbwqvk` | emote metadata variant | `extends gxrmprckhvsbxt` | `EmoteDefinition` variant | [INFERRED] |
| `...yqrwstsiilttzh.gjzzlwimdbuffp.xqxqeuzkbvrxtw` | emote metadata variant | `extends gxrmprckhvsbxt` | `EmoteDefinition` variant | [INFERRED] |
| `...yqrwstsiilttzh.gjzzlwimdbuffp.nrcdmhzkifawcv` | emote metadata enum | `public enum nrcdmhzkifawcv` in the metadata package | metadata enum | [INFERRED] |
| `...yqrwstsiilttzh.gjzzlwimdbuffp.vnmqmslgvcgubg` | emote metadata extension interface | `public interface vnmqmslgvcgubg` | metadata interface | [INFERRED] |
| `...spuyblqbnfqkja.zmirmrosmhjgjz.emzoxrxrfhibvn` | EmoteAnimator — plays emote animation on the player model | `implements idrgxcrvyhmlpl`; log `Emote animation '%s' is not loaded, skipping emote rendering until it is` | `EmoteAnimator` | [LOCAL] |
| `...spuyblqbnfqkja.zmirmrosmhjgjz.idrgxcrvyhmlpl` | emote controller interface | `extends vjihgdouueders` | `EmoteController` | [LOCAL] |
| `...spuyblqbnfqkja.zmirmrosmhjgjz.vjihgdouueders` | base emote controller interface | `bridge$getEmoteController()` returns it in render layer | `EmoteController` base | [LOCAL] |
| `Lc.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv.oyojnqzkhnamqs` | Apollo NPC emote/spray handler | registers `StartNpcEmoteMessage`, `StopNpcEmoteMessage`, `ResetNpcEmotesMessage`; sends `Emote.newBuilder().setId().setMetadata()` | Apollo NPC emote handler | [LOCAL] |
| `Lc.knhbakrabtjpmx.mmkxmesenjovkj.zlfeckgqaisnyy` | Apollo cosmetic message model with associated emote/spray ids | `addAllAssociatedEmoteIds`, `getAssociatedSprayIdsList()` | Apollo cosmetic model | [LOCAL] |
| `Lc.knhbakrabtjpmx.ibfwozknkqofbu` | Apollo cosmetic proto descriptor registry | `.add(Emote.getDescriptor())`, `StartNpcEmoteMessage`, `StopNpcEmoteMessage`, `ResetNpcEmotesMessage` | Apollo descriptor registry | [LOCAL] |
| `Lc.ydptiubsdwnvdh.bwpwajiczcwmzt` | global WebSocket client owning Emote/Spray/Badge service stubs | fields `EmoteService.Interface pjgntdubhbvkgv`, `SprayService.Interface mfrxaajfocdtsi`, `BadgeService.Interface puzjcdacqncrxo`; login handlers | `LunarWebSocket` | [LOCAL] |
| `Lc.ydptiubsdwnvdh.hmkqqokkgazhiw` | emote push listener | imports `SharedEmoteCompletePush`, `StopEmotePush`, `UseEmotePush` | push listener | [LOCAL] |
| `Lc.davigbfagmmsdp.qbuigfjzpvwzgm` | emote preview renderer (locker/wheel model) | looks up `jdqsdivcadrhqo`, builds preview from `qmfgfkqskgpxvf`/`yioztkwwmvhbcd` | `EmoteModelRenderer` | [INFERRED] |
| `Lc.davigbfagmmsdp.oeofmtxubvhjbs` | join-emote prompt in chat/GUI | string `gui.emotes`, `joinEmotePrompt`, emote name + player name | join prompt | [LOCAL] |
| `Lc.bxsnzbdupcdlde.ivkaurthiagujx.imjmkxbiyblipc.pxdvjkolcymliu` | emote login event wrapper | `extends gvugfbbtcqsmqh`; field `LoginResponse njkhlryyumzfcx`; `admcqlccanhiyg()` | login wrapper | [LOCAL] |
| `Lc.bxsnzbdupcdlde.ivkaurthiagujx.imjmkxbiyblipc.tnkzvhtbwlhgys` | spray login event wrapper | `extends gvugfbbtcqsmqh`; field `LoginResponse nlbcarbzpbztoo`; `inilbsyrmxtpvn()` | login wrapper | [LOCAL] |
| `Lc.bxsnzbdupcdlde.ivkaurthiagujx.imjmkxbiyblipc.dzpbaamritpwfo` | equipped-cosmetics push event wrapper | `extends gvugfbbtcqsmqh`; UUID, boolean, three ints, `List<EquippedCosmetic>` | cockpit push wrapper | [LOCAL] |

Notes: the generated `com.lunarclient.websocket.{emote,spray,badge}.v1.*` proto classes
(EmoteService, SprayService, BadgeService, pushes, LoginResponse, etc.) are the wire
contract and are deliberately not table rows. Classes that only consume the localisation
service `srombggdcvsrrz` were not pulled in. No emote-wheel overlay class carries
`emoteWheel`/`radial` in its constant pool; the wheel is driven by
`...witpntmnmvjldu.prabrtxcglnrif` and the web UI.

Counts: 61 classes mapped — 48 high confidence [LOCAL], 13 medium [INFERRED], 0 low.
Decompiled by me: 0 (the corpus tree in `%TEMP%\lunar-full-src` covered every class;
no Vineflower run was needed). The full needle sweep hit 242 files; the rest are the
generated `websocket.*` protos, Apollo API protos, unrelated SkyBlock/account classes,
and the Caffeine cache false positive on "Bounded".

## JSON index

```json
[
  {"obf":"jdqsdivcadrhqo","role":"EmoteManager","evidence":"emote.v1 imports; ownedEmotes/equippedEmotes/freeLunarPlusEmote strings; cdsnyatxuxderc, durdzjpgecnzew, lyhwzlcdadmrfv, umyttpbvnbdrke, lsqomoxhfmztta","reversal":"EmoteManager","confidence":"[LOCAL]"},
  {"obf":"aozncicuvvxzny","role":"emote definition/instance","evidence":"value type of rklqgcatidrwtj; returned by jdqsdivcadrhqo.qesmhuibuazwnc(int)","reversal":"EmoteImpl","confidence":"[INFERRED]"},
  {"obf":"davigbfagmmsdp.tsclxgqaqqnmou","role":"equipped emote record (emoteId, slot, jamId)","evidence":"ctor (int,int,int); getEmoteId(); built from EquippedEmote","reversal":"EquippedEmote","confidence":"[LOCAL]"},
  {"obf":"rklqgcatidrwtj","role":"shared manager interface for emotes and sprays","evidence":"extends aiwnpaxkcvnqhk<UUID,aozncicuvvxzny>; qesmhuibuazwnc(int), durdzjpgecnzew, lyhwzlcdadmrfv(int,int)","reversal":"EmoteController interface","confidence":"[LOCAL]"},
  {"obf":"zcllunsjumkzwd","role":"provider registration binding rklqgcatidrwtj to EmoteManager","evidence":"undapnfobqimoj(25000, rklqgcatidrwtj.class, jdqsdivcadrhqo::new)","reversal":"EmoteManager registration","confidence":"[LOCAL]"},
  {"obf":"jmkmslxjuxulpd","role":"cosmetics model manager (emote model map, props, sync)","evidence":"tniyyjpzorocqt<wybdbbojwkneor>; fdrcspwuqckfsh(), kropfeqvwfqoyk(), sync()","reversal":"EmoteModel manager","confidence":"[INFERRED]"},
  {"obf":"uamwahtjxsovzt","role":"OutfitManager","evidence":"extends lswegndsayogmp<UUID,fxtykuhrhzgdox>; Outfit/OutfitTree/UpdateOutfitRequest imports; nrgbkhsfckvexd","reversal":"OutfitManager","confidence":"[LOCAL]"},
  {"obf":"fxtykuhrhzgdox","role":"Outfit model","evidence":"implements ruqozytktnspky; Outfit.Builder; tgypykhpcgsjei(Outfit), ohurehwdewptbj(OutfitTree); badge field","reversal":"Outfit","confidence":"[LOCAL]"},
  {"obf":"pjbodaukxgrytt","role":"ConditionalOutfitTree","evidence":"OutfitTree.ConditionalOutfit; inner bcdmalrfiknonv(mbypwgkprkpvsp,fxtykuhrhzgdox); uzieaastodozvz(rjabclwhrdhrtb)","reversal":"ConditionalOutfitTree","confidence":"[LOCAL]"},
  {"obf":"pujjcdwcanomqa","role":"outfit / equipped-cosmetics option list with codec","evidence":"Codec<Map<String,adikhdsmrnrgid>>; List<dxdbnrkqlovdpz>; registered at 39000","reversal":"Outfit options","confidence":"[INFERRED]"},
  {"obf":"ufbpuhaowqhbkz","role":"emote options interface","evidence":"extends lgdnbmqqgpxbho<Integer>, nwquzoekthblej; uahmzfbuhjazza()","reversal":"emote options","confidence":"[LOCAL]"},
  {"obf":"seypqcxzpncmde","role":"emote options implementation and UI list","evidence":"extends tniyyjpzorocqt<Integer>; record blzndgyojbwjxj; reads jmkmslxjuxulpd map","reversal":"emote options screen","confidence":"[LOCAL]"},
  {"obf":"yeecbwjcclumci","role":"interface exposing rendered emote count","evidence":"int getRenderedEmotes()","reversal":"HUD counter","confidence":"[LOCAL]"},
  {"obf":"xtylmayfvnteio","role":"emote render statistics","evidence":"implements yeecbwjcclumci; constants 300/30/270; setRenderedEmotes","reversal":"HUD/debug overlay","confidence":"[LOCAL]"},
  {"obf":"xydcqjzbovxjgc","role":"emote settings/reset page","evidence":"extends tniyyjpzorocqt<Void>; static 2 and 4; reads jmkmslxjuxulpd and uamwahtjxsovzt","reversal":"settings UI page","confidence":"[INFERRED]"},
  {"obf":"prabrtxcglnrif","role":"emote + spray wheel input and keybinds","evidence":"emoteWheelKeybind, joinEmoteKeybind, sprayWheelKeybind, spraySnapKeybind, sprayAlwaysSnap, spray1..8Keybind, removeSprayKeybind, sprayKeys","reversal":"wheel controller","confidence":"[LOCAL]"},
  {"obf":"qkooxqgixkfyvd","role":"emote/spray keybind options model","evidence":"editedEmotes, knownEmotes, editedSprays, knownSprays","reversal":"options model","confidence":"[LOCAL]"},
  {"obf":"isabrxzubkzdsf","role":"emote/spray render settings","evidence":"renderEmotes, renderEmoteParticles, pairedEmoteJoinRadius, groupEmoteJoinRadius, useSimpleEmoteModels, renderSprays, sprayRenderMode","reversal":"settings model","confidence":"[LOCAL]"},
  {"obf":"rkvvkvpgbhixig","role":"spray settings page","evidence":"sprayKeys string; implements powivkqmgbqahz","reversal":"spray options page","confidence":"[LOCAL]"},
  {"obf":"sgoqurayaastem","role":"spray options page (wheel settings)","evidence":"sprayOptions string; implements jiisrrsfutmvgh","reversal":"spray options page","confidence":"[LOCAL]"},
  {"obf":"hcvxhistecuoav","role":"spray render mode enum holder","evidence":"NORMAL(offVanilla,1,2), HIGHEST(highest,2,6), HIGH(high,5,3)","reversal":"sprayRenderMode values","confidence":"[LOCAL]"},
  {"obf":"jiisrrsfutmvgh","role":"sort mode enum interface","evidence":"LAST_MODIFIED, ALPHABETICAL, CUSTOM","reversal":"list sort modes","confidence":"[LOCAL]"},
  {"obf":"stypmclwdsrmeg","role":"wheel controller interface","evidence":"prabrtxcglnrif extends zzwxaftwjuscdq implements stypmclwdsrmeg","reversal":"wheel interface","confidence":"[LOCAL]"},
  {"obf":"yhoetreyratdes","role":"keybind options interface","evidence":"qkooxqgixkfyvd extends wvijravwwsuivj implements yhoetreyratdes","reversal":"options interface","confidence":"[LOCAL]"},
  {"obf":"noskzayixfchmi","role":"settings extension interface","evidence":"isabrxzubkzdsf extends zzwxaftwjuscdq implements noskzayixfchmi","reversal":"settings interface","confidence":"[LOCAL]"},
  {"obf":"vlkwwbzvzhmsee","role":"SprayManager/renderer","evidence":"spray.v1 imports; sprays.json; spraySound1..4.ogg; ownedSprays/equippedSprays/freeLunarPlusSprays; max active sprays","reversal":"SprayManager","confidence":"[LOCAL]"},
  {"obf":"rhavwbsnjdzhvh","role":"spray definition from sprays.json","evidence":"12-arg ctor; toString SprayEntry{id=,name=}","reversal":"SprayEntry","confidence":"[LOCAL]"},
  {"obf":"wgjdrjcomfmdfh","role":"placed spray instance","evidence":"implements ctkcwonrpxcuve; spray, Vector3f, facing, rotation fields","reversal":"SprayPlacementImpl","confidence":"[INFERRED]"},
  {"obf":"nmuoumlijnzojy","role":"spray placement tracker/quad model","evidence":"implements ctkcwonrpxcuve; field tjvcmrwnxixihc; returned by aqcpszgiaxnyeu()","reversal":"SprayPlacementTracker","confidence":"[INFERRED]"},
  {"obf":"ctkcwonrpxcuve","role":"spray placement interface + matrix helper","evidence":"extends kozjbgnrujkvle; giueeghnvtkste(Vector3f,zifrcqwlcvegnq,float)","reversal":"SprayPlacement","confidence":"[LOCAL]"},
  {"obf":"qccdxpqhmqnydm","role":"jam playback manager","evidence":"GetJamPlaybackRequest import; xumthyjwnuallf().get(id)","reversal":"jam manager","confidence":"[LOCAL]"},
  {"obf":"odxppssmqhomlu","role":"jam entry","evidence":"element of qccdxpqhmqnydm list; getId()","reversal":"jam entry","confidence":"[LOCAL]"},
  {"obf":"rhwcgqgjthjkep","role":"BadgeManager","evidence":"lunar:badges.json; extends lswegndsayogmp<Integer,bbftfvdgqbswhg>; implements asdlukzsygdwfk; hkftdmcojqzaid(UUID)","reversal":"BadgeManager","confidence":"[LOCAL]"},
  {"obf":"bbftfvdgqbswhg","role":"Badge record","evidence":"record int,String,String,ResourceLocation,ResourceLocation,Instant,boolean; provide() writes id,name,resource,resourceUi,animated,description","reversal":"Badge","confidence":"[LOCAL]"},
  {"obf":"bakdnluqxnbcqm","role":"Owned badge (expiry, reason, gifted)","evidence":"ptsujpqcymqmgk(OwnedBadge); shmgsbkakosdjw(badge)","reversal":"OwnedBadge","confidence":"[LOCAL]"},
  {"obf":"asdlukzsygdwfk","role":"badge registry interface","evidence":"extends aiwnpaxkcvnqhk<Integer,bbftfvdgqbswhg>; jgxuxmqdoweheb() map","reversal":"BadgeManager interface","confidence":"[LOCAL]"},
  {"obf":"fqpdpmbusweppk","role":"per-player cosmetic state carrying the badge","evidence":"field pgxzfknqvfysbu; resolves getBadgeId() through registry","reversal":"player badge state","confidence":"[LOCAL]"},
  {"obf":"fqyxmtwaasfwcn","role":"cosmetic/outfit entry carrying badge","evidence":"field pgxzfknqvfysbu; ibpkugtrjchzkz(Badge)","reversal":"outfit entry","confidence":"[LOCAL]"},
  {"obf":"fzcuunqozkeujk","role":"emote model/action registry and props loader","evidence":"lunar:emotes/models/entity/*.bobj; props.bobj; entity/<name>.json; Emotes log","reversal":"EmoteModel loader","confidence":"[LOCAL]"},
  {"obf":"fcjfnmaaspjyjw","role":"BOBJ parser","evidence":"sfprurqrlzxjyd(InputStream); IK modifier log","reversal":"BOBJ parser","confidence":"[LOCAL]"},
  {"obf":"uhjvgbektnzwvm","role":"BOBJ render state and builder","evidence":"toString BOBJRenderState.BOBJRenderStateBuilder(super=...)","reversal":"BOBJ render state","confidence":"[LOCAL]"},
  {"obf":"ezjqaxfsubulkf","role":"emote definition metadata manager","evidence":"lunar:emotes/emotes.json; particleEffect, stopOnMove, renderCloak, meshes[].show_at","reversal":"EmoteDefinition (gecko)","confidence":"[LOCAL]"},
  {"obf":"gxrmprckhvsbxt","role":"emote metadata record base","evidence":"superclass of arlizwyrtpcqtr, mhlkfezdkbwqvk, xqxqeuzkbvrxtw","reversal":"EmoteDefinition base","confidence":"[INFERRED]"},
  {"obf":"arlizwyrtpcqtr","role":"emote metadata variant","evidence":"extends gxrmprckhvsbxt","reversal":"EmoteDefinition variant","confidence":"[INFERRED]"},
  {"obf":"mhlkfezdkbwqvk","role":"emote metadata variant","evidence":"extends gxrmprckhvsbxt","reversal":"EmoteDefinition variant","confidence":"[INFERRED]"},
  {"obf":"xqxqeuzkbvrxtw","role":"emote metadata variant","evidence":"extends gxrmprckhvsbxt","reversal":"EmoteDefinition variant","confidence":"[INFERRED]"},
  {"obf":"nrcdmhzkifawcv","role":"emote metadata enum","evidence":"public enum in metadata package","reversal":"metadata enum","confidence":"[INFERRED]"},
  {"obf":"vnmqmslgvcgubg","role":"emote metadata extension interface","evidence":"public interface in metadata package","reversal":"metadata interface","confidence":"[INFERRED]"},
  {"obf":"emzoxrxrfhibvn","role":"EmoteAnimator","evidence":"implements idrgxcrvyhmlpl; Emote animation '%s' is not loaded log","reversal":"EmoteAnimator","confidence":"[LOCAL]"},
  {"obf":"idrgxcrvyhmlpl","role":"emote controller interface","evidence":"extends vjihgdouueders","reversal":"EmoteController","confidence":"[LOCAL]"},
  {"obf":"vjihgdouueders","role":"base emote controller interface","evidence":"bridge$getEmoteController() return type","reversal":"EmoteController base","confidence":"[LOCAL]"},
  {"obf":"oyojnqzkhnamqs","role":"Apollo NPC emote/spray handler","evidence":"StartNpcEmoteMessage/StopNpcEmoteMessage/ResetNpcEmotesMessage; Emote.newBuilder().setId().setMetadata()","reversal":"Apollo NPC emote handler","confidence":"[LOCAL]"},
  {"obf":"zlfeckgqaisnyy","role":"Apollo cosmetic message model","evidence":"addAllAssociatedEmoteIds; getAssociatedSprayIdsList()","reversal":"Apollo cosmetic model","confidence":"[LOCAL]"},
  {"obf":"ibfwozknkqofbu","role":"Apollo cosmetic proto descriptor registry","evidence":"add(Emote.getDescriptor()); StartNpcEmoteMessage; StopNpcEmoteMessage; ResetNpcEmotesMessage","reversal":"Apollo descriptor registry","confidence":"[LOCAL]"},
  {"obf":"bwpwajiczcwmzt","role":"global WebSocket client owning Emote/Spray/Badge stubs","evidence":"EmoteService.Interface pjgntdubhbvkgv; SprayService.Interface mfrxaajfocdtsi; BadgeService.Interface puzjcdacqncrxo; login handlers","reversal":"LunarWebSocket","confidence":"[LOCAL]"},
  {"obf":"hmkqqokkgazhiw","role":"emote push listener","evidence":"SharedEmoteCompletePush/StopEmotePush/UseEmotePush imports","reversal":"push listener","confidence":"[LOCAL]"},
  {"obf":"qbuigfjzpvwzgm","role":"emote preview renderer","evidence":"looks up jdqsdivcadrhqo; builds preview from qmfgfkqskgpxvf/yioztkwwmvhbcd","reversal":"EmoteModelRenderer","confidence":"[INFERRED]"},
  {"obf":"oeofmtxubvhjbs","role":"join-emote prompt","evidence":"gui.emotes joinEmotePrompt string; emote name + player name","reversal":"join prompt","confidence":"[LOCAL]"},
  {"obf":"pxdvjkolcymliu","role":"emote login event wrapper","evidence":"extends gvugfbbtcqsmqh; LoginResponse field; admcqlccanhiyg()","reversal":"login wrapper","confidence":"[LOCAL]"},
  {"obf":"tnkzvhtbwlhgys","role":"spray login event wrapper","evidence":"extends gvugfbbtcqsmqh; LoginResponse field; inilbsyrmxtpvn()","reversal":"login wrapper","confidence":"[LOCAL]"},
  {"obf":"dzpbaamritpwfo","role":"equipped-cosmetics push event wrapper","evidence":"extends gvugfbbtcqsmqh; UUID, boolean, three ints, List<EquippedCosmetic>","reversal":"cockpit push wrapper","confidence":"[LOCAL]"}
]
```
