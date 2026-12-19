# auto-intel 2026-12-19 18:16 - Lunar mappings, updates and public RE state

**Scope:** one focused intel/steal/RE pass over the Lunar mapping ecosystem and the current
Lunar version line. Public web/GitHub reads only. No binary, jar, installer or release asset
was downloaded or executed. The only downloaded artifact is the MIT-licensed mapping tarball
(text files), kept in scratch.
**Scratch:** `%TEMP%\swarm\auto\lmp\` (mapping tarball + extracted tree).
**Writes:** this file only. `crates/`, `java/`, `assets/` and existing `research/*.md` untouched.

Tags: **[WEB]** = read and verified from the URL/API response in this sweep. **[LOCAL]** = verified
on this machine or in this repo. **[INFERRED]** = deduction from the two.

**Coverage check (why this topic).** `research/auto-intel-*.md` already on disk:
`auto-intel-20261219-0004-renderer-hotpaths.md`, `auto-intel-20261218-2259-oss-189-clients.md`,
`auto-intel-20261218-2157-launcher-internals.md` **[LOCAL]**. Of the eight candidate topics,
Lunar updates/mappings/leaks is the least covered by those three and the newest files in the
shelf (118 networking, 117 HUD defaults, 113 Hypixel API) do not touch it. `docs/SWARM-STOP`
does not exist **[LOCAL]**.

---

## 0. TL;DR

1. **Version line moved since 88:** game **v2.23.42-2651** published **12/18/2026**; launcher
   **v3.8.9** published **12/17/2026**; Homebrew cask is on **3.8.9** with the arm64 dmg URL
   carrying hash path `6e18b5a4...` and sha256 `88936377...` **[WEB]**.
2. **Lunar-Mapping-Project/mappings main branch is a full per-class name tree, not just
   releases:** **3,978 `.mapping` files**, **5,835 CLASS**, **42,622 METHOD**, **14,955 FIELD**
   and **4,263 ARG** lines, tarball **863,742 bytes** **[WEB]**. Of the 3,978 files whose first
   CLASS line was classified, **3,933 are Lunar obfuscated classes**, 40 are the public
   `com/lunarclient/bukkitapi`, 5 are non-Lunar **[WEB]**.
3. **It is already 1.8.9-era Lunar coverage:** package counts under `com/moonsworth/lunar/` are
   `client=1211, v1_8_9=611, bridge=464, multibridge=332, v1_12_2=318, v1_7_10=280, ichor=101,
   meta=20, optifine=5, genesis=4, legacy=3, version=3` **[WEB]**. This is the broadest public
   name table for the exact 1.8.9 generation we target.
4. **Our repo can already consume the format after a conversion:** `crates/ojbs-decomp` parses and
   writes Tiny v1/v2, TSRG and SRG (`src/mappings.rs`) and has a Tiny v2 remap fixture
   (`src/remap.rs:1205`) **[LOCAL]**. There is **no `mappings/` directory and no `.kin` file in the
   tree** **[LOCAL]**. The missing piece is a `.mapping` -> `Mappings` reader, nothing else.
5. **No new deobfuscation release exists:** `Lunar-Mapping-Project/mappings` last push
   **2026-08-11** (`4b1258c`, discord text only); `ReverseEngineeringEnthusiasts/Lunar-Client-Reversal`
   still a single commit `06ad89a5` from **2026-09-16** **[WEB]**. No new leak dump was found.
6. **`LunarClient/ReplayModMixins` got a new push today** `8c84b016` (2026-12-19T11:16:25Z) on top of
   the MIT 1.8 source tree already noted in 88 **[WEB]**. Apollo pushes today are CI-only; latest
   code commit is still `6aea5f9a` (2026-12-02) **[WEB]**.
7. **`LunarClient/ServerMappings` is a large live data source for launcher tiles:** 7,649 blobs,
   **2,749 JSON** server entries and **4,727 PNG** logos/gifs, MIT, pushed 2026-12-19 **[WEB]**.
   Our launcher parity row `servers.tiles` is still `partial` **[LOCAL: 85:88]**.

---

## 1. Lunar version line (updates)

Sources: `https://www.lunarclient.com/changelog` (game + launcher panels), Homebrew cask API
`https://formulae.brew.sh/api/cask/lunar-client.json` **[WEB]**.

| Line | Version | Date | 1.8.9-relevant items in the panel |
|---|---|---|---|
| Game | **v2.23.42-2651** | 12/18/2026 | Overlay Mod: Cobweb Outline option, Hide Spawner Mobs option; SkyBlock Profit Tracker sack items; Shaders F1 terrain-white fix (1.21.1); Nick Hider username-in-menu fix; Waypoints chat add (1.21.9+); performance pass; cosmetics load crash; Rewind timeline zoom to ~10 h; ReplayMod Forge title-screen fix; 1.7/1.8/1.12 title-screen flash fix on joining singleplayer; text/block display flicker fix. |
| Launcher | **v3.8.9** | 12/17/2026 | Profile Sharing fixes; Search Enter fix; Store retry; Skin Changer Save Look by username; Downloads resume after dropped connection; startup performance; Speedrunning Wiki tab; Draftout logos/Lunar+ colours; profiles shared-mods storage option; dozens of keyboard/screen-reader fixes. |

Homebrew cask facts **[WEB]**: `version 3.8.9`, url
`https://launcher-releases.lunarclientprod.com/master/6e18b5a4f4ebbd4c7ecff572f1700cedce1f248bcb157adce5ec49be9e081a23/Lunar%20Client%20v3.8.9-ow-arm64.dmg`,
sha256 `88936377c63d00afe758f93915aec569a25a2a092c8c234ed1d81429938c64ef`.

88 recorded v2.23.41-2651 and launcher 3.8.8/3.8.9; the game line has since moved one patch to
**2.23.42-2651** **[WEB]**. Docs nav (`https://lunarclient.dev/`) still lists the same sections and
adds nothing structural beyond the 99 mod pages / 35 module pages counted in 88 **[WEB]**.

---

## 2. Lunar-Mapping-Project/mappings - exact state

Repo `https://github.com/Lunar-Mapping-Project/mappings` (MIT, 75 stars, 3 forks) **[WEB]**.
`pushed_at 2026-08-11T14:57:44Z`, `updated_at 2026-11-25T21:35:12Z`, branch `main` at
`4b1258c5fbe63fb818b364302e3d252ddbf42f5b` **[WEB]**.

### 2.1 Main-branch tree (counted from the tarball)

Source: `https://codeload.github.com/Lunar-Mapping-Project/mappings/tar.gz/refs/heads/main`
(863,742 bytes), extracted under scratch **[WEB]**.

| Metric | Value |
|---|---|
| `.mapping` files | **3,978** |
| `CLASS` lines | **5,835** |
| `METHOD` lines | **42,622** |
| `FIELD` lines | **14,955** |
| `ARG` lines | **4,263** |
| Other files | `README.md`, `docs/CONVENTIONS.md`, `LICENSE` |

File-name classification (first CLASS line of each file) **[WEB]**: **3,933 Lunar obfuscated**,
**40 `com/lunarclient/bukkitapi`**, **5 non-Lunar** (joptsimple + guava are counted separately in
the path totals, see below).

Path totals **[WEB]**: `com/moonsworth=3,355`, `com/google=549`, `com/lunarclient=40`,
`joptsimple=13`.

### 2.2 File format

From `https://raw.githubusercontent.com/Lunar-Mapping-Project/mappings/main/README.md`,
`.../docs/CONVENTIONS.md`, `.../com/moonsworth/lunar/bridge/IBridge.mapping` and
`.../com/lunarclient/bukkitapi/nethandler/client/LCPacketHologram.mapping` **[WEB]**:

```
CLASS  <obf/internal name> <named internal name>
	METHOD <obf name> <named name> <descriptor>
		ARG <slot> <name>
	FIELD  <obf name> <named name> <descriptor>
```

The obfuscated names are relocated under a synthetic `com/moonsworth/lunar/<OBF>/...` package
(e.g. `CLASS com/moonsworth/lunar/OCIROORRIRIOHIIIRRIORCIHI/RHOIOCRHOCHOOHHCOHIOIIRHI
com/moonsworth/lunar/bridge/IBridge`). `CONVENTIONS.md` asks for events to be suffixed `Event`
(`TickEvent`, not Lunar's `EventTick`) **[WEB]**. This is not Tiny; a line-oriented converter is
needed before `ojbs-decomp` can read it.

### 2.3 Releases (unchanged since 88)

`https://github.com/Lunar-Mapping-Project/mappings/releases` **[WEB]**:

| Tag | Asset | Size | Jar it maps |
|---|---|---|---|
| `genesis/2.22.25-2632` (published 2026-08-04) | `mappings.tiny` sha256 `75f19d61b90216065760075ed5af032bee37985b6e921f8fec24200975bc2df2` | 7,298,397 B | `genesis-0.1.0-SNAPSHOT-all.jar` `6c2f575f...` |
| `a397868` (2022/2023) | `mappings.tiny` | 1,609,402 B | `lunar.jar` `56b65a5e...` (1.8.9) |
| `93d4dd4/master` (2023) | `sacred-mappings.tiny` | 7,449,455 B | `lunar.jar` `9e877cb3...`, `v1_8` jar `2033a601...` + 6 more |

The sibling repo `Lunar-Mapping-Project/research` is an empty shell: 2 files (`LICENSE`,
`README.md`), last push 2023-04-08 **[WEB]**.

### 2.4 What it means for us

- 06 already measured **0 obfuscated Lunar class overlap** with our local 2.23.41 build, because
  Lunar regenerates names per build **[LOCAL: 06 §3.4/§4]**. The value is therefore a **semantic
  name table for a 1.8.9-era Lunar build** (bridge, HUD, cosmetics, menus), not a direct remap of
  the current jar.
- The named packages (`bridge`, `v1_8_9`, `client`, `ichor`, `meta`) line up with the subsystems
  in our gap register (render/UI/cosmetics/Apollo) **[INFERRED]**.

---

## 3. Lunar-Client-Reversal - exact state

`https://github.com/ReverseEngineeringEnthusiasts/Lunar-Client-Reversal` (GPL-3.0, 8 stars,
size 349,644 KB; `pushed_at 2026-09-16T20:56:24Z`, `updated_at 2026-12-14`) **[WEB]**.
Single commit `06ad89a568f162d1436981f002291d086fc001a8` "Initial commit", 0 releases **[WEB]**.

Tree at `HEAD` **[WEB]**: **17,069 blobs**, of which **10,954 `.java`**, **508 `.tsv`**,
**2,301 `.json`**, **676 `.webp`**, **1,063 `.png`**, **63 `.jar`**, **56 `.bobj`**, 230 `.tsv`
includes mapping tables. Snapshot is Lunar **2.22.35-2637** per 88/06 **[WEB]**. GPL: reference
for names and behaviour only.

No new commit, branch or release in this sweep, matching 88 **[WEB]**.

---

## 4. Other public sources touched this sweep

| Source | State | Use |
|---|---|---|
| `LunarClient/ReplayModMixins` | New commit `8c84b016` 2026-12-19T11:16:25Z "Update ReplayMod Mixin Sources", MIT, `v1_8/` = 46 files **[WEB]** | 1.8.9 injection points for replay camera, fullbright, GUI, recording controls |
| `LunarClient/Apollo` | Latest release still v1.3.0 (2026-10-14); today's pushes are CI-only, newest code commit `6aea5f9a` 2026-12-02 **[WEB]** | No new module delta since 88 |
| `LunarClient/ServerMappings` | MIT, pushed 2026-12-19; **7,649 blobs = 2,749 `.json` + 4,727 `.png` + 130 `.gif` + 14 `.jpg` + 10 `.mdx`** **[WEB]** | Launcher server tiles (85 `servers.tiles`) |
| `CrystallicDev/Artemis` | Forge 1.8.9 mod, 198 files, no license, 3 stars, pushed 2026-12-11 **[WEB]** | Registers Lunar/Apollo plugin channels from a non-Lunar client; 12 Apollo modules supported (Chat, Glow, TeamView, Waypoint, Marker, Colored Fire, Cooldown, Glint, Inventory, Limb, NameTag, Vignette) |
| `clock/minecraft-internal` | 81 files, no license **[WEB]** | **Excluded**: it is a cheat/internal client (ESP, backtrack). Not used. |
| `naczo5/aoko-client`, `0n4u/lunar-unlocker` | cheat/injectable clients **[WEB]** | **Excluded** under the legacy-client-only rule. |

`laiongabriel/lunar-agents` (28 files, ASM agents for Lunar 1.8.9, no license) is mostly cheat
modules (`fastplace`, `nohitdelay`) **[WEB]** - excluded for the same reason; its `javaagent`
entry shape is the only neutral part.

---

## 5. Comparison with our parity matrices and gap register

| Doc | Row relevant here | Our status | Delta from this sweep |
|---|---|---|---|
| 84 | Tooling (mappings, transformers, decompiler) | Partial: class graph, constant-pool transformer, MCP mappings, 8,457-line decompiler; **no `.kin`, no ASM-tree IR, no method-body writer** **[LOCAL: 84:57]** | LMP tree gives a large Lunar name table for free; only a format reader is missing in `ojbs-decomp` |
| 85 | `servers.tiles` | `partial` - ServerMappings consumed only as default saved entries **[LOCAL: 85:88]** | ServerMappings now measured: 2,749 server JSON + 4,727 logo PNG, MIT |
| 86 | GitHub org surface | 20 public repos named **[LOCAL: 86:265]** | Same 20 repos; Apollo and ReplayModMixins pushed today **[WEB]** |
| 46 | Tooling: CC0 Lunar name table | `none`, effort S, next action "copy `.mapping` files into `mappings/` table" **[LOCAL: 46:280]** | Confirmed the source is bigger than solstice: LMP main tree is MIT and active-tree 3,978 files |
| 81 | Module parity | No mapping/class-name row (only "option type mapping" wording) **[LOCAL]** | no-data for this topic |
| 82 | HUD editor parity | No mapping/class-name row **[LOCAL]** | no-data for this topic |

---

## 6. What to steal / implement next

1. **`.mapping` -> Tiny v2 converter in `ojbs-decomp`.** Read `CLASS/METHOD/FIELD/ARG`, emit the
   existing `Mappings` model, reuse `to_tiny_v2()` for round-trip tests. The mapping tree already
   names our gap areas (`bridge`, `v1_8_9`, `client`, `ichor`, `meta`) **[WEB]**.
2. **ServerMappings tile catalog for the launcher.** Import `servers.json`-style entries plus the
   PNG logos into the saved-server default list; the parity row is `servers.tiles` partial
   **[LOCAL: 85:88]**.
3. **ReplayModMixins `v1_8/` injection map.** MIT, official, 46 files; read
   `ReplayModMixinConfigPluginMixin_v1_8`, `ReplayModRecordingMixin_v1_8`,
   `FullBrightnessMixin_v1_8`, `VanillaGuiScreenMixin_v1_8` and the `mixins.ichor.replaymod.v1_8.json`
   list for exact 1.8.9 targets **[WEB]**.
4. **Apollo docs option-page diff.** Docs expose 99 mod pages and 35 module pages (88) **[WEB]**;
   new pages in the nav are TotemCounter, ViewAngles and LocatorBar. Diff against our registry
   (`81 §4` says all 1,484/1,553 options are mapped at the type level) **[LOCAL]**.
5. **LCR 2.22.35 tree as a naming oracle.** 10,954 `.java` and 508 `.tsv`; use it to resolve
   ambiguous Lunar names in the new mapping tree, never as copy-paste (GPL) **[WEB]**.

---

## 7. Ranked top-5 (effort tagged)

| # | Item | Why | Effort |
|---|---|---|---|
| 1 | `.mapping` reader -> `Mappings` -> Tiny v2 export in `crates/ojbs-decomp` | Unlocks 3,978 Lunar class names; the parser/writer already exists **[LOCAL]** | **S** [INFERRED] |
2 | ServerMappings importer for launcher tiles | Closes a measured partial (85 `servers.tiles`); data is MIT and current **[WEB]** | **M** [INFERRED] |
3 | ReplayModMixins `v1_8` injection map notes into `research/`/hooks | MIT official 1.8 targets; new push today **[WEB]** | **S** [INFERRED] |
4 | Apollo docs/registry diff (TotemCounter, ViewAngles, LocatorBar) | Keeps `81` option table honest against docs **[WEB]** | **S** [INFERRED] |
5 | LCR naming-oracle pass over `bridge`/`ichor` classes | Cross-checks LMP names; large tree, GPL reference only **[WEB]** | **M** [INFERRED] |

---

## 8. Negative findings / no-data

- No new public deobfuscation, mappings release or leak dump since 88; GitHub repo search for
  "lunar client minecraft" sorted by updated found no new legitimate reversal project, only
  cheat/injectable clients that this sweep excludes **[WEB]**.
- `Lunar-Mapping-Project/research` has no content beyond LICENSE/README **[WEB]**.
- No `.kin` file and no `mappings/` directory exist in this repo **[LOCAL]**.
- 81 and 82 contain no Lunar class-name/mapping rows, so no parity delta there **[LOCAL]**.
- Launcher 3.8.9 exact changelog body: the changelog panel now shows it (12/17), but individual
  entries are UI-level only; no new deep-link or protocol page was added **[WEB]**.

---

## 9. Scratch inventory

`%TEMP%\swarm\auto\lmp\`:
- `mappings-main.tar.gz` (863,742 bytes, MIT mapping tree)
- `mappings-main/` extracted tree (3,978 `.mapping`, `README.md`, `docs/CONVENTIONS.md`, `LICENSE`)

No binaries, jars, installers or releases were downloaded or executed in this sweep.

---

## 10. Summary (10 lines)

1. Chose Lunar updates/mappings/leaks; the three existing auto-intel files already cover renderer hot paths, OSS 1.8.9 clients and launcher internals.
2. Game line is now v2.23.42-2651 (12/18) and launcher v3.8.9 (12/17); Homebrew confirms 3.8.9 with sha256 88936377.
3. LMP mappings main branch holds 3,978 `.mapping` files: 5,835 classes, 42,622 methods, 14,955 fields, 4,263 args.
4. 3,933 of those files describe Lunar obfuscated classes, including 611 `v1_8_9` and 464 `bridge` entries.
5. Releases remain genesis/2.22.25-2632, 1.8.9-a397868 and 93d4dd4/master; last push 2026-08-11.
6. Lunar-Client-Reversal is unchanged: one commit, 17,069 blobs, 10,954 Java files, GPL-3.0.
7. ReplayModMixins got a new MIT push today; Apollo's newest code commit is still 2026-12-02.
8. ServerMappings is a current MIT tile source (2,749 JSON, 4,727 PNG) for our partial `servers.tiles` row.
9. Our `ojbs-decomp` already reads/writes Tiny v2, so the top steal is only a `.mapping` reader (effort S).
10. No new leaks or mappings releases exist; cheat/internal clients were excluded, and nothing was executed.
