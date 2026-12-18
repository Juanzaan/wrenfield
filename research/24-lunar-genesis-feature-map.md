# 24 - Lunar genesis feature map

Read-only research. Source: every file under
`research/17/lunar-harvest/jar/META-INF/lunar/genesis/` (131 JSON manifests harvested from
`lunar.jar`), plus `research/21-lunar-mod-framework-re.md` for the class-name cross-check.
No code or repo file was modified. Tags: `[LOCAL]` = read directly from the files,
`[INFERRED]` = deduced from names, naming conventions or surrounding context.

## 1. The manifest schema

`[LOCAL]` All 131 files share one shape. Six keys are present in every file; a seventh
(`entrypoint`) appears in 7.

| Key | Type | Presence | Meaning |
|---|---|---|---|
| `name` | string | 131/131 | Module name, e.g. `lunar_lib-hud` |
| `id` | string | 131/131 | Stable id; `name` with `_` to `-` in 130 files. Exception: `lunar_lib-core` has `id = lunar-client` (the product id) |
| `ichorStage` | string | 131/131 | Load stage. Every manifest in this harvest says `PRE_INIT` |
| `genesis` | bool | 131/131 | Always `true` - marks a genesis (boot-time) module |
| `versions` | string[] | 131/131 | Supported Minecraft-version matrix (see §6) |
| `mixins` | object[] | 131/131 | Mixin config entries; empty in 62 files |
| `entrypoint` | object | 7/131 | `{ class, versions? }` - bootstrap class for that version range |

`[LOCAL]` A mixin entry is `{ platform, runtime, versions: { min, max }, config }`:
`platform` = `all` (102), `fabric` (25), `neoforge` (6), `optifine` (5), `forge` (4);
`runtime` = `MIXIN` (141), `META_MIXIN` (1, `lunar_lib-core`); 142 entries with 142 distinct
config names, all `mixins.<module>_<legacy|modern>[_<platform or third-party>].json`.
The mixin config files themselves were not harvested.

`[INFERRED]` A manifest declares identity, load stage, version support, bootstrap class
(rarely) and which mixin configs activate on which platform. It does **not** declare
dependencies, class lists, config keys or feature flags - there is no `depends`, `classes`
or `config` key anywhere.

## 2. Inventory - one row per manifest

Counts are `[LOCAL]`; purpose is `[INFERRED]` from the module name (and mixin config names
where noted). "M" = mixin entries, "EP" = has an `entrypoint`. Every row has the §1 schema.

### 2.1 `lunar_lib-*` - libraries (50)

| Manifest | M | EP | Purpose |
|---|---|---|---|
| lunar_lib-api | 0 | EP | Public library API surface |
| lunar_lib-assets | 0 | | Asset resolution |
| lunar_lib-audio | 2 | | Audio backend (legacy + modern configs) |
| lunar_lib-block-outline | 0 | | Block outline rendering |
| lunar_lib-bridge-impl | 8 | EP | Cross-loader bridge; legacy/forge/neoforge/fabric plus iris, sodium, vulkanmod |
| lunar_lib-core | 4 | | Core library, `id = lunar-client`; legacy, modern and meta-mixin configs |
| lunar_lib-cursor | 0 | | Mouse cursor handling |
| lunar_lib-dep-adventure | 0 | | Kyori Adventure dependency |
| lunar_lib-dep-lwjgl-opus | 0 | | LWJGL Opus native dependency |
| lunar_lib-dep-protobuf | 0 | | Protobuf runtime |
| lunar_lib-dep-protos-apollo | 0 | | Apollo protobuf schema bundle |
| lunar_lib-dep-protos-authenticator | 0 | | Auth protobuf schema bundle |
| lunar_lib-dep-protos-common | 0 | | Shared protobuf schema bundle |
| lunar_lib-dep-protos-gameipc | 0 | | Game-IPC protobuf schema bundle |
| lunar_lib-dep-protos-websocket | 0 | | WebSocket protobuf schema bundle |
| lunar_lib-entity-icons | 0 | | Entity icon registry |
| lunar_lib-events | 0 | | Event bus library |
| lunar_lib-events-debug | 0 | | Event bus debugging |
| lunar_lib-feature-flags | 0 | | Remote feature flags |
| lunar_lib-features | 2 | | Feature registry and lifecycle |
| lunar_lib-features-debug | 0 | | Feature registry debugging |
| lunar_lib-hud | 1 | | HUD framework (modern mixin only) |
| lunar_lib-hud-debug | 0 | | HUD debugging |
| lunar_lib-image | 0 | | Image loading |
| lunar_lib-json | 0 | | JSON model/utilities |
| lunar_lib-launch | 2 | | Launch/bootstrap (legacy + modern) |
| lunar_lib-listeners | 0 | | Event listener registry |
| lunar_lib-listeners-debug | 0 | | Listener debugging |
| lunar_lib-listeners-shared | 1 | | Shared listeners (legacy mixin only) |
| lunar_lib-lwjgl-actually3 | 0 | | LWJGL 3 bridge |
| lunar_lib-managers | 0 | | Manager/service registry |
| lunar_lib-media | 0 | | Media playback |
| lunar_lib-ogg | 0 | | OGG decoding |
| lunar_lib-options-debug | 0 | | Options debugging |
| lunar_lib-perspective | 0 | | Camera perspective |
| lunar_lib-raycast | 0 | | Raycasting |
| lunar_lib-render | 4 | | Render library; modern, legacy, sodium, iris configs |
| lunar_lib-report | 2 | | Crash/issue reporting |
| lunar_lib-runtime | 0 | | Runtime/environment info |
| lunar_lib-server-resolver | 2 | | Server address resolution |
| lunar_lib-settings | 0 | | Settings model |
| lunar_lib-settings-conversion | 2 | | Settings migration/conversion |
| lunar_lib-shaders | 2 | | Shader pipeline |
| lunar_lib-startup | 1 | | Startup orchestration (modern only, 37 versions) |
| lunar_lib-time | 0 | | Time utilities |
| lunar_lib-traits | 0 | | Trait system |
| lunar_lib-translation | 2 | | i18n |
| lunar_lib-ui | 2 | | UI toolkit |
| lunar_lib-wasapi | 0 | | Windows WASAPI audio |
| lunar_lib-webosr | 2 | EP | Web overlay / OSR UI |

### 2.2 `lunar_feature-*` - features (58)

| Manifest | M | EP | Purpose |
|---|---|---|---|
| lunar_feature-analytics | 2 | | Usage analytics |
| lunar_feature-analytics-debug | 1 | | Analytics debugging |
| lunar_feature-apollo | 4 | | Apollo server integration (legacy/optifine/modern/neoforge) |
| lunar_feature-apollo-debug | 0 | | Apollo debugging |
| lunar_feature-apollo-inventory | 0 | | Apollo inventory module |
| lunar_feature-apollo-server-rule | 2 | | Apollo per-server rules |
| lunar_feature-bakesium | 3 | | Model baking; moreculling + sodium configs, 37 versions |
| lunar_feature-bakesium-debug | 0 | | Bakesium debugging, 37 versions |
| lunar_feature-border | 0 | | World border feature |
| lunar_feature-conversations | 0 | | Chat conversations |
| lunar_feature-cosmetic-preview | 3 | | Cosmetic preview (legacy/forge/modern) |
| lunar_feature-cosmetics | 3 | | Cosmetics system (legacy/optifine/modern) |
| lunar_feature-cosmetics-debug | 0 | | Cosmetics debugging |
| lunar_feature-creator-tools | 0 | | Creator tooling |
| lunar_feature-dynamic-fps | 2 | | Dynamic FPS limiting |
| lunar_feature-emotes | 2 | | Emotes |
| lunar_feature-emoticons | 0 | | Chat emoticons |
| lunar_feature-entity-data | 2 | | Entity data tracking |
| lunar_feature-favorite-color | 0 | | Favourite colour setting |
| lunar_feature-friends | 0 | | Friends list |
| lunar_feature-gl-batching | 1 | | GL batching optimisation, 37 versions |
| lunar_feature-gui | 0 | | GUI framework feature |
| lunar_feature-hologram | 0 | | Hologram rendering |
| lunar_feature-hostedworld | 2 | | Hosted worlds |
| lunar_feature-hud-caching | 3 | | HUD render caching (legacy/forge/modern) |
| lunar_feature-hud-editor | 0 | | HUD editor |
| lunar_feature-hypixel | 2 | | Hypixel integration |
| lunar_feature-ipc | 1 | EP | Inter-process communication |
| lunar_feature-live-experience | 0 | | Live events |
| lunar_feature-locker | 0 | EP | Cosmetics locker UI |
| lunar_feature-lunar-plus | 0 | | Lunar+ subscription |
| lunar_feature-main-menu | 4 | EP | Main menu; modern entrypoint only |
| lunar_feature-metadata | 0 | | Client metadata |
| lunar_feature-migrator | 0 | | Settings/profile migration |
| lunar_feature-mods-menu | 0 | | Mods menu |
| lunar_feature-nameplate | 1 | | Nameplate rendering (legacy mixin) |
| lunar_feature-optimizations | 4 | | Performance tweaks (legacy/optifine/modern/sodium) |
| lunar_feature-options | 4 | | Options definitions (legacy/modern/sodium/iris) |
| lunar_feature-packpreviews | 2 | | Resource-pack previews |
| lunar_feature-payment-checkout | 0 | | Store checkout |
| lunar_feature-profanity | 0 | | Profanity filter |
| lunar_feature-profile | 0 | | User profile |
| lunar_feature-promotion | 0 | | Promotions |
| lunar_feature-render | 1 | | Render feature (modern mixin only) |
| lunar_feature-safety | 2 | | Safety features |
| lunar_feature-server-command-config | 1 | | Per-server command config |
| lunar_feature-server-discovery | 0 | | Server discovery |
| lunar_feature-server-ping | 0 | | Server ping |
| lunar_feature-server-reconnect | 2 | | Auto-reconnect |
| lunar_feature-servers | 4 | EP | Server list/menu; fabric + neoforge configs |
| lunar_feature-server-transfer | 0 | | Server transfer |
| lunar_feature-settings-ui | 2 | | Settings screens |
| lunar_feature-special-events | 0 | | Event framework |
| lunar_feature-special-events-anniversary | 0 | | Anniversary event |
| lunar_feature-special-events-april-fools | 0 | | April Fools event |
| lunar_feature-stats | 2 | | Player stats |
| lunar_feature-streamer-mode | 0 | | Streamer/privacy mode |
| lunar_feature-team | 0 | | Team list |

### 2.3 `lunar_event-*` - event surface (15)

| Manifest | M | EP | Purpose |
|---|---|---|---|
| lunar_event-assetserver-connection | 0 | | Asset-server connection events |
| lunar_event-chat | 2 | | Chat events |
| lunar_event-entity | 3 | | Entity events; includes a lithium config |
| lunar_event-gui | 2 | | GUI/screen events |
| lunar_event-hud | 1 | | HUD render events (modern mixin only) |
| lunar_event-input | 2 | | Input events |
| lunar_event-internal | 0 | | Internal event types |
| lunar_event-item | 2 | | Item events |
| lunar_event-language-update | 0 | | Language reload events |
| lunar_event-player | 2 | | Player events |
| lunar_event-render | 5 | | Render events; neoforge, sodium, iris configs |
| lunar_event-resourcepack | 2 | | Resource-pack events |
| lunar_event-server | 2 | | Server/connection events |
| lunar_event-sound | 2 | | Sound events |
| lunar_event-world | 2 | | World events |

### 2.4 `lunar_ext-*` - third-party compatibility (8)

| Manifest | M | EP | Purpose |
|---|---|---|---|
| lunar_ext-api | 0 | | Extension/API surface |
| lunar_ext-compat | 7 | | Third-party compat; neoforge, lithium, wynntils, entitytexturefeatures, entity_model_features, sodium, iris (37 versions) |
| lunar_ext-fancymenu | 0 | | FancyMenu compat |
| lunar_ext-forge | 1 | | Legacy Forge compat (only 1.7/1.8/1.12) |
| lunar_ext-modmenu | 1 | | ModMenu compat (fabric) |
| lunar_ext-noxesium | 1 | | Noxesium compat (fabric) |
| lunar_ext-optifine | 2 | | OptiFine compat (legacy + modern) |
| lunar_ext-replay | 2 | | Replay Mod compat |

## 3. Dependency graph

`[LOCAL]` No manifest declares a dependency: no `depends`/`requires` key, no module
references another by name. `[INFERRED]` The graph comes from three weaker signals:
family prefix, subsystem word in the name, and mixin configs targeting the same third
parties.

Layer rule `[INFERRED]` - from the naming, not from any field:

| Layer | Family | Direction |
|---|---|---|
| 1 | `lunar_event-*` | Lowest - event/API surface everything subscribes to |
| 2 | `lunar_lib-*` | Libraries over events, including `dep-*` leaves |
| 3 | `lunar_feature-*` | Features over libraries |
| 4 | `lunar_ext-*` | Compatibility edge, per third-party mod |

Subsystem edges `[INFERRED]` from shared names and shared mixin targets:

| Feature | Needs (lib) | Evidence |
|---|---|---|
| lunar_feature-hud-editor | lunar_lib-hud, lunar_lib-ui, lunar_lib-settings, lunar_lib-features | editor is UI over the HUD framework |
| lunar_feature-hud-caching | lunar_lib-hud, lunar_event-hud | same subsystem, render path |
| lunar_feature-mods-menu | lunar_lib-features, lunar_lib-settings, lunar_lib-ui | menu over the feature/option registry |
| lunar_feature-settings-ui | lunar_lib-settings, lunar_lib-ui | settings screens |
| lunar_feature-render | lunar_lib-render, lunar_event-render | same subsystem |
| lunar_feature-optimizations | lunar_lib-render, lunar_ext-compat | both carry sodium configs |
| lunar_feature-options | lunar_lib-settings, lunar_ext-compat | sodium + iris configs |
| lunar_feature-server-discovery | lunar_lib-server-resolver, lunar_feature-servers | resolver is the address layer under the server UI |
| lunar_feature-team | lunar_feature-servers, lunar_event-player | team data arrives with server/player state |
| lunar_feature-apollo | lunar_lib-dep-protos-apollo, lunar_event-server | proto bundle + server channel |
| lunar_feature-ipc | lunar_lib-dep-protos-gameipc | shared IPC proto bundle |
| lunar_lib-bridge-impl | lunar_lib-core, lunar_lib-render | iris/sodium/vulkanmod configs mirror lib-render's |

`[INFERRED]` `lunar_lib-core` (`id = lunar-client`) is the root: only module with the product
id, only `META_MIXIN` runtime, only fabric-specific base config on top of legacy and modern.

## 4. Manifests directly relevant to our build

Facts `[LOCAL]`; architecture notes `[INFERRED]`.

| Manifest | M | Entrypoint | What it tells us |
|---|---|---|---|
| lunar_lib-hud | 1 (modern) | no | HUD framework is a *library*, not a feature. It does **not** name HUD element classes - no manifest does. Its only mixin is the modern config |
| lunar_feature-hud-editor | 0 | no | Editor is a pure feature with zero mixins: built on the HUD library + UI toolkit, no patching of its own |
| lunar_feature-hud-caching | 3 (legacy, legacy-forge, modern) | no | Caching is a *feature* layered on the HUD lib, patched per era and per platform |
| lunar_event-hud | 1 (modern) | no | HUD hooks are their own event module, separate from the HUD lib |
| lunar_feature-mods-menu | 0 | no | Mod menu is pure UI over `lunar_lib-features` + `lunar_lib-settings`; no mixins |
| lunar_feature-render | 1 (modern) | no | Render feature is thin; heavy patching is in `lunar_lib-render` (4 configs incl. sodium/iris) and `lunar_event-render` (5) |
| lunar_feature-team | 0 | no | Team list is a feature with no mixins and no entrypoint |
| lunar_feature-server-discovery | 0 | no | Discovery is UI/state only; address handling sits in `lunar_lib-server-resolver` (2 mixins) |
| lunar_feature-optimizations | 4 (legacy, legacy-optifine, modern, sodium) | no | One optimisation feature fans out into per-platform, per-optimiser configs |
| lunar_feature-settings-ui | 2 (legacy, modern) | no | Settings UI patches the game per era; the model lives in `lunar_lib-settings` |

The HUD subsystem is split four ways: `lunar_lib-hud` (framework), `lunar_feature-hud-editor`
(interaction), `lunar_feature-hud-caching` (performance), `lunar_event-hud` (hooks).

## 5. What we should mirror

`[INFERRED]` Mapped to our split - Rust agent (`crates/ojbs-agent`), Java 8 helper
(`java/ojbs-helper`), external overlay (`crates/ojbs-hud`), shared config
(`crates/ojbs-core`). Max 10:

1. One manifest per module with a stable `id` and a version support matrix - not one monolith, so a module can be dropped per Minecraft version.
2. A stage field (`ichorStage`) as an explicit load-order contract; all 131 are `PRE_INIT`, but the field makes ordering data instead of convention.
3. Family prefixes as a dependency-direction rule (events → libs → features → ext) - the only dependency documentation Lunar ships, and it is legible.
4. Platform-scoped mixin configs selected per platform (fabric/forge/neoforge/optifine) instead of runtime `if`s in one config.
5. Legacy-vs-modern split keyed on version ranges: two configs per subsystem, one per era.
6. `-debug` as separate modules (12 of them) rather than flags inside the main module.
7. Third-party/native deps as their own `lunar_lib-dep-*` modules (protobuf, protos per service, LWJGL Opus, Adventure) so packaging is isolated from code.
8. `entrypoint` only where a module needs a bootstrap class - 7 of 131; everything else loads by name.
9. Compat isolated in `lunar_ext-*`, one config per third-party mod (sodium, iris, lithium, wynntils, noxesium, modmenu, optifine, forge, replay, fancymenu).
10. The four-way HUD split (lib framework / editor / caching / event hooks) as the template for ours: keep `ojbs-hud` as the framework, treat editor, caching and hooks as separate units.

## 6. Version and format fields

`[LOCAL]`
- No `formatVersion` or schema-version field exists. Identity is `name`, `id`, `genesis`; compatibility is `versions` only.
- `versions` is a support matrix, not a dependency. 126 manifests list the full 40-value vocabulary in fixed order: `v1_7, v1_8, v1_12, v1_16_1, v1_16_5, v1_17_0, v1_17_1, v1_18_1, v1_18_2, v1_19_pre, v1_19_0, v1_19_2, v1_19_3, v1_19_4, v1_20_0 ... v1_21_11, v26_1 ... v26_4_1`. `v1_19_pre` is an era marker; `v26_*` are 2026 year-based names.
- 5 manifests list only the 37 modern values (start `v1_16_1`): `lunar_ext-compat`, `lunar_feature-bakesium`, `lunar_feature-bakesium-debug`, `lunar_feature-gl-batching`, `lunar_lib-startup`.
- 1 lists only the 3 legacy values: `lunar_ext-forge` (`v1_7, v1_8, v1_12`).
- Mixin `versions` `{min, max}` always fall inside the manifest's own list: legacy `v1_7..v1_12`, modern `v1_16_1..v26_4_1`.
- `id` is derived from `name` in every file except `lunar_lib-core` (`id = lunar-client`); one id per file, no duplicates across the 131.
- `[INFERRED]` Versioning is per-module and hand-maintained; nothing links a module version to a client release. The era split lives in the mixin config name, not in a field.

## 7. Cross-check against research 21 (mod/HUD framework RE)

`[LOCAL]` Genesis manifests name classes only in `entrypoint` (7 total); research 21 names
runtime internals. The overlap is conceptual, not nominal:

| Topic | research/21 | genesis manifests |
|---|---|---|
| HUD element interface/base/anchor | `qmxysybkamgmac`, `fffhzjqphggrtu`, `pvwphlfjzuztll` | Not named; `lunar_lib-hud` only references `mixins.lunar_lib-hud_modern.json` |
| HUD module contract / registry | `qcrqzatktkaicr`, `rigkhzgayypqgv`, `vcpaphjctnfutn` | Not named |
| HUD editor screen | `ifirnvugklvfem` | `lunar_feature-hud-editor` module exists, class not named |
| Event bus / dispatcher | `hwmodfqoconedd`, `idxrkmcjacbvqj`, `gvugfbbtcqsmqh` | `lunar_lib-events`, `lunar_event-*` modules; classes not named |
| Option model | `gzexorphvgcbmi`, `kipwevwasurnyo`, `gooqiacbyqpsrm` | `lunar_lib-settings`, `lunar_feature-options`; classes not named |
| Module base / lifecycle | `rryjgwqvmdohei`, `wlqmpowqqreyyo` | `lunar_lib-features`, `lunar_lib-feature-flags`; classes not named |
| Entrypoints | not in 21's class map | `lunar_lib-api` → `com.moonsworth.lunar.client.util.eeexrfuapgcogo`; `lunar_lib-webosr` → `...ui.osr.hqemznhtnlgrbb`; `lunar_feature-locker` → `...ui.osr.vvalhkxczivprj`; `lunar_feature-main-menu` → `com.moonsworth.lunar.mainmenu.modern.khqcwuhynskjgj`; `lunar_feature-servers` → `...vlspwwxersubbc.lvhvfmaoaeohnc`; `lunar_feature-ipc` → `...mmzxglvlbobojy.uwsejobrrmwyhx`; `lunar_lib-bridge-impl` → `...dqzijtbjmcqnnv...uksmemoojfwhrg` |

`[INFERRED]` The documents are complementary: 21 describes *inside* a module (class
contracts, lifecycle, persistence), 24 describes *between* modules (boundaries, platforms,
support matrix). Neither names the other's evidence.

## 8. Gaps

- Mixin config files (`mixins.*.json`) were not harvested, so per-module mixin classes are unknown from this source - the next thread if module internals are needed.
- No dependency field exists to confirm the §3 edges; they are name-based. Confirmation needs the loader's module-resolution code.
- `ichorStage` has only one observed value (`PRE_INIT`); other stages are implied by the field but not seen here.
