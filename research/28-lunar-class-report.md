# 28 - Lunar obfuscated client: class-graph map

Tags: **[LOCAL]** = measured or read from the artifact in this session; **[INFERRED]** = a guess from names, methods or graph shape.

- [LOCAL] Corpus: `%TEMP%\lunar-re` - 19,499 `.class` files extracted from `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (70,850,623 B, 20,927 entries; see `research/17-lunar-jar-harvest.md`).
- [LOCAL] Tool: `crates/ojbs-decomp/src/class_graph.rs` (`ClassGraph::load_dir`, `subclasses`, `referrers`, `methods_named`, `find_by_method`, `shortest_path`, `stats`), driven by a throwaway runner in `%TEMP%\lunar-graph-run` with a path dependency on the repo crate.
- [LOCAL] Data files: `research/28/` - `stats.tsv`, full `subclass-counts.tsv` / `referrer-counts.tsv`, top-200 tables, `entrypoints.tsv`, `method-name-hits.tsv`, `shortest-paths.txt`, `class-detail-index.tsv` and selected `class-detail/*.txt` pool dumps.

## 1. Graph stats

[LOCAL] `ClassGraph::load_dir` over all 19,499 classes:

| metric | value |
|---|---:|
| classes | 19,499 |
| edges | 410,411 |
| extends | 19,499 |
| implements | 8,346 |
| references | 238,509 |
| calls | 144,057 |
| interned strings | 22,211 |

- Every class has exactly one `extends` edge (19,499 = class count), so the hierarchy is a complete forest whose roots are external (`java.lang.Object`, Ichor, Mixin, authlib, ...). Hierarchy edges (extends + implements) = 27,845.
- 22,211 distinct strings for 19,499 classes and 319,224 declared members: obfuscation recycles short names, which is why the interner stays small.

[INFERRED] Memory estimate, from the runner (`size_of::<ClassNode>()` = 128 B, `StoredEdge` = 12 B):

| part | bytes |
|---|---:|
| edge store (410,411 x 12 B) | 4,924,932 |
| node structs (19,499 x 128 B) | 2,495,872 |
| node-owned strings (names, 319,224 member name+descriptor pairs = 20.8 MB) | 23,180,496 |
| interner strings (22,211 x (24 B + 36.3 avg len)) | 1,340,107 |
| interner hash buckets | 355,376 |
| by-name index + name ids | 545,972 |
| children index (27,845 x 4 B + map) | 231,412 |
| **total** | **33,074,167 (~31.5 MiB)** |

The estimate counts payload and headers, not allocator slack or vector capacity: treat it as +/-30%.

## 2. Biggest class clusters

### 2.1 Top 20 by transitive subclass count (whole tree)

`ClassGraph::subclasses` per class; `direct` is the number of direct children.

| # | transitive | direct | class | [INFERRED] role |
|---:|---:|---:|---|---|
| 1 | 2,733 | 4 | `com.google.protobuf.MessageLiteOrBuilder` | marker: message or builder |
| 2 | 2,721 | 892 | `com.google.protobuf.MessageOrBuilder` | message/builder read interface |
| 3 | 913 | 3 | `com.google.protobuf.MessageLite` | protobuf lite message |
| 4 | 913 | 3 | `com.google.protobuf.MessageLite$Builder` | lite builder |
| 5 | 910 | 2 | `com.google.protobuf.AbstractMessageLite` | lite base |
| 6 | 910 | 2 | `com.google.protobuf.AbstractMessageLite$Builder` | lite builder base |
| 7 | 908 | 1 | `com.google.protobuf.Message` | protobuf message |
| 8 | 908 | 1 | `com.google.protobuf.Message$Builder` | message builder |
| 9 | 907 | 3 | `com.google.protobuf.AbstractMessage` | message base |
| 10 | 907 | 3 | `com.google.protobuf.AbstractMessage$Builder` | builder base |
| 11 | 907 | 1 | `com.google.protobuf.Parser` | message parser |
| 12 | 906 | 906 | `com.google.protobuf.AbstractParser` | parser base, one per generated message |
| 13 | 904 | 558 | `com.google.protobuf.GeneratedMessage` | generated message base |
| 14 | 904 | 558 | `com.google.protobuf.GeneratedMessage$Builder` | generated builder base |
| 15 | 799 | 18 | `com.moonsworth.lunar.client.muykmylajrcgzz.nlsjhkzigxdwde` | Lunar config/settings section |
| 16 | 707 | 15 | `com.google.protobuf.GeneratedMessage$ExtendableMessageOrBuilder` | extension read interface |
| 17 | 705 | 16 | `com.moonsworth.lunar.client.bxsnzbdupcdlde.fbnjfuvqcvozev` | Lunar event listener |
| 18 | 690 | 57 | `com.moonsworth.lunar.client.bxsnzbdupcdlde.iqhqbbhellicit` | Lunar event listener (second bus) |
| 19 | 605 | 2 | `com.moonsworth.lunar.client.qbfqnlouylhzcp.vidaweyarvbeaj` | Lunar "Trait" registry |
| 20 | 599 | 3 | `com.moonsworth.lunar.client.qbfqnlouylhzcp.nebqwvucdvxyqq` | trait lookup/holder |

### 2.2 Top 20 by distinct referrers (whole tree)

One pass over `graph.edges()` counting distinct referrer classes per target (equivalent to `referrers(name).len()`, but one scan instead of 19,499).

| # | referrers | class | [INFERRED] role |
|---:|---:|---|---|
| 1 | 2,946 | `com.google.protobuf.ExtensionRegistryLite` | extension registry |
| 2 | 2,779 | `com.google.protobuf.MessageLite` | message base |
| 3 | 2,752 | `com.google.protobuf.CodedInputStream` | wire reader |
| 4 | 2,458 | `com.google.protobuf.Descriptors` | descriptor model |
| 5 | 2,189 | `com.google.protobuf.Descriptors$Descriptor` | descriptor node |
| 6 | 2,114 | `com.google.protobuf.Message` | message base |
| 7 | 1,855 | `com.google.protobuf.InvalidProtocolBufferException` | parse error |
| 8 | 1,852 | `com.google.protobuf.Message$Builder` | message builder |
| 9 | 1,834 | `com.google.protobuf.MessageLite$Builder` | lite builder |
| 10 | 1,828 | `com.google.protobuf.UnknownFieldSet` | unknown fields |
| 11 | 1,811 | `com.google.protobuf.UninitializedMessageException` | missing required fields |
| 12 | 1,556 | `com.google.protobuf.ByteString` | immutable byte string |
| 13 | 1,495 | `com.google.protobuf.AbstractMessage` | message base |
| 14 | 1,358 | `com.google.protobuf.MessageOrBuilder` | read interface |
| 15 | 1,302 | `com.google.protobuf.GeneratedMessage` | generated base |
| 16 | 1,283 | `com.google.protobuf.AbstractMessage$BuilderParent` | builder notification |
| 17 | 1,257 | `com.google.protobuf.GeneratedMessage$FieldAccessorTable` | field accessors |
| 18 | 1,157 | `com.google.protobuf.GeneratedMessage$Builder` | generated builder |
| 19 | 1,060 | `com.google.protobuf.Parser` | parser |
| 20 | 953 | `com.google.protobuf.AbstractMessageLite` | lite base |

The first non-protobuf target is `com.moonsworth.lunar.client.util.Ref` at rank 25 (876 referrers). Protobuf dominates because every generated Apollo/common message and builder references these bases.

### 2.3 Lunar-only top 20 by transitive subclass count

Same call, filtered to `com.moonsworth.*`. This is the client's own skeleton.

| # | transitive | class | methods (trimmed) | [INFERRED] role |
|---:|---:|---|---|---|
| 1 | 799 | `...client.muykmylajrcgzz.nlsjhkzigxdwde` | `load(JsonObject)`, `priority()` | settings/config section |
| 2 | 705 | `...client.bxsnzbdupcdlde.fbnjfuvqcvozev` | `handle(Class, Consumer)`, `spqgspwvelbmru(...)` | event listener interface |
| 3 | 690 | `...client.bxsnzbdupcdlde.iqhqbbhellicit` | same six `handle` overloads | second event listener bus |
| 4 | 605 | `...client.qbfqnlouylhzcp.vidaweyarvbeaj` | `eabkrsiqksurjn`, `kbrhalpzoigawu`, `fgbxrvhusijfeq` | "Trait" registry (string: `Trait ID hasn't been set!`) |
| 5 | 599 | `...client.qbfqnlouylhzcp.nebqwvucdvxyqq` | `ysmuvtizqroheq`, `uyxuphvhbkrqln`, `qyjglncwylpduy` | trait lookup / Stream filter |
| 6 | 598 | `...client.qbfqnlouylhzcp.acicqrptkgfhhc` | 13 trait methods | trait registry implementation |
| 7 | 582 | `...client.fezrnkshcocqyz.jxiwshadsbitmp` | `file()`, `load/save`, `drohcsgnsezecp` | savable JSON config |
| 8 | 547 | `...client.szqtukmelnhzeu.wlqmpowqqreyyo` | `getId`, `isEnabled`, `attach`, `detach`, `updateEnabled` | feature/module interface |
| 9 | 542 | `...client.szqtukmelnhzeu.rryjgwqvmdohei` | 92: settings, events, `load(JsonObject)`, `handle` | abstract feature base |
| 10 | 367 | `...client.crwuxefghvvjuy.sumuegengdknbr` | `getLanguagePath()`, `get()` | translation/provider base |
| 11 | 355 | `...client.bxsnzbdupcdlde.gvugfbbtcqsmqh` | `<init>` only | event object base (marker) |
| 12 | 355 | `...client.crwuxefghvvjuy.vggzhqcnimnagm` | `get`, `citwkgymtlpfir` | paired provider interface |
| 13 | 337 | `...client.ui.osr.ofrhfjxikaotcn.ruqozytktnspky` | `provide`, `ibuvyxaduwxybo` | UI/HUD provider |
| 14 | 167 | `...client.muykmylajrcgzz.emvevqbbdjxfxr.dbbwkvcuhzvwem` | `kpuhbstizxdrbq` | setting mixin interface |
| 15 | 154 | `...client.muykmylajrcgzz.zjwodbnplscerm` | `id`, `icon`, `description`, `settings` | module descriptor |
| 16 | 148 | `...client.szqtukmelnhzeu.nfqkzzifmvsonp.hfxzeslmarxmyn` | `getWidth/Height/Scale` | UI element base |
| 17 | 146 | `...client.szqtukmelnhzeu.bxnpicdzzudabz.qmxysybkamgmac` | `getX/Y`, `setScale`, 40 total | UI element interface |
| 18 | 144 | `...client.szqtukmelnhzeu.bxnpicdzzudabz.fffhzjqphggrtu` | `setScale`, `getWidth`, strings `position`, `roundedCorners`, `x`, `y` | UI element impl |
| 19 | 130 | `...client.ui.osr.ofrhfjxikaotcn.otqoevakugofzj` | `lhzfvzitffngox` | UI provider marker |
| 20 | 123 | `...client.fezrnkshcocqyz.nkduuhipfowbcr` | `init`, `close` | screen base |

## 3. Entry-point hunt

[LOCAL] `research/mcp/1.8.9/joined.srg` resolves five of the seven notch names; `bop` and `bhm` have no `CL:` line. The 1.8.9 names are `avo` = GuiIngame, `bln` = RenderPlayer, `bbj` = ModelBiped; `avt` is GuiNewChat, not GuiIngame.

[LOCAL] None of the notch classes exists in this tree, and `ClassGraph::subclasses` (which works for targets that are not loaded) returns empty for every one:

| notch | MCP | srg maps to | class present | subclasses |
|---|---|---|---|---|
| `ave` | Minecraft | `net/minecraft/client/Minecraft` | false | 0 |
| `axu` | GuiScreen | `net/minecraft/client/gui/GuiScreen` | false | 0 |
| `bfk` | EntityRenderer | `net/minecraft/client/renderer/EntityRenderer` | false | 0 |
| `bop` | RenderPlayer | (absent; 1.8.9 is `bln`) | false | 0 |
| `bhm` | ModelBiped | (absent; 1.8.9 is `bbj`) | false | 0 |
| `bcy` | NetHandlerPlayClient | `net/minecraft/client/network/NetHandlerPlayClient` | false | 0 |
| `avt` | GuiIngame | `net/minecraft/client/gui/GuiNewChat` (GuiIngame is `avo`) | false | 0 |

Why: this jar is Lunar's client layer, not the game. [LOCAL] only three classes carry any `net/minecraft` text (`...dogbhumbirxbig.tmdsibppaochox`, `...gqwdqjhazvgdtj.pyfuxaiyslhtqy`, `...gqwdqjhazvgdtj.eullmbjypngvyi`), and [LOCAL] the 21 `main(String[])` methods are all in shaded libraries (javassist, javazoom, vavi, mxGraph, dbus, lame), never in Lunar code. The base game is supplied at runtime by the separate Minecraft jar; Lunar patches it.

The equivalent entry classes are Lunar's version-agnostic bridge. [INFERRED] mapping from bridge method names:

| vanilla entry | Lunar surrogate | evidence |
|---|---|---|
| `ave` Minecraft | `...dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh` | 140 `bridge$*` methods: `bridge$getPlayer`, `bridge$getWorld`, `bridge$getFontRenderer`, `bridge$displayScreen`, `bridge$getGameRenderer` |
| `axu` GuiScreen | `...kqsgbmqrcnszsl.rkpqyrmmjgnvwb.unvfyvqjemomyl` | `bridge$getCurrentScreen`, `bridge$displayScreen`; helper `...tvfzfpbdyrmwxi...acayszlwekfdej` reflects `GuiScreen`, `Screen`, `class_437` |
| `bfk` EntityRenderer | `...tlvrtqfpxbycdb.aqcpomurybsblm.ciclyxmgdfdiwx` | `bridge$getEntityRenderDispatcher`; `...ckqjwlpzkujktu` is the game renderer |
| `bln` RenderPlayer | no dedicated bridge | rendering hooks live in the Ichor/Mixin layer |
| `bbj` ModelBiped | no dedicated bridge | same |
| `bcy` NetHandlerPlayClient | `...kqsgbmqrcnszsl.bvrkmolmfoqsuw.jbpbzxcvjlmnbp` | `bridge$getClientPacketListener` |
| `avo` GuiIngame | `...kqsgbmqrcnszsl.rkpqyrmmjgnvwb.hbikqjaabknuyk` | `bridge$getGuiIngame` |
| `avt` GuiNewChat | `...kqsgbmqrcnszsl.rkpqyrmmjgnvwb.ntvqapeqbmmokb` | `bridge$openChat()` returns it |

[LOCAL] Hook layer evidence: `...dogbhumbirxbig.tmdsibppaochox` implements `org.spongepowered.asm.mixin.extensibility.IMixinConfigPlugin`; `...gqwdqjhazvgdtj.pyfuxaiyslhtqy` extends `com.moonsworth.lunar.ichor.util.lspkjfnqlckgoq`, and `...eullmbjypngvyi` implements `com.moonsworth.lunar.ichor.fjyljeclemkjiq`. No `com.moonsworth.lunar.ichor.*` class is in this jar (0 of 19,499): Ichor ships separately.

## 4. Most-referenced Lunar classes (core services)

Top 20 `com.moonsworth.*` targets by distinct referrers. Method lists are from the class graph node; the full lists are in `research/28/class-detail/`.

| # | refs | class | methods (trimmed) | [INFERRED] role |
|---:|---:|---|---|---|
| 1 | 876 | `...client.util.Ref` | 52: `mc()`, `client()`, `player()`, `world()`, `net()`, `font()`, `sendMessage`, `newResourceLocation` | global service locator |
| 2 | 753 | `...dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh` | 140 `bridge$*` | Minecraft bridge |
| 3 | 749 | `...client.muykmylajrcgzz.gzexorphvgcbmi` | `getId/Name`, `getDefaultValue`, `update`, `get`, `load`, `reset` | setting/option base |
| 4 | 672 | `...client.szqtukmelnhzeu.wlqmpowqqreyyo` | `getId`, `isEnabled`, `attach`, `detach`, `updateEnabled` | feature/module interface |
| 5 | 663 | `...client.muykmylajrcgzz.xbypqowvbvnpmq` | `<init>(String, Codec, Boolean)`, 3 | codec-backed setting value |
| 6 | 632 | `...dqzijtbjmcqnnv.fahpcbegjwhcpj` | 81 get/set pairs for bridge singletons | bridge registry |
| 7 | 622 | `...lib.adventure.text.Component` | 228: `text`, `join`, `toComponent`, `blockNBT` | chat text component |
| 8 | 611 | `...client.qbfqnlouylhzcp.dkurrrjmiosyxq` | `getId()I` | trait/type id |
| 9 | 590 | `...dqzijtbjmcqnnv.ghqtkprcdbowtf.fqdfmzespimhyp` | `bridge$getDomain/Path`, `isValidPath` | ResourceLocation bridge |
| 10 | 533 | `...client.szqtukmelnhzeu.vcpaphjctnfutn` | 4, strings `hud_renderer`, `events`, `enabled`, `display` | HUD element registry |
| 11 | 470 | `...client.szqtukmelnhzeu.rryjgwqvmdohei` | 92: settings, events, file I/O | abstract feature base |
| 12 | 455 | `...client.muykmylajrcgzz.kipwevwasurnyo` | 41 obfuscated | settings-related type (low confidence) |
| 13 | 445 | `...dqzijtbjmcqnnv...tlvrtqfpxbycdb...nizdlfnttqxnlg` | 57 obfuscated render helpers | renderer helper |
| 14 | 434 | `...dqzijtbjmcqnnv...mljnklabgciqvy.qmfgfkqskgpxvf` | 50 `bridge$*`: movement, chat, sprint, riding | EntityPlayer bridge |
| 15 | 428 | `...client.muykmylajrcgzz.emvevqbbdjxfxr.uczitbxybbdvxw.zjevyckdhimray` | 3 | setting value impl |
| 16 | 414 | `...client.muykmylajrcgzz.emvevqbbdjxfxr.nbofhllkewtrlb.rflgftecykwsyo` | 10, strings `opengl`, `vulkan` | graphics backend abstraction |
| 17 | 411 | `...client.fezrnkshcocqyz.rcbefujmxdxvps` | 33, strings `Managers`, `Manager Init` | manager registry |
| 18 | 407 | `...dqzijtbjmcqnnv.ipdxrqqfrjdoyq.dzosuptqmkgobt` | 60 `bridge$*`: stack size, damage, lore | ItemStack bridge |
| 19 | 369 | `...client.nmdiuynbtceezw` | 134, strings `Lunar is already initialized`, `lunarclient:` | LunarClient entry class |
| 20 | 363 | `...client.muykmylajrcgzz.xbypqowvbvnpmq$nkiiccgzsrowky` | 10 | setting value inner impl |

Useful shortest paths [LOCAL]: `Ref -> kewlwgzrxblseh` is 1 hop; `wlqmpowqqreyyo -> xbypqowvbvnpmq` is 4 hops through the settings package; `gzexorphvgcbmi -> wlqmpowqqreyyo` is 5 hops. The setting/config cluster (`nlsjhkzigxdwde`) and the event cluster (`fbnjfuvqcvozev`) are mutually unreachable in the directed graph - they are independent subsystems.

## 5. How to navigate Lunar's jar

Ten concrete starting points for the next desk, all [LOCAL] paths verified in the graph:

1. **`com.moonsworth.lunar.client.util.Ref`** - 876 referrers, 52 accessors. It is the static facade to Minecraft, player, world, network, font, assets and IPC; every service is one method away.
2. **`...dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh`** - the 140-method `bridge$*` Minecraft API. Any vanilla interaction is here or in its descriptor types.
3. **`...dqzijtbjmcqnnv`** (784 classes) - the multiver abstraction. Subpackages mirror the game: `kqsgbmqrcnszsl` (315, game), `ghqtkprcdbowtf` (83, resources/util), `tvqqutzvidhlqq` (57, entity), `lvaxzbzhavlfaj` (50), `wlglfpwnovgxok` (46).
4. **`...client.bxsnzbdupcdlde`** (337 classes) - events. Listeners are `fbnjfuvqcvozev` / `iqhqbbhellicit`; event objects extend `gvugfbbtcqsmqh` (355 subclasses).
5. **`...client.szqtukmelnhzeu`** (2,874 classes, 2,707 under `nfqkzzifmvsonp`) - features/mods. Start at `wlqmpowqqreyyo` -> `rryjgwqvmdohei` and walk subclasses.
6. **`...client.muykmylajrcgzz`** (165) - settings/options. `gzexorphvgcbmi` is the option interface, `xbypqowvbvnpmq` a codec-backed value, `nlsjhkzigxdwde` the config section.
7. **`...client.qbfqnlouylhzcp`** (37) - the Trait registry (`vidaweyarvbeaj`, `nebqwvucdvxyqq`, `dkurrrjmiosyxq`); this is how features ask each other for capabilities.
8. **`...client.ui`** (272) and `...client.ui.osr` - HUD and screen widgets; `vcpaphjctnfutn` is the HUD element registry, `nkduuhipfowbcr` a screen base.
9. **`...client.fezrnkshcocqyz`** (424) - managers and config files; `rcbefujmxdxvps` holds the manager map, `jxiwshadsbitmp` the savable-file contract.
10. **`...client.nmdiuynbtceezw`** - the LunarClient entry class (134 methods, `Lunar is already initialized`), the bootstrap that wires the managers, bridge and Apollo together.

Also useful: `...dogbhumbirxbig.tmdsibppaochox` (Mixin config plugin), `...gqwdqjhazvgdtj` (21 Ichor ASM transformers), `com.lunarclient.BetterJson` (315 referrers), and the shaded `javassist` (194 classes) for bytecode work.

## 6. Reproduction

```powershell
# Throwaway crate (never added to the repo)
$run = Join-Path $env:TEMP 'lunar-graph-run'
New-Item -ItemType Directory -Force -Path (Join-Path $run 'src') | Out-Null
# Cargo.toml: ojbs-decomp = { path = "C:/Users/jpzan/Downloads/ojbs-lunarclient making/crates/ojbs-decomp" }
# src/main.rs: ClassGraph::load_dir("%TEMP%\lunar-re"), then stats/subclasses/referrers/
#              methods_named/find_by_method/shortest_path, pool string dumps, TSV output.

# Extract the corpus once (if %TEMP%\lunar-re is missing); jar.exe is in the JDK
$jar = Join-Path $env:USERPROFILE '.lunarclient\offline\multiver\lunar.jar'
New-Item -ItemType Directory -Force -Path (Join-Path $env:TEMP 'lunar-re-all') | Out-Null
Push-Location (Join-Path $env:TEMP 'lunar-re-all'); & "$env:JAVA_HOME\bin\jar.exe" xf $jar; Pop-Location
# then keep only the .class entries, as %TEMP%\lunar-re (19,499 files)

# Run the graph
& "$env:USERPROFILE\.cargo\bin\cargo.exe" run --offline --manifest-path (Join-Path $run 'Cargo.toml') `
    -- "$env:TEMP\lunar-re" (Join-Path $env:TEMP 'lunar-graph-out') `
    "C:\Users\jpzan\Downloads\ojbs-lunarclient making\research\mcp\1.8.9\joined.srg"

# Cross-check one class by hand
& "$env:JAVA_HOME\bin\javap.exe" -p -classpath "$env:TEMP\lunar-re" `
    com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh
```
