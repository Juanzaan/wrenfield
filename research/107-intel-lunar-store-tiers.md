# 107 — Lunar store, account tiers and Lunar+ monetisation

**Date:** 2026-12-18. **Agent:** web-intel 6 (Lunar One project).
**Scope:** public store pages, public docs, public appearance API, plus the local `en_US.json`, `badges.json`,
`cosmetics.json` and Rust/Java models for cross-check. **No** `crates/`, `java/` or existing `research/*.md`
was modified. Nothing was downloaded or executed; live API JSON was queried in memory and the rank
observations were saved to `%TEMP%\swarm\intel6\rank-appearance-observations.json`.

Tags: **[WEB]** = fetched/verified from the URL in this pass; **[LOCAL]** = read from this workspace;
**[INFERRED]** = deduction from the cited facts; **no-data** = searched, nothing public found.

Prior coverage (do not re-derive): `54-web-harvest-lunar-one`, `78-lunar-cosmetics-ui-re` (Lunar+
manager and locker gating), `88-intel-lunar-ecosystem` (appearance API overview, Apollo), `92-intel-cosmetics-chat`
(store sitemap counts, badge/cosmetic counts), `93-lunar-protocol-proto-inventory` (proto field numbers),
`102-lunar-staff-rank-badge-re` (rank/badge model and nametag composition).

---

## 0. TL;DR

1. **Four independent identity axes, not one "rank":** backend `rank{id,name,colorHex}`, `logoColorHex`,
   `lunarPlusColorHex` (plus glyph), and `equippedBadge`. A player can be unranked and still have a Lunar+
   plus colour and a badge. Rank colour is only a default; the logo colour is user-customisable. **[WEB]**
2. **Seven rank ids observed live:** `OWNER #AA0000`, `ADMIN #FF5555`, `DEVELOPER #55FFFF`,
   `AGENT #AA00AA`, `SUPPORT #00AAAA`, `TESTER #FFFF55`, `NONE #FFFFFF`. **[WEB]**
3. **Lunar+ subscription:** `$6.99/month` (`$17.49/3m`, `$34.99/6m`, `$69.99/12m`); a one-time purchase
   variant is `$7.99/$18.49/$35.99/$70.99` for the same terms. Tebex product ids `4786099, 4786101,
   4786102, 4786105` and `6447532, 6447536, 6447537, 6447541`. **[WEB]**
4. **Lunar+ perks (official):** exclusive cosmetics, 10% store discount, Discord perks, cloth cloaks,
   a monthly emote, unlimited friends (free tier is 100), group chats up to 24, ad-free launcher, more
   profile-share slots, hosted-world slot boost, and a plus-icon colour unlocked every 3 months. **[WEB]**
5. **Plus colour ladder is 19 entries** (Included + 18 milestones, 3 months through 54 months), exact
   hex values below. A 2025-era article still says "15 plus icons"; the current store page is the newer
   source. **[WEB]**
6. **Store catalogue is public and huge:** 4,731 product pages, 24 collections, 212 partner pages
   (`store.lunarclient.com/sitemap.xml`, already counted in 92). 161 creator partners on the creators page.
   Base prices: cloaks `$12.50`, wings/pets/companions `$15–20`, suits/auras/headwear/bodywear `$5–8.50`,
   emotes `$5–8.50`, bundles `$17.50–50`, Jams `$4.99`, Lunar FM free tier `$0.00` with premium from `$4.99`.
   A 30% Winter Vault Sale was active at fetch. **[WEB]**
7. **Cosmetic exclusivity is account-side, not asset-side.** The public `cosmetics.json` has no
   `LUNAR_PLUS` tag/field; Plus access is expressed by `plus_free_ids`, `has_all_flag` and owned lists in the
   websocket login responses. **[WEB]** proto + **[LOCAL]** catalogue tag set + **[INFERRED]**.
8. **Our client should gate none of it.** Every Lunar+ gate has a free, local home in our tree
   (gate table in §9). The only parity work is *display*: rank colours, plus colours and badges.

---

## 1. The four axes

| Axis | Source | Field(s) | Gates anything? |
|---|---|---|---|
| Rank | backend / appearance API / social protos | `rank{id,name,colorHex}` or `rank_name` | No. Presentation only. |
| Logo colour | appearance API, cosmetic push | `logoColorHex`, `logo_color` | No. Defaults to rank colour, user can override. |
| Lunar+ plus colour | appearance API, cosmetic push | `lunarPlusColorHex`, `plus_color` | Display of the plus glyph. Colour is a Lunar+ tenure reward. |
| Badge | appearance API, BadgeService | `equippedBadge{id,name,imageUrl}`, `badge_id` | No. Owned badges can be equipped; some are `isLunarPlus`. |

`GUIProfile.provide()` in the client emits `lunarPlus{isLunarPlus,plusColor,logoColor}`, `rankName`,
`radioPremium`, `badge`; the nametag draws logo → plus → badge and widens the plate per element
(`+5` per side for plus, `+6` per side for badge, `+13` logo offset). **[LOCAL]** from 102/`GuiProfile`.

---

## 2. Rank tiers and colours (live, public API)

`GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` is unauthenticated, 60 s cache. Values
below were read on 2026-12-18 from staff-page UUIDs. **[WEB]**

| rank.id | rank.name | colorHex | Example players |
|---|---|---|---|
| `OWNER` | Owner | `#AA0000` | TheBroJordan, Physci, macguy |
| `ADMIN` | Admin | `#FF5555` | TrentinTheKid, Sanity, Limies, mlgboi |
| `DEVELOPER` | Developer | `#55FFFF` | Apex, Deobfuscator, PR0CESS |
| `AGENT` | Agent | `#AA00AA` | Patrol, Velighted |
| `SUPPORT` | Support | `#00AAAA` | Auerie, Kiss, Catstaboli, Jorcs, QuickBuy, girlkatie, Auvrie |
| `TESTER` | Tester | `#FFFF55` | sc1y, Diph |
| `NONE` | None | `#FFFFFF` | CantParkour, H0LDING, EYMOSES |

Cross-checks and caveats:

- The staff page's sections are Owner (3), Developer (16), Admin (8), Agent (4), Staff (14), Tester (6),
  Artist (6). "Staff" maps to the `SUPPORT` rank in the API, and the Artist section is often unranked
  (`EYMOSES` = `NONE`). **[WEB]**
- Community colour guides match the API for Support (cyan), Admin (light red), Developer (light blue),
  Agent (dark purple), Tester (yellow), Partner (gold), Lunar+ (pink logo + green plus), normal user
  (white). **[WEB]** community, **[INFERRED]** where not API-verified.
- **Media/partner rank is not observed.** The official article says media partners get a gold Lunar Client
  logo in-game; every creator probed (`xNestorio`, `Hannahxxrose`, `BastiGHG`, `Fabo`, `TapL`, `Purpled`,
  `lolitsalex`, `sweatgod`, and others) returned no appearance record. `no-data` for the exact rank id or
  hex; `#FFAA00` is the gold used elsewhere in the plus ladder and is the likely partner default. **[INFERRED]**
- Logo colour is independent of rank: Apex is rank `#55FFFF` but logo `#ff5555`; Diph is rank
  `TESTER #FFFF55` but logo `#00aaaa`; unranked emilart has logo `#ff55ff`. **[WEB]**
- Our code currently knows only `NONE` and `DEVELOPER`: `crates/ojbs-core/src/staff.rs` constants
  `RANK_NONE`, `RANK_DEVELOPER`, `DEVELOPER_COLOR_HEX`, and `known_rank()`. This file is the update.

---

## 3. Lunar+

### 3.1 Price structure

From the store's Next.js payload on `https://store.lunarclient.com/category/plus` **[WEB]**:

| Term | Months | Subscription price | Tebex id | One-time price | Tebex id |
|---|---:|---:|---:|---:|---:|
| monthly | 1 | `$6.99` | 4786099 | `$7.99` | 6447532 |
| quarterly | 3 | `$17.49` | 4786101 | `$18.49` | 6447536 |
| semi-annual | 6 | `$34.99` | 4786102 | `$35.99` | 6447537 |
| annual | 12 | `$69.99` | 4786105 | `$70.99` | 6447541 |

- The page's headline is "Starting from $6.99"; a `Switch to one time` control selects the second set.
  Terms confirm a subscription can be paid as a one-time fee for the chosen term or as recurring payments,
  attached to the Lunar ID. **[WEB]**
- Cancellation is through Tebex (`checkout.tebex.io/payment-history`). **[WEB]**
- `trialDays` is `$undefined` in the payload: **no trial** in the current data. **[WEB]**
- Lunar+ and Lunar FM (radio) are separate subscriptions. **[WEB]**

### 3.2 Perks, as stated officially

From `https://store.lunarclient.com/category/plus` and
`https://lunarclient.com/news/is-lunar-worth-it-the-ultimate-breakdown` **[WEB]**:

| Perk | Detail |
|---|---|
| Exclusive cosmetics | Collection only for Lunar+ users: wings, shoes, pets, cloaks, bandanas, masks, backpacks, etc. Some always included, some rotate monthly, more unlock with tenure. |
| Monthly emote | One random emote at the start of each month, plus the default dance emote. |
| Monthly spray | "Free Monthly Lunar Plus Spray" (local string). |
| Plus colour | New colour every 3 months of cumulative subscription; 19 entries today (§3.3). |
| Cloth cloaks | Cloth physics applied to all cloaks; also rendered on other players. |
| Store discount | 10% off the whole store, stacks with sales; applied when logged into the store. |
| Discord perks | Role, role icon, exclusive channels, leveling boost. |
| Friends | Removes the 100-friend limit (unlimited). |
| Group chats | Up to 24 members. |
| Ads | Ad-free launcher. |
| Profile sharing | Extra share slots (local string `profileShareLimitReachedGetPlus`). |
| Hosted worlds | Player-cap boost (local string `hostedWorldLunarPlusBoost`). |

### 3.3 Plus-colour ladder

Rendered table on the store page, parsed from the HTML swatch rows **[WEB]**. Subscription time is
cumulative and does not reset on cancel.

| Milestone | Hex | Milestone | Hex |
|---|---|---|---|
| Included | `#00e519` | 2 Years 3 Months | `#BC243C` |
| 3 Months | `#ffff55` | 2 Years 6 Months | `#FFFFFF` |
| 6 Months | `#55ffff` | 2 Years 9 Months | `#C4FC18` |
| 9 Months | `#ffaa00` | 3 Years | `#111174` |
| 1 Year | `#5555ff` | 3 Years 3 Months | `#FC3D03` |
| 1 Year 3 Months | `#FF55FF` | 3 Years 6 Months | `#FF8AFF` |
| 1 Year 6 Months | `#00AAAA` | 3 Years 9 Months | `#7B68EE` |
| 1 Year 9 Months | `#008000` | 4 Years | `#FFD700` |
| 2 Years | `#FD349C` | 4 Years 3 Months | `#20B2AA` |
| | | 4 Years 6 Months | `#FF6347` |

Live plus colours match the ladder: Physci `#00e519`, macguy `#fd349c`, Patrol `#ff6347`, Apex
`#ffffff`, sc1y `#ffaa00`. **[WEB]**

### 3.4 What the wire says Lunar+ is

From the extracted protos in 93 **[WEB]**, cross-referenced with our codecs:

- `lunarclient.websocket.cosmetic.v2.CosmeticService`
  - `LoginResponse{1:logo_color, 2:logo_always_show, 3:plus_color, 4:available_plus_colors,
    5:plus_free_ids, 6:owned_cosmetics, 7:has_all_flag, 8:rank_name, 9:favorite_ids, 10:outfits,
    11:outfit_tree, 12:artist_tools, 13:ownership_visibility, 14:tester_tools, 15:discord_rewards,
    16:discord_tag_rewards}`
  - `UpdateLunarPlusColorRequest/Response` is the mutation for the plus colour.
  - `EquippedCosmetic{1:cosmetic_id, 2:geckolib_metadata, 3:cloth_cloak, 4-8 show/over flags,
    9:hat_height_offset, 10:flip_arm}`
  - `OwnedCosmetic{1:id, 2:granted_at, 3:expires_at, 4:expiration_reason, 5:gift_info}`
  - `Outfit{1:id, 2:name, 3:cosmetics, 4:favorite, 5:created_at, 6:updated_at, 7:skin_hash, 8:badge_id}`
- `subscription.v1.PlayerCosmeticsPushV2{1:player_uuid, 2:logo_color, 3:logo_always_show, 4:plus_color,
  5:conditional_cosmetics, 6:default_cosmetics, 7:badge_id, 8:outfit_uuid}`
- `emote.v1.EmoteService.LoginResponse{5:has_all, 7:owned, 8:equipped, 9:plus_free_ids}`
- `spray.v1.SprayService.LoginResponse{1:owned_sprays, 2:equipped_sprays, 4:has_all_flag,
  5:max_active_sprays, 6:plus_free_ids}`
- `badge.v1.BadgeService.LoginResponse{1:owned_badges, 2:equipped_badge_id, 3:has_all_badges_flag}`
- `server.v1.CheckAuthorizedFeaturesResponse{1:scopes, 2:associated_cosmetic_ids,
  3:associated_emote_ids, 4:associated_spray_ids}`

So Lunar+ is not one boolean on the wire: `has_all_flag` + `plus_free_ids` + `available_plus_colors` +
`plus_color` + the owned lists are the actual model. A replica should keep the fields parseable for
compatibility but always resolve ownership to "all".

---

## 4. Free vs paid

| Thing | Free | Lunar+ | Separate paid |
|---|---|---|---|
| All client mods, HUD, settings, waypoints, chat | yes | same | — |
| Rank/logo/badge display | yes | yes | — |
| Cosmetics | buy individually | exclusive collection + `plus_free_ids` | store items/coins |
| Emotes | buy individually | monthly + default dance | store emotes |
| Sprays | buy individually | monthly spray | store |
| Cloth cloaks | **no** | yes | — |
| Plus colour | no plus glyph | yes, tenure ladder | — |
| Friends | 100 | unlimited | — |
| Group chat | smaller | 24 | — |
| Launcher ads | present | removed | — |
| Store discount | 0% | 10% | coins give another 5% |
| Radio | free stations `$0.00` | separate | Lunar FM from `$4.99`/mo |
| Jams | — | separate | `$4.99` each |

The base client and all its mods are free; the paid surfaces are cosmetics, coins, Lunar+, Lunar FM and
Jams. **[WEB]** store pages **[LOCAL]** `86-lunar-public-feature-parity`.

---

## 5. Store catalogue

Facts from the sitemap already harvested in 92 plus fresh category pages **[WEB]**:

- `https://store.lunarclient.com/sitemap.xml`: 5,119 URLs = **4,731 product pages**, 24 collection pages,
  212 partner pages.
- Product URL shape: `/products/<numericId>/<slug>`; store ids are 7-digit and a separate namespace from
  cosmetic ids (`<= 10,022`). **[INFERRED]**
- Categories in the store nav: Pets, Wings, Coins, Lunar FM, Jams, Lunar+, Bundles, Bodywear, Companions,
  Cloaks, Suits, Auras, Headwear, Emotes (14 entries; 10 are cosmetic categories).
- Product pages are server-rendered: name, category, tags, original/sale price, coin price, `Released:`
  date, description, related products. No public store API was found; the sitemap is the index. **[WEB]**

Representative **base** prices (before the 30% Winter Vault Sale active on 2026-12-18) **[WEB]**:

| Category | Base price | Examples (name → base) |
|---|---:|---|
| Cloaks | `$12.50` | Black Glitched Lunar, Cheetah, Swimming Dolphin, Fire Creature |
| Wings | `$20.00` | Dragon Wings (Green), Demon Wings (Red), Crystal Wings (Amethyst) |
| Pets | `$15.00` | Dragon (Black), Capybara, Cockatiel, Bee |
| Companions | `$20.00` | Tiny Mini Me, Yeti, Christmas Cat, BIGGEST BIRD |
| Suits | `$8.50` (some `$5.00`) | Summer Blue Outfit, Alien, Samurai (Gold), Pear Onesie `$5.00` |
| Auras | `$8.50` | Dragon Aura (Green), Fish Aura, Rainbow Aura |
| Headwear | `$8.50` / `$5.00` | Astronaut Helmet, Santa Hat `$5.00` |
| Bodywear | `$8.50` / `$5.00` | Astronaut Backpack, Lunar Client Necklace `$5.00` |
| Emotes | `$8.50` / `$5.00` | Twerk, Bongo Cat, Tubbo Spinning Boat `$5.00` |
| Bundles | `$17.50–50.00` | Fabo Fire Bundle `$17.50`, Ghost Bundle `$35.00`, Water Elemental `$40.00`, `$50.00` max seen |
| Jams | `$4.99` | 20 Min, 505, The Hills, Sky |
| Lunar FM | `$0.00` free tier; `$4.99` premium | Styngr radio |
| Coins | `$10 / $25 / $50 / $100` packages | balance capped at `$500`, coins never expire, 5% discount when paying with coins |

Partner products follow the same price bands (bandanna/headwear `$5.00`, cloak `$12.50`, wings/companion
`$20.00`, bundle `$15.00–17.50`), with 30% off at fetch. **[WEB]**

---

## 6. Public appearance API schema

`GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance`, no auth, 60 s cache, 404 →
`{"user":null}`. **[WEB]** (fresh calls) + **[LOCAL]** `crates/ojbs-core/src/cosmetics.rs` and
`crates/ojbs-accounts/src/lunar_net/endpoints.rs`.

```json
{"user": {
  "uuid": "...", "username": "...",
  "rank": {"id": "DEVELOPER", "name": "Developer", "colorHex": "#55FFFF"},
  "logoColorHex": "#ff5555",
  "lunarPlusColorHex": "#ffffff",
  "equippedBadge": {"id": 56, "name": "Twitchcon", "imageUrl": "https://..."} ,
  "cosmetics": [{"id": 10022, "name": "Viper Timberline", "category": "cloak", "imageUrl": "https://..."}]
}}
```

- `rank.id` is `NONE` when unranked; `rank.colorHex` is a default, not authoritative for the drawn logo.
- `lunarPlusColorHex` is `null` without Lunar+, else one of §3.3.
- `equippedBadge` is `null` or an object; `cosmetics` is the equipped list with category strings such as
  `"cloak"`.
- 400 `ZodError` for a malformed UUID (observed with an undashed one), 404 for an unknown user.

---

## 7. Local cross-check

### 7.1 Language strings (`java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json`)

| Line | Key | Value |
|---:|---|---|
| 8026 | `adjustLunarPlusColor` | "Adjust Lunar+ Color" |
| 8161 | `hostedWorldLunarPlusBoost` | "This server has more slots because of §dLunar§a+" |
| 8747 | `lunarPlusEmote` | "§dFree Monthly Lunar §aPlus §dEmote" |
| 8763 | `lunarPlusSpray` | "§dFree Monthly Lunar §aPlus §dSpray" |
| 8882 | `logo` | "PLUS COLOR" |
| 9013 | `lunarPlus` | object |
| 9015 | `lunarPlus.originalLunarPlus` | "Original Lunar Plus" |
| 9016 | `lunarPlus.monthLunarPlus` | "$0 Month Lunar Plus" |
| 9021 | `nametag.lunarPlusColor` | "Lunar+ Color" |
| 9022 | `nametag.noLunarPlusColor` | "None" |
| 9024 | `nametag.lunarPlusPrompt` | "Get Lunar+ to color the plus on your nametag." |
| 9040/9041 | `nametag.tour.plusTitle/plusMessage` | "Pick a Lunar+ color" / "Choose the color of the plus on your logo." |
| 9197 | `purchase_lunar_plus` | "Purchase Lunar+ to enable Cloth Cloaks!" |
| 9266 | `profileShareLimitReachedGetPlus` | "Your share slots are full... or get §dLunar§a+§r for more slots." |

Related free-tier strings: `renderClothCloaks` / `showClothCloaksForOthers` (5679/5687) are ordinary
settings, not store CTAs.

### 7.2 Assets

- `assets/lunar-metadata/reversal-2.22.35/badges.json`: **42 badges**, ids 1..289, Trophy (1) the only
  animated one. Installed client had 46 textures with latest id 357 (92/102): treat the JSON as fallback.
- `assets/lunar-metadata/reversal-2.22.35/cosmetics.json`: **5,582 entries**, 15 fields, no Lunar+
  ownership field. Its tag vocabulary (ANIMALS, HOLIDAY, LOGO, …) has **no** `LUNAR_PLUS` tag. **[LOCAL]**
- Installed catalogue is fresher: 5,866 cosmetics, 184 emotes, 7 sprays, 46 badges (92).

### 7.3 Our code

| Concern | Path | State |
|---|---|---|
| Rank table | `crates/ojbs-core/src/staff.rs` | `RANK_NONE`, `RANK_DEVELOPER`, `DEVELOPER_COLOR_HEX`; `known_rank()` knows 2 ids only |
| Display record | `crates/ojbs-core/src/staff.rs` `DisplayModel{rank,name_rgb,plus_rgb,badge_id,show_logo,logo_always_show}` | models all four axes |
| Badge constants | same file | `CLEAR_BADGE_ID=-1`, `TROPHY_BADGE_ID=1`, `TAB_ELEMENT_WIDTH_PX=9` |
| Appearance models | `crates/ojbs-core/src/cosmetics.rs` | `RankInfo` (l.53), `BadgeInfo` (l.62), `CosmeticsUser` (l.82, `lunar_plus_color_hex` l.87) |
| Cosmetic push | `crates/ojbs-accounts/src/lunar_net/social/account.rs` | `PlayerCosmeticsPushV2` (l.714), `plus_color` field 4, `badge_id` field 7 |
| Social state caps | `crates/ojbs-accounts/src/lunar_net/social/state.rs` | `MAX_FRIENDS=512`, `MAX_PARTICIPANTS_PER_CONVERSATION=512` |
| Conversation limits | `crates/ojbs-accounts/src/lunar_net/social/conversation.rs` | `Conversation.participant_limit` (l.734), `LoginResponse.participant_limit` (l.1027) |
| Cloth settings | `crates/ojbs-cosmetics/src/settings.rs` | `render_cloth_cloaks` (l.84, default **true** l.107), `cloth_cloak` (l.279, default false l.295) |
| Cloth equip | `crates/ojbs-cosmetics/src/equip.rs` | `cloth_cloak` mirrored into equipped state (l.64) |
| Lunar+ item flag | `crates/ojbs-cosmetics/src/item_state.rs` | `is_free_lunar_plus` (l.98) — a gate field we should force true/ignore |
| Cloth solver | `crates/ojbs-render/src/cloth.rs` | 5x8 Verlet grid, already free |
| Badge catalogue | `crates/ojbs-cosmetics/src/sprays.rs` | `BadgeCatalog` |
| Emotes/sprays/wheel | `crates/ojbs-cosmetics/src/{emotes,emote_playback,sprays,wheel}.rs` | no gate |

Missing locally: `available_plus_colors`, `plus_free_ids`, `has_all_flag` from `CosmeticService.LoginResponse`;
the 19-entry plus ladder; the six other rank ids. `rank_name` and `plus_color` are already modelled.

---

## 8. How the tiers are represented in the client

```
rank (backend) ──► rank.colorHex default ──► logoColor if user has not overridden
     │                                          │
     ├──────────────► rankName string ──────────┤
     │                                          ▼
Lunar+ tenure ──► available_plus_colors ──► plus_color ──► GuiProfile.lunarPlus{plusColor}
     │                                          │
     └──► has_all_flag / plus_free_ids ──► owned cosmetics/emotes/sprays/badges
                                                │
BadgeService ──► owned_badges + equipped_badge_id ──► Outfit.badge_id
                                                ▼
                       nametag / tab: logo(9px) + plus(9px) + badge(9px)
```

Lunar's `LunarPlusManager` (`Client.method54()`) is the client-side check: cloth-cloak-for-others and
favourite display require it, otherwise the `purchase_lunar_plus` popup appears (78 §8). The wiki/mod
patch ecosystem instead sets `hasAll` and never individual ids (92 §5).

---

## 9. Tier → feature → where our client would gate it

**Policy: we gate nothing Lunar gates for money.** The middle column is what Lunar does; the right column
is our decision and the code location where a gate would have lived.

| Tier / feature | Lunar gates? | Our location and decision |
|---|---|---|
| Cloth cloaks | Yes, Lunar+ only | `crates/ojbs-cosmetics/src/settings.rs::render_cloth_cloaks` + `crates/ojbs-render/src/cloth.rs` → **no gate**, default on, user can disable for FPS |
| Plus glyph colour | Yes, tenure ladder | `crates/ojbs-core/src/staff.rs::DisplayModel.plus_rgb` → **no gate**, all 19 colours in a picker |
| Exclusive Lunar+ cosmetics | Yes | `crates/ojbs-cosmetics/src/{catalog,wardrobe}.rs` → **no gate**, own all |
| Monthly emote/spray | Yes | `crates/ojbs-cosmetics/src/{emotes,sprays,wheel}.rs` → **no gate**, own all |
| Badges flagged `isLunarPlus` | Yes | `crates/ojbs-cosmetics/src/item_state.rs::is_free_lunar_plus`, `crates/ojbs-core/src/staff.rs` owned badge → force true / ignore flag |
| Favourite cosmetics | Yes (per 78) | `crates/ojbs-cosmetics/src/catalog.rs` favourites → **no gate** |
| Friends limit | Yes, 100 → unlimited | `crates/ojbs-accounts/src/lunar_net/social/state.rs::MAX_FRIENDS=512` → already above the paid cap, no gate |
| Group chats | Yes, 24 members | `conversation.rs` `participant_limit`; local cap `MAX_PARTICIPANTS_PER_CONVERSATION=512` → no gate |
| Profile share slots | Yes | no local profile-sharing surface → if built, no gate |
| Hosted world slots | Yes, boost | only `HostedWorld` location codecs exist; if hosting is built, no gate |
| Ad-free launcher | Yes | our launcher has no ads → free by construction |
| Store discount / coins | Yes | no store in our product → N/A |
| Rank display | No (identity) | `staff.rs` rank table → display every rank, no gate |
| Badge equip | No (ownership) | `staff.rs` `EquipBadgeRequest` + `sprays.rs` catalogue → no gate |
| Partner gold logo | No (identity) | `staff.rs::DisplayModel.name_rgb` → display, no gate |

If a compatibility field must be parsed (`has_all_flag`, `is_free_lunar_plus`), keep it but resolve to
"owned" unconditionally. Do not add a `LunarPlus` entitlement check anywhere.

---

## 10. Delta and gaps

| # | Gap | Evidence |
|---|---|---|
| 1 | `known_rank()` knows 2 of 7 observed rank ids | `crates/ojbs-core/src/staff.rs` vs §2 |
| 2 | No plus-colour ladder data (19 colours) | store page vs no constant in tree |
| 3 | `available_plus_colors`, `plus_free_ids`, `has_all_flag` not modelled | 93 proto vs grep of `crates/` |
| 4 | `is_free_lunar_plus` is a gate-shaped field | `crates/ojbs-cosmetics/src/item_state.rs:98` |
| 5 | Badge catalogue ships 42 vs live 46+ (id 357) | `badges.json` vs 92/102 |
| 6 | No partner/media rank evidence | all creator probes returned no appearance record |
| 7 | Coin amount per package not extracted | only `$10/$25/$50/$100` price points seen |
| 8 | Lunar+ included-cosmetic names not public | store page names categories only |

---

## 11. Ranked top-10 to take next

| # | Take | Where | Why | Effort |
|---:|---|---|---|---|
| 1 | Extend rank table to `OWNER #AA0000`, `ADMIN #FF5555`, `DEVELOPER #55FFFF`, `AGENT #AA00AA`, `SUPPORT #00AAAA`, `TESTER #FFFF55`, `NONE #FFFFFF` | `crates/ojbs-core/src/staff.rs` `known_rank()` | One table fixes nametag/tab/profile colours everywhere | S |
| 2 | Add the 19-entry plus-colour ladder as constants + lookup by months | `crates/ojbs-core/src/staff.rs` or new `plus_color.rs` | Needed for the Lunar+ picker replica; no gate | S |
| 3 | Model `available_plus_colors`, `plus_free_ids`, `has_all_flag` in cosmetic login | `crates/ojbs-accounts/src/lunar_net/social/account.rs` (or cosmetic codec) | Wire fidelity; then ignore for entitlement | M |
| 4 | Make `is_free_lunar_plus` always resolve owned | `crates/ojbs-cosmetics/src/item_state.rs:98` | Removes the last gate-shaped branch | S |
| 5 | Render the plus glyph for every player with a plus colour; no subscription check | `staff.rs::DisplayModel.nametag_elements` / tab elements | Visual parity, free | S |
| 6 | Refresh badge catalogue from the live install/CDN and keep id-merge rule | `crates/ojbs-cosmetics/src/sprays.rs` + `assets/lunar-metadata` | 42 → 46+, latest id 357 | S |
| 7 | Keep cloth cloak on by default and expose the existing setting for everyone | `crates/ojbs-cosmetics/src/settings.rs` | Lunar charges; we do not | S |
| 8 | Own-all default for cosmetics/emotes/sprays/badges in the wardrobe | `crates/ojbs-cosmetics/src/{wardrobe,catalog,emotes,sprays}.rs` | No store, no locked cells | M |
| 9 | Friend/group-chat caps stay at 512; add a config only if a server enforces smaller | `social/state.rs`, `conversation.rs` | Lunar+ lifts 100/24; we already exceed | S |
| 10 | If a profile-share or hosted-world surface is built, read the cap from the server response and never from a Plus flag | `crates/ojbs-launch` (not present yet) | Avoid importing Lunar's entitlement model | M |

---

## 12. No-data / negative results

- **Media/partner rank id and hex:** no-data. Official article documents a gold in-game logo; community
  guides say gold; no API record was reachable.
- **Lunar+ included cosmetic names:** no-data. The store lists categories, not ids.
- **Coin amount per USD package:** no-data in this pass (price points only; `$500` balance cap documented).
- **Exact rank priority/ordering:** backend-only, no-data.
- **`STAFF`, `ARTIST`, `MEDIA`, `PARTNER` rank ids:** not observed; Staff-section players return `SUPPORT`.
- **Plus icon count:** the current store table has 19 entries; an older article says 15. Treat 19 as current.
- **Trial:** `trialDays` is undefined; no trial in the payload.
- **Group-chat cap enforcement details:** only `participant_limit` on the wire; server-side values not public.

---

## 13. Sources

**[WEB]**

- `https://store.lunarclient.com/category/plus` — subscription terms, prices, perks, FAQ JSON-LD, plus-colour table, pricing product ids.
- `https://store.lunarclient.com/category/{pets,wings,coins,radio,jams,bundles,bodywear,companions,cloaks,suits,auras,headwear,emotes}` — categories and base prices.
- `https://store.lunarclient.com/partners/creators` (via `https://store.lunarclient.com/partners`) — 161 creator partners, product prices.
- `https://store.lunarclient.com/sitemap.xml` — 4,731 products / 24 collections / 212 partners (counted in 92).
- `https://lunarclient.com/news/is-lunar-worth-it-the-ultimate-breakdown` — perks, 10% discount, 15-icon claim, unlimited friends, ad-free, Lunar FM separate.
- `https://lunarclient.com/news/how-to-get-partner-on-lunar-client` — partner/media gold logo.
- `https://www.lunarclient.com/staff` — staff sections and UUIDs used for rank probes.
- `https://www.lunarclient.com/partners` and `https://lunarclient.com/partnerships` — partner programme.
- `https://www.lunarclient.com/legal/terms` — Lunar ID/subscription terms, one-time or recurring.
- `https://api.lunarclientprod.com/v1/user/{uuid}/appearance` — live rank/logo/plus/badge records.
- `https://api.lunarclientprod.com/openapi.json` and `https://lunarclient.dev/http-api` — schema (88).

**[LOCAL]**

- `java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json`
- `assets/lunar-metadata/reversal-2.22.35/{badges.json,cosmetics.json}`
- `crates/ojbs-core/src/{staff.rs,cosmetics.rs}`
- `crates/ojbs-accounts/src/lunar_net/social/{account.rs,state.rs,conversation.rs,friend.rs}`
- `crates/ojbs-cosmetics/src/{settings.rs,equip.rs,item_state.rs,sprays.rs}`
- `crates/ojbs-render/src/cloth.rs`
- Prior docs `01`, `54`, `78`, `86`, `88`, `92`, `93`, `102`.
