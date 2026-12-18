# 59 - Every vanilla 1.8.9 class Lunar patches: Mixin, ASM and OptiFine inventory

Date: 2026-12-18. Read-only research. No file under `crates/`, `java/` or an existing
`research/*.md` was modified; the only new repo file is this one. Scratch: `%TEMP%\swarm\patches\`.

**Inputs.** `%USERPROFILE%\.lunarclient\offline\multiver\`: `lunar.jar` (19,499 classes at
`%TEMP%\lunar-re`), `legacy-0.1.0-SNAPSHOT-all-nomappings.jar` (mixin configs + mixin classes at
`%TEMP%\lunar-legacy-all`), `genesis-0.1.0-SNAPSHOT-all.jar` (Ichor runtime at
`%TEMP%\lunar-genesis-all`), `common-...jar`, `lunar-platform-mappings-v1_8.jar` (`.kin` name maps),
`OptiFine_v1_8.jar` (xdelta patch set), `optifine-...jar` (xdelta helper). Vanilla reference:
`%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar` (2,507 classes) plus
`research/mcp/1.8.9/joined.srg` (notch <-> MCP). Genesis module manifests come from
`research/17/lunar-harvest/jar/META-INF/lunar/genesis/`. Prior notes read first: 41, 32, 28, 26, 02,
25, 46.

**Tags.** **[LOCAL]** read from an artifact on this machine; **[INFERRED]** deduced from shape or
names, not directly observed. Every count below is reproducible from the scratch TSVs named in section 12.

## 1. Where Lunar's patch list actually lives

There is no single plaintext "patched classes" file. The list is the union of four mechanisms,
and each one names its targets differently:

1. **Mixin configs** - 64 `mixins.*.json` files in `legacy-...jar`, 933 mixin entries total.
   Each config has a `package` and a list of relative mixin class names; each mixin class carries
   `@Mixin` annotations naming the vanilla/OptiFine classes it edits. Genesis module manifests
   (`META-INF/lunar/genesis/*.json`) gate every config by platform and version range; **51 configs
   are active on `v1_8` for platform `all` or `optifine`** [LOCAL]. The legacy bundle also carries
   `mixins.legacy_lunar_combined.json`, `mixins.legacy_optifine_combined.json` and
   `mixins.legacy_bridge_combined.json`, which are not listed in the genesis manifests but use the
   same `$v1_8`/`$v1_7` member aliases; they are included in the table with their config named.
2. **Ichor name mappings** - `lunar-platform-mappings-v1_8.jar` carries the `.kin` payloads that
   rename MCP names to the merged runtime namespace, including `$v1_8`/`$v1_7` member tags
   (research 19). A mixin written against `RenderLivingBase` still resolves on 1.8 because the
   mapping stage rewrites it to the 1.8 name (`RendererLivingEntity`). I used
   `v1_8_inflight_vanilla.kin` to resolve 47 of the 84 otherwise-unknown targets (37 remained
   cross-version/Forge).
3. **Ichor ASM transformer units** - registered by
   `com.moonsworth.lunar.client.gqwdqjhazvgdtj.mksjajrovaxcwz` in `lunar.jar`; these are
   `ClassNode` visitors keyed by class-name prefix, not a per-class list (research 41, section 3).
4. **OptiFine xdelta patches** - `OptiFine_v1_8.jar!/patch/<obf>.class.xdelta` (1,050 class
   patches + md5), applied at the `OPTIFINE_PATCH` stage *before* any Mixin, so every Lunar mixin
   targets OptiFine's already-patched shape (research 32/41).

**The patcher is ASM tree, not javassist.** [LOCAL] `pyfuxaiyslhtqy` extends Ichor's
`lspkjfnqlckgoq` and rewrites `InsnList` nodes; the Mixin engine is SpongePowered Mixin 0.8.7 with
MixinExtras 0.5.5 (research 41). `javassist` is shaded in `lunar.jar` (194 classes) but is not on
the Minecraft patch path.

## 2. Numbers

| metric | count | source |
|---|---:|---|
| mixin configs parsed | 64 | legacy jar |
| configs manifest-active on v1_8 (all/optifine) | 51 | genesis manifests |
| mixin entries in configs | 933 | `mixin-index.csv` |
| mixin classes that resolve to a 1.8 target | 759 | `target-detail.tsv` |
| distinct vanilla classes targeted | **323** of 2,507 (12.9%) | `per-target.tsv` |
| distinct `net/optifine` classes targeted | 24 | `per-target.tsv` |
| distinct authlib classes targeted | 5 | `per-target.tsv` |
| distinct Lunar classes targeted | 4 | `per-target.tsv` |
| cross-version / Forge targets that do not exist in 1.8.9 | 37 | `per-target.tsv` |
| patch entries against vanilla targets (methods+fields) | 6,337 | `target-detail.tsv` |
| distinct callback methods/fields | 4,489 | `target-detail.tsv` |
| `@Inject` (SpongePowered) | 870 | dump |
| `@Inject` (Lunar `eovileienemtnz`) | 1,085 | dump |
| `@Redirect` | 149 | dump |
| MixinExtras wrappers (`WrapOperation` 272, `WrapWithCondition` 107, `WrapMethod` 34, `ModifyReturnValue` 10) | 423 | dump |
| `Modify*` (`ModifyExpressionValue` 106, `ModifyVariable` 36, `ModifyArg` 29, `ModifyConstant` 28, `ModifyArgs` 2) | 201 | dump |
| `@Overwrite` | 38 on vanilla targets (54 total incl. OptiFine/authlib/Lunar) | dump |
| `@Accessor` / `@Invoker` | 3 / 37 | dump |
| `@Shadow` / `@Unique` | 2,040 / 670 | dump |
| interfaces merged into vanilla classes | 259 across 225 classes | `table-all-targets.md` |
| `@Unique` members merged | 313 methods + 284 fields | `table-all-targets.md` |
| OptiFine-patched vanilla classes | **218** | `OptiFine_v1_8.jar` |
| OptiFine and Lunar both patch | **66** | intersection |
| union of classes touched by Lunar or OptiFine | 475 of 2,507 (18.9%) | computed |

`@At` distribution over the 1,955 injectors [LOCAL]: `INVOKE` 800, `HEAD` 449, `FIELD` 124,
`TAIL` 113, `RETURN` 103, `CONSTANT` 15, `NEW` 11, `INVOKE_STRING` 9, `STORE` 6,
`INVOKE_ASSIGN` 4, `MIXINEXTRAS:EXPRESSION` 1. 200 use `ordinal=`, 102 use `shift=`.

## 3. Reading the inventory table

One row per vanilla class, sorted by how many mixin classes edit it.

- **notch** - the 1.8.9 obfuscated name as shipped in `1.8.9.jar`; **MCP** - the joined.srg name.
- **mix** - distinct mixin classes whose `@Mixin` resolves to this class on 1.8.
- **inj** - `@Inject` + Lunar `@eovileienemtnz` callbacks; **redir** - `@Redirect`;
  **wrap** - MixinExtras `WrapOperation` + `WrapWithCondition` + `WrapMethod`;
  **mod** - `ModifyExpressionValue` + `ModifyVariable` + `ModifyArg(s)` + `ModifyConstant`;
  **ovw** - `@Overwrite` (the whole method is replaced).
- **+iface** - interfaces merged into the class (Lunar's bridge interfaces, e.g.
  `INetHandlerPlayClient` on `NetHandlerPlayClient`); **+meth/+field** - `@Unique` members merged
  in, i.e. new state and helpers Lunar adds to the class.
- **configs** - the mixin configs that own those mixins (shortened); `+OF` = OptiFine-only
  variant, `+Forge` = Forge-only variant.

The table counts what is *declared by 1.8-resolvable mixins*, not what runs on every launch:
individual callbacks are additionally gated by `@eovileienemtnz`/`qhvmkkmexssiei` version ranges
(section 5.9) and by feature toggles.

## 4. Full inventory: 323 vanilla classes

| # | notch | MCP | mix | inj | redir | wrap | mod | ovw | +iface | +meth | +field | configs |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | `ave` | `net/minecraft/client/Minecraft` | 32 | 174 | 9 | 66 | 7 | 0 | 3 | 32 | 23 | legacy_lunar_combined.json;lunar_event-entity.json;lunar_event-gui.json;lunar_event-input.json |
| 2 | `bfk` | `net/minecraft/client/renderer/EntityRenderer` | 28 | 112 | 9 | 47 | 21 | 0 | 1 | 22 | 8 | legacy_lunar_combined.json;legacy_lunar_v1_8.json;lunar_event-entity.json;lunar_event-player.json |
| 3 | `bjl` | `net/minecraft/client/renderer/entity/RendererLivingEntity` | 22 | 33 | 6 | 13 | 13 | 0 | 2 | 17 | 10 | legacy+OF_combined.json;legacy_lunar_combined.json;lunar_event-entity.json;lunar_event-player.json |
| 4 | `bcy` | `net/minecraft/client/network/NetHandlerPlayClient` | 20 | 147 | 0 | 12 | 0 | 2 | 2 | 12 | 0 | legacy_lunar_combined.json;lunar_event-chat.json;lunar_event-entity.json;lunar_event-item.json |
| 5 | `axu` | `net/minecraft/client/gui/GuiScreen` | 15 | 30 | 2 | 19 | 2 | 0 | 1 | 1 | 4 | legacy_lunar_combined.json;lunar_event-chat.json;lunar_event-gui.json;lunar_event-input.json |
| 6 | `bfr` | `net/minecraft/client/renderer/RenderGlobal` | 15 | 85 | 3 | 11 | 9 | 1 | 1 | 13 | 12 | legacy+OF_combined.json;legacy_bridge_combined.json;legacy_lunar_combined.json;lunar_event-render.json |
| 7 | `bln` | `net/minecraft/client/renderer/entity/RenderPlayer` | 14 | 25 | 2 | 9 | 4 | 0 | 2 | 3 | 8 | legacy_lunar_combined.json;lunar_event-render.json;lunar_ext-replay.json;lunar_feature-apollo.json |
| 8 | `avo` | `net/minecraft/client/gui/GuiIngame` | 13 | 121 | 7 | 19 | 22 | 0 | 2 | 23 | 15 | legacy_lunar_combined.json;lunar_event-chat.json;lunar_event-render.json;lunar_ext-optifine+OF.json |
| 9 | `bjh` | `net/minecraft/client/renderer/entity/RenderItem` | 13 | 127 | 16 | 9 | 17 | 0 | 1 | 2 | 5 | legacy_lunar_combined.json;lunar_event-item.json;lunar_event-render.json;lunar_ext-optifine+OF.json |
| 10 | `ek` | `net/minecraft/network/NetworkManager` | 13 | 9 | 3 | 0 | 0 | 0 | 1 | 0 | 2 | legacy_lunar_combined.json;lunar_event-server.json;lunar_feature-optimizations.json;lunar_feature-stats.json |
| 11 | `bew` | `net/minecraft/client/entity/EntityPlayerSP` | 12 | 15 | 0 | 4 | 0 | 0 | 1 | 0 | 0 | legacy_lunar_combined.json;lunar_event-chat.json;lunar_event-entity.json;lunar_event-player.json |
| 12 | `adm` | `net/minecraft/world/World` | 11 | 36 | 1 | 1 | 2 | 0 | 3 | 3 | 3 | legacy_lunar_combined.json;lunar_event-entity.json;lunar_event-player.json;lunar_event-world.json |
| 13 | `amy` | `net/minecraft/world/chunk/Chunk` | 11 | 42 | 3 | 5 | 1 | 0 | 1 | 7 | 0 | legacy_lunar_combined.json;lunar_event-entity.json;lunar_event-world.json;lunar_feature-optimizations.json |
| 14 | `awv` | `net/minecraft/client/gui/GuiChat` | 10 | 18 | 0 | 4 | 7 | 0 | 1 | 2 | 1 | legacy_lunar_combined.json;lunar_event-chat.json;lunar_event-input.json;lunar_feature-apollo+OF.json |
| 15 | `bda` | `net/minecraft/client/multiplayer/PlayerControllerMP` | 10 | 50 | 0 | 2 | 0 | 0 | 1 | 5 | 0 | legacy_lunar_combined.json;lunar_event-entity.json;lunar_event-player.json;lunar_event-world.json |
| 16 | `bmh` | `net/minecraft/client/renderer/texture/TextureMap` | 10 | 13 | 1 | 3 | 0 | 0 | 1 | 4 | 2 | legacy+OF_combined.json;legacy_lunar_combined.json;lunar_ext-forge+Forge.json;lunar_ext-optifine+OF.json |
| 17 | `avh` | `net/minecraft/client/settings/GameSettings` | 10 | 53 | 4 | 1 | 0 | 0 | 2 | 1 | 3 | legacy+OF_combined.json;legacy_lunar_combined.json;lunar_event-gui.json;lunar_ext-optifine+OF.json |
| 18 | `bpx` | `net/minecraft/client/audio/SoundManager` | 9 | 11 | 0 | 22 | 0 | 0 | 1 | 2 | 1 | legacy_lunar_combined.json;lunar_ext-replay.json;lunar_feature-emotes.json;lunar_lib-audio.json |
| 19 | `beb` | `net/minecraft/client/particle/EntityFX` | 9 | 17 | 0 | 0 | 2 | 0 | 1 | 1 | 8 | lunar_ext-optifine+OF.json;lunar_feature-optimizations.json;lunar_feature-options.json;lunar_lib-bridge-impl.json |
| 20 | `pk` | `net/minecraft/entity/Entity` | 9 | 33 | 0 | 1 | 1 | 1 | 2 | 5 | 7 | legacy_lunar_combined.json;lunar_feature-apollo.json;lunar_feature-emotes.json;lunar_feature-optimizations.json |
| 21 | `avn` | `net/minecraft/client/gui/FontRenderer` | 8 | 8 | 2 | 0 | 5 | 8 | 3 | 8 | 11 | legacy_lunar_combined.json;lunar_ext-optifine+OF.json;lunar_lib-bridge-impl.json |
| 22 | `biu` | `net/minecraft/client/renderer/entity/RenderManager` | 8 | 50 | 11 | 2 | 0 | 0 | 1 | 5 | 3 | legacy_lunar_combined.json;lunar_event-render.json;lunar_feature-optimizations.json;lunar_lib-bridge-impl.json |
| 23 | `avb` | `net/minecraft/client/settings/KeyBinding` | 8 | 8 | 0 | 4 | 0 | 0 | 1 | 0 | 2 | lunar_ext-forge+Forge.json;lunar_feature-options.json;lunar_lib-bridge-impl.json;lunar_lib-features.json |
| 24 | `bet` | `net/minecraft/client/entity/AbstractClientPlayer` | 7 | 15 | 0 | 0 | 0 | 1 | 1 | 2 | 4 | legacy_lunar_combined.json;lunar_event-player.json;lunar_event-render.json;lunar_event-server.json |
| 25 | `biv` | `net/minecraft/client/renderer/entity/Render` | 7 | 8 | 0 | 2 | 6 | 0 | 0 | 1 | 0 | legacy_lunar_combined.json;lunar_feature-apollo.json;lunar_lib-bridge-impl.json |
| 26 | `azh` | `net/minecraft/client/gui/GuiMultiplayer` | 6 | 16 | 0 | 3 | 0 | 0 | 1 | 4 | 1 | lunar_feature-hostedworld.json;lunar_feature-safety.json;lunar_feature-servers.json;lunar_lib-bridge-impl.json |
| 27 | `azk` | `net/minecraft/client/gui/ServerListEntryNormal` | 6 | 11 | 5 | 0 | 0 | 0 | 1 | 1 | 1 | legacy_bridge_combined.json;lunar_ext-forge+Forge.json;lunar_feature-hostedworld.json;lunar_feature-servers.json |
| 28 | `ayl` | `net/minecraft/client/gui/inventory/GuiContainer` | 6 | 25 | 0 | 9 | 4 | 0 | 1 | 6 | 1 | legacy_lunar_combined.json;lunar_event-gui.json;lunar_feature-options.json;lunar_lib-bridge-impl.json |
| 29 | `bfn` | `net/minecraft/client/renderer/ItemRenderer` | 6 | 62 | 2 | 10 | 2 | 0 | 1 | 1 | 5 | legacy_lunar_combined.json;lunar_event-render.json;lunar_ext-optifine+OF.json;lunar_ext-replay.json |
| 30 | `pr` | `net/minecraft/entity/EntityLivingBase` | 6 | 26 | 0 | 6 | 3 | 2 | 2 | 3 | 2 | legacy_lunar_combined.json;lunar_event-entity.json;lunar_event-player.json;lunar_feature-emotes.json |
| 31 | `bec` | `net/minecraft/client/particle/EffectRenderer` | 5 | 13 | 0 | 3 | 4 | 0 | 1 | 1 | 1 | legacy_lunar_combined.json;lunar_feature-optimizations.json;lunar_lib-bridge-impl.json |
| 32 | `bjf` | `net/minecraft/client/renderer/entity/RenderEntityItem` | 5 | 3 | 2 | 1 | 3 | 0 | 0 | 0 | 1 | lunar_event-item.json;lunar_event-render.json;lunar_ext-forge+Forge.json;lunar_lib-render.json |
| 33 | `bky` | `net/minecraft/client/renderer/entity/layers/LayerHeldItem` | 5 | 18 | 0 | 2 | 0 | 0 | 1 | 2 | 0 | lunar_event-item.json;lunar_event-render.json;lunar_feature-apollo.json;lunar_feature-cosmetics.json |
| 34 | `wn` | `net/minecraft/entity/player/EntityPlayer` | 5 | 12 | 0 | 0 | 3 | 0 | 3 | 1 | 1 | lunar_event-entity.json;lunar_event-player.json;lunar_lib-bridge-impl.json;lunar_lib-features.json |
| 35 | `zx` | `net/minecraft/item/ItemStack` | 5 | 10 | 0 | 1 | 5 | 0 | 1 | 6 | 5 | lunar_event-entity.json;lunar_ext-optifine+OF.json;lunar_feature-apollo.json;lunar_lib-bridge-impl.json |
| 36 | `ie` | `net/minecraft/network/play/client/C01PacketChatMessage` | 5 | 0 | 1 | 2 | 2 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json;lunar_feature-apollo-server-rule.json |
| 37 | `axp` | `net/minecraft/client/gui/GuiIngameMenu` | 4 | 5 | 0 | 0 | 1 | 0 | 1 | 2 | 10 | lunar_event-server.json;lunar_feature-hostedworld.json;lunar_feature-settings-ui.json;lunar_lib-bridge-impl.json |
| 38 | `aya` | `net/minecraft/client/gui/GuiMainMenu` | 4 | 5 | 0 | 2 | 0 | 0 | 1 | 2 | 0 | legacy_lunar_combined.json;lunar_feature-main-menu.json;lunar_lib-bridge-impl.json |
| 39 | `avt` | `net/minecraft/client/gui/GuiNewChat` | 4 | 19 | 7 | 11 | 9 | 0 | 1 | 14 | 11 | legacy_lunar_combined.json;lunar_event-chat.json;lunar_feature-hud-caching.json;lunar_lib-bridge-impl.json |
| 40 | `axv` | `net/minecraft/client/gui/GuiSelectWorld` | 4 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 1 | legacy_lunar_v1_8.json;lunar_lib-bridge-impl.json |
| 41 | `awi` | `net/minecraft/client/gui/GuiSlot` | 4 | 6 | 0 | 9 | 0 | 0 | 1 | 0 | 1 | lunar_ext-forge+Forge.json;lunar_ext-optifine+OF.json;lunar_lib-bridge-impl.json |
| 42 | `bbj` | `net/minecraft/client/model/ModelBiped` | 4 | 6 | 0 | 0 | 0 | 0 | 2 | 3 | 1 | lunar_event-render.json;lunar_feature-cosmetics.json;lunar_lib-bridge-impl.json |
| 43 | `bct` | `net/minecraft/client/model/ModelRenderer` | 4 | 8 | 0 | 2 | 0 | 0 | 2 | 1 | 1 | lunar_ext-optifine+OF.json;lunar_lib-bridge-impl.json |
| 44 | `bqs` | `net/minecraft/client/renderer/OpenGlHelper` | 4 | 5 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | legacy_bridge_combined.json;lunar_feature-hud-caching.json;lunar_lib-bridge-impl.json;lunar_lib-render.json |
| 45 | `bje` | `net/minecraft/client/renderer/entity/RenderBiped` | 4 | 1 | 1 | 1 | 1 | 2 | 0 | 0 | 3 | legacy_lunar_combined.json;lunar_event-render.json;lunar_feature-optimizations.json;lunar_lib-core.json |
| 46 | `bkn` | `net/minecraft/client/renderer/entity/layers/LayerArmorBase` | 4 | 8 | 0 | 0 | 0 | 3 | 0 | 1 | 1 | legacy_lunar_combined.json;lunar_event-render.json;lunar_lib-bridge-impl.json |
| 47 | `bly` | `net/minecraft/client/renderer/texture/AbstractTexture` | 4 | 0 | 0 | 0 | 0 | 0 | 3 | 2 | 0 | lunar_ext-optifine+OF.json;lunar_lib-bridge-impl.json;lunar_lib-render.json |
| 48 | `bhc` | `net/minecraft/client/renderer/tileentity/TileEntityRendererDispatcher` | 4 | 12 | 0 | 0 | 2 | 0 | 0 | 4 | 0 | legacy_lunar_combined.json;lunar_ext-replay.json;lunar_feature-optimizations.json |
| 49 | `bhk` | `net/minecraft/client/renderer/tileentity/TileEntitySkullRenderer` | 4 | 11 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json;lunar_feature-cosmetics.json |
| 50 | `auo` | `net/minecraft/scoreboard/Scoreboard` | 4 | 11 | 0 | 0 | 0 | 1 | 2 | 1 | 0 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json;lunar_lib-core.json |
| 51 | `afh` | `net/minecraft/block/Block` | 3 | 15 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | legacy_lunar_combined.json;lunar_ext-optifine+OF.json;lunar_lib-bridge-impl.json |
| 52 | `net/minecraft/client/ClientBrandRetriever` | `net/minecraft/client/ClientBrandRetriever` | 3 | 0 | 0 | 0 | 0 | 3 | 0 | 0 | 0 | lunar_ext-forge+Forge.json;lunar_lib-core.json |
| 53 | `bex` | `net/minecraft/client/entity/EntityOtherPlayerMP` | 3 | 3 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-entity.json;lunar_lib-bridge-impl.json;lunar_lib-core.json |
| 54 | `awh` | `net/minecraft/client/gui/GuiPlayerTabOverlay` | 3 | 3 | 3 | 5 | 7 | 0 | 1 | 2 | 3 | legacy_lunar_combined.json;lunar_event-player.json;lunar_lib-bridge-impl.json |
| 55 | `azo` | `net/minecraft/client/gui/GuiScreenResourcePacks` | 3 | 4 | 1 | 0 | 0 | 1 | 1 | 3 | 2 | legacy_bridge_combined.json;lunar_event-resourcepack.json;lunar_lib-bridge-impl.json |
| 56 | `aze` | `net/minecraft/client/gui/inventory/GuiEditSign` | 3 | 4 | 0 | 0 | 2 | 0 | 1 | 0 | 0 | lunar_event-server.json;lunar_ext-optifine+OF.json;lunar_lib-bridge-impl.json |
| 57 | `bbr` | `net/minecraft/client/model/ModelPlayer` | 3 | 3 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-render.json;lunar_lib-bridge-impl.json |
| 58 | `bdf` | `net/minecraft/client/multiplayer/ServerList` | 3 | 4 | 0 | 1 | 0 | 0 | 1 | 0 | 0 | lunar_feature-servers.json;lunar_lib-bridge-impl.json |
| 59 | `bdc` | `net/minecraft/client/network/NetworkPlayerInfo` | 3 | 0 | 0 | 0 | 2 | 0 | 2 | 0 | 1 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 60 | `bfx` | `net/minecraft/client/renderer/Tessellator` | 3 | 4 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 61 | `bfd` | `net/minecraft/client/renderer/WorldRenderer` | 3 | 4 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 62 | `bkp` | `net/minecraft/client/renderer/entity/layers/LayerCape` | 3 | 1 | 1 | 3 | 3 | 0 | 1 | 1 | 0 | lunar_feature-cosmetics.json;lunar_feature-emotes.json;lunar_lib-bridge-impl.json |
| 63 | `azp` | `net/minecraft/client/resources/ResourcePackListEntry` | 3 | 9 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | legacy_bridge_combined.json;lunar_feature-packpreviews.json;lunar_lib-bridge-impl.json |
| 64 | `bnm` | `net/minecraft/client/resources/ResourcePackRepository` | 3 | 11 | 1 | 0 | 0 | 1 | 0 | 1 | 0 | legacy_bridge_combined.json;lunar_event-resourcepack.json;lunar_lib-core.json |
| 65 | `bnp` | `net/minecraft/client/resources/SkinManager` | 3 | 0 | 0 | 1 | 1 | 0 | 1 | 0 | 1 | legacy_lunar_combined.json;lunar_feature-hostedworld.json;lunar_lib-bridge-impl.json |
| 66 | `bot` | `net/minecraft/client/resources/model/ModelBakery` | 3 | 7 | 2 | 0 | 2 | 2 | 0 | 4 | 1 | legacy_lunar_combined.json;lunar_ext-optifine+OF.json;lunar_feature-optimizations.json |
| 67 | `blr` | `net/minecraft/client/shader/ShaderGroup` | 3 | 2 | 0 | 1 | 0 | 0 | 1 | 0 | 0 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 68 | `zw` | `net/minecraft/item/Item` | 3 | 1 | 0 | 0 | 1 | 0 | 1 | 0 | 1 | legacy_lunar_combined.json;lunar_feature-apollo.json;lunar_lib-bridge-impl.json |
| 69 | `gz` | `net/minecraft/network/play/server/S38PacketPlayerListItem` | 3 | 9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json;lunar_event-server.json |
| 70 | `pf` | `net/minecraft/potion/PotionEffect` | 3 | 4 | 0 | 1 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json;lunar_lib-core.json |
| 71 | `lx` | `net/minecraft/server/management/ServerConfigurationManager` | 3 | 8 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | lunar_ext-forge+Forge.json;lunar_feature-hostedworld.json |
| 72 | `aky` | `net/minecraft/tileentity/TileEntityChest` | 3 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 73 | `ez` | `net/minecraft/util/ChatStyle` | 3 | 0 | 0 | 0 | 2 | 0 | 3 | 0 | 2 | lunar_lib-bridge-impl.json |
| 74 | `agi` | `net/minecraft/block/BlockDoublePlant` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | legacy_lunar_combined.json |
| 75 | `akc` | `net/minecraft/block/BlockTallGrass` | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | legacy_lunar_combined.json |
| 76 | `bpa` | `net/minecraft/client/audio/PositionedSound` | 2 | 2 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json;lunar_event-sound.json |
| 77 | `bpz` | `net/minecraft/client/audio/SoundHandler` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 5 | 4 | lunar_event-sound.json;lunar_lib-bridge-impl.json |
| 78 | `avp` | `net/minecraft/client/gui/Gui` | 2 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json;lunar_ext-optifine+OF.json |
| 79 | `avs` | `net/minecraft/client/gui/GuiButton` | 2 | 0 | 0 | 2 | 0 | 0 | 1 | 0 | 0 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 80 | `aww` | `net/minecraft/client/gui/GuiConfirmOpenLink` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json;lunar_lib-features.json |
| 81 | `axh` | `net/minecraft/client/gui/GuiDisconnected` | 2 | 4 | 0 | 0 | 0 | 0 | 2 | 8 | 7 | lunar_feature-server-reconnect.json;lunar_lib-bridge-impl.json |
| 82 | `axj` | `net/minecraft/client/gui/GuiErrorScreen` | 2 | 1 | 0 | 1 | 2 | 0 | 1 | 3 | 2 | lunar_feature-safety.json;lunar_lib-bridge-impl.json |
| 83 | `ayb` | `net/minecraft/client/gui/GuiVideoSettings` | 2 | 2 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | lunar_event-render.json;lunar_feature-options.json |
| 84 | `awy` | `net/minecraft/client/gui/GuiYesNo` | 2 | 5 | 0 | 1 | 2 | 0 | 1 | 6 | 5 | lunar_feature-safety.json;lunar_lib-bridge-impl.json |
| 85 | `ayu` | `net/minecraft/client/gui/inventory/GuiContainerCreative` | 2 | 2 | 0 | 2 | 0 | 0 | 1 | 1 | 0 | lunar_event-gui.json;lunar_lib-bridge-impl.json |
| 86 | `azc` | `net/minecraft/client/gui/inventory/GuiInventory` | 2 | 2 | 2 | 0 | 0 | 0 | 1 | 1 | 0 | lunar_lib-bridge-impl.json |
| 87 | `awz` | `net/minecraft/client/multiplayer/GuiConnecting` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json;lunar_lib-server-resolver.json |
| 88 | `bde` | `net/minecraft/client/multiplayer/ServerData` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 5 | lunar_feature-servers.json;lunar_lib-bridge-impl.json |
| 89 | `bdb` | `net/minecraft/client/multiplayer/WorldClient` | 2 | 3 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-server.json;lunar_lib-bridge-impl.json |
| 90 | `beo` | `net/minecraft/client/particle/EntityDiggingFX` | 2 | 1 | 0 | 1 | 6 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json;lunar_ext-optifine+OF.json |
| 91 | `bgf` | `net/minecraft/client/renderer/BlockModelRenderer` | 2 | 4 | 2 | 0 | 0 | 0 | 0 | 1 | 1 | legacy_lunar_combined.json;lunar_ext-optifine+OF.json |
| 92 | `bfl` | `net/minecraft/client/renderer/GlStateManager` | 2 | 16 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | lunar_feature-hud-caching.json;lunar_lib-bridge-impl.json |
| 93 | `ayw` | `net/minecraft/client/renderer/InventoryEffectRenderer` | 2 | 3 | 0 | 1 | 1 | 0 | 0 | 1 | 1 | legacy_lunar_combined.json;lunar_event-gui.json |
| 94 | `bma` | `net/minecraft/client/renderer/ThreadDownloadImageData` | 2 | 5 | 1 | 0 | 0 | 2 | 1 | 0 | 1 | lunar_ext-optifine+OF.json;lunar_lib-bridge-impl.json |
| 95 | `bgo` | `net/minecraft/client/renderer/block/model/FaceBakery` | 2 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 96 | `bht` | `net/minecraft/client/renderer/chunk/RenderChunk` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 97 | `biz` | `net/minecraft/client/renderer/entity/RenderFish` | 2 | 6 | 0 | 8 | 0 | 0 | 0 | 1 | 3 | legacy_lunar_combined.json |
| 98 | `biw` | `net/minecraft/client/renderer/entity/RenderXPOrb` | 2 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 99 | `bks` | `net/minecraft/client/renderer/entity/layers/LayerCustomHead` | 2 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json;lunar_event-render.json |
| 100 | `bmi` | `net/minecraft/client/renderer/texture/TextureAtlasSprite` | 2 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json |
| 101 | `bmj` | `net/minecraft/client/renderer/texture/TextureManager` | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_feature-cosmetics.json;lunar_lib-bridge-impl.json |
| 102 | `bml` | `net/minecraft/client/renderer/texture/TextureUtil` | 2 | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | lunar_lib-bridge-impl.json;lunar_lib-report.json |
| 103 | `bhb` | `net/minecraft/client/renderer/tileentity/TileEntityBeaconRenderer` | 2 | 5 | 6 | 0 | 0 | 0 | 1 | 0 | 3 | lunar_lib-bridge-impl.json |
| 104 | `bhh` | `net/minecraft/client/renderer/tileentity/TileEntityMobSpawnerRenderer` | 2 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | lunar_feature-options.json |
| 105 | `bhj` | `net/minecraft/client/renderer/tileentity/TileEntitySignRenderer` | 2 | 0 | 0 | 3 | 1 | 1 | 0 | 0 | 1 | lunar_ext-optifine+OF.json;lunar_feature-optimizations.json |
| 106 | `bnc` | `net/minecraft/client/resources/FileResourcePack` | 2 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json;lunar_lib-core.json |
| 107 | `bls` | `net/minecraft/client/shader/Shader` | 2 | 1 | 1 | 0 | 1 | 0 | 2 | 0 | 0 | lunar_lib-bridge-impl.json;lunar_lib-shaders.json |
| 108 | `k` | `net/minecraft/command/ICommand` | 2 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 109 | `b` | `net/minecraft/crash/CrashReport` | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json;lunar_lib-report.json |
| 110 | `pz` | `net/minecraft/entity/DataWatcher` | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | legacy_lunar_v1_8.json;lunar_lib-bridge-impl.json |
| 111 | `uv` | `net/minecraft/entity/effect/EntityLightningBolt` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 2 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 112 | `um` | `net/minecraft/entity/item/EntityArmorStand` | 2 | 0 | 0 | 1 | 0 | 0 | 1 | 0 | 0 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 113 | `uz` | `net/minecraft/entity/item/EntityItem` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-player.json;lunar_lib-bridge-impl.json |
| 114 | `vo` | `net/minecraft/entity/monster/EntityEnderman` | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-entity.json;lunar_lib-bridge-impl.json |
| 115 | `wa` | `net/minecraft/entity/monster/EntitySkeleton` | 2 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 116 | `tp` | `net/minecraft/entity/passive/EntityHorse` | 2 | 14 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json |
| 117 | `lf` | `net/minecraft/entity/player/EntityPlayerMP` | 2 | 4 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-entity.json;lunar_lib-bridge-impl.json |
| 118 | `wm` | `net/minecraft/entity/player/InventoryPlayer` | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-player.json;lunar_lib-bridge-impl.json |
| 119 | `wq` | `net/minecraft/entity/projectile/EntityArrow` | 2 | 4 | 0 | 4 | 0 | 0 | 1 | 0 | 0 | lunar_event-entity.json;lunar_lib-bridge-impl.json |
| 120 | `ur` | `net/minecraft/entity/projectile/EntityFishHook` | 2 | 6 | 0 | 0 | 0 | 0 | 1 | 1 | 1 | lunar_feature-stats.json;lunar_lib-bridge-impl.json |
| 121 | `aai` | `net/minecraft/item/ItemPotion` | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-player.json;lunar_lib-bridge-impl.json |
| 122 | `za` | `net/minecraft/item/ItemTool` | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | lunar_lib-bridge-impl.json |
| 123 | `lm` | `net/minecraft/network/NetHandlerPlayServer` | 2 | 6 | 0 | 6 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json;lunar_lib-core.json |
| 124 | `ff` | `net/minecraft/network/Packet` | 2 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 125 | `js$b` | `net/minecraft/network/ServerStatusResponse$Serializer` | 2 | 0 | 0 | 2 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 126 | `jc` | `net/minecraft/network/handshake/client/C00Handshake` | 2 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | lunar_lib-core.json |
| 127 | `im` | `net/minecraft/network/play/client/C17PacketCustomPayload` | 2 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 128 | `gg` | `net/minecraft/network/play/server/S3FPacketCustomPayload` | 2 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 129 | `nt$a` | `net/minecraft/profiler/Profiler$Result` | 2 | 18 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 130 | `nb` | `net/minecraft/stats/StatFileWriter` | 2 | 2 | 0 | 0 | 0 | 0 | 2 | 2 | 5 | lunar_feature-analytics.json;lunar_lib-bridge-impl.json |
| 131 | `aug` | `net/minecraft/util/AxisAlignedBB` | 2 | 2 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | lunar_lib-bridge-impl.json |
| 132 | `a` | `net/minecraft/util/EnumChatFormatting` | 2 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | lunar_feature-optimizations.json;lunar_lib-bridge-impl.json |
| 133 | `eu` | `net/minecraft/util/IChatComponent` | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | lunar_lib-bridge-impl.json |
| 134 | `bev` | `net/minecraft/util/MovementInputFromOptions` | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_event-input.json;lunar_lib-bridge-impl.json |
| 135 | `jy` | `net/minecraft/util/ResourceLocation` | 2 | 8 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 136 | `avl` | `net/minecraft/util/Timer` | 2 | 5 | 1 | 0 | 0 | 0 | 1 | 0 | 1 | legacy_lunar_combined.json;lunar_lib-bridge-impl.json |
| 137 | `atg` | `net/minecraft/world/storage/MapData` | 2 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 138 | `afb` | `net/minecraft/block/BlockBarrier` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 139 | `ahc` | `net/minecraft/block/BlockGlass` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 140 | `ahv` | `net/minecraft/block/BlockLiquid` | 1 | 3 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | legacy_lunar_combined.json |
| 141 | `akd` | `net/minecraft/block/BlockPane` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 142 | `aly` | `net/minecraft/block/state/BlockStateBase` | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 1 | 1 | lunar_lib-bridge-impl.json |
| 143 | `avi` | `net/minecraft/client/LoadingScreenRenderer` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 144 | `bpf` | `net/minecraft/client/audio/PositionedSoundRecord` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 145 | `ava` | `net/minecraft/client/gui/ChatLine` | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 7 | 5 | lunar_lib-bridge-impl.json |
| 146 | `ayj` | `net/minecraft/client/gui/GuiControls` | 1 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-features.json |
| 147 | `axb` | `net/minecraft/client/gui/GuiCreateWorld` | 1 | 0 | 0 | 1 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json |
| 148 | `axs` | `net/minecraft/client/gui/GuiDownloadTerrain` | 1 | 5 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_feature-servers.json |
| 149 | `ayy` | `net/minecraft/client/gui/GuiEnchantment` | 1 | 0 | 0 | 2 | 0 | 0 | 0 | 1 | 0 | legacy_lunar_combined.json |
| 150 | `axe` | `net/minecraft/client/gui/GuiGameOver` | 1 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-core.json |
| 151 | `ayi` | `net/minecraft/client/gui/GuiKeyBindingList` | 1 | 0 | 0 | 0 | 0 | 2 | 0 | 1 | 2 | lunar_feature-options.json |
| 152 | `ayi$b` | `net/minecraft/client/gui/GuiKeyBindingList$KeyEntry` | 1 | 6 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | lunar_feature-options.json |
| 153 | `axl` | `net/minecraft/client/gui/GuiLanguage` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 154 | `axl$a` | `net/minecraft/client/gui/GuiLanguage$List` | 1 | 6 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | lunar_lib-ui.json |
| 155 | `axn` | `net/minecraft/client/gui/GuiOptions` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 156 | `avv` | `net/minecraft/client/gui/GuiOverlayDebug` | 1 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 157 | `azu` | `net/minecraft/client/gui/GuiResourcePackList` | 1 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 158 | `axi` | `net/minecraft/client/gui/GuiScreenAddServer` | 1 | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | lunar_feature-servers.json |
| 159 | `ayo` | `net/minecraft/client/gui/GuiScreenBook` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 160 | `awm` | `net/minecraft/client/gui/GuiSpectator` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 161 | `avw` | `net/minecraft/client/gui/GuiTextField` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 162 | `avq` | `net/minecraft/client/gui/MapItemRenderer` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 163 | `azl` | `net/minecraft/client/gui/ServerSelectionList` | 1 | 8 | 0 | 2 | 1 | 0 | 1 | 6 | 6 | lunar_feature-hostedworld.json |
| 164 | `ayd` | `net/minecraft/client/gui/achievement/GuiAchievement` | 1 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_feature-options.json |
| 165 | `aye` | `net/minecraft/client/gui/achievement/GuiAchievements` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 166 | `ayt` | `net/minecraft/client/gui/inventory/CreativeCrafting` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_event-player.json |
| 167 | `ayr` | `net/minecraft/client/gui/inventory/GuiChest` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 168 | `ays` | `net/minecraft/client/gui/inventory/GuiCrafting` | 1 | 0 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | lunar_feature-options.json |
| 169 | `azb` | `net/minecraft/client/gui/inventory/GuiScreenHorseInventory` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 170 | `net/minecraft/client/main/Main` | `net/minecraft/client/main/Main` | 1 | 2 | 1 | 0 | 0 | 0 | 0 | 0 | 19 | lunar_lib-core.json |
| 171 | `bbo` | `net/minecraft/client/model/ModelBase` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 172 | `bbh` | `net/minecraft/client/model/ModelHorse` | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 173 | `bbi` | `net/minecraft/client/model/ModelHumanoidHead` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 174 | `bbz` | `net/minecraft/client/model/ModelSkeletonHead` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 175 | `bcz` | `net/minecraft/client/multiplayer/ChunkProviderClient` | 1 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | lunar_event-world.json |
| 176 | `bdc$1` | `net/minecraft/client/network/NetworkPlayerInfo$1` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_event-server.json |
| 177 | `bdg` | `net/minecraft/client/network/OldServerPinger` | 1 | 0 | 1 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 178 | `bdj` | `net/minecraft/client/particle/Barrier` | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | lunar_ext-optifine+OF.json |
| 179 | `bdk` | `net/minecraft/client/particle/EntityBreakingFX` | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | lunar_ext-optifine+OF.json |
| 180 | `bds` | `net/minecraft/client/particle/EntityFootStepFX` | 1 | 1 | 5 | 0 | 0 | 0 | 0 | 1 | 0 | legacy_lunar_combined.json |
| 181 | `bdv` | `net/minecraft/client/particle/EntityHugeExplodeFX` | 1 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 182 | `bdu` | `net/minecraft/client/particle/EntityLargeExplodeFX` | 1 | 1 | 0 | 4 | 1 | 0 | 0 | 1 | 0 | legacy_lunar_combined.json |
| 183 | `auz` | `net/minecraft/client/renderer/ActiveRenderInfo` | 1 | 0 | 0 | 4 | 1 | 0 | 0 | 2 | 0 | lunar_ext-replay.json |
| 184 | `bge` | `net/minecraft/client/renderer/BlockFluidRenderer` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 185 | `bgc` | `net/minecraft/client/renderer/BlockModelShapes` | 1 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 186 | `bgd` | `net/minecraft/client/renderer/BlockRendererDispatcher` | 1 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 187 | `avd` | `net/minecraft/client/renderer/GLAllocation` | 1 | 6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 188 | `bfs` | `net/minecraft/client/renderer/ImageBufferDownload` | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | lunar_feature-cosmetics.json |
| 189 | `bfo` | `net/minecraft/client/renderer/ItemModelMesher` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 190 | `bff` | `net/minecraft/client/renderer/RegionRenderCache` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_v1_8.json |
| 191 | `bfr$a` | `net/minecraft/client/renderer/RenderGlobal$ContainerLocalRenderInformation` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 192 | `bfe` | `net/minecraft/client/renderer/WorldVertexBufferUploader` | 1 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 193 | `bgg` | `net/minecraft/client/renderer/block/model/BakedQuad` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 194 | `bgi` | `net/minecraft/client/renderer/block/model/BlockPartFace` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 195 | `bgr` | `net/minecraft/client/renderer/block/model/ItemCameraTransforms` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 196 | `bho` | `net/minecraft/client/renderer/chunk/ChunkRenderDispatcher` | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 197 | `bhw` | `net/minecraft/client/renderer/chunk/VisGraph` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 198 | `bic` | `net/minecraft/client/renderer/culling/Frustum` | 1 | 6 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 199 | `bjc` | `net/minecraft/client/renderer/entity/RenderGuardian` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_event-render.json |
| 200 | `bjv` | `net/minecraft/client/renderer/entity/RenderSheep` | 1 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_feature-apollo.json |
| 201 | `bko` | `net/minecraft/client/renderer/entity/layers/LayerArrow` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 202 | `blc` | `net/minecraft/client/renderer/entity/layers/LayerSheepWool` | 1 | 0 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | lunar_feature-apollo.json |
| 203 | `blz` | `net/minecraft/client/renderer/texture/DynamicTexture` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 204 | `bme` | `net/minecraft/client/renderer/texture/SimpleTexture` | 1 | 2 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_feature-cosmetics.json |
| 205 | `bjg` | `net/minecraft/client/renderer/tileentity/RenderItemFrame` | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 1 | 0 | lunar_ext-optifine+OF.json |
| 206 | `bfi` | `net/minecraft/client/renderer/tileentity/TileEntityItemStackRenderer` | 1 | 0 | 0 | 1 | 2 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 207 | `bmu` | `net/minecraft/client/renderer/vertex/VertexFormat` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 208 | `bmx` | `net/minecraft/client/resources/AbstractResourcePack` | 1 | 2 | 0 | 0 | 0 | 1 | 1 | 1 | 0 | lunar_lib-bridge-impl.json |
| 209 | `bna` | `net/minecraft/client/resources/DefaultResourcePack` | 1 | 2 | 0 | 0 | 0 | 1 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 210 | `bnb` | `net/minecraft/client/resources/FallbackResourceManager` | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 211 | `bnd` | `net/minecraft/client/resources/FolderResourcePack` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-core.json |
| 212 | `bnq` | `net/minecraft/client/resources/I18n` | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-translation.json |
| 213 | `bns` | `net/minecraft/client/resources/LanguageManager` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | lunar_lib-bridge-impl.json |
| 214 | `bnn` | `net/minecraft/client/resources/SimpleReloadableResourceManager` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 215 | `bno` | `net/minecraft/client/resources/SimpleResource` | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 1 | lunar_lib-bridge-impl.json |
| 216 | `bnz` | `net/minecraft/client/resources/data/AnimationFrame` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 217 | `boa` | `net/minecraft/client/resources/data/AnimationMetadataSection` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 218 | `bnw` | `net/minecraft/client/resources/data/IMetadataSection` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 219 | `bny` | `net/minecraft/client/resources/data/IMetadataSerializer` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 220 | `bon` | `net/minecraft/client/resources/data/TextureMetadataSection` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 221 | `bos` | `net/minecraft/client/resources/model/BuiltInModel` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 222 | `boq` | `net/minecraft/client/resources/model/IBakedModel` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 223 | `bor` | `net/minecraft/client/resources/model/ModelRotation` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 224 | `bow` | `net/minecraft/client/resources/model/SimpleBakedModel` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 225 | `bow$a` | `net/minecraft/client/resources/model/SimpleBakedModel$Builder` | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 226 | `box` | `net/minecraft/client/resources/model/WeightedBakedModel` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 227 | `bfw` | `net/minecraft/client/shader/Framebuffer` | 1 | 0 | 3 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 228 | `blq` | `net/minecraft/client/shader/ShaderManager` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 229 | `blv` | `net/minecraft/client/shader/ShaderUniform` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 230 | `m` | `net/minecraft/command/ICommandSender` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 231 | `ph` | `net/minecraft/entity/EntityAgeable` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 232 | `ps` | `net/minecraft/entity/EntityLiving` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 233 | `lh` | `net/minecraft/entity/EntityTrackerEntry` | 1 | 20 | 0 | 19 | 0 | 0 | 1 | 2 | 2 | lunar_lib-bridge-impl.json |
| 234 | `bfc` | `net/minecraft/entity/boss/BossStatus` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_event-server.json |
| 235 | `ug` | `net/minecraft/entity/boss/EntityDragon` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 236 | `xa` | `net/minecraft/entity/item/EntityEnderPearl` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 237 | `uy` | `net/minecraft/entity/item/EntityFallingBlock` | 1 | 3 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 238 | `wt` | `net/minecraft/entity/item/EntityFireworkRocket` | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 239 | `uo` | `net/minecraft/entity/item/EntityItemFrame` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 240 | `va` | `net/minecraft/entity/item/EntityMinecart` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 241 | `uq` | `net/minecraft/entity/item/EntityPainting` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 242 | `vj` | `net/minecraft/entity/item/EntityTNTPrimed` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json |
| 243 | `pp` | `net/minecraft/entity/item/EntityXPOrb` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 244 | `vl` | `net/minecraft/entity/monster/EntityBlaze` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 245 | `vn` | `net/minecraft/entity/monster/EntityCreeper` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 246 | `vr` | `net/minecraft/entity/monster/EntityGhast` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 247 | `vs` | `net/minecraft/entity/monster/EntityGiantZombie` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 248 | `vt` | `net/minecraft/entity/monster/EntityGuardian` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 249 | `vu` | `net/minecraft/entity/monster/EntityMagmaCube` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 250 | `vv` | `net/minecraft/entity/monster/EntityMob` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 251 | `vw` | `net/minecraft/entity/monster/EntityPigZombie` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 252 | `tm` | `net/minecraft/entity/passive/EntityAnimal` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 253 | `tk` | `net/minecraft/entity/passive/EntityBat` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 254 | `tv` | `net/minecraft/entity/passive/EntitySheep` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 255 | `wo` | `net/minecraft/entity/player/EnumPlayerModelParts` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 256 | `wl` | `net/minecraft/entity/player/PlayerCapabilities` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 257 | `wy` | `net/minecraft/entity/projectile/EntityThrowable` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 258 | `xd` | `net/minecraft/entity/projectile/EntityWitherSkull` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 259 | `et` | `net/minecraft/event/ClickEvent` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 260 | `ew` | `net/minecraft/event/HoverEvent` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 261 | `kb` | `net/minecraft/init/Bootstrap` | 1 | 3 | 0 | 1 | 0 | 0 | 0 | 1 | 0 | lunar_lib-core.json |
| 262 | `xi` | `net/minecraft/inventory/Container` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 263 | `xo` | `net/minecraft/inventory/ContainerChest` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 264 | `xk` | `net/minecraft/inventory/ContainerRepair` | 1 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 265 | `yg` | `net/minecraft/inventory/Slot` | 1 | 4 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 266 | `yj` | `net/minecraft/item/ItemArmor` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 267 | `yl` | `net/minecraft/item/ItemAxe` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 268 | `ym` | `net/minecraft/item/ItemBanner` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 269 | `yo` | `net/minecraft/item/ItemBlock` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 270 | `yt` | `net/minecraft/item/ItemBow` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 271 | `yv` | `net/minecraft/item/ItemBucket` | 1 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_event-world.json |
| 272 | `zs` | `net/minecraft/item/ItemFood` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 273 | `zv` | `net/minecraft/item/ItemHoe` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 274 | `aab` | `net/minecraft/item/ItemMap` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 275 | `aag` | `net/minecraft/item/ItemPickaxe` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 276 | `aaq` | `net/minecraft/item/ItemSpade` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 277 | `aay` | `net/minecraft/item/ItemSword` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 278 | `dn` | `net/minecraft/nbt/NBTTagCompound` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 279 | `du` | `net/minecraft/nbt/NBTTagList` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 280 | `ea` | `net/minecraft/nbt/NBTTagString` | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 281 | `dy` | `net/minecraft/nbt/NBTUtil` | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-core.json |
| 282 | `em` | `net/minecraft/network/PacketBuffer` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 283 | `js` | `net/minecraft/network/ServerStatusResponse` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json |
| 284 | `fn` | `net/minecraft/network/play/server/S0FPacketSpawnMob` | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 285 | `gv` | `net/minecraft/network/play/server/S14PacketEntity` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 286 | `pe` | `net/minecraft/potion/Potion` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 287 | `aum` | `net/minecraft/scoreboard/Score` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 288 | `auk` | `net/minecraft/scoreboard/ScoreObjective` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 289 | `aul` | `net/minecraft/scoreboard/ScorePlayerTeam` | 1 | 6 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 290 | `bpn` | `net/minecraft/server/integrated/IntegratedPlayerList` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_feature-hostedworld.json |
| 291 | `bpo` | `net/minecraft/server/integrated/IntegratedServer` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 292 | `lt` | `net/minecraft/server/management/PlayerProfileCache` | 1 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | lunar_lib-core.json |
| 293 | `ln` | `net/minecraft/server/network/NetHandlerHandshakeTCP` | 1 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-bridge-impl.json |
| 294 | `lo` | `net/minecraft/server/network/NetHandlerLoginServer` | 1 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_feature-hostedworld.json |
| 295 | `mw` | `net/minecraft/stats/StatBase` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 296 | `na` | `net/minecraft/stats/StatList` | 1 | 0 | 8 | 0 | 0 | 0 | 0 | 1 | 0 | lunar_feature-analytics.json |
| 297 | `mv` | `net/minecraft/stats/StatisticsFile` | 1 | 4 | 1 | 0 | 0 | 0 | 1 | 2 | 0 | lunar_feature-analytics.json |
| 298 | `add` | `net/minecraft/tileentity/MobSpawnerBaseLogic` | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | lunar_lib-core.json |
| 299 | `akw` | `net/minecraft/tileentity/TileEntity` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 300 | `aln` | `net/minecraft/tileentity/TileEntitySign` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_feature-optimizations.json |
| 301 | `cj` | `net/minecraft/util/BlockPos` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 302 | `cj$a` | `net/minecraft/util/BlockPos$MutableBlockPos` | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | lunar_lib-bridge-impl.json |
| 303 | `es` | `net/minecraft/util/ChatComponentStyle` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json |
| 304 | `ow` | `net/minecraft/util/DamageSource` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 305 | `cq` | `net/minecraft/util/EnumFacing` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 306 | `xg` | `net/minecraft/util/FoodStats` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 307 | `no` | `net/minecraft/util/LazyLoadBase` | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | lunar_lib-core.json |
| 308 | `eq` | `net/minecraft/util/MessageDeserializer2` | 1 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | legacy_lunar_combined.json |
| 309 | `avf` | `net/minecraft/util/MouseHelper` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_lib-listeners-shared.json |
| 310 | `beu` | `net/minecraft/util/MovementInput` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 311 | `auh` | `net/minecraft/util/MovingObjectPosition` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 312 | `avm` | `net/minecraft/util/Session` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 1 | lunar_lib-bridge-impl.json |
| 313 | `aui` | `net/minecraft/util/Vec3` | 1 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | lunar_lib-bridge-impl.json |
| 314 | `df` | `net/minecraft/util/Vec3i` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 315 | `atf` | `net/minecraft/util/Vec4b` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 316 | `adi` | `net/minecraft/world/Explosion` | 1 | 11 | 0 | 0 | 0 | 0 | 0 | 5 | 0 | lunar_event-world.json |
| 317 | `adp` | `net/minecraft/world/WorldSettings` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 318 | `ady` | `net/minecraft/world/biome/BiomeGenBase` | 1 | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 319 | `aec` | `net/minecraft/world/biome/WorldChunkManager` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 320 | `aef` | `net/minecraft/world/biome/WorldChunkManagerHell` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |
| 321 | `asw` | `net/minecraft/world/pathfinder/NodeProcessor` | 1 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 1 | lunar_lib-features.json |
| 322 | `atn` | `net/minecraft/world/storage/SaveFormatOld` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | lunar_event-world.json |
| 323 | `ato` | `net/minecraft/world/storage/WorldInfo` | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | lunar_lib-bridge-impl.json |

### 4.1 Where the weight sits, by subsystem

`notch` with `mixins/injects` from the table above (only classes with at least one mixin).

| subsystem | classes (`mix/inj`) | what Lunar is doing there |
|---|---|---|
| frame loop / hub | `ave` 32/174, `avi` 1/1, `bfw` 1/0 | frame hook, input pump, screen changes, framebuffer swap, custom loading screen |
| world renderer | `bfr` 15/85, `bfd` 3/4, `bht` 2/2, `bho` 1/0, `bff` 1/1, `bic` 1/6, `bfx` 3/4 | chunk update budget, terrain setup, sky, entity pass, frustum, buffer upload |
| entity renderer | `bjl` 22/33, `bln` 14/25, `bjh` 13/127, `biu` 8/50 | nametags, outlines, layers, held item, debug boxes, render dispatch |
| entity models | `bbj` 4/6, `bbr` 3/3, `bct` 4/8, `bot` 3/7 | model parts, model baking, item models |
| font | `avn` 8/8 (8 overwrites) | Lunar replaces the glyph renderer, width cache and string layout |
| textures | `bmh` 10/13, `bly` 4/0, `bma` 2/5, `bmj` 2/1, `bml` 2/2, `bmi` 2/0, `bme` 1/2, `blz` 1/0, `bfs` 1/0 | atlas sprites/models, cape/skin images, texture lifecycle |
| shaders | `blr` 3/2, `bls` 2/1, `blq` 1/0, `blv` 1/0 | shader resource provider, uniforms, group sizing |
| chunk / world | `amy` 11/42, `adm` 11/36 | light calc, chunk cache, world events |
| input | `axu` 15/30, `avh` 10/53, `avb` 8/8, `awv` 10/18 | mouse/key at screen level, key bindings and options |
| HUD / chat | `avo` 13/121, `avt` 4/19, `ava` 1/0, `awv` 10/18 | overlay render, chat lines, chat input, HUD caching |
| sound | `bpx` 9/11 (22 wraps), `bpz` 2/2 | sound manager/engine hooks, emotes, replay |
| networking | `bcy` 20/147, `ek` 13/9, `em` 1/0 | every inbound packet handler, channel lifecycle, compression |
| menus / loading | `azh` 6/16, `aya` 4/5, `axs` 1/5, `avi` 1/1 | main menu, multiplayer list, connecting screen, splash |
| player / controller | `bda` 10/50, `bew` 12/15, `bet` 7/15, `pk` 9/33 | click/dig/use, player state, skins/capes, entity bridge |

## 5. Patch primitives: what Lunar uses and what our transformer can say back

Counts are over 1.8-resolvable vanilla targets (section 2). "Ours" refers to
`crates/ojbs-agent/src/transformer.rs` as it stands: `StringConstantRule`, `RedirectRule`
(config `redirect:`), and the `MethodPatcher` API `replace_instruction`, `redirect_invocation`,
`insert_before_frame`. Only `noop`, `string:` and `redirect:` are wired into `build_registry`;
the body-edit primitives exist as API but have no config rule yet.

| Lunar primitive | count | shape | our equivalent | status |
|---|---:|---|---|---|
| `@Inject` | 870 | insert callback at `@At` point, optional `cancellable`, `CallbackInfo` | `insert_before_frame` (at a frame boundary) | partial - no `@At` matcher, no config rule, HEAD needs frame 0 |
| `@eovileienemtnz` (Lunar inject) | 1,085 | same, plus `int[] value`, `min/max` version range | same | partial |
| `@Redirect` | 149 | replace one invoke/field/new with a callback that returns the original value | `redirect_invocation` (invoke only, same descriptor) | partial - no field/new redirect |
| `@WrapOperation` | 272 | wrap one operation, callback receives `Operation<T>` | none | missing |
| `@WrapWithCondition` | 107 | wrap one operation with a boolean gate | none | missing |
| `@WrapMethod` | 34 | wrap the whole method | none | missing |
| `@ModifyExpressionValue` | 106 | edit the value an expression leaves on the stack | none | missing |
| `@ModifyVariable` | 36 | edit a local/arg at a point | none | missing |
| `@ModifyArg` / `@ModifyArgs` | 31 | edit an argument at an invoke | none | missing |
| `@ModifyConstant` | 28 | edit an `int`/`String`/etc. constant in the body | none (string constants are class-wide only) | missing |
| `@Overwrite` | 38 | replace an entire method with the mixin's copy | none | missing |
| `@Accessor` / `@Invoker` | 3 / 37 | generate a field getter/setter or method caller on the target | none | missing |
| `@Shadow` | 2,040 | reference target members from the callback | n/a (our callback is a separate class) | no edit |
| `@Unique` | 670 | merge new helper methods/fields into the target | none | missing |
| `@Final` / `@Mutable` | 322 / 26 | edit access flags of target members | none | missing |
| interface merge (mixin `implements`) | 259 | merge an interface into the target's `interfaces` | none | missing |
| `@Dynamic` | 80 | marker for OptiFine-generated methods | n/a | no edit |

**What our existing primitives cover.** `string:` is exact-String-constant replacement in the
constant pool and is safe by construction. `redirect:` covers the subset of `@Redirect` where the
replacement has the same descriptor and lives inside the same class - Lunar's 149 redirects often
change the descriptor (the callback takes extra captured locals) or retarget a field, so only a
fraction fit. `insert_before_frame` covers stack-neutral straight-line inserts at existing frames,
which is the right shape for many `@Inject(HEAD/INVOKE/RETURN)` callbacks, but it is not exposed as
a rule and cannot insert at offset 0 when the method has no explicit frame there.

### 5.1 Injection points

The matcher is the main missing primitive. Lunar's `@At` values, in priority order:
`INVOKE` (800), `HEAD` (449), `FIELD` (124), `TAIL` (113), `RETURN` (103), `CONSTANT` (15),
`NEW` (11), `INVOKE_STRING` (9), `STORE` (6), `INVOKE_ASSIGN` (4), `MIXINEXTRAS:EXPRESSION` (1).
A minimal useful matcher: INVOKE (owner+name+desc, ordinal, shift BEFORE/AFTER), FIELD
(owner+name+desc, opcode), CONSTANT (int/string, ordinal), NEW (type), HEAD, TAIL, RETURN.
200 callbacks use `ordinal=`, so ordinal is not optional.

### 5.2 Callback argument binding

Every callback reads the target method's parameters and (for `@Inject`) a `CallbackInfo` /
`CallbackInfoReturnable`. `insert_before_frame` can only read locals that the frame defines and
cannot write any. A general binder has to map the callback descriptor to local slots, push them,
call the callback, and (for cancellable injects) honour the callback's cancel flag. That means a
small amount of local writing or a per-injection generated trampoline - beyond the current
"stack-neutral, no local writes" contract.

### 5.3 Wrapper operations

`@WrapOperation`, `@WrapWithCondition` and `@WrapMethod` (413 uses) are Lunar's preferred style
for 1.8 because one callback can cover several call sites (`method = {...}` accepts a list). They
require: capture the receiver/arguments, call the callback with an `Operation`, and let the
callback decide whether to call the original. Implementing this means adding a synthetic method
to the target class (or a shared helper) and rewriting the call site - i.e. method addition plus
call-site rewrite, both missing.

### 5.4 Method bodies and members

`@Overwrite` (38 on vanilla) replaces whole methods; the biggest is `FontRenderer`, where
`wbyuiqhoavqmph` overwrites `loadGlyphTexture`, `readFontTexture`, `renderChar$v1_8`,
`renderDefaultChar`, `renderStringAtPos`, `renderUnicodeChar` and `getCharWidthFloat$optifine`.
`@Unique` adds 313 methods and 284 fields; `@Accessor`/`@Invoker` add 40 more. All of these are
class-structure edits (new members, constant-pool entries, `max_locals`), not in-place bytecode
edits.

### 5.5 Interfaces

259 interface merges across 225 classes. They are Lunar's bridge design: vanilla classes
implement Lunar's own interfaces so Lunar code can call `bridge$*` methods on them. Examples:
`NetHandlerPlayClient` gets `INetHandlerPlayClient` plus
`.../bvrkmolmfoqsuw/jbpbzxcvjlmnbp`; `World` gets `IBlockAccess` plus two Lunar interfaces;
`Entity` gets `.../khrvhptadvehie`; `RenderManager` gets `.../ciclyxmgdfdiwx`;
`GameSettings` and `KeyBinding` get `rrvzcuthhyqrov/...` bridges. Some are simple
`implements` additions, some also supply default methods.

### 5.6 Access flags

`@Final` (322) / `@Mutable` (26) flip `ACC_FINAL` on target fields so callbacks can write them.
This is a class-file flag edit; no bytecode moves.

### 5.7 Lunar's own annotations

`eovileienemtnz`, `qhvmkkmexssiei` and `byqwmwpvfvwdbn` are Ichor annotations
(`com.moonsworth.lunar.ichor.spwquykvtfghvw.*`, shipped in genesis). [LOCAL] `javap` shows
`eovileienemtnz` with `int[] value`, `int min`, `int max`, `String[] id`, `String minId`,
`String maxId`, `boolean inverted`, `boolean onReturn`; `qhvmkkmexssiei` has the same minus
`id`/`minId`/`maxId` plus `devOnly`. Ichor pairs them with SpongePowered annotations on the same
method and resolves them against the mapping set.

### 5.8 Version gating

[LOCAL] `com.moonsworth.lunar.ggpofjihetqbol.xqjpvupnwspita` (genesis) holds the ids:
`v1_7 = 1835204608`, `v1_8 = 1835204609`, `v1_12 = 1835204613`, up to `v26_4_1`. Mixin members are
suffixed `$v1_8`/`$v1_7`/`$v1_12` and annotation ranges select them, e.g.
`@eovileienemtnz(max = 1835204608)` is 1.7-only, `@eovileienemtnz(min = 1835204609)` is 1.8+.
The same range is evaluated in callback bodies (`xqjpvupnwspita.CURRENT >= 1835204609`), so a
`$v1_8` member and its runtime branch agree.

## 6. Deep dives: the classes that carry the client

Twelve targets, chosen by mixin count and by how much of Lunar's product surface they carry.
Each entry: what Lunar does, then the concrete spec for our transformer, then whether the
primitive exists today. Method references are `MCP name` = `notch#srg descriptor` resolved through
`lunar2searge_1.8.9.kin` + `joined.srg` (section 12).

### 6.1 `ave` = `net/minecraft/client/Minecraft` - 32 mixins, 174 injects, 3 interfaces, 32 added methods

The hub: frame loop, input dispatch, screen switching, world load, resource reload, framebuffer.
Interfaces merged: three Lunar bridge interfaces (from `lunar_lib-bridge-impl`).

Concrete hooks [LOCAL]:

- `runGameLoop` (`ave#av ()V`): `@Inject` HEAD/TAIL, `@WrapOperation` x4 and
  `@WrapWithCondition` x5 on fields/invokes in the loop body, `@Redirect` on one invoke
  (1.7 path: `Display.isActive`), `@ModifyExpressionValue` on one field read. This is the frame
  hook.
- `runTick` (`ave#s ()V`): `@Inject` HEAD/INVOKE/RETURN, `@WrapOperation` and
  `@WrapWithCondition` on the tick body, `@Redirect` on `runTickMouse`/`runTickKeyboard`.
- `displayGuiScreen` (`ave#a (Laxu;)V`): `@Inject` at `INVOKE setIngameNotInFocus` with
  `shift = AFTER` (un-press keys + drain mouse/keyboard queues), `@Inject` HEAD (event),
  `@WrapWithCondition` on `GuiNewChat.clearChatMessages`.
- `loadWorld` (`ave#a (Lbdb;Ljava/lang/String;)V`): `@WrapWithCondition` on `System.gc()`
  (cancel the full GC), `@Inject` HEAD/RETURN (world-load event), `@WrapWithCondition` on
  `IntegratedServer.initiateShutdown`.
- `resize` (`ave#a (II)V`): `@WrapMethod` - saves/restores `GuiChat.inputField` text around the
  resize.
- `getFramebuffer` (`ave#b ()Lbfw;`): `@Inject` HEAD cancellable - HUD caching swaps in its own
  framebuffer.
- `rightClickMouse` (`ave#ax ()V`) / `clickMouse` (`ave#aw ()V`) /
  `sendClickBlockToController` (`ave#b (Z)V`): the 1.7-style block-hit and swing fixes -
  `@WrapOperation` on `PlayerControllerMP.getIsHittingBlock`, `@Inject` HEAD on both click paths.
- `dispatchKeypresses` (`ave#Z ()V`): `@Inject` HEAD + `@WrapOperation` on
  `Keyboard.getEventKey/getEventKeyState` (input event).
- `refreshResources` (`ave#e ()V`): HEAD/RETURN/TAIL injects + wrap of `reloadResources`.
- `drawSplashScreen` (`ave#a (Lbmj;)V`): HEAD cancellable - Lunar draws its own loading screen.
- `shutdownMinecraftApplet` (`ave#g ()V`): HEAD - close the client.
- `getSystemTime` (`ave#J ()J`): HEAD - override the clock for replay/rewind.

Decompiled example - the System.gc cancel (`vdxpdwrysclyhe`):

```java
@Mixin(Minecraft.class)
public class vdxpdwrysclyhe {
   @WrapWithCondition(
      method = {"loadWorld(Lnet/minecraft/client/multiplayer/WorldClient;Ljava/lang/String;)V"},
      at = @At(value = "INVOKE", target = "Ljava/lang/System;gc()V"),
      require = 0
   )
   private boolean lunar$cancelSystemGC() { return false; }
}
```

**Our spec.**
- `ave#av ()V` HEAD: `insert_before_frame(0)` with a callback `Lojbs/Hooks;onFrame()V`.
  Today: `insert_before_frame` rejects offset 0 unless an explicit frame exists - needs the
  implicit-initial-frame extension.
- `ave#b ()Lbfw;` HEAD cancellable: replace with a field read of our own framebuffer holder.
  Today: needs `replace_instruction` + callback return; no config rule.
- `ave#a (Laxu;)V` at `INVOKE ave#o ()V` shift AFTER: `insert_before_frame` at the next frame.
  Today: no INVOKE matcher.
- `ave#a (Lbdb;Ljava/lang/String;)V` at `INVOKE java/lang/System.gc ()V`: drop the call.
  Today: `replace_instruction` cannot delete; a same-length `nop` fill could - extension.

### 6.2 `bfk` = `net/minecraft/client/renderer/EntityRenderer` - 28 mixins, 112 injects, 47 wraps, 21 modify

Camera, fog, FOV, world pass, rain, hurt camera. Also an OptiFine xdelta target, so every hook
sees OptiFine's shape.

- `setupFog` (`bfk#a (IF)V`): 18 `@WrapWithCondition` on fog calls - Lunar's fog pipeline.
- `updateCameraAndRender` (`bfk#a (FJ)V`): `@WrapOperation` x8, `@Redirect` x3, `@Inject`
  HEAD/TAIL/field `@ModifyExpressionValue`.
- `renderWorld` (`bfk#b (FJ)V`): `@Inject` HEAD/INVOKE/INVOKE_STRING, `@WrapWithCondition`.
- `orientCamera` (`bfk#f (F)V`): `@Inject` HEAD/TAIL, `@ModifyArg`, `@Redirect`,
  `@ModifyExpressionValue` on the camera-distance expression (see the MixinExtras
  `@Expression("(float) -?")` example in `exbummckekogmz`).
- `updateFogColor` (`bfk#i (F)V`): field injects + `@ModifyExpressionValue` + `@ModifyArg`.
- `getFOVModifier` (`bfk#a (FZ)F`): `@Inject` HEAD, `@WrapOperation`, `@ModifyReturnValue`,
  `@ModifyExpressionValue`.
- `renderRainSnow` (`bfk#c (F)V`): `@Inject` HEAD + `@Redirect` + `@ModifyExpressionValue`.
- `hurtCameraEffect` (`bfk#d (F)V`): `@ModifyArg`.
- `renderWorldPass` (`bfk#a (IFJ)V`): `@Inject` INVOKE/INVOKE_STRING + `@WrapWithCondition` x3.

**Our spec.** The highest-value single hook is `bfk#a (FJ)V` at HEAD and at the
`renderWorld` call: `insert_before_frame` + a static callback holding no state. The fog/wrap
family needs wrapper generation - not supported. Status: partial (HEAD only), wrappers missing.

### 6.3 `bfr` = `net/minecraft/client/renderer/RenderGlobal` - 15 mixins, 85 injects, 1 overwrite

Chunk render list, terrain setup, sky, entity pass.
- `updateChunks` (`bfr#a (J)V`): `@Inject` HEAD/INVOKE, `@WrapOperation` on
  `ChunkRenderDispatcher.updateChunkLater` (lazy chunk loading), `@Inject` cancellable at
  `RenderChunk.isChunkRegionEmpty$optifine` (decompiled `scuaeydnfkebcu`, below).
- `renderEntities` (`bfr#a (Lpk;Lbia;F)V`): 8 `@Inject` at CONSTANT/FIELD/INVOKE/
  INVOKE_STRING/RETURN - name-tag batching begin/flush, entity events.
- `renderSky` (`bfr#a (FI)V`): `@Inject` HEAD/INVOKE + `@ModifyArg` + `@ModifyExpressionValue` +
  field `@Redirect` (custom sky, render distance override).
- `setupTerrain` (`bfr#a (Lpk;DLbia;IZ)V`): `@Inject` HEAD/INVOKE + `@WrapOperation`.
- `isRenderEntityOutlines$v1_8 ()Z`: `@Overwrite` (entity outline toggle).

Decompiled `scuaeydnfkebcu` (optimizations; OptiFine-shaped):

```java
@Mixin(RenderGlobal.class)
public abstract class scuaeydnfkebcu {
   @Unique private int lunar$chunksToWait;

   @Redirect(method = {"renderSky$v1_8(Lnet/minecraft/client/renderer/BufferBuilder;FZ)V"},
       at = @At(value = "FIELD",
                target = "Lnet/minecraft/client/renderer/RenderGlobal;renderDistance$optifine$v1_8:I",
                opcode = 180, remap = false), require = 0)
   @Dynamic private int lunar$distanceOverride(RenderGlobal g) { return 256; }

   @WrapOperation(method = {"updateChunks$v1_8"}, at = @At(value = "INVOKE",
       target = "Lnet/minecraft/client/renderer/chunk/ChunkRenderDispatcher;updateChunkLater(Lnet/minecraft/client/renderer/chunk/RenderChunk;)Z"))
   private boolean lunar$rewindFlawlessChunk(ChunkRenderDispatcher d, RenderChunk c, Operation<Boolean> op) {
      return FlawlessFrames.get() ? d.updateChunkNow(c) : op.call(d, c);
   }

   @Inject(method = {"updateChunks$v1_8"},
       at = @At(value = "INVOKE", target = "Lnet/minecraft/client/renderer/chunk/RenderChunk;isChunkRegionEmpty$optifine()Z"),
       cancellable = true)
   private void lunar$onUpdateRenderers$v1_8(long l, CallbackInfo ci, @Share("lazyAmt") LocalIntRef amt) {
      int n = amt.get();
      if (n != 1) {
         if (this.lunar$chunksToWait <= 0) this.lunar$chunksToWait = n;
         else { this.lunar$chunksToWait--; ci.cancel(); }
      }
   }
}
```

**Our spec.** `bfr#a (J)V` at `INVOKE updateChunkLater (...)` -> wrapper (missing). A cheaper first
step: `@Inject` HEAD to set a per-frame budget and `@Inject` at the `isChunkRegionEmpty` call
cancellable - both need the INVOKE matcher and cancellable-callback support (missing).
`renderEntities` name-tag begin/flush: two INVOKE_STRING injects, needs CONSTANT/ldc matcher.

### 6.4 `bjl` = `net/minecraft/client/renderer/entity/RendererLivingEntity` - 22 mixins, 33 injects, 2 interfaces

Entity rendering, nametags, outlines, brightness.
- `doRender` (`bjl#a (Lpr;DDDFF)V`): `@Inject` HEAD/INVOKE, `@Redirect` x3, `@WrapOperation`,
  `@ModifyConstant`, `@ModifyExpressionValue`, `@WrapWithCondition`.
- `canRenderName` (`bjl#a (Lpr;)Z` / `bjl#b (Lpk;)Z`): `@Inject` HEAD + `@WrapOperation` +
  `@ModifyExpressionValue` - nametag visibility and range.
- `renderLayers` (`bjl#a (Lpr;FFFFFFF)V`): `@Inject` INVOKE/RETURN, `@ModifyArg`,
  `@ModifyExpressionValue`.
- `setBrightness` (`bjl#a (Lpr;FZ)Z`): `@ModifyArg` x4 + `@Redirect` + `@WrapWithCondition`.
- `renderModel`, `rotateCorpse`, `getSwingProgress`, `renderArrowsStuckInEntity`: injected.

**Our spec.** Nametag hook: `bjl#a (Lpr;DDDFF)V` at the `passSpecialRender`/`renderName` call -
insert before frame with `(EntityLivingBase, double,double,double)` loaded from locals, calling
`Lojbs/Hooks;onNameTag(Lpr;DDD)V`. Today: `insert_before_frame` can read locals and call static,
but there is no matcher for the call and no rule; the descriptor binding is manual.

### 6.5 `bcy` = `net/minecraft/client/network/NetHandlerPlayClient` - 20 mixins, 147 injects, 2 overwrites

Every inbound packet handler is hooked: chat, custom payload, time update, join/respawn,
player list, set-slot/window items, disconnect, entity metadata/movement/velocity, teams,
scoreboard, maps, resource pack.
- `handleTimeUpdate` (`bcy#a (Lhu;)V`): `@Overwrite` - Lunar re-implements it.
- `handleChat` (`bcy#a (Lfy;)V`), `handleCustomPayload` (`bcy#a (Lgg;)V`), etc.: `@Inject`
  RETURN/HEAD/INVOKE.
- `handleSetSlot` (`bcy#a (Lgf;)V`): `@WrapOperation` x4.
- Interfaces merged: `INetHandlerPlayClient` + Lunar bridge interface.

**Our spec.** Packet events: for each handler, `@Inject` at HEAD with the packet local as the
single argument, e.g. `bcy#a (Lhu;)V` HEAD -> `Lojbs/Hooks;onTimeUpdate(Lhu;)V`. HEAD at offset 0
with no frame -> needs the frame-0 extension. The `@Overwrite handleTimeUpdate` is a full method
replacement (missing).

### 6.6 `avo` = `net/minecraft/client/gui/GuiIngame` - 13 mixins, 121 injects, 7 invokers

The HUD. `renderGameOverlay` (`avo#a (F)V`) alone gets injects at HEAD/TAIL/FIELD/INVOKE,
`@WrapWithCondition` x3, `@WrapOperation` x4, `@ModifyExpressionValue` x4, `@Redirect` x3.
Sub-methods `renderPlayerStats` (`avo#d (Lavr;)V`), `renderTooltip` (`avo#a (Lavr;F)V`),
`renderScoreboard` (`avo#a (Lauk;Lavr;)V`), `renderPotionEffects`, `renderExpBar`,
`renderHorseJumpBar`, `renderSelectedItem` are all wrapped/injected; 7 `@Invoker`s expose private
HUD methods to Lunar code. `updateTick` (`avo#c ()V`) has HEAD/field injects.

**Our spec.** HUD caching / HUD events: `avo#a (F)V` HEAD and RETURN; `@Invoker` replacements
become call-site redirects to our own helpers. Today: HEAD insert needs frame-0; invoker
generation missing.

### 6.7 `axu` = `net/minecraft/client/gui/GuiScreen` - 15 mixins, 30 injects, 19 wraps

Screen input and drawing. `drawScreen` (`axu#a (IIF)V`), `handleMouseInput` (`axu#k ()V`),
`keyTyped` (`axu#a (CI)V`), `mouseClicked` (`axu#a (III)V`), `setWorldAndResolution`
(`axu#a (Lave;II)V`), `drawHoveringText`, `handleKeyboardInput` (`axu#l ()V`),
`handleInput` (`axu#p ()V`). Mostly `@WrapMethod`/`@WrapOperation`/`@WrapWithCondition`.

**Our spec.** Menu input events: `axu#k ()V` HEAD (mouse) and `axu#a (CI)V` HEAD (key) are the
two useful ones; `insert_before_frame(0)` after the frame-0 extension. Wrapping is not supported.

### 6.8 `bln` = `net/minecraft/client/renderer/entity/RenderPlayer` - 14 mixins, 25 injects

Player model rendering, arms, equipped items.
- `doRender` (`bln#a (Lbet;DDDFF)V`): `@Inject` HEAD/RETURN/TAIL x8, `@WrapOperation`.
- `renderEquippedItems`: `@Inject` INVOKE/RETURN x5, `@ModifyExpressionValue` x4,
  `@Redirect` x2, `@WrapWithCondition` x2.
- `renderRightArm` (`bln#b (Lbet;)V`) / `renderLeftArm` (`bln#c (Lbet;)V`): HEAD/INVOKE/RETURN.
- `setModelVisibilities` (`bln#d (Lbet;)V`), `shouldRenderPass`, `preRenderCallback`
  (`bln#a (Lbet;F)V`), `rotateCorpse` (`bln#a (Lbet;FFF)V`): injected/wrapped.

**Our spec.** Cosmetics first-person arm hooks: `bln#b (Lbet;)V` HEAD and
`bln#c (Lbet;)V` HEAD -> insert callback with the player local. HEAD needs frame-0. The
`renderEquippedItems` layer hooks need INVOKE matchers + wrappers.

### 6.9 `avn` = `net/minecraft/client/gui/FontRenderer` - 8 mixins, 8 overwrites

Lunar replaces most of the font renderer:
`@Overwrite loadGlyphTexture (I)V`, `readFontTexture ()V`, `renderChar (CZ)F`,
`renderDefaultChar (IZ)F`, `renderStringAtPos (Ljava/lang/String;Z)V`,
`renderUnicodeChar (CZ)F`, `getCharWidthFloat$optifine (C)F`; plus
`@ModifyVariable` on `drawString`/`getStringWidth`, `@Redirect` on `renderString`, and interface
merges.

**Our spec.** This is a full class replacement in Lunar. Our equivalent is to load our own
`FontRenderer` implementation over the target (method replace x8) or to redirect the callers.
Neither `@Overwrite` nor method addition exists in our transformer. Effort L.

### 6.10 `bmh` = `net/minecraft/client/renderer/texture/TextureMap` - 10 mixins

Atlas loading: `loadTextureAtlas` (`bmh#b (Lbni;)V`) gets `@Inject` at `INVOKE_ASSIGN` x4 and
RETURN/TAIL x4, `@WrapOperation` x3, `@Redirect` x1 - Lunar injects its own sprites and models
into the vanilla atlas. One of the Mixin warnings in `ichor-boot.log` is here (LVT mismatch
against OptiFine's patched shape).

**Our spec.** `bmh#b (Lbni;)V` at `INVOKE_ASSIGN` of the stitcher result -> needs the matcher +
local capture. Alternatively redirect the `Stitcher` constructor. Today: missing.

### 6.11 `ek` = `net/minecraft/network/NetworkManager` - 13 mixins

Channel lifecycle and packet send: `channelActive` / `closeChannel` HEAD x3 each,
`sendPacket (Lff;)V` HEAD x2, `scheduleOutboundPacket` HEAD, `@Redirect` on compression
threshold setters. This is Lunar's packet-level event and stats path.

**Our spec.** `ek#channelActive` HEAD -> callback with the channel; `ek#sendPacket` HEAD ->
callback with the packet local. Descriptor comes from joined.srg (`ek/channelActive
(Lio/netty/channel/ChannelHandlerContext;)V`). HEAD frame-0 extension needed.

### 6.12 `biu` = `net/minecraft/client/renderer/entity/RenderManager` - 8 mixins

Entity render dispatch: `renderDebugBoundingBox` HEAD/INVOKE/TAIL, `doRenderEntity$v1_7`
HEAD/INVOKE, `cacheActiveRenderInfo$v1_7/$v1_8` field `@Redirect` x4 (renderViewEntity etc.),
`getEntityRenderObject$v1_8` HEAD, `@WrapWithCondition` x2.

**Our spec.** Field redirects (`@Redirect FIELD`) are the gap: our `redirect_invocation`
handles invokes only. A field redirect (GETFIELD `renderViewEntity` -> our getter) is a
constant-pool retarget plus descriptor-preserving replacement, i.e. close to
`replace_instruction`; needs a `redirect_field` rule.

## 7. Shape changes: interfaces, overwrites and merged members

Beyond instruction edits, Lunar changes the *shape* of 225 vanilla classes: it merges 259
interfaces (244 distinct), adds 313 methods and 284 fields, and overwrites 38 methods. This is
what makes the client callable from its own code: a bridge interface turns `Minecraft` into
`kewlwgzrxblseh` with 140 `bridge$*` methods, `World` into an `IBlockAccess`, and
`NetHandlerPlayClient` into an `INetHandlerPlayClient`.

### 7.1 Interfaces merged into vanilla classes (top 60 by count)

| target | interfaces merged |
|---|---|
| `adm` | `qsocnugvguxezu`, `npvadqudziqfyq`, `IBlockAccess` |
| `bly` | `cxncfuueofdxmc`, `dmrfjjjcbskmfx`, `wxiviyixslfdup` |
| `avn` | `fhzuteetlojlqd`, `eomtonnmmiwwjc`, `tywgggtkkokgob` |
| `ave` | `kewlwgzrxblseh`, `ISnooperInfo`, `IThreadListener` |
| `wn` | `rjabclwhrdhrtb`, `khrvhptadvehie`, `kmxcbfmxyqldej` |
| `ez` | `pbechybiwgdznl`, `vurnpibjcpxdko`, `nlnsiwjiapdhhx$qapdmasrugkwxz` |
| `bbj` | `gajihljuhutnjb`, `lmducewtogpvpi` |
| `bcy` | `jbpbzxcvjlmnbp`, `INetHandlerPlayClient` |
| `avh` | `iizkhcotniljfe`, `ffhmgzjwveoshy` |
| `bct` | `yoppwxfbekiprb`, `vcofmduseqmfwo` |
| `nb` | `dqomrnihjjwsfi`, `minonjxczhhymu` |
| `pk` | `cuclgbpwufckga`, `khrvhptadvehie` |
| `axh` | `lmrldurszyghgv`, `unvfyvqjemomyl` |
| `aly` | `fgxcqvdayguguh`, `IBlockState` |
| `ava` | `fegpoiizpbvtlt`, `pfpkmhugsllawz$nhumhczfhihapl` |
| `avo` | `hbikqjaabknuyk`, `qdjjoevkelbyjr` |
| `bdc` | `wqytgnqqeaevrv`, `vobowmaueyrcjc` |
| `bln` | `jycydfkdigutiq`, `zlzdzufvmzjacl` |
| `bjl` | `zlzdzufvmzjacl`, `ofqgijfkayqpdu` |
| `bno` | `qshhdyadcpwnmf`, `ynxouzsnruxziq` |
| `bls` | `ywgmcmpvucpqwv`, `zwohzbjmtsmilr` |
| `pr` | `vcawtswhvohgkm`, `dvsphfomnrxlch` |
| `za` | `adekxjpkvroxnq`, `trbnxbdbbrrgbv` |
| `auo` | `ybmdecnohvdcgs`, `xlpbicqfszudrm` |
| `aug` | `unhffogbbtxhdr`, `hfawgypvkxqiiu` |
| `eu` | `pqxzmegkzgorry`, `wyauemexwtlkjm` |
| `cj$a` | `ssmnsuuiwbwepu`, `woiswuwrgcifae$pushxmbvfrsolr` |
| `aui` | `qfhmoxuscygdqc`, `zvpbtssonzcloa` |
| `azk` | `auraoqlzgoxtgs` |
| `bec` | `nrewkngwwwbvut` |
| `bfr` | `lwtfbvuwgxuqdv` |
| `amy` | `vgzeuqosayradf` |
| `axv` | `bgdiqjeclnpbxa` |
| `vo` | `oliyrgzbxpcicb` |
| `axu` | `unvfyvqjemomyl` |
| `bev` | `paxdzkcdzlgxyy` |
| `bbr` | `gajihljuhutnjb` |
| `awi` | `hwigqxdjmbfzwx` |
| `bet` | `drtxtfpvhofzco` |
| `bjh` | `pujrczwwviejmy` |
| `bma` | `omuptfmesbdeml` |
| `mv` | `dqomrnihjjwsfi` |
| `azl` | `obsykprfhaiuta` |
| `aln` | `ylnmbnvqptiswl` |
| `axs` | `unvfyvqjemomyl` |
| `bde` | `dswasrvdbotaxy` |
| `axp` | `epmaypkdanajxk` |
| `bns` | `wkqqxzioawaxcl` |
| `afh` | `apaouxyxikghpl` |
| `avl` | `wphgjqmrykjdns` |
| `bpz` | `hbjquauvumqety` |
| `bpx` | `sbutcxkvxfmvot` |
| `bex` | `dejarldacrndka` |
| `bew` | `qmfgfkqskgpxvf` |
| `wl` | `powbgkxxtzhkls` |
| `aye` | `ypifgiaxoxvwkd` |
| `axj` | `ggtzabtbikoufj` |
| `ayo` | `tekmtjlwdyvjsf` |
| `avs` | `ntxwnzqaduttgj` |
| `awv` | `ntvqapeqbmmokb` |

### 7.2 Methods fully replaced (`@Overwrite`, 54 entries)

A row with a notch name is a vanilla target; `of:`, `authlib:`, `lunar:` and `mc-missing:`
prefixes mark OptiFine, authlib, Lunar and cross-version targets.

| target | mixin | overwritten method | descriptor |
|---|---|---|---|
| a | `qnwxuvletoiqmt` | `getTextWithoutFormattingCodes` | `(Ljava/lang/String;)Ljava/lang/String;` |
| auo | `shkwxpxlautcuq` | `removePlayerFromTeam` | `(Ljava/lang/String;Lnet/minecraft/scoreboard/ScorePlayerTeam;)V` |
| authlib:com/mojang/text2speech/Narrator | `rajyvlxnperwez` | `getNarrator` | `()Lcom/mojang/text2speech/Narrator;` |
| avn | `uuybkbasvulhzj` | `renderCharAtPos$v1_7` | `(ICZ)F` |
| avn | `wbyuiqhoavqmph` | `getCharWidthFloat$optifine` | `(C)F` |
| avn | `wbyuiqhoavqmph` | `loadGlyphTexture` | `(I)V` |
| avn | `wbyuiqhoavqmph` | `readFontTexture` | `()V` |
| avn | `wbyuiqhoavqmph` | `renderChar$v1_8` | `(CZ)F` |
| avn | `wbyuiqhoavqmph` | `renderDefaultChar` | `(IZ)F` |
| avn | `wbyuiqhoavqmph` | `renderStringAtPos` | `(Ljava/lang/String;Z)V` |
| avn | `wbyuiqhoavqmph` | `renderUnicodeChar` | `(CZ)F` |
| ayi | `ndggqnbhcwlyvz` | `getListEntry` | `(I)Lnet/minecraft/client/gui/GuiListExtended$IGuiListEntry;` |
| ayi | `ndggqnbhcwlyvz` | `getSize` | `()I` |
| azo | `xxckvkmbdhmgvo` | `initGui` | `()V` |
| bcy | `vrqxaoygyzbbwo` | `handleTimeUpdate$v1_7` | `(Lnet/minecraft/network/play/server/S03PacketTimeUpdate;)V` |
| bcy | `vrqxaoygyzbbwo` | `handleTimeUpdate$v1_8` | `(Lnet/minecraft/network/play/server/SPacketTimeUpdate;)V` |
| bet | `pitgsrlvmodxis` | `isSpectator$v1_8` | `()Z` |
| bfr | `cfhtmmdncsacid` | `isRenderEntityOutlines$v1_8` | `()Z` |
| bfs | `udvastjmjtnnqg` | `parseUserSkin` | `(Ljava/awt/image/BufferedImage;)Ljava/awt/image/BufferedImage;` |
| bfx | `sonmcxhsncxxqu` | `setColorOpaque` | `(III)V` |
| bhj | `ipyrwcpejyvufo` | `isRenderText$optifine` | `(Lnet/minecraft/tileentity/TileEntitySign;)Z` |
| bje | `cpdyxijbmooiuk` | `func_110857_a` | `(Lnet/minecraft/item/ItemArmor;I)Lnet/minecraft/util/ResourceLocation;` |
| bje | `cpdyxijbmooiuk` | `func_110858_a` | `(Lnet/minecraft/item/ItemArmor;ILjava/lang/String;)Lnet/minecraft/util/ResourceLocation;` |
| bkn | `awppkcslaotxtq` | `getArmorResource` | `(Lnet/minecraft/item/ItemArmor;Z)Lnet/minecraft/util/ResourceLocation;` |
| bkn | `awppkcslaotxtq` | `getArmorResource` | `(Lnet/minecraft/item/ItemArmor;ZLjava/lang/String;)Lnet/minecraft/util/ResourceLocation;` |
| bkn | `bsgjouprnhqqic` | `shouldCombineTextures` | `()Z` |
| bma | `uduxqphwwovabo` | `func_152433_a$v1_7` | `()V` |
| bma | `uduxqphwwovabo` | `loadTextureFromServer$v1_8` | `()V` |
| bmx | `jubaplffjaexzy` | `getPackImage` | `()Ljava/awt/image/BufferedImage;` |
| bna | `qgobpinnbeznpn` | `getResourceDomains` | `()Ljava/util/Set;` |
| bnm | `mlvgxqqpjpfshb` | `updateRepositoryEntriesAll` | `()V` |
| bot | `sahfgknjtsacup` | `bakeItemModels` | `()V` |
| bot | `sahfgknjtsacup` | `makeItemModels$v1_12` | `()V` |
| lunar:com/moonsworth/lunar/lib/adventure/key/Key | `wbrwlboacrarbu` | `key` | `(Ljava/lang/String;Ljava/lang/String;)Lcom/moonsworth/lunar/lib/adventure/key/Key;` |
| mc-missing:net/minecraft/advancements/AdvancementList | `opjygyaaxyjpwy` | `loadAdvancements` | `(Ljava/util/Map;)V` |
| mc-missing:net/minecraft/client/entity/EntityClientPlayerMP | `lziycfpvjclpyp` | `addStat` | `(Lnet/minecraft/stats/StatBase;I)V` |
| net/minecraft/client/ClientBrandRetriever | `pasbancbadwzvs` | `getClientModName` | `()Ljava/lang/String;` |
| net/minecraft/client/ClientBrandRetriever | `zrxnkfxcmhpris` | `getClientModName` | `()Ljava/lang/String;` |
| net/minecraft/client/ClientBrandRetriever | `nhwywqxlujsdfu` | `getClientModName` | `()Ljava/lang/String;` |
| of:net/optifine/Config | `fuwysjoghrsmbx` | `startVersionCheckThread` | `()V` |
| of:net/optifine/Config | `whgrukfzzaioqk` | `checkDisplayMode` | `()V` |
| of:net/optifine/Config | `whgrukfzzaioqk` | `checkDisplaySettings` | `()V` |
| of:net/optifine/CustomItemProperties | `exlqgjrzvcksym` | `makeBakedModel` | `(Lnet/minecraft/client/renderer/texture/TextureMap;Lnet/minecraft/client/renderer/block/model/ItemModelGenerator;[Ljava/lang/String;Z)Lnet/minecraft/client/renderer/block/model/IBakedModel;` |
| of:net/optifine/player/CapeUtils | `iqhxgarrhjgpmd` | `downloadCape` | `(Lnet/minecraft/client/entity/AbstractClientPlayer;)V` |
| of:net/optifine/player/PlayerConfigurations | `ntvucevkpnlggs` | `getPlayerConfiguration` | `(Lnet/minecraft/client/entity/AbstractClientPlayer;)Lnet/optifine/player/PlayerConfiguration;` |
| of:net/optifine/player/PlayerItemsLayer | `dplkpbboyxvjah` | `register` | `(Ljava/util/Map;)V` |
| of:net/optifine/player/PlayerItemsLayer | `dplkpbboyxvjah` | `renderEquippedItems` | `(Lnet/minecraft/entity/EntityLivingBase;FF)V` |
| of:net/optifine/v1_7/CustomSky | `ucuvpiyqkvfnvg` | `renderSky` | `(Lnet/minecraft/world/World;Lnet/minecraft/client/renderer/texture/TextureManager;F)V` |
| of:net/optifine/v1_7/CustomSkyLayer | `qzzxsaxvlkzilv` | `renderSide` | `(Lnet/minecraft/client/renderer/Tessellator;I)V` |
| of:net/optifine/v1_7/RenderPlayerOF | `eeiamjjtwvktcq` | `renderEquippedItems` | `(Lnet/minecraft/entity/EntityLivingBase;FF)V` |
| other:org/apache/logging/log4j/core/net/JndiManager | `dnxreplyrpuuyl` | `lookup` | `(Ljava/lang/String;)Ljava/lang/Object;` |
| pk | `sibazbjfilnjam` | `isWet` | `()Z` |
| pr | `wycqocmltnrslu` | `getAlwaysRenderNameTagForRender` | `()Z` |
| pr | `wycqocmltnrslu` | `getAlwaysRenderNameTagForRender$v1_8` | `()Z` |

## 8. OptiFine: the other patcher in the room

OptiFine is not a mod Lunar loads on top; it is a bytecode patch set applied **before** Lunar's
mixins. The stage order (research 41) is
`PRE_OPTIFINE_PATCH -> OPTIFINE_PATCH -> POST_OPTIFINE_PATCH -> ... -> MIXIN -> FINAL`, so every
Lunar mixin in section 4 is matched against OptiFine's modified class shape [LOCAL].

- `OptiFine_v1_8.jar` is the installer bundle (HD U M6 pre2): 2,683 entries = 1,050
  `<obf>.class.xdelta` + 1,050 `.md5` + 408 `net/optifine/*` classes + installer/transformer
  classes + docs/assets.
- **218** of the xdelta targets are vanilla classes present in `1.8.9.jar`; the remaining ~832
  patches are assets (textures, sounds, lang).
- Lunar applies them itself: `qgnojzxihvzndy.wyfgfnhsfyvkvi.jmllnsaoyaebpf` at `OPTIFINE_PATCH`
  drives `at.spardat.xma.xdelta.JarPatcher` (from `optifine-0.1.0-SNAPSHOT-all.jar`), with a
  mapping fixup before and after. `ifnqijvxuoitad` selects `NONE/NOTCH/SRG/PATCH` by
  platform/Forge presence.
- 66 of the 218 are also Lunar mixin targets - the two patch layers stack on the same class.
- 24 `net/optifine` classes are themselves mixin targets, i.e. Lunar patches OptiFine's own
  code after the xdelta (table below).
- `ave` (Minecraft) is **not** in the OptiFine patch set [LOCAL], but `bfk` (EntityRenderer),
  `bfr` (RenderGlobal), `avo` (GuiIngame) and many render classes are. A breakpoint in a patched
  class sees OptiFine's code, and OptiFine's member names carry `$optifine` suffixes
  (`renderDistance$optifine$v1_8`, `isChunkRegionEmpty$optifine()`, `updateWaterOpacity$optifine`),
  which is why Lunar's mixins are written against them.

Notable OptiFine-patched classes in Lunar's target set: `bfk` EntityRenderer, `bfr` RenderGlobal,
`avo` GuiIngame, `avh` GameSettings, `avn` FontRenderer, `bjl` RendererLivingEntity,
`bjh` RenderItem, `bmh` TextureMap, `bhb` TileEntityBeaconRenderer, `bhj` TileEntitySignRenderer,
`bho` ChunkRenderDispatcher, `bht` RenderChunk, `bic` Frustum, `biu` RenderManager,
`bkn` LayerArmorBase, `bkp` LayerCape, `bly` AbstractTexture, `bmi` TextureAtlasSprite,
`bmj` TextureManager, `bot` ModelBakery, `bpo` IntegratedServer.

### 8.1 The 218 vanilla classes OptiFine xdelta-patches

`<obf>=<MCP simple name>`, grouped by MCP package [LOCAL]:

- `net/minecraft/block` (1): `aey=BlockAir`
- `net/minecraft/block/material` (1): `arn=MapColor`
- `net/minecraft/block/state` (2): `aly=BlockStateBase`, `aly$1=BlockStateBase$1`
- `net/minecraft/client` (1): `avi=LoadingScreenRenderer`
- `net/minecraft/client/entity` (1): `bet=AbstractClientPlayer`
- `net/minecraft/client/gui` (13): `avn=FontRenderer`, `axx=GuiCustomizeSkin`, `axx$1=GuiCustomizeSkin$1`, `axx$a=GuiCustomizeSkin$ButtonPart`, `axs=GuiDownloadTerrain`, `avo=GuiIngame`, `avo$1=GuiIngame$1`, `aya=GuiMainMenu`, `avv=GuiOverlayDebug`, `avv$1=GuiOverlayDebug$1`, `axr=GuiScreenWorking`, `awi=GuiSlot`, `ayb=GuiVideoSettings`
- `net/minecraft/client/model` (4): `bcr=ModelBox`, `bbr=ModelPlayer`, `bct=ModelRenderer`, `bbs=TexturedQuad`
- `net/minecraft/client/multiplayer` (5): `bdb=WorldClient`, `bdb$1=WorldClient$1`, `bdb$2=WorldClient$2`, `bdb$3=WorldClient$3`, `bdb$4=WorldClient$4`
- `net/minecraft/client/particle` (6): `bec=EffectRenderer`, `bec$1=EffectRenderer$1`, `bec$2=EffectRenderer$2`, `bec$3=EffectRenderer$3`, `bec$4=EffectRenderer$4`, `bdw=EntityPickupFX`
- `net/minecraft/client/renderer` (56): `bge=BlockFluidRenderer`, `bgf=BlockModelRenderer`, `bgf$1=BlockModelRenderer$1`, `bgf$b=BlockModelRenderer$AmbientOcclusionFace`, `bgf$a=BlockModelRenderer$EnumNeighborInfo`, `bgf$d=BlockModelRenderer$Orientation`, `bgf$c=BlockModelRenderer$VertexTranslations`, `bfh=ChunkRenderContainer`, `bfk=EntityRenderer`, `bfk$1=EntityRenderer$1`, `bfk$2=EntityRenderer$2`, `bfk$3=EntityRenderer$3`, `bfk$4=EntityRenderer$4`, `bfl=GlStateManager`, `bfl$1=GlStateManager$1`, `bfl$a=GlStateManager$AlphaState`, `bfl$b=GlStateManager$BlendState`, `bfl$c=GlStateManager$BooleanState`, `bfl$d=GlStateManager$ClearState`, `bfl$e=GlStateManager$Color`, `bfl$f=GlStateManager$ColorLogicState`, `bfl$g=GlStateManager$ColorMask`, `bfl$h=GlStateManager$ColorMaterialState`, `bfl$i=GlStateManager$CullState`, `bfl$j=GlStateManager$DepthState`, `bfl$k=GlStateManager$FogState`, `bfl$l=GlStateManager$PolygonOffsetState`, `bfl$m=GlStateManager$StencilFunc`, `bfl$n=GlStateManager$StencilState`, `bfl$o=GlStateManager$TexGen`, `bfl$p=GlStateManager$TexGenCoord`, `bfl$q=GlStateManager$TexGenState`, `bfl$r=GlStateManager$TextureState`, `bfs=ImageBufferDownload`, `bfo=ItemModelMesher`, `bfn=ItemRenderer`, `bfn$1=ItemRenderer$1`, `bqs=OpenGlHelper`, `bff=RegionRenderCache`, `bfr=RenderGlobal`, `bfr$1=RenderGlobal$1`, `bfr$2=RenderGlobal$2`, `bfr$a=RenderGlobal$ContainerLocalRenderInformation`, `bft=RenderList`, `bfx=Tessellator`, `bma=ThreadDownloadImageData`, `bma$1=ThreadDownloadImageData$1`, `bfy=VboRenderList`, `bfz=VertexBufferUploader`, `bga=ViewFrustum`, `bfd=WorldRenderer`, `bfd$1=WorldRenderer$1`, `bfd$2=WorldRenderer$2`, `bfd$a=WorldRenderer$State`, `bfe=WorldVertexBufferUploader`, `bfe$1=WorldVertexBufferUploader$1`
- `net/minecraft/client/renderer/block/model` (5): `bgg=BakedQuad`, `bgn=BreakingFour`, `bgn$1=BreakingFour$1`, `bgo=FaceBakery`, `bgo$1=FaceBakery$1`
- `net/minecraft/client/renderer/chunk` (10): `bho=ChunkRenderDispatcher`, `bho$1=ChunkRenderDispatcher$1`, `bho$2=ChunkRenderDispatcher$2`, `bho$3=ChunkRenderDispatcher$3`, `bhq=CompiledChunk`, `bhq$1=CompiledChunk$1`, `bht=RenderChunk`, `bhx=SetVisibility`, `bhw=VisGraph`, `bhw$1=VisGraph$1`
- `net/minecraft/client/renderer/culling` (2): `bid=ClippingHelper`, `bic=Frustum`
- `net/minecraft/client/renderer/entity` (16): `biv=Render`, `bjh=RenderItem`, `bjh$1=RenderItem$1`, `bjh$2=RenderItem$2`, `bjh$3=RenderItem$3`, `bjh$4=RenderItem$4`, `bjh$5=RenderItem$5`, `bjh$6=RenderItem$6`, `bjh$7=RenderItem$7`, `bjh$8=RenderItem$8`, `bjh$9=RenderItem$9`, `bjo=RenderLiving`, `biu=RenderManager`, `biw=RenderXPOrb`, `bjl=RendererLivingEntity`, `bjl$1=RendererLivingEntity$1`
- `net/minecraft/client/renderer/entity/layers` (9): `bkn=LayerArmorBase`, `bkn$1=LayerArmorBase$1`, `bkp=LayerCape`, `bkv=LayerEnderDragonEyes`, `bkw=LayerEndermanEyes`, `bkz=LayerMooshroomMushroom`, `blc=LayerSheepWool`, `blf=LayerSpiderEyes`, `blk=LayerWolfCollar`
- `net/minecraft/client/renderer/texture` (17): `bly=AbstractTexture`, `bmk=ITextureObject`, `bmc=LayeredColorMaskTexture`, `bmd=LayeredTexture`, `bme=SimpleTexture`, `bmf=Stitcher`, `bmf$a=Stitcher$Holder`, `bmf$b=Stitcher$Slot`, `bmi=TextureAtlasSprite`, `bmi$1=TextureAtlasSprite$1`, `bmj=TextureManager`, `bmj$1=TextureManager$1`, `bmh=TextureMap`, `bmh$1=TextureMap$1`, `bmh$2=TextureMap$2`, `bmh$3=TextureMap$3`, `bml=TextureUtil`
- `net/minecraft/client/renderer/tileentity` (6): `bjg=RenderItemFrame`, `bhb=TileEntityBeaconRenderer`, `bhl=TileEntityEndPortalRenderer`, `bhc=TileEntityRendererDispatcher`, `bhj=TileEntitySignRenderer`, `bhd=TileEntitySpecialRenderer`
- `net/minecraft/client/renderer/vertex` (2): `bms=DefaultVertexFormats`, `bmt=VertexBuffer`
- `net/minecraft/client/resources` (8): `bmx=AbstractResourcePack`, `bna=DefaultResourcePack`, `bnq=I18n`, `bnm=ResourcePackRepository`, `bnm$1=ResourcePackRepository$1`, `bnm$2=ResourcePackRepository$2`, `bnm$3=ResourcePackRepository$3`, `bnm$a=ResourcePackRepository$Entry`
- `net/minecraft/client/resources/model` (4): `bot=ModelBakery`, `bot$1=ModelBakery$1`, `bot$2=ModelBakery$2`, `bor=ModelRotation`
- `net/minecraft/client/settings` (4): `avh=GameSettings`, `avh$1=GameSettings$1`, `avh$2=GameSettings$2`, `avh$a=GameSettings$Options`
- `net/minecraft/crash` (8): `b=CrashReport`, `b$1=CrashReport$1`, `b$2=CrashReport$2`, `b$3=CrashReport$3`, `b$4=CrashReport$4`, `b$5=CrashReport$5`, `b$6=CrashReport$6`, `b$7=CrashReport$7`
- `net/minecraft/entity` (4): `pz=DataWatcher`, `pz$a=DataWatcher$WatchableObject`, `ps=EntityLiving`, `ps$a=EntityLiving$SpawnPlacementType`
- `net/minecraft/network` (2): `fh=PacketThreadUtil`, `fh$1=PacketThreadUtil$1`
- `net/minecraft/potion` (1): `abe=PotionHelper`
- `net/minecraft/profiler` (2): `nt=Profiler`, `nt$a=Profiler$Result`
- `net/minecraft/server/integrated` (4): `bpo=IntegratedServer`, `bpo$1=IntegratedServer$1`, `bpo$2=IntegratedServer$2`, `bpo$3=IntegratedServer$3`
- `net/minecraft/server/management` (2): `lc=PlayerManager`, `lc$a=PlayerManager$PlayerInstance`
- `net/minecraft/util` (15): `ne=ClassInheritanceMultiMap`, `ne$1=ClassInheritanceMultiMap$1`, `cq=EnumFacing`, `cq$1=EnumFacing$1`, `cq$a=EnumFacing$Axis`, `cq$b=EnumFacing$AxisDirection`, `cq$c=EnumFacing$Plane`, `nl=IntegerCache`, `nq=LongHashMap`, `nq$a=LongHashMap$Entry`, `ns=MathHelper`, `bqq=Matrix4f`, `avj=ScreenShotHelper`, `g=Util`, `g$a=Util$EnumOS`
- `net/minecraft/world` (5): `adg=ChunkCoordIntPair`, `adk=GameRules`, `adk$a=GameRules$Value`, `adk$b=GameRules$ValueType`, `adt=SpawnerAnimals`
- `net/minecraft/world/chunk/storage` (1): `amz=ExtendedBlockStorage`
- `net/minecraft/world/gen/layer` (1): `asr=GenLayerZoom`

### 8.2 The 66 classes patched by both OptiFine and Lunar

Both xdelta and at least one mixin land on these classes; the mixin sees OptiFine's shape.

| notch | MCP |
|---|---|
| `aly` | `net/minecraft/block/state/BlockStateBase` |
| `avi` | `net/minecraft/client/LoadingScreenRenderer` |
| `bet` | `net/minecraft/client/entity/AbstractClientPlayer` |
| `avn` | `net/minecraft/client/gui/FontRenderer` |
| `axs` | `net/minecraft/client/gui/GuiDownloadTerrain` |
| `avo` | `net/minecraft/client/gui/GuiIngame` |
| `aya` | `net/minecraft/client/gui/GuiMainMenu` |
| `avv` | `net/minecraft/client/gui/GuiOverlayDebug` |
| `awi` | `net/minecraft/client/gui/GuiSlot` |
| `ayb` | `net/minecraft/client/gui/GuiVideoSettings` |
| `bbr` | `net/minecraft/client/model/ModelPlayer` |
| `bct` | `net/minecraft/client/model/ModelRenderer` |
| `bdb` | `net/minecraft/client/multiplayer/WorldClient` |
| `bec` | `net/minecraft/client/particle/EffectRenderer` |
| `bge` | `net/minecraft/client/renderer/BlockFluidRenderer` |
| `bgf` | `net/minecraft/client/renderer/BlockModelRenderer` |
| `bfk` | `net/minecraft/client/renderer/EntityRenderer` |
| `bfl` | `net/minecraft/client/renderer/GlStateManager` |
| `bfs` | `net/minecraft/client/renderer/ImageBufferDownload` |
| `bfo` | `net/minecraft/client/renderer/ItemModelMesher` |
| `bfn` | `net/minecraft/client/renderer/ItemRenderer` |
| `bqs` | `net/minecraft/client/renderer/OpenGlHelper` |
| `bff` | `net/minecraft/client/renderer/RegionRenderCache` |
| `bfr` | `net/minecraft/client/renderer/RenderGlobal` |
| `bfr$a` | `net/minecraft/client/renderer/RenderGlobal$ContainerLocalRenderInformation` |
| `bfx` | `net/minecraft/client/renderer/Tessellator` |
| `bma` | `net/minecraft/client/renderer/ThreadDownloadImageData` |
| `bfd` | `net/minecraft/client/renderer/WorldRenderer` |
| `bfe` | `net/minecraft/client/renderer/WorldVertexBufferUploader` |
| `bgg` | `net/minecraft/client/renderer/block/model/BakedQuad` |
| `bgo` | `net/minecraft/client/renderer/block/model/FaceBakery` |
| `bho` | `net/minecraft/client/renderer/chunk/ChunkRenderDispatcher` |
| `bht` | `net/minecraft/client/renderer/chunk/RenderChunk` |
| `bhw` | `net/minecraft/client/renderer/chunk/VisGraph` |
| `bic` | `net/minecraft/client/renderer/culling/Frustum` |
| `biv` | `net/minecraft/client/renderer/entity/Render` |
| `bjh` | `net/minecraft/client/renderer/entity/RenderItem` |
| `biu` | `net/minecraft/client/renderer/entity/RenderManager` |
| `biw` | `net/minecraft/client/renderer/entity/RenderXPOrb` |
| `bjl` | `net/minecraft/client/renderer/entity/RendererLivingEntity` |
| `bkn` | `net/minecraft/client/renderer/entity/layers/LayerArmorBase` |
| `bkp` | `net/minecraft/client/renderer/entity/layers/LayerCape` |
| `blc` | `net/minecraft/client/renderer/entity/layers/LayerSheepWool` |
| `bly` | `net/minecraft/client/renderer/texture/AbstractTexture` |
| `bme` | `net/minecraft/client/renderer/texture/SimpleTexture` |
| `bmi` | `net/minecraft/client/renderer/texture/TextureAtlasSprite` |
| `bmj` | `net/minecraft/client/renderer/texture/TextureManager` |
| `bmh` | `net/minecraft/client/renderer/texture/TextureMap` |
| `bml` | `net/minecraft/client/renderer/texture/TextureUtil` |
| `bjg` | `net/minecraft/client/renderer/tileentity/RenderItemFrame` |
| `bhb` | `net/minecraft/client/renderer/tileentity/TileEntityBeaconRenderer` |
| `bhc` | `net/minecraft/client/renderer/tileentity/TileEntityRendererDispatcher` |
| `bhj` | `net/minecraft/client/renderer/tileentity/TileEntitySignRenderer` |
| `bmx` | `net/minecraft/client/resources/AbstractResourcePack` |
| `bna` | `net/minecraft/client/resources/DefaultResourcePack` |
| `bnq` | `net/minecraft/client/resources/I18n` |
| `bnm` | `net/minecraft/client/resources/ResourcePackRepository` |
| `bot` | `net/minecraft/client/resources/model/ModelBakery` |
| `bor` | `net/minecraft/client/resources/model/ModelRotation` |
| `avh` | `net/minecraft/client/settings/GameSettings` |
| `b` | `net/minecraft/crash/CrashReport` |
| `pz` | `net/minecraft/entity/DataWatcher` |
| `ps` | `net/minecraft/entity/EntityLiving` |
| `nt$a` | `net/minecraft/profiler/Profiler$Result` |
| `bpo` | `net/minecraft/server/integrated/IntegratedServer` |
| `cq` | `net/minecraft/util/EnumFacing` |

### 8.3 The 24 OptiFine classes Lunar mixins into

| OptiFine class | mixin classes | patch kinds |
|---|---:|---|
| `net/optifine/Config` | 2 | Shadow:6,Overwrite:3,Inject:3,eovileienemtnz:1,WrapMethod:1 |
| `net/optifine/ConnectedProperties` | 2 | Shadow:9 |
| `net/optifine/CustomColors` | 2 | Inject:1,Invoker:1 |
| `net/optifine/CustomItemProperties` | 1 | Shadow:1,Overwrite:1 |
| `net/optifine/CustomSky` | 1 | Inject:2 |
| `net/optifine/Lagometer` | 1 | Inject:1 |
| `net/optifine/RandomEntities` | 1 | Mutable:2,Final:2,Shadow:2 |
| `net/optifine/player/CapeUtils` | 1 | Overwrite:1 |
| `net/optifine/player/PlayerConfigurations` | 1 | Overwrite:1 |
| `net/optifine/player/PlayerItemsLayer` | 1 | Overwrite:2 |
| `net/optifine/reflect/FieldLocatorName` | 1 | eovileienemtnz:2,WrapWithCondition:2 |
| `net/optifine/reflect/FieldLocatorType` | 1 | eovileienemtnz:2,WrapWithCondition:2 |
| `net/optifine/reflect/FieldLocatorTypes` | 1 | eovileienemtnz:2,WrapWithCondition:2 |
| `net/optifine/reflect/ReflectorClass` | 1 | eovileienemtnz:2,WrapWithCondition:2 |
| `net/optifine/reflect/ReflectorMethod` | 1 | eovileienemtnz:2,WrapWithCondition:2,ModifyReturnValue:2,Unique:1 |
| `net/optifine/render/CloudRenderer` | 1 | Inject:2,Shadow:1 |
| `net/optifine/render/VboRegion` | 1 | Inject:7,Unique:6,Redirect:1,WrapWithCondition:1 |
| `net/optifine/shaders/Program` | 1 | Shadow:1 |
| `net/optifine/shaders/Shaders` | 1 | WrapOperation:1 |
| `net/optifine/v1_7/CustomColorizer` | 1 | Inject:1 |
| `net/optifine/v1_7/CustomSky` | 2 | Inject:2,Shadow:1,Overwrite:1 |
| `net/optifine/v1_7/CustomSkyLayer` | 1 | Overwrite:1 |
| `net/optifine/v1_7/ItemRendererOF` | 2 | Redirect:1,Inject:1 |
| `net/optifine/v1_7/RenderPlayerOF` | 1 | Overwrite:1 |

## 9. ASM transformer units: the non-Mixin touches

These are not per-class patches; they are stage-wide rewrites registered by
`mksjajrovaxcwz.loadIchor` (research 41 section 3). They matter because they change vanilla classes even
where no mixin targets them:

| unit | stage | match | what it does |
|---|---|---|---|
| `pyfuxaiyslhtqy` | FINAL | prefix `net/minecraft/client/` | rewrites `Math.random()D` to `ThreadLocalRandom.current().nextDouble()` and `new java/util/Random()` to Lunar's `kwcspmpecjumuf` |
| `aoyiwoqayvvvwi` | INIT | prefix `com/moonsworth/` | replaces every `GL*` call with a throw when no GL context exists |
| `hlyiienpmojqtp` (x2) | OMNIMIXIN_PROCESSING | `com/moonsworth/` | descriptor/field/method mapping fixer, version aliases, lambda deserialisation |
| `dntqhfbsogozcc` | POST_MIXIN | `org/lwjgl/{nanovg,tinyfd,stb,system,opus}` | remaps `BufferUtils`/`PointerBuffer`/`CLongBuffer` to `actually3` and rewires NanoVG |
| `kqjcunyzfrxxyf` | INIT | `com/google/gson/stream/JsonReader` | patches `readEscapeCharacter` to return the last char instead of throwing on an invalid escape |
| `eullmbjypngvyi` | FINAL | Mixin output | repairs Mixin metadata and renumbers synthetic accessors |

Decompiled `pyfuxaiyslhtqy` (the only unit that touches all vanilla client classes) [LOCAL]:

```java
public class pyfuxaiyslhtqy extends lspkjfnqlckgoq {
   public pyfuxaiyslhtqy() { super(new String[]{"net/minecraft/client/"}); }
   public csfsynqghozliz[] stages() { return new csfsynqghozliz[]{tgsatnbfwjekep.FINAL}; }

   @rkqdfsgfpcinpx
   public void fnqeyhodosvkkh(ClassNode cn, MethodNode mn) {
      for (AbstractInsnNode insn : mn.instructions) {
         gotpuivqjphxbd(mn.instructions, insn);
         afewxxutiispeq(mn.instructions, insn);
      }
   }
   private static void gotpuivqjphxbd(InsnList list, AbstractInsnNode insn) {
      if (insn instanceof MethodInsnNode m && m.owner.equals("java/lang/Math")
            && m.name.equals("random") && m.desc.equals("()D")) {
         list.insertBefore(m, new MethodInsnNode(184, "java/util/concurrent/ThreadLocalRandom",
                                                "current", "()Ljava/util/concurrent/ThreadLocalRandom;"));
         m.setOpcode(182); m.owner = "java/util/concurrent/ThreadLocalRandom"; m.name = "nextDouble";
      }
   }
}
```

Consequence for us: a faithful mirror of Lunar's client needs a class-wide pass over
`net/minecraft/client/**` for `Math.random` (and `new Random`), independent of the 323-class table.
Our `string:`/`redirect:` rules can express the `Math.random` rewrite as a redirect
(`java/lang/Math#random()D` -> `java/util/concurrent/ThreadLocalRandom#nextDouble()D`) only if the
descriptor and stack shape match; `nextDouble` is an instance method, so the inserted
`ThreadLocalRandom.current()` receiver makes it a two-instruction rewrite - i.e. an insertion,
not a pure redirect.

## 10. Our transformer: what it supports and what it is missing

Current state of `crates/ojbs-agent/src/transformer.rs`: a bounded, fail-closed pipeline of
`TransformRule`s with hard caps (64 rules, 4 transforms per class, 32 patches per method, 4 KiB
inserted per method). Implemented primitives:

- `StringConstantRule` - exact `String` constant replacement in the constant pool (safe; no
  instruction moves).
- `RedirectRule` - retarget invocations of one method inside one class, same descriptor.
- `MethodPatcher::replace_instruction` - same encoded length and stack effect.
- `MethodPatcher::redirect_invocation` - retarget an invoke by constant-pool reference.
- `MethodPatcher::insert_before_frame` - stack-neutral straight-line insert at an existing
  `StackMapTable` frame, with branch/exception/line-number re-encoding and full re-verify.

Only `noop`, `string:` and `redirect:` are wired into `build_registry`.

### 10.1 Gaps, in dependency order

1. **Injection-point matcher.** `@At` needs INVOKE (owner/name/desc, ordinal, shift
   BEFORE/AFTER), FIELD (opcode), CONSTANT (int/string ordinal), NEW, HEAD, TAIL, RETURN,
   INVOKE_STRING (ldc arg), STORE, INVOKE_ASSIGN, plus `slice`. 800 of 1,955 injectors are
   INVOKE, 449 HEAD, 124 FIELD, 216 TAIL/RETURN.
2. **`inject=` rule and callback binding.** Push the target method's locals as callback
   arguments, call a static callback, honour `cancellable`/`CallbackInfo`. `insert_before_frame`
   can read locals but cannot write them, so cancellable injects need a trampoline or a frame
   recompute.
3. **HEAD at offset 0.** Most methods have no explicit `StackMapTable` frame at the first
   instruction; `insert_before_frame` refuses offset 0 unless a frame exists. Use the implicit
   initial frame.
4. **Wrapper operations.** `WrapOperation` 272, `WrapWithCondition` 107, `WrapMethod` 34.
   Requires a generated helper method in the target class and a call-site rewrite.
5. **Operand modification.** `ModifyExpressionValue` 106, `ModifyVariable` 36, `ModifyArg(s)` 31,
   `ModifyConstant` 28.
6. **Field and constructor redirects.** `@Redirect` on GETFIELD/PUTFIELD/NEW - 149 redirects,
   many fields.
7. **Method replacement and member addition.** `@Overwrite` 38, `@Unique` 313 methods + 284
   fields, `@Accessor/@Invoker` 40. Needs a class writer that can add methods, fields and pool
   entries.
8. **Interface merge.** 259 interfaces across 225 classes.
9. **Access-flag edits.** `@Final` 322, `@Mutable` 26.
10. **Scale.** The caps are sized for a handful of rules: 4 transforms per class vs 32 mixins on
    `ave`, 64 rules vs 323 patched classes. The rule table must become a compiled per-class
    patch program (one rule per class, many edits inside it), or the caps must scale with
    evidence.

### 10.2 Priority build order

Effort: S = a few HEAD injections with existing frames; M = many `@At` sites and callback
binding; L = wrappers/overwrites/member addition.

| # | target | first milestone | why first | effort |
|---:|---|---|---|---|
| 1 | `ave` Minecraft | frame-loop + framebuffer HEAD hooks | every feature hangs off the frame hook | L |
| 2 | `avo` GuiIngame | `renderGameOverlay (F)V` HEAD/RETURN | HUD/module events are the product surface | M |
| 3 | `bcy` NetHandlerPlayClient | inbound packet HEAD events | server/chat/entity events need the packet stream | M |
| 4 | `bfk` EntityRenderer | camera/render HEAD hooks | render pipeline entry | M |
| 5 | `axu` GuiScreen | mouse/key HEAD hooks | menus and all Lunar screens | S |
| 6 | `ek` NetworkManager | send/channel HEAD hooks | outbound packet events | S |
| 7 | `bjl` RendererLivingEntity | nametag/entity render hooks | nameplates, cosmetics, ESP | M |
| 8 | `avn` FontRenderer | full renderer replacement | custom font is a product feature | L |
| 9 | `bfr` RenderGlobal | lazy chunks + entity pass | performance parity | L |
| 10 | `bln` RenderPlayer | arm/equipped-item hooks | first-person cosmetics | M |

## 11. Reproduction

Scratch tools are in `%TEMP%\swarm\patches\` (`DumpMixin.java`, `analyze.py`, `report_data.py`,
`resolve.py`, `manifests.py`, `frags.py`, `atstats.py`).

```powershell
# vanilla class list + OptiFine patch entries
$jar = "$env:JAVA_HOME\bin\jar.exe"   # or the JDK 21 bin dir
& $jar tf "$env:APPDATA\.minecraft\versions\1.8.9\1.8.9.jar" | Where-Object { $_ -like '*.class' } > "$env:TEMP\swarm\patches\vanilla-classes.txt"
& $jar tf "$env:USERPROFILE\.lunarclient\offline\multiver\OptiFine_v1_8.jar" | Where-Object { $_ -like 'patch/*' } > "$env:TEMP\swarm\patches\optifine-patch-entries.txt"

# mixin config index (933 entries) then annotation dump over every mixin class
#   analyze.py reads mixin-index.csv + mixins-dump.tsv + joined.srg + kin and writes per-target.tsv
# DumpMixin is run as:
#   java -cp "$env:TEMP\swarm\patches\dump;$env:TEMP\lunar-genesis-all" DumpMixin "$env:TEMP\lunar-legacy-all" <full.class.Names...>
python "$env:TEMP\swarm\patches\analyze.py"
python "$env:TEMP\swarm\patches\report_data.py"

# one hook, MCP -> SRG -> notch descriptor
python "$env:TEMP\swarm\patches\resolve.py" "net/minecraft/client/Minecraft#runGameLoop"
# -> ave#av ()V

# which configs are active on v1_8 (genesis manifests)
python "$env:TEMP\swarm\patches\manifests.py"

# decompile a mixin
& "$env:JAVA_HOME\bin\java.exe" -jar "$env:TEMP\lunar-tools\vineflower.jar" `
  "$env:TEMP\lunar-legacy-all\com\moonsworth\lunar\...\xkosxomcacksjk.class" "$env:TEMP\swarm\patches\decomp\xkos"
```

## 12. Caveats

- **No baked-vs-vanilla diff exists.** All `bake.zip` files under
  `offline\multiver\cache\72c13d03\*\bake.zip` contain only non-vanilla entries: their entry
  names are Lunar/library class names (`com.eliotlash...`, `com.github.benmanes...`,
  `com.lunarclient...`), zero `net/minecraft`. The bake cache cannot be used to diff patched
  vanilla classes; this inventory comes from the mixin configs, the annotation dump, the `.kin`
  mappings and the OptiFine patch set. [LOCAL]
- 323 counts classes whose `@Mixin` name resolves to a class in `1.8.9.jar` (directly, through
  `joined.srg`, or through `v1_8_inflight_vanilla.kin`). 37 other targets belong to Forge,
  1.7 or 1.12 and were excluded.
- Per-callback version gates (`@eovileienemtnz(min/max)`, `$v1_7`/`$v1_12` members) are not
  applied in the counts: a shared mixin can declare a 1.7-only callback against a class that
  also exists in 1.8. The table is a superset at the class level; section 6 names the 1.8-specific
  members where it matters.
- The exact semantics of `eovileienemtnz.value` (an `int[]`) is [INFERRED]; `min`/`max` are
  confirmed against `xqjpvupnwspita`'s version constants.
- OptiFine counts: 1,050 xdelta entries in the jar; 218 intersect `1.8.9.jar`. The 832 others
  are asset patches, not classes.
- No game launch was performed in this task; every claim is artifact-derived.
