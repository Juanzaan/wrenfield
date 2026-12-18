# 60 - Lunar Reversal source map (renamed 2.22.35-2637 tree)

Implementation-grade map of the sparse renamed Lunar tree at

`%TEMP%\swarm\web\Lunar-Client-Reversal`

(shortened to `R:` below; `R:\src\main\java\...` is the compiling renamed tree, `R:\src\reference\java\...` is the readable reference tree).

**Version caution.** This tree is 2.22.35-2637; the installed jar is 2.23.41. Algorithms, constants and class roles transfer; exact names do not. The obfuscated-name dossiers for the installed jar are research/50, 52 and 46 (via 28). Where a value here disagrees with the jar, the jar wins.

**Tree shape.** `R:\src\main\java\com\moonsworth` = 3,613 files (compiling). `R:\src\reference\java` = 5,778 files (readable reference incl. the two files named in the brief: `...\client\config\ModsSettings.java`, `...\client\mod\misc\debug\OptionDumpMod.java`). `R:\tools\mappings-snapshot\restructure\module-renames.tsv` = 764 old-path -> new-path rows (e.g. `framework/feature/actionbar/ActionBar` -> `mod/hud/ActionBar`), the fastest way to translate an old dossier path into this tree. `R:\libs\lunar-assets\textures\assets\lunar` = `cosmetics.json` (3.5 MB catalogue), `emotes\emotes.json` (35 KB), `cosmetics\indexes`, `molang`.

---

## 1. Top-level layout

Under `R:\src\main\java\com\moonsworth\lunar\client` (main tree counts; reference equivalents exist for most):

| package | files | what matters |
|---|---|---|
| `framework` | 274 | `feature` (238) = renamed Lunar modules; `mod` (14) = mod metadata/categories; `listener` (8) = dynamic listeners |
| `event` | 171 | `LunarEvent`/`CancellableEvent`/`OutcomeEvent` base types plus `mixin\*` event payloads (124) |
| `util` | 126 | math, IO, color, collection helpers |
| `cosmetics` | 47 | `CosmeticType`, `CosmeticCategory`, `RenderScope`, gecko/molang/skin glue |
| `render` | 47 | `shader` (5), `pipeline` (6), `particle` (22), `texture` (6), `turbo` (3), `jit` (3) |
| `config` | 40 | `option` (28) = option model/ranges/traits; `profile` (6); `override` (6) |
| `driver` | 28 | `core` (11) GUI driver view, `bridge` (5), `hologram` (4), `nameplate` (1) |
| `network` | 15 | apollo (3), mumble (3), server (5), websocket (1), friend/hostedworld/transfer |
| `ui` | 38 | `hud` (8 editor state), `widget` (4 base), `notification` (3), `prompt` (3), `external` (6) |
| `mixin` | 5 | client-level mixins: `EntityRendererType`, `NameTagUpdateListener`, `OldServerPingerMixin`, `RegionRenderCacheMixin`, `TextureMapMixin` |
| `mod` | 6 | misc/player/render leftovers (`Serverholograms`, `FoodValues`, `EnchantmentSpriteTextDecoration`) |
| `chat`, `command`, `account`, `audio`, `replay`, `mumble`, `tps`, `keystrokes`, `highlight`, `fishing`, `inventorymod`, `itemphysics`, `calculator`, `alert`, `coordinates`, `heightlimit`, `translation`, `pkg`, `feature` | rest | chat model, command parser, replay/rewind, ping, etc. |

The readable full Lunar feature set is in `R:\src\reference\java\com\moonsworth\lunar\client\framework\feature` (1,514 files) with subpackages `mod` (658), `rewind` (233), `markers` (70), `debug` (60), `keystrokes` (56), `f3display` (34), `tiertagger` (33), `attackindicator` (29) etc. Prefer this path when reading feature logic.

The readable mod classes are also re-homed in `R:\src\reference\java\com\moonsworth\lunar\client\mod`:
`combat` (23), `hud` (34), `misc` (69), `movement` (6), `player` (8), `render` (65), `skyblock` (242).

---

## 2. Event system and vanilla hooks

### Event bus
- `R:\src\reference\java\com\moonsworth\lunar\client\event\ClientEventBus.java` - listener table `HashMap<Class<? extends Highlight>, ListenerRegistration<?>[]>` guarded by a `ReentrantLock`; default priority `100` (`field9`); registration is deferred while dispatching (`EventListenerChange` queue drained at the end of a post); listener arrays are cached per event class.
- `...\event\LunarEvent.java`, `CancellableEvent.java`, `OutcomeEvent.java`, `ResultEvent.java`, `DynamicListenerEvent.java`, `ThreadedEvent.java`.
- `...\event\mixin\*` holds the payload classes. Render ones live in `...\event\mixin\highlight`: `EventRenderEntityBase.EventRenderEntity` (holds a `BridgeExtension` render context), `EventRenderPlayer` (render context + `EntityPlayerBridge` + boolean), `EventRenderModel`, `EventRenderNameTag`, `EventRenderArmor`, `EventRenderBossBar`, `EventRenderChat`, `EventRenderCrosshair`, `EventRenderHotbar`, `EventRenderVanillaHud`, `EventRenderParticle`, `EventSetupTerrain`, `EventCameraOffset`, `EventFovModifier`, `EventRenderGuardian`, plus item events (`EventRenderItemGlint`, `EventGlintTransform`, `EventGroundItemTransform`, `EventRenderItemRotation`, `EventRenderItemStackSize`).
- HUD ones: `...\event\mixin\nameplate\EventRenderHud*.java` and `HudBaseRenderEvent.java`.
- Tick/world ones: `...\event\mixin\fishing\EventTick.java`, `EventTickEnd.java`, `EventClientTick.java`, `EventRenderTick.java`, `EventSecond.java`, `EventEverySecond.java`, `EventPlaySound.java`, `EventSpawnParticle.java`.
- Input: `...\event\input\KeyInputEvent.java`, `EventMouseMove.java`, `EventMouseDelta.java`, `InputAction.java`.
- Chat/command: `...\event\mixin\EventChatSend.java`, `EventCommand.java`, `EventTabComplete.java`, `EventComponentMessage.java` (+ Legacy twins).
- Network: `...\event\mixin\gui\EventPacket.java`, `EventPluginMessage.java`, `EventServerJoin.java`, `EventServerChange.java`, `EventServerBrand.java`, `EventPlayerListEntry.java`, `EventTitle.java`, `EventBossBarUpdate.java`.
- Options: `...\event\options\OptionUpdateEvent.java`, `ApolloOptionUpdateEvent.java`, `OptionsSavedEvent.java`.

### Mixins (real vanilla interception)
The 1.8.9-specific mixin set is under `R:\src\reference\java\com\moonsworth\lunar\v1_8\mixin`:
`MinecraftMixin`, `GuiIngameForgeMixin`, `GuiScreenMixin`, `NetHandlerPlayClientMixin`, `NetHandlerLoginServerMixin`, `ClientCommandHandlerMixin`, `ClientBrandRetrieverMixin`, `ForgeHooksClientMixin`, `OldServerPingerMixin`, `TextureMapMixin`, `VboRegionMixin`, `RenderEntityItemMixin`, `TileEntitySignRendererMixin`, `RandomEntitiesMixin`, `GuiUtilsMixin`, `ServerConfigurationManagerMixin`.

- `...\v1_8\mixin\MinecraftMixin.java` - `@Inject(method="startGame", at=HEAD)` installs the OptiFine wrapper (`Bridge.method38(new Slayer3Impl2())`).
- `...\v1_8\mixin\GuiIngameForgeMixin.java` - the HUD hook. Injects at `renderGameOverlay(F)V` before `renderRecordOverlay(IIF)V`; posts `HudBaseRenderEvent` first (only when `!showDebugInfo`), then pushes `LcuiScreen.getScale()` and posts `EventRenderHudLegacy` with a `LegacyGuiGraphicsBridge` and scaled `MarkerModel.Data2`. Also `@Inject(HEAD, cancellable)` to hide the whole HUD and a `@Redirect` on `GuiNewChat.drawChat` posting `ChatRenderEvent`.
- `...\v1_8\mixin\GuiScreenMixin.java` - `@Redirect` on `GuiScreen.sendChatMessage` so only strings starting with `/` reach `ClientCommandHandler.executeCommand`.
- `R:\src\reference\java\com\moonsworth\lunar\mixin\mixin\RendererLivingEntityMixin.java` - the cosmetics/nametag hook. `NAMETAG_RANGE = 64`, `NAMETAG_RANGE_SNEAK = 32.0F`; `@WrapMethod(passSpecialRender)`, `@Inject(canRenderName)`, `@Redirect(doRender -> ModelBase.render)`, `@ModifyConstant(doRender, intValue=15)`, `@WrapOperation(doRender)`, `@Inject(rotateCorpse)`.
- `...\mixin\mixin\RenderBipedMixin.java` - `@Overwrite` of `func_110857_a` with an 12-entry `lunar$armorResources` table indexed `(renderIndex << 1) + (layer2 ? 1 : 0)`.
- `...\mixin\mixin\EntityClientPlayerMPMixin.java`, `EntityPlayerSPMixin.java`, `EntityFXMixin.java`, `WorldMixin.java`, `ChunkMixin.java`, `TessellatorMixin.java`, `OpenGlHelperMixin.java`, `NetworkManagerMixin.java`, `BiomeGenBaseMixin.java` - entity/world/tessellator/network hooks.

The client package `R:\src\reference\java\com\moonsworth\lunar\client\mixin` holds deeper feature mixins (`EntityRendererMixin*`, `RenderGlobalMixin`, `RenderBlocksMixin`, `GuiInventoryMixin`, `KeyBindingMixin`, `DataWatcherMixin`, `EffectRendererMixin`, `WebSocketClientHandler`, `RpcChannelImpl`). `EntityRenderer4.java` in that folder is the cosmetics WebSocket client (`CosmeticService.newStub`), not a mixin.

Handler registration: features implement `EventRegistrar` (`R:\src\reference\java\com\moonsworth\lunar\client\event\EventRegistrar.java`) and call `handle(EventClass.class, this::method)` in their constructor; `ClientEventBus.method2(class, consumer)` is the entry.

---

## 3. Mod framework

- Base class: `R:\src\reference\java\com\moonsworth\lunar\client\framework\mod\AbstractFeature.java` - implements `Framework7Extension, EventRegistrar`. Holds `Bridge5_12 mc`, `Client`, a `MutableTraitHost`, an optional `Module2`, `enabled`. Constructor wires `Framework.field6` (`ModEnabledState`), `field4` (alert extension), `field9` (search index), `field10` (option data provider), `field15` (icon). Options changes broadcast to Apollo `ModSettingApolloHandler`.
- Mod interface: `...\framework\mod\Framework7Extension.java` - `getId()`, `isEnabled()`, `method3(boolean)`, `method5()`, `method10()` JSON.
- Registry: `...\framework\mod\FeatureIndex.java`, `FeatureLifecycleManager.java`, `Framework7.java`, `Framework7Loader.java`, `Framework.java` (trait keys). The concrete mod list is built in `...\config\ModsSettings.java` `method1()` (hundreds of `new Xxx()` adds).
- Categories: `...\framework\mod\ModCategory.java`, `ModCategories.java`, `ModCategorySet.java`; metadata `ModDetails.java`, `ModDisplay.java`, `ModSearchIndex.java`; state `ModEnabledState.java`, `ModLoadState.java`, `PageState.java`, `MutablePageState.java`.
- Options: `R:\src\reference\java\com\moonsworth\lunar\client\config\option\AbstractOption.java` (id, `Codec<T>`, traits, JSON), `AbstractValueOption`, typed `BooleanOption`, `IntegerOption`, `FloatOption`, `DoubleOption`, `LongOption`, `ShortOption`, `ByteOption`, `ColorOption` (packed ARGB int; HSB read back, chroma support), `EnumOption`, `ToggleOption`, `DropdownOption`, `KeybindOption`, `ModifierKeybindOption`, `TextOption`, `ListOption`, `MultiSelectOption`, `MapOption`, `SetOption`, `LabelOption`, `ButtonOption`, `SoundOption`, `ItemSelectOption`, `CompositeOption`, `ConditionalOption`, `GuardedOption`, `TriStateOption`.
- Builders/ranges: `...\config\option\OptionFactory.java` (`method2(name)` -> `FloatOption.Data`, `method7` -> `ToggleOptionBuilder`, `method8` -> `ColorOption.Data`, `method10` -> `EnumOption.Data`), `NumberRangeBuilder`, `SteppedNumberRangeBuilder`, `ConfigRangeBuilder`, `Integer/Float/Double/Long/Short/ByteNumberRange`, `AbstractNumberRule`, `NumberRule`, `DefaultValueBuilder`, `CategorizedSettingsBuilder`, `SettingsTreeBuilder`, `RootSettingsBuilder`, `SettingsPage`, `SettingsSectionImpl`.
  The main tree also has `R:\src\main\java\com\moonsworth\lunar\client\config\option\NumberRangeBuilder.java` and `SteppedNumberRangeBuilder.java` (the reference tree only carries the consumers).
- Option tree/traits: `OptionTreeNode`, `OptionHierarchyNode`, `TraitHost`, `MutableTraitHost`, `TraitContainer`, `OptionTraits` (`field10` = data provider, `field7` = slider, `field11` = display name), `OptionDisplay`, `DisplaySpec`, `JsonConfigurable`, `JsonPersistable`.
- Persistence: `...\config\ModsSettings.java` implements `JsonFileConfig` (`...\config\JsonFileConfig.java`). `method5()` returns `"mods.json"`; `method6()` = `<game dir>\<profile name>\mods.json`. Save (`method11`) writes `{"details":[...], "features": { "<modId>": [optionJson...] }}` into `Client.method109().method107()` (`GuiIterator` = the root settings container). Each option contributes `OptionDataProvider.provide()`. Load is `JsonFileConfig.method8()` - read whole file, `JsonElement`, `load(JsonObject)` per option. Profiles: each profile is a directory with `controls.json`, `general.json`, `mods.json`, `performance.json` (`...\config\profile\ModProfileManager.java`, `ModProfile.java`).
- Keybinds: `...\config\option\KeyBind.java` - record of `{alt, shift, control, value: KeyCode}` with codec field names exactly `alt`, `shift`, `control`, `value`; `KeyCombo`, `SimpleKeybindOption`, `AbstractKeybindOption`, `FeatureToggleKeybind.java`. Capture widget is `...\ui\widget\KeybindCaptureWidget.java`; clash display `...\ui\menu\KeybindToggleRow.java`.

---

## 4. UI

Screens/widgets live in `R:\src\reference\java\com\moonsworth\lunar\client\ui`.

- Shell: `LcuiScreen.java` (base screen; static draw helpers `method51`, `method94`, `method101`, `method151` = current `ScaledResolution`), `ScreenStack.java`, `GuiResolution.java`, `CursorManager.java`, `MousePosition.java`, `EmptyScreen.java`.
- Widget base: `...\ui\widget\GuiWidget.java` (x/y/width/height, `method4` click handler, `method3` render), `WidgetContainer.java`, `WidgetPanel.java`, `ScrollListWidget.java`, `SelectionContainer.java`, `GuiRenderState.java`, `LegacyRenderStateScope.java`, `ModernRenderStateScope.java`.
- Mod menu: `...\ui\menu\ModMenuWidget.java` (515 lines) - tab rail `mods / settings / waypoints / staff` as `EditableLabelWidget`, `ModSearchWidget`, `ModListWidget`, `SearchResultsWidget`, `ModProfile` rows with `TextFieldWidget` per profile, `ProgressBarWidget`, profiles save/import labels. Companions: `FeatureSettingsScreen.java`, `FeatureSettingsWidget.java`, `ModMenuWidget`, `ModStateWidget`, `ModConflictAlertWidget`, `SortModeWidget`, `SelectionWidget`, `CogButtonWidget`, `FavoriteStarWidget`, `EditorToolbarWidget`, `LayoutToggleWidget`.
- Option widgets: `...\ui\widget\OptionWidget.java`, `SliderOptionWidget.java`, `NumberOptionWidget.java`, `NumberSliderWidget.java`, `ColorPickerOptionWidget.java`, `ColorPickerWidget.java`, `EnumDropdownWidget.java`, `DropdownWidget.java`, `KeybindOptionWidget.java`, `MultiNumberOptionWidget.java`, `MultiSelectWidget.java`, `CheckboxWidget.java`, `TextOptionWidget.java`, `ListOptionWidget.java`, `ApplyToAll*Widget`.
- Colour picker math: `...\config\option\ColorOption.java` - stored as packed int; `method13()` forces alpha `0xFF` unless alpha-bearing (`(v & 0xFFFFFF) | 0xFF000000`); `method14(float)` does chroma: coordinate `x = scaledWidth + scaledHeight - float`, then `chromaType.color().apply(x, this)`, else `method13()`. HSB compare tolerance is `0.015F` per channel. JSON carries `{"chroma": {...}, "hue": h}`.
- Slider math: `...\ui\widget\NumberSliderWidget.java` - default quantum `0.01`; position -> value `min + t*(max-min)`; shift held -> quantum `10^floor(log10(max-min))/10`; values snap `Math.round(v/q)*q`; notch ticks drawn only when `(max-min)*100` rounds to a whole percent and span >= 20 (otherwise one tick).
- HUD editor: `...\ui\hud\HudEditorScreen.java` (291 lines) - shortcuts list `Mouse1 hold addModsToRegion`, `Mouse1 hold selectDragMods`, `Mouse2 click resetToClosest`, `CTRL+Mouse1 toggleModSelection`, `CTRL+Z undoMovements`, `CTRL+Y redoMovements`; spacing constant `20.0F`. `HudEditorOverlay.java` holds the snap thresholds: `field2 = 5.0F` (centre), `field3 = 2.0F` (edges) - matches research/12 and register 46:198. `HudEditor.java` has the handle math (`Data3.method3`: scale factor from `(mouse - origin)/handleDelta`, max of axes) and `field5 = 0.5F` minimum. `HudEditorStateMachine.java` handles select/open-settings/toggle/record-into-Rewind, `MovableHudElement.java`, `HudEditorWidget.java`.
- Animation primitives: `...\ui\AnimatedValue.java`, `Animation.java`, `EaseAnimation.java`, `FadeAnimation.java`, `ColorAnimation.java`, `HoverAnimation.java`, `PulseAnimation.java`, `AnimationTimer.java`.

---

## 5. Cosmetics, emotes, sprays

Catalogue: `R:\libs\lunar-assets\textures\assets\lunar\cosmetics.json` - array of entries `{id, name, resource, category, indexType, morph, morphDuration, geckolibCosmetic, special, animated, hideOnProfileExternal, colors[], tags[], releasedAt, scalable}`. Textures under `cosmetics\<category>\<name>.webp`, indexes under `cosmetics\indexes`.

Core (reference tree, `...\client\cosmetics\`):
- `CosmeticManager.java` - owned-cosmetic store, `Map<UUID, Data>` per player, static `ConcurrentHashMap<UUID, ClothCloakSolver> field9`, `TexturedBoxRenderer` for `22x17` and `64x32` cloaks, static `method5(player)` returns the cloth solver.
- `CosmeticLayerRenderer.java` - builds per-player render handles from `bridge$getWornCosmetics()`, filters emote models, checks held-item and offhand render states.
- `EntityRenderLayer.java` - three static layers `HOLOGRAMS`, `COSMETICS`, `EMOTES`, each pushing/popping the context per handle.
- `CosmeticModelRenderer.java` - hat/bodyspace transforms: sneak -> rotate `180°` X (hat also `90°` X) or translate `-0.35` Y; non-sneak hat rotates `90°` X; hat height offset applied as `offset * -0.1` Y; in-GUI turntable rotation `(yaw+pitch)/20 * 180/π`; then per-condition transforms, then uniform `scale`.
- `ClothCloakSolver.java` - Verlet cloth: 5x8 grid, spacing `0.1`, diagonal rest length `0.14141999`, two locked corners `[0][0]` and `[4][0]`, one `DistanceConstraint` per structural/diagonal edge, update capped at 10 ms steps (`field5`), damping `0.95` (0.75 for 100 ms after a grab-state transition), gravity `0.015`, wind acceleration `(-ax, ay, az) * 0.1 * dt`, wind speed clamped to `0.2`, thread sleeps `10 ms`, solver runs `2` constraint iterations per point per tick.
- `ClothCloakUpdater.java` - cloak UV maps for `22x17` and `64x32` textures (`field3`..`field8` for the legacy layout, `field9`..`field14` for the HD layout), rotates `180°` Y then `180°` Z, translates `-0.15` Z before drawing.
- `CloakTextureSlicer.java` - cloak atlases: aspect must be `2.0 ± 0.01`, else it is treated as a plain cape; low quality clamps to `22x<16*n>` and `17n x 32n`; `method7(v, num, den)` is rounded integer scaling.
- `ShaderCloakRenderer.java` - JIT shader cloak: one `ShaderPass`, uniform set `GlslBuiltin`, samplers from the `Alert6` asset, pipeline injected via `ShaderInjectedPipeline`, `OUT_SIZE` uniform set from render width/height.
- `VanillaCapeManager.java`, `CosmeticPreviewManager.java`, `Outfit.java`, `OutfitManager.java`, `CosmeticCompatibility*.java`, `PlayerModelPartMap/Visibility`.

Skin/model: `...\cosmetics\skin\SkinLayerRenderer.java`, `BodyOverlayLayerRenderer.java`, `HatLayerRenderer.java`, `LegacySkinLayerRenderer.java`, `SkullSkinLayerRenderer.java`, `CustomizableCube.java` (per-face polygons with overlay inflation; 8x8 UV cells), `CubeListBuilder.java`, `SkinDataCache.java`, `SkinOverlayDetector.java`, `SolidPixelWrapper.java`.

Gecko model/animation: `...\cosmetics\gecko\BedrockModel.java` (JSON `bones`, `cape`, `description`), `BedrockBone.java`, `ModelCube.java`, `ModelQuad.java`, `PolyMesh.java`, `CubeMesh.java`, `AnimationControllerImpl.java`, `AnimationJsonParser.java`, `AnimationKeyframeParser.java`, `AnimationStateMachine.java`, `AnimationTicker.java`, `BoneHierarchyBuilder.java`, `GeoModelSerializer.java`, `MolangFunctionRegistry.java`, `MeshPassRunner.java`, task classes (`AttachToOwnerTask`, `LookAtOwnerTask`, `LookAtBlockTask`, `MoveToOwnerTask`, `TeleportToOwnerTask`, `WanderPositionResolver`).

Emotes: `...\cosmetics\emote\EmoteManager.java` (protos `UseEmoteRequest`/`UseEmotePush`, `UpdateEquippedEmotesRequest`, `StopEmoteRequest`; `BiMap<Integer, EmoteDefinition>`; per-UUID state map), `Emote.java`, `EmoteImpl.java`, `EmoteDefinition.java`, `EmoteAnimator.java` (Morph timeline: active when `number >= morph.getStart() && number < start+length`; morphs become `MorphRenderer`s, retired into a sink list), `EmoteModel.java`, `EmoteModelRenderer.java`, `EmoteRenderLayer.java`, `BOBJMesh.java` (`@VersionGate(max=7)` legacy path, `min=6` modern path; chooses `ColorsaturationTask` vs `LegacyBOBJMesh`), `LegacyBOBJMesh.java`, `BOBJModel.java`, `MorphTimeline.java`, `MorphTracker.java`, `MorphTransform.java`, `PhysicsPoint.java`, `DistanceConstraint.java`, equipment conditions (`BooleanEquipCondition`, `StateEquipCondition`, `TimeEquipCondition`, `PatternEquipCondition`, `NamedEquipCondition`, `LiteralEquipCondition`, `LiquidEquipCondition`, `TemperatureEquipCondition`, `ConditionalOutfitTree`, `EquipConditionPredicate`).

Molang: `...\cosmetics\molang\MolangRuntime.java` (`20.0` ticks-per-second constant, query variables `query.x/y/z_velocity`, `absolute_speed`, `ground_speed`), `EvaluatorImpl.java`, `MolangExprCompiler.java`, `MolangStmtCompiler.java`, `MolangScope.java`, `QueryDefaults.java`, `QueryTransition.java`, `MolangBuiltinFunctions.java` plus one class per builtin (`MolangMathLerp`, `LerpRotate`, `MinAngle`, `DiceRoll`, `Random`, `Sin/Cos/Tan` and radian variants, `Clamp`, `Mod`, ...).

Sprays: `...\cosmetics\SprayManager.java` - spray texture is `900x600`, max `8` placed sprays, scroll rotates `±2°`, sounds `lunar:sound/spray/spraySound{1..4}.ogg`, catalogue `lunar:sprays.json`, per-player `LinkedList<SprayPlacementTracker>`, raycast `SprayHitResult`/`MissResult`. `SprayEntry.java`, `SprayPlacement.java` (interface: entry, position `Vector3f`, face `HorsestatsType_2`, rotation, bounding corners `Horsestats20Extension2[]`, id), `SprayPlacementImpl.java`, `SprayPlacementTracker.java`.

---

## 6. HUD elements

Shared renderer stack: `...\ui\hud\TypedHudRenderer.java` (typed text renderers; default padding `8.0F`, line gap `16.0F`, string extension draws `[value]` with colour brackets), `HudElementBase.java` (per-element `scale` FloatOption default `1.0`, anchor, x/y, width/height, `GuiIterator`), `HudAnchor.java` (10 anchors; `PAD = 2.0F`, `BOTTOM_CENTER_REACH = 30.0F`; mouse-zone = thirds of the screen), `HudComponent.java`, `HudRow.java`, `HudLine.java`, `HudRenderContext.java`, `HudComponentDecorator.java`, `TextHudComponent.java`, `TextureHudComponent.java`, `ItemStackHudComponent.java`, `HorizontalHudRow.java`, `TwoColumnHudComponent.java`, `PaddedHudComponent.java`, `ScrollableHudComponent.java`, `ToggleHudComponent.java`, `HudElementRegistryImpl.java` (walks `Client.method109().method40()` tree, includes children behind `AlertExtension`).

Per-element classes under `R:\src\reference\java\com\moonsworth\lunar\client\mod\hud`:

| file | element | key logic/constants |
|---|---|---|
| `fps\Fps.java` | FPS | HUD size `HudSize.method1(10,18,22,50,56,62)`, anchor TOP_LEFT, text `fps` + `mc.bridge$getDebugFPS()`, option `reverseOrder` |
| `cps\Cps.java` | CPS | left/right clicks via `CpsListener` |
| `clock\Clock.java` | Clock | formats `h:mm`, `h:mm a`, `HH:mm`; options `militaryTime`, `showAmPm`; updates on `EventSecond`; anchor TOP_RIGHT |
| `coordinates\Coordinates.java` + `CoordinatesHud.java` + `CoordinatesHudEntry.java` | XYZ + chunk render counts + biome + facing | children X/Y/Z/C/Biome/Direction, options `showWhileTyping`, `textShadow`, `background`, `border`, `borderThickness` 0.5-3 default 0.5, `backgroundColor` `0x6F000000`, `borderColor` `0xA0000000`, mode enum, `copyCoords` modifier keybind, `moveChildrenIndividually`, `decimalCoordinates` |
| `keystrokes\Keystrokes.java` + `CustomKeystrokeKey.java` | WASD/space/mouse keys | options `keystrokesMode`, `keyStrokesClicks`, `leftCPS`, `rightCPS`, `keyStrokesMovement`, `keyStrokesSpacebar`, `useArrows`, `textShadow`, `border`, `innerBorder`, colours (`borderColor -1`, `textColor -1`, `textPressedColor -16777216`, `backgroundColor 0x6F000000` = 1862270976, `backgroundPressedColor 0x6FFFFFFF` = 1879048191), `boxSize` 18 (10..32), `borderThickness` 1 (0.5..3), `keyFadeDelay` 75 ms (0..500), `spacebarThickness` 1 (1..4.25), `animate`, `animationType` STACKED, `timerType` HALF |
| `ping\Ping.java`, `PingHud.java`, `PingNametag.java` | ping ms | server ping model |
| `tab\Tab.java` | tab list | custom tab overlay |
| `scoreboard\Scoreboard.java` | sidebar | render/parse overrides |
| `bossbar\Bossbar.java` | boss bar | position/colour options |
| `actionbar\ActionBar.java` | action bar text | |
| `armorstatus` (feature dir `armorstatus`, 24 files) | armour + durability | item icons, bars child |
| `inventoryhud\InventoryHud.java` | inventory HUD | |
| `itemcounter\ItemCounter.java` + `ItemCounterElement.java` | item counts | |
| `directionhud\DirectionHud.java` | compass strip | |
| `daycounter\DayCounter.java` | day count | |
| `f3display\F3Display.java` + `F3DisplayModule.java` | F3 panel | |
| `horsestats\HorseStats.java` | horse stats | |
| `memory\Memory.java` | RAM | |
| `packdisplay\PackDisplay.java` | resource pack name | |
| `playtime\Playtime.java` | session playtime | |
| `serveraddress\ServerAddress.java` | server IP | |
| `shaderpackdisplay\ShaderPackDisplay.java` | shader pack | |
| `stopwatch\Stopwatch.java` + `StopwatchCounter.java` + `StopwatchTimer.java` | stopwatch | |
| `waila\Waila.java` + `WailaHud.java` | block/entity info | |
| `audiosubtitles\AudioSubtitles.java` | sound subtitles | |

`R:\src\reference\java\com\moonsworth\lunar\client\config\ModsSettings.java` wires all of these into the tree; `R:\src\reference\java\com\moonsworth\lunar\client\config\option\...` carries the shared option defaults.

---

## 7. Apollo / networking

- Manager: `...\network\apollo\ApolloModuleManager.java` - `ItemMapHandler<String, ApolloModuleHandler>`, JSON channel id `"apollo:json"`, single-thread executor `lunar-apollo-manager-thread`, `IdentityHashMap<Class<? extends ApolloModule>, String>`, Proto/JSON conversion via `JsonFormat`.
- Handler base: `...\network\apollo\ApolloModuleHandler.java` - `Options options`, `method1()` returns the module's `Option` list, `method2()` returns the protobuf message classes it consumes, `enable()`/`disable()`, `sendPacket(Message)` goes through `ThreadModuleDump63.method4().method84().method16(msg, channel)`.
- Concrete handlers (one per module): `AutoTextHotkey`, `Beam`, `Border`, `Chat`, `ColoredFire`, `Combat`, `Cooldown`, `Cosmetic`, `Entity`, `Glint`, `Glow`, `HeightLimit`, `Hologram`, `Inventory`, `Limb`, `Marker`, `ModSetting`, `Nametag`, `NickHider`, `Notification`, `PacketEnrichment`, `PayNow`, `RichPresence`, `Saturation`, `ServerLink`, `ServerRule`, `StaffMod`, `Stopwatch`, `Team`, `Tebex`, `Title`, `TntCountdown`, `Vignette`, `Waypoint`. Support: `ApolloPacketUtils.java`, `ApolloTypeRegistry.java`, `ApolloButtonRenderer.java`, `OptionsImpl.java`, `ProtoConverter.java` (UUID <-> `Uuid{high64, low64}`, `Instant` <-> `Timestamp`, `UuidAndUsername`, `Vector3i/Vector3f/Vector2i`, `Direction` off `HorsestatsType_2.getId() + 1`).
- Cosmetic handler specifics: `...\network\apollo\CosmeticApolloHandler.java` - consumes `EquipNpcCosmeticsMessage`, `UnequipNpcCosmeticsMessage`, `ResetNpcCosmeticsMessage`, `StartNpcEmoteMessage`, `StopNpcEmoteMessage`, `ResetNpcEmotesMessage`, `DisplaySprayMessage`, `RemoveSprayMessage`, `ResetSpraysMessage`; dummy UUID `new UUID(0,0)`; tracks equipped-cosmetic and emote UUID sets; on disable removes players from the model and emote managers.
- WebSocket: `...\network\websocket\WebSocketClientHandler.java` - `org.java_websocket` `Draft_6455`, URI `ServiceEndpoints.method5() + "/game"`, headers `Accept: application/x-protobuf`, `sentry-trace`, `User-Agent: Lunar Client <version>`, `X-Initiator`; connect timeout `30000`; protocol is `HelloMessage` with `UuidAndUsername`, then RSA/AES `EncryptionRequest`/`EncryptionResponse` against `MinecraftSessionService`, `AuthSuccessMessage`, `ClientboundWebSocketMessage`/`ServerboundWebSocketMessage`. `ReconnectBackoff.java`: base `15000` ms (or `1000` for `RECONNECT_DELAY_IMMEDIATE`), doubles per attempt, cap `120000`; JWT auth re-use from `WebSocketRichClosePush` validated by `exp`.
- Other WS pieces: `AssetServerClient.java`, `WebSocketRpcChannel.java`, `PromotionMessageHandler.java`, `AnalyticsCounters.java`.
- Server discovery/ping: `...\network\server\ServerPinger.java`, `ServerSrvLookup.java`, `ServerAddressBook(Impl).java`, `ServerIconManager.java`, `ServerBlocklist.java`, `ServerBrandWatcher.java`, `PluginChannelRegistry.java`, `PluginMessageHandler.java`, `PingEntryStore.java`, `PingStatistics.java`, `PingHistory.java`, `PinnedServerManager.java`, `ServerDiscoveryManager.java`, `ServerMappings.java`.
- Mumble voice: `...\network\mumble\MumbleLink.java`, `LinkData.java`, `MumbleVec.java` and `...\mumble\` in the client package.
- Chat/commands: `...\chat\ConversationManager.java` (conversations, embeds, stickers, link previews, profanity filter), `...\command\ClientCommand.java`, `CommandParser.java`, argument parsers (`IntegerArgumentParser`, `PlayerArgumentParser`, `GreedyStringArgumentParser`, `DurationArgumentParser`), `CommandCompleter.java`.

---

## 8. Porting shortlist (20 files, grouped by our crates)

Paths are reference-tree unless marked main. "Gap" cites research/46 rows (verified in research/49 where marked G-xx).

### ojbs-core
1. `R:\src\reference\java\...\client\config\option\AbstractOption.java` - the option model we must mirror: id, codec, traits, default, update listeners, JSON. Underpins every settings row.
2. `...\client\config\ModsSettings.java` - exact `mods.json` shape `{"details":[], "features":{modId:[options]}}` and the full mod list; answers how per-mod files mirror the global file (gap: UI save-on-change coalescing, 46:69).
3. `...\client\config\option\ColorOption.java` - packed ARGB storage, alpha forcing, chroma application, `0.015F` HSB equality, JSON `chroma/hue` keys. Directly feeds gap G-03 (HSV picker, 46:66/49) on the data side.
4. `...\client\network\apollo\ApolloModuleHandler.java` + `ApolloModuleManager.java` - handler contract (`method1` options, `method2` message set, `sendPacket` channel) to mirror in our Apollo dispatch (gap G-01, 46:141).
5. `...\client\network\apollo\ProtoConverter.java` - canonical proto to Java conversions (UUID high/low, timestamps, vectors, direction enum `+1`). Use as the reference for our serde types.
6. `...\client\config\option\KeyBind.java` - `{alt, shift, control, value}` JSON layout for keybinds (gap: multi-modifier capture, 46:67).

### ojbs-render
7. `...\client\cosmetics\ClothCloakSolver.java` - full Verlet cloth spec (5x8, 2 iterations, damping 0.95/0.75, gravity 0.015, wind clamp 0.2, 10 ms step). Directly answers the "solver spec" blocker of gap 46:43 (cloth cloak simulation).
8. `...\client\cosmetics\CloakTextureSlicer.java` - cape/cloak atlas math: aspect 2.0 gate, 22x17/64x32 targets, rounding helper.
9. `...\client\cosmetics\CosmeticModelRenderer.java` - hat/bodyspace transforms (90° X for hats, `-0.1` hat offset, sneak `+0.2`Y, turntable angle `/20 * 180/π`) for the bone-anchor rows (46:42).
10. `...\client\cosmetics\emote\EmoteAnimator.java` - morph timeline semantics (start/length window, renderer pooling, one-deep retirement). Feeds gap G-12 playback animator (46:117).
11. `...\client\cosmetics\emote\BOBJMesh.java` - BOBJ mesh version gates and the legacy modern split for emote geometry.
12. `...\client\cosmetics\skin\CustomizableCube.java` - cube/face UV layout with overlay inflation, the base of skin-layer rendering (gap: skeleton + vw weights, 46:120).
13. `...\client\cosmetics\molang\MolangRuntime.java` + `EvaluatorImpl.java` - query scope and 20 TPS constant for Molang evaluation (gap: GeckoLib pose evaluation, 46:96).
14. `...\client\ui\hud\HudAnchor.java` - the 10-anchor placement model, `PAD 2.0`, `BOTTOM_CENTER_REACH 30.0`, thirds-based mouse anchor. Directly closes the verify item in 46:189.

### ojbs-cosmetics
15. `...\client\cosmetics\CosmeticManager.java` - ownership per UUID, category lookups, cloth-solver cache, 22x17/64x32 cloak renderers: the service shape to mirror.
16. `...\client\cosmetics\SprayManager.java` - spray lifecycle, 900x600 texture, max 8, `±2°` scroll, 4 sound variants, placement tracking (gap: emote/spray wheel overlay, 46:220).
17. `...\client\config\profile\ModProfileManager.java` + `ModProfile.java` - profile directory layout (`controls/general/mods/performance.json`), `profile_manager.json`, clone-on-create, switch-on-tick, default names `Arena PvP / Hypixel Skyblock / UHC` matching `R:\src\main\resources\assets\profiles` (gap: profile rail cap 8, 46:68).

### ojbs-agent
18. `R:\src\reference\java\com\moonsworth\lunar\v1_8\mixin\GuiIngameForgeMixin.java` - exact HUD injection point (`renderRecordOverlay` invoke) and event ordering, plus the chat `drawChat` redirect. The template for our HUD hook.
19. `R:\src\reference\java\com\moonsworth\lunar\mixin\mixin\RendererLivingEntityMixin.java` - per-entity render interception set (passSpecialRender wrap, doRender redirect/wrap, nametag 64/32 range). The concrete method list behind gap G-02 (per-entity 3D hook, 46:27).

### ojbs-launch / java/ojbs-helper
20. `...\client\config\JsonFileConfig.java` + `...\client\ui\menu\ModMenuWidget.java` - atomic-ish JSON read/write with crash reporting, and the menu tab/search/list/profile structure with its widget composition. Feeds the menu rows G-04/G-05 (46:60-64) in `OjbsScreen`.

---

## Notes

- `module-renames.tsv` is the index between older dossiers (research/20-38) and this tree; a path from an old doc will usually appear as the first column.
- `R:\src\main\resources\lang\lunar\en_US.json` (7,827 lines) is the display-name source: `features.<ID>.details.{name,description}` plus settings strings - useful for naming our modules.
- `R:\src\reference\java\...\client\mod\misc\debug\OptionDumpMod.java` writes `optionManagerStructure_dump.txt` and `featureStructure_dump.txt` (counts of categories/options/sliders/colours per container) - if a matching build is ever run, those dumps are the definitive option inventory.
- `HudSize.java` exists only in the main tree (`R:\src\main\java\...\client\ui\hud\HudSize.java`), not the reference tree.
