# 148 - Lunar 2.23.42 acquisition and diff strategy

Compiled 2026-12-20.

| | |
|---|---|
| Baseline (installed) | game **2.23.41-2651**, `lunar.jar` sha256 `E855043D...A103E6A` |
| Latest published | game **2.23.42-2651** (2026-12-18) |
| Delta | one game patch: **Cobweb Outline**, **Hide Spawner Mobs** (Overlay Mod), plus bug fixes |
| Goal | preserve 2.23.41, obtain 2.23.42 through Lunar's own updater, diff it against our corpus |

Tag legend: **[LOCAL]** read from an artifact on this machine, **[WEB]** from a live
public source (the 2.23.42 changelog entries come from `research/144`, which fetched
`https://www.lunarclient.com/changelog` on 2026-12-20), **[INFERRED]** reasoned from
the two but not directly observed.

## 0. Statement

`udir` is our shorthand for Lunar's **user data directory**. It is not a name the
artifacts use: the launcher bundle has no `udir` token at all, and the 2.23.41 corpus's
only substring hit is inside a random obfuscated field name (`mpydmelgsudirq` in
`crelthawskbzlb`) **[LOCAL negative]**. The launcher refers to the root through a
minified variable (`hS`) and joins `offline\multiver` under it, and the game is handed
`-Dlunar.dataDir=<...>` (`research/43`). On Windows the directory is
`%USERPROFILE%\.lunarclient`.

Lunar distributes game updates through its own launcher: the launcher reads version
metadata from `api.lunarclientprod.com`, asks the launch endpoint for the artifact set
of the selected subversion, and downloads or differentially patches those artifacts into
`%USERPROFILE%\.lunarclient\offline\multiver` **[LOCAL]**. The 2.23.42 jar is therefore
obtainable through the installed launcher's normal update path - that is Lunar's intended
channel, not a circumvention. What is **not** yet proven is that the 1.8.9 artifact
currently resolves to 2.23.42: the last artifact sync on 2026-12-19 left `lunar.jar`
stamped 2.23.41-2651 even though the changelog lists 2.23.42 as published on 2026-12-18
**[LOCAL observation] + [WEB]**.

## 1. Baseline - what "our 2.23.41 corpus" is

### 1.1 Installed artifact

| Fact | Value | Evidence |
|---|---|---|
| Path | `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` | [LOCAL] |
| Size | 70,770,282 B | [LOCAL] |
| SHA-256 | `E855043DE60EE24FE4EFDF04BC412DDBFBAFF837B94E8351C60C3A4D4A103E6A` | [LOCAL] |
| mtime | 2026-12-19 00:49:39 | [LOCAL] |
| Class entries / all entries | **19,465** / 20,893 | [LOCAL] `research/123` |
| Build stamp | `lunarVersion=2.23.41-2651`, `gitHash=76adddb`, production | [LOCAL] `lunarBuildData.txt` |

`lunarBuildData.txt` in full (287 B): `gitBranch=master`, `gitHash=76adddb`,
`fullGitHash=76adddb84219b4173b378fe1fd1c8e15edda4ff0`, `production=true`,
`proguardUuid=f5586e80-d7a4-3657-ab68-bb3fbc85f7eb`, `lunarVersion=2.23.41-2651`,
`uiBranch=mc-multiver:master`, `uiGitHash=76adddb...` **[LOCAL]**.

Count caution: an earlier read of the same version line was 19,499 classes /
70,850,623 B (`research/52`), while the current file is 19,465 classes / 70,770,282 B
(`research/123`). Both were stamped 2.23.41. Quote the sha256 with any class count.

### 1.2 Apollo surface in the jar

| Fact | Value | Evidence |
|---|---|---|
| Nested Apollo jars | `apollo-api-1.3.0-{bukkit,bungee,dev,folia,minestom,velocity}.jar` | [LOCAL] `jar tf` |
| Apollo classes | `com/lunarclient/apollo/**` (2,855 source files in the decompile) | [LOCAL] `research/123` |
| Version classes | `com/lunarclient/apollo/version/ApolloVersion`, `ApolloVersionManager` | [LOCAL] |
| Platform implementer | **not in `lunar.jar`** - no class implements `ApolloPlatform`; only the interface and its callers | [LOCAL negative] |

The nested jar names are the exact Apollo version marker; `ApolloVersion` itself only
parses a string and compares major/minor/patch, and `getApolloVersion()` is supplied by
whatever platform implementation is on the launch classpath (genesis/legacy), not by
`lunar.jar` **[LOCAL, INFERRED role]**.

### 1.3 Mod catalogue and corpus trees

| Artifact | Value | Evidence |
|---|---|---|
| `research/data/lunar-modules-options.json` | **102 modules, 1,553 options** (998 boolean, 289 colour, 266 numeric) | [LOCAL] `research/57` |
| `overlay-mod` options | **64** | [LOCAL] |
| Decompiled corpus | `%TEMP%\lunar-full-src`: 12,238 `.java`, 68,559,465 B | [LOCAL] `research/123` |
| Class tree | `%TEMP%\lunar-re`: 19,465 classes | [LOCAL] |
| Named corpora | `%TEMP%\lunar-full-src-named{,-v2,-v3}` | [LOCAL] corpus-navigator skill |
| Search indexes | `%TEMP%\lunar-index-v2.bin` 13,365,643 B; `-v3` 13,380,313 B | [LOCAL] |
| Mapping transfer | `%TEMP%\swarm\transfer\lunar-2.23.41.kin`, 806 class entries, 126,357 B | [LOCAL] `research/130` |

### 1.4 What 2.23.42 adds

Per the official changelog **[WEB, via `research/144`]**: Overlay Mod **Cobweb Outline**
and **Hide Spawner Mobs**, plus 17 bug-fix/performance entries. Neither option exists in
the 2.23.41 artifacts - no `cobweb` or `spawner` string in the lang, the catalogue, the
Apollo sources or a byte scan of the class tree **[LOCAL]** (`research/144` §5). Candidate
ids `cobweb-outline` / `hide-spawner-mobs` are **[INFERRED]** from the kebab-case
convention and must not ship as fact.

## 2. Where Lunar distributes game updates

The pipeline, all **[LOCAL]** from the installed launcher 3.8.9 bundle unless noted:

1. **Version metadata (HTTP).** The launcher calls
   `GET https://api.lunarclientprod.com/launcher/metadata/versions/lunar?branch=<game-branch, default master>`
   (`$T()/metadata/versions/lunar` in `dist-electron/electron/main.js`). It is cached at
   `%USERPROFILE%\.lunarclient\launcher-cache\metadata\lunar-versions.json`
   (58,727 B, refreshed 2026-12-20 19:11). Shape: wrapper
   `{format, launcherVersion, apiBase, scope, data}`; `data` carries
   `{versions, subversionAssets, branchReset, lunarMetadataBranch, launchResolution,
   recommendedLibraries}`. For Minecraft `1.8` there is one subversion, `1.8.9`, with
   module `lunar` ("Lunar + OptiFine") and a Mojang asset index URL. **No game build
   number appears anywhere in this metadata** - it describes Minecraft versions and
   modules, not `2.23.4x`.
2. **Launch request.** On play the launcher posts to
   `https://api.lunarclientprod.com/launcher/launch` with
   `{hwid, hwid_private, os, arch, launcher_version, version:"1.8.9", branch:"master",
   launch_type:"OFFLINE", installation_id, os_release, module:"lunar"}` and
   `User-Agent: LunarClient/<version>` (`research/66`, `141`, `142`). The response's
   `launchTypeData.artifacts[]` entries carry `name`, `url`, `sha1` and a
   `differential.url` containing the literal `PREVIOUS_HASH` placeholder.
3. **Artifact install (udir).** The launcher joins the artifact directory to
   `hS\offline\multiver` (`hS` = `%USERPROFILE%\.lunarclient`). It hashes the existing
   file; on a mismatch it substitutes the previous hash into the differential URL and
   downloads a patch, otherwise the full file. Log evidence: `[Launch] [Artifacts]
   Starting download of 8 files...` followed by `Attempting differential download for
   C:\Users\jpzan\.lunarclient\offline\multiver\lunar.jar` / `... finished successfully`
   on 2026-12-17 and 2026-12-18 (`logs\launcher\main.log`) **[LOCAL]**. The count is
   consistent with the 8 Lunar jars listed in `research/123` §1 **[INFERRED]** - the log
   does not name all 8.
4. **The udir layout.** `%USERPROFILE%\.lunarclient\` holds `offline\multiver` (game
   artifacts + natives), `launcher-cache\metadata`, `settings\game` (module JSONs,
   `accounts.json`, `features.json`, `version`=44), `profiles\<slug>`, `db\profiles.db`,
   `jit`, `textures`, `ui`, `logs` **[LOCAL]**.
5. **Launcher self-update** is a separate channel:
   `launcher-releases.lunarclientprod.com/master/<sha256>` via electron-updater - it
   updates the Electron launcher, never the game jar **[LOCAL]**.
6. **Other CDNs** (`launcherimages`, `skinviewer`, `textures`, `translations`,
   `jre-cache` fallback) serve assets/JRE, not the game jar. The artifact URL host itself
   is delivered inside the launch response and is **not** recorded in the bundle, the
   metadata cache or the logs **[LOCAL negative]**.

## 3. Can 2.23.42 be obtained legally through the installed launcher?

**Yes - the official launcher is the intended acquisition path.** It is Lunar's own
updater fetching Lunar's own artifact for a Lunar profile; nothing is bypassed. The
[INFERRED] legal reading is that this fits Lunar's terms for running its client, while
redistribution does not: keep the jar local (repo policy is local-only, see
`ASSETS-LOCAL-ONLY.md`), never commit it, and keep derived trees in `%TEMP%`. Not legal
advice.

Procedure, in order:

1. **Preserve 2.23.41 first.** The updater is latest-only **[INFERRED]** - the metadata
   carries no game build selector; once `lunar.jar` is replaced,
   the official channel no longer serves 2.23.41. Copy
   `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` to
   `%TEMP%\lunar-tools\2.23.41\lunar.jar` and record its SHA-256. The `%TEMP%` corpora
   (`lunar-re`, `lunar-full-src`, named trees, indexes) already hold 2.23.41-derived
   data, but the jar is the root artifact and must not be lost.
2. **Launch Lunar 1.8.9 once** from the installed launcher (3.8.9.21618) with the
   Lunar + OptiFine module. The launch stage performs the artifact check and patch.
   A `repair` launch flag exists in the code path and re-downloads when the differential
   patch fails **[LOCAL code, INFERRED effect]**.
3. **Verify what actually arrived** - not what the changelog says. Read
   `lunarBuildData.txt` and the SHA-256 out of the updated jar (commands in §5.1). If it
   still says `2.23.41-2651`, the 1.8.9 artifact has not moved and there is nothing to
   diff yet.
4. Copy the new jar aside (`%TEMP%\lunar-tools\2.23.42\lunar.jar`) before the next
   launch overwrites it.

Why step 3 matters: on 2026-12-19 00:49 the launcher ran a successful differential
download for `lunar.jar` **[LOCAL log]**, yet the resulting file is stamped 2.23.41-2651
and is 19,465 classes. "Download finished successfully" means the hash matched the
launch descriptor; it does not prove a version bump. The changelog date and the 1.8.9
artifact version are independent facts until measured.

## 4. What files would change

In udir, after a successful update to a new game build:

| Path | Change | Confidence |
|---|---|---|
| `offline\multiver\lunar.jar` | the game jar itself - classes, nested `apollo-api-*.jar` entries, `assets/lunar/**`, `lunarBuildData.txt` | certain if the build moves [LOCAL] |
| `offline\multiver\` other 7 jars | `genesis-...-all.jar`, `legacy-...-nomappings.jar`, `lunar-lang.jar`, `lunar-platform-mappings-v1_8.jar`, `OptiFine_v1_8.jar`, `optifine-...-all.jar`, `common-...-nomappings.jar`; the launcher checks all 8 every launch, so any may differ | conditional - unknown until the check [INFERRED] |
| `offline\multiver\natives\<sha1-16>\` | natives directory can change if native artifact hashes change | [INFERRED] |
| `launcher-cache\metadata\lunar-versions.json` et al. | metadata refresh (already happening daily) | [LOCAL] |
| `settings\game\Default\mods\OVERLAY_MOD.json` | may gain the two option keys; currently `{"version":44,"coreVersion":4,"enabled":true,"options":{"clearGlass":true,"coloredString":true},"panelIndex":83}` | [INFERRED] |
| `settings\game\version` | settings schema counter (currently `44`) may bump | [INFERRED] |
| `settings\game\features.json`, `global_options.json`, `profiles\<slug>\mods\*` | new option defaults / per-profile settings | [INFERRED] |
| `db\profiles.db`, `logs\launcher\main.log`, `jit`, `textures`, `ui` | play-session row, logs, asset caches | [LOCAL path, INFERRED change] |

Downstream in the repo (not this ticket): `research/data/lunar-modules-options.json`
(102/1,553 baseline), `research/lunar-map/*` and corpus docs, the helper's Lunar lang
copy (`java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json`, 398 features / 4,243
settings strings), and any hard-coded module/option counts in
`crates/ojbs-core/src/module_options.rs` comments.

## 5. How to diff 2.23.42 against the 2.23.41 corpus

### 5.1 Preserve, stamp, and inventory

```powershell
$jar = "$env:USERPROFILE\.lunarclient\offline\multiver\lunar.jar"
$jdk = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin"
$ojbs = "target\debug\ojbs-decomp.exe"   # cargo build -p ojbs-decomp --offline

# before updating: preserve the baseline
$keep = "$env:TEMP\lunar-tools\2.23.41"; New-Item -ItemType Directory -Force $keep | Out-Null
Copy-Item $jar "$keep\lunar.jar"; Get-FileHash "$keep\lunar.jar" -Algorithm SHA256

# after updating: stamp the new file (never overwrite $keep)
Get-FileHash $jar -Algorithm SHA256
foreach ($pair in @(@("$keep\lunar.jar", "$env:TEMP\lunar-stamp\old"),
                     @($jar,              "$env:TEMP\lunar-stamp\new"))) {
  New-Item -ItemType Directory -Force $pair[1] | Out-Null
  Push-Location $pair[1]; & "$jdk\jar.exe" xf $pair[0] lunarBuildData.txt; Pop-Location
}
Get-Content "$env:TEMP\lunar-stamp\new\lunarBuildData.txt"

# class / entry counts, both builds
foreach ($f in @("$keep\lunar.jar", $jar)) {
  $names = & "$jdk\jar.exe" tf $f
  "{0}: {1} classes, {2} entries" -f $f,
    ($names | Where-Object { $_ -match '\.class$' }).Count, $names.Count
}

# package inventory through the repo tool
& $ojbs stat "$keep\lunar.jar"
& $ojbs stat $jar
```

Compared on 2.23.41: 19,465 classes, 20,893 entries, 70,770,282 B. Expect the counts to
move by an unknown amount; record the exact sha256 with every number.

### 5.2 Build stamp and Apollo version

```powershell
# build stamp side by side (both extracted in 5.1)
Compare-Object (Get-Content "$env:TEMP\lunar-stamp\old\lunarBuildData.txt") `
               (Get-Content "$env:TEMP\lunar-stamp\new\lunarBuildData.txt")

# Apollo: nested jars are the version marker
& "$jdk\jar.exe" tf $jar | Select-String 'apollo-api-.*\.jar$'
& "$jdk\jar.exe" tf $jar | Select-String '^com/lunarclient/apollo/version/'
```

Baseline nested set: `apollo-api-1.3.0-{bukkit,bungee,dev,folia,minestom,velocity}.jar`
**[LOCAL]**. A version change shows up as new entry names; a rebuild at the same version
shows up as changed class contents with the same names. The runtime `/apollo` command
prints the platform version (`ApolloCommand` -> `getApolloVersion()`), so a live session
gives a second, independent read **[INFERRED]**.

### 5.2b Mod catalogue diff

The Apollo mod classes keep readable names (`com.lunarclient.apollo.mods.impl.Mod*`),
unlike the obfuscated client packages, so this is a direct, meaningful diff:

```powershell
$scratch = "$env:TEMP\lunar-22342"; New-Item -ItemType Directory -Force $scratch | Out-Null
Push-Location $scratch; & "$jdk\jar.exe" xf $jar com/lunarclient/apollo/mods/impl; Pop-Location
& $ojbs decompile "$scratch\com\lunarclient\apollo\mods\impl" --out "$env:TEMP\modules-22342"

# first pass for the two announced options
Get-ChildItem "$env:TEMP\modules-22342" -Filter *.java |
  Select-String -Pattern 'cobweb|spawner' -SimpleMatch
```

Then re-run the option-field parser from `research/57` §Method (`node(...)`, `type(...)`,
`defaultValue(...)`, `min(...)`, `max(...)`, `comment(...)` over each `SimpleOption` /
`NumberOption` field) and diff the JSON:

- module ids added / removed (baseline 102),
- option names per module (baseline 1,553; `overlay-mod` 64),
- type / default / min / max changes for options present in both,
- new `deprecated` or default-less options.

`research/apollo/mod-options-full.json` is the public Apollo-side catalogue and a second
opinion for names, but it is not the installed build - the jar wins.

### 5.3 Client diff - do not diff raw obfuscated names

Lunar re-randomises class names every build: research/126 measured **zero shared class
keys** between shipped mapping sets and the 2.23.41 corpus. A naive
`ojbs-decomp diff old.jar new.jar` therefore reports nearly the whole tree as
added/removed/changed, which is noise. Use three layers instead:

1. **Stable-name surface.** Apollo (`com/lunarclient/**`), generated protos and
   resources (`assets/lunar/**`, `META-INF/**`) keep stable names. Diff those directly:

   ```powershell
   & $ojbs diff "$keep\lunar.jar" $jar --filter "com/lunarclient/" --json
   & $ojbs diff "$keep\lunar.jar" $jar --filter "assets/lunar/" --only changed
   ```

2. **Structural transfer for the obfuscated tree.** Regenerate a `.kin` by structural
   matching (the 2.23.41 set is `%TEMP%\swarm\transfer\lunar-2.23.41.kin`, 806 class
   entries) or merge SLAP bridge rows, rename the new corpus with `srcmap`, and compare
   the named trees by role. This is the only layer that can say "the HUD element that
   was `xyz` is now `abc`". It is a separate, long-running job - day one gets the
   stable surface and the mod catalogue, not a full name transfer.
3. **Anchor scan.** Strings that survive obfuscation (plugin channels, URLs, lang keys,
   option ids), resource paths, and proto message names. `ojbs-decomp search` does this
   without a mapping:

   ```powershell
   & $ojbs search $jar --string "cobweb" --string "spawner"
   & $ojbs search $jar --class "Overlay" --limit 40
   ```

### 5.4 Index the new corpus

```powershell
# decompile the whole 2.23.42 jar only after the cheap passes above
& $ojbs decompile $jar --out "$env:TEMP\lunar-22342-src" --max-classes 20000
& $ojbs index "$env:TEMP\lunar-22342-src" --out "$env:TEMP\lunar-index-22342.bin" --rebuild
& $ojbs search --index "$env:TEMP\lunar-index-22342.bin" --class "Overlay" --string "Cobweb"
```

Keep every 2.23.42 output in a new `%TEMP%` directory. Overwriting `lunar-re`,
`lunar-full-src` or the named trees would destroy the 2.23.41 corpus the repo's docs are
pinned to.

## 6. What we cannot know until we have it

- **Whether the 1.8.9 artifact even resolves to 2.23.42 right now.** The changelog says
  published 2026-12-18 [WEB]; the 2026-12-19 sync still produced a 2.23.41-stamped jar
  [LOCAL]. Could be staged rollout, a branch difference, or a rebuild under the same
  version string - unmeasured.
- **The exact class/entry/byte delta** and which packages grew or shrank.
- **Which of the 8 multiver artifacts changed** on the next launch.
- **The option ids, types, defaults and min/max for Cobweb Outline and Hide Spawner
  Mobs.** `cobweb-outline` / `hide-spawner-mobs` are guesses [INFERRED] and stay out of
  shipped data until a 2.23.42 artifact confirms them.
- **Whether the Apollo nested jars moved** (1.3.0 stays, or a new 1.3.x/dev build ships).
- **How much of the 2.23.41 `.kin` transfer still applies**, and how many class keys
  survive (by design, likely zero on raw keys; structural pairs are the real metric).
- **Whether the lang file gained feature/settings strings** beyond the two options
  (baseline 398 features / 4,243 settings).
- **Whether the other 17 changelog entries changed any 1.8.9 HUD/renderer behaviour**
  that we would want to port (the changelog is version-spanning [WEB]).
- **Whether 2.23.41 remains retrievable anywhere official after the update** - the
  updater is latest-only, so assume no.
- **Whether prior builds can be selected at all** (branch / canary preference); there is
  no patch-pinning UI in the metadata we read [LOCAL negative].

## 7. Recommended sequence

1. Preserve 2.23.41 (`%TEMP%\lunar-tools\2.23.41\lunar.jar` + SHA-256) and leave the
   existing `%TEMP%` corpora untouched.
2. Launch 1.8.9 once through the official launcher; let the artifact stage run.
3. Re-stamp the jar. If it is still 2.23.41-2651, stop: the artifact has not moved and
   nothing is gained by further diffing.
4. If it moved, copy it to `%TEMP%\lunar-tools\2.23.42\`, then run §5.1-§5.2b.
5. Only for the stable surface and the Apollo catalogue; schedule the `.kin` transfer as
   its own job.
6. Regenerate `research/data/lunar-modules-options.json` and update the corpus manifest
   docs once the artifact is verified - not before.

## 8. Sources

| Source | Tag | What it gave |
|---|---|---|
| `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` + `lunarBuildData.txt` | [LOCAL] | baseline size, hash, class count, build stamp, nested Apollo jars |
| `%USERPROFILE%\.lunarclient\logs\launcher\main.log` | [LOCAL] | 8-artifact check, differential download of `lunar.jar` |
| `%USERPROFILE%\.lunarclient\launcher-cache\metadata\lunar-versions.json` | [LOCAL] | metadata wrapper, versions/subversionAssets shape, no game build number |
| `app.asar` 3.8.9-ow extraction (`dist-electron/electron/main.js`) | [LOCAL] | `/launcher/metadata/versions/lunar`, `/launcher/launch`, `hS\offline\multiver`, differential URL, updater feed |
| `research/123-lunar-corpus-manifest.md` | [LOCAL] | jar table, decompile counts, install layout |
| `research/126-corpus-naming-run.md` | [LOCAL] | zero shared class keys across builds; mapping-transfer reality |
| `research/144-intel-lunar-latest-changes.md` | [WEB]/[LOCAL] | 2.23.42 changelog entries, Apollo unchanged, option-presence table |
| `research/57-lunar-module-catalog-diff.md` | [LOCAL] | 102 modules / 1,553 options, extraction method |
| `research/43-lunar-launcher-internals-re.md` | [LOCAL] | install tree, `-Dlunar.dataDir`, artifact directory, metadata cache |
| `research/09-intel-sweep.md` | [LOCAL]/[LIVE] | live metadata shape, local install inventory, Apollo 1.3.0 |
| `research/141-other-code-hosts.md`, `research/142-moonlight-lunar-api-delta.md` | [WEB]/[LOCAL] | `/launcher/launch` body and range-read of `lunarBuildData.txt` |
| `https://www.lunarclient.com/changelog` (read by `research/144`, 2026-12-20) | [WEB] | 2.23.42 published 2026-12-18 and its entries |
