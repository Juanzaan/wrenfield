---
name: lunar-deobf
description: Reverse engineer Lunar Client's obfuscated 1.8.9 jar. Use when a task needs Lunar's own classes read (cosmetics renderer, HUD/mod framework, emotes, hooks) and names are random package noise. Orchestrates the sibling skills java-decompile, java-remap, java-string-deobf and minecraft-189-re.
---

# Lunar deobf (orchestrator)

Lunar's `lunar.jar` mixes vanilla Minecraft, OptiFine, libraries and Lunar's own code.
Lunar's own game code is **obfuscated into random package names** like
`com/moonsworth/lunar/client/zbyormkebtwscz/...`, so searching by package or class name
finds nothing. Search the **constant pool strings** instead.

Sibling skills (each has its own folder and scripts):

| Skill | Use it for |
|---|---|
| `java-decompile` | Turning class files into readable Java (Vineflower/CFR/Procyon, batch runs) |
| `java-remap` | Renaming classes/fields/methods with mappings (SRG, TSRG, Tiny, Enigma, Lorenz/Atlas, SpecialSource, Tiny Remapper) |
| `java-string-deobf` | Encrypted strings, control-flow obfuscation, transformer runs (Recaf, java-deobfuscator, Threadtear) |
| `minecraft-189-re` | 1.8.9-specific facts: obfuscated field map, MCP mappings, OptiFine, render classes |

## Public Lunar material (leads, not oracles)

- Practitioner writeups: `julie.moe/posts/2024-08-20-lunar-compat` (Lunar is
  ProGuard-obfuscated only, Minecraft classes are already Mojang-named, names
  re-randomise per build, versioned members like `renderNameTag$v1_20_5`);
  `jsthope.xyz/posts/xray/writeup` (1.8.9 `Block` is MCP-named and carries
  `handler$zgg000$lunar$xray...` mixin methods; JVMTI redefine/DefineClass recipe);
  `bikini.github.io/blog/2026-05-02-lunar-client` (launcher asar, GameIPC, WebOSR).
- `Solar-MC/SLAP`: 396 bridge `.mapping` files, a second Lunar name table (2021).
- `adoringlol/Lunar-tiles-lib`: mod-menu control types and HUD-editor integration.
- `ZOONGG/Sorel` (MIT): launcher profile DB, Weave/agent management, cosmetics ASM.
- `curxxed-mc/lunar-agent`: runtime remapper/mixin patcher; its `combined.csv` is
  plain MCP 1.8.9, not Lunar names.
- `Nilsen84/lcqt2` (ARR - ideas only): confirms the game classloader is a
  `URLClassLoader` subtype and the cosmetics RPC proxy shape.
- Codeberg `afterlike/Moonlight`, `earthsworth/lunar-api` (test oracle),
  `earthsworth/celestial`; GitLab `weave-mc/weave`.
- Registry map of where artifacts really live: `lunar-network` and `research/140`.

Treat every one as a lead: re-derive from the installed jar before shipping a claim.

## Inputs on this machine

`%USERPROFILE%\.lunarclient\offline\multiver\` holds the whole Lunar runtime, read-only:

| Jar | What it is |
|---|---|
| `lunar.jar` | the client itself (~70 MB) |
| `genesis-0.1.0-SNAPSHOT-all.jar` | Lunar's Genesis framework |
| `common-0.1.0-SNAPSHOT-all-nomappings.jar` | shared platform code, no mapping pass |
| `legacy-0.1.0-SNAPSHOT-all-nomappings.jar` | pre-Apollo/legacy bundle |
| `lunar-lang.jar` | `en_US.json` and the other language files |
| `lunar-platform-mappings-v1_8.jar` | 309 `.kin` rename tables (see `java-remap`) |
| `optifine-0.1.0-SNAPSHOT-all.jar` | Lunar's xdelta/OptiFine bridge |
| `OptiFine_v1_8.jar` | OptiFine HD U M6_pre2 installer bundle |

- `%USERPROFILE%\.lunarclient\textures\assets\lunar\`, `jit\assets\lunar-jit\`
- MCP 1.8.9: `research/mcp/1.8.9/joined.srg`, `research/mcp/mcp_stable-22-1.8.9/*.csv`
- JDK 21: `C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\{javap,javac,jar}.exe`
- Zulu 17 for running jars: `%USERPROFILE%\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe`

Everything extracted or downloaded goes to `%TEMP%`, never the repo.

### Installed class tree (the truth for names)

`%TEMP%\lunar-re` is the extracted installed `lunar.jar`. It is regenerable scratch, not an
archive: if it is missing, run the extract script (section 1). The 2026-12-19 install is build
`2.23.41-2651` (gitHash `76adddb`, from `lunarBuildData.txt`) with 19,465 classes; an earlier
read of the same line had 19,499. Class counts move per Lunar release - quote the build stamp,
never a remembered count. `lunarBuildData.txt` is launcher-written and can be absent; the jar
itself (70,770,282 B, sha256 `E855043D...A103E6A`) identifies the build (`research/148`).
Before a Lunar update replaces the jar, preserve the old one and diff instead of
regenerating the corpus in place - `research/148` is the acquisition and diff plan.
The Reversal tree below is older (2.22.35-2637): algorithms and constants transfer,
exact names do not. When a name disagrees, the installed jar wins.

### Full-corpus decompile (`research/123`)

`%TEMP%\lunar-full-src` is the whole installed jar decompiled: 19,465 classes -> 12,238 `.java`
files, 68,559,465 B (12,227 outer classes plus 11 inner classes Vineflower emitted standalone;
7,238 inners were folded into their outer file). It is Lunar-derived and huge - never put it in
the repo.

The recipe, reproducible from the jar:

- Extract the jar to `%TEMP%\lunar-re` (read-only install, fresh extract).
- Vineflower `%TEMP%\lunar-tools\vineflower.jar` on JDK 21, `-dgs=1`, `-Xmx2g` per worker.
- 39 batches of at most 500 classes in package-path order, 3 workers. Cut batches only between
  outer-class groups: `Foo.class` and `Foo$1.class` must land together or two batches write
  `Foo.java` and clobber each other.
- Stage with hard links under a short root (`%TEMP%\lb\bNNN\c`). The longest entry path is 198
  chars and MAX_PATH is 260, so a deep staging root breaks hard-link creation.
- 14 classes carry method-level decompile failures (13 third-party `<clinit>`s and one Lunar
  enum `$values`); each has a `javap -p -c` fallback under `%TEMP%\lunar-full-src\_javap\`.
  `Win1251BulgarianModel` is the only whole-class failure.

### Corpus naming (`srcmap`, `research/126`)

Lunar regenerates obfuscation names every build, so no shipped mapping set shares a class key
with the 2.23.41 corpus: the platform `.kin` payloads, the Lunar Mapping Project (MIT) and the
Reversal 2.22.35 export all overlap 0 class paths. Only this repo's own name research
(`research/lunar-map/*.md` plus the `%TEMP%\swarm\map-*` tables) is keyed to the current corpus.

```powershell
target\debug\ojbs-decomp.exe srcmap "$env:TEMP\lunar-full-src" `
    "$env:TEMP\naming-run\current-generation.tsrg" `
    --out "$env:TEMP\lunar-full-src-named" --report "$env:TEMP\naming-run\current-report.json"
```

- Merge policy: normalise the obf side to a full corpus path (exact, then unique suffix), strip
  `main/java/` or `reference/java/` from the named side, keep a class only when every row agrees
  on one target, and drop a target claimed by more than one obf class.
- Result: 1,451 of 12,238 files renamed (591 direct class renames plus 860 siblings moved by
  package propagation), 0 collisions, 0 ambiguous members, 30,530 identifier occurrences.
  Named tree: `%TEMP%\lunar-full-src-named`.
- Always dry-run a new mapping. The vanilla `.kin` renamed 0 classes but rewrote 15,923
  identifier occurrences (`min -> field_178387_b`, ...) because the corpus has no Minecraft
  classes. Zero class overlap is the signal to stop, not a reason to force it.
- `roles` reads the area maps under `research/lunar-map` (override `--maps`, add `--asar`
  for launcher class maps) and prints one JSON row per mapped class with area, role,
  confidence and evidence; duplicate claims merge and `--corpus <named tree>` lists the
  classes no map has named. Use it to choose a target area before grepping.

The second pass applies the transferred map plus member rows: `%TEMP%\lunar-full-src-named-v2`
(1,415 renamed files, 312 member rows, 0 collisions) and `-named-v3` after
`combined-v2.tsrg`. Index any named tree and search it without rescanning:

```powershell
target\debug\ojbs-decomp.exe index "$env:TEMP\lunar-full-src-named-v2" --out "$env:TEMP\lunar-index-v2.bin"
target\debug\ojbs-decomp.exe search --index "$env:TEMP\lunar-index-v2.bin" --class HudElementBase
```

The index is 12,238 classes / 13,365,643 bytes for v2; `search --index` also takes
`--class`, `--string`, `--member`, `--ref`, `--limit` and `--json`. Navigate the whole corpus with the
`corpus-navigator` skill.

### Readable Lunar source tree

`%TEMP%\swarm\web\Lunar-Client-Reversal` is a sparse, renamed Lunar 2.22.35-2637 tree:

| Path | Contents |
|---|---|
| `src/main/java` | 3,613 compiling renamed files |
| `src/reference/java` | 5,778 readable reference files (the better read for feature logic) |
| `libs/lunar-assets` | Lunar assets: `cosmetics.json`, emotes, molang, indexes |
| `tools/` | `mappings-snapshot/restructure/module-renames.tsv` (764 old -> new paths) |

The tree is older than the installed jar: algorithms and constants transfer, exact names do
not. Map it with `research/60-lunar-reversal-code-map.md`; harvested catalogue/profile data is
in `research/61-lunar-reversal-data-harvest.md`.

### Proto corpus

`research/data/lunar-protocol-protos/` - 180 harvested `.proto` files (176 extracted from
`lunar.jar` plus 4 hand-written) and `SOURCE.txt`. Parsed inventory (88 packages, 806
messages, 1,764 fields, 151 enums, 41 services, 153 RPCs) is in
`research/93-lunar-protocol-proto-inventory.md`; use it for Apollo and websocket work.

### Our own class tooling (`ojbs-decomp`)

Pure Rust; parses class files without a JVM. Run it as
`cargo run -p ojbs-decomp -- <command>`. The checked-in
`target\debug\ojbs-decomp.exe` can lag the source: a command missing from its usage text
means rebuild (`cargo build -p ojbs-decomp --offline`), not that the command does not exist.

| Command | Use |
|---|---|
| `list <jar> [--filter S]` / `stat <jar>` / `verify <jar>` | inventory, package counts, parse check |
| `dump <jar> <class> [--no-insns]` | disassemble one class |
| `json <jar> [--insns] -o FILE` / `gen <jar> --out DIR` | structured export |
| `types <descriptor>` | descriptor to Rust field/method types and the Java form |
| `graph --dir DIR [--focus CLASS] [--hops N] [--dot\|--svg]` / `graph --dir DIR [--query KIND] [--name NAME] [--max N] [--json]` | class dependency graph |
| `calls <jar\|dir> --query callers\|callees\|path\|hot\|unused [ARGS] [--json] [--limit N]` | member-level call graph: who calls a method, what it calls, shortest path between two methods, hottest callees, methods with no caller in the graph |
| `search <jar\|dir> [--string S]... [--class REGEX] [--member NAME] [--descriptor SUBSTR] [--method-body REGEX] [--limit N] [--json]` | find classes by string, class/member name, descriptor or method-body regex |
| `verify <jar\|dir> claims.json [--json] [--limit N]` | check a claims ledger (class/method/field/string/constant/extends/implements); non-zero exit on FAIL. Loads `.class` files only, so point it at the jar or `%TEMP%\lunar-re`, never a decompiled `.java` tree (`research/147`) |
| `index [<src-dir>] [--out FILE] [--rebuild]` | build a searchable corpus index; `search --index FILE` queries it |
| `mappings <mappings.kin> [--format tsrg\|tiny\|tiny1\|srg] [--out FILE]` | render a `.kin` mapping set |
| `remap <jar\|dir> <mappings.kin> --out <path> [--format tsrg\|tiny\|srg]` | remap a jar or tree |
| `srcmap <src-dir> <mappings> --out DIR [--report FILE] [--dry-run]` | apply class mappings to a decompiled source tree |
| `slap <SLAP-root> --out <mappings.tsrg> [--installed FILE]... [--current FILE]... [--report FILE] [--bridge-only]` | merge SLAP bridge mappings, precedence installed > current > SLAP (`research/145`) |
| `roles [--maps FILE\|DIR]... [--corpus DIR] [--asar PATH]... [--min-confidence high\|medium\|low] [-o FILE]` | one JSON of every mapped Lunar class: area, role, confidence, evidence; duplicates merged, `--corpus` adds the unmapped list; defaults to `research/lunar-map` |
| `export <jar> [--entry NAME] [--format ...] [--out FILE]` | mappings implied by a jar |
| `diff <a.jar\|dir> <b.jar\|dir> [--methods] [--only added\|removed\|changed] [--filter S] [--json]` | jar/tree diff |
| `decompile <class\|jar\|dir> --out DIR [--vineflower JAR] [--java PATH] [--keep-names] [--no-comments] [--max-classes N]` | drive Vineflower |

### Dossier index

The numbered run `research/46` onward is the Lunar RE corpus. Read first: `60` (tree map),
`61` (data harvest), `74` (patch rules), `77` (hot render sites), `93` (proto inventory),
`106` (bytecode tooling), `104` (internal-name glossary). `46` is the gap register; `49` verifies it.
Recent per-surface reads: `95-98` (chat geometry, menu render bridge, menu input, fix list),
`102` (staff ranks/badges), `108` (option widgets), `114` (cosmetic render categories),
`115-117` (HUD visual diff, real-HUD spike, HUD defaults table), `118` (1.8.9 networking
internals, including Lunar's REGISTER/Apollo flow), `122-136` (Rust port architecture, corpus
manifest, launcher UI, menu visual diff, corpus naming, module behaviour inventory, UI
reference gallery, HUD icon atlas, cross-build name transfer, WebOSR UI, WebOSR spike, WebOSR
payload providers, code architecture patterns, Rust-JVM interop), `145` (SLAP merge),
`146` (platform `.kin` sets are Minecraft-side), `147` (profile sharing and skins),
`148` (2.23.42 acquisition and diff strategy).

## 1. Extract

```powershell
& .opencode\skills\lunar-deobf\scripts\extract.ps1
# optional: -Jar <path> -Dest <dir>
```

## 2. Find classes by string constant

```powershell
& .opencode\skills\lunar-deobf\scripts\find-classes.ps1 -Needles 'cosmetics/models','\.gek\.json','attached_bone'
# or build a full strings index once, then grep it:
& .opencode\skills\lunar-deobf\scripts\strings-index.ps1
Select-String -Path "$env:TEMP\lunar-strings.txt" -Pattern 'attached_bone' | Select-Object -First 20
```

Needle table:

| Topic | Needles |
|---|---|
| Cosmetics render | `cosmetics/models`, `.gek.json`, `.geo.json`, `.anim.json`, `attached_bone`, `SHOULDER`, `lunar-jit`, `bridge$biped` |
| Cloak/wings | `Cloak`, `cloak`, `Wings`, `wings`, `cloth`, `anchor_y` |
| HUD/mods | `panelIndex`, `mods.json`, `profile_manager`, `hudOptions`, `ModuleOption`, `bottomCenter`, `getssrglmerver`, `fffhzjqphggrtu`, `kgbmejgwxxfzyq`, `ozjbauwgdiyvzb`, `povizmdrmipxwd`, `jaulzgjknckmal` |
| Emotes/sprays | `emotes/`, `models/actions`, `bobj`, `props.bobj`, `spray`, `badge`, `arm_bone` |
| Apollo | `lunar:apollo`, `apollo:json`, `lunarclient:pm` |
| Texture loading | `webp`, `imageio`, `textures/assets`, `lunar-jit` |
| OptiFine | `net/optifine`, `Config`, `FastRender` |
| Chat/menu | `chatTabUnreadBadge`, `visibilityOptions`, `nameHighlightingOptions`, `submitDynamic`, `MenuButtonWidget` |
| Staff/rank | `EnableStaffModsMessage`, `Staffxray`, `lunarPlus`, `logoColor`, `equippedBadge` |

**Four naming layers** (`research/104`): one feature appears as a lang id (`HYPIXEL_BEDWARS`),
an Apollo module id (`hypixel-bedwars`), a class/package (`ModHypixelBedwars`), and a game-data
key (`BEDWARS`). Search all four spellings before concluding a feature is absent. Historical
renames are the trap: Warlords serialises as `Battleground`, Cops and Crims as `MCGO`,
Mega Walls as `Walls3`, Blitz SG as `HungerGames`.

## 3. Read bytecode

```powershell
$javap = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\javap.exe"
& $javap -p -c -constants -cp "$env:TEMP\lunar-re" com.moonsworth.lunar.client.<obf>.<Name>
```

Numbers in bytecode are truth: `0.0625` = 1/16 model unit, `16.0` = Bedrock block
scale. Resolve names through `minecraft-189-re` and `research/mcp/1.8.9/joined.srg`.

### Cosmetic taxonomy (three enums decide everything)

From `research/114` - classify a cosmetic before hunting its renderer:

| Enum | Values | Meaning |
|---|---|---|
| `CosmeticType` (`renderAs`) | `HAT, CLOAK, BODYWEAR, WINGS, GECKOLIB` | selects the render route |
| `CosmeticCategoryType` | 27 nodes, 9 roots | UI category tree (`dragon_wings` maps to `WINGS`) |
| `CosmeticSlot` / `AttachedBone` | 6 slots / 7 bones | anchor: `HEAD, BODY, LEFT_ARM, RIGHT_ARM, LEFT_LEG, RIGHT_LEG`; bone names `head`, `low_body`, `left_arm`, ... |

Layer order per `RenderPlayer`: `COSMETICS`, `EMOTES`, `CAPES`, `COMPANIONS`, then vanilla layers.
`HOLOGRAMS` and `SELF_DUMMY` are preview-only. `attached_bone` comes from `.gek.json`.

Catalogue snapshots (`research/auto-intel-20261219-2213-cosmetics-emotes-waypoints-chat`):

- Current CDN `assets/lunar/cosmetics.json`: 5,494 entries, sha1 `ff9cfb73...`, 15 fields per
  entry (`id, name, resource, category, indexType, morph, morphDuration, geckolibCosmetic,
  special, animated, hideOnProfileExternal, colors, tags, releasedAt, scalable`); 3,372
  animated, 1,292 GeckoLib, 302 special, 34 scalable. The local
  `assets/lunar-metadata/reversal-2.22.35/cosmetics.json` has 5,582 and `research/84:49` quotes
  5,866 - three different snapshots, not a parser bug. Pin a count by sha1.
- `emotes.json`: 182 emotes, sparse ids 7..640, up to 10 optional fields; `meshes` is an object
  of 54 named meshes, not an array. `badges.json` has 42 entries and `sprays.json` 5; badge ids
  do not match file names - resolve by the `resource` field.

HUD defaults are tabulated in `research/117` with a machine-readable twin at
`research/data/lunar-hud-defaults.json` (112 elements, 1,213 option specs, three shipped
profiles). Do not hand-copy HUD defaults from memory - read the table.

Element bodies are mapped one by one in `crates/ojbs-core/src/hud_content/spec.rs`
(`SPECS`, commit `09e3426`): 20 modelled ids, each with the corpus class its format was
recovered from, its option fields and a recovery status. 16 are Recovered, 2 Partial -
`keystrokes` (`mcbprrhorsyjvs#qbktdjeawytlvh / wopwowcpwtdbjs`) and `teamview`
(`sbmhhurucwazbr#iwjenyegsuypqh#wdebywiiotfkba`) - and 2 Unreachable: `chat`
(`iuribgnvrjlohh`, the overlay body is not in the corpus slice) and `fov`
(`gxkoyhklezuosf#ugdhzfyyddozku`, a camera mod with no HUD text). An Unreachable
element's formatter returns `None`; do not re-hunt it looking for a made-up format.

### Module framework (`research/127`)

- 176 Reversal module entries plus 10 installed-only ones (186 rows). **No module class carries
  `@Mixin`** (0 of 176 bodies). A module rides Lunar event types published by the global mixin
  layer and reaches vanilla through `bridge$*` calls on its Minecraft bridge. Most common:
  `EventTick` 43, `EventRenderHudBase` 32, `EventSecond` 15, `EventClientTick` 12.
- Implementation class per module: event hook 72, HUD-only 64, pure utility 27, mixin patch 23.
- Catalog data: `research/data/lunar-reversal-modules.json` (176 modules / 1,484 options),
  `research/data/lunar-modules-options.json` (102 / 1,553),
  `research/data/lunar-hud-defaults.json`. Registry: `crates/ojbs-core/src/modules.rs`
  (`REGISTRY`); helper element ids: `OjbsHelper.hudElementIds`.
- 155 of the 176 Reversal ids appear as string literals in the 2.23.41 corpus, so the module
  surface survives the version bump; the class bodies are obfuscated.

### Architecture (`research/135`)

Full read: `research/135-lunar-code-architecture-patterns.md`; its corpus is
`%TEMP%\lunar-full-src-named-v2`. Invariants that keep a read honest:

- **Directory names are not package names.** `srcmap` moves siblings with a mapped package, so
  `client/config/` can hold files whose `package` line is obfuscated. Check the `package`
  declaration, never the folder.
- **Two stacks, not one.** Client features extend `Module` (`AbstractFeature`,
  `rryjgwqvmdohei`), Apollo plugins extend `ApolloModule`; there are two option systems
  (`config.option.ClientOption` vs `apollo.option.Option`) and two event buses
  (`bxsnzbdupcdlde.EventBus` vs `apollo.event.EventBus`). They are bridged by `ModSupport` /
  `ModsSettings` / `ModSettingApolloHandler`, not unified.
- **The spine is a typed trait registry** (`qbfqnlouylhzcp`): `TraitType` is an int id,
  `TraitRegistry` freezes declaration order into ids, `TraitMap` stores values per host. Int ids
  are per build - never encode one.
- **Module lifecycle** is an explicit enum `CONSTRUCTOR, INITIALIZED, OPTIONS_INITIALIZED,
  CHILDREN_INITIALIZED, LOADING_CONFIG, LOADED_CONFIG, COMPLETE`. `updateEnabled` resolves
  parent -> mod support -> restriction -> intercept -> own option, then attaches/detaches
  handlers and recurses into children.
- **Event dispatch is exact-class only** (a `RenderEvent` listener never sees a subclass),
  sorted priority descending (default 100), listener failures isolated, subscribe/unsubscribe
  during dispatch queued until after.
- **ManagerRegistry** is ServiceLoader-based: duplicate id or priority throws
  `IllegalStateException` naming both classes, then managers init in priority order.
- **The bridge is the floor**: `com.moonsworth.lunar.bridge` imports zero client classes,
  every Minecraft-facing method is `bridge$*`, and `Bridge5_12`'s number is an interface
  version, not a Minecraft version.
- **Stable strings are the contract**: module ids `FPS` / `TOTEM_COUNTER_HUD_CHILD`, option
  keys `avgInSeconds`, trait names `hud_renderer`. Keep them as data for config compatibility;
  never derive Rust type names from obfuscated classes.
- Scale: 12,238 corpus files (5,393 `com.moonsworth`, 2,855 `com.lunarclient`), 454 classes
  extend the module base, 263 the event base.

Port rule: copy the data model and lifecycle, replace statics with context, int ids with typed
slots, reflection with explicit registration. `ojbs-modules` (commit `4a0dbb6`) is the Rust home
of the typed event bus and module framework.

## 4. Decompile

```powershell
& .opencode\skills\java-decompile\scripts\decompile.ps1 -Input "$env:TEMP\lunar-hits" -Out "$env:TEMP\lunar-src"
```

## 5. Remap when you have mappings

```powershell
& .opencode\skills\java-remap\scripts\remap.ps1 -Jar "$env:TEMP\lunar.jar" -Mappings research\mcp\1.8.9\joined.srg -Out "$env:TEMP\lunar-srg.jar" -Format srg
```

See `java-remap` for Atlas+Merc Lorenz route and Tiny Remapper.

## House rules

- Read-only inputs: never modify the Lunar install or `lunar.jar`.
- Extracted classes, sources, mappings and tools live in `%TEMP%`, not the repo.
- Docs quote signatures, constants and behavior; never Lunar's code bodies.
- Tag findings `[LOCAL]` or `[INFERRED]`, cite class + method.
- When the Reversal tree and the installed jar disagree, the jar wins; record both.
- A negative finding is a result: "no HCF class in jar or Reversal (full scan)" beats silence.
- Claims that ship in a doc or a build go in a claims ledger and pass `ojbs-decomp verify`.
- Skip `accounts.json` and any token/secret files.
