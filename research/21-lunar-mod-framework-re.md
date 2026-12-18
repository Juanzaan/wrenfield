# 21 - Lunar mod/HUD framework reverse engineering (1.8.9)

Read-only research. Sources: `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (70.8 MB,
extracted to `%TEMP%`), the live settings tree `%USERPROFILE%\.lunarclient\settings\game\`,
and our own `crates/ojbs-core/src/{modules.rs,config.rs}`, `crates/ojbs-hud/src/hud.rs`.
No code in this repo was modified.
Lunar's own classes are obfuscated into random package names. Every claim cites the
real class + method; `[LOCAL]` = read from this machine, `[INFERRED]` = deduced from
surrounding bytecode or usage, not directly observed.

Notation: obfuscated names are written as-is and given a role label, e.g.
`rryjgwqvmdohei` = module base.

---

## 1. Class map

All in `com.moonsworth.lunar.client...` unless stated. `[LOCAL]`

| Obf name | Role | Evidence |
|---|---|---|
| `szqtukmelnhzeu.rryjgwqvmdohei` | **Module base** (abstract). Extends nothing; implements `wlqmpowqqreyyo` (module contract), `iqhqbbhellicit` (event owner), `jxiwshadsbitmp`. Owns `enabled`, options, version/coreVersion, per-module event dispatcher, child registry, file path. | `javap -p`; decompiled `rryjgwqvmdohei#mgqoxmzdjoptoj`, `#updateEnabled`, `#file` |
| `szqtukmelnhzeu.wlqmpowqqreyyo` | Module interface: `getId`, `updateEnabled`, `attach`/`detach`, `eabkrsiqksurjn` (service lookup). | referenced from base signature |
| `szqtukmelnhzeu.qcrqzatktkaicr` | **HUD module contract**. `wrsxkgbiqrrgwi()` returns the module's `HudElement`; `unlock()`; default `vifxmcllpsxgjc`/`vizbnxvavwzxrt`/`fsiwzyrlnkzght`. | decompiled `qcrqzatktkaicr` |
| `szqtukmelnhzeu.bxnpicdzzudabz.qmxysybkamgmac` | **HUD element interface**: `getX/Y/Width/Height`, `getScale/setScale`, anchor getters `cngmvnllfmtzcu` (default) / `tktkqfgxohleyn` (current), `gklkqowfpqcnfb` (set anchor), `uaqqgstepjuqz` (properties JSON), `medjksdegoufvr` (render), `jklzfigwwdloko` (recompute from mouse rect). | decompiled interface |
| `szqtukmelnhzeu.bxnpicdzzudabz.fffhzjqphggrtu` | **HUD element base** (abstract, implements the above). Holds anchor enum + `x,y,width,height`, a `scale` float option (default 1.0) and a `roundedCorners` bool. | decompiled `fffhzjqphggrtu` |
| `szqtukmelnhzeu.bxnpicdzzudabz.pvwphlfjzuztll` | **Anchor enum**, 10 values + geometry helpers. | decompiled; §3 |
| `szqtukmelnhzeu.rigkhzgayypqgv` | **Module registry / child list** per module. Loads and saves every child under its id inside one JsonObject; `priority() = 1500`. | decompiled `rigkhzgayypqgv#load`, `#djjzrttvgwvcss`, `#priority` |
| `szqtukmelnhzeu.vcpaphjctnfutn` | **Service registry** (static): `lkslfrrzcsmmci` = HUD element registry, `rkbyfcrbylobpv` = module parent registry, `onrdfgeoeluain` = enable gate, `liacxikqtzqtvh` = enabled option, `npwutgyxzuumlv` = server-integration gate, `dwzn...` etc. | decompiled |
| `szqtukmelnhzeu.idxrkmcjacbvqj` | **Per-module event dispatcher**: handler map `Class -> List<nthdntorlssfjf>`, attach/detach lists, late-init list. | decompiled |
| `bxsnzbdupcdlde.hwmodfqoconedd` | Global event bus (`gkgzhuditrodes` register, `ctzopoxwndfgsb` unregister). | called from dispatcher |
| `bxsnzbdupcdlde.gvugfbbtcqsmqh` | Empty marker base for every event type. | decompiled (empty class) |
| `...ivkaurthiagujx.nmqvdnitcdvjmw.kxjubzidqipprk` | **2D screen render event** base: `GuiGraphics` (`xtdubqtyfagkfe`), `Screen`, partial tick, boolean. | javap fields/ctor |
| `...nmqvdnitcdvjmw.getssrglmerver` | Subclass carrying the mouse `jwrfjzbrxnwvrj`; used by `fffhzjqphggrtu` static hook. | constructor signature |
| `...bmhjjtqifzftvw.*` | **3D world render events**: e.g. `babepyzrosovsh` (entity + `MatrixStack` `vdilnazcsymfgo`), `dwdzewfzezsegi` (block entity/level). | javap field list |
| `muykmylajrcgzz.gzexorphvgcbmi<T>` | **Option interface**: id, default, get/update, `load`/`djjzrttvgwvcss`, `getValueAsString`, `isHidden`, children, `isDefault`, `reset`. | decompiled |
| `muykmylajrcgzz.kipwevwasurnyo` | **Option factory** (`fgksbokshwfjpk`, `dsjlagujppzzwv`, `rayqfkjsqwteem`, `hqsbgouzcowalf`, ...). | javap |
| `muykmylajrcgzz.sbhndbamtnwekk.gooqiacbyqpsrm` | Option metadata for menus; `provide()` emits `{id,value,default,isDefault,description?,children,badges?,name}`. | decompiled |
| `muykmylajrcgzz.xbypqowvbvnpmq` (`extends acjtghpbeqrpuh`) | Boolean option. | javap |
| `muykmylajrcgzz.rghasejmfutemn` (`extends cvxzwmhgrlnypq<fajrokncsieayj>`) | **Keybind option**; holds global `Set<rghasejmfutemn>`. | javap |
| `muykmylajrcgzz.fajrokncsieayj` | Key value: key + ctrl/shift/alt flags + `Codec`. | javap |
| `muykmylajrcgzz.zfbtsccfreahhv` | String option bound to a keybind + index (multi-bound action). | javap |
| `muykmylajrcgzz.{tywpacxvzklnav, mptyhmccliabmt, yfatypbqllqzre, xhplxvmxynmqhn, ranlfwcvghxttd}` | Colour (ARGB), enum dropdown, bounded number slider, text input, multi-select list. | `kipwevwasurnyo` factory |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.ifirnvugklvfem` | **HUD editor screen**: list of draggable elements, selection, drag, snap, render. | decompiled |
| `...hblryuzrcuopez.hrcmlocdngdbol.caelilrkygjgvv` | One draggable HUD entry (`id`, x/y, width/height, anchor setter). | editor field types |
| `szqtukmelnhzeu.fxusgpcgbaixqy` | **panelIndex holder** per mod (`pvuffyrkqffubb` + `nlsjhkzigxdwde`): loads/saves `panelIndex`. | decompiled |
| `fezrnkshcocqyz.ptqluowbnpxkso.witpntmnmvjldu.prabrtxcglnrif` | **controls.json** settings page (keybind categories). | decompiled ctor + `dpebzdzpjxjraz` |
| `fezrnkshcocqyz.ptqluowbnpxkso.ymcojylhbgyccw` | mods.json aggregate file. | constant-pool hit `mods.json` |
| `kflpdlsnedgziu.wqplyigusdcloy` | **Profile manager**: reads/writes `profile_manager.json`. | decompiled, `save`/`load` |
| `kflpdlsnedgziu.*.wfogtbicsdcfjj` | Profile record (`name`, `default`, `active`, `iconName`, `server`). | fields from `wqplyigusdcloy#save` |
| `com.lunarclient.apollo.configurable.v1.ConfigurableSettings` | **Apollo server override** proto: oneof `target {lunar_client_mod | apollo_module}`, `enable`, `properties map<string, Value>`. | javap |
| `com.lunarclient.apollo.module.modsettings.ModSettingModuleImpl` | Applies overrides: `updateOptions(ApolloPlayer, Map<String,Value>, boolean)`. | decompiled |

---

## 2. Lifecycle

`[LOCAL]` evidence: `rryjgwqvmdohei` (all methods named below), `idxrkmcjacbvqj`, `fxtouiynnapyit`.

**Construction.** `rryjgwqvmdohei(boolean defaultEnabled)` calls `gvfqfcgiyhsnnj`,
which registers the mod's enabled option into the service registry
(`vcpaphjctnfutn.liacxikqtzqtvh`, via `kdwscsvtdwvidp.moceibrfsefjbp(defaultEnabled)`)
plus the enable gate, server-integration option, mod-settings registration and icon
(`xkqodahdbviouu`). Enabled state is an **option**, not a plain field.

**Init.** `mgqoxmzdjoptoj()`: sets state `INITIALIZED`; registers a `tnzduybazfuqkl`
server-integration wrapper if Apollo demands it; reads the option set
(`buokdfdkoggvqd`) and registers children from `euxpekwccsnxxy()` into the registry parent
(`rigkhzgayypqgv#owqzwlrdqizoqn`), state `CHILDREN_INITIALIZED`; calls
`crpfbfrubuiwoh#khynwwslwrnsnk(this)`; for every option attaches a change listener
(`pypxhcyhnmsifl`), and for keybind options (`effhmjhagounra`) wires
`ujzklwccxulflj(press)` / `tozkfjhefnsyfl(release)`. State `OPTIONS_INITIALIZED`.

**Enable / disable.** `updateEnabled()` recomputes the *effective* state in
`biyhegalkxkgxk()`: parent group enabled -> server-integration gate -> server allow-list ->
optimization gate -> **explicit option override** (`eifocywhylrcuy#qyncmdfmofvrxx`, if
present it wins) -> `edzwbkcszmvsio()` (enabled option). On change it pushes the state into
the event dispatcher (`idxrkmcjacbvqj#rjbljspdetwrew`) and recurses into every child.

The dispatcher `attach`/`detach` (`uubbynyqnqhkpp` / `zhvgqaonvhkyxo`) registers or
unregisters every handler on the global bus, runs attach/detach runnables, and runs
one-shot late-init callbacks on first enable. `onEnable`/`onDisable` runnables were
registered in the constructor (`xpvfzptqenoknx`, `czkagalfuwibuo`).

**Per-tick / render.** Modules subscribe with `handle(EventType.class, consumer)`; default
priority **100** (`idxrkmcjacbvqj#handle` -> `nkfxahdhmiupgy(var1,var2,100)`). 2D render
has a pre/post boolean (`kxjubzidqipprk`, post = `getssrglmerver`); world-render events in
the same package carry the `MatrixStack` + entity/renderer, so 3D and 2D are distinct event
types on one bus. `[INFERRED]` ordering: priority ascending, then registration order.

**HUD registration.** A HUD module implements `qcrqzatktkaicr` and in its constructor does
`this.fluqhzhskdcayg(vcpaphjctnfutn.lkslfrrzcsmmci, this.wrsxkgbiqrrgwi())` - i.e. it
publishes its `HudElement` into the global HUD element registry. `[LOCAL]`
(`fxtouiynnapyit` ctor; `fffhzjqphggrtu#rpxdrddcafnprl` iterates that registry).

**Persistence lifecycle.** `vbatuscqutwfig(JsonObject)` loads from file: reset flags,
state `LOADING_CONFIG`, `drohcsgnsezecp(json)` (reads `version`/`coreVersion`, migrates
via `slibzgqdetljpd#hemirtpjontkti`, calls `load`, sets `LOADED_CONFIG`, auto-enables when
the migration demanded it). No file -> defaults are serialized to a fresh JsonObject and
loaded the same way. Saving is `tquqiuobeuedkt(json)`: write versions when > 0, migration
hooks, then `djjzrttvgwvcss` of every option/child.

---

## 3. HUD positioning model

`[LOCAL]` `pvwphlfjzuztll`, `fffhzjqphggrtu`, `fxusgpcgbaixqy`, `ifirnvugklvfem`.

**Anchor enum (10 values, persisted by lower-camel id):**

`topLeft, topCenter, topRight, middleLeft, middleCenter, middleRight, bottomLeft,
bottomCenterLeft, bottomCenterRight, bottomRight` (`pvwphlfjzuztll#id`).

Each anchor carries a horizontal and a vertical alignment. The two bottom-centre anchors
face inward: `BOTTOM_CENTER_L` horizontal = RIGHT, `BOTTOM_CENTER_R` horizontal = LEFT.

**Constants.** `PAD = 2.0f` screen-edge padding; `BOTTOM_CENTER_REACH = 30.0f` gap either
side of the hotbar centre.

**Origin maths** (`anchorOriginX/Y(anchor, screenW, elementW)`), exact:

```
x: LEFT -> 2 | CENTER -> W/2 - w/2 | RIGHT -> W - w - 2
   BOTTOM_CENTER_L -> W/2 - w + 30 | BOTTOM_CENTER_R -> W/2 - 30
y: TOP -> 2 | MIDDLE -> H/2 - h/2 | BOTTOM -> H - h - 2
```

**Element offsets.** `fffhzjqphggrtu#ojndarfwxeirsw`:
`anchorOriginX(anchor, screenW/scale, width) + x/scale` - `x,y` are offsets applied
*after* the origin, in unscaled GUI units. `getScale()` = scale option / general GUI
scale, or `1/guiScale` when `useMinecraftGUIScale` (`#getScale`).
`jklzfigwwdloko(mouseRect)` recomputes cached screen x/y, floored when integer snapping
is on, else rounded to the GUI pixel (`#aeaskhmmgwjkjv`).

**Scale pivot.** `scalePivotX/Y(anchor, origin, extent, scale)` = `origin - edgeRate*scale`,
with `edgeRate` = 2 for left/top, `-extent/2` for centre, `-extent-2` for right/bottom,
`30-extent` / `-30` for the bottom-centre pair. This keeps the element pinned to its
anchor edge while scaling.

**panelIndex.** Stored per mod in `fxusgpcgbaixqy`: one int; `load` reads `panelIndex`
(missing = 0), save writes it **only when non-zero** (0 = unset). It orders the elements
stacked in one panel. Real values here: FPS=1, ZOOM=5, HYPIXEL_BEDWARS=7, ARMORSTATUS=10,
KEYSTROKES=11, COORDINATES=12, CROSSHAIR=14, POTION_EFFECTS=15, CHAT=26, AUTO_TEXT=57,
FREELOOK=62, F3_DISPLAY=89.

**Editor write-back.** `ifirnvugklvfem#vxacinkdevuzta(dx,dy)`: for each selected
`caelilrkygjgvv`, `set(x + dx, y + dy)` (`hgrtiwarnkkdff`), clamped by `#tzotrcnkzlbgzo`
so the element stays on screen with 2 px padding; then re-sorts by panelIndex
(`klerfwlvbtglqg#yqdeclsdmjulck(id)`). Anchor changes go through
`qmxysybkamgmac#gklkqowfpqcnfb`.

**Resolution / GUI scale.** All maths happens in scaled GUI coordinates; the element
divides its offsets by its own scale, and the renderer multiplies by scale when drawing
(`fffhzjqphggrtu#weuzcolpbkacmn`). Screen size comes from the mouse rect
(`jwrfjzbrxnwvrj`), so it is always the current scaled viewport.

**Serialization per element** (`fffhzjqphggrtu#djjzrttvgwvcss`): writes `x` only if it
differs from the default, `y` only if it differs, and `position` only if either moved or
the anchor changed. `load` restores `position` (unknown id falls back to default) then
`x`/`y` (missing = default). The mod-menu "properties" view
(`#uaqqgstepjuqz`) instead emits `x*2`, `y*2`, `scale`, `position`.

---

## 4. Options binding

`[LOCAL]` `gzexorphvgcbmi`, `acjtghpbeqrpuh`, `gooqiacbyqpsrm`, `rryjgwqvmdohei`,
`ModSettingModuleImpl`.

- Every option is a typed object with a string id, a default, a current value and a
  `Codec` for JSON. Interface surface: `getId`, `getDefaultValue`, `get`,
  `bwgzsifuvogigt` (raw value), `update(T)` / `update(T, boolean)`, `load(JsonObject)`,
  `djjzrttvgwvcss(JsonObject)`, `getValueAsString`, `isHidden`, `isDefault`, `reset`.
- `update` fires registered consumers; `pypxhcyhnmsifl(consumer)` registers without
  firing, `ekphxddupqrpzt` registers and fires immediately.
- **Defaults / min / max** are per option instance, not global: HUD `scale` default 1.0;
  sliders are bounded by their `ogqnhegipzlehw#apqouhgmekmbzw(min,max)` call (seen
  `enterAnimationDuration` 0.0..1.0, default 0.25).
- **JSON**: options nest inside the mod's json keyed by option id, e.g.
  `"options": {"scale": 1.05, "textShadow": false, "background": false}`; keybinds nest one
  level deeper: `"1hotkey": {"value": "/f rally", "1hotkey": {"value": "KEY_MOUSE5"}}`.
  Enums serialize by id string, colours as ARGB ints.
- **Mod menu** reads via `gooqiacbyqpsrm#provide` per option:
  `{id, value, default, isDefault, description?, children:[...], badges?, name}`;
  writes by calling the option's `update`, which persists through the module listener.
- **Apollo override**: the server sends `OverrideConfigurableSettingsMessage` carrying
  `ConfigurableSettings` (`oneof target {lunar_client_mod, apollo_module}`, `enable`,
  `properties`). `ModSettingModuleImpl#updateOptions` looks each property key up in the
  option registry (`StatusOptionsImpl#getRegistry`), unwraps the protobuf `Value` to the
  option's type token (`NetworkOptions#unwrapValue`), sets it, and posts
  `ApolloUpdateModOptionEvent` when the notify flag is set. Server values therefore sit
  *above* local defaults but are still ordinary option values - they persist into the
  profile json like anything else.

---

## 5. Keybind system

`[LOCAL]` `rghasejmfutemn`, `fajrokncsieayj`, `zfbtsccfreahhv`, `prabrtxcglnrif`,
`rryjgwqvmdohei#pabvwscpgdvnli`.

- **Representation**: keybind option value = `fajrokncsieayj` = key (`qpfgpgrqdtskzu`,
  Minecraft `KeyBinding` name) + ctrl/shift/alt booleans, with its own `Codec`.
  Persisted as the Minecraft key name, e.g. `KEY_LMENU`, `KEY_V`, `KEY_MOUSE5`,
  `KEY_NONE` (empty).
- **Conflict handling**: one static `Set<rghasejmfutemn>` holds every live keybind option;
  `isUnique()` / `zorqjutgeeympm(Set<pressedKeys>)` decide whether a new binding may take
  a key already in use. Press/release consumers are attached per option, not polled.
- **Categories**: keybinds are grouped by category pages in controls.json -
  `"emoteKeys"` (10 slots), `"sprayKeys"` (11 slots + one dropdown) -
  `prabrtxcglnrif#dpebzdzpjxjraz` registers them via `kwrhtbniqnwxla(category, options...)`.
  Mod-local keybinds live in the mod's own json (`"zoomKeybind":"KEY_LMENU"` in
  `mods/ZOOM.json`).
- **Persistence**: per profile `controls.json` (global actions: `addWaypoint`,
  `waypointsKeybind`, `emoteWheelKeybind`, `toggleChat` + shift/ctrl/alt flags) plus each
  mod's `mods/<ID>.json` option block.
- Vanilla keys are wrapped too: `rryjgwqvmdohei#pabvwscpgdvnli` merges a Minecraft key
  category into the settings json, writing `{keyDescription: KEY_NAME}` and applying
  saved values back onto the game's `KeyBinding`s.

---

## 6. Persistence shapes (real files from this machine)

`[LOCAL]` `%USERPROFILE%\.lunarclient\settings\game\`.

**Layout**: `profile_manager.json` at the root; one directory per profile
(`Default`, `Arena PvP`, `Hypixel Skyblock`, `UHC`) holding `general.json`, `controls.json`,
`mods.json`, `performance.json` and `mods/<MOD_ID>.json` (~150 files). Aggregate
`mods.json` mirrors the per-mod files keyed by mod id.

**Common envelope** (per-mod files, `general.json`, `controls.json`):
`"version": 44, "coreVersion": 4`; the global `version` file contains `44`.

**Per-mod file** (`mods/FPS.json`, complete):

```json
{"version":44,"coreVersion":4,"enabled":true,
 "options":{"scale":1.05,"textShadow":false,"background":false},
 "x":-0.099999905,"y":27.9,"position":"topLeft","seen":true,
 "lastModified":1797013060422,"panelIndex":1}
```

Key set and ranges observed across files:

| Key | Type | Meaning |
|---|---|---|
| `version`, `coreVersion` | int | schema versions (44, 4) |
| `enabled` | bool | only written when toggled (also lives in `options`) |
| `options` | object | option id -> value (bool, float, string, enum id) |
| `x`, `y` | float | offset from anchor origin, GUI units; can be fractional (`-0.099999905`, `0.5`, `27.9`) |
| `position` | string | anchor id, one of the 10 in §3 |
| `seen` | bool | "user has opened this mod" flag |
| `lastModified` | long | epoch millis |
| `panelIndex` | int | stacking order in the panel, omitted when 0 |
| `<ID>_CHILD` | object | nested child module, same envelope recursively |

**profile_manager.json** (array):

```json
[{"name":"Default","displayName":"Default","default":true,"active":true,"iconName":"","server":""},
 {"name":"Arena PvP","displayName":"Arena PvP","default":false,"active":false,
  "iconName":"crossed-swords","server":""}]
```

`iconName` is a Lunar icon id (`hypixel`, `apple`, `crossed-swords`, or empty); `server`
binds a profile to a server address. `wqplyigusdcloy#load` falls back to a `Default`
profile when the file is missing or corrupt.

**controls.json** (Default): `{"version":44,"coreVersion":4,"addWaypoint":"KEY_NONE","waypointsKeybind":"KEY_NONE"}`;
richer profiles add `emoteWheelKeybind`, `toggleChat`, `toggleChatShift/Control/Alt`.

**general.json**: `{"version":44,"coreVersion":4,"mainMenuMuted":false,"pollingRateWarning":false,"rawMouseInput":true,"background":false,"apolloButtonCommandWhitelist":[...]}`.

Skipped as instructed: `accounts.json`, `*backup*` account copies.

---

## 7. Ten behaviors to adopt

Mapped to our `REGISTRY`/`ModuleDef` (`crates/ojbs-core/src/modules.rs`), `ModuleConfig`
(`config.rs`) and HUD (`crates/ojbs-hud/src/hud.rs`).

1. **Ten-anchor position model.** Lunar: `pvwphlfjzuztll` (10 values). Ours: `Anchor` has
   5 (`TopLeft, TopRight, BottomLeft, BottomRight, Center`) -> add `TopCenter`,
   `MiddleLeft`, `MiddleRight`, `BottomCenter`. `hud.rs#resolve_position` gains the arms.
2. **Directional anchor semantics per anchor, not per config.** Lunar computes the origin
   from the anchor then adds a raw offset. Ours already does inward `dx`; with 10 anchors
   switch to Lunar's "origin + offset" form so editor and renderer share one formula.
3. **Per-element scale option independent of global HUD scale.** Lunar: element `scale`
   option / general GUI scale (`fffhzjqphggrtu#getScale`). Keep our global `hud.scale`
   layering but store scale per module in `ModuleConfig.options`.
4. **Save only non-default position fields.** Lunar writes `x`, `y`, `position` only when
   they differ from defaults (`fffhzjqphggrtu#djjzrttvgwvcss`), which keeps configs small
   and lets defaults migrate. Our `Config::save` writes every module fully; make
   `ModuleConfig` skip default fields (`#[serde(skip_serializing_if = ...)]`).
5. **`panelIndex` as an explicit per-module ordering key.** Ours orders by `BTreeMap` id;
   add an optional `panel_index: Option<u32>` to `ModuleConfig` (omitted when unset) and
   sort HUD drawing by it, falling back to id.
6. **Two-level enabled state (user toggle vs effective).** Lunar keeps the user's option
   value and derives the effective state from parent/server/override gates
   (`rryjgwqvmdohei#biyhegalkxkgxk`). Our `toggle_module` flips one bool; add a derived
   `effective_enabled()` that composes server (Apollo) overrides over the stored value,
   leaving the stored value untouched.
7. **Server overrides as ordinary option writes.** Apollo properties are looked up by
   option id and written through the same setter as the UI (`ModSettingModuleImpl
   #updateOptions`), so they persist. Our `apollo.rs` should map Apollo option ids onto
   `ModuleConfig.options` keys rather than a separate shadow store, and emit one event
   when a value changes.
8. **Event-driven module lifecycle.** Lunar modules subscribe to typed events with a
   numeric priority (default 100) and register/unregister on enable/disable
   (`idxrkmcjacbvqj`). Our HUD draws by direct dispatch per frame; add a module
   `on_event(Event)` hook with a priority field in `ModuleDef` so ordering is data.
9. **Keybind as a first-class typed option with conflict set.** Lunar keybinds are
   options (`rghasejmfutemn`) carrying a global uniqueness set and press/release
   callbacks; `KEY_NONE` means unbound. Ours stores a `String` in
   `ModuleConfig.keybind` (empty = none). Keep the string form (it matches
   `keys::vk_from_name`) but add a process-wide conflict check and serialize as
   `KEY_<NAME>` for import compatibility with Lunar's controls.json.
10. **Profile = directory of files, with an active pointer.** Lunar: `profile_manager.json`
    holds `{name, displayName, default, active, iconName, server}` and each profile is a
    folder of `mods/*.json`. Ours has one `Config` file. Keep the flat config as the
    default profile but add a `profile_manager.json`-style index so a profile can be
    imported/exported as a folder and a server-bound profile can auto-activate.

Two smaller ones worth folding in: `version`/`coreVersion` on every file for migrations
(ours has no schema version), and `seen`/`lastModified` per module for "new mod" badges.

---

## 8. Evidence index and open threads

**Verified locally (class#method):** `rryjgwqvmdohei#mgqoxmzdjoptoj`, `#updateEnabled`,
`#biyhegalkxkgxk`, `#drohcsgnsezecp`, `#tquqiuobeuedkt`, `#hwpdpvggmueads`, `#file`,
`#pabvwscpgdvnli`; `fffhzjqphggrtu#jklzfigwwdloko`, `#ojndarfwxeirsw`, `#xvfsgrmhmpbrvy`,
`#djjzrttvgwvcss`, `#load`, `#uaqqgstepjuqz`, `#getScale`; `pvwphlfjzuztll#anchorOriginX/Y`,
`#scalePivotX/Y`, `#fromMouse`, `#fromId`, `#id`; `rigkhzgayypqgv#load`, `#djjzrttvgwvcss`,
`#owqzwlrdqizoqn`, `#priority`; `idxrkmcjacbvqj#handle`, `#rjbljspdetwrew`,
`#uubbynyqnqhkpp`, `#zhvgqaonvhkyxo`; `fxusgpcgbaixqy#load`, `#djjzrttvgwvcss`;
`ifirnvugklvfem#vxacinkdevuzta`, `#tzotrcnkzlbgzo`; `gooqiacbyqpsrm#provide`;
`prabrtxcglnrif#dpebzdzpjxjraz`; `wqplyigusdcloy#save`, `#load`;
`ModSettingModuleImpl#updateOptions`, `#updateModStatus`.

**Open threads (for a follow-up pass):**
- Exact event ordering and priority inversion rules in the global bus
  (`hwmodfqoconedd`) - not read in full. `[INFERRED]` priority ascending.
- Whether `panelIndex` also drives collision/stack resolution or only draw order
  (`klerfwlvbtglqg` not read).
- Apollo `TargetCase.APOLLO_MODULE` path (Apollo-native modules) vs `LUNAR_CLIENT_MOD`;
  `rewind.json`, `jams.json`, `waypoints.json` are separate subsystems, out of scope.
