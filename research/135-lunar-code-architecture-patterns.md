# 135 - Lunar code architecture patterns

Date: 2026-12-19. Subagent desk in `ojbs-lunarclient making` (Windows). One new file only: this one.
No `crates/`, `java/` or existing `research/*.md` was modified.

Tags: **[LOCAL]** = read or counted from an artifact on this machine in this session (the named
corpus, the repo's own map docs, doc 122). **[INFERRED]** = my deduction, never stated by a source.
No **[WEB]** claim is made in this file.

Evidence roots:

| Short | Path |
|---|---|
| `CORPUS` | `%TEMP%\lunar-full-src-named-v2` |
| `MAP` | `research/lunar-map/*.md` |
| `PORT` | `research/122-rust-port-architecture.md` |

`CORPUS` is the `srcmap`-renamed decompile of the installed `lunar.jar`, build 2.23.41-2651
(12,238 `.java` files) [LOCAL, doc 123/126]. **Directory names in it are a partial rename, not
packages**: `srcmap` moved siblings with a mapped package, so `client/config/` contains files whose
`package` line says `fezrnkshcocqyz.ptqluowbnpxkso`, and `client/cosmetics/` contains a
`ui.osr...` package. Every package claim below was checked against the `package` declaration,
never against the folder name. The obfuscator regenerates names every build, so the
14-letter names here are this build's only.

Class aliases used below (short name -> corpus location):

| Alias | Fully qualified |
|---|---|
| `Module` base | `client.szqtukmelnhzeu.rryjgwqvmdohei` (Reversal: `AbstractFeature`) |
| `ModuleContract` | `client.szqtukmelnhzeu.Framework7Extension` (corpus dir `client/framework/mod`) |
| `Framework` | `client.szqtukmelnhzeu.vcpaphjctnfutn` |
| `TraitType` | `client.qbfqnlouylhzcp.dkurrrjmiosyxq` |
| `TraitRegisterer` | `client.qbfqnlouylhzcp.nxxfcixiwphrgj` |
| `TraitRegistry` | `client.qbfqnlouylhzcp.sviiqniehzwaxl` |
| `TraitMap` | `client.qbfqnlouylhzcp.moumpdmdjjakrg` |
| `EventBus` | `client.bxsnzbdupcdlde.hwmodfqoconedd` |
| `Event` | `client.bxsnzbdupcdlde.gvugfbbtcqsmqh` |
| `CancellableEvent` | `client.bxsnzbdupcdlde.kmmpqqxydzobql` |
| `Listener` | `client.bxsnzbdupcdlde.nthdntorlssfjf` |
| `EventHandler` | `client.bxsnzbdupcdlde.iqhqbbhellicit` |
| `ManagerRegistry` | `client.fezrnkshcocqyz.rcbefujmxdxvps` |
| `Manager` | `client.fezrnkshcocqyz.nkduuhipfowbcr` |
| `ManagerProvider` | `client.fezrnkshcocqyz.cmbhqgabmlqper` |
| `ClientOption` | `client.config.option.ClientOption` |
| `AbstractOption` | `client.config.option.AbstractOption` |
| `OptionTraits` | `client.config.option.OptionTraits` |
| `OptionFactory` | `client.config.option.OptionFactory` |
| `Widget` | `client.bhpewoijxhvutg.jerkmdnjhrjkte.jukwqtmphkkkou` |
| `WidgetBase` | `client.bhpewoijxhvutg.jerkmdnjhrjkte.acxpejxooarfcg` |
| `OptionWidget` base | `client.bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.wgzlycmwstkmau` |
| `ScreenBase` | `client.bhpewoijxhvutg.jerkmdnjhrjkte.zgwgfzqpddrsea` |
| `LunarClient` | `com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj` |
| `Ref` | `client.util.net.Ref` |
| `Client` | `client.nmdiuynbtceezw` |

---

## 0. Verdict

| Question | Answer |
|---|---|
| What is Lunar's architecture, in one line? | A layered Java client whose spine is a **typed trait registry**: features and options are bags of capabilities stored in an int-keyed map, wired by an event bus and a ServiceLoader manager registry, and rendered by a retained widget toolkit. [LOCAL] |
| One module system or two? | Two. `Module` (client feature, `AbstractFeature`) and `ApolloModule` (server-driven plugin API). They meet at `ModsSettings`/`ModSupport` and the modsetting protobuf. [LOCAL] |
| Is the package graph acyclic? | No. Measured cycles: `util <-> managers`, `config <-> ui-toolkit`, `framework <-> modules`. [LOCAL] |
| Where is the client's dependency floor? | `bridge` (0 imports of `client`), `qbfqnlouylhzcp` trait registry (4 imports, all `util`), `bxsnzbdupcdlde` event package (20 imports of the settings model, 7 of `ui`). [LOCAL] |
| What should our Rust port copy? | The data model and the lifecycle (trait slots, option tree, module states, event priorities, manager init order), not the static god-accessors or the per-build obfuscation coupling. [INFERRED] |
| Hard number | 12,238 `.java` in the corpus; 5,393 under `com/moonsworth`, 2,855 under `com/lunarclient`; 454 classes extend the module base; 263 extend the event base. [LOCAL] |

---

## 1. Package architecture

### 1.1 Top-level map

| Namespace | Files | Responsibility | Evidence |
|---|---:|---|---|
| `com.moonsworth.lunar.client` | 4,293 | The Lunar client: framework, modules, UI, events, managers, render, config, network | subtree count [LOCAL] |
| `com.moonsworth.lunar.bridge` | 290 | Minecraft abstraction **interfaces** (`Bridge5_12`, `BridgeExtension`, ...). Imports **0** client classes | import scan [LOCAL] |
| `com.moonsworth.lunar.dqzijtbjmcqnnv` | 383 | Implementations of the bridge plus the `LunarClient` service locator (`fahpcbegjwhcpj`) | `fahpcbegjwhcpj` [LOCAL] |
| `com.moonsworth.lunar.lib` | 297 | Shaded libraries: `adventure` 234, `sayfeypsehfzon` 51, `spzbikqgctnkxa` 12 | package decls [LOCAL] |
| `com.moonsworth.lunar.mainmenu` + `com.moonsworth.webosr` | 6 + 28 | HTML main-menu provider and the Ultralight-style web host | dirs [LOCAL] |
| `com.lunarclient.apollo` | 871 | Apollo plugin API: modules, options, events, packet enrichment, render families | subtree [LOCAL] |
| `com.lunarclient.websocket` | 1,110 | Network protocol: handshake + one package per domain (friend 91, conversation 262, cosmetic 88, ...) | subtree [LOCAL] |
| `com.lunarclient.gameipc` | 165 | Launcher IPC protobuf services | subtree [LOCAL] |
| `com.lunarclient.common` | 100 | Shared protobuf/common types | subtree [LOCAL] |
| `com.lunarclient.generated` | 304 | Generated JSON/protobuf response models | subtree [LOCAL] |
| `com.lunarclient.dfu` | 164 | DataFixerUpper: codecs, serialization (`JsonOps`, `Codec`) | `AbstractOption` imports `Codec` [LOCAL] |
| Third-party shaded | ~4k | okhttp/okio, jgrapht, javassist, molang, mxgraph, javazoom, imageio-webp, caffeine, universalchardet, ... | dirs [LOCAL] |

The split that matters: `com.moonsworth` is the game client (5,393 files), `com.lunarclient` is
the network/plugin surface (2,855 files). The bridge is a separate compiled layer under
`com.moonsworth.lunar.bridge` with its implementation in `...dqzijtbjmcqnnv`. [LOCAL]

### 1.2 The client families

Counts are files under each directory of `CORPUS\com\moonsworth\lunar\client`; role is from the
class evidence named in the last column.

| Family (corpus dir) | Files | Role | Evidence |
|---|---:|---|---|
| `szqtukmelnhzeu` | 1,524 | **Framework**: module base, lifecycle, trait registry, children, details, HUD element base, replay feature tree | `rryjgwqvmdohei`, `Framework`, `FeatureLifecycleManager` [LOCAL, MAP modules.md] |
| `mod` | 351 | The modules: `render` 113, `skyblock` 105, `misc` 74, `hud` 21, `combat` 19, `player` 10, `movement` 9 | dirs [LOCAL] |
| `fezrnkshcocqyz` | 292 | **Managers** + the manager registry; `ptqluowbnpxkso` 190 manager impls, `sxfhddqftyswiu` 8 settings/config interfaces | `rcbefujmxdxvps`, `nkduuhipfowbcr` [LOCAL] |
| `zbyormkebtwscz` | 286 | Cosmetics model layer: cosmetic definitions, model descriptors (`cosmetics/models/%s/%s/%s`) | `dwhctlwxlxhyor` [LOCAL] |
| `ui` | 267 | Screens and HUD: `osr` 145, `hud` 44, `mainmenu` 17, `widget` 17, `menu` 8 | dirs [LOCAL] |
| `bxsnzbdupcdlde` | 257 | **Event system**: event bus, event base classes, listener interfaces; 263 classes extend the event base across the corpus | `hwmodfqoconedd` [LOCAL] |
| `util` | 245 | Math, colour, collections, IO, `net` 159 (incl. `Ref`) | `Ref` [LOCAL] |
| `render` | 180 | Shaders, particles 64, turbo batching 59, textures 23, pipeline 12, jit 10, font 1 | dirs [LOCAL] |
| `bhpewoijxhvutg` | 176 | **UI toolkit** (Lcui): widget base, 31 option widgets, animations, notifications, screens' shared parts | `acxpejxooarfcg` [LOCAL] |
| `config` | 102 | Options (`option` 82 files here) and profiles (`profile` 19) | `AbstractOption` [LOCAL] |
| `ruwjotouvkybqe` | 72 | Config migration (`xbfzsefmomgacn` 62 files) | dir [LOCAL] |
| `muklklrfetawuw` | 56 | Shared render/asset helpers | package shape only [INFERRED] |
| `lqsdfpiyuvohnv` | 46 | Settings model shared by options: pages, themes, keys | imported by `AbstractOption` [LOCAL]; role [INFERRED] |
| `oungdxbpofqhbs` | 42 | Bedrock/Gecko model runtime (`BedrockEmitter`, animation channels) | `akuzxuigbpbyqs extends BedrockEmitter` [LOCAL] |
| `ydptiubsdwnvdh` | 32 | Websocket client wrapper (`bwpwajiczcwmzt extends WebSocketClient`) | [LOCAL] |
| `qbfqnlouylhzcp` | 26 | **Trait registry library** (keys, containers, registerer, frozen registry) | §2.1 [LOCAL] |
| `network` | 25 | Apollo 7, server ping 15, friend 2, websocket 1 (`ReconnectBackoff`) | dirs [LOCAL] |
| `muykmylajrcgzz` | 25 | Option/settings widgets & bindings (`ModSettings`, `SettingsNode`, option widget builders) | [LOCAL] |
| `framework` | 25 | Mod metadata, feature details, children, toggle keybind, `Framework` | [LOCAL] |
| `tvfzfpbdyrmwxi` | 23 | Replay/rewind manager and recording (`ailitlljkntvfu`) | imported by `Ref` [LOCAL] |
| `piqhypuuolvwsw` | 23 | Render/UI primitives (interfaces, geometry) | package shape only [INFERRED] |
| `ssmpdelqclmntm` | 22 | Small framework API types | package shape only [INFERRED] |
| `driver` | 19 | Web-UI JS bridges for the OSR menu (`core/gui/mixin` 16 files: `SpraysBridge` with `@CallbackJS("spray")`, `CosmeticsBridge`, ...) | `SpraysBridge` source [LOCAL] |
| `knhbakrabtjpmx` | 18 | Worker threads/listeners (`Thread` subclasses that are event listeners) | `xqhkwjmycvozvs extends Thread implements fbnjfuvqcvozev` [LOCAL] |
| `davigbfagmmsdp` | 14 | Emote/animation data | package shape only [INFERRED] |
| `xaoehfjlvlvess` | 13 | Error reporting (`eemegfeowuikqk`) | used by event bus [LOCAL] |
| `crwuxefghvvjuy` | 11 | Translucent/sum types shared by options (`sumuegengdknbr`, `vggzhqcnimnagm`) | imports [LOCAL] |
| `mntarioyvlzkxy` | 10 | Coordinates + manager-like shared state (`Coordinates4` is present) | class [LOCAL]; role [INFERRED] |
| `dogbhumbirxbig` | 10 | ServiceLoader + Mixin config plugins + installed-mod discovery | `tarlorrxqmglui` [LOCAL, MAP loader] |
| `chat` | 8 | Chat model and conversation UI | dir [LOCAL] |
| `kflpdlsnedgziu` | 7 | Keybind managers (`vgtmeapnznebcn`, `vcgpckbrrqrisb`) | imports [LOCAL] |
| `mmzxglvlbobojy` | 7 | Websocket/RPC glue (`RpcChannel`, `WebSocketClient`) | sample decls [LOCAL] |
| `mumble` | 3 | Mumble positional-audio link (`MumbleLink`, `LinkData`, `MumbleVec`) | [LOCAL] |
| rest | 1-6 each | Logging (`trverdwelwbhto`), dev flags (`fahzjfldtnivdi`), exceptions, JSON adapters, profile lookup, GL buffers | sample decls [LOCAL] |

Two package namespaces are worth spelling out because the task names them:

- `szqtukmelnhzeu` is the framework root; `szqtukmelnhzeu.nfqkzzifmvsonp` is the feature tree
  (1,462 files): `hqqfknkxowrwov` 667 (core mod collection), `criahtmvtyfpbk` 273 (rewind/replay
  features), `vjmlmvvwvmyuts` 66 (turbo/debug HUD mods), plus ~30 smaller families. [LOCAL]
- `fezrnkshcocqyz` is the manager root: `rcbefujmxdxvps` (registry), `ptqluowbnpxkso`
  (190 manager classes), `sxfhddqftyswiu` (feature/config event interfaces). [LOCAL]

### 1.3 Dependency direction

Measured with import statements per family (counts are import occurrences, not class edges;
self-package imports included where the corpus path differs from the package). [LOCAL]

| Family | Imports it makes, highest first |
|---|---|
| `szqtukmelnhzeu` (framework) | self(5105), config(1350), util(1279), event(1114), option-widgets(711), framework/mod(537), ui(447), ui-toolkit(227) |
| `mod` (modules) | framework(1466), config(1053), option-widgets(610), event(506), util(461), framework/mod(435), ui(351), managers(111) |
| `fezrnkshcocqyz` (managers) | self(532), util(180), event(141), mod(138), config(132), framework(126), ui(93), option-widgets(49) |
| `ui` | self(397), ui-toolkit(160), managers(157), util(150), config(84), framework(84), event(36), cosmetics-model(28) |
| `bhpewoijxhvutg` (UI toolkit) | self(266), ui(189), util(143), managers(105), config(100), render(60), framework/mod(55), framework(38) |
| `config` | util(137), self(97), ui-toolkit(91), ui(43), option-widgets(32), trait-registry(30), managers(22), event(19) |
| `bxsnzbdupcdlde` (events) | self(256), settings-model(20), ui(7), util(5), framework(5), replay(3) |
| `render` | cosmetics-model(148), managers(139), threads(95), self(92), event(66), network(44), util(41), framework(27) |
| `util` | self(54), managers(37), logging(26), ui(21), cosmetics-model(20), ui-toolkit(15), config(13) |
| `network` | event(18), managers(16), util(11), websocket-client(6), ui(5), ui-toolkit(5), framework/mod(4) |
| `muykmylajrcgzz` (option widgets) | config(56), self(30), util(24), ui(11), ui-toolkit(2) |
| `qbfqnlouylhzcp` (trait registry) | util(4) only |

Layered picture [INFERRED from the counts above, edge directions are LOCAL]:

```
                 +--------------------------------------------------+
  app / host     | ui (incl. ui/hud), mod (modules), render, network |
                 +--------------------------------------------------+
                                  |
                 +--------------------------------------------------+
  framework      | szqtukmelnhzeu (module base, lifecycle, traits)  |
                 | fezrnkshcocqyz (managers), config (options)       |
                 +--------------------------------------------------+
                                  |
                 +--------------------------------------------------+
  toolkit        | bhpewoijxhvutg (widgets), muykmylajrcgzz (opt UI) |
                 | bxsnzbdupcdlde (event bus)                        |
                 +--------------------------------------------------+
                                  |
                 +--------------------------------------------------+
  floor          | qbfqnlouylhzcp (trait registry), util, bridge    |
                 | dqzijtbjmcqnnv (bridge impl, LunarClient)        |
                 +--------------------------------------------------+
```

The floor is real: `bridge` imports 0 client classes, the trait registry imports only `util`, and
`dqzijt` imports exactly one client class (`sjijmguhcnryvq.srtygpiqyyjgno -> util.net.ljrjsmlxmdcdfb`)
[LOCAL]. Everything above the floor leaks sideways: `config` imports UI widgets (for page icons and
option rows), `util` imports managers, `managers` import modules, and modules import managers. [LOCAL]

### 1.4 Where the weight is

- Framework + modules: 1,524 + 351 = 1,875 files, 44% of the 4,293-file client. [LOCAL]
- UI: 267 (`ui`) + 176 (`bhpewoijxhvutg`) = 443. [LOCAL]
- Event payloads: 257 files in the event family, of which 263 classes extend the event base in the whole corpus. [LOCAL]
- Managers: 292 files, 20 direct `Manager` implementors (plus subclasses through abstract bases). [LOCAL]
- Cosmetics: 286 (`zbyormkebtwscz`) + 42 (`oungdxbpofqhbs`) + render pieces. [LOCAL]

---

## 2. Framework patterns

### 2.1 The spine: a typed trait registry

Lunar does not model a feature's capabilities as fields on a base class. It models them as
**traits** - typed slots keyed by a `TraitType` object - stored in a per-feature map. [LOCAL]

```
Framework (vcpaphjctnfutn)                  static TraitType constants, 21 of them
   | ifgpdvyhdupidd("name")                  TraitRegisterer (nxxfcixiwphrgj)
   v
TraitRegistry (sviiqniehzwaxl)               frozen: int id -> name, TraitType[], factory
   | zwncczpfrefikw(id)
   v
TraitMap (moumpdmdjjakrg)                    per-feature: int id -> value (fastutil Int2ObjectMap)
   ^ eabkrsiqksurjn(key)  get
   | fluqhzhskdcayg(key, v)  put      kbrhalpzoigawu(key)  has
   |
ModuleContract / ClientOption               any trait host
```

Key facts:

- `TraitType<T>` is `int getId()` and nothing else. The Java type parameter is erased; the
  registry is the only place that knows the name. [LOCAL]
- `TraitRegisterer.ifgpdvyhdupidd(String)` declares a slot; the id is
  `map.size()` at registration time, i.e. **declaration order**. `mnlhszfesilikp` declares a slot
  built by a callback (used for `child`/`label`). [LOCAL]
- `sviiqniehzwaxl.fbgupdrwuuojoo(registerer)` freezes names, ids, factory suppliers and the
  per-id selector tables into arrays; it holds a `WeakHashMap` of registered hosts. [LOCAL]
- A host has `ysmuvtizqroheq() -> TraitMap`; defaults on `nebqwvucdvxyqq` forward
  `eabkrsiqksurjn`/`hggxmipvylcuba` to it, and `acicqrptkgfhhc` adds the mutators
  `fluqhzhskdcayg`, `gtmnpvpoviwoqv`, `sulsgpugfiakgm`, `unodwksuswysvo`, `bvdhmwpircgted`. [LOCAL]
- `Framework` (the class) declares the module-level slots: `hud_renderer`, `staff_mod`,
  `ichor_keybind`, `intercept`, `children`, `enabled`, `load_state`, `index`, `panel`, `page`,
  `events`, `details`, `options`, `display`, `child`, `label`, `support`, `dynamic`, `restriction`,
  `toggle_keybind`. Names are snake_case strings, read back as trait names. [LOCAL]
- `OptionTraits` repeats the pattern one level down for options: `updates`, `display`, `badges`,
  `children`, `intercept`, `number_rules`, `feature_link`, `feature_id`, `lang_id`,
  `data_provider`, `component`, `debug_object`, `hide_from_api`, `is_global`. [LOCAL]

This is the single most important pattern in the codebase: composition by capability map, with
a global registry that hands out ids. It is powerful (an option is a feature is a trait host) and
fragile (ids are per-build order; a trait is untyped at the storage boundary). [INFERRED]

### 2.2 Module lifecycle

`ModuleContract` (`Framework7Extension`) is the contract: `getId()`, `ykhobuekfbwhyv()` (the
lower-hyphen language key), `isEnabled()`, `setEnabled(boolean)`, `attach()`, `detach()`,
`updateEnabled()`, `getChildren()` via the children trait, plus `JsonConfigurable`
(`load(JsonObject)` / `djjzrttvgwvcss(JsonObject)`). [LOCAL]

`Module` (`rryjgwqvmdohei`) implements it with:

```
new Module()                          load_state = CONSTRUCTOR
  mgqoxmzdjoptoj() (init)              -> INITIALIZED
    options registered                -> OPTIONS_INITIALIZED
    children registered               -> CHILDREN_INITIALIZED
  load(JsonObject)                    -> LOADING_CONFIG -> LOADED_CONFIG
  attach()                            -> event handlers registered, children attached
  updateEnabled()                     -> effective enabled recomputed, on change notify
  detach()                            -> handlers removed, children detached
                                        -> COMPLETE
```

The enum is `yjqwljqczuyphb { CONSTRUCTOR, INITIALIZED, OPTIONS_INITIALIZED, CHILDREN_INITIALIZED,
LOADING_CONFIG, LOADED_CONFIG, COMPLETE }` [LOCAL]. The state names and the method order are
local; which method performs each transition is read from `mgqoxmzdjoptoj` [LOCAL], with the
config transitions [INFERRED from the enum and `load`].

Effective-enabled resolution (`biyhegalkxkgxk`) walks, in order: parent feature trait
(`mqyuxtzsmhizhp`), mod support (`npwutgyxzuumlv` - server/platform availability), a restriction
trait (`uheuncubqntmqi`), an intercept trait (`onrdfgeoeluain`), then the option's own
`isEnabled()`. `updateEnabled` is final on the base and recurses into children. [LOCAL]

Children are a composite: the `children` trait (`FeatureChildren`) holds a registry of child
features; `attach`/`detach` recurse; JSON config recurses. `FeatureChildren` also does config
version migration. [LOCAL, MAP modules.md]

Event registration is per-module at init: `handle(EventClass.class, consumer)` forwards to the
feature lifecycle manager, which forwards to the global `EventBus` with priority 100. [LOCAL]

### 2.3 Event bus

`EventBus` (`hwmodfqoconedd`) is a singleton (`oxnfzcjnusvkdq()`), with a debug subclass
`ppddcjathfiuku` that throws if used in production. [LOCAL]

```
post(E)
  lock ReentrantLock (or run inline if already held by this thread)
  lookup Map<Class<? extends Event>, Listener[]> by EXACT event class  (no superclass dispatch)
  Listener[] is sorted by priority descending (default 100)
  for each listener: consumer.accept(event)
      any Throwable -> report, continue with the next listener
  return event
register / unregister during dispatch -> queued in a re-entrancy list, applied after
```

- `Event` (`gvugfbbtcqsmqh`) is an empty marker; `CancellableEvent` (`kmmpqqxydzobql`) adds
  cancellation. 263 classes extend the event base. [LOCAL]
- `Listener` is a record of `(priority, Consumer<T>)`. [LOCAL]
- `EventHandler` (`iqhqbbhellicit`) gives default `handle` / `handle(Runnable)` / priority
  overloads that delegate to the bus. Modules implement it. [LOCAL]
- Registration is class-keyed: a listener for `RenderEvent` never receives a subclass. This is
  why Lunar has hundreds of event classes rather than a small hierarchy. [INFERRED from exact-class lookup]
- The Apollo stack has a second, annotation-driven bus: `com.lunarclient.apollo.event.EventBus`
  with `@Listen` methods, `ReflectiveConsumer`, a `CopyOnWriteArrayList` per event class, and
  `post` returning `EventResult(event, throwing)`. [LOCAL]

### 2.4 Manager registry

`ManagerRegistry` (`rcbefujmxdxvps`) is the ServiceLoader-based singleton registry. [LOCAL]

```
ServiceLoader<ManagerProvider> per class loader
  -> provider.vjynljcianfney(builder) registers (id, priority, Class, Supplier)
  -> duplicate id OR duplicate priority -> IllegalStateException naming both classes
  -> construct in id order (catch per-manager errors, report, continue)
  -> store in Map<Class, Manager>, re-ordered by priority
  -> initialize in priority order: init()
```

- `Manager` (`nkduuhipfowbcr`) is `init()` + `close()`. 20 classes implement it directly. [LOCAL]
- Access: `qbhcigmjemlnlz(Class) -> Optional`, `rinmafwnklutqs(Class) -> instance`,
  `dcfaadmmtheqoa(Class)`. After init the map is copied to an `IdentityHashMap`. [LOCAL]
- The registry is static and global; every consumer imports it directly. [LOCAL]
- Providers use `@AutoService` in places (`ProfileData`), so registration is annotation-generated
  at build time. [LOCAL]

### 2.5 Option system and settings tree

`ClientOption<T>` (`gzexorphvgcbmi`) is a trait host and a builder: it extends
`JsonConfigurable`, `OptionBuilder<ClientOption<T>, T>`, `TraitMap` read and mutate views,
`Cloneable`. `AbstractOption<T>` adds a `Codec<T>` (DataFixerUpper) and an id. [LOCAL]

Type family (33 files named `*Option.java`, including `ClientOption` and `AbstractOption`;
MAP modules.md lists the concrete family):

| Group | Classes |
|---|---|
| Boolean | `AbstractBooleanOption` -> `ToggleOption`, `TriStateOption` (enum over FALSE/DEFAULT/TRUE) |
| Numbers | `Abstract{Float,Double,Integer,Long,Byte,Short}Option` -> `{Float,...}Option`, `MultiNumberOption` |
| Enum | `EnumOption<T extends Enum<T> & OptionEnumValue>` |
| Keybind | `AbstractKeybindOption` -> `SimpleKeybindOption` (KeyCombo), `ModifierKeybindOption` (MC KeyBinding), `AutoTextHotkeyOption` |
| Collection | `ListOption`, `SetOption`, `MapOption`, `MultiSelectOption`, `ItemSelectOption` |
| Colour | `ColorOption` (HSB, alpha, chroma) |
| Text/other | `TextOption`, `ButtonOption`, `CrosshairDrawOption`, `EnabledOption` |

Construction is `OptionFactory` static methods (`zuuujeimgxypgs("avgInSeconds")`), followed by a
builder chain and `zvzeihefyehshp()` = `build()`. [LOCAL, `Fps` source]

Settings hierarchy for the UI:

```
SettingsPage (enum, 29 pages, each with a display name + icon)
  -> SettingsSection (implements OptionHierarchyNode)
    -> SettingsNode (children, visibility predicates)
      -> ModSettings (groups ClientOptions for one module page)
        -> OptionWidget (31 subclasses: Toggle, NumberSlider, ColorPicker, Keybind, ...)
```

- `SettingsPage` has 29 values (`GENERAL`, `HUD`, `RENDER`, `AUDIO`, `CONTROLS`, the skyblock pages
  `DUNGEONS`, `FARMING`, ...), each carrying a `ui.adqgroibudgrny` icon. This is why `config`
  imports `ui`. [LOCAL]
- `ModSettings` holds a list of options plus parent/children options and visibility suppliers;
  it is a `SettingsNode`. [LOCAL]
- Options are observable: `OptionUpdateListeners<T>` has `forEach`, `add`, `remove`, runnable
  add/remove; `AbstractOption.update(value)` notifies, posts the option-update event
  (`xyizhcbbpyxcdt`) on the bus, and asks the settings UI to refresh. [LOCAL]
- Options are JSON-configurable through `JsonConfigurable`: `load(JsonObject)` and
  `djjzrttvgwvcss(JsonObject)` (save), with `priority()` for ordering. [LOCAL]

### 2.6 Bridge and mixin layout

```
bridge/ (290 files)          pure interfaces: Bridge5_12, Bridge10_2, BridgeExtension, ...
   ^ implemented by
dqzijtbjmcqnnv/ (383)        service implementations + LunarClient (fahpcbegjwhcpj) static locator
   ^ used by
client/ (4,293)              bridge$* calls: 1,714 bridge imports, 4,926 dqzijt imports
```

- 22 root interfaces are named `Bridge*` (e.g. `Bridge5_12`, `Bridge10_2`, `Bridge3_28`,
  `BridgeExtension_5`), plus domain interfaces (`GuiScreenBridge`, `ItemStackBridge`,
  `BakedModelBridge`, `Bridge14_3`...). The numeric suffix is an **interface version**, not a
  Minecraft version. [LOCAL]
- Every Minecraft-facing method is prefixed `bridge$` (`bridge$getFontRenderer`,
  `bridge$displayScreen`, `bridge$getPlayer`), so a grep finds the whole JVM boundary. [LOCAL]
- The implementation package is grouped by domain: `kqsgbmqrcnszsl` 312 (Minecraft, render,
  GUI), `ghqtkprcdbowtf` 83 (resources, fonts, models), `tvqqutzvidhlqq` 57 (entities),
  `lvaxzbzhavlfaj` 50, `wlglfpwnovgxok` 46, `zsedfkyflbbjtg` 40, `etvgfrwkhqrlth` 30
  (render maths), `ipdxrqqfrjdoyq` 25 (items), `ykqptalcavcebx` 25 (world), ... [LOCAL, MAP loader]
- The transformation pipeline is Ichor, not Forge/Mixin: units registered in
  `gqwdqjhazvgdtj` (mapping remap, Gson patch, `Math.random` rewrite, LWJGL remap, post-mixin
  metadata repair), mixin config plugins in `dogbhumbirxbig` (`IMixinConfigPlugin`,
  `IExtension`), and `tarlorrxqmglui` caching mixin lists per `(Class, ClassLoader)`. No
  `@Mixin`-annotated class was found under `com/moonsworth` in this corpus; the mixin sources are
  located at runtime by the Ichor loader. [LOCAL grep; MAP loader §A]

### 2.7 Singleton access

Six global access points, all static: [LOCAL]

| Class | What it exposes |
|---|---|
| `Ref` (`util.net.Ref`) | `mc()`, `player()`, `world()`, `net()`, `font()`, `sendMessage()`, `monotonicTimeMillis()`, `isReverseZ()`, `IS_TEST` |
| `LunarClient` (`fahpcbegjwhcpj`) | dozens of static service fields + `lymfpobcqipuaz()` (Minecraft bridge), resource manager, bridge implementation |
| `Client` (`nmdiuynbtceezw`) | client singleton, ~100 getters, websocket + game-IPC handshake (per MAP loader §B) |
| `ManagerRegistry` (`rcbefujmxdxvps`) | every manager by class |
| `EventBus` (`hwmodfqoconedd`) | global event post/subscribe |
| `Framework` (`vcpaphjctnfutn`) | trait type constants |

`Ref.mc()` throws when Minecraft is not loaded and returns null under test; `IS_TEST` is a static
final computed from a JUnit check. [LOCAL]

### 2.8 Apollo: the second stack

`com.lunarclient.apollo` is a plugin API, not a client feature framework. [LOCAL]

- `Apollo` is a static holder of `ApolloPlatform`, `ApolloModuleManager`, `ApolloWorldManager`,
  `ApolloPlayerManager`; `ApolloManager.bootstrap(platform)` constructs them once and throws on a
  second bootstrap. [LOCAL]
- `ApolloModule` (`@ModuleDefinition` annotated) has `enable()`/`disable()`, `onEnable()`,
  options registered through `Options`, and a `ConfigTarget`. Modules are looked up by class in
  `ApolloModuleManager` (`isEnabled`, `getModule`, `getModules`). [LOCAL]
- Events use the annotation bus (`@Listen`, `EventBus.getBus()`), not the client bus. [LOCAL]
- `packetenrichment` (34 files) decorates outgoing/incoming packets with Apollo data;
  `mods/impl/Mod*.java` (e.g. `ModArmorstatus`, `ModClock`, `ModCps`) are server-pushed mods;
  `ModSettingApolloHandler` converts a mod into `modsetting.v1.Mod` protobuf. [LOCAL]
- Option model here is independent: `Option<?,?,?>`, `SimpleOption<T>`, `Options` registry,
  `EnumOption`, `ListOption`, `NumberOption`, `ConfigOptions` (node-path JSON load/save). [LOCAL]

So Lunar has **two option systems** (`config.option.ClientOption` and `apollo.option.Option`) and
**two event buses**. They are bridged by `ModSupport` / `ModsSettings` / `ModSettingApolloHandler`,
not unified. [LOCAL]

### 2.9 Recurring shapes

| Shape | Lunar instance | Evidence |
|---|---|---|
| Marker event base + hundreds of leaf classes | `Event` -> 263 subclasses | [LOCAL] |
| Listener record `(priority, consumer)` + sorted array | `nthdntorlssfjf` | [LOCAL] |
| Interface + `default` methods forwarding to a singleton | `EventHandler` -> `EventBus` | [LOCAL] |
| Builder with fluent chain + terminal `build()` | `OptionBuilderBase.lcycbpuczyfwlb`, `zvzeihefyehshp()` | [LOCAL] |
| Static factory methods instead of constructors | `OptionFactory`, `Fps.fwkugmpngcsumj`, `HudElementFactory` | [LOCAL] |
| ServiceLoader provider + registry with priorities | managers, mixin service, `AutoService` | [LOCAL] |
| Trait-map composition | features, options | [LOCAL] |
| JSON symmetry `load`/`save` | `JsonConfigurable` | [LOCAL] |
| Record for value objects | `Listener`, `nthdntorlssfjf`, many Apollo DTOs | [LOCAL] |
| Lombok `@Generated` accessors | every model class | [LOCAL] |
| Nullability annotations -> `Optional` returns | `@Nullable`, `Optional<T>` | [LOCAL] |

---

## 3. Naming conventions and idioms

### 3.1 Names

Rules are observed from named classes in `CORPUS` and from MAP; the Rust column is the mirror I
propose. [LOCAL examples; INFERRED Rust mirror]

| Concept | Lunar example | Observed rule | Rust mirror |
|---|---|---|---|
| Module id | `FPS`, `TOTEM_COUNTER_HUD_CHILD`, `TURBO_GROUP_REBUILDS_CHILD_HUD_MOD`, `REWIND_HANDLERS` | SCREAMING_SNAKE string, stable data, returned by `getId()` | `pub const FPS: ModuleId = ModuleId("FPS");` |
| Option id | `avgInSeconds`, `sampleAmt`, `roundedCorners`, `iconMode`, `showPrefix`, `totemHudType` | lowerCamelCase JSON key | `OptionId("avgInSeconds")` kept verbatim for config compatibility; Rust field `avg_in_seconds` with serde rename |
| Language key | `generalOptions`, `hudOptions`, `modToggleEnabled`, `toggleKeybindName` | lowerCamelCase id, resolved through `lang_id` trait | `&'static str` const in a `lang` table |
| Feature class | `TotemCounterHud`, `Fps`, `FeatureLifecycleManager`, `ModMetadata` | PascalCase, domain suffix | `struct TotemCounterHud` in `totem_counter_hud.rs` |
| Option class | `ToggleOption`, `FloatOption`, `ColorOption`, `KeybindOption` | PascalCase with `Option` suffix | `enum OptionKind { Toggle, Float, Color, Keybind, ... }` |
| Manager | `RenderSubmissionManager`, `CosmeticManager`, `FriendRequestManager` | PascalCase with `Manager` | same, in `managers/` |
| Widget | `NumberSliderWidget`, `KeybindCaptureWidget`, `ModCardWidget`, `ToggleButtonWidget` | PascalCase with `Widget` | same |
| Screen | `HudEditorScreen`, `SettingsScreen`, `ModMenuWidget` | PascalCase with `Screen` | `HudEditorScreen` |
| HUD element | `DirectionHud`, `TotemCounterHud`, `InventoryHud`, `SkyblockFarming*Hud` | PascalCase with `Hud` | same, under `ojbs-hud` |
| Event | `ApolloReceivePacketEvent`, `ClickEvent`, `RenderEvent` | PascalCase with `Event` | `enum GameEvent::Render(RenderEvent)` or `struct RenderEvent` |
| Bridge interface | `Bridge5_12`, `Bridge10_2`, `BridgeExtension_5`, `GuiScreenBridge` | `Bridge` + interface version, or `DomainBridge` | `trait MinecraftBridge`, versioned ABI `BRIDGE_VERSION` |
| Bridge method | `bridge$getFontRenderer`, `bridge$displayScreen` | `bridge$` prefix on every Minecraft-facing method | no prefix needed; boundary is the crate |
| Mixin/bridge helper | `SpraysBridge`, `CosmeticsBridge`, `nameplate/FriendApiLegacy` | `XxxBridge` for GUI mixin helpers | transform rules, not types |
| Package | `szqtukmelnhzeu`, `nfqkzzifmvsonp`, `kqsgbmqrcnszsl` | 14-letter lowercase random word, regenerated per build | stable `snake_case` module paths, never derived from Lunar names |
| Trait name string | `hud_renderer`, `staff_mod`, `ichor_keybind`, `children`, `enabled`, `load_state` | snake_case string, declared once | `const NAME: &str = "hud_renderer"` on a slot marker |

### 3.2 Idioms

| Idiom in the Java | Meaning | Rust translation |
|---|---|---|
| `var0`, `var1`, `var2` locals | obfuscator/decompiler leftover, no information | do not mirror; name by intent |
| `eabkrsiqksurjn(trait)` | get trait | `traits.get::<Slot>()` |
| `fluqhzhskdcayg(trait, v)` | put trait | `traits.insert::<Slot>(v)` |
| `kbrhalpzoigawu(trait)` | has trait | `traits.contains::<Slot>()` |
| `dlstkfeiaheblo(entry)` | get or panic | `expect("trait registered")` |
| `sulsgpugfiakgm(trait, f)` | get or insert-with-default | `get_or_insert_with` |
| `zvzeihefyehshp()` | builder `build()` | `build()` |
| `djjzrttvgwvcss(JsonObject)` | serialize | `serde::Serialize` |
| `load(JsonObject)` | deserialize | `serde::Deserialize` |
| `bridge$foo()` | cross JVM boundary | FFI function / snapshot field |
| `@Generated` (Lombok) | generated accessor | `#[derive(...)]` |
| `@Nullable`, `Optional<T>` | absence | `Option<T>` |
| `ifyxkmmdoibwu()` / records | value type | `struct` or tuple |
| `reddmqzvdobatb(Class, Supplier)` | post event | `bus.post(RenderEvent { .. })` |
| `handle(X.class, x -> ...)` | subscribe | `bus.subscribe::<X>(priority, ..)` |

---

## 4. Data flow

### 4.1 Server -> websocket -> managers -> modules -> HUD/render

Evidence: `bwpwajiczcwmzt` handlers and the per-domain ws packages [LOCAL]; manager registry [LOCAL];
module event subscription [LOCAL]; HUD element ownership [LOCAL].

```
Lunar backend
   |  protobuf over WebSocket (com.lunarclient.websocket.*)
   v
bwpwajiczcwmzt  (extends WebSocketClient, implements EventHandler)
   |  handshake.v1.Handshake / LoginResponse per service
   |  on push: ClientboundWebSocketMessage -> ContentsCase switch
   v
EventBus.post(EventClass, () -> new EventClass(payload))
   |                                          \
   |                                           -> ManagerRegistry.get(ManagerClass)
   |                                              (friend, cosmetic, badge, profile, ...)
   v
Feature modules (454 subclasses of Module) subscribed with handle(EventClass, consumer)
   |  options read via OptionTraits / ClientOption
   |  state written to managers, HUD traits, render submission
   v
HUD elements (MovableHudElement) / screens / render pipeline
   |  HudRenderContext, TypedHudRenderer, HudElementFactory
   v
Draw calls through the bridge (bridge$*) -> Minecraft/LWJGL
```

Ordering details that matter: the websocket client is itself an `EventHandler` and posts events;
managers are pulled by class from the registry inside the handlers; modules subscribe at init
(priority 100 default) and are toggled by `updateEnabled`. [LOCAL]

### 4.2 Config -> options -> widgets

```
%APPDATA%/.lunarclient/settings/...  (per profile)
   |  controls.json  general.json  mods.json  performance.json
   v
ModsSettings / config managers (sxfhddqftyswiu, ModProfileManager)
   |  load(JsonObject) per JsonConfigurable, sorted by priority
   v
Module.load -> its trait-registered JsonConfigurables -> ClientOption instances
   |  AbstractOption.load: Codec<T> value + children
   |  update(value): set -> notify OptionUpdateListeners -> post ClientOptionUpdateEvent
   v
Settings tree: SettingsPage -> SettingsSection -> SettingsNode -> ModSettings
   v
Option widgets (31 subclasses of OptionWidget): bind ClientOption, render row,
tooltip from name/description, reset icon when non-default
   |  user input -> option.update(...)
   v
Same option object the module reads at runtime (single source of truth)
```

The profile set is `controls.json`, `general.json`, `mods.json`, `performance.json`
[LOCAL, `ModProfileManager`]. Options and modules are the same objects the runtime uses; the UI
does not keep a copy [LOCAL].

### 4.3 Module enable/disable

```
user toggles module / keybind / parent toggled
   -> setEnabled(boolean) on the enabled-state trait
   -> Module.updateEnabled() (final)
        recompute: parent -> support -> restriction -> intercept -> own option
        if changed:
           notify FeatureLifecycleManager
           attach or detach event handlers
           recurse into FeatureChildren
           persist via mods.json on save
```

### 4.4 Apollo round trip

```
server plugin -> lunar:apollo plugin message -> ApolloNetworkManager
   -> ApolloModuleManager.getModule(class) -> module.onEnable / handler
   -> EventBus (apollo) -> @Listen method
   -> render via Apollo render families (beam, border, glow, waypoint, ...)

client -> server:
   Apollo option changed -> ModSettingApolloHandler -> modsetting.v1.Mod
   -> ApolloNetworkManager -> plugin message
```

[LOCAL for the classes and the `lunar:apollo` channel constant; the direction is INFERRED from
method names and the plugin-message API.]

---

## 5. What this implies for our Rust crates

### 5.1 Design rules

1. **Keep the trait-slot idea, drop the int ids.** Lunar's power comes from capability composition;
   its fragility comes from ids assigned by declaration order. Use typed slot markers.
2. **Model the lifecycle as an explicit enum and a state transition function**, not as virtual
   callbacks hidden in constructors.
3. **Keep event dispatch priority-ordered and exact-typed**, but make registration explicit and
   return a subscription handle.
4. **Replace every static locator with an injected context** (`&Services`, `&mut ModuleCtx`).
   Keep one registry only where the set is genuinely open (managers, modules).
5. **Options are data**: id, value, default, metadata, observers, codec. Widgets bind to the option
   through a type-erased view, never own a copy.
6. **The bridge is a crate boundary**, not a class family. Snapshot DTOs in, display list out.
7. Preserve Lunar's string ids (module `FPS`, option `avgInSeconds`) as data for config
   compatibility and parity tests; never encode them into Rust type names.

### 5.2 Mechanism -> Rust design

| Lunar mechanism | What it buys | Rust design | Crate |
|---|---|---|---|
| Trait map + TraitType int ids | composition, open extension | typed slot markers over `Any` map; explicit struct fields where the set is closed | `ojbs-core` |
| `Framework` static trait constants | global names | `const` slot marker types, no global mutable registry | `ojbs-core` |
| `AbstractFeature` lifecycle | ordered init, enable, config | `Module` trait + `LoadState` enum + `ModuleRegistry` driver | `ojbs-modules` |
| `FeatureChildren` composite | nested modules | `Vec<ModuleId>` in module metadata, recursive init | `ojbs-modules` |
| Event bus class-keyed | decoupling | typed `EventBus` with priority + subscription ids; enum for hot events | `ojbs-core` |
| Manager ServiceLoader registry | open service set | concrete `Services` struct for fixed services; `Registry<T>` for open families | `ojbs-core` / `ojbs-accounts` |
| `ClientOption` + 33 subclasses | typed settings | `Option<T>` handle + `OptionKind` enum + `OptionStore`; serde codec | `ojbs-core` |
| `SettingsPage/Section/Node` | UI hierarchy | `SettingsPage` data model, no UI type in config | `ojbs-core` |
| `OptionWidget` 31 subclasses | one row per kind | `OptionWidget` trait + factory match on `OptionKind` | `ojbs-ui` |
| `Widget`/`WidgetBase` | retained UI tree | `Widget` trait (layout/paint/event), owned children, `WidgetId` | `ojbs-ui` |
| `bridge`/`dqzijt`/`bridge$` | JVM isolation | `ojbs-bridge` ABI + snapshot DTOs + display list | `ojbs-bridge` |
| Apollo module stack | server-driven mods | separate `apollo` module in `ojbs-core`, own option namespace, own events | `ojbs-core` |
| `Ref` / `LunarClient` statics | convenience | `&Ctx` passed explicitly; no `lazy_static` service locator | everywhere |

### 5.3 Crate map (from PORT §6)

| Crate | Owns in the port |
|---|---|
| `ojbs-core` | domain types, trait slots, option model, config/profiles, Apollo codecs, HUD model/anchors, chat/commands, serverdata |
| `ojbs-modules` | module trait, registry, lifecycle, all feature modules, driver logic |
| `ojbs-ui` | widget tree, screens, layout, theme tokens, animations, HUD editor state, mod menu |
| `ojbs-render` | asset decode, atlas, geometry, molang, gecko, skinning, animation state |
| `ojbs-bridge` | JNI ABI, snapshot DTOs, display list, event pump, bridge version |
| `ojbs-hud` | external overlay host, HUD elements/editor rendering |
| `ojbs-agent` | JVMTI lifecycle, transform rules, JNI, in-game recording |
| `ojbs-accounts` | auth, websocket/RPC/social transport |
| `ojbs-replay` | replay containers, events, playback |
| `ojbs-proto` | 1.8.9 wire for replay/tools/mock/ping |

### 5.4 Rust module skeletons

**`ojbs-core/src/traits.rs`** - typed slots, the Rust shape of `TraitMap`:

```rust
//! Typed capability slots. Mirrors Lunar's trait map (qbfqnlouylhzcp) with one
//! change: a slot is identified by its marker type, not by a per-build int id.

use std::any::{Any, TypeId};
use std::collections::HashMap;

/// One slot. Implement on a zero-sized marker; `Value` is what the slot stores.
pub trait Slot {
    type Value: Any + Send + Sync;
    /// Stable, human-readable name. Never used as a lookup key.
    const NAME: &'static str;
}

/// Heterogeneous store: Lunar's `moumpdmdjjakrg`, keyed by marker type.
#[derive(Default)]
pub struct Traits {
    slots: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
}

impl Traits {
    pub fn insert<S: Slot>(&mut self, value: S::Value) -> Option<S::Value> {
        self.slots
            .insert(TypeId::of::<S>(), Box::new(value))
            .and_then(|old| old.downcast::<S::Value>().ok())
            .map(|boxed| *boxed)
    }

    pub fn get<S: Slot>(&self) -> Option<&S::Value> {
        self.slots.get(&TypeId::of::<S>())?.downcast_ref::<S::Value>()
    }

    pub fn get_mut<S: Slot>(&mut self) -> Option<&mut S::Value> {
        self.slots.get_mut(&TypeId::of::<S>())?.downcast_mut::<S::Value>()
    }

    pub fn remove<S: Slot>(&mut self) -> Option<S::Value> {
        self.slots.remove(&TypeId::of::<S>())?.downcast::<S::Value>().ok().map(|b| *b)
    }

    pub fn contains<S: Slot>(&self) -> bool {
        self.slots.contains_key(&TypeId::of::<S>())
    }
}

// Slot declarations live next to the thing they store, like Framework's constants.
pub struct HudRegistrySlot;
impl Slot for HudRegistrySlot {
    type Value = crate::hud::HudRegistry;
    const NAME: &'static str = "hud_registry";
}

pub struct ModEnabledSlot;
impl Slot for ModEnabledSlot {
    type Value = crate::mods::EnabledState;
    const NAME: &'static str = "enabled";
}
```

**`ojbs-core/src/options.rs`** - option model shared by modules and widgets:

```rust
use std::any::Any;
use serde::{Deserialize, Serialize};

/// Stable Lunar id, kept verbatim ("avgInSeconds", "FPS").
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct OptionId(pub &'static str);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptionKind { Toggle, Number, Enum, Color, Keybind, List, Text, Button }

#[derive(Debug)]
pub enum OptionError {
    Missing(OptionId),
    WrongType(&'static str),
    Json(serde_json::Error),
}

/// Type-erased option view used by the settings UI and the config writer.
pub trait AnyOption {
    fn id(&self) -> OptionId;
    fn kind(&self) -> OptionKind;
    fn label(&self) -> &str;
    fn is_default(&self) -> bool;
    fn reset(&mut self);
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn save(&self, out: &mut serde_json::Map<String, serde_json::Value>);
    fn load(&mut self, input: &serde_json::Map<String, serde_json::Value>) -> Result<(), OptionError>;
    /// The write path for widgets: a slider sends a number, a toggle a bool.
    fn set_json(&mut self, value: &serde_json::Value) -> Result<(), OptionError>;
}

/// A typed option. `T` is the value; observers see every accepted change.
pub struct Option<T> {
    id: OptionId,
    kind: OptionKind,
    label: String,
    value: T,
    default: T,
    observers: Vec<Box<dyn FnMut(&T)>>,
}

impl<T: Clone + PartialEq + Serialize + for<'de> Deserialize<'de> + 'static> Option<T> {
    pub fn new(id: OptionId, kind: OptionKind, default: T) -> Self {
        Self { id, kind, label: id.0.to_owned(), value: default.clone(), default, observers: Vec::new() }
    }

    pub fn get(&self) -> &T { &self.value }

    pub fn set(&mut self, next: T) {
        if next != self.value {
            self.value = next;
            for observer in &mut self.observers {
                observer(&self.value);
            }
        }
    }

    pub fn observe(&mut self, f: impl FnMut(&T) + 'static) {
        self.observers.push(Box::new(f));
    }

    pub fn reset(&mut self) { self.set(self.default.clone()); }
}

impl<T> AnyOption for Option<T>
where
    T: Clone + PartialEq + Serialize + for<'de> Deserialize<'de> + 'static,
{
    fn id(&self) -> OptionId { self.id }
    fn kind(&self) -> OptionKind { self.kind }
    fn label(&self) -> &str { &self.label }
    fn is_default(&self) -> bool { self.value == self.default }
    fn reset(&mut self) { self.value = self.default.clone(); }
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }

    fn save(&self, out: &mut serde_json::Map<String, serde_json::Value>) {
        if let Ok(value) = serde_json::to_value(&self.value) {
            out.insert(self.id.0.to_owned(), value);
        }
    }

    fn load(&mut self, input: &serde_json::Map<String, serde_json::Value>) -> Result<(), OptionError> {
        let raw = input.get(self.id.0).ok_or(OptionError::Missing(self.id))?;
        self.value = serde_json::from_value(raw.clone()).map_err(OptionError::Json)?;
        Ok(())
    }

    fn set_json(&mut self, value: &serde_json::Value) -> Result<(), OptionError> {
        self.value = serde_json::from_value(value.clone()).map_err(OptionError::Json)?;
        Ok(())
    }
}

/// Everything a module or profile owns, in declaration order.
#[derive(Default)]
pub struct OptionStore {
    order: Vec<OptionId>,
    by_id: std::collections::HashMap<OptionId, Box<dyn AnyOption>>,
}

impl OptionStore {
    pub fn add<O: AnyOption + 'static>(&mut self, option: O) -> &mut O {
        self.order.push(option.id());
        let id = option.id();
        self.by_id.insert(id, Box::new(option));
        self.by_id.get_mut(&id).unwrap().as_any_mut().downcast_mut::<O>().unwrap()
    }

    pub fn get(&self, id: OptionId) -> Option<&dyn AnyOption> {
        self.by_id.get(&id).map(|boxed| boxed.as_ref())
    }

    pub fn get_mut(&mut self, id: OptionId) -> Option<&mut (dyn AnyOption + '_)> {
        self.by_id.get_mut(&id).map(|boxed| boxed.as_mut())
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn AnyOption> {
        self.order.iter().filter_map(|id| self.by_id.get(id)).map(|boxed| boxed.as_ref())
    }
}
```

**`ojbs-core/src/events.rs`** - priority bus with subscription handles:

```rust
//! The Rust shape of Lunar's `hwmodfqoconedd` bus: exact-type dispatch,
//! descending priority, re-entrancy safe.

use std::any::{Any, TypeId};
use std::collections::HashMap;

pub type SubscriptionId = u64;

/// Marker for payload types. Closed sets can use an enum instead.
pub trait Event: 'static {}

type Handler = Box<dyn FnMut(&dyn Any)>;

struct Listener {
    id: SubscriptionId,
    priority: i32,
    handler: Handler,
}

#[derive(Default)]
pub struct EventBus {
    listeners: HashMap<TypeId, Vec<Listener>>,
    next_id: SubscriptionId,
}

impl EventBus {
    pub fn subscribe<E: Event>(&mut self, priority: i32, mut f: impl FnMut(&E) + 'static) -> SubscriptionId {
        let id = self.next_id;
        self.next_id += 1;
        let handler: Handler = Box::new(move |any| {
            if let Some(event) = any.downcast_ref::<E>() {
                f(event);
            }
        });
        let list = self.listeners.entry(TypeId::of::<E>()).or_default();
        list.push(Listener { id, priority, handler });
        list.sort_by_key(|listener| std::cmp::Reverse(listener.priority));
        id
    }

    pub fn unsubscribe(&mut self, id: SubscriptionId) -> bool {
        let mut removed = false;
        for list in self.listeners.values_mut() {
            let before = list.len();
            list.retain(|listener| listener.id != id);
            removed |= list.len() != before;
        }
        removed
    }

    /// Posts to every listener of the exact type, highest priority first.
    /// Handlers cannot touch the bus: they only get the event and their own
    /// captured state, so re-entrancy is impossible by construction.
    pub fn post<E: Event>(&mut self, event: &E) {
        let Some(list) = self.listeners.get_mut(&TypeId::of::<E>()) else { return };
        for listener in list.iter_mut() {
            (listener.handler)(event);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TickEvent { pub tick: u64 }

#[derive(Clone, Copy, Debug)]
pub struct Render2dEvent { pub partial_ticks: f32 }

impl Event for TickEvent {}
impl Event for Render2dEvent {}

/// Closed set used by the module dispatch loop. Open payloads stay typed
/// on the bus; hot-path consumers can match this enum without downcasting.
#[derive(Clone, Copy, Debug)]
pub enum GameEvent {
    Tick(TickEvent),
    Render2d(Render2dEvent),
}
```

**`ojbs-modules/src/lib.rs`** - module contract, lifecycle and registry:

```rust
//! Lunar's AbstractFeature (rryjgwqvmdohei) as an explicit lifecycle.

use ojbs_core::events::EventBus;
use ojbs_core::naming::ModuleId;
use ojbs_core::options::OptionStore;
use ojbs_core::traits::Traits;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LoadState {
    #[default]
    Constructor,
    Initialized,
    OptionsInitialized,
    ChildrenInitialized,
    LoadingConfig,
    LoadedConfig,
    Complete,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Category { Hud, Render, Combat, Movement, Player, Misc, Skyblock, General }

#[derive(Debug)]
pub enum ModuleError {
    DuplicateId(ModuleId),
    MissingParent(ModuleId),
    Cycle(Vec<ModuleId>),
    Option(ojbs_core::options::OptionError),
}

/// What a module may do while it runs. No globals: everything is here.
pub struct ModuleCtx<'a> {
    pub options: &'a mut OptionStore,
    pub traits: &'a mut Traits,
    pub events: &'a mut EventBus,
    pub services: &'a ojbs_core::services::Services,
}

/// One feature. Mirrors ModuleContract + the lifecycle methods of AbstractFeature.
pub trait Module: Send {
    fn id(&self) -> ModuleId;
    fn category(&self) -> Category { Category::General }
    fn children(&self) -> &[ModuleId] { &[] }

    fn enabled(&self) -> bool;
    fn set_enabled(&mut self, on: bool);
    fn load_state(&self) -> LoadState;

    /// Register options and children. Called once, in registration order.
    fn init(&mut self, ctx: &mut ModuleCtx<'_>) -> Result<(), ModuleError>;
    /// Subscribe to events. Called when the module becomes enabled.
    fn attach(&mut self, ctx: &mut ModuleCtx<'_>);
    /// Drop subscriptions. Called when it becomes disabled.
    fn detach(&mut self, ctx: &mut ModuleCtx<'_>);
    /// React to an event. Only enabled modules are dispatched to.
    fn on_event(&mut self, event: &ojbs_core::events::GameEvent, ctx: &mut ModuleCtx<'_>);
}

/// Ordered module owner: Lunar's FeatureLifecycleManager + FeatureChildren.
#[derive(Default)]
pub struct ModuleRegistry {
    modules: Vec<Box<dyn Module>>,
    by_id: std::collections::HashMap<ModuleId, usize>,
}

impl ModuleRegistry {
    pub fn insert(&mut self, module: Box<dyn Module>) -> Result<(), ModuleError> {
        let id = module.id();
        if self.by_id.contains_key(&id) {
            return Err(ModuleError::DuplicateId(id));
        }
        self.by_id.insert(id, self.modules.len());
        self.modules.push(module);
        Ok(())
    }

    pub fn get(&self, id: ModuleId) -> Option<&dyn Module> {
        self.by_id.get(&id).map(|&index| self.modules[index].as_ref())
    }

    pub fn get_mut(&mut self, id: ModuleId) -> Option<&mut (dyn Module + '_)> {
        self.by_id.get(&id).copied().map(move |index| self.modules[index].as_mut())
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn Module> {
        self.modules.iter().map(|module| module.as_ref())
    }

    /// Initialize in registration order, then attach the enabled modules.
    pub fn init_all(&mut self, ctx: &mut ModuleCtx<'_>) -> Result<(), ModuleError> {
        for module in &mut self.modules {
            module.init(ctx)?;
        }
        for module in &mut self.modules {
            if module.enabled() {
                module.attach(ctx);
            }
        }
        Ok(())
    }

    /// The single enable path: state first, then attach/detach, like Lunar's
    /// updateEnabled -> FeatureLifecycleManager.
    pub fn set_enabled(&mut self, id: ModuleId, on: bool, ctx: &mut ModuleCtx<'_>) -> Result<(), ModuleError> {
        let index = *self.by_id.get(&id).ok_or(ModuleError::MissingParent(id))?;
        let module = &mut self.modules[index];
        if module.enabled() == on {
            return Ok(());
        }
        module.set_enabled(on);
        if on { module.attach(ctx) } else { module.detach(ctx) }
        Ok(())
    }

    pub fn dispatch(&mut self, event: &ojbs_core::events::GameEvent, ctx: &mut ModuleCtx<'_>) {
        for module in &mut self.modules {
            if module.enabled() {
                module.on_event(event, ctx);
            }
        }
    }
}
```

**`ojbs-core/src/services.rs`** - concrete services instead of a static locator:

```rust
//! Lunar's ManagerRegistry (rcbefujmxdxvps) and LunarClient (fahpcbegjwhcpj),
//! expressed as one owned context. Concrete fields for the fixed services;
//! a registry only for the open families.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

pub struct Services {
    pub profiles: Arc<crate::profiles::ProfileManager>,
    pub hud: Arc<crate::hud::HudRegistry>,
    pub accounts: Arc<crate::accounts::AccountManager>,
    /// Open family: things registered by plugins or features at startup.
    pub managers: ManagerRegistry,
}

#[derive(Default)]
pub struct ManagerRegistry {
    entries: HashMap<TypeId, Arc<dyn Any + Send + Sync>>,
}

impl ManagerRegistry {
    pub fn insert<T: Any + Send + Sync>(&mut self, value: Arc<T>) {
        self.entries.insert(TypeId::of::<T>(), value);
    }

    pub fn get<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        self.entries.get(&TypeId::of::<T>())?.clone().downcast::<T>().ok()
    }
}
```

**`ojbs-ui/src/widget.rs`** - retained widget tree:

```rust
//! Lunar's Lcui: jukwqtmphkkkou (contract) + acxpejxooarfcg (base).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

impl Rect {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px <= self.x + self.w && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow { Ignored, Consumed }

#[derive(Clone, Debug)]
pub enum UiEvent {
    MouseMove { x: f32, y: f32 },
    MouseDown { x: f32, y: f32, button: u8 },
    MouseUp { x: f32, y: f32, button: u8 },
    Wheel { delta: f32 },
    Key { code: u32, pressed: bool },
    Char { ch: char },
}

pub trait UiBackend {
    fn rect(&mut self, r: Rect, color: u32);
    fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: u32);
    fn texture(&mut self, id: u32, quad: Rect, uv: Rect);
    fn scissor(&mut self, r: Rect);
}

pub struct LayoutCtx { pub scale: f32 }
pub struct PaintCtx { pub mouse: (f32, f32) }

pub trait Widget {
    fn layout(&mut self, ctx: &LayoutCtx, bounds: Rect) -> Rect;
    fn paint(&self, ctx: &PaintCtx, out: &mut dyn UiBackend);
    fn on_event(&mut self, event: &UiEvent) -> Flow { Flow::Ignored }
}

/// One settings row. Lunar has 31 subclasses of `wgzlycmwstkmau`; in Rust the
/// row is one type parameterised by kind, not a class per option.
pub trait OptionWidget: Widget {
    fn option_id(&self) -> ojbs_core::options::OptionId;
    fn kind(&self) -> ojbs_core::options::OptionKind;
}

pub struct OptionRow {
    id: ojbs_core::options::OptionId,
    kind: ojbs_core::options::OptionKind,
    label: String,
    bounds: Rect,
}

impl OptionRow {
    pub fn for_option(option: &dyn ojbs_core::options::AnyOption) -> Self {
        Self { id: option.id(), kind: option.kind(), label: option.label().to_owned(), bounds: Rect::default() }
    }
}

impl Widget for OptionRow {
    fn layout(&mut self, _ctx: &LayoutCtx, bounds: Rect) -> Rect {
        self.bounds = bounds;
        bounds
    }

    fn paint(&self, ctx: &PaintCtx, out: &mut dyn UiBackend) {
        if self.bounds.contains(ctx.mouse.0, ctx.mouse.1) {
            out.rect(self.bounds, 0x22FF_FFFF);
        }
        let color = match self.kind {
            ojbs_core::options::OptionKind::Toggle => 0xFF89_B4FA,
            _ => 0xFFFF_FFFF,
        };
        out.text(&self.label, self.bounds.x + 4.0, self.bounds.y + 2.0, 12.0, color);
    }
}

impl OptionWidget for OptionRow {
    fn option_id(&self) -> ojbs_core::options::OptionId { self.id }
    fn kind(&self) -> ojbs_core::options::OptionKind { self.kind }
}
```

**`ojbs-bridge/src/lib.rs`** - the boundary stays a crate boundary (full design in PORT §2.2):

```rust
//! One ABI between Rust and the Java adapter. No Minecraft type crosses it.

pub const BRIDGE_VERSION: u32 = 2;

#[repr(C)]
pub struct TickSnapshot {
    pub tick: u64,
    pub world_time: i64,
    pub player_x: f32,
    pub player_y: f32,
    pub player_z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

#[repr(C)]
pub struct EntitySnapshot {
    pub entity_id: i32,
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub health: f32,
}

pub enum DisplayCommand {
    Rect { x: f32, y: f32, w: f32, h: f32, color: u32 },
    Text { x: f32, y: f32, size: f32, color: u32, glyphs: Vec<u16> },
    Texture { x: f32, y: f32, w: f32, h: f32, id: u32, u: f32, v: f32 },
    Scissor { x: f32, y: f32, w: f32, h: f32 },
}

pub struct DisplayList { pub commands: Vec<DisplayCommand> }

pub trait GameBridge {
    fn tick(&self) -> TickSnapshot;
    fn entities(&self) -> Vec<EntitySnapshot>;
    fn chat(&self, text: &str);
    fn plugin_message(&self, channel: &str, body: &[u8]);
    fn draw(&self, list: &DisplayList);
}
```

**`ojbs-core/src/naming.rs`** - Lunar ids as data, not type names:

```rust
//! Stable ids mirrored from Lunar. These are CONFIG KEYS: never rename.

pub use crate::options::OptionId;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ModuleId(pub &'static str);

pub mod modules {
    use super::ModuleId;
    pub const FPS: ModuleId = ModuleId("FPS");
    pub const TOTEM_COUNTER_HUD_CHILD: ModuleId = ModuleId("TOTEM_COUNTER_HUD_CHILD");
    pub const TURBO_GROUP_REBUILDS_CHILD_HUD_MOD: ModuleId = ModuleId("TURBO_GROUP_REBUILDS_CHILD_HUD_MOD");
}

pub mod options {
    use super::OptionId;
    pub const AVG_IN_SECONDS: OptionId = OptionId("avgInSeconds");
    pub const SAMPLE_AMOUNT: OptionId = OptionId("sampleAmt");
    pub const SCALE: OptionId = OptionId("scale");
    pub const ROUNDED_CORNERS: OptionId = OptionId("roundedCorners");
}

#[cfg(test)]
mod tests {
    #[test]
    fn ids_are_unique() {
        let mut modules = std::collections::HashSet::new();
        for id in [
            super::modules::FPS,
            super::modules::TOTEM_COUNTER_HUD_CHILD,
            super::modules::TURBO_GROUP_REBUILDS_CHILD_HUD_MOD,
        ] {
            assert!(modules.insert(id.0), "duplicate module id {}", id.0);
        }

        let mut options = std::collections::HashSet::new();
        for id in [
            super::options::AVG_IN_SECONDS,
            super::options::SAMPLE_AMOUNT,
            super::options::SCALE,
            super::options::ROUNDED_CORNERS,
        ] {
            assert!(options.insert(id.0), "duplicate option id {}", id.0);
        }
    }
}
```

### 5.5 Test strategy the architecture suggests

- **JSON round-trip goldens** for every option and profile, exactly like `JsonConfigurable`'s
  symmetric `load`/`save`: the 176-module / 1,484-option snapshot in `research/data` is the
  reference. [INFERRED from LOCAL structure]
- **Lifecycle trace tests**: construct, init, enable, disable, detach, assert the `LoadState`
  sequence and the subscription set.
- **Event ordering tests**: two listeners at priority 100 and 200, assert descending order and
  per-listener failure isolation.
- **Registry tests**: duplicate id and duplicate priority must fail with a named error.
- **Widget golden PNGs** for option rows against the menu spikes.
- **Bridge round-trip**: encode/decode display list and snapshots without a JVM.

### 5.6 Writing better skills from this

A skill for this codebase should carry: the chain of anchors (`Module` base -> `Framework` trait
registry -> `ManagerRegistry` -> `EventBus`), the invariants (exact-class dispatch, int ids are
per-build, directory names lie), the pair of module systems, and the build/prove commands. The
patterns in this doc are the "why" a skill can cite instead of re-deriving it.

---

## 6. Lessons

### 6.1 Top 10 to adopt

1. **Compose by capability, not by inheritance.** The trait map keeps features and options flat;
   `Module` and `ClientOption` are the same shape. Rust: typed slots (`Slot` markers).
2. **One explicit lifecycle with named states.** `CONSTRUCTOR..COMPLETE` makes init order
   debuggable and idempotent-ish. Rust: `LoadState` + a driver that owns transitions.
3. **Priority-ordered, exact-typed event dispatch.** Predictable order, no accidental superclass
   handlers. Rust: `EventBus` with `(priority, handler)` and subscription ids.
4. **A manager registry with duplicate detection and explicit priorities.** It fails loudly on a
   collision instead of silently overwriting. Rust: `Registry<T>` returning `Result`.
5. **Options as first-class data with metadata traits.** `OptionTraits` is why the same option can
   appear in the mod menu, the HUD editor, keybinds and Apollo without a special case. Rust:
   `OptionId` + `OptionKind` + metadata + observers.
6. **Stable string ids as the contract.** `FPS`, `avgInSeconds`, `hud_renderer` survive renames of
   the classes around them. Rust: ids as constants, never as type names.
7. **A hard bridge boundary with versioned interfaces.** `bridge` imports nothing from `client`;
   `Bridge5_12` versions the ABI. Rust: `ojbs-bridge` crate and `BRIDGE_VERSION`.
8. **Symmetric JSON load/save on every model.** `JsonConfigurable` is the whole persistence
   story, and profiles are just four JSON files. Rust: serde round-trip as the test.
9. **Builders and factories for the combinatorial types.** `OptionFactory` + fluent builders keep
   the option family usable. Rust: `Option::new(..).with_range(..)`.
10. **Keep the plugin API separate from the client feature API.** Apollo has its own modules,
    options, bus and protobuf; it does not contaminate the client framework. Rust: separate
    `apollo` namespace with its own option model if needed.

### 6.2 Five to avoid

1. **Static service-locator god classes.** `Ref`, `LunarClient` (`fahpcbegjwhcpj`), `Client`
   (`nmdiuynbtceezw`), `ManagerRegistry` and `EventBus` are five of the six global entry points,
   each with dozens of members; `Ref.mc()` can throw from anywhere. Rust: pass
   `&Services`/`&mut ModuleCtx`.
2. **Mega-packages and package cycles.** `szqtukmelnhzeu` is 1,524 files; `nfqkzzifmvsonp` 1,462;
   `config` imports UI, `util` imports managers, managers import modules. Rust: split crates by
   layer, keep dependencies downward.
3. **Per-build int ids as architecture.** Trait ids are registration order and class names change
   every build, so nothing can be referenced stably outside the jar. Rust: marker types and
   stable strings; no integer identity.
4. **One integer space for id and priority.** `ManagerProvider` uses an int id and an int
   priority, and a duplicate of either throws; adding a manager can collide with an unrelated
   one. Rust: separate `ManagerId` and an explicit ordered list.
5. **Reflection-driven registration and lifecycle.** `ServiceLoader`, `@AutoService`, `@Listen`
   reflection, Lombok-generated members: behaviour lives in annotations and classpath scanning,
   invisible to a reader. Rust: explicit `register()` calls in one place, exhaustive matches.

### 6.3 One-line port rule

Copy the data model and the lifecycle; replace the statics with context, the int ids with types,
and the reflection with explicit registration. [INFERRED]

---

## 7. Evidence appendix

### 7.1 Commands that produced the numbers

```powershell
$root  = "$env:TEMP\lunar-full-src-named-v2"
$files = (Get-ChildItem $root -Recurse -File -Filter *.java).FullName

# corpus counts per family
$files |
  ForEach-Object { ($_ -replace '.*lunar-full-src-named-v2\\','' -split '\\')[0..3] -join '\' } |
  Group-Object | Sort-Object Count -Descending

# module subclasses
Select-String -Path $files -Pattern 'extends rryjgwqvmdohei' -AllMatches | Measure-Object

# dependency direction (import occurrences per family)
Select-String -Path $files -Pattern '^import com\.moonsworth\.lunar\.client\.([a-z]+)' -AllMatches

# bridge floor
$bridgeFiles = (Get-ChildItem "$root\com\moonsworth\lunar\bridge" -Recurse -File -Filter *.java).FullName
Select-String -Path $bridgeFiles -Pattern '^import com\.moonsworth\.lunar\.client\.'
```

### 7.2 Negative findings (recorded, not invented around)

- No `net/minecraft` sources in the corpus: the bridge is the only Minecraft surface. [LOCAL, doc 123]
- `bridge` imports zero client classes; the client imports 1,714 bridge types. [LOCAL]
- Only one client import leaks into `dqzijtbjmcqnnv` (`srtygpiqyyjgno -> util.net.ljrjsmlxmdcdfb`). [LOCAL]
- There is no unified option model: `config.option.ClientOption` and `apollo.option.Option` are
  separate hierarchies. [LOCAL]
- There is no unified event bus: `bxsnzbdupcdlde.EventBus` and `apollo.event.EventBus` are separate. [LOCAL]
- No `Ref` class exists in `util` root; the only `Ref` is `util.net.Ref`. [LOCAL]
- The main menu is a web surface (`webosr`, `mainmenu`), not a native widget tree. [LOCAL; doc 119 for the offscreen limit]
- Directory names in the corpus are not package names (see header). [LOCAL]

### 7.3 Limits

- The corpus is a partial rename; obfuscated names remain, so class-level roles are sometimes
  inferred from structure and strings (tagged as such in MAP, not repeated as fact here).
- Counts are files, not classes: inner classes are folded into their outer file by the decompiler.
- Import counts measure coupling in source, not runtime calls.
- No live run was made; behaviour claims are from code reading only.
