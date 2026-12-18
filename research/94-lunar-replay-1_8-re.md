# 94 - Lunar Replay Mod ("Rewind" / ReplayMod) 1.8.9 RE and build plan

Scope: Lunar's replay stack on 1.8.9 - the `ReplayModMixins` v1_8 mixin source, the Lunar Reversal
`client/replay` package, the `.mcpr` container, and what our client needs to record, play and export.

Sources:
- `LunarClient/ReplayModMixins` `master` zip (codeload), `v1_8/` 46 files, MIT, commit `faf386db` (see 88). **[WEB]**
- Reversal tree `%TEMP%\swarm\web\Lunar-Client-Reversal\src\main\java\com\moonsworth\lunar\client\replay\**` **[LOCAL]**
- `research/66` section 3 (Rewind format, registry, paths) **[LOCAL]**, `research/88` section 4 **[WEB]**
- `ReplayMod/ReplayStudio` `master` zip (for the original format comparison) **[WEB]**
- Our repo: `crates/ojbs-agent`, `crates/ojbs-core`, `crates/ojbs-proto`, `crates/ojbs-render` **[LOCAL]**

---

## 1. `ReplayModMixins` v1_8 inventory (46 files)

Root: `v1_8/java/com/moonsworth/lunar/replaymod/forge/v1_8/` + `v1_8/resources/`.
JSON `mixins.ichor.replaymod.v1_8.json` lists 39 mixins (defaultRequire 1), `mixins.meta...json` lists 1.
Note: `mixin/VanillaGuiScreenMixin_v1_8.java` exists but is **not** in the JSON list. **[WEB/LOCAL]**

### 1.1 `link/` and `metamixin/` (6 files)

| File | Role |
|---|---|
| `ReplayModGuiLink_v1_8` (310 lines) | Lunar side of the bridge (`ReplayModLink` / `ExternalLinks`). Forwards Lunar `EventGuiDrawScreen.Pre/Post` onto Forge `GuiScreenEvent.DrawScreenEvent`; toggling the `replaymod` module starts/stops recording via `PacketListener.addMarker`; `handleAssetPacket(Any)` saves a `ReplayModScuffedPacketWrapped` as a replay packet; swaps Lunar cosmetics to/from `HOLDER_UUID` on `ReplayOpened`/`ReplayClosed`; exposes ReplayMod keybinds, `startRecording/stopRecording/pauseRecording/resumeRecording`, `noRecover()` writes `<output>.no_recover`, hides Lunar brand on replay screens, hides nametags when render settings say so. |
| `ReplayModScuffedPacketWrapped` | Fake vanilla `Packet` holding a protobuf `Any` asset packet (no-op read/write/process). |
| `ConnectionEventHandlerBridge` | `brige$getGuiControls()`. |
| `GuiRecordingControlsBridge` | `bridge$setStopped/setPaused/updateState`. |
| `PacketListenerBridge` | `bridge$getOutputPath()`. |
| `metamixin/ReplayModMixinConfigPluginMixin_v1_8` | `@Overwrite hasClass(String)` -> own classloader resource lookup (drops LaunchLibrary reference). |

### 1.2 `mixin/` (38 files) - target, hook, why

**Recording / network**

| Mixin | Target vanilla/ReplayMod | Hook | Why |
|---|---|---|---|
| `PacketListenerMixin_v1_8` | `com.replaymod.recording.packet.PacketListener` | `@WrapOperation save(net.minecraft.Packet)` around `encodeMcPacket`; `@WrapOperation save(Packet)` at `new PacketData`; `@Inject addMarker(String)` HEAD | If the packet is a wrapped Lunar asset `Any`, substitute a ReplayStudio `Packet` with `ReplayModLink.LUNAR_PACKET_ID` (raw `Any` bytes); records `recordedThisSession` when `END_CUT` marker added. Exposes output path. |
| `MessageDeserializerMixin_v1_8` | 1.8.9 `MessageDeserializer` | `@Inject decode` before `EnumConnectionState.getPacket(EnumPacketDirection, int)` | If wire packet id == `ReplayModLink.LUNAR_PACKET_ID`, parse `Any.parseFrom`, hand to `AssetsClient.processAny`, cancel. Lets Lunar asset packets travel through the normal stream on playback. |
| `ConnectionEventHandlerMixin_v1_8` | `ConnectionEventHandler` | 3 `@WrapOperation` in `onConnectedToServerEvent` (`SettingsRegistry.get` AUTO_START, `ServerInfoExt.getAutoRecording`, `ReplayMod.isMinimalMode`); `@Inject` at `printInfoToChat` | Auto-start recording is gated on Lunar's `replaymod` module being enabled; flags `recordedThisSession`. Exposes `guiControls`. |
| `ReplayModRecordingMixin_v1_8` | `ReplayModRecording` | `@WrapOperation registerKeyBindings` | Wraps every recording keybind callback so it only runs while `ReplayModLink.isRecording()` (or link absent). |

**Replay core / playback**

| Mixin | Target | Hook | Why |
|---|---|---|---|
| `ReplayHandlerMixin_v1_8` | `ReplayHandler` | `@Inject <init>` TAIL; `@Inject doJump` HEAD cancellable | Caches `metaData.duration`; ignores `doJump` to exactly `duration` (avoids jumping past end on zero-tail replays). |
| `ReplayModBackendMixin_v1_8` | `ReplayModBackend` | `@Inject init(FMLPreInitializationEvent)` HEAD | Registers `ReplayModGuiLink_v1_8` in `ExternalLinks`. |
| `ReplayModMixin_v1_8` | `ReplayMod` | `@Inject printToChat` HEAD cancellable; implements Lunar `Translatable` (`getLanguagePath()="replaymod"`) | Routes ReplayMod notices to Lunar popup manager when `Setting.NOTIFICATIONS`; Lunar i18n path. |
| `FullBrightnessMixin_v1_8` | `FullBrightness` | `@WrapOperation getType` around `SettingsRegistry.get` | Always returns `"Gamma"` (use Lunar gamma option, not ReplayMod's fullbright mode). |
| `MCVerMixin_v1_8` | `MCVer` | `@Overwrite addButton`, `hasOptifine`, `openURL(URI)` | Uses Lunar bridges (`screen.buttonList`, `BridgeManager.getOptiFine()`, `BrowserUtil`). |

**Camera**

| Mixin | Target | Hook | Why |
|---|---|---|---|
| `CameraEntityMixin_v1_8` | `CameraEntity` | `@WrapOperation update` on both `KeyBinding.isKeyDown()` (require/expect 2); `@Inject update` TAIL | Roll speed is made time-based (`ms * 0.05`, Ctrl = 0.2x) instead of per-frame; stores `lastUpdate` for the delta. |
| `ClassicCameraControllerMixin_v1_8` | `ClassicCameraController` | `@Overwrite setCameraMaximumSpeed` | `MAX_SPEED = limit(maxSpeed, LOWER, UPPER)`, `THRESHOLD = MAX_SPEED/20`, `DECAY = 5.0` ("completely overdo their speed controller"). |

**Rendering hooks (video export pipeline)**

| Mixin | Target | Hook | Why |
|---|---|---|---|
| `EntityRendererHandlerMixin_v1_8` | `EntityRendererHandler` | `@Inject renderWorld(FJ)V` at `FMLCommonHandler.onRenderTickStart/End` | Posts Lunar `EventRenderTick.Pre/Post`. |
| `DisableFastRenderMixin_v1_8` | `DisableFastRender` | `@Overwrite onRenderBegin/onRenderEnd` | Toggles OptiFine fast render through `BridgeManager.getOptiFine()` instead of reflection. |
| `PboOpenGlFrameCapturerMixin_v1_8` | `PboOpenGlFrameCapturer` | `@WrapOperation readFromPbo` around `ByteBufferPool.allocate` | Catches `OutOfMemoryError`, shows an OOM dialog (lower AA / raise heap), shuts the applet down after 7 s. |
| `GuiRecordingOverlayMixin_v1_8` | `GuiRecordingOverlay` | `@Overwrite renderRecordingIndicator` | No-op - Lunar draws its own recording indicator. |

**Editor / pathing**

| Mixin | Target | Hook | Why |
|---|---|---|---|
| `GuiPathingMixin_v1_8` | `GuiPathing` | `@Inject toggleKeyframe` before `GuiKeyframeTimeline.getCursorPosition()` | Warns if `Setting.PATH_PREVIEW` is hidden when a keyframe is set. |
| `GuiPathingMixin$11_v1_8` | `GuiPathing$10` (`targets`, inner runnable) | `@Inject run` after `ListenableFuture.cancel` | Calls `RealtimeTimelinePlayer.onTick()` via reflection right after cancel (path player teardown workaround). |
| `GuiRecordingControlsMixin_v1_8` | `GuiRecordingControls` | `@Inject updateState` HEAD; `@Inject injectIntoIngameMenu` HEAD cancellable | Mirrors `paused/stopped` into `ReplayModGuiLink_v1_8` statics; removes ReplayMod's pause/stop buttons from the ingest menu when the `replaymod` module is disabled. Adds bridge setters. |
| `ReplayHandlerMixin_v1_8` | (see above) | | |

**Screens / UI**

| Mixin | Target | Hook | Why |
|---|---|---|---|
| `GuiReplayViewerMixin_v1_8` | `GuiReplayViewer.GuiReplayList` | `@ModifyExpressionValue` on `ReplayFile.getMetaData`; `@Inject handleKey` HEAD | Throws/skips replays with `duration == 0`; ESC closes viewer directly; swallows keys while the save dialog is open. |
| `GuiSavingReplayMixin_v1_8` | `GuiSavingReplay` | `@WrapOperation <init>` on `Colors.BLACK`; `@Inject open/close` | White text when Lunar UI on; `ReplayModGuiLink_v1_8` open/close counter. |
| `GuiHandlerMixin_v1_8` | `GuiHandler` | `@Inject onGuiInit` HEAD cancellable | Do nothing when `replaymod` module disabled. |
| `GuiHandlerReplayMixin_v1_8` | `GuiHandler` | `@ModifyConstant injectIntoIngameMenu` (`"replaymod.gui.exit"`); `@Inject ensureReplayStopped` HEAD cancellable | Translate the exit label; only auto-stop the replay when returning to Lunar main menu or multiplayer list. |
| `GuiBackgroundProcessMixin_v1_8` | `GuiBackgroundProcesses` | `@Inject onGuiInit` HEAD cancellable | Skip background processes on Lunar LCUI screens other than main menu. |
| `GuiBackgroundProcessMixin_Element_v1_8` | `GuiBackgroundProcesses$Element` | `@WrapOperation draw` around `bindTexture` | Lunar UI texture/alpha state. |
| `VanillaGuiScreenMixin_v1_8` | `VanillaGuiScreen` | `@Inject register` at `GuiScreen.setWorldAndResolution` | Re-runs `initGui()` on the wrapped vanilla screen (fixes Lunar's screen lifecycle). **Not listed in JSON.** |
| `VanillaGuiScreen_EventHandlerMixin_v1_8` | `VanillaGuiScreen$EventHandler` | `@Inject onMouseInput/onKeyboardInput` HEAD cancellable; `@WrapWithCondition setCanceled` | Lets Lunar `GameUI` consume input first; stops ReplayMod cancelling Forge input events. |

**Lunar UI skin (textures/fonts)** - all `@WrapOperation`/`@Inject` on ReplayMod's jGui rendering, active only when
`Ref.client().getMods().getReplayMod().getLunarUi()` is true. Shared texture is `ReplayMod.LUNAR_UI`
(`lunar` asset), `ReplayMod.LUNAR_RM_UI` for button sprites, `lunar:replaymod/gui.png` for `AbstractGuiElement.TEXTURE`.

| Mixin | Target | Hook | Why |
|---|---|---|---|
| `AbstractGuiElement_v1_8` | `AbstractGuiElement` | `@Inject <init>` TAIL | Sets `TEXTURE = lunar:replaymod/gui.png`. |
| `AbstractGuiButtonMixin_v1_8` | `AbstractGuiButton` | `@Inject draw` HEAD cancellable | Draws `LCUI.btn` rounded button, Roboto/CFont label, lunar hover colours. |
| `AbstractGuiDropdownMenuMixin_v1_8` | `AbstractGuiDropdownMenu` | `@Inject draw` HEAD cancellable | Lunar dropdown box + `lunar:icons/down-arrow-16x16.png`. |
| `AbstractGuiDropdownEntryMixin_v1_8` | `AbstractGuiDropdownMenu$DropdownEntry` | `@WrapOperation draw` on `drawRect`, `drawString` | Lunar entry background/font. |
| `AbstractGuiScreenMixin_v1_8` | `AbstractGuiScreen` | `@ModifyVariable layout`; `@Inject draw` HEAD (2x); `@WrapOperation draw` layer | Caches internal size; draws Lunar background/panorama, layer forced to -4. |
| `AbstractGuiSliderMixin_v1_8` | `AbstractGuiSlider` | `@Inject draw` HEAD cancellable | Lunar slider (`LCUI.btn/rect/drawCircle`). |
| `AbstractGuiLabel_v1_8` | `AbstractGuiLabel` | `@Inject setColor` HEAD cancellable | Ignores `BLACK` (Lunar dark theme keeps white text). |
| `AbstractGuiOverlayMixin_v1_8` | `AbstractGuiOverlay` | `@WrapOperation updateUserInputGui` around `Minecraft.displayGuiScreen` | Sets `inputOverlayOpen` so Lunar brand is hidden while typing. |
| `AbstractGuiHorizontalScrollbarMixin_v1_8` | `AbstractGuiHorizontalScrollbar` | `@WrapOperation draw` around `bindTexture` | LUNAR_UI texture. |
| `AbstractGuiPopup_GuiPanel_v1_8` | `AbstractGuiPopup$2` | `@WrapOperation draw` around `bindTexture` | LUNAR_UI texture + blend state. |
| `AbstractGuiTimelineMixin_v1_8` | `AbstractGuiTimeline` | `@WrapOperation draw` x2 (`bindTexture`, `Utils.drawDynamicRect`); `@WrapOperation drawTimelineCursor` | LUNAR_UI texture, wider/higher timeline rect, cursor texture. |
| `AbstractGuiTimelineTimeMixin_v1_8` | `AbstractGuiTimelineTime` | `@WrapOperation drawTime` around `drawCenteredString` | Roboto 13 text instead of vanilla font. |

---

## 2. Lunar Replay Mod ("Rewind")

### 2.1 Two layers
- **ReplayMod** (GPL, upstream): recorder (`PacketListener`), replay sender/handler, camera, pathing, jGui screens,
  PBO frame capturer, FFmpeg export. Lunar ships it as an Ichor module; none of its classes are in the public mixin repo. **[WEB/INFERRED]**
- **Lunar Rewind** (`client.replay.*`, `framework.feature.rewind.*`): Lunar's own editor/export/audio layer with
  `.mcpr`-style `.rewind` files (`RewindFileReader`, `Rewind2` metadata, `RewindPaths`). Only the data classes are
  in the Reversal tree; the reader/writer bodies are not. Format facts below are from `research/66` (LOCAL RE of the jar). **[LOCAL]**

### 2.2 Container (Lunar Rewind `.rewind`, zip) **[LOCAL: 66]**
- `metadata.json` -> `Rewind2` (Gson `@SerializedName`):
  `id` (UUID, random), `recorderVersion` (int 0), `rewindProtocolVersion` (int 0), `minecraftVersion` ("Unknown"),
  `minecraftProtocolVersion` (int -1), `duration` (long ms, -1), `timestamp` (long ms, -1), `markers` (List<Long>),
  `snapshots` (TreeMap<Long, SnapshotData>), `playerName` ("Unknown"), `playerUUID` (UUID, null),
  `locations` (LinkedHashMap<String,String>), `shadow` (bool false), `externalMods` (Map<String,String>),
  `mainCompression` (`RewindType`, ZLIB), `snapshotsCompression` (`RewindType`, ZLIB).
- ReplayMod-compatibility metadata class also present: `{minecraftVersion, minecraftProtocolVersion, externalMods}`. **[LOCAL]**
- `packets.dat` -> main stream, opened by `ZipEntryLocator` + `SeekableByteChannelLoader` (entry-seekable zip channel).
- `snapshots/<id>/packets.dat` -> one stream per keyframe; snapshot metadata in `metadata.json`.
- `packs/` -> resource packs, extracted to `rewind/.packs/<replay id>/` with canonical-path zip-slip guard
  ("Skipping invalid pack entry"). **[LOCAL: 66]**
- Runtime dirs (`RewindPaths`): `<mcDataDir>/rewind/{.record,.packs,rewinds/<mc version>,projects,videos,screenshots}`,
  `rewinds/<version>/.thumbnails`, FFmpeg under Lunar constants dir. **[LOCAL: 66]**

### 2.3 Stream framing (`RewindFileReader.method3`) **[LOCAL: 66]**
Per packet:
```
varint  compressedLength
varint  uncompressedLength     // only when compression type stores it
bytes   compressedLength       // compressed payload, or raw when ZLIB-less
2 bytes                        // trailing seek-back record used for reverse playback
```
Inflated payload:
```
varint  packetId               // ordinal into ReplayPacketRegistry group 0
body    packetId-specific fields
```
Compression enum `RewindType`: `ZLIB("zlib", false)`, `ZSTD("zstd", true)`, `LZ4("lz4", true)`,
`DYNAMIC("dynamic", true, size -> size >= 65536 ? ZSTD : LZ4)`. Writer (`ReplayCompression`) = `Deflater(1)`
(fastest) with static synchronized deflater/inflater, 8 KB buffer, shutdown hook. **[LOCAL]**

Bounds to copy verbatim (`ByteBufLoader`): string len > 32767 throws `DecoderException`; byte[] capped at
`min(readableBytes, 327670000)`; varint lists/arrays at `min(readableBytes, 32767)`; long arrays at
`min(readableBytes/8, 32767)`; enums by ordinal. **[LOCAL: 66]**

### 2.4 Packet registry group 0 (ordinal = id on disk, 50 entries) **[LOCAL: 66]**
`0 TickMarker, 1 RawNetwork, 2 Position, 3 RelativePosition, 4 Look, 5 SnapshotStart, 6 SnapshotEnd, 7 HeldItem,
8 SwingHand, 9 SetSprinting, 10 OpenInventory, 11 OpenChat, 12 CloseScreen, 13 MovementInput, 14 ScreenAlignment,
15 CursorPosition, 16 MouseInput, 17 Nameplate, 18 PlayerAnimation, 19 UseItemOnBlock, 20 UseItem, 21 SetPaused,
22 StartUsingItem, 23 StopUsingItem, 24 ResetLevel, 25 ServerPack, 26 ProtobufMessage, 27 Keybind, 28 SettingValue,
29 ModuleConfig, 30 ButtonState, 31 HudPosition, 32 Disconnect, 33 MouseWheel, 34 PickBlock, 35 DropItem,
36 MessageSignature, 37 WorldBorder, 38 ServerHologram, 39 Waypoint, 40 Beam, 41 ClientPack, 42 ServerSettingOverride,
43 AttackStrength, 44 Location, 45 SnapshotLoad, 46 Attack, 47 HypixelLocation, 48 ClickHandler, 49 ItemSwap.`

`1 RawNetwork` is the generic MC carrier: `varint id`, `byte[] data`, direction enum ordinal, protocol/state enum
ordinal; rebuilt at replay via `Bridge.method59().method1(direction, state, id, buf)`. The other ~49 ids are Lunar
client events so a replay reproduces HUD/modules/cosmetics without the server. **[LOCAL: 66]**

### 2.5 Recording
- States: `RECORDING`, `PAUSED`, `STOPPED` (`RecorderState`); environments `LIVE_EXPERIENCE`, `HOSTED_WORLD`,
  `SINGLEPLAYER`, `MULTIPLAYER` (`ReplayEnvironment` + `ReplayLocation`); `RecorderConstants` = 0,1,2,3,3 stream markers. **[LOCAL]**
- Packet capture: `PacketListener.save(vanilla packet)` encodes to ReplayStudio `Packet` (raw id+body) and writes
  `<timestamp, packet>`; `ClientboundPacketEventFactory` wraps clientbound packets as `EventPacket(packet, null,
  CLIENTBOUND, CONFIGURATION|PLAY)`. **[LOCAL: 66]**
- Start/stop/pause via markers: `MarkerProcessor.MARKER_NAME_START_CUT / END_CUT / SPLIT`; paused recordings cut
  at START_CUT..END_CUT, stop adds START_CUT(t)+SPLIT(t+1). Toggling the `replaymod` module does the same from
  Lunar's side; `ReplayModRecordingMixin` blocks keybinds while stopped. **[WEB]**
- Audio: capture via OpenAL sample format `MONO8/MONO16/STEREO8/STEREO16` (`alFormat`, channels, bytes/sample),
  `AudioSampleConverter` (downmix float->s16, resample via `javax.sound` to target rate, pad/truncate),
  `RewindAudioMetadata {frequency, channels, bytesPerSample, frameSize, duration}`, `MusicTrack{name,?,?}`. **[LOCAL]**
- Keybinds captured as events: `TAB`, `ZOOM`, `F1` (`KeybindAction`). **[LOCAL]**

### 2.6 Playback
- `ReplayHandler` owns `ReplayFile`; reads `metadata.json`, opens `packets.dat` (main) and `snapshots/<id>/packets.dat`;
  `doJump` guarded at `duration`. Replay handler replaces the client's net handler and feeds packets by timestamp
  (ReplaySender); `ReplayHandlerMixin` + `GuiPathingMixin$11` patch edge cases. **[WEB]**
- Lunar event packets (2..49) overlay HUD/module/cosmetic state; `RawNetwork` packets drive the world. **[LOCAL: 66]**
- Replay viewer (`GuiReplayViewer.GuiReplayList`): lists `.rewind` files, zero-duration files rejected; ESC returns
  to game, save dialog swallows input. **[WEB]**
- `RewindingContext`: 1000-entry bounded deque of prior states for the rewind scrub feature. **[LOCAL]**

### 2.7 Editor
- Timeline (jGui `AbstractGuiTimeline` / `AbstractGuiTimelineTime`): cursor, zoom, time label; Lunar reskins it,
  no logic change beyond rect size. **[WEB]**
- Markers/cuts: pause/stop insert `START_CUT` / `END_CUT` / `SPLIT`; editing removes ranges (`MarkerProcessor`). **[WEB/INFERRED]**
- Pathing (`simplepathing`): keyframes on camera path, `Setting.PATH_PREVIEW` toggle, path playback via
  `RealtimeTimelinePlayer` (`onTick`, cancel handling). `RewindSettingKeys` gives the Lunar timeline key grammar:
  `/` and `#` separators; groups `gameplay,audio,effect,text,image,camera,cameraShake,cameraFov,speed,sounds,packs,
  shader,chromaKeying,worldRendering,uiRendering,decode,entityOverrides(player/entity/hide/name/skin/speed/freeze/
  shaderPack)` (`SettingOption{type,name,uuid}`, `TimelineMarker{a,b,c,text}`, `SettingValueType{STRING,INTEGER,
  FLOAT,DOUBLE,LONG,BOOLEAN}`, `AngleUtils` wrap/lerp). **[LOCAL + WEB]**
- Camera: ReplayMod `CameraEntity` + `ClassicCameraController`; Lunar changes roll to ms-based and controller
  constants (`THRESHOLD=MAX/20`, `DECAY=5`). **[WEB]**
- Free-cam inputs: camera update reads ReplayMod roll keybinds; `ReplayModLink.getKeyBindings()` exposes them to
  Lunar's keybind list; scroll wheel during replay is fed to `InputReplayTimer.handleScroll` and cancelled. **[WEB]**
- Fullbright: forced to `"Gamma"` mode so Lunar gamma option wins. **[WEB]**

### 2.8 Export / save pipeline
- Save: `PacketListener` writes a temporary recording; on disconnect `GuiSavingReplay` proposes keeping/deleting
  it; `noRecover()` drops `<file>.no_recover` when session was deliberately not recorded; `ReplayModGuiLink`
  adds `SPLIT` markers on module off. **[WEB]**
- Rewind projects/videos live under `rewind/projects`, `rewind/videos`; FFmpeg is downloaded under Lunar constants. **[LOCAL: 66]**
- Video export = ReplayMod's render engine (`EntityRendererHandler` render-tick hooks, `DisableFastRender` off,
  PBO frame capture `PboOpenGlFrameCapturer`, frames piped to FFmpeg with optional audio track). Lunar's only
  mixin-level changes are bridge-based fast-render toggling, Lunar render-tick events, fullbright, and the OOM
  dialog on frame allocation. Actual encoder/settings code is not in the public repo. **[WEB + INFERRED]**
- Thumbnails: `rewinds/<version>/.thumbnails`; `VideoFrameBuffer(ByteBuffer,w,h)` carries captured frames. **[LOCAL: 66]**

---

## 3. What our client needs

Current state in repo:
- `ojbs-agent`: JVMTI breakpoints on `bcy.a(fy)` chat, `bcy.a(gg)` inbound payload, `bcy.a(ff)` outbound custom
  payload (`im`), `ave.s()` tick, `ave.h()` frame (Java helper `Boot.onFrame`), `biu.a(...)` entity render; a
  class transformer (`StringConstantRule`, `redirect=`) with limits. No full packet stream hook yet. **[LOCAL]**
- `ojbs-proto`: VarInt round-trip + zlib frame codec (flate2). **[LOCAL]**
- `ojbs-core`: module registry rows `replaymod`/`rewind` exist as ROW-ONLY; no replay code. **[LOCAL]**
- `ojbs-render`: pure-Rust asset decoding (WebP, skins, Gecko/Molang, OBJ/BOBJ), no GL, no frame capture. **[LOCAL]**
- `java/ojbs-helper`: in-game Java 8 helper loaded by the agent frame hook; this is where Lunar-style in-game UI
  and any replay world injection would run. **[LOCAL]**

### 3.1 (a) Record replays
1. **Capture every S2C packet with a timestamp.** The clean 1.8.9 seam is the packet decoder (the class Lunar
   `MessageDeserializerMixin` targets: `decode(ChannelHandlerContext, ByteBuf, List)` at `EnumConnectionState.getPacket(direction,id)`),
   hooked by the agent transformer (`ClassFileLoadHook` + a rule that appends a call into `ojbs.ingame.Boot` or a
   Netty handler) - obfuscated class name to pull from our mappings (research 19). Alternative fallback: breakpoint
   on `NetHandlerPlayClient` per-handler is ~80 methods, not viable.
2. **Timestamp + frame state**: `ave.s()` tick for tick markers, player pos/yaw/pitch from `wn`/`bew` local player
   (already read by the tick hook for cosmetics), `TAB/ZOOM/F1` key state, start/pause/stop markers.
3. **Writer** (new `ojbs-core::replay::writer`): zip container (`metadata.json` + `packets.dat`), zlib level 1
   (`flate2::Compression::new(1)`), per-packet `varint len + varint rawLen + payload + 2-byte trailer`; `RawNetwork`
   entry `varint packetId + body`; periodic `snapshot` entries. Serialize `Rewind2`-compatible `metadata.json`.
4. **Where**: `crates/ojbs-core/src/replay/{mod,metadata,registry,codec,reader,writer}.rs`; capture/emit in
   `crates/ojbs-agent/src/replay_capture.rs` (new, fed from `lib.rs` breakpoints/transformer); config row in
   `ojbs-core/src/modules.rs` already present, bind keybinds through `ojbs-core/src/options/keybind.rs`.

### 3.2 (b) Play Lunar replays
1. **Reader** in `ojbs-core::replay`: zip entries (`zip` crate or extend `ojbs-decomp::zip`), parse both Lunar
   Rewind (`metadata.json`, `packets.dat`, `snapshots/<id>/packets.dat`, `packs/`) and upstream ReplayMod
   (`metaData.json`, `recording.tmcpr` - `[int32 time, int32 len, varint id+body]`, `resourcepack/`, `markers.json`,
   `mods.json`). Enforce `ByteBufLoader` caps exactly.
2. **Playback sender** in `crates/ojbs-agent` + `java/ojbs-helper`: a time-indexed feeder that pushes each
   recorded packet into the client as if received (ReplayMod swaps `NetHandlerPlayClient` for a replay sender;
   our equivalent is the helper substituting the connection/handler and calling the packet's handler method on
   the client thread). Tick markers drive the timeline; snapshots give seek points.
3. **Rendering**: world rendering is vanilla Minecraft's - `ojbs-render` only supplies assets/textures/thumbnails;
   camera = a camera entity or direct view-entity override in the helper (position/yaw/pitch/roll, fov, gamemode
   spectator), matching `CameraEntity` semantics and the Lunar roll fix. Lunar-only packet ids (2..49) that we do
   not implement are skipped by id; `RawNetwork` still renders the vanilla world.

### 3.3 (c) Export
1. **Save/export `.mcpr`** = writer above, plus the copy of the recorded stream trimmed by cut markers
   (`START_CUT`/`END_CUT`/`SPLIT`), `metaData.json` (`fileFormat:"MCPR"`, `fileFormatVersion:14`, `protocol:47`,
   `mcversion:"1.8.9"`, `generator`), optional `markers.json`.
2. **Video** = offline frame capture: agent frame hook (`ave.h()` after world render) + PBO/`glReadPixels` readback
   in `ojbs-agent/src/render.rs`/helper, scale/fixed fps, pipe raw RGBA frames to external FFmpeg (`rewind/videos`
   convention). No ffmpeg binary bundled; reuse Lunar's download path or a user path (`FILL`).
3. **Thumbnail**: first frame -> JPEG/WebP via `ojbs-render::image`.

---

## 4. Compare with upstream ReplayMod

| Aspect | Upstream ReplayMod / ReplayStudio `master` **[WEB]** | Lunar **[WEB/LOCAL]** |
|---|---|---|
| Container | `.mcpr` zip: `recording.tmcpr` (binary), `metaData.json`, `recording.tmcpr.crc32`, `resourcepack/<hash>.zip` + `index.json`, `thumb.jpg`, `visibility.json`, `markers.json`, `asset/<uuid>.<ext>`, `mods.json`; `saveTo` writes atomically via `.tmp` and cache `.cache` | `.rewind` zip: `metadata.json` (`Rewind2`), `packets.dat`, `snapshots/<id>/packets.dat`, `packs/`; packs extracted to `rewind/.packs/<id>` |
| Metadata | `ReplayMetaData`: `singleplayer, serverName, customServerName, duration(ms), date, mcversion, fileFormat "MCPR", fileFormatVersion 14, protocol, generator "ReplayStudio vXY", selfId, players[]` | `Rewind2`: `id, recorderVersion, rewindProtocolVersion, minecraftVersion, minecraftProtocolVersion, duration, timestamp, markers[], snapshots{}, playerName, playerUUID, locations{}, shadow, externalMods{}, mainCompression, snapshotsCompression` + small ReplayMod-compatible metadata class |
| Packet stream | `recording.tmcpr`: per packet `int32 time(ms), int32 length, varint packetId + body`; uncompressed inside zip (zip deflate only); login-phase synthetic `LoginSuccess` for <v14; `KeepAlive` dropped on read | `packets.dat`: varint compressedLen, optional varint rawLen, compressed bytes, 2-byte seek record; per-packet zlib/zstd/lz4/dynamic (threshold 65536); writer `Deflater(1)`; packet id ordinal into ReplayStudio registry plus Lunar events |
| Snapshots / reverse | Reverse via keyframe index and rewind cache; no per-packet trailer | `snapshots/<id>/packets.dat` + 2-byte trailing record for reverse playback |
| Registry | ReplayStudio `PacketTypeRegistry` per protocol version (raw MC ids) | ReplayStudio registry + Lunar group-0 50-entry event registry (`RawNetwork` carries MC packets) |
| Recording | `PacketListener` on Netty, `ConnectionEventHandler`, `GuiRecordingControls`, keybinds | Same + module gate, Lunar markers on pause/stop, Lunar asset `Any` packets via `LUNAR_PACKET_ID`, `ReplayModRecordingMixin` guard, `no_recover` |
| Playback | Replay handler/sender, camera, simplepathing, jGui | Same, reskinned; zero-duration guard, jump-at-end guard, path-player tick workaround, Lunar events replayed |
| Export | Built-in renderer + PBO capture + FFmpeg; editor cut/markers | ReplayMod renderer via hooks (bridge fast-render, Lunar render ticks, OOM dialog); Rewind projects/videos/FFmpeg paths |
| Settings | `SettingsRegistry` JSON | Overwritten entirely onto Lunar `Option`s (`ReplayMod` module options); registry save/register cancelled; notifications -> Lunar popups |
| Authored mixins | - | 38 v1_8 mixins: mostly Lunar UI skin + bridge plumbing, small behavioural fixes in camera/replay/pathing/viewer, zero recording/format logic |

Lunar added: Lunar event packet layer (cosmetics, HUD, waypoints, beams, modules, holograms), Rewind container
compression + snapshots + audio metadata, Lunar UI skin and option integration, module gating, small camera/replay
bugfixes. It did **not** change the upstream recorder core or ReplayMod's own `.mcpr` path (still present). **[WEB/INFERRED]**

---

## 5. Top-6 build order

| # | Build | Size | Lands in |
|---|---|---|---|
| 1 | **Replay reader (both formats).** VarInt table, `ByteBufLoader` caps, zip walk, `metadata.json`/`metaData.json`, `packets.dat` (zlib/zstd/lz4/dynamic) and `recording.tmcpr` decoding, group-0 codes 0-6 (`TickMarker, RawNetwork, Position, RelativePosition, Look, SnapshotStart/End`), hostile-input tests + golden fixtures. Reuses `ojbs-proto::varint` style, `flate2`. | S | `crates/ojbs-core/src/replay/{mod,metadata,registry,codec,reader}.rs` (new `zip`/`flate2` deps in `ojbs-core/Cargo.toml`) |
| 2 | **Packet capture recorder.** Transformer-injected hook on the 1.8.9 S2C decoder (or Netty channel handler) + tick/pos from existing `ave.s()` breakpoint; ring buffer, timestamps; start/pause/stop markers; key states TAB/ZOOM/F1. | M | `crates/ojbs-agent/src/replay_capture.rs` + `transformer.rs` rule / `hooks.rs`; tick path in `lib.rs` |
| 3 | **Replay writer + compatible `.mcpr` save.** Zip writer (`metadata.json` both schemas, `packets.dat` Deflater-1 framing, optional snapshots, `packs/`), cut trimming by markers, `.no_recover` equivalent. | M | `crates/ojbs-core/src/replay/writer.rs` |
| 4 | **Playback sender + camera.** Java helper swaps NetHandler for a time-indexed feeder (pause/speed/seek via snapshots), camera entity override with roll fix (`ms*0.05`, Ctrl 0.2x), fullbright forced gamma, scroll/input replay. | M | `java/ojbs-helper` (new replay classes embedded by `ojbs-agent/src/render.rs`) + `crates/ojbs-agent` control surface |
| 5 | **Modules, keys, HUD indicator.** Enable `replaymod`/`rewind` rows, bind start/stop/pause/editor keys via `ojbs-core/src/options/keybind.rs`, recording indicator in `ojbs-hud` (instead of ReplayMod overlay), viewer screen shell. | S | `crates/ojbs-core/src/modules.rs`, `crates/ojbs-core/src/options/`, `crates/ojbs-hud/src/hud.rs` |
| 6 | **Editor timeline + video export.** Cut/split markers, keyframe path playback (`AngleUtils` wrap/lerp, `RewindSettingKeys` grammar), offline frame capture from `ave.h()` via PBO/glReadPixels, RGBA pipe to FFmpeg, thumbnail. | L | `crates/ojbs-core/src/replay/{timeline,path}.rs`, `crates/ojbs-agent/src/render.rs` frame readback + `java/ojbs-helper`, `crates/ojbs-render/src/image.rs` |

Dependency order: 1 -> 2 -> 3 -> 4 -> 5 -> 6. Item 1 alone unlocks a replay viewer/test corpus and validates the
Lunar event layer before any capture code exists.
