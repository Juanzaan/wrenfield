# 32 — OptiFine 1.8.9 standalone runtime (reconstruction + launch proof)

Date: 2026-12-18. Scope: rebuild OptiFine 1.8.9 outside Lunar in `%TEMP%\optifine-build`, prove it
launches, and record what is needed to test the ojbs agent against OptiFine. Nothing in the Lunar
install or `.minecraft` was modified; all writes went to `%TEMP%\optifine-build\`. [LOCAL]

## 1. Source files (read-only originals)

| File | Size | SHA-256 (16) | Origin |
|---|---:|---|---|
| `OptiFine_v1_8.jar` | 2,584,186 | `D57B7FD7BD519BBE` | `%USERPROFILE%\.lunarclient\offline\multiver\` |
| `optifine-0.1.0-SNAPSHOT-all.jar` | 93,438 | `39A26BFB9A994731` | same |
| `1.8.9.jar` (vanilla) | 8,461,484 | `14F0D96D1A56FB4F` | `%APPDATA%\.minecraft\versions\1.8.9\` |
| `1.8.9.json` | 18,244 | — | same |
| Java runtime | 1.8.0_51-b16 (64-bit) | — | `%APPDATA%\.minecraft\runtime\jre-legacy\bin\java.exe` |
| Natives | lwjgl 2.9.4 set | — | `%APPDATA%\.minecraft\versions\1.8.9\natives\` |
| Assets | index `1.8` | — | `%APPDATA%\.minecraft\assets\` (236 object dirs) |

`OptiFine_v1_8.jar` is the OptiFine **installer/mod bundle** (HD U M6 pre2), not a merged game jar:
2,683 entries = 2,100 `patch/` entries (1,050 `.xdelta` + 1,050 `.md5`) + 408 `net/optifine/*` +
`optifine/*` transformer/installer classes + `launchwrapper-of-2.2.jar` + docs/assets. Manifest:
`Main-Class: optifine.InstallerFrame`, `TweakClass: optifine.OptiFineForgeTweaker`, `TweakOrder: -1000`. [LOCAL]

`optifine-0.1.0-SNAPSHOT-all.jar` has **no `Main-Class`** (`Manifest-Version: 1.0` only). It is Lunar's
delta helper library: `at/spardat/xma/xdelta/JarPatcher`, `JarDelta`, `com/nothome/delta/*`,
`io/sigpipe/jbsdiff/*`, and `lunar/optifine_b3_1.8.9.csrg` (+ csrg files for other versions). [LOCAL]

Correction to the "1,050 xdelta patches in the install": the 1,050 pairs live **inside**
`OptiFine_v1_8.jar` under `patch/`; they are not 1,050 loose files. [LOCAL]

## 2. Patcher entry point and exact commands

`optifine.Installer.main(String[])` ignores its arguments: it resolves `optifine.Utils.getWorkingDirectory()`
(= `%APPDATA%\.minecraft`) and calls `doInstall(dir)`. Running `java -jar OptiFine_v1_8.jar` on this machine would
therefore write into the real `.minecraft`. Instead a 6-line driver calls the public `doInstall` on a fake
`.minecraft` inside `%TEMP%`: [LOCAL]

```java
// %TEMP%\optifine-build\RunInstall.java
import java.io.File;
public class RunInstall {
    public static void main(String[] args) throws Exception {
        optifine.Installer.doInstall(new File(args[0]));
        System.out.println("INSTALL_DONE");
    }
}
```

```powershell
# fake launcher home: only versions/1.8.9/{1.8.9.jar,1.8.9.json} + launcher_profiles.json = {"profiles":{}}
$mc = "$env:TEMP\optifine-build\mc"
& "$env:USERPROFILE\tools\jdk8\bin\javac.exe" -cp OptiFine_v1_8.jar RunInstall.java
& "$env:USERPROFILE\tools\jdk8\bin\java.exe" -cp ".;OptiFine_v1_8.jar" RunInstall "$mc"
```

Result (`INSTALL_DONE`, exit 0): `mc\versions\1.8.9-OptiFine_HD_U_M6_pre2\` with a version JSON and
`1.8.9-OptiFine_HD_U_M6_pre2.jar` (8,461,484 B), plus `mc\libraries\optifine\OptiFine\1.8.9_HD_U_M6_pre2\OptiFine-1.8.9_HD_U_M6_pre2.jar`
(2,366,273 B) and `mc\libraries\optifine\launchwrapper-of\2.2\launchwrapper-of-2.2.jar` (15,900 B). [LOCAL]

**Important:** the generated game jar is byte-identical to vanilla `1.8.9.jar`
(SHA-256 `14F0D96D…95D298`, 5,597 entries, `bfk.class` = 35,133 B). The xdelta patches are not applied to the
game jar in this install mode. OptiFine runs as a **launchwrapper tweaker** that transforms classes at load
time; the generated version JSON is: [LOCAL]

```json
{ "id": "1.8.9-OptiFine_HD_U_M6_pre2", "inheritsFrom": "1.8.9",
  "mainClass": "net.minecraft.launchwrapper.Launch",
  "minecraftArguments": "--username ${auth_player_name} ... --tweakClass optifine.OptiFineTweaker",
  "libraries": [ {"name":"optifine:OptiFine:1.8.9_HD_U_M6_pre2"},
                 {"name":"optifine:launchwrapper-of:2.2"} ] }
```

`optifine-0.1.0-SNAPSHOT-all.jar` is not invoked in this reconstruction; it is a library, not a runner. [LOCAL]

## 3. Launch command (proven)

Classpath order: generated game jar, OptiFine library, launchwrapper-of, then every `1.8.9.json` library
that exists under `%APPDATA%\.minecraft\libraries` (Maven path = group/artifact/version/artifact-version.jar).

```powershell
$JAVA = "$env:APPDATA\.minecraft\runtime\jre-legacy\bin\java.exe"
$CP   = "$env:TEMP\optifine-build\mc\versions\1.8.9-OptiFine_HD_U_M6_pre2\1.8.9-OptiFine_HD_U_M6_pre2.jar" +
        ";$env:TEMP\optifine-build\mc\libraries\optifine\OptiFine\1.8.9_HD_U_M6_pre2\OptiFine-1.8.9_HD_U_M6_pre2.jar" +
        ";$env:TEMP\optifine-build\mc\libraries\optifine\launchwrapper-of\2.2\launchwrapper-of-2.2.jar" +
        ";<all existing 1.8.9.json libraries joined with ';'>"

& $JAVA "-Djava.library.path=$env:APPDATA\.minecraft\versions\1.8.9\natives" -cp $CP `
  net.minecraft.launchwrapper.Launch `
  --username BenchTest --version 1.8.9-OptiFine_HD_U_M6_pre2 `
  --gameDir "$env:TEMP\optifine-build\run" `
  --assetsDir "$env:APPDATA\.minecraft\assets" --assetIndex 1.8 `
  --uuid 00000000000000000000000000000001 --accessToken 0 `
  --userProperties '{}' --userType legacy `
  --tweakClass optifine.OptiFineTweaker --width 854 --height 480
```

Offline account only; no server joined, no real credentials. Windowed 854x480, real GL window opened,
killed after the main menu. [LOCAL]

## 4. Log evidence (first launch, 60 s cap)

```
[03:32:01] [main/INFO]: Loading tweak class name optifine.OptiFineTweaker
OptiFine ClassTransformer
OptiFine ZIP file: ...\libraries\optifine\OptiFine\1.8.9_HD_U_M6_pre2\OptiFine-1.8.9_HD_U_M6_pre2.jar
[03:32:08] [Client thread/INFO]: Setting user: BenchTest
[03:32:28] [Client thread/INFO]: LWJGL Version: 2.9.4
[03:32:39] [Client thread/INFO]: [OptiFine] OptiFine_1.8.9_HD_U_M6_pre2
[03:32:39] [Client thread/INFO]: [OptiFine] Build: 20211101-204933
[03:32:39] [Client thread/INFO]: [OptiFine] Java: 1.8.0_51, Oracle Corporation
[03:32:39] [Client thread/INFO]: [OptiFine] OpenGL: Intel(R) UHD Graphics, version 4.6.0 - Build 32.0.101.7092
[03:32:39] [Client thread/INFO]: [Shaders] No shaderpack loaded.
[03:32:40] [Client thread/INFO]: Reloading ResourceManager: Default
[03:32:44] [Client thread/INFO]: Created: 1024x512 textures-atlas
```

OptiFine version string: `OptiFine_1.8.9_HD_U_M6_pre2` (build `20211101-204933`). [LOCAL]

Non-fatal notes: the version check performs a network request (`Checking for new version` →
`Version found: M5`); five `1.8.9.json` libraries are absent (lwjgl 2.9.2 duplicates, `jinput-platform`,
`twitch-platform`, `twitch-external-platform`) and did not prevent startup. No asset mismatch:
index `1.8` and its objects were present. `Windowed` mode used the real display.

## 5. Testing the ojbs agent against OptiFine

Build the agent first (`cargo build -p ojbs-agent` → `target\debug\ojbs_agent.dll`). Add the flag
**before** `-cp`:

```powershell
$AGENT = "C:\Users\jpzan\Downloads\ojbs-lunarclient making\target\debug\ojbs_agent.dll"
# quotes are required: the repo path contains a space
"-agentpath:`"$AGENT`"=hooks=frame"
```

Hook names: `hooks=frame` (aliases `render`, `hud`) arms the `ave.h()V` frame breakpoint and loads the
embedded Java 8 helper; `hooks=all` adds `tick` + `frame`; default is `chat|payload|send`; `none`
disables. `|` or `+` separates names because `,` separates key=value options. [LOCAL: README/ARCHITECT-CHECK]

What to expect in stderr on a healthy run: `[ojbs-agent] load inspect=...`, `hooks armed`,
`VM initialized`, `hook frame armed at h()V#0`, `[ojbs-helper] Boot ready (...)`, and
`frame helper ready (ave.h()V -> OjbsHelper.onFrame)`.

Observed with OptiFine + `hooks=frame` (main menu reached, real window): [LOCAL]

```
[ojbs-agent] hooks armed (capabilities granted)
[ojbs-agent] VM initialized (classes seen so far: 322)
[ojbs-agent] hook frame armed at h()V#0
[ojbs-helper] Boot ready (helper=OjbsHelper, screen=OjbsScreen, world=true)
[ojbs-agent] frame helper ready (ave.h()V -> OjbsHelper.onFrame)
[ojbs] onFrame arg is not ave: ave loader=net.minecraft.launchwrapper.LaunchClassLoader@56f4468b
```

So under OptiFine the agent loads, the breakpoint arms, and the helper class is defined, but the
per-frame class-identity check rejects the `ave` instance once. Vanilla 1.8.9 passes the same check per
`REVIEW-0.1-0.2.md`; this is an OptiFine-specific interaction worth investigating (the object prints as
`ave` yet `IsInstanceOf` against the cached class fails).

### Known OptiFine interactions

- `bfk` = `EntityRenderer` is one of the classes OptiFine xdelta-patches (`patch/bfk.class.xdelta` and
  `bfk$1..$4` are present). Any agent breakpoint in `bfk` sees transformed code; arm it after the
  tweaker has run or target the patched shape. `[LOCAL: patch listing + research/19]`
- `ave` (`Minecraft`) is **not** in the patch set, yet the frame-hook identity check still failed above.
- Fast Render (`fastRender` in `optionsof.txt`) disables shaders and HUD caching; Fast Math and Render
  Regions also change render paths. Test with these off first, then toggle one at a time.
  `[INFERRED from OptiFine behavior; not toggled in this run]`
- OptiFine's version checker touches the network at startup; block it or ignore the `Version found` line
  in automated runs.
- OptiFine transforms classes through its own `ClassTransformer` inside launchwrapper, so agent
  class-load hooks see the post-transform stream, not raw vanilla bytes.

## 6. Failure modes / alternatives

The reconstruction succeeded; no fallback was needed. Documented failure surface for other machines:

- Missing Java 8: 1.8.9 + OptiFine M6 requires Java 8 (`jre-legacy` here, 1.8.0_51). Java 17+ fails on
  launchwrapper/reflection.
- Missing natives or assets: provide `-Djava.library.path` (lwjgl 2.9.4 natives) and `--assetsDir` +
  `--assetIndex 1.8`; without the asset index the game still opens but sounds/lang are missing.
- Missing libraries in `1.8.9.json` are tolerated as listed above; supply launchwrapper-of from the
  OptiFine install output, not from `.minecraft`.
- If the tweaker is omitted, the game launches as vanilla 1.8.9 with no `[OptiFine]` lines; if the
  OptiFine library is missing from the classpath, launchwrapper dies with `ClassNotFoundException:
  optifine.OptiFineTweaker`.
- Closest alternative if the installer route is blocked: launch vanilla 1.8.9 (same command without
  `--tweakClass`, OptiFine libraries and launchwrapper main class) and attach the agent there.

Reproduce dir: `%TEMP%\optifine-build\` (`mc\`, `run\`, `run-agent\`, `launch.ps1`, `launch-agent.ps1`,
`launch-out.log`, `launch-err.log`, `agent-out.log`, `agent-err.log`). [LOCAL]
