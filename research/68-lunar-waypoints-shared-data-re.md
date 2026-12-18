# 68 — Waypoints, server-shared waypoints, and Lunar's shared data files

Sources read for this pass: the Reversal tree at `%TEMP%\swarm\web\Lunar-Client-Reversal`
(`src/main/java` and `src/reference/java`, plus `tools/renames`), the installed jar classes
extracted to `%TEMP%\lunar-re` decompiled with Vineflower, and the installed data files under
`%USERPROFILE%\.lunarclient\offline\multiver`. Every claim below is tagged:

- **[LOCAL]** — read directly in a file/class that is present on this machine.
- **[INFERRED]** — reconstructed from a call site, a default value, or a name; not proven by a
  constant or a string.

The Reversal source is an older snapshot than the installed `waypoints.json` format. Where they
disagree (extra JSON keys in the real file) that is called out as version skew, not as an error.

---

## 0. Class map

| Concern | Class | Path |
|---|---|---|
| Current waypoint model | `GuiHandler2` | `framework/feature/waypoints/GuiHandler2.java` |
| Older duplicate model | `Waypoint` | `framework/feature/waypoints/Waypoint.java` |
| Waypoint group | `GuiHandler` | `framework/feature/waypoints/GuiHandler.java` |
| Per-waypoint render config | `GuiLoader` | `framework/feature/waypoints/GuiLoader.java` |
| Store, JSON file, patterns, Apollo bridge | `WaypointStore` | `mod/render/WaypointStore.java` |
| Feature, render, options, keybinds | `Waypoints` | `mod/render/waypoints/Waypoints.java` |
| Apollo waypoint messages | `WaypointApolloHandler` | `network/apollo/WaypointApolloHandler.java` |
| Apollo team members | `TeamApolloHandler` | `network/apollo/TeamApolloHandler.java` |
| Badlion binary decoder | `Waypoints2`, `WaypointStringPool` | `framework/feature/waypoints/` |
| Importers | `Gui2Loader`, `Gui2Loader_2`, `mixin/*WaypointImporter` | `framework/feature/waypoints/` |
| Web UI bridges | `WaypointJsApi`, `WaypointGroupBridge`, `WaypointImportJsApi`, `GuiExtension2`, `GuiExtension4` | `driver/waypoint/`, `driver/core/gui/mixin/rewindhandlers/` |
| Minimap | `MinimapWaypointProvider`, `WaypointMinimapLayer` | `framework/feature/minimap/` |
| Config migration | `WaypointRenderMigration` | `config/migration/` |

`GuiHandler2` and `Waypoint` are field-for-field the same class. `GuiHandler2 implements Gui`
and is the element type of `WaypointStore`; `Waypoint` is kept for older call sites
(`MinimapWaypointProvider`, `WaypointGroupBridge`, `Waypoints` render). Treat `GuiHandler2` as
the real model.

---

## 1. The waypoint model (`GuiHandler2`)

### 1.1 Fields, in declaration order [LOCAL]

| Field | Type | Meaning | Default |
|---|---|---|---|
| `distance` | `transient double` | live distance to the camera, recomputed each tick | `-1.0` |
| `name` | `String` | display name, also the key inside a world map | `""` |
| `field1` (`location`) | `Vec3Bridge` | world coordinates (doubles) | `null` |
| `world` | `String` | world folder name (`"world"`, `"world_the_end"`, …) | `null` |
| `dimension` | `int` | dimension id; `-999` means *all dimensions* | `-999` |
| `field2` (`skyBlockLocation`) | `Gui2Extension3` | SkyBlock island enum | `NONE` |
| `field3` (`isSkyBlockWaypoint`) | `boolean` | only render on the matching island | `false` |
| `field4` (`isDeathWaypoint`) | `boolean` | created on death; gated by the death option | `false` |
| `field5` (`customDimensionKey`) | `String` | dimension key for modded dimensions | `null` |
| `visible` | `boolean` | per-waypoint visibility toggle | `true` |
| `field6` (`forced`) | `boolean` | set from Apollo `prevent_removal`; UI delete refuses it | `false` |
| `server` | `String` | server key (`mp:…`, `sp:…`, `realms`, `hostedworld:…`) | `null` |
| `field7` (`handledByServer`) | `boolean` | true for Apollo waypoints; they are not saved locally | **`true`** |
| `field8` (`addedAtMs`) | `long` | creation time | `System.currentTimeMillis()` |
| `field9` (`sortIndex`) | `int` | manual ordering | `-1` |
| `field10` (`group`) | `GuiHandler` | owning group, nullable | `null` |
| `field11` (`groupIndex`) | `int` | order inside the group | `-1` |
| `field12` (`renderConfig`) | `GuiLoader` | beam/text/colour/icon flags | shared `GuiLoader.field1` |

The `handledByServer` default of `true` is the important trap: a locally created waypoint must
explicitly call `.method13(false)`, which is exactly what the JSON loader and the quick-add path
do. Apollo waypoints never call it, so they are server-handled by default. [LOCAL] (builder
`method19`, `GuiHandler2.java:710-778`).

`renderConfig` defaults to the static singleton `GuiLoader.field1`. It is mutable, so code that
edits a waypoint's render config without replacing it would edit the shared default. [INFERRED]

### 1.2 The render gate (`shouldRender`) [LOCAL]

```java
public boolean shouldRender() {
   return !Client.method109().method40().method64().method13()
      && ThreadModuleDump63.method8() != null
      && Client.method109().method16(this.world)
      && (this.dimension == -999 || ThreadModuleDump63.method8().bridge$getDimensionId() == this.dimension)
      && (this.field3 || this.server.equals(WaypointStore.method19()))
      && (!this.field3 || ThreadModuleDump63.method4().method40().method82().isEnabled())
      && (!this.field3 || Click3.getIsland() == this.field2)
      && (!this.field4 || (Boolean)ThreadModuleDump63.method4().method40().method20().method23().get());
}
```

Read in order: not in a "hide waypoints" state → a world exists → the waypoint's world matches
the current one → the dimension matches or is `-999` → for non-SkyBlock waypoints the stored
`server` string equals the current server key → for SkyBlock waypoints the SkyBlock mod is on
and the island matches → death waypoints obey the `deathWaypoint` option.

`method1(String world)` is the looser check used for duplicate detection: `world.isEmpty() ||
this.world.isEmpty() || Client.method109().method16(world)`.

### 1.3 Other model behavior

- `getLabel()` → first character of the name uppercased, `"W"` when the name is empty.
- `method2(other)` copies name, location, dimension, custom dimension key, island, SkyBlock
  flag, group, and the render config (via `GuiLoader.method1`).
- `method4(String dimensionKey)` → strips the namespace, replaces `_` with spaces and
  title-cases: `minecraft:the_nether` → `The Nether`. Used for the display-only `dimensionKey`.
- Minimap entries are the same objects filtered by `visible && shouldRender()` and a radius
  (`MinimapWaypointProvider.method1`, 9×9 marker layer). [LOCAL]

---

## 2. Groups (`GuiHandler`)

Fields [LOCAL]: `id` (`UUID`, random), `name`, `server` (nullable), `visible` (`true`),
`sortIndex` (`-1`), `isDefault` (`false`), `addedAtMs` (now), `isOrdered` (false),
`renderConfig` (`GuiLoader` shared default), `renderOptionsOverrideMembers` (false).

The group JSON (`GuiHandler.method2`) is:

```json
{"id":"<uuid>","name":"Deaths","visible":true,"sortIndex":0,"isDefault":false,
 "addedAtMs":1797014785181,"renderOptionsOverrideMembers":false,
 "server":"mp:astralmc.cc",
 "renderConfig":{"showBeam":true,"showText":true,"showDistance":true,
                 "highlightBlock":false,"icon":"PI_MAP_PIN_SOLID"}}
```

A group with `dimension = -999` means "every dimension". The real v44 file stores a group
`dimension` and a `type` (`"death"`), neither of which the Reversal `GuiHandler` reads or
writes. That is version skew: our `crates/ojbs-core/src/waypoints.rs` already keeps both. [LOCAL
real file] / [INFERRED skew]

`WaypointStore.method26(UUID, boolean deleteMembers)` is the delete rule: with `true` the
members are removed too, with `false` each member's group is set to `null`. Group mutations
always end in `method20()` (refresh provider JSON) and, in the UI bridge, the save call.

---

## 3. Per-waypoint render config (`GuiLoader`)

Fields [LOCAL]:

| Field | Type | Default | Serialized |
|---|---|---|---|
| `field2` | `ColorOption` (option key `"color"`) | `0` | yes, as `{"value":<int>}` |
| `showBeam` | `boolean` | `true` | yes |
| `field3` | `PhosphorIconLegacy` | `PI_MAP_PIN_SOLID` | yes (`icon`) |
| `highlightBlock` | `boolean` | `false` | yes |
| `showText` | `boolean` | `true` | yes |
| `showDistance` | `boolean` | `true` | yes |
| `field4` | `Float` | `null` | no — Apollo highlight line width override |
| `field5` | `GuiLoader.Data` | `null` | no — Apollo text style override |

`GuiLoader.Data` (Apollo-only style) carries `onlyShowTextWhenLookingNear`, `showIcons`,
`textIconScale`, `labelScale`, `boxPadding`, `boxBorders`, `textShadow`. These are never written
to `waypoints.json`; they exist for the lifetime of a server waypoint. [LOCAL]

Two serializers with a subtle difference:

- `method128()` (UI JSON) writes `icon` as the enum **ordinal** (`int`).
- `method3(JsonObject)` (disk JSON) writes `icon` as the enum **name**, and `load()` reads
  `valueOf(name)`. The disk format is the one to mirror.

The colour int is ARGB by convention (Apollo's `Color.color` is an `int32`, and the renderer
shifts alpha itself: `(int)(value24 * 255.0F) << 24 | number23 & 16777215`). [LOCAL]

---

## 4. Local storage: `waypoints.json`

### 4.1 Location and naming

`WaypointStore.method5()` returns `"waypoints.json"`. `WaypointStore.method22(name, class)`
resolves pattern files against `ThreadModuleDump48.field12`:

```java
public static final Path field6  = ...;                       // .lunarclient
public static final Path field12 = field6.resolve("offline").resolve("multiver");
public static final Path field13 = field12.resolve("hypixel").resolve("skyblock");
```

So the directory is `%USERPROFILE%\.lunarclient\offline\multiver` [LOCAL for patterns,
INFERRED for `waypoints.json` since it uses the same config provider], i.e.
`…\offline\multiver\waypoints.json`. Our `crates/ojbs-core/src/waypoints.rs` documents the same
file shape against a real Lunar 44 file [LOCAL].

### 4.2 Envelope

```json
{
  "version": 44,
  "coreVersion": 4,
  "totalDeaths": 0,
  "sortIndex": 0,
  "groups": { "<group-uuid>": { …GuiHandler… } },
  "waypoints": {
    "<server key>": {
      "<world folder>": {
        "<waypoint name>": { …GuiHandler2… }
      }
    }
  }
}
```

- `version` is `ConfigMigrator.field2` (44 in the real file).
- `totalDeaths` is the `AtomicInteger` used to number death waypoints (`"Player Death 6"`).
- `sortIndex` is the active sort mode.
- Server keys come from `WaypointStore.method19()`: `sp:<save>` in single player,
  `realms[: <server name>]`, `hostedworld:<worldId>`, otherwise `mp:<serverIP>`.
- The third map key is the waypoint **name**, not the UUID. Duplicate names inside one
  server/world are therefore impossible; the UI renames on import.

### 4.3 Load (`WaypointStore.load` → `method13`)

Order: clear the live set → read `sortIndex` → `totalDeaths` → `groups` (`method14`, each group
via `GuiHandler.method3(uuid, json)`) → `waypoints` (`method13(JsonObject)`).

`method13` walks server → world → name → object and builds with the Lombok-style builder:

```java
GuiHandler2 var23 = GuiHandler2.method18()
   .method14(var15 == null ? 0L : var15.getAsLong())   // addedAtMs
   .method2((String)var12.getKey())                    // name
   .method3(Vec3Bridge.method2(x, y, z))               // location
   .method4(var9)                                     // world
   .method5(var13.get("dimension").getAsInt())
   .method7(var16 != null && var16.getAsBoolean())     // isSkyBlockWaypoint
   .method8(var17 != null && var17.getAsBoolean())     // isDeathWaypoint
   .method6(var18 != null ? Gui2Extension3.getByMapValue(...) : NONE)
   .method15(var19 == null ? -1 : var19.getAsInt())    // sortIndex
   .method10(var13.get("visible").getAsBoolean())
   .method12(var5)                                    // server
   .method13(false)                                   // handledByServer = false
   .method18(var22)                                   // renderConfig
   .method19();
```

Every required field (`location`, `dimension`, `visible`, `renderConfig`) is read without a
null check, and the whole loop is wrapped in one `try/catch` that logs
`"Error while loading waypoints: "` and aborts the rest of the file. A single malformed
waypoint drops every waypoint after it. [LOCAL]

### 4.4 Save (`WaypointStore.method18`)

For each waypoint: **skip when `handledByServer`**; else bucket by `server` then `world` then
`name`, and write:

`location{x,y,z}`, `icon`, `addedAtMs`, `isDeathWaypoint`, `visible`, `dimension`,
`isSkyBlockWaypoint`, `skyBlockLocation` (map value string), `sortIndex`,
`groupIndex` (only when `!= -1`), `dimensionKey` (only when non-empty), `renderConfig`,
`groupId` (only when grouped).

The real v44 file additionally contains `id`, `unremovable`, `isLegacyWaypoint` and `type`
(`"waypoint"`/`"death"`), and groups contain `dimension` and `type`. Those are newer than the
Reversal snapshot; our Rust structs already model them. [LOCAL real file] / [INFERRED skew]

A save is triggered by `OHOOCIIHRRIRCHOIIHHROORHIOIORC()` (called after every mutation, after
join/disconnect/ping, and by the import/export callbacks). `method20()` refreshes the in-memory
JSON provider that the web UI reads.

### 4.5 Real sample (from our test fixture, `waypoints.rs`) [LOCAL]

```json
{"version":44,"coreVersion":4,"totalDeaths":7,"sortIndex":0,
 "groups":{"1cc0d0a7-7371-4a87-b3be-d1065d5f0da8":{"id":"1cc0d0a7-…","addedAtMs":1797014785181,
   "name":"Deaths","server":"mp:astralmc.cc","world":"world","dimension":-999,"sortIndex":0,
   "visible":true,"isDefault":false,"renderOptionsOverrideMembers":false,
   "renderConfig":{"showBeam":true,"showText":true,"showDistance":true,
                   "highlightBlock":false,"icon":"PI_MAP_PIN_SOLID"},"type":"death"}},
 "waypoints":{"mp:astralmc.cc":{"world":{"d4494968-…":{"id":"d4494968-…","name":"Player Death 6",
   "addedAtMs":1797482992241,"icon":"PI_MAP_PIN_SOLID","location":{"x":-50.7,"y":69.0,"z":200.7},
   "dimension":0,"isLegacyWaypoint":false,"groupId":"1cc0d0a7-…","isSkyBlockWaypoint":false,
   "skyBlockLocation":"None","sortIndex":-1,"groupIndex":-1,"visible":true,"unremovable":false,
   "renderConfig":{"showBeam":true,"showText":true,"showDistance":true,
                   "highlightBlock":false,"icon":"PI_MAP_PIN_SOLID","color":{"value":16212287}},
   "isDeathWaypoint":true,"type":"death"}}}}}
```

### 4.6 Dimension handling

`WaypointStore.method10()` rebuilds the dimension map on every join/disconnect/ping:

```java
field9.putIfAbsent("minecraft:overworld", 0);
field9.putIfAbsent("minecraft:the_nether", -1);
field9.putIfAbsent("minecraft:the_end", 1);
if (currentId < -1 || currentId > 1)
    field9.putIfAbsent(bridge$getDimensionKey(), currentId);
```

and publishes it to the UI provider as `"knownDimensions"` next to `"server"` and
`"loadedWorld"`. `-999` on a waypoint means "show in every dimension". A `dimensionKey` is
written only for dimensions outside `-1..1`, which is why modded dimensions survive a restart.
[LOCAL]

---

## 5. Server-shared waypoints (Apollo)

### 5.1 Message set and proto field numbers [LOCAL, decompiled]

`lunarclient.apollo.waypoint.v1`:

**`DisplayWaypointMessage`**

| # | Field | Type | Notes |
|---|---|---|---|
| 1 | `name` | string | identity key: show/hide/remove all match on it |
| 2 | `location` | `BlockLocation` | required in practice (`hasLocation()`) |
| 3 | `color` | `Color` | ARGB int |
| 4 | `prevent_removal` | bool | maps to `forced` |
| 5 | `hidden` | bool | maps to `visible = !hidden` |
| 6 | `show_beam` | bool | |
| 7 | `highlight_block` | bool | |
| 8 | `highlight_block_line_width` | float | `0` = keep client default |
| 9 | `style` | `WaypointTextStyle` | |

**`WaypointTextStyle`**: 1 `show_text`, 2 `only_show_text_when_looking_near`,
3 `show_icons`, 4 `text_icon_scale`, 5 `label_scale`, 6 `box_padding`, 7 `box_borders`,
8 `text_shadow`, 9 `show_distance` (all bool except the three floats).

**`BlockLocation`**: 1 `world` (string), 2 `x` (int32), 3 `y` (int32), 4 `z` (int32).
**`Color`**: 1 `color` (int32).
**`ShowWaypointMessage` / `HideWaypointMessage` / `RemoveWaypointMessage`**: 1 `name` (string).
**`ResetWaypointsMessage`**: no fields.

The `Any` type URLs are `type.googleapis.com/lunarclient.apollo.waypoint.v1.<MessageName>`, the
same convention as every other Apollo module.

### 5.2 Handler behaviour (`WaypointApolloHandler`) [LOCAL]

```java
public WaypointApolloHandler() { super("waypoint", "Waypoint"); }   // module id, display name

public Set<Class<? extends Message>> method2() {
   return Set.of(DisplayWaypointMessage.class, RemoveWaypointMessage.class,
                 ResetWaypointsMessage.class, ShowWaypointMessage.class, HideWaypointMessage.class);
}
```

- `onEnable()` and `onDisable()` both call `method4()`: remove every `handledByServer` waypoint,
  then save. Reconnecting therefore never leaves stale server pins.
- `Display`: `Vec3(x + 0.5, y, z + 0.5)` (block centre), colour int, beam/highlight/line width,
  style fields, then a `GuiHandler2` with `visible = !hidden`, `forced = prevent_removal`,
  `server = WaypointStore.method19()`, and the default `handledByServer = true`. It is added
  with `WaypointStore.method5(waypoint, false)` — second argument `false` means *do not
  persist*. [LOCAL]
- `Remove`: `removeIf(w -> w.method41() && w.getName().equals(name))` (server-handled only,
  by name).
- `Reset`: `method4()`.
- `Show` / `Hide`: find by name among server-handled waypoints, set `visible`, save.

The old `Waypoint` duplicate and the newer `GuiHandler2` both appear in these paths (the
handler builds `GuiHandler2`; the render feature iterates `Waypoint`).

### 5.3 Apollo module options (`WaypointModule`) [LOCAL]

```java
@ModuleDefinition(id = "waypoint", name = "Waypoint")
public abstract class WaypointModule extends ApolloModule {
   public static final ListOption<Waypoint> DEFAULT_WAYPOINTS = …   // node ["default-waypoints"]
   public static final SimpleOption<Boolean> SERVER_HANDLES_WAYPOINTS = … // ["server-handles-waypoints"], default false
   public boolean isClientNotify() { return true; }
   public abstract void displayWaypoint(Recipients, Waypoint);
   public abstract void removeWaypoint(Recipients, String);
   public abstract void removeWaypoint(Recipients, Waypoint);
   public abstract void resetWaypoints(Recipients);
   public abstract void showWaypoint(Recipients, String);
   public abstract void hideWaypoint(Recipients, String);
}
```

`DEFAULT_WAYPOINTS` ships one `Spawn` waypoint at `world 0,100,0` coloured red. The client reads
`SERVER_HANDLES_WAYPOINTS` when it creates a death waypoint and marks that waypoint
server-handled when the option is true (`Waypoints.method3`). [LOCAL]

The Java-side module model `com.lunarclient.apollo.module.waypoint.Waypoint` has: `name`,
`location` (`ApolloBlockLocation`), `color` (`java.awt.Color`), `preventRemoval`, `hidden`,
`showBeam` (default true), `highlightBlock` (default true), `highlightBlockLineWidth` (0),
`textStyle` (nullable). Defaults of `WaypointTextStyle` are `showText=true`,
`onlyShowTextWhenLookingNear=false`, `showIcons=false`, `textIconScale=1.5`, `labelScale=1.0`,
`boxPadding=4.0`, `boxBorders=true`, `textShadow=false`, `showDistance=true`. [LOCAL]

### 5.4 Registration

`ApolloModuleManager.method3()` registers the handlers by module id and, for each message class
in `method2()`, records `messageClass -> moduleId`:

```java
private void method9(Map<String, ApolloModuleHandler> map, ApolloModuleHandler handler) {
   String id = handler.getId();
   map.put(id, handler);
   handler.method2().forEach(c -> this.field6.put(c, id));
}
```

`WaypointApolloHandler` is registered alongside `TeamApolloHandler` and the rest
(`ApolloModuleManager.java:178-181`). `ApolloTypeRegistry` separately lists every descriptor so
the JSON printer knows the types. [LOCAL]

### 5.5 Our Rust side

`crates/ojbs-core/src/apollo.rs` already has the full waypoint codec (`Display`, `Show`,
`Hide`, `Remove`, `Reset`, `WaypointTextStyle`, `BlockLocation`, `Color`) plus the live state
machine:

```rust
/// `DisplayWaypoint` inserts or replaces by name; `Show`/`Hide` toggle `hidden`;
/// `Remove` deletes by name; `Reset` clears everything.
pub struct ApolloWaypoints { waypoints: Vec<DisplayWaypoint> }

impl ApolloWaypoints {
    pub fn apply(&mut self, message: &ApolloMessage) -> bool { … }
    pub fn visible(&self) -> impl Iterator<Item = &DisplayWaypoint> { … }
    pub fn snapshot(&self) -> ApolloWaypointSnapshot { … }
    pub fn restore(snapshot: &ApolloWaypointSnapshot) -> Self { … }
}
```

`ApolloWaypointSnapshot` is the JSON handoff to the HUD with `updatedMs` and `waypoints`, saved
atomically (temp sibling + rename, with a Windows fallback that deletes the destination when a
reader holds it open). `crates/ojbs-core/src/apollo/team.rs` also exists with
`UPDATE_TEAM_MEMBERS_TYPE`, `RESET_TEAM_MEMBERS_TYPE`, `TeamMember` and
`UpdateTeamMembers`. [LOCAL]

---

## 6. The waypoint UI / tab

The tab is a web UI rendered by `webosr`; the Java side only exposes `@CallbackJS` entry points.
The route table in `DriverBridge` is the tab's API surface [LOCAL]:

```java
.put("waypoints",             Rewindhandlers::new)
.put("waypointMap",           MinimapJsApi::new)
.put("waypointImportExport",  GuiExtension2::new)
.put("waypointGroup",         WaypointGroupBridge::new)
.put("waypointSort",          …)
.put("waypointUtility",       WaypointJsApi::new)
.put("waypointModImport",     WaypointImportJsApi::new)
```

Two routes matter for navigation: `DriverRouteRegistryLegacy.field17` = `/navigator` (the
waypoint manager, opened by the N keybind, with `WaypointContext` providing `enabled` and
`locked`) and `field18` = `/configure_waypoint` (the create/edit form, with
`ConfigureWaypointProps` providing `server`, `world`, `name` and `x/y/z`). [LOCAL]

### 6.1 Callback inventory [LOCAL]

| Callback | Owner | Effect |
|---|---|---|
| `requestColor` | `WaypointJsApi` | opens the colour picker, returns the colour string |
| `showAddWaypoint` | `WaypointJsApi` | opens `/configure_waypoint` |
| `createWaypointGroup` | `WaypointGroupBridge` | group with name, icon, visible, apply-to-members, overrides, render flags, colour |
| `updateWaypointGroup` | `WaypointGroupBridge` | rewrites group name/icon/flags/colour |
| `deleteWaypointGroup` | `WaypointGroupBridge` | deletes group; second arg decides whether members go too |
| `setWaypointGroup` | `WaypointGroupBridge` | assigns a waypoint (server/world/name) to a group UUID |
| `updateWaypointSortIndexes` | `GuiExtension4` | per-waypoint sort index, then save |
| `setActiveSortIndex` | `GuiExtension4` | switches the sort mode |
| `editWaypoint` | `Rewindhandlers` | opens `/configure_waypoint` prefilled from an existing waypoint |
| `deleteWaypoint` | `Rewindhandlers` | removes the waypoint |
| `teleportToWaypoint` | `Rewindhandlers` | server-permitting teleport |
| `addWaypoint` | `Rewindhandlers` | opens the create form |
| `copyWaypoints` / `exportWaypoints` | `GuiExtension2` | clipboard or `.lcwaypoint` file |
| `importWaypointsFromClipboard` / `saveImportedWaypoints` / `importWaypointsFromFile` / `pasteWaypoint` | `GuiExtension2` | the import round-trip |
| `searchForWaypoints` / `importWaypoints` | `WaypointImportJsApi` | scan the local client profiles for Badlion/JourneyMap/VoxelMap/Xaero/Skytils/ColeWeight data and convert |
| `mapDrag` / `mapZoomBy` / `resetMapInteraction` / `resetMapInteractionZoom` / `setMapDimensions` / `showMap` | `MinimapJsApi` | the map sub-tab |

### 6.2 Create / edit / delete flows

- **Create.** N (`addWaypoint`) opens the form; the "quick add" keybind (`quickAddWaypoint`,
  unbound by default) skips the form and drops a waypoint at the player's feet
  (`getPosX`, bounding-box `minY`, `getPosZ`) with the name from `quickWaypointNameFormat`
  (`"Quick Waypoint"` by default) after `$X/$Y/$Z/$W` substitution (`$W` is the dimension part
  of the dimension key, capitalised). Duplicate names get `" (1)"`, `" (2)"`, … up to 100 tries.
  Quick waypoints go into the group named by the `quickWaypoints` lang key, created lazily if
  missing (`GuiHandler.method13()…method2(name).method3(server).method5(0)`).
- **Edit.** The form edits name, coordinates, colour, icon, beam/text/distance/highlight flags,
  visibility and dimension. Mutations land on the live object and the store saves.
- **Delete.** `WaypointStore.method9` refuses when `forced` (Apollo `prevent_removal`) is set;
  server-handled waypoints call the no-op `method8` and are still removed locally by the UI
  (`removeIf`), unless `prevent_removal` was set. `confirmDelete` (default true) gates the UI
  confirmation.
- **Death waypoints.** On `EventLocalPlayerDeath`, throttled to one per second, a waypoint
  named `playerDeath + totalDeaths++` is created at the death position with
  `isDeathWaypoint = true`; `limitDeathWaypoints` / `maxDeathWaypoints` (3, range 1..20) prune
  the oldest.

### 6.3 Options exposed by the feature [LOCAL]

`waypointBeams` (true), `boxBorder` (true), `boxPadding` (4.0, 1..8), `highlightWaypointBlock`
(true), `highlightWaypointBlockLineWidth` (4.0, 1.5..7.5), `waypointShowDistance` (true),
`textShadow` (false), `deathWaypoint` (true), `limitDeathWaypoints` (true), `maxDeathWaypoints`
(3, 1..20), `addWaypoint` (N), `quickAddWaypoint` (unbound), `toggleWaypoints` (M),
`onlyShowWhenLookingNear` (false), `showIcons` (false), `labelScale` (1.0, 0.1..2),
`iconScale` (1.5, 0.1..3), `quickWaypointNameFormat` ("Quick Waypoint"), `addWaypointsFromChat`
(true), `confirmDelete` (true).

`toggleWaypoints` only flips the in-memory render flag (`field28`), not each waypoint's stored
`visible`.

### 6.4 Import / export format

`.lcwaypoint` files and the clipboard share one shape [LOCAL]:

```json
{"waypoints": {"<server>": {"<world>": {"<name>": { …same per-waypoint object as waypoints.json… }}}},
 "context": {"<server>": {"<world>": {"<name>": { …group context… }}}}}
```

`context` is optional on import. On duplicate `(server, world, name)` the importer appends
`" (n)"`. Ctrl+V on the waypoint screen pastes from the clipboard. [LOCAL]

### 6.5 Mod importers (decoders)

`WaypointStore.getDecoders()` returns, in order, Badlion, JourneyMap, VoxelMap, Xaero's
Minimap, Skytils and ColeWeight. Badlion reads Minecraft-profile zips whose `data.json` holds
the waypoint list, and also accepts the `BLCWP:…;` base64 form. `Waypoints2` /
`WaypointStringPool` decode Badlion's binary string encoding: a `bool compressed`, an `int
length`, a byte blob, then per string a `bool usePool`, and two `long` values (offset, length)
indexed into either the 35-entry fixed pool or the inflated blob. [LOCAL]

---

## 7. Chat coordinate detection: `waypoint-patterns.json`

### 7.1 Schema

A flat JSON object, `pattern name -> Java regex`. Two entries, 191 bytes:

```json
{
  "coordinates": "(?:X: ?)?(?<x>(?:-|)[0-9.]+),? (?:Y: ?)?(?<y>(?:-|)[0-9.]+),? (?:Z: ?)?(?<z>(?:-|)[0-9.]+)",
  "hcf": "\\[(?<x>(?:-|)[0-9.]*), (?<y>(?:-|)[0-9.]*), (?<z>(?:-|)[0-9.]*)]"
}
```

Both patterns use three named groups `x`, `y`, `z`; Java numbers them 1, 2, 3 in order, which
is what the client code reads.

### 7.2 What each pattern recognises

- **`coordinates`** — labelled or bare triples: `X: 100, Y: 64, Z: -200`, `100, 64, -200`,
  `X: 1 Y: 2 Z: 3` (the comma is optional), and decimals. The label is optional per
  coordinate (`(?:X: ?)?`), the sign is a single optional `-` (`(?:-|)`), and the number is
  `[0-9.]+` (digits and dots only, at least one char).
- **`hcf`** — bracket triples: `[100, 64, -200]`, `[-1, -2, -3]`. Numbers may be empty
  (`[0-9.]*`), matching HCF/factions coordinate spam like `[123, 64, -456]`. Spaces after the
  commas are required.

Limitations worth knowing: no `~` relative coordinates, no `+` sign, no thousands separators,
no `Y:`-only forms, and the bracket pattern accepts `[]`-ish junk because `*` allows an empty
number.

### 7.3 How the client uses them [LOCAL]

Load (`WaypointStore.method11`):

```java
JsonObject root = method22("waypoint-patterns.json", JsonObject.class);
for (Entry e : root.entrySet()) {
   Pattern p = Pattern.compile(e.getValue().getAsString(), 2);   // 2 == CASE_INSENSITIVE
   this.field8.add(p);
   this.field7.add(ComponentTransformer.of(
       ComponentPattern.builder().componentPredicate(c -> c.clickEvent() == null).pattern(p).build(),
       field5));
}
```

`field5` is the transform that decorates the matched chat text:

```java
new TransformationFunctor(TransformationAction.MODIFY, (matcher, builder) ->
   matcher != null
     ? builder.hoverEvent(HoverEvent.showText(Component.text(lang("features.WAYPOINTS.info","clickToCreate"))))
              .clickEvent(ClickEvent.runCommand("/lc_waypoint_chat [" + g1 + ", " + g2 + ", " + g3 + "]"))
     : builder)
```

So: any chat component that contains coordinates and has **no existing click event** becomes
clickable; clicking runs `/lc_waypoint_chat [x, y, z]`. The chat hook only does this when the
Waypoints feature is enabled and `addWaypointsFromChat` is on. [LOCAL]

The command handler (`WaypointStore.method12`) cancels the command, then parses:

```java
if (args[0].contains("[")) {
   x = Double.parseDouble(args[0].substring(1, args[0].length() - 1));   // "[x,"
   y = Double.parseDouble(args[1].substring(0, args[1].length() - 1));   // "y,"
   z = Double.parseDouble(args[2].substring(0, args[2].length() - 1));   // "z]"
} else {
   x = Double.parseDouble(args[1]); y = Double.parseDouble(args[3]); z = Double.parseDouble(args[5]);
}
DriverViewportLegacy.method50().method17(DriverRouteRegistryLegacy.field18,
   ConfigureWaypointPropsLegacy.method2().method4(x).method5(y).method6(z).method7());
```

Errors are swallowed silently (`catch (Exception) {}`), and the props carry only coordinates,
so the form's server/world/name must come from the UI context. [LOCAL] / [INFERRED]

`WaypointStore.method10(String line)` also runs the same `field8` patterns with `matches()`
(full-string match) and returns `Data(group1, group2, group3)` for the import UI. [LOCAL]

---

## 8. Team and HCF markers

`TeamApolloHandler` (`"team"`, `"Team"`) subscribes to `UpdateTeamMembersMessage` and
`ResetTeamMembersMessage`. For each `TeamMember` it updates `TeamMemberManager`'s
`UUID -> Memory` map: the Adventure name from `adventure_json_player_name`, the marker colour
from `marker_color`, and (for other players) location and world from `location`. Members
missing from the new snapshot are removed. `Reset` clears the map. [LOCAL]

`TeamMember` proto: 1 `player_uuid` (`Uuid`), 2 `player_display_name` (`Component`,
deprecated), 3 `location` (`Location`, doubles), 4 `marker_color` (`Color`), 5
`adventure_json_player_name` (string). `UpdateTeamMembersMessage`: 1 repeated members (a full
replacement snapshot). [LOCAL]

Relation to waypoints: there is **no code path** that turns team members into waypoints. Team
markers are drawn by the separate Markers/TeamView features (`Markers.getTeamMembers()` is a
toggle), while the `hcf` waypoint pattern simply recognises the bracket coordinate format that
factions/HCF players paste into chat. The only shared conventions are the ARGB colour int and
the same `server/world` bucketing. [LOCAL] / [INFERRED for the "HCF = factions coords" naming]

---

## 9. The other shared data files

All five live in `%USERPROFILE%\.lunarclient\offline\multiver` and are copied into
`research/17/lunar-harvest/install/offline/multiver` [LOCAL].

### 9.1 `tier-tagger.json` (8,223 bytes)

Object with four provider sections:

```json
{
  "tiertests": {
    "apiUrl": "https://thirdpartycache.lunarclientprod.com/tier-tagger/tiertests",
    "gamemodesEndpointLegacy": "gamemodes/legacy",
    "gamemodesEndpointModern": "gamemodes/modern",
    "tierEndpoint": "tiers/current/all?minecraftUuid=%s",
    "fallbackGameModes":       { "FIREBALLFIGHT": "Fireball Fight", … 9 entries },
    "fallbackGameModesModern": { "UHC": "UHC", "CRYSTAL": "Crystal", … 6 entries },
    "gameModeData": { "BEDWARS": {"icon":"BW","color":"0x8c1616"}, … },
    "mcTiersFormat": {
      "S":     {"displayName":"S", "tier":1, "pos":0},
      "A_PLUS":{"displayName":"A+","tier":1, "pos":1},
      … 10 entries down to "F" {"tier":5,"pos":1}
    }
  },
  "mctiers":  { "fallbackGameModes_com": {…8}, "fallbackGameModes_io": {…8}, "gameModeData": {…12} },
  "subtiers": { "fallbackGameModes": {…12}, "gameModeData": {…12} },
  "pvphq":    { "gameModes": {…11}, "gameModeData": {…11} }
}
```

Schema notes:

- `fallbackGameModes*` / `gameModes` are `code -> display name`; they are used when the HTTP
  endpoint fails.
- `gameModeData` is `code -> {icon, color}`. `icon` is either a literal string/glyph or an
  object `{value, minVersion, orElse}`: use `value` on clients at or above `minVersion`
  (`v1_16_1`, `v1_20_0`), otherwise `orElse` (emoji glyphs do not exist in older fonts).
- `color` is a string `"0xRRGGBB"` (no alpha).
- `mcTiersFormat` maps the API enum to a display name plus a `tier` (1..5) and `pos` (0/1) used
  to sort or group nameplate badges.

Purpose: the Tier Tagger mod (`modules.rs` names it: "Show player's PvP tier on their Name Tag.
Also has a /lctiers command") pulls tiers from tiertests/mctiers/subtiers/pvphq and renders them
with these icons and colours. [LOCAL file] / [INFERRED from section names and the mod description]

### 9.2 `kill-sound-chat-patterns.json` (963 bytes)

An array of groups:

```json
[
  {"name": "MINECRAFT_DEFAULTS",
   "patterns": ["^<target> was (killed|slain|shot|squashed|smashed|fireballed|impaled|skewered|pummelled|blown up|doomed to fall|stung to death|frozen to death|fell too far and was finished|roasted in dragon's breath) by \\b<username>\\b",
                "^<target> .* (whilst fighting|whilst trying to escape|whilst trying to hurt) \\b<username>\\b",
                "^<target> (died because of|walked into the danger zone due to|didn't want to live in the same world as|tried to swim in lava to escape|was shot by a skull from|fell too far and was finished by) \\b<username>\\b",
                "^<target> went off with a bang due to a firework fired from .{1,50} by \\b<username>\\b"],
   "type": "ALL", "gameTypes": []},
  {"name": "HYPIXEL_GAMEMODES",
   "patterns": ["^<target>.* (was|by|of|to|on|for|with|from|while) .*\\b<username>\\b"],
   "type": "HYPIXEL", "gameTypes": ["BEDWARS", "SKYWARS", "DUELS"]}
]
```

Schema: `name` (group label), `patterns` (array of regex strings), `type` (`ALL` = any server,
`HYPIXEL` = only when the server is Hypixel), `gameTypes` (restrict to Hypixel game modes; empty
means all). The regexes are **templates**: `<target>` and `<username>` are literal placeholders
that the client substitutes with the dead player's and killer's names before compiling.
[LOCAL file] / [INFERRED substitution from our `chat_patterns.rs` tests and the placeholder doc]

Purpose: detect kill/death chat lines to play the configured kill sound and (with the
`target` capture) identify the victim/killer.

### 9.3 `user-message-patterns.json` (709 bytes)

A flat object `format name -> regex` with named groups:

| Key | Regex | Groups |
|---|---|---|
| `vanilla` | `^<(?<username>\w{3,16})> (?<contents>.*)$` | username, contents |
| `vanillaWhisper` | `^(?<username>\w{3,16}) whispers to you: (?<contents>.*)$` | username, contents |
| `hypixel` | `^(?<tag>Guild\|Party\|Co-op)?( > )?(?<lvl>[\{\[]\d{1,5}.?[}\]])? ?(?<rank>\[[\w\+]{3,10}])? (?<username>\w{3,16}) ?(?<guildRank>\[\w{1,10}])?: (?<contents>.*)$` | tag, lvl, rank, username, guildRank, contents |
| `hypixelWhisper` | `^(?<direction>From\|To) (?<rank>\[[\w\+]{3,10}])? (?<username>\w{3,16}): (?<contents>.*)$` | direction, rank, username, contents |
| `hypixelSkyBlock` | `^(?<lvl>\[\d{1,3}]) ?(?<emblem>.)? (?<rank>\[[\w\+]{3,10}])? (?<username>\w{3,16}): (?<contents>.*)$` | lvl, emblem, rank, username, contents |
| `hypixelPit` | `^(?<lvl>\[[IXVL]+-\d{1,3}[}\]])? ?(?<rank>\[[\w\+]{3,10}])? (?<username>\w{3,16}): (?<contents>.*)$` | lvl, rank, username, contents |

Purpose: split an incoming chat line into speaker and message across the vanilla, Hypixel,
SkyBlock and Pit formats. Features that key on "who said what" use these.

### 9.4 `vanilla_capes.json` (6,669 bytes)

An array of 51 objects:

```json
{"hash": "057a740cbd5923f07420337449689bad6b08905c", "name": "Home", "rarity": "COMMON"}
```

- `hash` is the 40-hex SHA-1 of the cape texture.
- `name` is the display name ("MineCon 2011", "Translator (Japanese)", "Mojang Studios", …).
- `rarity` is one of `COMMON` (12), `UNCOMMON` (6), `RARE` (5), `EPIC` (6), `LEGENDARY` (19),
  `MOJANG` (3).

Purpose: look up a vanilla cape texture hash and show its name and rarity in the cape
picker/tooltip. [LOCAL file] / [INFERRED use]

Duplicate names exist with different hashes (`Cobalt` appears twice), so the hash is the key.

---

## 10. Our delta

What this repo already has [LOCAL, `grep`]:

| Area | File | State |
|---|---|---|
| Waypoint store | `crates/ojbs-core/src/waypoints.rs` | full disk model (groups, colors, render config, BOM, atomic save, CRUD, chat dedupe) |
| Lunar waypoint import | `crates/ojbs-core/src/lunar_import.rs` | `waypoints.json` is parsed as our `WaypointStore` |
| Pattern engine | `crates/ojbs-core/src/chat_patterns.rs` | loads waypoint/kill-sound/user-message/profanity JSON, bounded regex subset, named groups |
| Chat coordinates | `crates/ojbs-agent/src/hooks.rs` (`extract_coords`) | mirrors both waypoint patterns in hand-written Rust |
| Apollo waypoints | `crates/ojbs-core/src/apollo.rs` (`ApolloWaypoints`, `ApolloWaypointSnapshot`) | codec + state machine + snapshot |
| Apollo team | `crates/ojbs-core/src/apollo/team.rs` | `TeamMember`, update/reset codecs |
| Apollo JSON | `crates/ojbs-agent/src/apollo_client.rs` | `@type`-driven JSON path for all waypoint messages |
| Command | `crates/ojbs-core/src/commands.rs` (`.waypoint add/remove/list`) | in-memory `Vec<(String,i32,i32,i32)>`, not the store |

What is missing, and where to add it:

1. **Runtime pattern loading.** `hooks.rs::extract_coords` hardcodes the two regexes. Load
   `waypoint-patterns.json` through `PatternSet` (`chat_patterns.rs` already accepts the flat
   map and auto-resolves `x/y/z`) and keep `extract_coords` as the fallback when the file is
   absent. Same for `kill-sound-chat-patterns.json` and `user-message-patterns.json` in the
   agent chat hook.
2. **Group and server-waypoint semantics in the store.** `waypoints.rs` has the `groups` map
   but no `add_group` / `update_group` / `delete_group(delete_members)` / `assign_group`, no
   duplicate check equivalent to `WaypointStore.method5` (name + server + world), and no
   removal guard for `unremovable` (Lunar's `forced`). Add them next to the existing CRUD.
   Bridge Apollo waypoints into the store (Lunar keeps them in one set with
   `handledByServer = true`; we keep `ApolloWaypoints` separate).
3. **`.lcwaypoint` import/export.** Add the `{"waypoints":…}` wrapper, clipboard round-trip and
   the `context` block to `waypoints.rs` (or a new `waypoint_io.rs`). The decoders
   (Skytils/ColeWeight first, then Badlion's binary pool) would live beside it.
4. **Data-file consumers.** `tier-tagger.json` and `vanilla_capes.json` are harvested but unused:
   `modules.rs` only names the Tier Tagger mod and `ojbs-accounts/src/skins.rs` only handles
   profile capes. Add `crates/ojbs-core/src/tiertagger.rs` (parse the four provider sections,
   resolve `{value,minVersion,orElse}` against the client version) and a cape-catalog parser in
   `skins.rs`.
5. **Waypoint manager UI.** `java/ojbs-helper/OjbsWorld.java` renders waypoints; there is no
   manager screen (`research/46-lunar-gap-register.md` lists it as partial). The Java-side
   helper needs list/add/edit/delete with colour, icon, visibility and dimension, backed by the
   store from (2).

---

## 11. Top-5 build order

| # | Build | Size | Why |
|---|---|---|---|
| 1 | Load `waypoint-patterns.json` via `PatternSet` in the agent chat hook, fallback to `extract_coords` | **S** | Removes a hardcoded duplicate; the engine and file format already exist |
| 2 | Group CRUD + duplicate/removal rules in `waypoints.rs`, and make `.waypoint` use `WaypointStore` | **S** | Closes the biggest store gap and the in-memory command stub in one pass |
| 3 | `.lcwaypoint` export/import + clipboard wrapper + Skytils/ColeWeight decoders | **M** | Matches Lunar's share format; Badlion's binary decoder can follow |
| 4 | `tier-tagger.json` and `vanilla_capes.json` catalogs (`tiertagger.rs`, `skins.rs`) | **M** | Harvested data with zero consumers today |
| 5 | Waypoint manager screen in the Java helper (groups, colour/icon/visibility/dimension) and Apollo→store bridge | **L** | Needs 2 and 3 first; the render pass already exists |

---

## 12. Uncertainties

- `WaypointStore.method19()` ends with `Waypoints.method33().method1("server", key)`; the
  replacement table was not decompiled in this pass, so whether it rewrites the raw IP into a
  display name is unproven. [INFERRED] it normalises the key only.
- `ColorOption`'s colour int is treated as ARGB everywhere, but the exact default (`0`) and how
  alpha is applied inside `method14(float)` were not fully traced.
- Group `dimension` and `type` exist in the real v44 file but not in the Reversal snapshot;
  they are most likely a newer serializer [INFERRED].
- The web UI code itself (HTML/JS) is not in the Reversal tree; only the Java callback surface
  is documented here.
