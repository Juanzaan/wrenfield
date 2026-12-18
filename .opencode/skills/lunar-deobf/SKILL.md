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

## Inputs on this machine

- `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (read-only, ~70 MB)
- `%USERPROFILE%\.lunarclient\textures\assets\lunar\`, `jit\assets\lunar-jit\`
- MCP 1.8.9: `research/mcp/1.8.9/joined.srg`, `research/mcp/mcp_stable-22-1.8.9/*.csv`
- JDK 21: `C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\{javap,javac,jar}.exe`
- Zulu 17 for running jars: `%USERPROFILE%\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe`

Everything extracted or downloaded goes to `%TEMP%`, never the repo.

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
| HUD/mods | `panelIndex`, `mods.json`, `profile_manager`, `hudOptions`, `ModuleOption`, `bottomCenter` |
| Emotes/sprays | `emotes/`, `models/actions`, `bobj`, `props.bobj`, `spray`, `badge`, `arm_bone` |
| Apollo | `lunar:apollo`, `apollo:json`, `lunarclient:pm` |
| Texture loading | `webp`, `imageio`, `textures/assets`, `lunar-jit` |
| OptiFine | `net/optifine`, `Config`, `FastRender` |

## 3. Read bytecode

```powershell
$javap = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\javap.exe"
& $javap -p -c -constants -cp "$env:TEMP\lunar-re" com.moonsworth.lunar.client.<obf>.<Name>
```

Numbers in bytecode are truth: `0.0625` = 1/16 model unit, `16.0` = Bedrock block
scale. Resolve names through `minecraft-189-re` and `research/mcp/1.8.9/joined.srg`.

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
- Skip `accounts.json` and any token/secret files.
