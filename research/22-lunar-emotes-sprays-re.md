# 22 - Lunar emotes, sprays and badges on 1.8.9

Reverse-engineering desk. Read-only: `lunar.jar` classes (extracted to `%TEMP%`), the Lunar
textures tree, `research/09-intel-sweep.md` §2.2, `research/15-web-intel-sweep.md`, and our
`crates/ojbs-render/src/bobj.rs` + `crates/ojbs-cosmetics/src/emotes.rs`.

All Lunar class names below are the obfuscated names exactly as they exist in the jar; the
package prefix `com.moonsworth.lunar.client` is abbreviated `Lc` and
`com.moonsworth.lunar.client.muklklrfetawuw.mcgaomixyceohd.spuyblqbnfqkja` is abbreviated
`Emote` (it is Lunar's whole emote subsystem). Tags: **[LOCAL]** = read from this machine,
**[INFERRED]** = deduced, **[DOC]** = changelog/docs, **[COM]** = community source already
captured in `research/01-protocol-dossier.md` §3.3.

---

## 1. Class map

### 1.1 Emote core (`Emote.*` = `...mcgaomixyceohd.spuyblqbnfqkja`)

| Class (short) | Role | Evidence |
|---|---|---|
| `sblgpmeckbaacv` | Feature bootstrap (`bootstrap()`, `section()`, `priority()`), implements `util.ekiqxbyrbiftqh`. Registers the subsystem at PRE_INIT. | [LOCAL] class signature; `META-INF/lunar/genesis/lunar_feature-emotes.json` lists the feature for `v1_8`. |
| `fzcuunqozkeujk` | Model registry + loader. Loads the player entity models, `props.bobj` / `props_simple.bobj`, every action file, `emotes.json`; validates that each entity model has all `Armature` bones (throws `AssertionError` otherwise); registers render/event callbacks. | [LOCAL] `fzcuunqozkeujk.<init>` strings `lunar:emotes/models/entity/default.bobj`, `.../slim.bobj`, `.../default%s.bobj` + `_1_7`, `lunar:emotes/models/props.bobj`, `lunar:emotes/models/props_simple.bobj`, `Some player models are missing bones...`. |
| `fzcuunqozkeujk$gklujwdrbxyztg` | Record of one entity-model variant: name, resource path, boolean (simple/legacy). | [LOCAL] inner-class constructor `(String,String,Z)`. |
| `yqrwstsiilttzh.gjzzlwimdbuffp.ezjqaxfsubulkf` | `emotes.json` index parser: reads `emotes`, `props`, `actions`, `meshes`; per emote reads `name`, `duration`, `id`, `looping`, `particleEffect`, `author`, `morph`, `stopOnMove`, `renderCloak`, `renderWings`, `renderBodywear`, `interaction`, `interactRange`, `loopTick`, `finishAction`, `partnerFinishAction`, `poseTimeout`, and mesh `name`/`show_at`. | [LOCAL] constant-pool strings in method `mdrmdsnpsxykem`. |
| `oapmkhdjhgwffe.avmlbhbuaxfhzg.tixtkdomyolljz.fcjfnmaaspjyjw` | The BOBJ parser (`sfprurqrlzxjyd(InputStream)` → parsed model, `fqowjgagyvksnl` merge, `cxxmtggtnrqoye` mesh map, `kbvdxqynvyzlpn` bone map). | [LOCAL] signatures. |
| `...tixtkdomyolljz.enmoiqtgipotuw` | One keyframe: `value`, time, interpolation enum, four Bezier handles; `gkysgpmtmbljxb(t, next)` samples. | [LOCAL] fields `value`, `aosmsxwzxbxgzi`, `cwzvuoalpivdoo`, `ybzemoyzvvekuh`, `kukkvbvuqayhsi`, `vgkmtcfhlmmysa`. |
| `...enmoiqtgipotuw$qliqozkbntnbjc` | Interpolation enum `CONSTANT`, `LINEAR`, `BEZIER`, abstract `interpolate(from, t, to)`. BEZIER solves a cubic with the four handles (epsilon `1.0E-5`, tolerance `5.0E-4`). | [LOCAL] `$qliqozkbntnbjc$3.interpolate` float constants `1.0E-5`, `5.0E-4`. |
| `...blzztutepuvmob` | One animation track for a bone (`path`, `index`, keyframe list): `nrysaalrytxjkg(t)` sample, `ngoklfgudvsqtj(t, bool)`. | [LOCAL] fields `path`, `index`, `feixbmxbeekdyn`; methods. |
| `...gkxalhosmtylej` | Bone with a list of tracks; `ifsispbgfoxkwv(bone, t)` and `wzztvgyzfjohfo(bone, t, weight)` blend tracks into the pose; `getDuration()`. | [LOCAL] signature. |
| `...cbjfofnrilvley` | One animation (`an` block): name → bone map, `getDuration()`. | [LOCAL]. |
| `...cvfgedzzhsgqxm` | Armature pose: named bones with parent/child links, per-bone matrices, `tsfusberskoloh()`/`jzvkrvnrdldxgp()` update, `jcssjjozqxqccb(Matrix4f, boneName)` apply. | [LOCAL] fields `name`, `vzxqtkmjjzzphv`, `isubjwphhrbiay`, `azispufalqfpny`, `xcuhnfgjqfddzt`. |
| `...xsmeghtssdlwoj` | One bone: index, name, parent, children, rest vectors, local/world matrices; `pramtdgfhxjuqp(parent)` composes. | [LOCAL] fields `pttofjciekoopg`, `ossxbiyayfuyjh`, `ypbnjayemezgzr`, `anelnnfdrgukgg`, `bgnhprtdhkhwbn`, `qykltdxdjzwobe`. |
| `...wsgixmlnvpsibt` | Keyframe channel entry (bone, channel index, boolean). | [LOCAL]. |
| `...fwodkcduihgaix` | A loaded model: name, mesh list, animation map, animator factory, GL buffer handles. | [LOCAL] `djgrdzvrhuhxhv`, `valflnyjjtrojt`, `gtnivekiatviwd`. |
| `...aiynrulfjurwtg` | One sub-model/mesh: name, GL buffers, bone it is skinned to (`fjjwfhgdvrfsuk`), texture resolution `qsvyohbcmwczlz(renderState)`, render `kyygtqvcfztaum`. | [LOCAL] fields `name`, `fjjwfhgdvrfsuk`, `ankpurlvwxqndx`, `yzzgzxzkwbkera`, `hnkyslduznjnxh`. |
| `...qxiykbqyzrewos.lrahzarjvvrayo` | Emote definition: name, scale, mesh maps, per-mesh render states `jpliycevropoax`, `rivberveqnyoaq(other)` merge. | [LOCAL] fields. |
| `...lrahzarjvvrayo$jpclvvoejfgzuh` | Emote + start timestamp (`fkjzapbxpybezc` long). | [LOCAL]. |
| `...icmqzsrhponccq` / `...mikkexsbplxslg` | Mesh state table and one mesh state (name, visible/normals flags, floats, tick, `isDefault()`). | [LOCAL] fields `fqqcbsirpbemnc`; `oeknfxizmkerbm(name)`, `eqorawjtlqiodo(name)`. |
| `...pxydlsfroxrpyq` | The emote controller/renderer: resolves the model + emote by name, builds the pose, renders head/body/arms/legs/armor/hands, attaches props, handles first/third person. | [LOCAL] `fgjiqzbpzjzazb()` calls `hfzwhhqmrletkp.moymtimfdieqhp(name)` and `.ksgvctdfmklugm(name)`, then `rivberveqnyoaq`, `vfefjvsfmtqxye`, `uzfgsaxomtnruu.createAnimator(fyvwegcdeldgan)`, `zfgcaywckikvnv.aahmbiavokgdwh(action)`; `ehiyicilafnxej()` compares elapsed/duration then calls `fgjiqzbpzjzazb()`. |
| `...zfgcaywckikvnv` | Animator: holds every action state, the currently playing set, `createAnimator(emote)`, `refresh()`, `aahmbiavokgdwh(action)`. | [LOCAL] fields/methods, many `tuuvsgzfzagqjt` fields. |
| `...tuuvsgzfzagqjt` | One playing action: animation, mesh state, priority, tick, loop flag, duration; `update()`, `dnznmzbxsjbugd(t)`, `ppphrrnvxhsdna(t)`, `dkicosdrtliqhg()`. | [LOCAL]. |
| `...uzfgsaxomtnruu` | Animator factory interface: `createAnimator(fyvwegcdeldgan)`. | [LOCAL]. |
| `...xmtrhnlarfqrpr` | Pose snapshot cache: frame, time, bone matrices, weights; `cjuryeyoxxwuol(model, frame, t)`, `restore()`, `clear()`. | [LOCAL]. |

### 1.2 Emote manager, wheel and data

| Class | Role | Evidence |
|---|---|---|
| `Lc.fezrnkshcocqyz.ptqluowbnpxkso.jdqsdivcadrhqo` | **EmoteManager** (also implements the shared cosmetic-manager interface `rklqgcatidrwtj`). Owns per-player emote state, equipped slots, owned list, WebSocket calls, partner emotes, render hook. | [LOCAL] `cdsnyatxuxderc(player, UseEmotePush)`, `durdzjpgecnzew(emote)`, `lyhwzlcdadmrfv(int,int)`, `wgbminwpdjqdit(UUID,UUID)`, `umyttpbvnbdrke(UUID,UUID,int,int,boolean)`, `affigmxobbimfv(player,float,float)`, `lsqomoxhfmztta(UseEmotePush)`. |
| `Lc.fezrnkshcocqyz.ptqluowbnpxkso.jmkmslxjuxulpd` | Cosmetic/emote store: owned items, equipped slots, per-UUID entries, textures, badges; syncs with the WebSocket. | [LOCAL] fields `tiwpygrdmdyicf`, `nfvobxrsvpbgah`, `sjrrjcujreqowc`, `npqmpugyusuepa`, `hammcrdycgxhbm`; methods `szldbudqmbjlle`, `nbyxgntjcbupya`, `wcrnxflgmbejtv`, `omapovaworavig`. |
| `Lc.ssmpdelqclmntm.uapjffddqyuhue.vqaaswyigmxsck` | Base emote item: id, name, resource, metadata, timestamps, category. | [LOCAL] implements `aozncicuvvxzny`; fields `fqwrdtxqndqumt`, `qinsuvmeablyix`. |
| `...uapjffddqyuhue.aozncicuvvxzny` | Shared emote/spray interface: `getId()`, `getName()`, `getMetadata()`, `getResource()`, `yxtxndfhnpqyxc()`. | [LOCAL]. |
| `Lc.ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.*` | In-game Locker/settings pages for emotes, sprays, badges; `ggiklkyijfxfej` registers the `cosmetics`, `outfits`, `lunarPlus`, `emotes`, `badges`, `savedSkins`, `sprays` settings sections. | [LOCAL] `ggiklkyijfxfej.xkfugjdyhxvvuk` strings. |
| `Lc.ui.osr.aoxzbkdoqtmttp.yqrlxlrxzcvqku` | Settings-section descriptor enum (`getPath()`, flags, icons); one constant per section incl. emotes/sprays/badges. | [LOCAL] fields `umrhjqpqxqdkww`, `ycazhjhkofqprc`. |
| `Lc.fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.*` | Settings widgets for emote and spray behaviour (many `muykmylajrcgzz` option references). | [LOCAL] e.g. `prabrtxcglnrif`, `isabrxzubkzdsf`. |
| `Lc.davigbfagmmsdp.tsclxgqaqqnmou` | One emote loadout entry (`emote`). | [LOCAL] class name matched the `emote` string; used by `jmkmslxjuxulpd` and `jdqsdivcadrhqo`. |

**Emote wheel status:** no class in this build carries `emoteWheel`, `emote_wheel`, `EmoteWheel` or
`radial` in its constant pool [LOCAL, negative search over all 19,499 classes]. What is proven:
the wheel keybind is a user config value (`emoteWheelKeybind`, seen as `KEY_G` in
`Default/controls.json`, `research/04-launcher-ux.md` §controls) and selection is handled by
`jdqsdivcadrhqo.lyhwzlcdadmrfv(int slot, int id)` + `durdzjpgecnzew(emote)` [LOCAL]. The wheel
overlay renderer itself is `[INFERRED]` to be an unnamed HUD screen that calls those two
methods; it was not identified by name.

### 1.3 Spray

| Class | Role | Evidence |
|---|---|---|
| `Lc.fezrnkshcocqyz.ptqluowbnpxkso.vlkwwbzvzhmsee` | **SprayManager/renderer**, implements `rklqgcatidrwtj`. Registry id→spray, active sprays per player, placement, ray trace, quad build, expiry, max active constant `8`. | [LOCAL] `ltwgjahytujuod(UUID,int,BlockPos,Direction,float,long,int)`, `etzxepahdiifcv(spray, Matrix4f, Direction, boolean)`, `ctkcwonrpxcuve.giueeghnvtkste(...)`, `vibyyftmekqlqb(...)`, `getMaxActiveSprays()`, field `vvvovdssjxnrpb = 8`. |
| `...ptqluowbnpxkso.rklqgcatidrwtj` | Spray manager interface shared with `jdqsdivcadrhqo`: `qesmhuibuazwnc(int)` lookup by id, `durdzjpgecnzew(spray)`, `cnpaeircvowpge(context)`. | [LOCAL] signatures. |
| `...dscllssadqnsuf.rhavwbsnjdzhvh` | Spray definition from `sprays.json`: id, name, resource, width, height, offsetX/Y, canCover/animated/glowing, duration; `getResource()`, `getDuration()`. | [LOCAL] 12-arg constructor matching the JSON fields exactly. |
| `...dscllssadqnsuf.wgjdrjcomfmdfh` | One placed spray: definition, spawn time, position, facing, rotation, corners, owner id. | [LOCAL] fields `xmvhsybbcvpgfo`, `asbauoaugxrpjp`, `wncsapsvaswvjq`, `kmjueoqlxrzewu`, `qiqgemnjqjtioe`, `esdhisaqfnhpqs`, `kreldqwbwtjktn`. |
| `...dscllssadqnsuf.ctkcwonrpxcuve` | Placed-spray interface + static matrix builder `giueeghnvtkste(Vector3f pos, Direction facing, float rotation)`; defaults return width/height from the definition. | [LOCAL]. |
| `...dscllssadqnsuf.nmuoumlijnzojy` | Pending/unconfirmed spray placement (valid flag, rotation, corners), `fspsoxwojzxxqw(...)` validates against world. | [LOCAL]. |

### 1.4 Badges

| Class | Role | Evidence |
|---|---|---|
| `Lc.fezrnkshcocqyz.ptqluowbnpxkso.rhwcgqgjthjkep` | **BadgeManager**: parses `lunar:badges.json`, owns id→badge map, per-UUID equipped badge, draws badges (`kazumxkluytmvx`, `zgiiqcnyfnpizp`), textures reload. | [LOCAL] `jskuwftsjpjzpo` strings `id`, `name`, `description`, `resource`, `releasedAt`, `animated`, `.webp`, `.gif`, `BadgeManager`, `Loaded %d badges`; `hkftdmcojqzaid(UUID)`. |
| `Lc.iioyalhcmtfotd.bbftfvdgqbswhg` | Badge record: id, name, description, resource, animated resource, released date, animated flag. | [LOCAL] record components (`int`, `String`, `String`, `ResourceLocation` x2, `Instant`, `boolean`). |
| `Lc.iioyalhcmtfotd.bakdnluqxnbcqm` | Owned badge (expiry, expiration reason), built from `websocket.badge.v1.OwnedBadge`. | [LOCAL] `ptsujpqcymqmgk(OwnedBadge)`, `shmgsbkakosdjw(badge)`. |
| `Lc.ssmpdelqclmntm.ygkraympifupqu.wospsvkpidfirw.fxtykuhrhzgdox` | Player cosmetic profile (per-UUID): equipped badge, cosmetics, outfits. | [LOCAL] `nmjklbojckoyls()` used by badge and nametag code. |
| `Lc.szqtukmelnhzeu.nfqkzzifmvsonp.bjxfceymkxzugs.xlcokvfdwwrlbz.exemyzezguvthv` | Tab-list entry badge renderer (12×12 / 8 px constants). | [LOCAL] constants `jlzxaczjncihts=12`, `dapgvggbjagjyj=8`; draws through `fbxafnhiplxzqo` (player-list entry) with the `12`/`8` px constants. |
| `Lc.szqtukmelnhzeu.nfqkzzifmvsonp.eyxpwpscxrmdcp.xcxekhvcdqbdom` | Nametag HUD module: draws badge next to the name (`apuqfzcjqonmeq(DrawContext,float,float,UUID)`, static `kslgstjoyhbxwz(...)`), owns many `xbypqowvbvnpmq` options. | [LOCAL] method signatures with UUID. |

### 1.5 Network and Apollo

| Class | Role | Evidence |
|---|---|---|
| `Lc.ydptiubsdwnvdh.bwpwajiczcwmzt` | Lunar **WebSocket client**: owns one service stub per feature, including `EmoteService`, `SprayService`, `BadgeService`; login/push handlers. | [LOCAL] fields `pjgntdubhbvkgv`, `mfrxaajfocdtsi`, `puzjcdacqncrxo`; `jukaogixbeomut(emote.LoginResponse)`, `lkqkzohmtjmeva(spray.LoginResponse)`, `qaaivghlncogwn(badge.LoginResponse)`. |
| `Lc.onhbhmvgdlusaw.ssjkmhglnxnvhc` | Plugin channel registration: constant `"lunarclient:pm"`, channel lists. | [LOCAL] field `jtnzsqrafsprpk`, methods `qydpfrlivoremh`, `lztupmrjdvteab`. |
| `Lc.vlspwwxersubbc.mobdkczbazfcjd` | Maintains REGISTER/UNREGISTER channel sets for `lunarclient:pm`. | [LOCAL] fields `xdeiphptiyczqh`, `pozkslcvtrhpux`; `sftqehavjmbmaj(List,boolean)`. |
| `Lc.knhbakrabtjpmx.jfsirfzndwwttr` | Apollo packet manager over plugin channels `apollo:json` and `lunarclient:pm`; parses protobuf JSON; holds `CheckAuthorizedFeaturesResponse`. | [LOCAL] constants `apollo:json`, `lunarclient:pm`; `luzwfezikhbjvg()`, `mzkkmcjuhgqgbf(int, CheckAuthorizedFeaturesResponse)`. |
| `Lc.knhbakrabtjpmx.aedvujxjqwfcdl.cozxcfjlhatwtv.oyojnqzkhnamqs` | Apollo cosmetic module handler: NPC cosmetics, NPC emotes, sprays. | [LOCAL] `ggspafblawezic(StartNpcEmoteMessage)`, `unmauzteiuulxz(StopNpcEmoteMessage)`, `lmuuqkjdtlhirs(ResetNpcEmotesMessage)`, `vxhzagahojsxsd(DisplaySprayMessage)`, `rzsrkxjccxyuyf(RemoveSprayMessage)`, `upzqodcsvnrcxi(ResetSpraysMessage)`, `jrliwyiryeaofi(UUID)`. |

---

## 2. Playback pipeline

1. **Index.** `ezjqaxfsubulkf.mdrmdsnpsxykem` reads `emotes.json`: `props` (54 paths), `actions`
   (188 paths), `meshes` (54 named mesh states with `visible`, `normals`, `texture`), `emotes`
   (184 entries with `id`, `name`, `duration`, `looping`, `author`, optional `morph`, `meshes`
   `[{name, show_at}]`, `stopOnMove`, `renderCloak`, `renderWings`, `renderBodywear`,
   `particleEffect`, `interaction`, `interactRange`, `finishAction`, `partnerFinishAction`,
   `poseTimeout`). [LOCAL] strings + [LOCAL] counts from the real file.
2. **Models.** `fzcuunqozkeujk.<init>` builds the entity-model variant list
   `default / default_simple / slim / slim_simple / legacy` (`default%s.bobj` with `_1_7` for
   1.7 skin layout), loads `props.bobj` + `props_simple.bobj`, then each action file through
   `hfzwhhqmrletkp.qwzbrelxbbnpok(name, runnable)` on the asset thread; `hfzwhhqmrletkp`
   is the singleton registry. [LOCAL]
3. **Selection.** An emote id maps to an emote entry (id → `name`), and `name` is the key into
   two registries: `hfzwhhqmrletkp.moymtimfdieqhp(String)` → `fwodkcduihgaix` (action model,
   parsed from `actions/*.bobj`) and `hfzwhhqmrletkp.ksgvctdfmklugm(String)` → `lrahzarjvvrayo`
   (emote definition: scale, mesh maps, prop states). [LOCAL] `pxydlsfroxrpyq.fgjiqzbpzjzazb`.
   The action `.bobj` contains several `an` animations; `cbjfofnrilvley` is one `an` block and
   `getDuration()` comes from its longest track. [LOCAL]
4. **Start.** `pxydlsfroxrpyq.fgjiqzbpzjzazb()` merges the definition
   (`lrahzarjvvrayo.rivberveqnyoaq`), builds the render list (`vfefjvsfmtqxye`), asks the
   factory `uzfgsaxomtnruu.createAnimator(fyvwegcdeldgan)` for the animator and pushes the
   action with `zfgcaywckikvnv.aahmbiavokgdwh(tuuvsgzfzagqjt)`. [LOCAL]
5. **Tick.** `pxydlsfroxrpyq.ehiyicilafnxej()` compares elapsed (`fkjzapbxpybezc` long,
   `skwaocvjiknitc` int) against the duration with `lcmp`, and when elapsed ≥ duration calls
   `fgjiqzbpzjzazb()` again. Emote entries carry `looping`; `tuuvsgzfzagqjt` has booleans
   `qrkhhimjvwsmww()` / `zatqtvuysmpzcf()` and `update()`, `dkicosdrtliqhg()` duration.
   [LOCAL] structure, [INFERRED] that the loop flag decides restart vs stop.
6. **Sampling.** `blzztutepuvmob.nrysaalrytxjkg(t)` finds the surrounding keyframes and
   `enmoiqtgipotuw.gkysgpmtmbljxb(t, next)` dispatches on the interpolation enum:
   `CONSTANT` holds the left value, `LINEAR` lerps, `BEZIER` evaluates a cubic through the four
   stored handles by iterative solve (epsilon `1.0E-5`, tolerance `5.0E-4`). [LOCAL]
   `$qliqozkbntnbjc$3.interpolate` bytecode.
7. **Pose.** `gkxalhosmtylej.ifsispbgfoxkwv(bone, t)` / `wzztvgyzfjohfo(bone, t, weight)`
   sample every track of a bone into the armature (`cvfgedzzhsgqxm`), then
   `xsmeghtssdlwoj.pramtdgfhxjuqp(parentMatrix)` composes each bone's world matrix down the
   parent chain (`anchor → body → low_body → head/arms`, `body → legs`). [LOCAL]
8. **Skinning.** The player mesh is one skinned `o body` mesh; vertices are bound to bones by
   `vw <bone> <weight>` records. `aiynrulfjurwtg` owns the GL buffers and the bone it belongs
   to; weights were counted in `default.bobj`: anchor 634, body 630, low_body 622,
   right_arm 686, low_right_arm 772, right_leg 374, head 16, left_arm 338, low_left_arm 336,
   left_leg 338, low_left_leg 338, low_leg_right 338, low_left_arm.end 214,
   low_right_arm.end 210. [LOCAL]
9. **Props.** Emote `meshes` entries (`{name, show_at}`) become `jdlnngfzhrvtrq` render states in
   `lrahzarjvvrayo.jpliycevropoax`. Each state tracks a current part and a list of parts; the
   prop's own `bobj` actor names are matched to player bones, its mesh texture comes from
   `emotes.json.meshes[name].texture` through `aiynrulfjurwtg.qsvyohbcmwczlz(state)`. Example:
   `popcorn` (id 50) shows mesh `popcorn` at tick 1.0; `bubbles` (id 89) shows `bubble_bottle`
   and `bubble_cap` at 0.0. [LOCAL] for data, [INFERRED] for the exact attachment ordering.
10. **Local vs remote.** One `jdqsdivcadrhqo` instance handles every player keyed by UUID.
    Self: `durdzjpgecnzew(emote)` / `lyhwzlcdadmrfv(slot, id)`. Remote: `cdsnyatxuxderc(player,
    UseEmotePush)` and the push listener `hmkqqokkgazhiw.jmcvijpxdspakp(UseEmotePush)`,
    `floihvegzjvzbf(StopEmotePush)`, `dsqrpstgznurgt(SharedEmoteCompletePush)`. The render hook
    `affigmxobbimfv(player, partialTicks, ...)` runs for every player each frame. Partner/paired
    emotes: `wgbminwpdjqdit(UUID,UUID)` and `umyttpbvnbdrke(UUID,UUID,int,int,boolean)`.
    [LOCAL] signatures, [INFERRED] exact self-vs-remote branch.

---

## 3. Network

**Where emotes travel on this build:** the account WebSocket, not the Minecraft server.
- `bwpwajiczcwmzt` owns `EmoteService$Interface`, `SprayService$Interface`,
  `BadgeService$Interface` and dispatches their pushes. [LOCAL]
- Message types present in the jar: `UseEmoteRequest`, `UseEmotePush`, `StopEmotePush`,
  `UpdateEquippedEmotesRequest`, `RefreshEmotesPush`, `LoginRequest/Response` (emote);
  `UseSprayRequest/Push`, `RemoveSprayRequest/Push`, `UpdateEquippedSpraysRequest`,
  `RefreshSpraysPush` (spray); `EquipBadgeRequest`, `OwnedBadge`, `RefreshBadgesPush` (badge).
  [LOCAL] package listing `com.lunarclient.websocket.{emote,spray,badge}.v1`.
- The client sends `UseEmoteRequest` and Lunar's backend fans out `UseEmotePush`; the client
  also applies it locally through the same push handler. [LOCAL] handler classes +
  [INFERRED] broadcast scope (server-side policy).

**Minecraft plugin channel (`lunarclient:pm`):**
- Registered by `ssjkmhglnxnvhc` (`jtnzsqrafsprpk = "lunarclient:pm"`) and maintained by
  `mobdkczbazfcjd` (REGISTER/UNREGISTER sets). [LOCAL]
- It carries Apollo messages (`jfsirfzndwwttr` reads both `apollo:json` and `lunarclient:pm`),
  not player emotes. [LOCAL]
- Legacy `emote_broadcast` (id 26, `1A + UUID(16) + i32`) is documented in
  `research/01-protocol-dossier.md` §3.3 as server→clients, deprecated. **No class in this
  1.8.9 build contains the strings `emote_broadcast`, `EmoteBroadcast`, `GiveEmotes`,
  `PlayEmote` or `DoEmote`** [LOCAL, negative search]. Community libraries also mark it
  "not handled by the official Lunar Client" [COM]. Treat it as dead on this build.

**What a server must send:** a vanilla server cannot trigger a player emote on a Lunar client.
The only Minecraft-server path is Apollo's private `cosmetic` module:
`StartNpcEmoteMessage{npc_uuid, Emote{id, metadata}}` (also `StopNpcEmoteMessage`,
`ResetNpcEmotesMessage`, `DisplaySprayMessage`, `RemoveSprayMessage`, `ResetSpraysMessage`).
[LOCAL] Apollo protos + handler.

**Apollo cosmetic module = NPC-only for emotes.** `oyojnqzkhnamqs.jrliwyiryeaofi(UUID)` returns
true only when `uuid.getLeastSignificantBits() == 0` (bytecode: `UUID.getLeastSignificantBits`,
`lconst_0`, `lcmp`), and every NPC emote/cosmetic handler starts with that check and then looks
up the player by UUID, returning if absent. Sprays are the exception: `DisplaySprayMessage`
carries a block location + facing + rotation + duration, so it is world-placed, not player-bound.
[LOCAL] `oyojnqzkhnamqs.jrliwyiryeaofi`, `xhrlhljsnfikwo`, `jwzhbgrxybldia`.
Additionally the client gates Apollo cosmetics behind `CheckAuthorizedFeaturesResponse`
(`jfsirfzndwwttr.luzwfezikhbjvg`, `mzkkmcjuhgqgbf`). [LOCAL]

---

## 4. Spray rendering

- **Catalogue.** `sprays.json` (7 entries) fields: `id`, `name`, `resource`, `canCover`,
  `animated`, `glowing`, `particleColor`, `width`, `height`, `offsetX`, `offsetY`,
  `durationTicks`, `durationMilliseconds`. `rhavwbsnjdzhvh`'s 12-arg constructor carries
  id/name/resource/width/height/offsetX/offsetY/canCover/animated/glowing/duration;
  `particleColor` is not one of its fields. [LOCAL]
- **Placement.** `vlkwwbzvzhmsee.ltwgjahytujuod(uuid, sprayId, BlockPos, Direction, rotation,
  timestamp, extra)` resolves the definition, computes a position lifted off the block face,
  and enqueues it for that player. `zspatfptjawjvu(afterDeath, blockPosVec, facing)` pushes the
  point `0.5` along the two axes that are not the face normal (and `0.1` in the alternate
  branch) so the quad sits just outside the block. [LOCAL] bytecode constants `0.5f`, `0.1f`.
- **Quad.** `ctkcwonrpxcuve.giueeghnvtkste(position, facing, rotation)` builds an
  orientation matrix; `etzxepahdiifcv` expands it to the four corners using the spray's
  width/height/offset, then clips the quad against nearby block collision shapes
  (`wziqvzqcpbfbnj`, `cmdmqyudopstoj`). The corner holder is
  `vlkwwbzvzhmsee$pixrmxupealiek(Matrix4f, f, f, f, f)`. [LOCAL]
- **Lifetime / ownership.** A placed spray is `wgjdrjcomfmdfh` (definition, spawn time,
  position, facing, rotation, corners, owner). Active sprays are capped by
  `getMaxActiveSprays()` (the class also declares `vvvovdssjxnrpb = 8`), queued per player in a
  `LinkedList`, timestamped in an `Object2LongMap`, and expired by `removeIf` cleanup. [LOCAL]
  fields and methods `pnkqbiafprmswb`, `zxftppqtcixsbv`, `iwyzzymbevynkr(long)`.
- **Who owns what.** Sprays used by players come from `UseSprayPush` over the WebSocket
  (`mmqdlxtvjdxkwm.gmehkiwmkwvslq`); the equipped set is `Set<EquippedSpray>`. [LOCAL]
- **Missing texture (2.23.28).** The changelog line is "fixed other players' sprays showing
  missing texture when you don't own that spray" [DOC] (`research/09-intel-sweep.md` changelog
  table). The renderer resolves a spray by id from the global `sprays.json` registry
  (`rklqgcatidrwtj.qesmhuibuazwnc(int)` → `rhavwbsnjdzhvh` → `getResource()`) and the equipped
  set is only used for choosing, not for texturing [LOCAL structure]. [INFERRED] the pre-fix
  path looked the texture up through the owned set, so an unowned spray fell back to the
  missing texture; the fix makes the id registry authoritative. Practical consequence for us:
  ship the full spray catalogue with the client, never gate the texture on ownership.

---

## 5. Badges

- **Asset.** `badges.json`: `{id, name, description, resource: "lunar:badges/<file>", releasedAt,
  animated}`. 357 is the newest ("Translator", 2026-11-25); resources are `.webp`, one
  `trophy.gif` plus `trophy.webp.mcmeta` for the animated case. [LOCAL] file + badges dir.
- **Lookup.** `rhwcgqgjthjkep.jskuwftsjpjzpo` parses it into `Map<Integer, bbftfvdgqbswhg>`
  (id → record with two ResourceLocations, released date, animated flag); `hkftdmcojqzaid(UUID)`
  resolves the badge equipped by a player via the per-UUID cosmetic profile
  `fxtykuhrhzgdox.nmjklbojckoyls()`. [LOCAL]
- **Rendering.** `rhwcgqgjthjkep.kazumxkluytmvx(DrawContext, badge, x, y, w, h, color)` and
  `zgiiqcnyfnpizp(MatrixStack, badge, x, y, w, h, color, font)`. Callers found by constant-pool
  method reference: `exemyzezguvthv` (player-list entry, 12×12 with an 8 px badge) and
  `xcxekhvcdqbdom` (nametag HUD module, keyed by UUID). [LOCAL]
- **Animation.** Driven by the `animated` flag and the resource itself: `.gif` for animated
  badges, `.webp` otherwise (`.webp`/`.gif` strings in `jskuwftsjpjzpo`; `trophy.gif` +
  `trophy.webp.mcmeta` on disk). [LOCAL] data, [INFERRED] gif/mcmeta playback.
- **Equip / ownership.** `OwnedBadge` over `BadgeService`, `EquipBadgeRequest`, and the
  `bakdnluqxnbcqm` record (expiry + `ExpirationReason`) built from the proto. [LOCAL]
- **Nametag interaction.** The player bridge exposes
  `bridge$setLunarBadgeNameTagWorkaround(boolean)` and
  `bridge$setLunarLogoNameTagWorkaround(boolean)`
  (`...tlvrtqfpxbycdb.aqcpomurybsblm.upqgnflyzdcxvp.hntxjibqojzetv`), i.e. badge drawing in
  nametags needs a workaround for the vanilla nametag renderer. [LOCAL] signature.

---

## 6. Player model source and bones

Lunar does **not** animate the vanilla `ModelPlayer` for emotes. It renders its own skinned
armature loaded from `lunar:emotes/models/entity/*.bobj` and suppresses/replaces the normal
player model while `bridge$isEmoting()` is true. [LOCAL] resource paths + bridge methods;
[INFERRED] the suppression (the hook itself lives in the version layer).

The vanilla 1.8.9 classes remain the fallback: `net/minecraft/client/model/ModelPlayer`
(`bbr`, fields `bipedHeadwear` etc.) extends `ModelBiped` (`bbj`, `bipedHead`, `bipedHeadwear`,
`bipedBody`, `bipedRightArm`, `bipedLeftArm`, `bipedRightLeg`, `bipedLeftLeg` + wear twins)
per `research/mcp/1.8.9/joined.srg`. Lunar's armature is a finer skeleton than that.

Armature bones in `default.bobj` / `slim.bobj` (parent in parentheses) [LOCAL]:
`anchor`, `body (anchor)`, `low_body (body)`, `head (low_body)`,
`left_arm (low_body)`, `low_left_arm (left_arm)`, `low_left_arm.end (low_left_arm)`,
`low_left_arm.item (low_left_arm)`, `right_arm (low_body)`, `low_right_arm (right_arm)`,
`low_right_arm.end (low_right_arm)`, `low_right_arm.item (low_right_arm)`,
`right_leg (body)`, `low_leg_right (right_leg)`, `left_leg (body)`, `low_left_leg (left_leg)`,
`misc_bone_1..3 (anchor)`, `misc_gbone_1..3 (anchor)`.

Entity JSON metadata [LOCAL]: `scale = 0.9375`, `scaleItems = 1`, `scaleGui = 0.9375`,
`renderHeldItems = true`, `head = "head"`, hands at `low_left_arm.end` / `low_right_arm.end`
with `rx -90, ry 180, z -0.1, y 0.1`, and mesh slots `body`, `armor_helmet`, `armor_chest`,
`armor_leggings`, `armor_feet`, `popcorn`. Variants: `default`, `slim` (3 px arms),
`default_simple`, `slim_simple`, `legacy` (`default_1_7.bobj` for the 1.7 skin layout).

For cosmetic anchoring: hats → `head`; bodywear/cloak → `body` / `low_body`; held items →
`low_*_arm.item`; hand effects → `low_*_arm.end`; back items → `misc_bone_*` / `misc_gbone_*`.
[LOCAL] names, [INFERRED] the intended use of the misc bones.

---

## 7. What we should build (10 items, MVP each)

Mapped to `crates/ojbs-render/src/bobj.rs` (`B`) and `crates/ojbs-cosmetics/src/emotes.rs` (`E`).

1. **Bezier sampling (B).** MVP: evaluate the cubic from the four handles with the same
   iterative solve (eps `1e-5`, tol `5e-4`) inside `sample_actor` when
   `Interpolation::Bezier`; fall back to linear when handles are all zero. Evidence:
   `enmoiqtgipotuw$qliqozkbntnbjc$3.interpolate`. [LOCAL]
2. **Per-channel tracks (B).** MVP: add `sample_channel(actor, group, index, time)` that filters
   keyframes by `GroupKind` + axis before interpolating; keep `sample_actor` as the whole-track
   helper. Evidence: `BobjKeyframe.group`, `blzztutepuvmob.nrysaalrytxjkg`. [LOCAL]
3. **Skeleton from the file (B).** MVP: parse `arm_bone <name> <parent> ...` into a
   `HashMap<String, Bone{parent}>`, and parse `vw <bone> <weight>` into per-vertex bone
   weights on `BobjMesh` (currently both are skipped). Topologically sort bones for pose
   evaluation. Evidence: `default.bobj` `arm_bone`/`vw` records; `xsmeghtssdlwoj.pttofjciekoopg`. [LOCAL]
4. **Full emote metadata (E).** MVP: extend `RawEmote`/`EmoteSpec` with `morph`, `meshes`
   (`name`, `show_at`), `stop_on_move`, `render_cloak`, `render_wings`, `render_bodywear`,
   `particle_effect`, `interaction`, `interact_range`, `finish_action`, `partner_finish_action`,
   `pose_timeout`. Keep unknown keys ignored. Evidence: `ezjqaxfsubulkf.mdrmdsnpsxykem`. [LOCAL]
5. **Clip index (E).** MVP: `EmoteCatalog::action_for(name)` that scans parsed action files'
   `an` names and returns the matching `BobjAnimation` + its file path; cache by emote name.
   Evidence: `lrahzarjvvrayo.name`, `hfzwhhqmrletkp.moymtimfdieqhp(String)`. [LOCAL]
6. **Animator (E).** MVP: `Playback { animation, started_at, duration, looping, priority }`
   with `tick(dt)` returning the sample time, restart on loop, stop at end, and a
   one-deep blend between outgoing and incoming emote. Evidence: `tuuvsgzfzagqjt.update`,
   `dkicosdrtliqhg`, `qrkhhimjvwsmww`, `zfgcaywckikvnv`. [LOCAL]
7. **Pose application + prop attachment (B/E).** MVP: `Pose::apply(animation, time)` producing a
   bone→transform map, plus `attach(prop, bone)` that composes the prop's actor transform under
   the bone's world matrix; honor `show_at`. Evidence: `cvfgedzzhsgqxm.jcssjjozqxqccb`,
   `lrahzarjvvrayo.jpliycevropoax`, `jdlnngfzhrvtrq`. [LOCAL]
8. **Render hook (renderer crate).** MVP: for each visible player with an active emote, hide
   the vanilla player model, draw the skinned emote mesh with the player skin texture, and
   re-draw armor layers from the `armor_*` mesh slots; first person uses the same hand bones.
   Evidence: `pxydlsfroxrpyq.qbjnkexhwywnzx` / `kxhpkvvaxskvtu` / `jcuayuzwqfrvxm`,
   `bridge$isEmoting()`. [INFERRED] integration point.
9. **Spray system (new module).** MVP: `SprayDef {id,name,resource,w,h,offset,can_cover,
   duration}` parsed from a sprays JSON, a registry keyed by id, a placement struct
   `{pos, facing, rotation, owner, spawn_ms}`, the quad matrix builder (position + facing +
   rotation), a max-8 active list with expiry, and a texture cache that loads any catalogue id
   regardless of ownership. Evidence: `rhavwbsnjdzhvh`, `wgjdrjcomfmdfh`,
   `ctkcwonrpxcuve.giueeghnvtkste`, `vlkwwbzvzhmsee.getMaxActiveSprays`. [LOCAL]
10. **Badge system (new module).** MVP: `Badge {id,name,resource,animated}` from badges.json,
    id→badge map, per-UUID equipped lookup, and a draw call `draw_badge(ctx, badge, x, y, size,
    color)` used by both the tab list and the nametag; animated resources played as gif/mcmeta.
    Evidence: `rhwcgqgjthjkep`, `bbftfvdgqbswhg`, `exemyzezguvthv`, `xcxekhvcdqbdom`. [LOCAL]

---

## 8. Evidence index and open points

Primary evidence lives in these class methods (all read with `javap -p -c -constants`):
`fzcuunqozkeujk.<init>`, `pxydlsfroxrpyq.fgjiqzbpzjzazb/ehiyicilafnxej`, `blzztutepuvmob.nrysaalrytxjkg`,
`enmoiqtgipotuw.gkysgpmtmbljxb`, `enmoiqtgipotuw$qliqozkbntnbjc$3.interpolate`,
`jdqsdivcadrhqo.cdsnyatxuxderc`, `vlkwwbzvzhmsee.ltwgjahytujuod/etzxepahdiifcv/vibyyftmekqlqb/zspatfptjawjvu`,
`rhwcgqgjthjkep.jskuwftsjpjzpo/kazumxkluytmvx/zgiiqcnyfnpizp`,
`oyojnqzkhnamqs.jrliwyiryeaofi/xhrlhljsnfikwo/jwzhbgrxybldia`,
`ssjkmhglnxnvhc.<clinit>`, `mobdkczbazfcjd.sftqehavjmbmaj`.

Not recovered in this pass:
- The emote-wheel overlay class (only its data path `jdqsdivcadrhqo.lyhwzlcdadmrfv` and the
  `emoteWheelKeybind` config key are proven). [INFERRED]
- The exact byte layout of the modern emote/spray pushes (the protobuf descriptors are in
  generated classes; field numbers were not re-derived here; `research/01` §4.4 lists names).
- Whether any 1.8.9 build still handles legacy id 26: this build has no handler strings;
  a live probe (P2 in `research/01`) is the only way to close it.
