# 102 - Lunar staff mods, rank and badge system (RE)

Read-only research. Inputs: readable Reversal tree
`%TEMP%\swarm\web\Lunar-Client-Reversal` (main + reference source), installed classes
`%TEMP%\lunar-re` (javap/JDK 21), `assets/lunar-metadata/reversal-2.22.35/badges.json`,
and prior docs 01/03/06/07/09/14/15/22/42/78/88. Nothing in `crates/`, `java/` or an
existing `research/*.md` was modified.

Tags: **[LOCAL]** = read from the local jar/source/asset; **[INFERRED]** = deduced
from call sites or from Apollo docs, not observed at runtime.

---

## 1. Staff mods - the three-module enum

### 1.1 Apollo schema

`com.lunarclient.apollo.staffmod.v1` (installed classes, `javap -p`): **[LOCAL]**

| Item | Value |
|---|---|
| `StaffMod` enum | `STAFF_MOD_UNSPECIFIED=0`, `STAFF_MOD_XRAY=1`, `STAFF_MOD_BHOP=2`, `STAFF_MOD_NAMETAGS=3`, `UNRECOGNIZED` |
| `EnableStaffModsMessage` | field 1 `repeated StaffMod staff_mods` (packed enum), field 2 `bool enabled_by_default` |
| `DisableStaffModsMessage` | field 1 `repeated StaffMod staff_mods` (packed enum) |

The public Java module API (`com.lunarclient.apollo.module.staffmod.StaffModModule`)
exposes `enableStaffMods(recipients, list[, enabledByDefault])`,
`disableStaffMods(recipients, list)`, `enableAllStaffMods(recipients[, enabledByDefault])`
and `disableAllStaffMods(recipients)`. `StaffModModuleImpl` keeps a
`Set<StaffMod>` of currently-enabled mods plus prebuilt enable-all/disable-all
messages. **[LOCAL]** `StaffModModule`, `StaffModModuleImpl`

Legacy pre-Apollo channel (`lunarclient:pm`, packet id 12 `staff_mods`) carries
`mod` string + `state` bool; the community helper sends `"XRAY"`. **[DOC]** prior 01.

### 1.2 Client handler and the two-flag model

`StaffModApolloHandler extends ApolloModuleHandler("staff_mod", "Staff Mod")`
handles exactly `EnableStaffModsMessage` and `DisableStaffModsMessage`. **[LOCAL]**
`network/apollo/StaffModApolloHandler.java`

```
Enable:
  ordinals = message.staffModsList.map(Enum::ordinal)
  for each framework7Extension in Client.method44().all():
      staffTrait = extension.getTrait(Framework.staff_mod)   // Staffxray
      if ordinals.contains(staffTrait.getOrdinal()):
          staffTrait.setUnlocked(true)                        // Staffxray.method2(true)
          if message.enabledByDefault:
              extension.getTrait(Framework ModEnabledState).setEnabled(true)
Disable:
  ordinals = ...
  for each extension:
      if ordinals.contains(staffTrait.getOrdinal()):
          staffTrait.setUnlocked(false)
          ModEnabledState.setEnabled(false)
```

Two booleans per staff mod, deliberately separate: **[LOCAL]**

- `Staffxray` (framework trait, ordinal **1**) = *unlocked/granted*. `field4`, default false.
- `StaffXrayState` (mod trait, ordinal **1**) = *armed* state persisted with the mod.
- `ModEnabledState` = the ordinary mod on/off toggle.

Server `Enable` with `enabled_by_default=true` grants **and** turns the mod on.
`enabled_by_default=false` grants it and leaves the player's toggle alone (Lunar docs:
"unlocks and leaves toggle to player"). `Disable` always force-disables. **[LOCAL]**
handler + **[DOC]** Apollo staffmod page.

`Staffxray` and `StaffXrayState` are near-identical Lombok value classes
(`getName()`, `getOrdinal()`, `method1()` get, `method2(boolean)` set). The enum
constant is `("Xray", 1)` in both. **[LOCAL]**

### 1.3 What each staff mod does

| StaffMod | Apollo/JVM | Behaviour | Evidence |
|---|---|---|---|
| XRAY | `STAFF_MOD_XRAY=1` | Hide every block **not** in the selected whitelist, so ores/entities read through terrain. | **[LOCAL]** `BlockModelRendererMixin` |
| BHOP | `STAFF_MOD_BHOP=2` | "Jumps for you while you move and keeps your speed up in the air." Server-granted movement assist. | **[DOC]** Apollo 1.3.0 / prior 09; absent from the 1.8.9 feature list read here **[INFERRED]** |
| NAMETAGS | `STAFF_MOD_NAMETAGS=3` | Nametags through walls, at far distance, while sneaking/invisible/team-hidden. | **[DOC]** Apollo 1.3.0 / prior 09, 14; absent as a staff feature here **[INFERRED]** |

Only Xray exists as a concrete staff feature in this readable tree (`mod/render/staffxray/StaffXray.java`);
BHop and Nametags were added to Apollo in 1.3.0 (2026-10-14) and their client
implementations are not in the recovered source set. Apollo itself warns servers
that BHop may trip anti-cheat movement checks and staff should be exempted. **[DOC]**

### 1.4 StaffXray - exact behaviour

`StaffXray extends AbstractFeature`, id `"STAFF_XRAY"`, `super(false)` (off by default),
category `ModCategory.field5` (render/mod category). **[LOCAL]** `StaffXray.java`

| Element | Value |
|---|---|
| Options root | `xrayToggle` keybind, default **X**, modifier-capable |
| `opacity` | IntegerOption, default **120**, range **1..255**; only read through its getter in this tree, so its exact use is unproven **[INFERRED]** render alpha |
| `xrayBlockList` | MultiSelectOption; choices = all registry block names, defaults = `mc.bridge$xrayBlocks()` (vanilla ore family) |
| Persisted file | `staff_mods.json`, in the per-profile settings directory, via `StaffModsSettings extends FavoriteColorsConfig<Framework7Extension>` |
| Server change | clears armed state (`method8(false)`), reloads chunks, sets `StaffXrayState` false |

Render hook (`BlockModelRendererMixin`, version-gated for 1.8 and 1.12 paths): **[LOCAL]**

```java
if (staffXrayState.isUnlocked() && staffXray.isEnabled()
    && !staffXray.blocks().contains(state.getBlock())) {
    callback.setReturnValue(false); // do not render this block
}
```

So Xray is an **exclusion** renderer over a whitelist, not an ESP overlay: the
whitelist is the set of blocks that stay visible, and the keybind only flips
`field12` when the staff state is unlocked. Chunk reload is required after any
change because baked chunk geometry already contains the hidden blocks.

### 1.5 Staff UI

- Mod-menu tab strip is `mods`, `settings`, `waypoints`, plus `staff` **only when
  a staff mod is enabled**. The staff page reuses the mods card grid filtered to
  staff features. **[LOCAL]** prior 42 (`fjhwqdwpadgqzi`, `zmsrknsxwciqws`).
- The Xray detail pane gets the three options above through the normal option
  widget system (keybind row, slider row, multi-select list); no bespoke UI.
- The cosmetics/profile surfaces (badges, rank) live in the WebOSR web UI, not
  this Java menu. **[LOCAL]** prior 08/35/42.

---

## 2. How the client knows someone is staff

There is **no client-side staff rank enum** in the readable tree. A full-source
search for `enum Rank`, `StaffRank`, `isStaff`, `staffRank` returned nothing. **[LOCAL]**
Staff status arrives through two independent paths:

1. **Capability grant (authoritative for staff mods):** the server running
   Apollo sends `EnableStaffModsMessage` over `lunar:apollo`. That is the only
   thing that unlocks Xray/BHop/Nametags. It is not derived from rank, team,
   cosmetics or name. `TeamMemberManager` is the separate Team module, not staff.
2. **Display metadata (rank, colours, badge):** rank is a **string pair plus a
   colour** sent by Lunar's backend, consumed by nametag, tab and the web UI.
   Rank ids are server-defined; `"NONE"` means unranked, and the dossier's live
   example is `{"id":"DEVELOPER","name":"Developer","colorHex":"#55FFFF"}`. **[LOCAL]** schema in prior 01;
   the client never switches on the id.

Rank colour is presentation only. The in-game nametag logo is tinted from
`logoColorHex` / the cosmetic push `logo_color`, and `rank.colorHex` is the
fallback the backend sets to the same value unless the user customised it. **[INFERRED]**
from `GuiProfile` (`rankName`, `logoColor`, `plusColor`) and `CosmeticManager.Data`.

---

## 3. Rank model and wire fields

### 3.1 Objects

| Source | Fields | Evidence |
|---|---|---|
| `GET /v1/user/{uuid}/appearance` -> `user` | `rank{id,name,colorHex}`, `logoColorHex`, `lunarPlusColorHex`, `equippedBadge{id,name,imageUrl}\|null`, `cosmetics[]` | **[LOCAL]** our `ojbs-core::cosmetics::{RankInfo,BadgeInfo,CosmeticsUser}`, `ojbs-accounts::lunar_api::{Rank,EquippedBadge,UserAppearance}`; schema in prior 01 |
| `PlayerCosmeticsPushV2` (websocket, other players) | `player_uuid`, `logo_color`, `logo_always_show`, `plus_color`, `conditional_cosmetics[]`, `default_cosmetics[]`, `badge_id`, `outfit_uuid` | **[LOCAL]** prior 01, our `ojbs-accounts/src/lunar_net/social/account.rs` field 7 `badge_id` |
| `LoadTabLogosResponse.TabLogo` | `player_uuid`, `logo_color`, `plus_color`, `badge_id` | **[LOCAL]** `TabLogoManager.method9` |
| Conversation participant / friend / friend-request | `rank_name`, `badge_id`, plus logo/plus colours | **[LOCAL]** our `conversation.rs`, `friend.rs`; `GuiProfile.method1` |

`GuiProfile` is the display struct: `uuid`, `username`, `logoColor` int,
`plusColor` int, `rankName` string, `radioPremium` bool, `badge` (`Gui2Handler2`).
`provide()` emits `lunarPlus{isLunarPlus,plusColor,logoColor}`, `rankName`,
`radioPremium`, `badge`. **[LOCAL]** `GuiProfile.java`

### 3.2 Formatting rules observed

- Nametag: Lunar logo glyph tinted by logo colour, a small plus glyph when the
  user has Lunar+, then the badge icon. Each addition widens the black plate
  (badge `+6` each side, plus `+5` each side; logo shifts text start by `+13`). **[LOCAL]**
  `RendererLivingEntityMixin.lunar$renderNametagAdditions` / `impl$renderLivingLabel`.
- Tab list: right icon is the badge when `tabBadge` is on; logo/plus are drawn at
  the left. Row width is the sum of enabled elements (9 px each). **[LOCAL]** `Tab.java`,
  `TabLogoManager.method4`.
- Chat: Lunar does **not** inject rank or badge into chat text. `ChatController` is
  the Twitch stream chat controller, unrelated. Server chat prefixes remain the
  server's business. **[LOCAL]** + **[INFERRED]**.
- Colour values travel as ARGB ints; the API uses `#RRGGBB` hex strings and the
  websocket uses packed ints. Alpha is applied at draw time by `ColorUtils.method18(fill)`.

---

## 4. Badge catalogue and equip flow

### 4.1 Catalogue

`assets/lunar-metadata/reversal-2.22.35/badges.json` is a JSON array of **42**
entries with keys `id`, `name`, `description`, `resource`, `releasedAt`, `animated`.
41 are static, **Trophy (id 1) is the only animated badge**. Ids range **1..289**.
Assets are `lunar:badges/<file>.webp`; for animated badges the client derives the UI
texture by replacing `.webp` with `.gif`. **[LOCAL]** `BadgeManager.method4`.

| id | name | resource |
|---|---|---|
| 1 | Trophy | trophy.webp (animated) |
| 2 | Plus | plus.webp |
| 35 | Wrench | wrench.webp |
| 36 | Snowflake | snowflake.webp |
| 37 | Shirt Plain | shirt-plain.webp |
| 38 | Shirt Gold | shirt-gold.webp |
| 39 | Shirt Diamond | shirt-diamond.webp |
| 40 | Pumpkin | pumpkin.webp |
| 41 | Lunar Plain | lunar-plain.webp |
| 42 | Lunar Gold | lunar-gold.webp |
| 43 | Lunar Diamond | lunar-diamond.webp |
| 44 | Icecream | icecream.webp |
| 45 | Hat | hat.webp |
| 46 | Easter Egg | easter-egg.webp |
| 47 | Dog | dog.webp |
| 48 | Diamond | diamond.webp |
| 49 | Dancing | dancing.webp |
| 50 | Advent Calendar (2025) | christmas-tree.webp |
| 51 | Chat Plain | chat-plain.webp |
| 52 | Chat Gold | chat-gold.webp |
| 53 | Chat Diamond | chat-diamond.webp |
| 54 | Apex | apex.webp |
| 55 | Jordan | jordan.webp |
| 56 | Macguy | macguy.webp |
| 57 | Physci | physci.webp |
| 90 | Lunar 7 Year | lunar7.webp |
| 123 | Lunar 7 Year (Pink) | 76.webp |
| 124 | Lunar 7 Year Black Moon | blackmoon.webp |
| 157 | Tux Badge | tuxedo_badge.webp |
| 158 | Tuxedo Badge (Black) | tux_black.webp |
| 159 | Tuxedo Badge (Gold) | tux_gold.webp |
| 160 | Tuxedo Badge (Silver) | tux_silver.webp |
| 190 | Gift Gauntlet (Bronze) | fistbronze.webp |
| 191 | Gift Gauntlet (Silver) | fistsilver.webp |
| 192 | Gift Gauntlet (Gold) | fistgold.webp |
| 193 | Gift Gauntlet (Diamond) | fistdiamond.webp |
| 194 | Snake | snake.webp |
| 223 | Soccer Ball (One) | ballone.webp |
| 224 | Soccer Ball (Two) | balltwo.webp |
| 225 | Soccer Ball | ballthree.webp |
| 256 | PvPHQ | pvphq.webp |
| 289 | Medal | medal.webp |

The installed textures folder from the earlier harvest had **46** badge images and
latest id 357 (prior 06/22), so the shipped JSON is a subset of the CDN catalogue:
treat the file as the offline fallback, not the complete live set. **[LOCAL]** asset + **[INFERRED]**
from the count difference.

### 4.2 Loading and rendering

- `BadgeManager extends ItemMapHandler<Integer, Gui2Handler2>`; `badges.json` is
  `lunar:badges.json` on the texture path. It parses each object into
  `Gui2Handler2(id, name, description, resource, resourceUi, releasedAt, animated)`
  and indexes by id. Malformed entries are logged and skipped. **[LOCAL]**
- Textures are registered once resources are loaded, one `Util2Handler` per badge,
  and registered again after a reload. Debug keybinds: reload badges `=`, reload
  textures `;` (both require the dev/prod check to pass). **[LOCAL]**
- Draw helpers `BadgeManager.method8/9/10` update the animation then blit through
  `LcuiScreen`; 8x8 is the nametag/tab size.
- UI: badge picker is a tab in the Cosmetics web screen, fed by
  `BadgeManager.getProvider()` -> `GuiIterator` with an `ownedBadges` array
  (`OwnedBadge.provide()`).

### 4.3 Owned badges and equip

`OwnedBadge` = `Gui2Handler2 badge` + `grantedAt` + `expiresAt` +
`ExpirationReason` + `isLunarPlus`. It serialises `badge`, `expiresAt`, `expiresIn`
(human expiry string), `grantedAt`, `grantedAtReadable`, `expirationReason`,
`isLunarPlus`. **[LOCAL]** `OwnedBadge.java`

`OwnedBadge.method2(proto)` resolves the proto badge id against the local
catalogue and drops it if unknown. The owned list arrives from the
`badge.v1.BadgeService` login response; `RefreshBadgesPush` refreshes it. **[LOCAL]**
for the class/flow, **[INFERRED]** for the service response shape.

Equip flow: **[LOCAL]** `BadgeBridge.java`

```java
@CallbackJS("equip")
static void equip(Integer badgeId) {
    BadgeManager manager = Client.badges();
    Badge badge = manager.catalogue().get(badgeId);
    if (badge != null || badgeId == -1) {
        manager.equip(badgeId);                 // updates the active Outfit badgeId
        Client.cosmetics().service().equipBadge(
            null, EquipBadgeRequest.newBuilder().setBadgeId(badgeId).build(), ok -> {});
    }
}
```

`BadgeManager.method5` writes the badge into the current `Outfit` (`method13(badge)`),
saves the outfit, and updates the cached profile map for the session UUID. `-1`
clears the equipped badge. The outfit is the persistence unit, so a badge is part
of an outfit and changes with it. **[LOCAL]** `BadgeManager.java`, `Outfit.java`

`BadgeService` (`com.lunarclient.websocket.badge.v1`) has `LoginRequest/Response`,
`EquipBadgeRequest{id}` / `EquipBadgeResponse`, and `RefreshBadgesPush`. **[LOCAL]**
installed protos.

---

## 5. Cosmetics / profile integration summary

```
backend appearance API ──► rank/logo/plus/badge ──► launcher & web UI
websocket BadgeService ──► owned badges ──► badge picker ──► EquipBadgeRequest
websocket CosmeticService ─► PlayerCosmeticsPushV2 (badge_id, logo_color, plus_color)
        │
        ├─► CosmeticManager.Data {r,g,b, logoAlwaysShow, plusColor, plus?, badge}
        ├─► TabLogoManager.Data {logoColor, plusColor, badge}  (tab list)
        └─► RendererLivingEntityMixin nametag additions (logo, plus, badge)
Outfit (current) ──► badgeId persisted per outfit; equipped badge shown everywhere
```

The same `CosmeticManager.Data` record feeds the nametag and the tab list; the tab
list falls back to a 10-minute/300-entry cache filled by `LoadTabLogosRequest`
for players whose data has not been pushed yet, batching at most one request per
3 s. **[LOCAL]** `TabLogoManager`

---

## 6. Our delta

| Area | ojbs-core | helper (`ojbs-agent`/`ojbs-hud`) | launcher (`ojbs-launch`) |
|---|---|---|---|
| Staff mod codecs | `apollo/staffmod.rs` complete: enable/disable round trip, `StaffMod` enum, malformed-input tests **[LOCAL]** | `apollo_client.rs` decodes both types; `apollo_modules.rs` keeps a `BTreeSet<i32>` capped at 64 and drops `enabled_by_default` **[LOCAL]** | none |
| Staff toggles/UI | none | no per-mod unlock/armed pair, no staff tab, no Xray hook tied to the grant **[LOCAL]** | none |
| Rank model | `RankInfo{id,name,colorHex}` in `cosmetics.rs` **[LOCAL]** | appearance HUD prints cosmetic names only; rank/badge not rendered **[LOCAL]** | no rank surface **[LOCAL]** |
| Badge model | `BadgeInfo{id,name,imageUrl}`; `CosmeticsUser.equipped_badge` **[LOCAL]** | no badge render | none |
| Badge catalogue | — | `ojbs-cosmetics/sprays.rs` parses `badges.json` (array or `{badges}`), resolves assets **[LOCAL]** | none |
| Badge settings | — | `GeneralSettings{tab_logo,tab_badge,nametag_logo,nametag_badge}` defaults true **[LOCAL]** | none |
| Equip flow | `EquipBadgeRequest`-shaped outfit badge id in `ojbs-cosmetics/equip.rs` **[LOCAL]** | no owned-badge list or equip call | none |
| Nametag Apollo | `apollo/nametag.rs` complete codec **[LOCAL]** | `ApolloModules.nametags` retained as `uuid -> OverrideNametag` **[LOCAL]** | none |

Net: the wire layer and the data models exist; the **decision layer** (staff
grant -> armed -> enabled), the **UI layer** (staff tab, badge picker) and the
**render layer** (Xray, badge/logo on nametag and tab) do not.

---

## 7. Top-6 build order

| # | Build | Why first | Size | Where |
|---|---|---|---|---|
| 1 | Staff grant state machine: `unlocked` + `armed` + `enabled`, honour `enabled_by_default`, persist `staff_mods.json`, reset on server change | Every other staff feature hangs off it; today `enabled_by_default` is silently dropped | **S** | `ojbs-core` (pure state) + `ojbs-agent/apollo_modules.rs` |
| 2 | Rank/badge display model: normalise `rank{id,name,colorHex}`, `logoColor`, `plusColor`, `badgeId` into one per-player record; hex/ARGB conversion; `NONE` handling | One record feeds nametag, tab, profile and launcher; avoids three divergent copies | **S** | `ojbs-core` |
| 3 | Staff tab in the mod menu, filtered to staff features, hidden unless a staff mod is granted | Matches Lunar's UI contract and makes the toggles discoverable/testable | **M** | helper (`ojbs-hud` menu) |
| 4 | Staff Xray: block whitelist config, ore defaults, keybind, render-exclusion hook, chunk reload | The one staff mod with a fully recovered implementation; validates #1 end to end | **M** | `ojbs-agent`/`ojbs-render` |
| 5 | Nametag/tab composition: logo tint, plus glyph, 8x8 badge, plate widening, per-element settings toggles | Uses #2 and the existing `nametag_badge`/`tab_badge` settings; visible parity win | **M** | `ojbs-hud`/`ojbs-agent` |
| 6 | Owned-badge + equip flow: badge picker fed by `badges.json`, outfit persistence, `EquipBadgeRequest` over the websocket, refresh push | Largest surface (network + UI + profile sync); the rest is useless without a way to choose a badge | **L** | `ojbs-launch` UI + `ojbs-accounts` transport + `ojbs-cosmetics` |

BHop/Nametags staff mods are out of this six: their client bodies are not in the
recovered source, so they would be built from the Apollo contract and observation,
not from the shipped implementation. **[INFERRED]**

---

## 8. Open questions

1. Exact rank id set and priority order live in the backend; only `NONE` and
   `DEVELOPER` are attested. Do we need a local priority table or just trust the
   single `rank` object? **[INFERRED]**
2. `opacity` (120) has no observable consumer in the readable source; confirm whether
   it is the Xray plate alpha or was orphaned by a refactor.
3. Does the live CDN serve more badges than the 42 in `badges.json` (id 357 seen on
   the install) - yes per count, but the authoritative list endpoint is unknown.
4. Whether `enabled_by_default=false` is ever used by Lunar staff servers, or
   whether they always auto-enable.
