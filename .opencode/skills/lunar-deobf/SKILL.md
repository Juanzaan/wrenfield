---
name: lunar-deobf
description: Reverse engineer Lunar Client's obfuscated 1.8.9 jar. Use when a task needs Lunar's own classes read (cosmetics renderer, HUD/mod framework, emotes, hooks) and names are random package noise. Covers extracting the jar, finding classes by string constants, javap/decompile, remapping with open mappings (Lorenz/Atlas/Mercury/solstice/SpecialSource/TinyRemapper), and string deobfuscation (Recaf, Java Deobfuscator, Threadtear).
---

# Lunar deobf pipeline

Lunar's `lunar.jar` mixes vanilla Minecraft, OptiFine, libraries and Lunar's own code.
Lunar's own game code is **obfuscated into random package names** like
`com/moonsworth/lunar/client/zbyormkebtwscz/...`, so searching by package or class name
finds nothing. Search the **constant pool strings** instead.

Read-only sources on this machine:

- `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (≈70 MB, 20k+ entries)
- `%USERPROFILE%\.lunarclient\textures\assets\lunar\`, `jit\assets\lunar-jit\`
- MCP 1.8.9 mappings: `research/mcp/1.8.9/{joined.srg, ...}` and `research/mcp/mcp_stable-22-1.8.9/{fields,methods,params}.csv`
- JDK 21 tools: `C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\{javap,javac,jar}.exe`
- Zulu 17 to run jars: `%USERPROFILE%\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe`

## 0. Toolset (what each is for)

| Tool | License | Use |
|---|---|---|
| [Vineflower](https://github.com/Vineflower/vineflower) | Apache-2.0 | Best Java decompiler for obfuscated bytecode. Maven `org/vineflower/vineflower`. Flags: `-dgs=1` (generic signatures), `-jrt=1`, `-dbf=1` only exists in forks. |
| [CFR](https://www.benf.org/other/cfr/) | MIT | Fallback decompiler, handles weird bytecode. |
| [Procyon](https://github.com/mstrobel/procyon) | Apache-2.0 | Second fallback. |
| [Recaf](https://github.com/Col-E/Recaf) | MIT | GUI workspace: browse, edit, apply mappings, run transformers (string/number encryption, control-flow), search all classes by string/instruction. Best for spot checks. |
| [java-deobfuscator](https://github.com/java-deobfuscator/deobfuscator) | Apache-2.0 | CLI transformer framework: Stringer, Zelix, Allatori, DashO, StringFog, Skidfuscator, reflection removers. Has a detect mode. |
| [Threadtear](https://github.com/loerting/threadtear) | GPL-3.0 | GUI/CLI multi-purpose deobfuscation (string encryption, anti-debug, ZKM/SB/Paramorphism). |
| [Enigma](https://github.com/FabricMC/Enigma) | Apache-2.0 | Mapping file editor/browser (Tiny/Enigma format), good for building our own mapping set. |
| [SpecialSource](https://github.com/md-5/SpecialSource) | MIT | Classic Minecraft jar remapper, reads SRG/TSRG/CSV. |
| [Tiny Remapper](https://github.com/FabricMC/tiny-remapper) | LGPL-2.1 | Fast CLI/API remapper for Tiny mappings. |
| [Lorenz](https://github.com/LunarClient/Lorenz) | MIT | Lunar's mapping model. |
| [Atlas](https://github.com/LunarClient/Atlas) | MIT | Lunar's binary transformation framework; `JarEntryRemappingTransformer` + `LorenzRemapper`. |
| [Mercury](https://github.com/LunarClient/Mercury) | EPL-2.0 | Lunar's source-level remapper (JDT-based). Build-time tool only. |
| [solstice](https://github.com/uranometrical/solstice) | CC0-1.0 | Community Lunar mappings (2022). |
| [LunarRemapper](https://github.com/uranometrical/LunarRemapper) | check repo | Mixin re-mapper for Lunar. |
| [DecompilerMC](https://github.com/hube12/DecompilerMC) | MIT | Mojang proguard mappings → TSRG → SpecialSource → decompile recipe. |
| [MinecraftSourcesGenerator](https://github.com/Bram1903/MinecraftSourcesGenerator) | MIT | Full named source-tree generator for any MC release. |
| [jddlab](https://github.com/Stanislav-Povolotsky/jddlab) | MIT | Dockerized deobf toolset + its own `java-deobfuscation` skill to crib technique lists from. |

Safety: only decompile/analyse. Never run an untrusted jar's `main` or let a tool
initialize its classes outside a throwaway VM. Recaf/Enigma only read bytes, but any
"run"/"invoke" feature can execute obfuscated code - don't.

## 1. Extract once

```powershell
$dest = "$env:TEMP\lunar-re"
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory -Force $dest | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead("$env:USERPROFILE\.lunarclient\offline\multiver\lunar.jar")
foreach ($e in $zip.Entries) {
  if ($e.FullName -like '*.class') {
    $target = Join-Path $dest $e.FullName
    New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
    [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $target, $true)
  }
}
$zip.Dispose()
```

Keep the extracted tree and tools in `%TEMP%`, never in the repo.

## 2. Find classes by constant-pool string

```powershell
Get-ChildItem $dest -Recurse -Filter *.class |
  Select-String -Pattern 'cosmetics/models','\.gek\.json','attached_bone' -List -Encoding Default |
  Select-Object -ExpandProperty Path -Unique
```

Useful needles by topic:

| Topic | Needles |
|---|---|
| Cosmetics render | `cosmetics/models`, `.gek.json`, `.geo.json`, `.anim.json`, `attached_bone`, `SHOULDER`, `lunar-jit`, `bridge$biped` |
| Cloak/wings | `Cloak`, `cloak`, `Wings`, `wings`, `cloth`, `anchor_y` |
| HUD/mods | `panelIndex`, `mods.json`, `profile_manager`, `hudOptions`, `ModuleOption`, `bottomCenter` |
| Emotes/sprays | `emotes/`, `models/actions`, `bobj`, `props.bobj`, `spray`, `badge`, `arm_bone` |
| Apollo | `lunar:apollo`, `apollo:json`, `lunarclient:pm` |
| Texture loading | `webp`, `imageio`, `textures/assets`, `lunar-jit` |
| OptiFine | `net/optifine`, `Config`, `FastRender` |

For a broader sweep, rip all printable strings from the class files once and grep that
index instead of the binaries each time:

```powershell
$index = "$env:TEMP\lunar-strings.txt"
Get-ChildItem $dest -Recurse -Filter *.class | ForEach-Object {
  $rel = $_.FullName.Substring($dest.Length + 1)
  $bin = [IO.File]::ReadAllBytes($_.FullName)
  $txt = ([Text.Encoding]::Latin1.GetString($bin)) -replace '[^\x20-\x7E]+', "`n"
  foreach ($line in ($txt -split "`n")) { if ($line.Length -ge 4) { "$rel`t$line" } }
} | Set-Content $index
Select-String -Path $index -Pattern 'attached_bone' | Select-Object -First 20
```

## 3. Read the bytecode

```powershell
$javap = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\javap.exe"
& $javap -p -c -constants -cp $dest com.moonsworth.lunar.client.<obf>.<Name> | Select-String -Pattern 'ldc|invoke' -Context 0,1
```

Numbers in the bytecode are the truth for offsets and scales: `ldc 0.0625` is 1/16
(model unit), `16.0` is the Bedrock block scale, `0.5`, `0.25` are common tweaks.

Resolve an obfuscated name to an MCP name:

```powershell
Select-String -Path research\mcp\1.8.9\joined.srg -Pattern 'bhm/' | Select-Object -First 5
```

## 4. Decompile

```powershell
$java = "$env:USERPROFILE\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe"
& $java -jar "$env:TEMP\lunar-tools\vineflower.jar" -dgs=1 -jrt=1 "$env:TEMP\lunar-hits" "$env:TEMP\lunar-src"
```

Vineflower takes files or directories; decompile batches (100-500 classes) not the whole
19k tree unless you need it. Read the `.java` first, cross-check numbers with `javap -c`.

## 5. Remap to real names

Mapping formats you will meet: **SRG** (`CL: a net/minecraft/...`), **TSRG** (Mojang's
proguard output converted), **Tiny v1/v2** (Fabric intermediary/yarn), **Enigma**
(human-edited tiny), **Lorenz** (Lunar's model, JSON-ish).

### 5a. Atlas + Lorenz (Lunar-native route)

```java
try (Atlas atlas = new Atlas()) {
    atlas.install(ctx -> new JarEntryRemappingTransformer(new LorenzRemapper(mappings)));
    atlas.run(Paths.get("lunar.jar"), Paths.get("lunar-remapped.jar"));
}
```

Lorenz mappings must be in Lunar's own mapping format (check `LunarClient/Lorenz`
README and `solstice` for a concrete mapping set). Build Atlas/Lorenz with Gradle from
their repos; run them in a scratch dir, not the repo.

### 5b. SpecialSource (Minecraft-community route)

```powershell
& $java -jar "$env:TEMP\lunar-tools\SpecialSource.jar" --in-jar lunar.jar --out-jar lunar-srg.jar --srg-in research\mcp\1.8.9\joined.srg
```

Then decompile `lunar-srg.jar` - names become `net/minecraft/...` + `func_*`/`field_*`,
which our MCP CSVs already translate to readable names.

### 5c. Tiny Remapper (Tiny mappings)

```powershell
& $java -jar "$env:TEMP\lunar-tools\tiny-remapper.jar" --input-file lunar.jar --output-file lunar-named.jar --maps-file mappings.tiny obf named
```

### 5d. Recaf

Open the jar, load mappings (SRG/TSRG/Tiny/Enigma), `Apply mappings`, then browse with its
decompiler; run the string-encryption transformer if strings are encrypted.

## 6. When strings are encrypted

Obfuscated clients often encrypt string literals (Allatori, Stringer, Zelix, DashO,
StringFog, Skidfuscator). Identifier mangling alone will not stop you, but constants will
look like `new String[]{...}` soup.

1. Detect: `java -jar deobfuscator.jar --detect lunar.jar` (java-deobfuscator), or eyeball
   `String decrypt(...)` patterns in Recaf.
2. Run the matching transformer: `java -jar deobfuscator.jar lunar.jar lunar-clean.jar com.javadeobfuscator.deobfuscator.transformers.stringer.StringEncryptionTransformer`.
3. Re-decompile. If no transformer fits, dump decrypted strings at runtime instead -
   only in a throwaway VM with no network.
4. Recaf transformers (Config > Deobfuscation) cover numeric obfuscation, control flow and
   some string encryption for spot fixes.

## 7. House rules

- Read-only inputs: never modify the Lunar install or `lunar.jar`.
- Extracted classes, decompiled sources, mappings and tools live in `%TEMP%`, not in the repo.
- Docs may quote signatures, constant values and behavior; never Lunar's code bodies.
- Tag findings `[LOCAL]` (read from the machine) or `[INFERRED]` (deduced), and cite the
  class + method for every claim.
- Skip `accounts.json` and any token/secret files entirely.
- One desk, one output file: never write a research doc into another desk's path.
