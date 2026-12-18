# ARCHITECT-CHECK — native JVMTI agent feasibility, 1.8.9 hook map, Lunar channel findings

Date: 2026-12-17. Scope: verify the planned `ojbs-launch` + Rust native agent (`-agentpath:`) architecture against
the local assets, map the vanilla 1.8.9 obfuscated classes needed for hooks, and report what Lunar's jars
actually contain. No files under `crates/` were modified. Scratch work:
`C:\Users\jpzan\AppData\Local\Temp\ojbs-architect-check\`.

Verdict: **the native-agent plan works as designed.** All required pieces were exercised on this machine
(bundled Zulu 17 JRE + official obfuscated 1.8.9 jar + Rust cdylib, zero external deps). The remaining risk is
in bytecode transformation/hook craft, not in the loading mechanism.

---

## 1. Native agent feasibility on the bundled Zulu 17 — VERIFIED

### JRE
`C:\Users\jpzan\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\`
- `bin\java.exe`, `bin\server\jvm.dll` (12,709,824 bytes), `bin\server\classes.jsa`.
- `release`: `IMPLEMENTOR="Azul Systems, Inc."`, `IMPLEMENTOR_VERSION="Zulu17.70+201-CA"`, `JAVA_VERSION="17.0.21.1"`,
  `MODULES` includes `java.instrument`, `jdk.jdwp.agent`. Full JRE (not a minimal jlink image).

### Probe agent (throwaway crate, `...\ojbs-architect-check\agent\`)
`Cargo.toml`: `[lib] crate-type = ["cdylib"]`, edition 2021, **no dependencies**, no build script.
`src/lib.rs`: `#[no_mangle] pub extern "system" fn Agent_OnLoad(vm: *mut c_void, options: *mut c_char, reserved: *mut c_void) -> i32`.

Build command (works as-is, no Developer Prompt needed — rustc found the MSVC linker itself; the BuildTools
`vcvars64.bat` path also works):
```
cd C:\Users\jpzan\AppData\Local\Temp\ojbs-architect-check\plainbuild
C:\Users\jpzan\.cargo\bin\cargo.exe build --release --offline
```
Output: `target\release\probe_agent.dll` (143,360 bytes). `dumpbin /exports`: `Agent_OnLoad`, `Agent_OnUnload`.
`dumpbin /dependents`: `KERNEL32.dll`, `ntdll.dll`, `VCRUNTIME140.dll`, `api-ms-win-core-synch-l1-2-0.dll`,
`api-ms-win-crt-{string,runtime,heap}-l1-1-0.dll`. `VCRUNTIME140.dll` ships in the JRE `bin\` and is already
loaded by the JVM. (A fully CRT-static DLL via `-C target-feature=+crt-static` was not tested; not required.)

`extern "system"` is correct for the x64 MSVC ABI; no `.def` file or linker flags were needed.

### Runtime proof 1 — `-agentpath` loads into the bundled JRE
```
<JRE>\bin\java.exe -agentpath:<...>\probe_agent.dll=hook -version
```
Output: `openjdk version "17.0.21.1" ... OpenJDK 64-Bit Server VM Zulu17.70+201-CA ...`, exit 0.
Agent log (env `OJBS_AGENT_LOG`):
```
=== Agent_OnLoad entered ===
options = "hook"
GetEnv(JVMTI 1.2) -> rc=0 env=...            (JVMTI_VERSION_1_2 = 0x30010200)
GetPotentialCapabilities -> rc=0 word0=0xffffffff word1=0x00000fff
can_generate_all_class_hook_events present = true
AddCapabilities(class hook) -> rc=0
GetLoadedClasses -> rc=112 count=0          (JVMTI_ERROR_NOT_AVAILABLE: not in live phase yet)
SetEventCallbacks(size=280) -> rc=0
SetEventNotificationMode(CLASS_FILE_LOAD_HOOK, ENABLE) -> rc=0
=== Agent_OnLoad returning JNI_OK ===
HOOK first classes: java/lang/invoke/StringConcatFactory (11731 bytes) ...
=== Agent_OnUnload: class_file_load_hook fired 12 times ===
```
No `-Xcheck:jni`, no `--add-opens`, no `--add-exports` were passed.

### Runtime proof 2 — the hook sees the real 1.8.9 `Minecraft` class
Compiled a 12-line Java probe with `jdk-21 ...\javac.exe --release 8` in package `probe` (needed: putting
classes in the default package alongside the signed 1.8.9 jar throws `SecurityException: signer information
does not match`), then ran:
```
<JRE>\bin\java.exe -agentpath:<...>\probe_agent.dll=hook -cp <1.8.9.jar>;<probe dir> probe.Probe
```
`Class.forName("ave"...)` succeeded and the hook log showed:
```
HOOK TARGET SEEN: ave (63236 bytes)
=== Agent_OnUnload: class_file_load_hook fired 811 times, target seen 1 times ===
```
Classes loaded by reflection in that run: `ave`, `bdb`, `bew`, `bet`, `adm`, `fy`, `gg`, `bcy`, `bfk`, `bhc`, `pk`.
(`ek` failed to load only because Netty was not on that test classpath.)

### JVMTI plumbing that was verified (JDK 8/17 headers in `C:\Users\jpzan\tools\jdk8\include\jvmti.h`)
- `jvmtiInterface_1_` and `jvmtiEventCallbacks` are pure pointer tables; array index = header slot number − 1
  (`jvmtiInterface_1_`: 1-based slot N), and for callbacks index = event number − 50 (struct starts at event 50 `VM_INIT`).
  Verified indices used: `SetEventNotificationMode`=1, `Deallocate`=46, `GetClassSignature`=47,
  `GetLoadedClasses`=77, `SetEventCallbacks`=121, `GetPotentialCapabilities`=139, `AddCapabilities`=141.
  (Untested but by the same numbering: `RetransformClasses` = index 151; `DisposeEnvironment` = 126.)
- `jvmtiCapabilities` on JDK 8..17 is a bitfield array; `can_generate_all_class_hook_events` = bit 26 of word 0
  (0x04000000). `AddCapabilities` with that single bit returned JNI_OK on Zulu 17.
- `jvmtiEventCallbacks` size passed: 280 bytes (35 pointer slots, events 50..84). That is the JDK 8..17 size.
  JDK 21 added events (virtual threads) and its struct is larger — size the struct from the target JDK header.
- `JVMTI_EVENT_CLASS_FILE_LOAD_HOOK` = 54; `JVMTI_ENABLE` = 1.
- `JavaVM` vtable (JNIInvokeInterface): GetEnv is slot 6; JNIEnv* is not needed for the JVMTI path.

### Limits found
- `GetLoadedClasses` called inside `Agent_OnLoad` returns `JVMTI_ERROR_NOT_AVAILABLE` (112). It only works in the
  live phase — enable `JVMTI_EVENT_VM_INIT` and call it from the callback if you need the class list, or skip it.
- `Agent_OnUnload` is called on VM exit for `-agentpath` (observed).
- `Agent_OnAttach` / late attach was not tested; only startup `-agentpath`.

---

## 2. Vanilla 1.8.9 hook map (official obfuscated jar)

`C:\Users\jpzan\AppData\Roaming\.minecraft\versions\1.8.9\1.8.9.jar`: 5,597 members, **2,507 classes**,
class file major 50, `packages`: `<default>` 2,474, `net.minecraft.realms` 25, `net.minecraft.server` 4,
`net.minecraft.client.main` 3, `net.minecraft.client` 1. So `ave` is in the default package.
Jar is signed (see probe gotcha above). Tools used: `ojbs-decomp` (`stat`/`list`/`json`) for the class index,
`jdk-21 javap -p -c` for constant-pool-resolved disassembly.

### 2.1 Client / lifecycle

Entry from `net.minecraft.client.main.Main.main`: builds `bao` (GameConfiguration) then
`new ave(bao); ave.a();` → `ave` is `Minecraft`, `ave.a()` is `run()`.

| Obfuscated | Role | Evidence |
|---|---|---|
| `ave` (implements `od`, `os`) | `net.minecraft.client.Minecraft` | instantiated in `Main.main` (`invokespecial ave."<init>":(Lbao;)V`, then `invokevirtual ave.a`) |
| `ave.a()` | `run()` | sets running flag, `invokespecial am()` (`startGame`, throws LWJGLException/IOException), loop calls `av()`, exit path calls `g()` |
| `ave.am()` | `startGame()` | throws `LWJGLException, IOException`, called from `a()` |
| `ave.av()` `private void` | `runGameLoop()` | profiler sections `root`, `tick`, `preRenderErrors`, `sound`, `render`; calls `s()`; calls `bfl.E()` / `bfl.m(int)` (RenderHelper); `bfw.a(boolean)` |
| `ave.s()` `public void` | `runTick()` | called once per loop iteration from `av()` right after the tick-timer field `avl.b`, before profiler section `preRenderErrors` |
| `ave.g()` `public void` | `shutdown()` | called on the normal exit path of `a()` (and in catch paths) |
| `ave.l()` `private void` | exception-path cleanup (freeMemory / crash report; exact MCP name not confirmed) | called from catch blocks in `a()` |
| `ave.A()` `public static ave` | `Minecraft.getMinecraft()` | static accessor returning the singleton field |
| `ave.u()` `public bcy` | `getNetHandler()` (NetHandlerPlayClient) | in `Main.main` chain / matches `bcy` |
| `ave` fields | `bdb f` = theWorld (WorldClient), `bew h` = thePlayer (EntityPlayerSP), `pk i` = an Entity (renderViewEntity per shape), `pk ad` = an Entity (pointedEntity per shape), `axu m` = currentScreen, `bfk o` = entityRenderer, `bfr g` = renderGlobal, `bda c` = PlayerControllerMP | field descriptors from `ojbs-decomp json`; roles from MCP 1.8.9 field order (types verified, field-role naming inferred) |
| `bda` | `PlayerControllerMP` (has `ave` and `bcy` refs) | header + fields |
| `net.minecraft.client.main.Main` | entry point; `main(String[])` 454 insns | un-obfuscated |
| `net.minecraft.client.ClientBrandRetriever` | un-obfuscated helper | `list` |

### 2.2 World / player

| Obfuscated | Role | Evidence |
|---|---|---|
| `adm` | `World` (abstract, `List<pk> loadedEntityList`-shaped field `f`) | `bdb extends adm` |
| `bdb` | `WorldClient` | `extends adm`; field `bcy a` = netHandler; referenced as `ave.f` |
| `pk` | `Entity` (abstract; implements `m` = ICommandSender; `UUID`, `World o`, pos `p..w` doubles) | header/fields |
| `bet` | `EntityPlayer` (`extends wn`) | header |
| `bew` | `EntityPlayerSP` (`extends bet`; `bcy a`, `nb bJ`) | header; `ave.h` |
| `wn` | `EntityLivingBase` | `bet extends wn` |
| `axu` | `GuiScreen` (abstract; `extends avp implements awx`) | `bcy` field `axu e` (guiScreenServer); `ave.m` |

### 2.3 Network / packets (chat + custom payload)

| Obfuscated | Role | Evidence |
|---|---|---|
| `ff` | `Packet<T extends ep>` interface: `a(em)` readPacketData, `b(em)` writePacketData, `a(T)` processPacket | `javap ff` |
| `em` | `PacketBuffer` (`extends io.netty.buffer.ByteBuf`, wraps `ByteBuf a`) | `javap em` |
| `ek` | `NetworkManager` (`extends io.netty.channel.SimpleChannelInboundHandler<ff>`, static Logger + Markers, `AttributeKey<el> c`, contains `channelRead0`) | `javap ek`; string scan hit `channelRead0` in `ek` |
| `ll` | `NetworkSystem` (static `NioEventLoopGroup`/`EpollEventLoopGroup`/`LocalEventLoopGroup`; contains pipeline names `packet_handler`, `splitter`, `prepender`) | `javap ll`; string scan |
| `bcy` | `NetHandlerPlayClient` (`implements fj`; fields `ek c` netManager, `GameProfile d`, `axu e` guiScreenServer, `ave f`, `bdb g`, `Map<UUID,bdc> i`; `public ek a()` getNetworkManager) | `javap bcy` |
| `fj` | `INetHandlerPlayClient` (clientbound packet handler interface, `extends ep`) | `javap fj` |
| `ic` | `INetHandlerPlayServer` (serverbound) | `im implements ff<ic>`; `lm implements ic` |
| `lm` | `NetHandlerPlayServer` (fields `ek a`, `MinecraftServer d`, `lf b`; contains `MC|BEdit`) | `javap lm` + string scan |
| `fy` | **`S02PacketChat`** (clientbound chat): `implements ff<fj>`, fields `eu a` (IChatComponent), `byte b` (type) | `javap fy`; `eu implements Iterable<eu>` = IChatComponent |
| `eu` | `IChatComponent` | `javap eu` |
| `gg` | **`S3FPacketCustomPayload`** (clientbound): fields `String a` (channel), `em b` (PacketBuffer data); ctor `(String, em)` | `javap gg` |
| `im` | **`C17PacketCustomPayload`** (serverbound, for sending): fields `String a` (channel), `em b` (data); ctor `(String, em)` | `javap im` (`implements ff<ic>`) |

Entry points to hook inside `bcy` (all named `a`; descriptors disambiguate):
- `public void a(fy)` — **inbound chat** (handleChat)
- `public void a(gg)` — **inbound custom payload** (handleCustomPayload; compares channel name against `MC|Brand`, other `MC|*` strings live here)
- `public void a(ff)` — the generic queue-send (`addToSendQueue`) overload; use for **sending** `im` (`C17PacketCustomPayload`) frames to register channels or talk to a server plugin channel
- `public ek a()` — `getNetworkManager()`

### 2.4 Plugin channel registration
Scanned all 5,597 members of `1.8.9.jar` for `REGISTER`, `UNREGISTER`, `FML|HS`, `FML|`, `MC|Brand`, `MC|BEdit`,
`custom_payload`, `channelRead0`, `packet_handler`, `splitter`, `prepender`:
- Only hits: `MC|BEdit` in `ayo` (GuiScreenBook, `extends axu`), `lm` (NetHandlerPlayServer), `lx`; `MC|Brand` in
  `bcy`, `lx`; `channelRead0` in `bdg$2$1`/`ek`; pipeline strings in `ek`, `ll`.
- **No `REGISTER`, `UNREGISTER` or `FML` strings exist in vanilla 1.8.9.** Vanilla has no plugin-channel
  registration path. If the agent needs to register a channel it must send it itself:
  `new im("REGISTER", buf)` → `bcy.a(ff)` (or `ek` directly). The `MC|Brand` branch in `bcy.a(gg)` is the only
  vanilla custom-payload consumer, and it only replies with brand.
- FML/Forge registration strings only exist in the Lunar jars (`REGISTER` in `legacy-...jar`, see §3).

### 2.5 World-to-screen inputs

| Obfuscated | Role | Evidence |
|---|---|---|
| `bfk` | `EntityRenderer` (implements `bnj`) | `ave.o` (`private bfk o`) |
| `bfr` | `RenderGlobal` (holds `List<bfr$a>`, `Set<akw>`, `bga` ViewFrustum, render lists, 6 doubles) | `ave.g`; fields shape |
| `bhc` | **`ActiveRenderInfo`**: static `double b,c,d` = posX/Y/Z, static `pk g` = viewEntity, static `adm f` = world, static `float h,i` | `index` query for classes with ≥2 static doubles + `javap bhc` |
| `biu` | **`RenderManager`** (instance doubles `o,p,q` + `h,i,j` = renderPos*/viewerPos*, `Map k,l`, `bmj a`, `adm b`) | field shape |
| `bfl` | `RenderHelper` (static `E()`, `m(int)` used in `runGameLoop`) | `ave.txt` calls |
| `arg` | `Frustum` (`double[25] a`, `double[26] g,h`) | index query |
| `afh` | `AxisAlignedBB`-like (6 doubles B..G, `Lafh$b` fields) | index query (likely AABB) |
| `ayd` / `auh` / `avh` / `avf` / `avi` / `avn` | other `Minecraft` fields (guiAchievement, etc.) | not investigated |

Not verified: which `Minecraft` field (`ave.*`) actually holds the `RenderManager` instance; the class above is
identified by shape only.

---

## 3. Lunar findings

### 3.1 What `lunar-platform-mappings-v1_8.jar` is — NOT a name map
`ojbs-decomp stat`: 384 members, 23 classes. Raw zip entries: 23 `com.moonsworth.ichor.merge.*` shim classes
(AuthlibLegacyFabric, Sodium, IrisShaders, Vulkanmod, … each < 3 KB) plus **361 resources** under
`META-INF/lunar-inflight-mc/`:

> Corrected: `research/19-lunar-platform-mappings.md` shows 309 of the 384 entries are binary `.kin`
> mapping payloads (MCP/SRG/obf and merged-runtime names for 1.8.9), not just scope indexes. The
> bullet list below is the shallow read from this report's date.
- `<feature>/scope.txt` for ~55 features (`eventchat`, `eventplayer`, `eventrender`, `eventserver`, `eventworld`,
  `extforge`, `extoptifine`, `featureapollo`, `featureapolloserverrule`, `featurecosmetics`, `featurehudcaching`,
  `featurehypixel`, `featureoptimizations`, `featureoptions`, `libcore`, `libbridgeimpl`, …)
- `lunar-inflight-mc.kin-index` (18,432 bytes, binary), `lunar-inflight-mc.modules` (702 bytes).

Each `scope.txt` is a plain list of **obfuscated Lunar class paths** (`com/moonsworth/lunar/<random-looking>/…`)
that the feature touches. Example `featureapollo/scope.txt`: 50+ lines like
`com/moonsworth/lunar/cmnuokllkrlosk/tgortigbftbcst/iphbaoijskcqkw/…`. There is **no readable member-name
mapping** in this jar. It is useful only as a feature→class index for for a deobfuscation effort.

### 3.2 `lunar.jar` shape
`lunar.jar` = 20,893 entries, **19,465 classes**. Two layers:
- **Readable (not obfuscated):** `com.lunarclient.apollo.*` (Apollo API, module definitions, protobuf message
  classes), `com.lunarclient.dfu.*`.
- **Obfuscated:** `com.moonsworth.lunar.client.*`, `com.moonsworth.lunar.apollo.*`, etc.
`legacy-0.1.0-SNAPSHOT-all-nomappings.jar` = 5,601 entries, 4,714 classes, same mixed pattern.

So `lunar.jar` is *not* a deobfuscated game jar — it is Lunar's own client code, readable only where it ships
un-obfuscated API/protobuf classes.

### 3.3 Channels, waypoints and `/f rally`
String scan of `lunar.jar` (19,465 classes) and `legacy-…jar` for `lunar:`, `apollo`, `apollo:json`, `lunarclient:`,
`/lc_`, `waypoint`, `Waypoint`, `teamview`, `rally`, `Rally`, `REGISTER`, `waypoint-patterns`:

| Literal | Where (class) | Meaning |
|---|---|---|
| `lunar:apollo` | `com.moonsworth.lunar.client.knhbakrabtjpmx.jfsirfzndwwttr` (Apollo module manager / plugin message handler, uses `com.google.protobuf.TypeRegistry`, `JsonFormat`) | main Apollo plugin channel (clientbound module payloads) |
| `apollo:json` | same class | Apollo JSON variant channel |
| `lunarclient:pm` | same class | Lunar client plugin message channel |
| `lunarclient:` (prefix) | `com.moonsworth.lunar.client.{nmdiuynbtceezw, onhbhmvgdlusaw.ssjkmhglnxnvhc, util.yuwbictomkpqsz, vlspwwxersubbc.mobdkczbazfcjd, vlspwwxersubbc.ovgjspnoepvruf}` ; `…vlspwwxersubbc.ovgjspnoepvruf` also has `apollo:json` | other Lunar channels / handshake |
| `waypoint-patterns.json`, `waypoints.json`, `/lc_waypoint_chat` | `com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.qjiwccushmvpvl` (waypoint store; `waypoints.json` per-server/per-world `server`/`loadedWorld` structure, ids/names/isLegacyWaypoint) | loads the regex file and persists user waypoints |
| `REGISTER` | legacy jar `com.moonsworth.lunar.dqzijt…` (4 classes) and `com.moonsworth.lunar.wokwxkjv…` (1 class) | Lunar registers plugin channels itself |

Readable Apollo waypoint API (in `lunar.jar`):
- `com.lunarclient.apollo.module.waypoint.WaypointModule` / `WaypointModuleImpl` — methods
  `displayWaypoint(Recipients, Waypoint)`, `removeWaypoint(Recipients, String|Waypoint)`,
  `resetWaypoints(Recipients)`, `showWaypoint(Recipients, String)`, `hideWaypoint(Recipients, String)`.
- `com.lunarclient.apollo.waypoint.v1.*` protobuf: `DisplayWaypointMessage`, `ShowWaypointMessage`,
  `HideWaypointMessage`, `RemoveWaypointMessage`, `ResetWaypointsMessage`, `WaypointTextStyle`, `SchemaProto`.
  These are the wire shapes sent over the Apollo channel.
- `com.lunarclient.apollo.mods.impl.ModWaypoints` options: `ADD_WAYPOINTS_FROM_CHAT`, `ADD_FROM_CHAT`,
  `WAYPOINT_BEAMS`, `BOX_BORDER`, `SHOW_ICONS`, `DEATH_WAYPOINT`, `HIGHLIGHT_WAYPOINT_BLOCK`,
  `ONLY_SHOW_WHEN_LOOKING_NEAR`, … with description strings ("Allows you to click coordinates in chat and create a
  new waypoint from them").
- `com.lunarclient.apollo.mods.Mods` lists `Waypoint` and `TeamView`; `com.lunarclient.apollo.mods.impl.ModTeamView`.

Waypoint patterns (`C:\Users\jpzan\.lunarclient\offline\multiver\waypoint-patterns.json`, 191 bytes):
```json
{
  "coordinates": "(?:X: ?)?(?<x>(?:-|)[0-9.]+),? (?:Y: ?)?(?<y>(?:-|)[0-9.]+),? (?:Z: ?)?(?<z>(?:-|)[0-9.]+)",
  "hcf": "\\[(?<x>(?:-|)[0-9.]*), (?<y>(?:-|)[0-9.]*), (?<z>(?:-|)[0-9.]*)]"
}
```
`hypixel\teamview.json` is a gametype allow/blacklist for the TeamView mod; `hypixel\bedwars.json`,
`hypixel\quickplay.json` are Hypixel game data. None of them mention `rally`.

**`/f rally` result: not a channel and not a special case.** There are **zero** occurrences of `rally` or `Rally`
in `lunar.jar` or `legacy-…jar`. Lunar's `ADD_WAYPOINTS_FROM_CHAT` works by matching **chat text** against
`waypoint-patterns.json` (generic coordinate regexes), which is exactly what a `/f rally` style chat line
(`X: n, Y: n, Z: n` or `[x, y, z]`) is engineered to match. The waypoint is then stored locally
(`waypoints.json`) and/or driven through Apollo `WaypointModule`. So for the Rust agent the waypoint path is:
**hook `bcy.a(fy)` (S02PacketChat) → get `fy.a` (IChatComponent) → `getUnformattedText`/`getFormattedText` →
run the two regexes → waypoint.** No client→server plugin channel is needed for chat-derived waypoints.
Sending/displaying them the way Lunar does uses the `lunar:apollo` channel with protobuf `DisplayWaypointMessage`
(only relevant if you also want to feed Lunar's renderer; the Rust agent would render its own).

---

## 4. Run-path pitfalls

1. **Agent placement.** `ojbs-launch` already supports `agent_path` and `agent_options` and emits
   `-agentpath:<path>` (and `=<options>`) among the JVM args **before** `-cp` (`crates/ojbs-launch/src/launch.rs:294-309`).
   That is correct. The path is split on `=`, so an install path containing `=` would break the arg; avoid or quote.
2. **`Agent_OnLoad` timing.** It runs on the main thread during VM init, before `Main` and before application
   classes are loaded. Do not `FindClass` Minecraft classes there. Confirmed limits: `GetLoadedClasses` returns 112
   at this point. Register for `JVMTI_EVENT_VM_INIT` (`SetEventNotificationMode(ENABLE, 50, null)`) and do
   class lookups / JNI work in the callback (it receives `JNIEnv*`), or simply wait for
   `ClassFileLoadHook` to see the class you want. `Agent_OnLoad` itself must only acquire the JVMTI env,
   add capabilities and enable the hook.
3. **No Java helper classes needed, and none were used.** The probe is a pure native cdylib; `-agentpath` vs
   `-javaagent` only matters if you want a Java `premain`/`Instrumentation` — you don't. Everything (hook, patch,
   JNI callbacks into the game) is reachable from native code.
4. **No `--add-opens`/`--add-exports` needed** for the JVMTI/JNI path (direct native access, no reflection into
   JDK internals). The launcher passes none and 1.8.9 boots on the bundled JRE. If the agent later injects
   bytecode that does core reflection (e.g. on `java.lang`/`ClassLoader`), that code would need `--add-opens`
   for JDK 17; direct JNI does not.
5. **ClassFileLoadHook mechanics to respect:**
   - The `name` argument is the internal name (`ave`, not `ave`-with-dots); `class_being_redefined` is null on
     initial load.
   - To rewrite: allocate `new_class_data` with JVMTI `Allocate` (index 45) and set `*new_class_data_len`;
     the VM frees it. Do not return your own buffer.
   - Do not call JNI/alloc-heavy code recklessly; the callback runs inside class loading (the probe wrote to a
     file and returned untouched, which is the safe shape for a "snoop" mode).
   - `can_generate_all_class_hook_events` (bit 26 of `capabilities[0]`) was granted and is enough for initial
     loads. To re-transform an already-loaded class later you also need `can_retransform_classes` and
     `RetransformClasses` (untested here; index 151 per header numbering).
   - Only one agent should be the transformer; if Lunar's own agent is ever co-loaded it will also hook these
     classes.
6. **Signed jar gotcha (harness only).** Mixing your own test classes into the default package with the signed
   1.8.9 jar throws `SecurityException: class ... signer information does not match`. Put any test harness class in
   its own package. This does not affect the agent DLL.
7. **JDK 17 vs 8 differences to keep in mind.** `jvmtiEventCallbacks` struct size is 280 on JDK 8..17 (JDK 21+ is
   larger). `jvmtiCapabilities` word layout is the JDK 8..17 one. Class file version 50 (Java 6) verifies fine on 17.
8. **Not verified:** full game launch with the agent attached (would open a game window; the launcher smoke test
   by the other engineer is the reference for the 1.8.9 run itself); `-Xcheck:jni` run; `crt-static` build;
   late attach (`Agent_OnAttach`); `RetransformClasses`.

---

## 5. Recommendations for the Rust agent implementer

1. **Shape:** one cdylib crate `ojbs-agent` (crate-type `["cdylib"]`), zero external dependencies. Export
   `Agent_OnLoad(vm, options, reserved) -> jint` and (optionally) `Agent_OnUnload(vm)`. `extern "system"`,
   `#[no_mangle]`. Cargo `--release --offline` builds with no env setup on this machine.
2. **Bring your own JVMTI FFI** (no jni/jvmti-sys crates needed offline): `JavaVM` → `GetEnv` (vtable slot 6,
   `0x30010200`) → `jvmtiEnv` interface table; use `table[index]` with the 1-based slot numbers from `jvmti.h`.
   Constants confirmed: `GetPotentialCapabilities` 139, `AddCapabilities` 141, `SetEventCallbacks` 121,
   `SetEventNotificationMode` 1, `GetLoadedClasses` 77, `GetClassSignature` 47, `Deallocate` 46,
   `JVMTI_EVENT_CLASS_FILE_LOAD_HOOK` 54, `JVMTI_EVENT_VM_INIT` 50, `JVMTI_ENABLE` 1.
3. **Capabilities:** `caps[0] |= 1 << 26` (`can_generate_all_class_hook_events`) → `AddCapabilities`.
   Register `ClassFileLoadHook` at callback slot 4 (`JVMtiEventCallbacks` array indexed by `event - 50`), pass size 280,
   then `SetEventNotificationMode(ENABLE, 54, null)`.
4. **First hook targets (all verified names):**
   - `ave` → method `s` descriptor `()V` (tick) and/or `av` `()V` (game loop), `a` `()V` (run), `g` `()V` (shutdown).
   - `bcy` → `a` `(Lfy;)V` (chat inbound), `a` `(Lgg;)V` (custom payload inbound),
     `a` `(Lff;)V` (queue outbound packet — for `im` REGISTER / custom payload sends).
   - `bfk` (EntityRenderer) if you need in-world rendering hooks; `bhc` (ActiveRenderInfo) and `biu` (RenderManager)
     for camera/projection data feeding world-to-screen.
   - `bhc` static fields: `b,c,d` = posX/Y/Z (doubles), `g` = viewEntity (`pk`), `f` = world (`adm`).
5. **Bytecode transformation:** patch the target method's entry to `invokestatic` a native method registered
   from `Agent_OnLoad` (or via `RegisterNatives` on a class once loaded), keeping stack map frames valid. Work on
   the class bytes inside the hook; cache transformed bytes per class name to avoid double-patching.
   For a first milestone just **snoop** (log class name + bytes, return unchanged) exactly like the probe did —
   that path is proven here.
6. **Chat → waypoint pipeline for `/f rally`:** hook `bcy.a(fy)`; read `fy.a` (`eu`), call
   `getUnformattedText`-equivalent (check `eu` interface methods; `b()` exists), apply the two regexes from
   `waypoint-patterns.json` (the `coordinates` one matches `X: n, Y: n, Z: n`), then feed your own waypoint store
   (`%APPDATA%`-side config). No plugin channel required. TeamView/waypoint UI/hypixel metadata is in
   `lunar-platform-mappings` and `hypixel\*.json` if you want parity later.
7. **Channels to know about if you ever speak Lunar's protocol:** `lunar:apollo` (protobuf, message types in
   `com.lunarclient.apollo.waypoint.v1.*`), `apollo:json`, `lunarclient:pm`. Vanilla 1.8.9 needs the agent to
   send `C17PacketCustomPayload("REGISTER", …)` itself.

---

## 6. Quick reference — files used
- Bundled JRE: `C:\Users\jpzan\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\`
- 1.8.9 jar: `C:\Users\jpzan\AppData\Roaming\.minecraft\versions\1.8.9\1.8.9.jar`
- Lunar: `C:\Users\jpzan\.lunarclient\offline\multiver\{lunar.jar, legacy-0.1.0-SNAPSHOT-all-nomappings.jar, lunar-platform-mappings-v1_8.jar, waypoint-patterns.json, hypixel\teamview.json}`
- Headers: `C:\Users\jpzan\tools\jdk8\include\{jni.h, jvmti.h}`, `C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\{javac.exe, javap.exe}`
- Probe crate + logs: `C:\Users\jpzan\AppData\Local\Temp\ojbs-architect-check\{agent\, plainbuild\, probe\, probe-version.log, probe-game.log, index189.json, ave.txt, bcy.txt, lunar-scan*.txt, legacy-scan.txt}`

## 7. Addendum — verified after this report (agent implementation, same day)

- Full game launch with `ojbs_agent.dll` attached works: `ojbs-launch launch --agent <dll>`
  booted Minecraft 1.8.9, class-file-load hooks saw/dumped/parsed the real classes
  (`net/minecraft/client/main/Main`, `MinecraftServer`, …), and `ClassPrepare` + breakpoint on
  `ave.s()V` armed and fired at 20 ticks/s (`tick #20..#240`, no crash, clean kill).
- `bcy` (NetHandlerPlayClient) is loaded lazily — its chat/payload breakpoints arm on first
  world/server join, not at the title screen.
- Breakpoint hook reading verified end-to-end with a default-package Java harness exposing the
  exact obfuscated names (`bcy.a(Lfy;)V`, `bcy.a(Lgg;)V`, `bcy.a(Lff;)V`, `fy.a:Leu;`, `gg/im.a/b`,
  `eu.c()`): chat text extracted, `X: -123, Y: 64, Z: 456` and `[100, 64, -200]` parsed as
  waypoints, `payload-in channel=lunar:apollo bytes=42`, `payload-out channel=REGISTER bytes=9`,
  clean `VM exiting` counters.
- Extra capabilities required for hooks: `can_generate_breakpoint_events` and
  `can_access_local_variables` in addition to `can_generate_all_class_hook_events` (all granted
  on Zulu 17).
- The launcher now also auto-installs Mojang `jre-legacy` (Java 8) from Mojang's runtime index
  when no Java is found (verified: 192 files, 143 MB, manifest SHA-1/size checked). `JAVA_HOME`
  was found on this machine (`C:\Users\jpzan\tools\jdk-21.0.12.1+1`), so a runtime is present
  locally without downloading.
- Agent options use `,` as the option separator on the command line; list values such as hooks
  use `|` or `+` (`hooks=chat|payload|send|tick`).

## 8. Addendum — live telemetry field map (state snapshot, verified)

`GameState` (`crates/ojbs-core/src/game_state.rs`) is written by the agent tick hook
(`ave.s()V` → `on_tick` → `read_game_state`) to `state=<file>` every 2nd tick (~10 Hz), atomically
via temp sibling + rename on a background writer thread (`StateJob` channel, `flush_state` on
unload). The HUD reads it at most every 100 ms (`--state`, default `%APPDATA%\ojbs\state.json`).

Verified against `1.8.9.jar` with `javap -p -c` and exercised end-to-end with a default-package
harness exposing the exact obfuscated names (state JSON matched every field):

| Class.member | Type / call | Role | Snapshot field |
|---|---|---|---|
| `ave.ao` | static `I` (`getstatic`) | debug FPS counter (`%d fps` debug string) | `fps` |
| `ave.Q` | `bde` | current `ServerData` (null in singleplayer) | — |
| `bde.b` | `String` | server IP (`host:port`) | `server` |
| `bde.e` | `J` | ping ms (long) | `ping` (-1 if null/out of range) |
| `ave.h` | `bew` | `EntityPlayerSP` local player | `in_game` (false if null) |
| `pk.p/q/r` | `D` | posX/Y/Z (declared on `pk` = `Entity`) | `x`, `y`, `z` |
| `pk.y/z` | `F` | yaw / pitch (declared on `pk` = `Entity`) | `yaw`, `pitch` |
| `pr.bn()` | `()F` | health (`EntityLivingBase.getHealth`) | `health` |
| `wn.bB` / `wn.bC` | `I` | experience level / total (`XpLevel`/`XpTotal` NBT names) | `xp_level`, `xp_total` |
| `wn.bD` | `F` | experience progress 0..1 (`XpP` NBT name) | `xp_progress` |
| `wn.bY()` | `()F` | non-null armor slots / `wm.b` length | `armor` (0.0..1.0) |
| `wn.bl` | `xg` (protected; getter `wn.cl()Lxg;`) | `FoodStats` | — |
| `xg.a` / `xg.b` | `I` / `F` | food level (default 20) / saturation (default 5.0) | `food`, `saturation` |
| `pr.bl()` | `()Ljava/util/Collection;` | active `pf` potion effects map values | `effects` |
| `pf.a()/b()/c()` | `()I` | potion id / duration ticks / amplifier | `effects[i].{id,duration,amplifier}` |
| `ave.f` | `bdb` | `WorldClient` | — |
| `adm.t` | `anm` | `WorldProvider` | — |
| `anm.q()` | `()I` | dimension id (-1 nether, 0 overworld, 1 end) | `dimension` |
| `adm.x` | `ato` | `WorldInfo` | — |
| `ato.k()` | `()Ljava/lang/String;` | world/level name (`n` field) | `world` |
| `ato.g()` | `()J` | total world time in ticks (`WorldInfo.totalTime`; 24000 ticks/day) | `day` (`total / 24000 + 1`) |
| `java.lang.Runtime.getRuntime()` | static `()Ljava/lang/Runtime;` | JVM runtime singleton | — |
| `Runtime.totalMemory()/freeMemory()` | `()J` | heap committed / unused bytes | `memory_used_mb` (`(total - free) / 1 MiB`) |
| `Runtime.maxMemory()` | `()J` | heap ceiling (falls back to `totalMemory()`) | `memory_total_mb` |

Notes:
- JNI `GetFieldID` / `GetMethodID` on the runtime class (`bew`) resolves inherited members (`pk`,
  `pr`, `wn` fields/methods), so only `ave`'s fields use `ave`'s own class.
- `wn.a` / `wn.co()` is `yd` (ender chest inventory, `extends oq`), **not** FoodStats; the
  FoodStats object is `wn.bl` (`xg`) reached through `wn.cl()`.
- `wn.bl()` returns the live `Collection<pf>` (`activePotionsMap.values()`); the agent calls
  `toArray()`, caps the copy at 32 entries, reads each `pf` via its getters, and deletes every
  local ref plus clears exceptions between calls.
- Potion ids → names (`potion_name`) and `M:SS` / Roman formatting live in `ojbs-core`
  (`PotionEffect::{name, remaining_text, level_text, label}`).
- Harness: `%TEMP%\ojbs-state-harness` (`ave`, `bde`, `bew`, `bdb`, `anm`, `ato`, `xg`, `pf`,
  `Harness`); run with
  `java -agentpath:<dll>=state=<file>,hooks=none -cp <dir> Harness` and compare `state.json`.

## 9. Addendum — Lunar launcher settings and window arguments

`ojbs-launch` reads the official launcher's `%APPDATA%\.lunarclient\settings\launcher.json`
with a tolerant parser (`crates/ojbs-launch/src/profile.rs`):

| JSON path | Type | Used as |
|---|---|---|
| `settings.allocatedMemory` | number (MB, int or float) or numeric string | default `-Xmx` (`3072M`) when `--xmx` is absent |
| `settings.gameDirectory` | string path | default working dir / `--gameDir` when `--game-dir` is absent **and** `--mc-root` is still the default |

`--width <px>`, `--height <px>` and `--fullscreen` are appended after the manifest's
`minecraftArguments`; 1.8.9's `net.minecraft.client.main.Main` parses those flags directly
(verified with `javap` against `1.8.9.jar`), so no `options.txt` rewrite is needed. Zero sizes
are dropped. The `plan` output gains `heap` and `window` lines naming the source of each value.

## 10. Addendum — Apollo codec, Route A cosmetics, frame hook helper, launcher GUI

### 10.1 Apollo codec (`crates/ojbs-core/src/apollo.rs` + `apollo/*.rs`)
- Sources: official BSR `buf.build/lunarclient/apollo` (60 protos vendored at `research/apollo/protos`), descriptors 0-diff vs `apollo-protos 0.2.10`, fixtures at `research/apollo/fixtures.json`. Full dossier: `research/03-apollo-protos.md`.
- Framing: `lunar:apollo` = bare serialized `google.protobuf.Any` (field 1 `type_url` `type.googleapis.com/<full name>`, field 2 `value`); `apollo:json` = UTF-8 JSON object with top-level `"@type"` + snake_case fields (client replies on whichever channel it last received).
- Legacy API preserved: `decode_any`/`encode_any`/`ApolloMessage`/`ApolloWaypoints` cover waypoints only, with `JAVA_DISPLAY` fixture byte-identity. Extended API: `ApolloAnyMessage`, `decode_any_ext`, `encode_any_ext`, `encode_any_envelope`; raw `decode_*`/`encode_*` per message.
- Modules implemented with exact field numbers: beam (Display/Remove/Reset), border (+Cuboid2D), cooldown (+Duration/Icon/CooldownStyle), notification, title (+Component/TitleType), configurable (`OverrideConfigurableSettingsMessage` + `ConfigurableSettings` oneof + `map<string, google.protobuf::Value>`), team (TeamMember/Uuid/Location/Color), staffmod (`EnableStaffModsMessage`/`DisableStaffModsMessage`), cosmetic (9 NPC cosmetic/emote/spray messages, `Cosmetic` options oneof Hat/Cloak/Pet/Body, `Emote{id,metadata}`, Direction, Duration), player (`UpdatePlayerWorldMessage`, `PlayerHandshakeMessage` + `for_1_8_9()`).
- Wire primitives: varint (10-byte max), zigzag sint32, fixed32/fixed64 float/double, length-delimited, packed/unpacked repeated, enum-as-int32, map entries, oneof, `Duration`, `Value`/`ListValue`/`Struct`; bounds `MAX_MESSAGE_BYTES` 1 MiB, `MAX_REPEATED_ITEMS = 16_384`, `MAX_DEPTH = 32`; unknown fields skipped, malformed input fails closed.
- Fixtures: 8/9 official Any fixtures (waypoint, beam, border, cooldown, notification, title, team, spray) re-encode byte-identically; `OverrideConfigurableSettingsMessage` decodes equal + same length but map-entry order is sorted (`BTreeMap`) vs Java insertion order.
- Agent side (`crates/ojbs-agent/src/apollo_client.rs`): `REGISTER` payload NUL-separated (`lunar:apollo\0apollo:json\0lunarclient:pm`, 39 bytes) — note REGISTER uses NUL separators (vanilla + Lunar `PluginMessageHandler` split on `\u0000`), not commas; `PlayerHandshakeMessage` Any 106 bytes byte-identical to real `lunar.jar` output; sent on outbound `MC|Brand` (once per join, resetting the handshake latch) and on inbound server `REGISTER` containing any of the three channels; `apollo:json` inbound logs `@type`.

### 10.2 Route A cosmetics (`crates/ojbs-core/src/cosmetics.rs`, `crates/ojbs-cosmetics`)
- Public API: `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` — no auth, 60 s cache, 429 `RATE_LIMITED` (per-IP limit unpublished), 404/`{"user":null}` = no Lunar user. Response: `user{uuid, username, rank{id,name,colorHex}, logoColorHex, lunarPlusColorHex|null, equippedBadge{id,name,imageUrl}|null, cosmetics[{id,name,category,imageUrl}]}` (equipped only; no options/owned list/emotes/sprays).
- Live probe verified on dev machine (`ojbs-cosmetics fetch 3a870b6c-7b93-40e7-acb4-26f566360637` → ThatKawaiiSam, Developer, Trophy, 6 equipped cosmetics resolved by category + catalog render kind).
- Local Lunar data (read from user's own install): `%USERPROFILE%\.lunarclient\textures\assets\lunar\cosmetics.json` (5,866 entries; 20 categories; 1,518 `geckolibCosmetic:true`; `morph` often `null`), assets under `jit/assets/lunar-jit/<lunar: resource>` then `textures/assets/lunar/<lunar: resource>` (observed 267/5,866 entries cached locally; rest JIT-pulled by Lunar), emote assets `textures/assets/lunar/emotes` (276 `.bobj`, 55.4 MB, `emotes.json` 184 emotes).
- Cache: `AppearanceCache` JSON (`%APPDATA%\ojbs\appearance-cache.json`), 60 s TTL, negative cache entries, `backoff_until_ms`, atomic `.ojbs-tmp` save; `refresh_many` caps requests and stops on 429; `resolve_equipped` joins equipped refs with catalog entries and local asset paths; `resource_relative_path` rejects non-`lunar:` namespaces, backslashes, `:` and `..`.
- Strategy basis: `research/01-protocol-dossier.md` §6 — real player cosmetics/emotes live on Lunar's authenticated account WebSocket (`websocket.lunarclientprod.com/game`, authenticator JWT); Apollo cosmetic module is private/NPC-only (`uuid.low64 == 0`); legacy `lunarclient:pm` id 26 emote_broadcast is unhandled by the 2026 client (verified: `PluginMessageHandler` only handles REGISTER).

### 10.3 In-game frame hook + Java 8 helper (Option B)
- Verified per-frame order (`research/02-render-ui-architecture.md` §2): `ave.av()` → `ave.s()` tick → `bfk.a(FJ)` (renderWorld → `avo.a(F)` HUD → `axu.a(IIF)` current screen) → `bfk.b(F)` → **`ave.h()`** (`Display.update(); this.i()`) → sync.
- Agent hook: `HookKind::Frame` arms `ave.h()V` when `hooks=frame|render|hud` (default off; `all` includes it). On hit: local 0 (`ave`) → lazily define `ojbs.ingame.Boot$ByteLoader` + `ojbs.ingame.Boot` in the app loader → `Boot.init(helperBytes, screenBytes, worldBytes)` defines default-package `OjbsHelper` + `OjbsScreen` + `OjbsWorld` in a dedicated child loader (avoids signed-jar signer mismatch) → cache global `Boot` class + `Boot.onFrame(Object)V` + optional wrapper method IDs → `CallStaticVoidMethod` each frame. JNI exceptions cleared + rate-limited; helper itself catches `Throwable` and disables after 5 consecutive errors. A 2-arg `Boot.init` overload remains for compatibility; missing optional wrappers leave pending `NoSuchMethodError` cleared and the frame hook still runs.
- Helper assets: `java/ojbs-helper/out/{OjbsHelper,OjbsScreen}.class` + `out/ojbs/ingame/Boot.class` + `Boot$ByteLoader.class`, all major 52. `OjbsHelper.onFrame` saves/restores GL matrices/enables/blend/color/line-width/texture; draws top-left watermark panel + smoothed FPS; RSHIFT rising edge opens `OjbsScreen extends axu` (HUD/Mods/Cosmetics tabs + ESC close). Harness (`%TEMP%\ojbs-state-harness` with `ave.h()` + `axu` stub) verified Boot define/init + reflection + 3 frame calls with Java 17; helper caught missing LWJGL classes cleanly (no crash). Java 8 `jre-legacy` probe of helper loading passed; live Minecraft visual verification pending.

### 10.3a Route A agent worker (verified 1.8.9 JNI)
- UUID: `pk.aq` (`protected java.util.UUID aq;`) with fallback `pk.aK()Ljava/util/UUID;`, string via `UUID.toString()`. Player check: `wn.bH` (`Lcom/mojang/authlib/GameProfile;`) / `wn.cd()`. Nearby players: inherited `adm.f` (`public final java.util.List<pk> f;`) on `bdb` via `toArray()` `()[Ljava/lang/Object;`, cap 32 + local, null/non-player/self/dup skipped, all local refs deleted, exceptions cleared.
- Agent options: `cosmetics=on|off` (default off, arms tick), `appearance=<file>` (default `%APPDATA%\ojbs\appearance-resolved.json`), `appearance-cache=<file>` (default `%APPDATA%\ojbs\appearance-cache.json`). Tick every 20 ticks collects UUIDs → bounded `sync_channel(1)` → worker (`AppearanceRefresher` + `refresh_many` max 4, 60 s TTL, 429 backoff) → atomic cache + snapshot on change only; throttled logs; `Stop(ack)` flush on unload.
- `AppearanceSnapshot { version, updated_ms, lunar_root, users: BTreeMap<uuid, ResolvedUser> }`; `ResolvedUser { uuid, username, rank, badge, logo_color_hex, lunar_plus_color_hex, has_profile, fetched_ms, stale, cosmetics[ResolvedCosmetic{id,name,category,image_url,catalog,local_asset}] }`; negative cache entries stay as `has_profile:false`. Harness verified offline with fake Lunar catalog/assets (self + nearby + negative entries, second run `requests=0`).

### 10.3b Late-stage intel highlights (`research/06-late-stage-intel.md`, `07-mod-spec.md`, `08-ingame-ui-cosmetics-intel.md`)
- WebP: vendored `image-webp 0.2.5` + `byteorder-lite 0.1.0` + `quick-error 2.0.1` decoded 266/266 Lunar cosmetic and 345/345 Lunar WebPs offline; local textures are VP8L lossless, 117 animated vertical strips with `mcmeta {frametime,width,height}`; Lunar's `com.luciad.imageio.webp` / `webp-imageio64.dll` unused.
- Mod specs: `research/apollo/mod-options-full.json` (99 mods / 1,312 options, 0 diffs to docs) + `research/07-mod-spec.md`.
- UI/cosmetics: Right Shift → HUD editor / mod menu (492×303 panel, tabs, profiles rail, search chips); HUD drag/snap/undo grammar; toasts; `/locker` web wardrobe via CosmeticsBridge/EmotesBridge/SpraysBridge; emote wheel 480×480, 8 slices/page; `emotes.json` 54 props/188 actions/54 meshes/184 emotes (name == action `.bobj`); cosmetic formats: flat webp + `.mcmeta` (cloaks/wings/bandanna/mask/bodywear), `.obj` bodywear, GeckoLib bundles `<n>.gek.json` + Bedrock `.geo.json` + Molang `.anim.json` + webp; 24 slots / 10 compat presets. First renderer order: strip-webp cloaks → wings → OBJ → static gecko hats → animated gecko → Molang/morphs.
- Launcher Day 3–4 addendum: worker spawns sibling `javaw.exe` with flags 0 when present (avoids Win11 `CREATE_NO_WINDOW` hiding LWJGL), else `java.exe` + `CREATE_NO_WINDOW`; `accounts_flow` shared by CLI + GUI; GUI adds Accounts drawer, Profiles tab, Servers tab (`%APPDATA%\ojbs\servers.json`, quickplay `--server/--port`), version picker; 101 launch tests.

### 10.3c Route A cosmetics display + offline WebP texture pipeline
- `crates/ojbs-render`: vendored `image-webp 0.2.5` + `byteorder-lite 0.1.0` + `quick-error 2.0.1` under `vendor/` (workspace-excluded, path deps, licenses + SHA-256 in `vendor/README.md`). `decode_webp`/`decode_webp_bytes` (VP8L + VP8) → top-down `RgbaImage`; `load_texture` reads `<file>.webp.mcmeta` (fallback `<stem>.mcmeta`), parses `animation.frametime/width/height`, slices vertical strips (`Texture { frames, frametime }`). Guards: `MAX_DECODE_PIXELS` 32 Mpx from header, `MAX_ENCODED_BYTES` 32 MiB, `MAX_FRAMES` 1024, `MAX_MCMETA_BYTES` 1 MiB. Local Lunar smoke scan: 266/266 cosmetic + 345/345 other WebPs, 120 `.mcmeta` (`frametime` 1–6), 1,911 frames, 0 failures, peak texture 38.3 MB. 14 render tests. Remaining WebP edge: animated container (ANIM/ANMF) returns `AnimatedUnsupported`; `frames` remap / `interpolate` ignored.
- `crates/ojbs-agent/src/appearance_display.rs`: pure `derive_display` → `AppearanceDisplay { revision, hud_line, panel_text }` stored in shared `AppearanceDisplayState { self_uuid, display }`; worker publishes after every refresh and on `Stop`; revision advances only when strings change. HUD line `Cosmetics: <up to 3 names>[ +N]` ≤48 chars (control chars sanitised, fallback `#id`). Panel: self block first (`<name> (you) - N equipped` + `  #id Name [category] kind asset=ok|missing`), nearby profile users sorted case-insensitively, negative-cache users `no Lunar profile`, 14-line cap with `... (+N more)`, 96-char line cap. Tests cover formatting, sorting, caps, revision stability, truncation.
- Render thread push (`render.rs`): `init_helper` optionally resolves `ojbs.ingame.Boot.setHudCosmetics(String)V` / `setCosmeticsPanel(String)V` (missing → IDs 0 → push skipped); `push_cosmetics_strings` creates strings, calls both, clears exceptions, deletes local refs; `RenderState.last_pushed_revision` updated only on success, retried next frame otherwise. Worker never touches JNI.
- Java helper: `OjbsHelper.setHudCosmetics` trims/collapses multi-line to first line and caps 96 chars; `setCosmeticsPanel` normalises CRLF/CR → LF; getters `getHudCosmetics`/`getCosmeticsPanel` added; GL scratch buffers now lazily allocated in `drawHud` so class init needs no LWJGL (headless probe works). `OjbsHelper.onFrame` draws a second compact panel under the watermark when `hudCosmetics` non-empty. `OjbsScreen.drawContent` renders the Cosmetics tab panel line by line with pixel-width `fit()` ellipsis and `... (+N more)` overflow tail; empty → placeholder `No appearance data yet (run with cosmetics=on)`. `Boot.init` reflectively caches optional setter Methods; `Boot.setHudCosmetics`/`setCosmeticsPanel` are public static wrappers that never throw into the game. Classes rebuilt major 52.
- Harness verified: 20 ticks + 3 frames on Zulu 17 with synthetic cache/catalog → agent pushed `Cosmetics: Viper Timberline, Judelow Ears`, 6-line panel (self `asset=ok`/`asset=missing` mix, nearby profile, two negative entries); direct setters, CRLF normalisation, multi-line HUD collapse, null → empty all confirmed; `Boot.onFrame` still fails cleanly without LWJGL.

### 10.3d In-world cosmetics renderer phase 1 (worker scene → `OjbsWorld` GL pass)
- Wire scene (`crates/ojbs-agent/src/render_scene.rs`): pure `RenderKind::{Cloak,Wings}`, `SceneTexture { slot, width, height, frames, frametime, pixels: Arc<Vec<u8>> }`, `SceneAttachment { player_uuid, kind, texture_slot, cosmetic_id }`, `RenderScene { textures, attachments }`, `RenderSceneState { revision, scene, signature }`. Selection: `ResolvedUser.has_profile`, non-GeckoLib, `catalog.resource_kind()` in `image|unknown`, category `cloak` → Cloak / `dragon_wings` → Wings, local `.webp` asset. Bounds: `MAX_SCENE_TEXTURES` 24, `MAX_SCENE_ATTACHMENTS` 64, `MAX_UPLOAD_FRAMES` 64, `MAX_TEXTURE_PIXEL_BYTES` 16 MiB, `MAX_CACHE_BYTES` 64 MiB, `MAX_CACHE_ENTRIES` 64, `MAX_FRAMETIME_TICKS` 1000. `TextureCache` (`decode_texture` → `load_texture` → concat frame RGBA, negative cache on failure/oversize, FIFO eviction) runs only on the `ojbs-cosmetics` worker; `update_render_scene` builds BTreeMap-ordered stable slots and bumps revision only when the scene signature changes (never under lock during disk I/O). `AppearanceSnapshot` + `self_uuid` stay in `AppearanceDisplayState`; `OjbsAgent.render_scene: Arc<Mutex<RenderSceneState>>` is published in `publish_display` on every `Refresh` and `Stop`.
- Render-thread push (`crates/ojbs-agent/src/render.rs` + `lib.rs::on_frame`): `init_helper` calls `Boot.init([B[B[B)Z`, resolves optional `setWorldTexture(IIIII[B)Z`, `clearWorldAttachments()Z`, `addWorldAttachment(Ljava/lang/String;Ljava/lang/String;IJ)Z`; `supports_world` gates; `push_world_scene` clears attachments, allocates a Java `byte[]` per texture (`new_byte_array` + `set_byte_array_region` + `delete_local_ref` each), calls wrapper, deletes local strings; any `exception_check` clears + returns false (caller retries next frame, `RenderState.last_scene_revision` recorded only on success).
- `OjbsWorld` (`java/ojbs-helper/src/OjbsWorld.java`, default package, major 52, no nested classes since `Boot` defines exactly the embedded class bytes): fixed arrays `texRgba/Width/Height/Frames/Frametime/GlIds/Dirty/Broken` (64 slots), `attachments` list + `byUuid` map, `setTexture` validates dims/slot/frame count/byte length (`width*height*4*frames`), `clearAttachments`, `addAttachment` dedupes and accepts `wings|dragon_wings` or `cloak`. `render(ave)` guards `disabled || mc==null || mc.f==null || mc.o==null || mc.m!=null`, camera feet from `bhc.b/c/d` + eye `wn.bI()` (fallback 1.62), partial ticks reflection `ave.Y` → `avl.c`, FOV reflection `bfk.a(FZ)F` with `avh.aI` fallback; `drawWorld` saves matrix mode, texture binding, blend src/dst, current color, 7 enables, pushes projection (identity + `glFrustum(±tan(fov/2)*NEAR*aspect, ±tan(fov/2)*NEAR, 0.05, 512)`) and modelview (`glRotatef(pitch,X)`, `glRotatef(yaw+180,Y)`, `glTranslatef(-eye)`), disables lighting/fog/alpha/cull, enables texture/blend/depth, draws quads, restores everything in `finally`; `drawAttachments` interpolates `pk.p/s->q/t->r/u` with `pr.aJ→aI` (else `pk.A→y`), binds generated GL texture for `frameIndex = floorMod(tick/50/frametime, frames)`, uploads lazily via `BufferUtils.createByteBuffer(frameBytes)` + `glTexImage2D(RGBA, UNSIGNED_BYTE)` + LINEAR + CLAMP_TO_EDGE; `drawQuad` places cloak 0.65×1.0 at y 0.42–1.42 behind 0.14–0.16 and wings 1.65×0.85 at y 0.63–1.48 behind 0.16–0.19 in the player's yaw basis (`fx=-sin yaw`, `fz=cos yaw`, `rx=-cos yaw`, `rz=-sin yaw`), V flipped for top-down rows. `OjbsHelper.onFrame` calls `OjbsWorld.render(mc)` after the HUD pass inside its own try/catch when `mc.m == null`; `OjbsWorld` disables itself after 5 consecutive errors and logs at most once per failure class.
- Harness verified (`%TEMP%\ojbs-render-harness`, Zulu 17 + `--release 17` stubs recording GL11/BufferUtils, real helper classes from `java/ojbs-helper/out`): `Boot.init(helper, screen, world)` → `world=true`; bad texture length rejected; `setTexture` 2×2 cloak + 4×2×2-frame wings; 3 attachments (self wings slot 1, self cloak slot 0, nearby cloak slot 0); `Boot.onFrame` → helper HUD disabled → `OjbsWorld.render`: frustum args `-0.07726993..,0.07726993..,-0.04346433..,0.04346433..,0.05,512.0` for 82° FOV/1280×720, `rotate:20,1,0,0`, `rotate:225,0,1,0`, `translate:-10,-65.62,5`, 3 quads (12 vertices, 12 tex coords), uploads `4x2` (32 B) + `2x2` (16 B) ×2, LINEAR + CLAMP params, all 7 enable flags / blendFunc / color / texture binding / matrix mode restored, 2 push + 2 pop; second frame no re-upload; screen open / no world / cleared attachments skip; replacing uploaded slot deletes old GL id then none when unuploaded; invalid FOV falls back to 70°. Rust: `ojbs-agent` 44 tests (5 new `render_scene` tests: stable slots/revision, skip non-renderable/GeckoLib/non-webp, negative cache, texture+attachment caps, empty-scene bump, cache eviction) — workspace 346 tests green.
- Phase 2 groundwork (`crates/ojbs-render/src/{molang.rs,gecko.rs}`, `research/10-gecko-molang.md`): bounded Molang evaluator (4 KiB expression, 2k tokens, depth 32, 100k steps; `math.*` + `lunar.*` builtins, `v/t/c/r` namespaces, assignment and `;` sequences) and GeckoLib loading/posing (`.geo.json` 1.12 with box unwrap and explicit face UVs, `.anim.json` 1.8 vector channels with loop/once/hold, `.gek.json` single/molang state machines; pivot-aware bone hierarchy, cycle/missing-parent rejection, caps 4096 bones / 65,536 cubes / 512 animations). Every cached local Lunar GeckoLib asset parses; `ojbs-render` 31 tests green. In-world upload of these quads still pending.

### 10.4 Launcher GUI shell (`crates/ojbs-launch/src/gui/*`, bin `ojbs-launch-gui`)
- Pure Win32 via cached `windows 0.58` (features: Foundation, Gdi, Dwm, LibraryLoader, HiDpi, Input_KeyboardAndMouse, Shell, WindowsAndMessaging); no new crates. Full design + Lunar profile schema in `research/04-launcher-ux.md`.
- Implemented Day 1–2 slice: 1120×720 DIP window (min 940×620), PER_MONITOR_AWARE_V2, dark DWM title bar (attrs 20/35/34 best-effort), double-buffered DIB GDI canvas, rail + top bar, Home hero/PLAY/status strip, Settings memory stepper ±256 MB + folder shortcuts, `GuiConfig` JSON at `%APPDATA%\ojbs\launcher.json` with Lunar `launcher.json` read-only defaults; Lunar settings untouched. Smoke-tested via `OJBS_LAUNCHER_GUI_SELFTEST_MS` auto-close (0 stray processes). Day 3–4: worker/log piping/accounts drawer/Profiles/Servers.

## 11. Addendum - post-swarm state (2026-12-18)

Written after a multi-agent swarm moved the repo, so counts and claims above are stale where they
disagree with this section.

### 11.1 In-game
- The agent runs in the real 1.8.9 client on Java 8 (`jre-legacy`): HUD, the RSHIFT menu
  (`OjbsScreen`) and Route A cosmetics display were checked in-game, not only in harnesses.
- The frame hook embeds `OjbsHelper`/`OjbsScreen`/`OjbsWorld` (major 52) in a child loader and the
  in-world pass draws cloak/wings quads from `bfk`/`bhc` camera data.

### 11.2 Apollo modules applied
- `crates/ojbs-agent/src/apollo_modules.rs` keeps live state for beam, border, cooldown,
  notification, title, team, staff mod, cosmetic and player messages (`apply`/`prune`/`snapshot`),
  not just waypoints. `apollo:json` is decoded into the same typed messages
  (`JsonApolloMessage`, `decode_json_message` in `apollo_client.rs`).
- Rendering that state in-game is the remaining half.

### 11.3 Lunar importers
- `ojbs-core::lunar_import` parses Lunar HUD/profile JSON (`LunarHud`, `LunarModEntry`,
  `merge_lunar_hud`, `ImportReport`) and `ojbs-hud` merges it into the 46-entry registry with
  Lunar anchor/offset/scale. Launch-side Lunar assets and account interop are unchanged.

### 11.4 Skills
- `.opencode/skills` carries `java-decompile`, `java-remap`, `java-string-deobf`, `lunar-deobf`
  and `minecraft-189-re`.

### 11.5 RE dossiers
- `research/19-lunar-platform-mappings.md` … `25-render-pipeline-bible.md` are in the tree
  (19, 20, 21, 22, 24, 25; the series still has a gap at 23, and at 05 earlier).
- `19` corrects §3.1 above: the mappings jar is mostly `.kin` name maps.

### 11.6 Tests (this run, not the numbers above)
`cargo test --workspace --offline` did not complete on 2026-12-18: `ojbs-decomp`'s test build
fails in `graph_cli.rs` (E0599) and two `ojbs-cosmetics` spray tests fail. Passing counts from the
same run: `ojbs-accounts` 120, `ojbs-agent` 96, `ojbs-core` 192, `ojbs-hud` 60, `ojbs-launch` 173,
`ojbs-render` 61 (47 unit + 14 pipeline); `ojbs-cosmetics` ran 49 with 47 passing. `ojbs-decomp`
was not measured because its test build does not compile. Treat all earlier totals (533, 346,
per-crate numbers in §10) as superseded.
