# 06 - Late-stage intel: WebP decoding, mappings, Lunar deobf ecosystem, server detection, data APIs, release engineering, 1.8.9 references

**Author:** Late-Stage Intel Researcher (subagent)
**Date:** 2026-12-17/18 (live probes run 2026-12-18 00:20-01:05 UTC)
**Repo baseline:** working tree includes uncommitted GUI work from other desks (`crates/ojbs-launch/src/gui/{app,mod,win32,worker}.rs`, `accounts.rs`, `profiles.rs`, `servers.rs`, `versions.rs`); **no repo file was modified by this desk**. Only this report was added. Clone/download artifacts for inspection live under `%LOCALAPPDATA%\Temp\opencode\` (`webp-vendor-test`, `mappings-recon`, `lcr-tree.json`, `openlunar-*`).
**Sources:** public/observable only - official docs, GitHub/Codeberg APIs + raw files, crates.io, Maven repos, live HTTP probes, and read-only local inspection of `%USERPROFILE%\.lunarclient`. No accounts/tokens touched, no cracked assets.

Evidence tags: `[DOC]` official Lunar/Mojang/Hypixel docs; `[SRC]` official source repo; `[CRATE]` crates.io metadata; `[GH]` GitHub/Codeberg repo inspected via API/raw; `[LIVE]` probed live on this machine; `[LOCAL]` read from local files; `[VERIFIED]` executed here; `[INF]` inference; `[UNVERIFIED]` needs live probe.

---

## TL;DR - verdicts per thread

| # | Thread | Verdict | Lead recommendation |
|---|---|---|---|
| 1 | WebP VP8L decoding | **Solved, pure Rust, offline-verified** | Vendor `image-webp 0.2.5` + `byteorder-lite 0.1.0` + `quick-error 2.0.1` (~113 KB of `.crate`s) and decode. Verified 266/266 cosmetics + 345/345 other Lunar WebPs decode with `cargo --offline`; zero failures. Do **not** reuse Lunar's `luciad` jar classes or old `webp-imageio64.dll`. |
| 2 | Mappings beyond MCP stable_22 | **Feather is worth adding (research-only)** | MCP snapshot `20160301-1.8.9` is effectively identical to `stable_22` (0 renames, 6 fewer methods) - skip. Ornithe Feather `1.8.9+build.2` (`mergedv2`, tiny v2, CC0) has 2,874 classes / 8,917 fields / 9,987 methods / **13,472 param names** + comments; vendor under `research/`, not in shipped binaries. Legacy Yarn is superseded by Feather. |
| 3 | Lunar-Client-Reversal / deobf ecosystem | **Useful behavioral reference + name maps; not code to copy** | LCR and `Lopesnextgen/LunarClient` are the **same tree** (identical tree SHA); GPL-3.0 covers only original tooling, NOTICE excludes Lunar/Mojang material. Big win: pipeline doc reveals the `.kin` format, and the local `lunar-platform-mappings-v1_8.jar` (384 entries, 310 `.kin`s) maps **this build** (`2.23.41-2651`) obf->deobf; parse it ourselves in `ojbs-decomp`. `Lunar-Mapping-Project/mappings` is MIT (Lunar obf names, genesis 2.22.25-2632). OpenLunar (MIT) and Moonlight (GPL-3, reference only) fill protocol gaps. |
| 4 | Server detection & compatibility | **Brand is advisory; `REGISTER lunar:apollo` + handshake is canonical** | Brand: `lunarclient:<VERSION>` (single string since 2025-12-01; previously comma list e.g. `lunarclient:<VERSION>,fabric`), explicitly spoofable; OpenLunar claims 1.8.9 `lunar.jar` does not override the vanilla brand - probe. Apollo docs: register `lunar:apollo` (out+in), detect on `PlayerRegisterChannelEvent`, never send state on `PlayerJoinEvent`; JSON mode also registers `apollo:json`. Hypixel: keep vanilla packet stream/automation off; lock X-ray/staff mods/automation on Hypixel; don't spoof brand by default. |
| 5 | Hypixel & Mojang data APIs | **Mojang + PlayerDB + ServerMappings yes; Ashcon dead; Hypixel key in a mod is against policy** | Ashcon shut down 2025-06-23 (returns 429 today). Hypixel v2 needs `API-Key`; base 300 req/5 min; policy explicitly forbids putting API keys in publicly available mods/code and requires hours/days caching; only keyless endpoints (`/v2/counts`, `/v2/leaderboards`, ...) are usable for public features. Local Lunar install has **no** Hypixel stats cache - only per-mod config JSONs + 25 Hypixel icons. ServerMappings CDN `servers.json` = 5.1 MB, 1,499 servers, MIT repo, free to use under ToS. |
| 6 | Packaging / updater / release | **Hand-rolled portable ZIP + manifest updater; no installer tooling installed** | No cached `self_update`/`semver`/`zip`/`sha2`/`minisign`; existing lock has `ureq`/`rustls`/`ring`/`flate2`/`crc32fast`/`windows 0.58`. No Inno/NSIS/WiX on machine; `winget` v1.30.320 present; `signtool.exe` (Win Kits 10.0.22621.0 x64) + a **local self-signed** code-signing cert exist. Registry protocol pattern mirrored from Lunar (`HKCU\Software\Classes\lunarclient`, empty `URL Protocol`, `"...exe" -- "%1"`). Single-instance mutex is not implemented yet. Flag: OpenLunar found `CREATE_NO_WINDOW`/`windowsHide` suppresses the LWJGL window on Windows 11 - verify our worker spawn. |
| 7 | Other 1.8.9 references | **Clean-room friendly set is small and clear** | Use Feather/Legacy Yarn (CC0), MCP (reference), official Apollo protos/docs (MIT), OpenLunar (MIT), Minecraft Wiki/wiki.vg facts, PrismarineJS protocol data (BSD-3 for node-minecraft-protocol), Azalea (MIT, latest-version only - architecture reference). Forge 1.8.9 sources are LGPL-2.1 reference only; LCR's `net/minecraft` MCP sources + Lunar code are not clean. |

---

## 1. WebP VP8L texture decoding (Lunar cosmetics)

### 1.1 Local facts

| Item | Finding | Source |
|---|---|---|
| Texture dir | `%USERPROFILE%\.lunarclient\jit\assets\lunar-jit\cosmetics` | `[LOCAL]` |
| Files | 668 total: **266 `.webp`**, 250 `.json`, 117 `.mcmeta`, 34 `.obj`, 1 `.fsh`; subdirs `cloaks` 106 webp (86 mcmeta), `models` 145 webp (29 mcmeta), `wings` 15 webp (2 mcmeta) | `[LOCAL]` |
| Format | **266/266** are `RIFF....WEBP` + `VP8L` (simple lossless, single chunk); total 23,716,934 bytes, min 30 B, max 3,964,738 B | `[LOCAL]` script |
| Dimensions | 157 distinct `(w,h,alpha-bit)` tuples; common: 752x512, 704x544, 64x64, 704x6528, 238x230, 176x2040, 88x1020; extremes include 704x8704 and 704x8160 | `[LOCAL]` |
| Animation | 117 `.mcmeta`, **all** only `{"animation":{"frametime":N,"width":W,"height":H}}`; no `frames`, no `interpolate`. Textures are vertical frame strips (e.g. `67.webp` 176x2176, mcmeta 176x136 => 16 frames; `animatedredlunarstars.webp` 704x8704, mcmeta 704x544 => 16 frames) | `[LOCAL]` |
| Extra WebPs | 345 more under `%USERPROFILE%\.lunarclient\textures\assets\lunar` (172 emotes/icons, 46 badges, 43 emotes/textures, 28 particles/textures, 27 icons/alerts, 25 icons/hypixel, 3 misc) | `[LOCAL]` |
| Windows WIC | No WebP WIC codec CLSID registered under `HKLM\SOFTWARE\Classes\CLSID` or WOW6432Node (CLSID name scan only hit unrelated `WebPlatStorageBroker`/`WebProxy`) | `[LOCAL]` |
| Tools | No ffmpeg/ImageMagick/7z; Python 3.12 present without Pillow; no `java` on PATH (JDK 21 at `C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\javac.exe` per `java/ojbs-helper/build.ps1`) | `[LOCAL]` |
| Lunar's own decoder | `lunar.jar` (70,770,282 B, 20,893 entries) contains 12 `com/luciad/imageio/webp/*.class` (`WebP`, `WebPReader`, `WebPImageReaderSpi`, `NativeLibraryUtils`, ...); same classes in `legacy-0.1.0-SNAPSHOT-all-nomappings.jar`. `NativeLibraryUtils` calls `System.loadLibrary("webp-imageio")` and honours system property `lunar.webp.library` | `[LOCAL]` zip inspection |
| Lunar native libs | `%USERPROFILE%\.lunarclient\offline\multiver\natives\0e4661c1c807b877\webp-imageio32.dll` (753,368 B) and `webp-imageio64.dll` (919,045 B). No other webp DLL/lib under `.lunarclient` outside `jre\`. | `[LOCAL]` |
| Risk note on Lunar DLL | Third-party security write-up says the bundled `webp-imageio64.dll` has a 2020 PE timestamp and bundles pre-2023 libwebp vulnerable to CVE-2023-4863: <https://bikini.github.io/blog/2026-05-02-lunar-client/> | `[GH/web]` (not re-verified) |

**Do not reuse** `com.luciad.imageio.webp` classes or `webp-imageio*.dll` from Lunar's install: they are Moonsworth-bundled third-party binaries (upstream `webp-imageio` is Apache-2.0 per <https://fileformats.dev/webp/libraries/java>), the DLL is stale/libwebp-vulnerable, and copying from `lunar.jar` would mix proprietary packaging into our tree.

### 1.2 Decoder options compared

| Option | Language / target | Version | License | Size / deps | Offline fit here | Verdict |
|---|---|---|---|---|---|---|
| **`image-webp`** | Pure Rust, `std`, `#![forbid(unsafe_code)]`; decoder supports VP8 + VP8L + alpha + animated, encoder too | **0.2.5** (2026-12-02; MSRV 1.80.1; we run rustc 1.100.1) | **MIT OR Apache-2.0** | `.crate` 82,670 B; src 367,287 B; normal deps **`byteorder-lite ^0.1.0`** (`.crate` 15,909 B, Unlicense OR MIT) + **`quick-error ^2.0.1`** (`.crate` 14,265 B, MIT/Apache-2.0). No unsafe in any of the three per README. Dev-deps (`paste`,`png`,`rand`,`webp`) not needed. | **Not in local cache / `Cargo.lock`** -> vendor all 3 under `vendor/`; verified offline build + decode (1.5) | **Adopt.** Repo <https://github.com/image-rs/image-webp>, crates <https://crates.io/crates/image-webp> |
| `zenwebp` | Pure Rust, SIMD-heavy | 0.5.0 | `(AGPL-3.0-only OR LicenseRef-Imazen-Commercial) AND (MIT OR Apache-2.0)` | `.crate` 850,392 B; 23 non-optional normal deps (`archmage`, `zencodec`, `zenpixels`, `zenyuv`, `zenmeta`, ...) all absent from local cache | Needs vendoring a large dependency graph; license mix awkward | Reject |
| `webp` (jaredforth) | Rust FFI to system/compiled libwebp | 0.3.1 | per crates.io (C library) | needs libwebp C build | No libwebp source cached; cc cached but not enough | Reject |
| `webp-rs` / `libwebp-sys` / `webpx` | Statically-linked libwebp / bindgen | 26.10.3 / 0.14.5 / 0.4.1 | varies | needs C toolchain + libwebp sources | Not offline | Reject |
| `oxideav-webp`, `webp-rust`, `rusty_webp`, `webp-anim` | Pure Rust alternates | 0.4.0 / 0.5.0 / 0.5.2 / 0.1.3 | per crates.io | smaller ecosystems; `rusty_webp` is a fork of image-webp 0.2.4 | would also need vendoring; unvetted | Skip (image-webp is the upstream) |
| **TwelveMonkeys `imageio-webp`** | Pure Java ImageIO plugin, Java 8+ | 3.15.0 | **BSD-3-Clause** | `imageio-webp` depends on `imageio-core` + `imageio-metadata`; README lists 6 jars to deploy (`twelvemonkeys-common-lang`, `-common-io`, `-common-image`, `imageio-core`, `imageio-metadata`, `imageio-webp`) | Works in Java 8 game JVM if decoding must happen in the helper; jar must be downloaded/vendored | **Fallback only** if Java-side decode is required. <https://github.com/haraldk/TwelveMonkeys> |
| **Glavo jwebp** | Pure Java (port of image-webp), **Java 17+** | 0.2.0 | **MPL-2.0** | single artifact `org.glavo:webp:0.2.0`; supports lossless/lossy/animated, `INT_ARGB`/`INT_ARGB_PRE` | **Not usable inside Java 8 game JVM**; usable only in a Java 17 launcher-side tool | Optional tooling only. <https://github.com/Glavo/jwebp> |
| `com.luciad.imageio.webp` (in `lunar.jar`) | Java + JNI native `webp-imageio64.dll` | bundled | upstream Apache-2.0 (per fileformats.dev) | already on user disk | **Not allowed for reuse; outdated native lib** | Reject |

### 1.3 Offline vendoring test - VERIFIED

Test workspace created outside the repo at `%LOCALAPPDATA%\Temp\opencode\webp-vendor-test`:

```text
webp-vendor-test/
  image-webp-0.2.5/          # extracted from https://static.crates.io/crates/image-webp/image-webp-0.2.5.crate
  byteorder-lite-0.1.0/      # https://static.crates.io/crates/byteorder-lite/byteorder-lite-0.1.0.crate
  quick-error-2.0.1/         # https://static.crates.io/crates/quick-error/quick-error-2.0.1.crate
  harness/Cargo.toml
  harness/src/main.rs
```

`harness/Cargo.toml`:

```toml
[package]
name = "webp-offline-harness"
version = "0.1.0"
edition = "2021"

[dependencies]
image-webp = { path = "../image-webp-0.2.5" }

[patch.crates-io]
byteorder-lite = { path = "../byteorder-lite-0.1.0" }
quick-error = { path = "../quick-error-2.0.1" }
```

Build + run:

```powershell
cd $env:LOCALAPPDATA\Temp\opencode\webp-vendor-test\harness
cargo build --release --offline          # Finished in 18.83s, 2 warnings (harness only)
.\target\release\webp-offline-harness.exe "$env:USERPROFILE\.lunarclient\jit\assets\lunar-jit\cosmetics"
.\target\release\webp-offline-harness.exe "$env:USERPROFILE\.lunarclient\textures\assets\lunar"
```

Results:

- Release binary **437,760 bytes**; `--offline` with **no registry access** (all three crates as path/patch deps).
- Cosmetics: `files=266`, **`decoded ok=266 fail=0`**, `total_px=175,233,796`, total loop time `6286.6 ms` (includes file I/O + allocation + decode; single thread, release).
  - `67.webp` 176x2176 alpha=true -> out 1,531,904 B, 6.24 ms
  - `animatedredlunarstars.webp` 704x8704 alpha=true -> out **24,510,464 B**, 104.46 ms
  - `animegirlwings.webp` 704x6528 alpha=true -> out 18,382,848 B, 227.65 ms
- `textures/assets/lunar`: `files=345`, **`decoded ok=345 fail=0`**, `total_px=32,350,771`, 5,206.9 ms; opaque 16x16 (`apex.webp`) gives `alpha=false out=768` (RGB8), alpha textures give `out=1024` (RGBA8).
- API used: `image_webp::WebPDecoder::new(Cursor::new(&bytes))`, `dimensions() -> (u32,u32)`, `has_alpha()`, `is_animated()`, `output_buffer_size() -> Option<usize>`, `read_image(&mut [u8])` (buffer length must equal `output_buffer_size()` exactly; output is RGB8 if `!has_alpha()` else RGBA8; `set_memory_limit(usize)` exists). No frame-level read for these files because all 266 are static strips (`is_animated()` false).

### 1.4 Recommended decoder plan

1. **Vendor into `vendor/`** (new dir, no registry cache changes):
   - `vendor/image-webp/` (0.2.5) with `Cargo.toml` path-patched for `byteorder-lite`/`quick-error` (or add `[patch.crates-io]` once in workspace root), plus `LICENSE-MIT`, `LICENSE-APACHE`, `README.md`.
   - `vendor/byteorder-lite/` (0.1.0, keep Unlicense/MIT files), `vendor/quick-error/` (2.0.1, MIT/Apache files).
   - Add `image-webp = { path = "vendor/image-webp" }` to `ojbs-cosmetics` (preferred: decoding is a catalogue/render asset concern) or `ojbs-core`. Expect `Cargo.lock` to gain 3 packages; `cargo build --offline` works (proved above).
2. **Wrapper in `ojbs-core`/`ojbs-cosmetics`** (own code, ~120 lines):
   - `decode_webp(bytes, max_side=16384, max_pixels=16_000_000)` reject oversized before allocating (the 704x8704 file is 24.5 MB RGBA); call `set_memory_limit` as backstop.
   - `decode_lunar_texture(path)` reads sibling `.mcmeta`; if present, crop frames at `y = i * height` (`width`/`height` from mcmeta) and expose `(frame_count, frametime_ticks)`; all 117 mcmeta use only `frametime/width/height` (no `frames` remap, no `interpolate`).
   - Cache decoded RGBA in memory/disk keyed by `(path, mtime, len)`; decode on a worker thread, never on the render thread (worst single file 228 ms here).
3. **Rendering handoff:** since our in-game drawing goes through the Java 8 helper (`OjbsHelper`), either (a) decode in Rust and hand raw RGBA + dims to Java via JNI `byte[]`/direct `ByteBuffer` for `glTexImage2D`, or (b) if a Java-only decode is ever needed, bundle TwelveMonkeys `imageio-webp` 3.15.0 + deps (BSD-3) in the helper classpath. Do **not** ship or call Lunar's `luciad` classes or its DLL.
4. **When decoding other Lunar assets:** `textures/assets/lunar` 345 WebPs are identical format and decode cleanly; beliefs/emotes atlases are 16x16 per icon.

---

## 2. Mappings beyond MCP stable_22

### 2.1 Current benchmark (`research/mcp`)

`research/mcp/mcp_stable-22-1.8.9/{fields,methods,params}.csv` + `research/mcp/1.8.9/joined.srg` (27,891 lines). Data rows: **6,585 fields**, **6,730 methods**, **9,060 params** (MCPBot `p_<id>_<lvt>` names).

### 2.2 MCP snapshot `20160301-1.8.9`

- Exists at Maven: <https://maven.neoforged.net/releases/de/oceanlabs/mcp/mcp_snapshot/20160301-1.8.9/mcp_snapshot-20160301-1.8.9.zip> (also listed in the directory index) and at MCPBot mirror <https://mcp.zeith.org/mcp_snapshot/20160301-1.8.9/> (276 KB zip; `stable_22` at <https://mcp.zeith.org/mcp_stable/22-1.8.9/> is dated the same day, 01-Mar-2016).
- Downloaded + compared against `stable_22`:

| File | stable_22 | snapshot 20160301 | added | removed | renames on shared keys |
|---|---:|---:|---:|---:|---:|
| fields.csv | 6,585 | 6,585 | 0 | 0 | 0 |
| methods.csv | 6,730 | 6,724 | 0 | **6** | 0 |
| params.csv | 9,060 | 9,060 | 0 | 0 | 0 |

Verdict: **not worth adding**; snapshot is a strict subset (6 methods fewer, zero new names). `stable_22` already reflects the final 1.8.9 MCPBot state.

### 2.3 Ornithe Feather (`OrnitheMC/feather`)

- Repo: <https://github.com/OrnitheMC/feather> - "Minecraft mappings for legacy versions, from c0.0.12a_03 to 1.14.4"; **license CC0-1.0** (`[GH]` 74 stars, pushed 2026-12-17, branches `gen1`, `gen2`, `gen2-build-1`, `1.7.2`, `old`). README: free for everyone, use via Loom + Ploceus, or `py feather.py mapMinecraftToNamed 1.8.9` / decompileWithCfr / decompileWithVineflower.
- Published artifacts (Maven `https://maven.ornithemc.net/releases/net/ornithemc/feather-gen2/1.8.9+build.2/`): `.jar`, `-mergedv2.jar`, `-tiny.gz`, `-v2.jar`, `-sources.jar`, `-javadoc.jar`, `-constants.jar`; also old `net/ornithemc/feather/1.8.9+build.2/`. `1.8.9+build.2` is the newest for 1.8.9 (metadata lists `1.8.9+build.1`, `1.8.9+build.2`).
- **Coverage (parsed locally from `feather-gen2-1.8.9+build.2-mergedv2.jar!/mappings/mappings.tiny`, header `tiny 2 0 official intermediary named`):**

| Metric | Count |
|---|---:|
| classes (`c`) | 2,874 |
| fields (`f`) | 8,917 |
| methods (`m`) | 9,987 |
| **param names (`p`)** | **13,472** |
| comment/javadoc lines (`c` under members, e.g. `Attack cooldown is decremented...`) | 2,874 |

  Sample: `c ave net/minecraft/client/Minecraft net/minecraft/client/Minecraft`; fields `Lbda; c f_17639899 interactionManager`; params `p 1 ... screen`, `p 1 ... message`, `p 1 ... tickTime`.
- The `-tiny.gz` (tiny **v1**, 336,412 B) has 2,541 `CLASS` / 8,917 `FIELD` / 9,987 `METHOD` rows and **no params**; the `-javadoc.jar` (15,645,569 B, 5,089 entries) is generated HTML where method details include obf/intermediary/named selector tables, but only 124 HTML files contain real `Parameters:` (mostly JDK enum boilerplate) - so **param names live in `mergedv2` tiny v2, not the javadoc jar**.
- Naming style is Yarn-like (`Minecraft`, `ClientWorld`, `PlayerEntity`, `...Renderer`, `...Screen`), different from MCP names; a lookup can map obf (`ave`) -> Feather named directly (column 1 -> column 3), plus param names by LVT index.

### 2.4 Legacy Fabric Legacy Yarn (`Legacy-Fabric/yarn`)

- Repo: <https://github.com/Legacy-Fabric/yarn> (`LegacyFabricMC/yarn` 404) - CC0-1.0, 55 stars, pushed 2026-03-16, covers 1.14 snapshots down to 1.3 (the 1.8.9 legacy-yarn builds are published on Maven).
- Maven (both exist): `https://maven.legacyfabric.net/net/legacyfabric/yarn/1.8.9+build.604/` (last Legacy Yarn, per Ornithe migration gist) and `https://maven.legacyfabric.net/net/legacyfabric/legacy-yarn/1.8.9+build.4/` (Ornithe port).
- Parsed `legacy-yarn-1.8.9+build.4-tiny.gz` (tiny v1): 2,541 classes, 8,917 fields, 8,697 methods; human-named **7,589 fields (85.1%)** and **7,813 methods (89.8%)** (rest keep `field_`/`method_` intermediary), **no params, no comments**. Migration doc: <https://gist.github.com/thecatcore/ab7725ef6e2aa84706ad2a2596b5c816>.
- Verdict: superseded by Feather on 1.8.9 (which is fully human-named + params + comments). Keep only as a cross-check for Yarn-style names.

### 2.5 Recommendation

- **Worth adding? Yes, Feather `1.8.9+build.2` `mergedv2`**, research-only, at `research/mappings/feather-1.8.9/` (CC0 so vendoring the mapping data is unencumbered; add SOURCES.md entry). Estimated size 369 KB jar / ~35k tiny lines - tiny.
- Extend `research/mcp/resolve.ps1` (or a sibling `resolve-feather.ps1`) to join `official -> named` + params, while keeping `joined.srg` + MCP `func_/field_` names for hook anchors and Apollo config keys (which use Lunar's dotted keys, not MCP names).
- Do not embed mapping CSVs in shipped binaries (same policy as `research/mcp/SOURCES.md`).

---

## 3. Lunar-Client-Reversal and the deobfuscation ecosystem

### 3.1 Repos at a glance

| Repo | URL | License | State | Notes |
|---|---|---|---|---|
| Lunar-Client-Reversal | <https://github.com/ReverseEngineeringEnthusiasts/Lunar-Client-Reversal> | GPL-3.0 (original work only; third-party exclusions in `NOTICE.md`) | 8 stars, pushed 2026-09-16, single commit `06ad89a5` "Initial commit", 349,644 KB | Decompiled + renamed Lunar 1.8.9 merged into MCP 1.8.9 workspace |
| Lopesnextgen/LunarClient | <https://github.com/Lopesnextgen/LunarClient> | GPL-3.0 | 9 stars, created/pushed 2026-10-06, head `0c83cbf3` "feat: lunar client upload", 351,281 KB | **Same tree**: both branches/main have tree SHA `12e7146142cb182a802e0aebff2a1fb1cb669602`. Not independent. |
| Lunar-Mapping-Project/mappings | <https://github.com/Lunar-Mapping-Project/mappings> | **MIT** | 75 stars, pushed 2026-08-11 | Mapping releases only (tiny v2), no source |
| OpenLunar | <https://codeberg.org/openclient/OpenLunar> | **MIT** (own bootstrap/integration code only) | updated 2026-11-21, size 2,903 KB | Prism/Modrinth/CurseForge packaging + telemetry-strict Java agent + research docs |
| Moonlight | <https://github.com/zhgmx/Moonlight> | GPL-3.0 | 10 stars, pushed 2026-04-12 | Forge 1.8.9 mod spoofing Lunar brand/Apollo/WS peer detection |
| assetviewer | <https://github.com/prometheusreengineering/assetviewer> | AGPL-3.0 | 4 stars, pushed 2026-12-17 | Browser 3D viewer for Lunar/Dawn/Essential cosmetics; format reference only |
| LunarClient/Apollo | <https://github.com/LunarClient/Apollo> | MIT | 146 stars, pushed 2026-12-16 | Official server API + docs (already used in report 03) |
| LunarClient/ServerMappings | <https://github.com/LunarClient/ServerMappings> | MIT | 219 stars, pushed 2026-12-17 | Launcher server catalogue (thread 5) |

### 3.2 Lunar-Client-Reversal contents (inspected via GitHub tree API + raw files)

Tree: 18,768 paths. Top areas: `src/main` 7,773, `src/reference` 6,512 (5,778 `.java`), `tools/rescue-quarantine` 1,614, `libs/vanilla` 1,086, `tools/renames` 831, `libs/lunar-assets` 539, `tools/vendor` 68, `tools/bin` 63.

- `README.md`: MCP 1.8.9 game sources (`src/main/java/net/minecraft`) + "deobfuscated and restructured Lunar sources" (`src/main/java/com/moonsworth`), non-compiling but readable `src/reference/java`, assets incl. Lunar textures/lang, `libs/` (Lunar modules, Forge, OptiFine, ReplayMod, natives), `tools/` pipeline; build `mvn -Dmaven.test.skip=true clean package` / `gradle build` / `bash tools/verify.sh`; run via `tools/run-lunar.sh` with fake launcher/auth-server.
- `STATUS.md`: Maven build green; artifacts `lunar-client-deobf-1.8.9.jar` (21 MB) and `-jar-with-dependencies.jar` (111 MB: 2,500 `net/minecraft`, 2,172 `com/moonsworth`, 5,346 `com/lunarclient` entries); `src/main/java/net/minecraft` 1,612 files; `src/main/java/com/moonsworth` 2,002 files; `src/reference/java` 5,778 quarantined files; `tools/renames/APPLIED.md` ledger; 507 `com/moonsworth` classes still carry placeholder/digit names; `com/lunarclient/**` is bundled compiled (protobuf + relocated libs), not decompiled.
- `pipeline-work.md` (key technical intel):
  - Inputs: installed Lunar jars `lunar.jar` (18,627 classes, 6,597 `com/moonsworth`), `genesis-...jar`, `lunar-platform-mappings-v1_8.jar` ("the `.kin` mapping files"), MCP stable 1.8.9, assets.
  - **`.kin` binary format** (recovered by decompiling the single `lunar.jar` class that references `.kin` and the `genesis` `BinaryMappingsReader`), big-endian Java `DataOutputStream`:
    ```
    int32 magic 99151942 (0x05E8F046)
    int8  version 1
    int32 string-pool count (ignored)
    int32 top-level class count
    per class:
      UTF obfuscated name
      UTF deobfuscated name
      int32 inner-class count (recurse)
      int32 field count  -> (obfName, descriptor, deobfName)
      int32 method count -> (obfName, descriptor, deobfName)
    ```
    Five core files named: `lunar/lunar_named_b5_1.8.9.kin` and `v1_8_inflight_{vanilla,optifine,forge,optiforge}.kin`; parser tools `tools/kin2tsrg.py`, `tools/kin2tiny.py`, `tools/export_mappings.py` (GPL-3, reference/copying needs GPL compliance - reimplement the format from this spec instead).
  - Pipeline: `kin -> Tiny/TSV + MCP CSVs` -> extract union of 7 Lunar jars (32,174 classes) -> `KinRemapper` (ASM) renames (2,620 classes, 77,854 methods, 13,153 fields; 634 clash renames) -> Vineflower 1.12.0 chunked decompile -> mechanical fixes -> Maven.
  - Note: "The public Lunar mappings don't help: `Lunar-Mapping-Project/mappings` targets different jar hashes (2023/2025). Measured overlap with this build: **0 obfuscated Lunar classes**. Lunar's obfuscator regenerates every name per build and strips `SourceFile`, `LocalVariableTable`, `MethodParameters`." => clean names in LCR are **inferred**, not original.
- Module tree: 482 `.java` under `.../client/mod/<cat>/`: `skyblock` 242, `misc` 88, `render` 69, `hud` 41, `combat` 26, `player` 10, `movement` 6 (mix of `src/main` and `src/reference`). Examples: `mod/combat/attackindicator/AttackIndicator.java`, `mod/combat/cooldowns/Cooldowns.java`, `mod/render/serverholograms/Serverholograms.java`.
- Name maps in `tools/mappings-snapshot/`: `class-renames.tsv` (877 lines), `restructure/mixin-renames.tsv` (691), `restructure/module-renames.tsv` (765), `lunar-client-names.tsv` (2,700 lines, readable `com.lunarclient.*` names from `lunar.jar`), plus `member-renames.tsv`, `package-renames.tsv`, `inferred-renames.tsv`, `classes.tsv`, `members.tsv`.
- License split (`NOTICE.md`): GPL-3.0 covers only original tooling/docs/cleanup; Minecraft sources/assets (Mojang), Lunar Client code/assets/mappings (Moonsworth), OptiFine, Forge (LGPL-2.1), ReplayMod (GPL-3.0), bundled jars keep their owners' terms. Repo says "not redistributed as a product" and honors removal requests.

### 3.3 Local `.kin` mappings on this machine - the big find

`%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` has `lunarBuildData.txt`:

```
gitBranch=master
gitHash=76adddb
fullGitHash=76adddb84219b4173b378fe1fd1c8e15edda4ff0
production=true
proguardUuid=f5586e80-d7a4-3657-ab68-bb3fbc85f7eb
lunarVersion=2.23.41-2651
```

`lunar-platform-mappings-v1_8.jar` (17,748,224 B on disk) contains **384 entries**, including **310 `.kin` files** under `META-INF/lunar-inflight/<module-or-lib>/<version>_inflight.kin`, `META-INF/lunar-inflight-mc.kin-index` (18,432 B), `META-INF/lunar-inflight-mc.modules` (47 module names: `eventchat`, `eventrender`, `featureapollo`, `featurecosmetics`, `featureemotes`, `featurehypixel`, `featurehypixelserverrule`, `libbridgeimpl`, `libcore`, `libui`, `libwebos`, ...), and per-module `scope.txt` class lists (e.g. `featurehypixel/scope.txt` = `com/moonsworth/lunar/hypixel/` + 4 obf classes; `featurecosmetics/scope.txt` 6,657 B; `libbridgeimpl/scope.txt` 296,664 B).

This is **the current build's own obf->deobf map** shipped for debugging/stack-trace deobfuscation. Parsing `.kin` ourselves (format above) in `ojbs-decomp` gives accurate Lunar class/member names for the user's installed jar, with no third-party code reuse and no GPL entanglement. Pair it with `lunar-client-names.tsv` (readable `com.lunarclient.*` names) as a lookup only.

### 3.4 Other mapping release: Lunar-Mapping-Project

- MIT repo; releases: `a397868` ("Mappings for 1.8.9-a397868/master", asset `mappings.tiny`), `93d4dd4/master` (assets `sacred-mappings.tiny`), `genesis/2.22.25-2632` (asset `mappings.tiny`, 7,298,397 B, published 2026-08-04). README says: "Pretty much complete" for 93d4dd4, "Dirty" for 1.8.9-a397868; migration to newer builds via Matcher in progress; License MIT.
- Downloaded `genesis/2.22.25-2632/mappings.tiny`: header `tiny 2 0 obfuscated deobfuscated`, 66,554 lines, 4,072 classes; e.g. `c com/google/errorprone/annotations/Modifier ...`; contains Lunar obf class names and named members. **Does not map to MCP/Mojang names**; targets build 2.22.25-2632 (different from our local 2.23.41-2651 - names regenerate per build per LCR, so expect ~0 usable overlap with the local jar; only useful for 93d4dd4/2.22.25-era artifacts or as a naming reference).

### 3.5 OpenLunar (Codeberg, MIT)

- Root: `README.md`, `LICENSE` (MIT, "covers this repository's own bootstrap/integration code only"), `bootstrap/`, `docs/{telemetry,anticheat,cosmetics}.md`, `research/{CosmeticForgeryAgent.java, OutfitHook.java, OutfitSendHook.java, REPRODUCING.md, cosmetics-map.md}`, `runtime/`, `tools/`, `releases/`, `.woodpecker/`.
- Approach: never bundles vendor jars; downloads original Lunar client + runtime + Bun with checksum verification on the user's machine; supports Prism zip / Modrinth `.mrpack` / CurseForge zip; MIT bootstrap mod (Forge tweaker for 1.8.9, Fabric preLaunch for modern).
- README "Server-visible client protocol" (read from `lunar.jar` bytecode): **client brand not overridden - 1.8 game jar keeps vanilla brand** ("No `ClientBrandRetriever` or brand-writer class exists in `lunar.jar`"); `lunar:apollo` registered on join + `PlayerHandshakeMessage{lunarClientVersion, minecraftVersion, installedMods, embeddedCheckoutSupport}` is what Apollo servers detect; legacy `lunarclient:pm` present in two classes; other `lunar:*` strings (`lunar:emotes`, `lunar:sound`, `lunar:dynamic`) are asset keys, not plugin channels; all websocket traffic goes to Lunar endpoints, not the MC server.
- `docs/anticheat.md`: Lunar ships no client-side anti-cheat (no JVMTI agent/scanner/driver); Apollo is server integration (no file hashing, no ban pathway); enforcement is server plugins (Watchdog-class). Caveat: analysis of Lunar v2.23.19 / protocol 3.7.37; later builds may differ.
- `docs/cosmetics.md`: cosmetic state rides authenticated websocket `cosmetic/v2` service (`LoginResponse.ownedCosmetics`, `PlayerCosmeticsPushV2`, `RefreshCosmeticsPush`, `Outfit`/`OutfitTree`, `EquipCosmeticRequest`/`EquipCondition`, visibility/favorites/Plus color); ownership/expiry/outfits server-adjudicated; live validation table says local forgery is self-visible only; **no bypass implemented**.
- `research/cosmetics-map.md`, `CosmeticForgeryAgent.java` (reflective local agent) - behavioural reference for the WebSocket service surface (MIT).
- Relevant launcher notes from commits (2026-11-21):
  - `40c08e15`: on Windows 11, `windowsHide:true` (`CREATE_NO_WINDOW`/`SW_HIDE`) **suppressed LWJGL 2's window** (game initialised but display never presented); vanilla Lunar launcher does not set that flag. **Our `crates/ojbs-launch/src/gui/worker.rs:916` spawns java with `creation_flags(CREATE_NO_WINDOW)` - verify the game window shows on Windows 11.**
  - `587e51f9`: Lunar's launcher embeds `NvOptimusEnablement=1`; Prism-spawned `javaw.exe` falls back to iGPU; runtime equivalent is env `SHIM_MCCOMPAT=0x800000001` (set in child env on Windows for Optimus laptops). Candidate opt-in setting in our launcher.
  - `ad23021b`: Windows junction removal needs `recursive:true` (rmdir fallback).

### 3.6 Moonlight (Forge 1.8.9 spoof mod, GPL-3.0 - reference only, do not copy code)

Key files inspected: `Moonlight.java`, `apollo/{ApolloHandler,ApolloMessageHandler,ModStatusGenerator}.java`, `peers/WSClient.java`, `version/VersionFetcher.java`, `platform/mixin/.../{NetworkDispatcherMixin,NetHandlerPlayClientMixin}.java`.

- Client brand string: `"lunarclient:" + lunarVersion` (single string; no suffix).
- `REGISTER` payload (NUL-separated UTF-8) in `ApolloHandler.registerChannels`: `lunar:apollo \0 apollo:json \0 lunarclient:pm \0 badlion:timers \0 transfer:channel`.
- Sends `PlayerHandshakeMessage` immediately on `ClientConnectedToServerEvent` (non-singleplayer): `MinecraftVersion.enum("v1_8")`, `LunarClientVersion{git_branch:"master", git_commit:<fullHash>, semver:"v"+version}`, `EmbeddedCheckoutSupport.EMBEDDED_CHECKOUT_SUPPORT_WINDOW`, `mod_status` map of ~40 dotted keys (`cooldowns.enabled`, `hitbox.enabled`, `waypoints.enabled`, ...) derived from UUID+seed (claims "only non-default values, matching Lunar Client behavior").
- Handles inbound `lunar:apollo` (protobuf `Any`) and `apollo:json` in `NetHandlerPlayClientMixin`; `ApolloMessageHandler` handles `OverrideConfigurableSettingsMessage`, `TransferRequest`/`PingRequest` (sends responses).
- `NetworkDispatcherMixin`: aborts Forge FML handshake as `"VANILLA"` when it sees `FML|HS`/`FML|MP` (hides Forge from servers; note self-described educational/compatibility).
- `VersionFetcher`: POST `https://api.lunarclientprod.com/launcher/launch` with `{hwid:"0", hwid_private:"0", os, arch, launcher_version:"3.3.3", version:"1.8.9", branch:"master", launch_type:"OFFLINE", installation_id:<uuid>, os_release, module:"lunar"}`, UA `LunarClient/3.3.3`; reads `launchTypeData.artifacts[name=lunar.jar].url`, then reads `lunarBuildData.txt` from the jar to cache `lunarVersion`/`fullGitHash`. (Behavioral note only - we do not need to download Lunar's jar.)
- `WSClient`: connects `wss://websocket.lunarclientprod.com/game` with JWT, services `lunarclient.websocket.cosmetic.v2.CosmeticService` and `heartbeat.v1.HeartbeatService` for peer detection.

### 3.7 What we can legitimately use (licensing/provenance)

| Use | Source | Allowed? | Conditions |
|---|---|---|---|
| Behavioral reference: module layout, class responsibilities, Apollo/WS service surface, event names | LCR / Lopesnextgen, OpenLunar docs, Moonlight, Apollo repo | **Yes** (facts/ideas) | Do not copy expression/code; LCR source & Moonlight are GPL-3 and derived from Moonsworth code - treat as read-only research |
| Class-name maps for Lunar 1.8.9 | **Local `.kin`** (own parse), `lunar-client-names.tsv` (facts), `Lunar-Mapping-Project` (MIT release), Feather for MC | **Yes** | Prefer local `.kin` + own parser; if copying LMP `mappings.tiny` into repo keep MIT notice; LCR TSV maps are GPL-3 original work -> reference only unless GPL-compatible release |
| Code reuse | OpenLunar bootstrap/runtime code (MIT) | Yes, with MIT notice | Only their own code, not vendor jars |
| Assets / textures / models / Lunar lang files | LCR `libs/lunar-assets`, `src/main/resources`, local `.lunarclient` | **No redistribution** | Own original assets only (per 00-synthesis); local read for personal rendering only |
| Decompiled Lunar sources / bundled jars | LCR `src/main`, `libs/` | **No** | Proprietary Moonsworth material; Terms review needed before any redistribution; use as reference only |

---

## 4. Server detection and compatibility intel

### 4.1 Client brand (official)

`[DOC]` <https://lunarclient.dev/client-brand>:
- "The client brand is sent as a comma-delimited list of identifiers. For example: `lunarclient:<VERSION>,fabric`. The first identifier is always `lunarclient:<VERSION>`..."
- **Format change:** "As of 1st December 2025, the client brand was sent as a single string (`lunarclient:<VERSION>`)."
- Version format: "Most, but not all, users will have a version in the format `v<MAJOR>.<MINOR>.<PATCH>-<RELEASE YEAR><RELEASE WEEK>`" (example `v2.12.0-2349` = v2.12.0, 49th week of 2023; no guarantees; visible in F3/window title too).
- Explicit warning: "This is not a cryptographically secure detection method. Malicious clients can spoof the client brand sent to the server."
- Discord with OpenLunar: OpenLunar README says the 1.8.9 game jar keeps the **vanilla** brand (no `ClientBrandRetriever`/brand-writer class in `lunar.jar`). Possibly 1.8.9 differs from modern, or the brand is written by another layer. **Probe P0b:** join a local server with real Lunar 1.8.9 and print `MC|Brand` contents. Do not rely on brand for identity or for detection; do not spoof by default.

### 4.2 Plugin channels / Apollo detection & REGISTER requirements

Official docs + source (already detailed in `01-protocol-dossier.md` and `03-apollo-protos.md`; re-verified here):

- **Canonical channel:** `lunar:apollo` (binary `google.protobuf.Any`). Server (Bukkit/Spigot/Paper) must register **outgoing and incoming** `lunar:apollo`; detect via `PlayerRegisterChannelEvent` where `event.getChannel().equalsIgnoreCase("lunar:apollo")`. Example: <https://lunarclient.dev/apollo/developers/lightweight/protobuf/player-detection>.
- On `PlayerRegisterChannelEvent("lunar:apollo")` the example enables modules (`ProtobufPacketUtil.enableModules(player)` = `OverrideConfigurableSettingsMessage`) and sends `UpdatePlayerWorldMessage{world}`; also re-send world on `PlayerChangedWorldEvent`.
- **`apollo:json`:** JSON mode "uses a different plugin channel for sending and receiving packets, which is `apollo:json`, while still using the `lunar:apollo` for player detection"; example listener registers incoming `lunar:apollo` (empty handler) plus incoming/outgoing `apollo:json` (`03` §1.1, docs lightweight/json).
- **Do not send on join:** `[DOC]` <https://lunarclient.dev/apollo/developers/general>: "Do **not** rely on the `PlayerJoinEvent` as the moment to send Apollo module packets... client has often not completed the Apollo registration handshake yet... Listen for `ApolloRegisterPlayerEvent` instead."
- **Client REGISTER payload:** vanilla `REGISTER` custom payload is a NUL-separated channel list (`\0`). Community [PUB] `PluginChannelRegistry` + dossier: client knows `lunar:apollo`, `apollo:json`, `lunarclient:pm` (+ `badlion:timers`); Moonlight sends `lunar:apollo\0apollo:json\0lunarclient:pm\0badlion:timers\0transfer:channel`. Our chosen payload `lunar:apollo\0apollo:json\0lunarclient:pm` remains right; probe P0 checks exact real bytes.
- **Handshake:** client sends `PlayerHandshakeMessage` (C->S, binary `Any` on `lunar:apollo`) after registration. `MinecraftVersion` enum names in docs/events: `V1_7, V1_8, V1_9, ...`; proto field is `string enum = 1`. Moonlight sends lowercase `"v1_8"`; report 01 wrote `v1_8_9`. **Probe P0c:** confirm the exact string the current client sends (try `v1_8` first; accept `V1_8`/`v1_8_9` in decoder).
- **Channel reply rule:** reply on whichever channel the server's last Apollo packet arrived on (`apollo:json` -> JSON replies; else binary `lunar:apollo`).
- **REGISTER trigger in 2026 client (`[PUB]`):** server REGISTER containing `lunar:apollo`, `apollo:json` **or** `lunarclient:pm` triggers Apollo handshake (`PluginMessageHandler.method5`); Apollo's own server listener only reacts to `lunar:apollo`.
- Legacy `lunarclient:pm` is pre-Apollo, still registered; no active public server should depend on it for Apollo modules. `emote_broadcast` (id 26) is deprecated/unhandled by modern clients (probe only).

### 4.3 Hypixel policy & Watchdog context

- `[DOC]` **Hypixel Allowed Modifications** <https://support.hypixel.net/hc/en-us/articles/6472550754962-Hypixel-Allowed-Modifications> (page dated 2023-02-03, footer (c) 2026). Allowed categories: Client Performance Improvement, Aesthetic (no block-property/perspective changes), **Cosmetic HUD** ("without adding extra information which would normally be unavailable to the player... armor and status effects... are permitted, while **mini-maps, other player health/armor indicators, player distance/range, etc. are not**"), Brightness & Gamma. Disallowed: "any modification which provides any significant advantage... anything which automates any player gameplay action is strictly disallowed... auto/burst clicking... **auto-sprint**, and aim assists. Finally, **modifications that alter the way in which your Minecraft client interacts with and communicates with our server are also strictly disallowed**, even if they otherwise fall into an allowed category... strictly client-side only". Clients/mod packs: "Badlion Client, Lunar Client, etc. ... permitted, provided the included modifications are permitted on our server by themselves... make sure that any disallowed modifications can be fully disabled. In some cases... we may forcefully disable disallowed modifications."
- `[DOC]` **Watchdog** <https://support.hypixel.net/hc/en-us/articles/360019613300-About-the-Hypixel-Watchdog-System> (updated 2026-11-06): server-side cheat detection ("irregularities from a vanilla client or improbable behavior"); ban categories include "A mod you were running was sending irregular data to the server"; "If the modification is still running but you are not using its features, you are still at risk"; "Watchdog is entirely server side"; "recommend a 100% vanilla client when possible".
- `[DOC]` Lunar's own articles: <https://www.lunarclient.com/news/is-lunar-client-an-approved-mod-on-hypixel-network> (2023-02-03; Lunar approved; "Mods that aren't fully approved by the Hypixel Network will be locked and completely disabled while playing on the server") and <https://www.lunarclient.com/news/lunar-client-x-hypixel-network> (2023-05-08, added to Allowed Modifications + Creator Program).
- **What ojbs must keep vanilla to stay safe on Hypixel:**
  1. Never modify, delay, duplicate or cancel vanilla outgoing packets (movement, combat, inventory, chat, digging/use). Packet-enrichment/Apollo only when an Apollo server explicitly engages us; **on `*.hypixel.net` disable Apollo registration/handshake and legacy `lunarclient:pm`** (Hypixel does not run Apollo; Lunar's Apollo advertisement on Hypixel is not needed for allowed mods) - keep behind config default-off for Hypixel.
  2. No automation modules at all in a Hypixel-safe profile: no auto-clicker/macros, no auto-sprint/toggle-sprint-on-move (toggle sneak is also movement-altering), no auto-GG/auto-text commands unless user opts in and accepts risk (Lunar has AutoTextHotkey but Hypixel disallows macros).
  3. Lock advantage/ESP-like features on Hypixel: X-ray/staff mods, hitbox/ESP, mini-map entity dots, "other player health/armor/distance" (explicitly disallowed), invisible-entity display, reach/velocity modifications (a read-only Reach Display is informational local math; Lunar ships it, but safest default off on Hypixel).
  4. Keep brand vanilla (do not spoof `lunarclient:...` by default); only expose a clearly labelled "spoof Lunar brand" toggle for non-Hypixel servers, never auto-enabled.
  5. Don't send FML handshake (our agent is JVMTI/JNI on vanilla, no Forge handshake exists - good), don't register unknown plugin channels beyond the three Lunar ones, and only when Apollo enabled.
  6. UI-only HUD modules (FPS, CPS, coordinates, armor/potion status, keystrokes, clock, ping, day counter, memory, server address, playtime) are within Hypixel categories. Scoreboard/tab parsing is local reading of server-sent data (allowed; avoid adding hidden info).

### 4.4 Common server anti-cheat / client-detection patterns (for awareness)

| Signal | How servers use it | ojbs implication |
|---|---|---|
| `MC|Brand` (`C17PacketCustomPayload("MC|Brand")` in 1.8.9) | Brand prefix checks (`lunarclient:`, `fabric`, `forge`, `vanilla`), rank perks, logging, some anti-cheat heuristics | Leave vanilla; if spoofing for Apollo servers, emit plain `lunarclient:<ver>` only |
| Plugin channel `REGISTER` list | Apollo/Bukkit `PlayerRegisterChannelEvent`; servers may log registered channels (Apollo, Badlion timers, `lunarclient:pm`, custom mods) | Register only needed channels; minimal set for Apollo |
| Apollo handshake (`PlayerHandshakeMessage`) | Apollo plugins gate features on `hasSupport`/`ApolloRegisterPlayerEvent`; can read declared `installed_mods`/`mod_status` | Send real version fields matching `lunarBuildData.txt` style or honest ojbs version; don't fake mod_status unless required |
| Legacy `lunarclient:pm` messages | Old Lunar-only plugins; some anti-cheats flag unexpected custom payload channels | Only register when Apollo enabled; don't spam |
| Forge/FML handshake (`FML|HS`, `FML|MP`) | Servers detect Forge mods; Moonlight aborts as VANILLA | Our vanilla+agent setup already looks vanilla at protocol level - keep it that way |
| Movement/combat packet statistics | Watchdog/Grim/Matrix/Vulcan/Verus-class checks: reach, velocity, autoclicker CPS patterns, rotations, invalid sprint/sneak, timer; "irregular data" | Never synthesize/adjust those packets; all read-only HUD math |
| Mod-list fingerprints via chat/commands or brand | Some servers auto-run detection plugins; banned-mod lists | No client fingerprint; agent stays passive |

---

## 5. Hypixel & Mojang data APIs for legacy mods

### 5.1 Live probes (2026-12-18 ~00:55 UTC, this machine)

| Endpoint | Status | Notes |
|---|---|---|
| `GET https://sessionserver.mojang.com/session/minecraft/profile/069a79f444e94726a5befca90e38aaf5` | **200** (531 B, JSON) | Profile + base64 `textures` property; add `?unsigned=false` for signature |
| `GET https://api.minecraftservices.com/minecraft/profile/lookup/name/Notch` | **200** (67 B) | `{"id":"069a...","name":"Notch"}` |
| `GET https://api.mojang.com/users/profiles/minecraft/Notch` | **200** (67 B) | Works today; docs warn occasional random 403 |
| `GET https://playerdb.co/api/player/minecraft/Notch` | **200** (1,613 B) | `{"code":"player.found","data":{"player":{"meta":{"cached_at":...},"username":"Notch","id":"069a79f4-...","raw_id":"069a...","avatar":"https://crafthead.net/avatar/..."}},"success":true}` |
| `GET https://api.ashcon.app/mojang/v2/user/Notch` | **429** (JSON) | **EOL notice** (Electroid/mojang-api issue #85, 2025-06-09): API turned off **June 23, 2025**; all `api.ashcon.app/mojang/*` endpoints unreachable/dead. Do not use. |
| `GET https://api.hypixel.net/v2/counts` (no key) | **400** `{"success":false,"cause":"Missing API-Key header"}` | All v2 endpoints need `API-Key` header except documented keyless set below |
| `GET https://api.hypixel.net/v2/player?uuid=...` (no key) | **400** same | |
| `GET https://servermappings.lunarclientcdn.com/servers.json` | **200** (5,136,924 B, JSON) | 1,499 server entries |
| `GET https://mc-heads.net/avatar/Notch/64` | **200** (337 B PNG) | Render fallback |
| `GET https://crafthead.net/helm/069a79f444e94726a5befca90e38aaf5` | **200** (1,219 B PNG) | Render fallback |

### 5.2 Hypixel Public API v2

- Base `https://api.hypixel.net`; official docs <https://api.hypixel.net/> / dashboard <https://developer.hypixel.net>; auth header **`API-Key`** (query `key` deprecated since 2023; `/key` endpoint removed 2023-08-14).
- Rate limit: keys limited **per 5-minute interval** (default **300 req / 5 min = 60/min** for dashboard Personal/Development keys; Production same default, increase on approval; burst cap 200 req/s or 5% of limit). Headers on keyed endpoints: `RateLimit-Limit` (per-minute limit), `RateLimit-Remaining`, `RateLimit-Reset` (seconds to next minute). Sources: <https://api.hypixel.net/>, Hypixel forum announcement 2023-06-13 <https://hypixel.net/threads/hypixel-developer-dashboard-public-api-changes-june-2023.5364455/>, policy page.
- **Keyless endpoints (documented in policy, designed for continuous polling):** `/v2/boosters`, `/v2/counts`, `/v2/leaderboards`, `/v2/punishmentstats`, `/v2/skyblock/news`, `/v2/housing/active`.
- **Policy red lines** (`[DOC]` <https://developer.hypixel.net/policies/>, last updated 2026-11-18):
  - "Do not share your API key with 3rd parties, such as entering them into a website or a mod. This applies to any publicly available mod, regardless of it being allowed on the Hypixel Server."
  - "Do not include your API key in your code, especially if you plan to distribute a binary or have the code available publicly."
  - "Projects should utilize caching... For example, **if you have a mod that requests the level of players in a lobby, you should implement caching that expires either hours, or even days later.**"
  - No proxying the API to third-party developers; no de-anonymizing nicked players; no tracking specific players; no session tracking/continuous stat polling; projects using authenticated endpoints must be registered as an application; developer keys expire; no multiple keys to bypass limits; game-integrity clause (no unfair advantage).
  - Dashboard create page: "API Keys are not intended to be used and shared with 3rd party mods or services, we will not grant applications for this purpose."
- **Verdict for late-stage mods:** do **not** build a public levelhead/stats module that depends on a bundled or user-entered Hypixel API key - it conflicts with Hypixel's policy for public mods and breaks when developer keys expire. Feasible alternatives:
  1. Keyless endpoints only (e.g. `/v2/counts` for player count, `/v2/leaderboards`) with 5+ minute cache.
  2. Parse what the server already sends: scoreboard/tab list/chat (Hypixel displays level/rank prefixes in tab; Bedwars/SkyWars stats on scoreboard) - stays vanilla and no key.
  3. Optional, off-by-default "user's own API key" mode is still discouraged by the policy text above; if added at all, keep key DPAPI-encrypted in `%APPDATA%\ojbs`, never in repo/logs, hard-rate-limit per minute using `RateLimit-*` headers.
- Local Lunar install: **no Hypixel API cache or stats data** under `%USERPROFILE%\.lunarclient`. Found only per-mod UI config files: `settings\game\Default\mods\HYPIXEL_BEDWARS.json` (349 B: panelIndex 7, child HUD entries), `HYPIXEL_MOD.json` (92 B: `HYPIXEL_TPS`), `HYPIXEL_STATS.json` (279 B: `HYPIXEL_STATS_{BEDWARS,SKYWARS,DUELS,MURDER_MYSTERY}`), `HORSE_STATS.json` (46 B); `mods.json` has `HYPIXEL_BEDWARS`, `HYPIXEL_MOD`, `HYPIXEL_STATS`, `HORSE_STATS`, `TEAM_VIEW`, `3D_SKINS`, `NICK_HIDER` (no `LEVELHEAD`/`LEVEL_HEAD` entry on this install). 25 game icons: `textures\assets\lunar\icons\hypixel\*.webp` (bedwars, skywars, duels, murder_mystery, arcade, arena, ...). `settings\game\saved_skins.json` (594 B) maps texture URL -> `{"type":"slim|classic","name":...}`.

### 5.3 Mojang APIs

`[DOC]` Minecraft Wiki Mojang API (last edited 2026-12-08) <https://minecraft.wiki/w/Mojang_API>; wiki.vg mirror <https://wiki.vg/Mojang_API>.

| Purpose | Endpoint | Notes |
|---|---|---|
| Name -> UUID | `GET https://api.minecraftservices.com/minecraft/profile/lookup/name/<name>` (also `api.mojang.com/minecraft/profile/lookup/name/<name>`, legacy `api.mojang.com/users/profiles/minecraft/<name>`) | legacy endpoint occasionally random 403; response `{id (32 hex), name, legacy?, demo?}`; 404 if missing |
| UUID -> name | `GET https://api.minecraftservices.com/minecraft/profile/lookup/<uuid>` | |
| Bulk names (<=10) | `POST https://api.minecraftservices.com/minecraft/profile/lookup/bulk/byname` (also `POST https://api.mojang.com/profiles/minecraft`) | JSON array of up to 10 names; absent names omitted (no nulls); 400 if >10 |
| Profile + skin/cape | `GET https://sessionserver.mojang.com/session/minecraft/profile/<uuid>[?unsigned=false]` | `properties[name=textures].value` base64 JSON -> `textures.SKIN.url`, optional `metadata.model` ("slim"), `CAPE.url`; `signature` only with `unsigned=false`; 204 if no player; rate limit ~200 req/2 min (wiki) / ~400 req/10 s (apis.io unverified) |
| Own profile + all skins | `GET https://api.minecraftservices.com/minecraft/profile` (Bearer MC token) | `skins[]` with `state` ACTIVE/INACTIVE, `url`, `variant` CLASSIC/SLIM |
| Name history | **removed 2022-09-13** (`api.mojang.com/user/profiles/<uuid>/names`) | no official replacement |
| Rate limits | Most API per-IP **200 req / 2 min** (wiki; IPv6 bucketed /40 per wiki, /56 per another source); lookup endpoints got "experimental rate limits" 2025-01-15; cache aggressively; 429 handling + backoff | |

Verdict: for skins/names in Rust use `ureq` + `serde_json` with disk cache (`%APPDATA%\ojbs\player-cache.json`, TTL 24 h, negative cache 5 min, 429 backoff), prefer `sessionserver` for texture resolve (already the canonical source) and PlayerDB as fallback.

### 5.4 Fallbacks

- **PlayerDB** <https://playerdb.co/api/player/minecraft/{name|uuid}>: free, no key, JSON `{success, code, data.player{username,id,raw_id,avatar,meta.cached_at}}`; Cloudflare Workers; powers Crafthead; "generous" rate limits but cache anyway. Open source under Nodecraft (`playerdb`/`crafthead`).
- **mc-heads.net**: `/avatar/{name|uuid}/{size}`, `/head/...`, `/body/...`, `/skin/{uuid}` (PNG; live 200).
- **Crafthead** `https://crafthead.net/helm/{uuid}` (avatar), `/bust/{uuid}`, etc. (live 200).
- **Crafatar** `https://crafatar.com/{avatars|renders|skins}/{uuid}` (soft rate limit, cache hard) - not probed today.
- **Ashcon**: dead since 2025-06-23 (429 live) - remove from any plan.
- Hypixel keyless endpoints above; Hypixel proxy services (e.g. Slothpixel-like) are not official and out of scope.

### 5.5 Lunar ServerMappings (launcher Servers tab)

- Repo `[GH]` <https://github.com/LunarClient/ServerMappings> (MIT, 219 stars, pushed 2026-12-17): `servers/*.json` (1,000 dir entries in API listing, truncated), `inactive.json`, `metadata.schema.json`, `docs/`.
- CDN `[DOC]` <https://lunarclient.dev/server-mappings/using-servermappings>: "You are free to use this data for anything you wish. As long as it abides by our terms of service." Static dump at **`https://servermappings.lunarclientcdn.com`**:
  - `servers.json` - all servers + `enriched`, `inactive` flags.
  - `logos/<id>.png`, `backgrounds/<id>.png`, `banners/<id>.png`, `banners/<id>.json` (banner frame animation timings); `.webp` variants by swapping extension.
- Live `servers.json` `[LIVE]`: **5,136,924 B, 1,499 entries**. Example object fields (`1hour1life`): `id`, `name`, `website`, `description`, `addresses[]`, `primaryAddress`, `primaryColor`, `secondaryColor`, `minecraftVersions[]`, `primaryMinecraftVersion`, `crossplay`, `primaryRegion`, `regions[]`, `primaryLanguage`, `languages[]`, `gameTypes[]`, `primaryGameType`, `socials{}`, `inactive`, `enriched`, `images{logo, logo-256, logo-128, logo-64, logo-32, background, background-720, background-480}` (CDN image-resize URLs), `localizedDescriptions{es-ES,de-DE,pl-PL,tr-TR,it-IT,nl-NL,ja-JP,vi-VN,hu-HU,cs-CZ,el-GR,ru-RU,da-DK,ko-KR,ro-RO,no-NO,pt-BR,zh-CN}`.
- Deep link `[DOC]` <https://lunarclient.dev/deep-links/play>: `lunarclient://play?serverId=<ServerMappings id>` **or** `?serverAddress=<host>&serverPort=<port>` (default 25565); `forceRecommendedVersion` (default false) switches to recommended version if determinable; serverId requires ServerMappings lookup; SRV records supported.
- Verdict: adopt for launcher Servers tab - fetch once, cache 24 h under `%APPDATA%\ojbs\servermappings.json` (5.1 MB is large; store trimmed fields + only needed images, lazy-load logos), filter `inactive=false`, map `primaryAddress` -> id for tile launches and optional `ojbs://play?serverId=` handling. Serve images via CDN (not bundled; PNG/WEBP decode handled by WIC for PNG or our decoder for WebP).

---

## 6. Packaging / updater / release engineering

### 6.1 Machine state (read-only)

| Item | Finding |
|---|---|
| Cargo registry | 107 crates extracted (`%USERPROFILE%\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f`); **no** `semver`, `self_update`, `zip`, `sha2`, `minisign-verify`, `ed25519-dalek`, `single-instance`, `winreg`, `windows-registry`, `tempfile`, `chrono`, `time`, `aes`, `hmac`. Cached relevant: `ureq 2.12.1`, `rustls 0.23.49` (+`ring 0.17.14`, `webpki-roots`), `flate2 1.1.11`, `crc32fast 1.5.6`, `zlib-rs 0.6.10`, `serde/serde_json`, `windows 0.58.0`, `windows-sys 0.61.2/0.52.0/0.45.0`, `zeroize 1.9.2`, `uuid 1.29.3`, `base64 0.22.1`, `walkdir`, `same-file`, `log`, `thiserror`, `smallvec`, `fontdue`, `ttf-parser`. |
| Workspace lock | `Cargo.lock` contains `ring`, `flate2`, `crc32fast`, `windows`, `windows-sys`, `ureq`, `serde*`, `zeroize`, `uuid`, `base64` already. |
| Windows tooling | `iscc` (Inno Setup) **not found**, `makensis` (NSIS) **not found**, `candle`/`light`/`heat` (WiX) **not found**, `7z` not found, `dotnet` present, `winget` **v1.30.320** present, `git` present, `signtool.exe` present at `C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64\signtool.exe`. No `java` on PATH (JDK 21 lives at `C:\Users\jpzan\tools\jdk-21.0.12.1+1`). |
| Code-signing identity | `Cert:\CurrentUser\My` has **`CN=rbx-bench local signing`**, HasPrivateKey=true, EKU **Code Signing**, valid to **2036-12-15**, thumbprint `59B0B54D44F9FC468F381A58D900B0B978DDD75F` - a self-signed/local cert (not publicly trusted). No other certs. |
| Lunar install | `%LOCALAPPDATA%\Programs\Lunar Client\Lunar Client.exe` (248 MB Electron) + `Uninstall Lunar Client.exe` (Squirrel-style per-user install). |
| Lunar protocol registration | `HKCU\Software\Classes\lunarclient`: default `URL:lunarclient`, `URL Protocol` = **empty string**. `HKCU\Software\Classes\lunarclient\shell\open\command` = `"C:\Users\jpzan\AppData\Local\Programs\Lunar Client\Lunar Client.exe" -- "%1"`. Also `HKCU\Software\Classes\LunarClient.mrpack` and `Lunar Client Pack` (file associations). No HKLM entry. |
| Repo release bits | No CI workflows, no installer scripts; only script outside target/research is `java/ojbs-helper/build.ps1` (compiles Java 8 major-52 classes to `java/ojbs-helper/out/`; `OjbsHelper.class` 5,586 B, `OjbsScreen.class` 3,018 B, `ojbs/ingame/Boot*.class` present). `target\release` currently only has old `ojbs-accounts.exe` (2.77 MB) and `ojbs-hud.exe` (614 KB). |
| Launcher GUI state | `crates/ojbs-launch/src/gui/config.rs` already has `auto_update: bool`, `update_channel: String`, window size; `win32.rs` uses `windows 0.58` features listed in `ojbs-launch/Cargo.toml`: `Win32_Foundation`, `Graphics_Gdi`, `Graphics_Dwm`, `System_DataExchange`, `System_LibraryLoader`, `System_Memory`, `System_Ole`, `UI_HiDpi`, `UI_Input_KeyboardAndMouse`, `UI_Shell`, `UI_WindowsAndMessaging`. **No `CreateMutexW` single-instance code yet** (grep found none). `gui/worker.rs:916` spawns game with `creation_flags(CREATE_NO_WINDOW)` (`0x0800_0000`, constant line 42). |
| Logs | Launcher logs under `%APPDATA%\ojbs\logs\` (planned: `launcher-YYYYMMDD-HHMMSS.log`, `game-...log`); Lunar has `.lunarclient\logs\launcher\*.log` (main/auth/updater/window/gameipc/assetserver/...) and `profiles\1.8\logs\latest.log` + `*.log.gz` + `session-*.jsonl`. |

### 6.2 Crates relevant to updater/packaging (crates.io, 2026-12)

| Crate | Latest | License | Size | Deps | Offline verdict |
|---|---|---|---|---|---|
| `semver` | 1.0.28 | MIT OR Apache-2.0 | `.crate` 33,064 B | optional `serde`/`serde_core` only | **Trivially vendorable** if semver compare wanted; or write own `major.minor.patch+build` compare (~40 lines). |
| `self_update` | 1.4.0 | per crates.io (MIT) | large | pulls `reqwest`/`zip`/`semver`/`indicatif`/... almost none cached | **Reject** - vendoring cost huge; we already have `ureq`+`rustls`. |
| `zip` | 9.9.0 | per crates.io (MIT) | large deps: `constant_time_eq`, `crc32fast`*, `getrandom 0.4`*, `indexmap`*, `memchr`*, `typed-path`, `windows-sys`*, `zeroize`*, plus optional flate2* | `indexmap`, `typed-path`, `constant_time_eq`, `getrandom 0.4`? (`getrandom 0.4.4` and `zeroize` are cached; `indexmap`/`typed-path` are not) | Avoid; use existing `flate2` + per-file manifest or plain directory swap. |
| `sha2` | 0.11.3 | MIT/Apache | small | `digest` etc. not cached | Avoid; `ring` is already locked (SHA-256 via `ring::digest`) or add ~80-line `sha256.rs` beside existing `crates/ojbs-launch/src/sha1.rs`. |
| `minisign-verify` | 0.3.2 | per crates.io (ISC/MIT) | small, **no external deps** | Ed25519/SLH-DSA manifest signatures | Optional vendoring if signed manifests wanted later. |
| `single-instance` / `winreg` / `windows-registry` | 0.3.3 / 0.56.0 / 0.101.0 | per crates.io | not cached | - | Not needed: use cached `windows 0.58` features. |

`windows 0.58` features needed for the plan below and **all present in the cached crate** per report 04 §1.4: `Win32_System_Threading` (`CreateMutexW`), `Win32_System_Registry` (`RegCreateKeyExW`/`RegSetValueExW`), `Win32_System_Diagnostics_Debug` (`MiniDumpWriteDump`), `Win32_System_SystemInformation` (`GlobalMemoryStatusEx`), `Win32_Globalization`, `Win32_UI_Shell` (already), `Win32_System_DataExchange` (already; `COPYDATASTRUCT`). Adding a feature name to `ojbs-launch/Cargo.toml` needs no network and no new crate.

### 6.3 Recommended late-stage release plan

1. **Binary set & portable ZIP (primary artifact, works offline):**
   `ojbs-<version>-win64.zip` containing:
   - `ojbs-launch-gui.exe` (launcher; optionally also `ojbs.exe` alias), `ojbs-launch.exe` (CLI), `ojbs_agent.dll` (JVMTI agent), `ojbs-hud.exe`, `ojbs-cosmetics.exe`, `ojbs-decomp.exe` (optional dev tool - exclude from release if undesired),
   - `helper/ojbs-helper.jar` (pack `java/ojbs-helper/out/**` with a zip writer; or ship the `.class` tree under `java/ojbs-helper/out/` and let the launcher resolve it; current launcher expects agent DLL + helper classes on classpath - confirm path in `launch.rs`),
   - `README.md`, `LICENSE`/`DISCLAIMER`, `THIRD-PARTY-NOTICES.txt` (image-webp, byteorder-lite, quick-error, Feather attr if any docs derive),
   - `SHA256SUMS.txt` generated at build (`Get-FileHash`).
   Build script (new `scripts/package.ps1`, to be added by release desk): `cargo build --release --offline`, run `java/ojbs-helper/build.ps1`, copy artifacts, compute hashes. No admin needed.
2. **Installer (optional, not blocking):** none of Inno/NSIS/WiX is installed. `winget` exists (v1.30.320) so `winget install JRSoftware.InnoSetup` can be done later by a human if a `.exe` installer is wanted; Inno per-user mode (`PrivilegesRequired=lowest`, `DefaultDirName={localappdata}\Programs\ojbs`) + `[Registry]` entries for `ojbs://` + `[UninstallRun]`. Until then, portable ZIP + a "Install protocol handler" button in Settings -> Game is enough.
3. **Deep linking (`ojbs://play`):** mirror Lunar's existing registration shape (verified locally):
   ```reg
   Windows Registry Editor Version 5.00

   [HKEY_CURRENT_USER\Software\Classes\ojbs]
   @="URL:ojbs"
   "URL Protocol"=""

   [HKEY_CURRENT_USER\Software\Classes\ojbs\shell\open\command]
   @="\"C:\\Users\\<user>\\AppData\\Local\\Programs\\ojbs\\ojbs-launch-gui.exe\" \"%1\""
   ```
   Write via `windows` crate `Win32_System_Registry` (`RegCreateKeyExW(HKEY_CURRENT_USER, ...)`, `RegSetValueExW`), quote the exe path, escape `%1` as `"%1"`; default key `URL:ojbs`, `URL Protocol` REG_SZ empty. Parser: `ojbs://play?serverId=&serverAddress=&serverPort=25565&forceRecommendedVersion=false` (same params as `lunarclient://play`); if URL arrives on cold start, handle after window init; if launcher already running, forward via single-instance channel. Avoid claiming `lunarclient://` (conflicts with real Lunar; optional opt-in only).
4. **Single instance + argument forwarding:** `CreateMutexW(None, false, w!("Local\\ojbs-launcher"))`; if `GetLastError() == ERROR_ALREADY_EXISTS`, locate existing window (`FindWindowW(w!("OjbsLauncher")...)` or a registered window message), send `WM_COPYDATA` (`COPYDATASTRUCT { cbData, lpData = UTF-16 args }`) via `SendMessageW`, then `AllowSetForegroundWindow`/exit. Add `Win32_System_Threading` feature. Note: mutex name should be per-user (`Local\`) so different Windows sessions can each run.
5. **Code signing:** local smoke test with the existing `CN=rbx-bench local signing` cert:
   `signtool sign /v /fd SHA256 /td SHA256 /tr http://timestamp.digicert.com /sha1 59B0B54D44F9FC468F381A58D900B0B978DDD75F target\release\ojbs-launch-gui.exe` (works only because cert is in CurrentUser\My with Code Signing EKU + private key; self-signed = untrusted on other machines, SmartScreen still warns). For public releases, acquire an OV/EV code-signing cert or use a cloud signing service (Azure Trusted Signing) - none present now; document in release checklist; sign launcher GUI, CLI, agent DLL, HUD exe; verify with `signtool verify /pa /v`.
6. **Crash logs:** add `std::panic::set_hook` in GUI/CLI writing `%APPDATA%\ojbs\logs\crash-<YYYYMMDD-HHMMSS>.log` with version, OS, args, panic payload, backtrace (`RUST_BACKTRACE=1`); prune to last 10; install a `SetUnhandledExceptionFilter` (or use `MiniDumpWriteDump` from `Win32_System_Diagnostics_Debug` + `dbghelp.dll` delay-load) for native crashes -> `crash-<ts>.dmp` next to log; keep the game log tee/rotation already in `worker.rs` (also preserve `latest.log` path in crash report). Do **not** rely on WER LocalDumps (HKLM, needs admin).
7. **Auto-update design (pure Win32, offline-friendly):**
   - Manifest: static HTTPS JSON `manifest.json` (GitHub Release asset or your CDN):
     `{ "version": "0.2.0", "channel": "stable", "min_launcher": "0.1.0", "notes": "...", "files": [ {"path":"ojbs-launch-gui.exe","size":123,"sha256":"..."}, ... ] }`; optionally `signature` (Ed25519 via vendored `minisign-verify` or detached `.sig` verified with `ring` Ed25519? ring doesn't do Ed25519 - minisign-verify is zero-dep; or pin SHA-256 and rely on TLS + signed GitHub release).
   - Check: on GUI start if `auto_update` (already in config) and channel matches; `ureq::get(url).timeout(...)`; compare `version` (own compare or vendored `semver 1.0.28`; compare major/minor/patch; ignore `v` prefix); on HTTP/parse error log + skip (never block launch).
   - Download: `.zip` not readable without a zip crate -> use per-file download (`files[].url`, `ureq`), or a single `.tar.gz`/`.gz` per file handled by cached `flate2` (e.g. `payload.tar.gz` - parse POSIX tar headers yourself ~120 lines, or ship raw files over HTTPS). Store under `%LOCALAPPDATA%\ojbs\staging\<version>\`; verify size + SHA-256 (own `sha256.rs` or `ring` already in lock).
   - Apply: Windows locks the running exe, so never self-overwrite in-process. Option A: spawn `ojbs-launch.exe --apply-update <staging> <install_dir> --wait-pid <gui_pid>`; helper waits for parent exit, copies files via `MoveFileExW(REPLACE_EXISTING)` keeping `.old` for one-step rollback, writes `update-state.json`, exits; GUI relaunches. Option B (if no helper CLI mode yet): on next start, before showing UI, if `staging\<ver>\.ready` exists apply with the same helper logic in CLI/gui startup. Never update while the game/agent is running (`worker` running state); defer to next start.
   - Update channels `stable`/`beta` already in config; allow disabling; show "Update available" only.
   - Reject: `self_update` (heavy deps), `zip` (uncached deps), in-place exe overwrite, unsigned manifest on HTTP, auto-restart mid-session.
8. **Release checklist (repeatable):** `cargo test --workspace`; `cargo build --release --offline`; helper `build.ps1` major-52 check; package; hash; sign (local or cert); smoke launch on this machine (verify LWJGL window shows despite `CREATE_NO_WINDOW`; see §3.5/§7); tag + upload ZIP + manifest + SHA256SUMS; update ROADMAP/README.

---

## 7. Other useful 1.8.9 references (clean-room notes)

| Reference | License | What it's good for | Clean-room / reuse verdict |
|---|---|---|---|
| **Ornithe Feather** `1.8.9+build.2` (`maven.ornithemc.net`, repo `OrnitheMC/feather`) | **CC0-1.0** | Class/method/field names, 13,472 param names, comments; `py feather.py mapMinecraftToNamed 1.8.9` / decompile tasks | Cleanest mapping source. Use for research; decompiled MC sources remain Mojang's (reference only). |
| **Legacy Yarn** `1.8.9+build.604` / `legacy-yarn 1.8.9+build.4` | **CC0-1.0** (`Legacy-Fabric/yarn`) | Yarn-style names cross-check | Same as above; superseded by Feather |
| **MCP stable_22** (`research/mcp`) | MCPBot export (reference only per SOURCES.md) | SRG `func_/field_` names + params; hook anchors; Apollo mod option keys | Keep as-is |
| **Minecraft Wiki / wiki.vg** protocol & Mojang API pages (e.g. <https://minecraft.wiki/w/Java_Edition_protocol>, <https://minecraft.wiki/w/Mojang_API>) | wiki content CC BY-NC-SA (facts freely citable) | Protocol 47 (1.8.x) packet ids/fields, plugin channels (`REGISTER`, `MC|Brand`), handshake flow, Mob/Player model facts | Facts are safe; rewrite prose; don't copy text |
| **PrismarineJS `minecraft-data`** `data/pc/1.8/` (`protocol.json`, `proto.yml`, `version.json`, blocks/items/entities...) | repo license not detected by GitHub API; package is conventionally MIT (verify `package.json` on master before vendoring) | Machine-readable protocol 47 schemas for reference; `node-minecraft-protocol` (BSD-3-Clause) | Reference/validate schemas; don't vendor until license file confirmed |
| **Azalea** (`azalea-rs/azalea`) | **MIT** | Rust protocol/client architecture, packet naming, auth flow; currently supports only latest (`26.4`, stable `1.21.11`), **no 1.8.9**; multi-version via `azalea-viaversion` proxy | Architecture reference only; not a 1.8.9 solution |
| **Forge 1.8.9** (`MinecraftForge/MinecraftForge`, branches `1.8`, `1.8.8`, **`1.8.9`**) | Forge LGPL-2.1 (GitHub API says NOASSERTION; `NOTICE.md` in LCR lists LGPL-2.1) | Forge patch files show exact vanilla call sites/semantics for `RenderPlayer`, `ModelPlayer`, `ResourceLocation`, texture loading, `GuiScreen`; Forge API docs | **Reference only** - do not copy Forge code into our tree without LGPL compliance; read patch diffs to understand vanilla method contracts |
| **Decompiled vanilla semantics** | - | Use our own `ojbs-decomp` on the user's own 1.8.9 jar + MCP/Feather names; enums: `RenderPlayer` (MCP: `bhe`?), `ModelPlayer` (`bbr`?), `ResourceLocation` (`jy`?), `GuiScreen` (`axu`), texture manager (`bmj`), `RenderManager` — resolve exact obf names via `research/mcp/resolve.ps1` and `ojbs-decomp`, not from third-party source | Cleanest legal route for our own reference notes |
| **LCR's `src/main/java/net/minecraft`** (MCP 1.8.9 sources) + `src/reference` | GPL-3 wrapper, Mojang code inside; NOTICE excludes Mojang/Lunar | Quick reading of 1.8.9 vanilla classes with readable names; module behavior | **Not clean**; read-only reference; don't copy into repo/shipped code |
| **OpenLunar** (MIT) | MIT (own code only) | 1.8.9 Forge/Fabric bootstrap approach, telemetry docs, cosmetics/anticheat analysis; Windows gotchas (`CREATE_NO_WINDOW` hides LWJGL window; `SHIM_MCCOMPAT=0x800000001` for Optimus; junction removal) | Can reuse MIT code with notice; don't reuse vendor jars |
| **Moonlight** (GPL-3.0) | GPL-3.0 | Exact Apollo handshake shape on 1.8.9 Forge (`v1_8`, 5-channel REGISTER, mod_status map, WS peer flow) | Reference facts only; don't copy code into non-GPL code |
| **Lunar-Mapping-Project/mappings** (MIT) | MIT | Lunar obf->deobf name maps (93d4dd4 complete; 1.8.9-a397868 dirty; genesis 2.22.25-2632) | Names/facts; MIT notice if vendored |
| **Open-source 1.8.9 client bases** | `zPeanut/Hydrogen` (MIT, mixin ghost client on Forge 1.8.9), `manuthebyte/template-forge-mixin-1.8.9` (Other), `L3g7/ForgeMixin` (Unlicense), `drejbrando/Minecraft-Mixin` (MIT), Polyfrost/PolyHitbox `build.gradle.kts` (Ornithe + feather-gen2 example for 1.8.9) | Mixin/Gradle bootstrap patterns for 1.8.9 Java mods if we ever ship a Java mod companion | Reference; many are cheat clients (GPL/ToS issues) - don't copy code; our stack is Rust + JVMTI/JNI, so only needed if building a Forge companion |
| **Cosmetic model formats** | `prometheusreengineering/assetviewer` (AGPL-3.0) | How Lunar/Dawn/Essential cosmetics (GeckoLib geo/anim, `.gek.json`, `.obj`, `.webp` textures, emote models) are structured/rendered | Format reference only (AGPL); local cosmetics JSON (`cosmetics.json` 5,866 entries) + `models/**` already inspected in `ojbs-core::cosmetics` |
| **Windows/Java runtime** | OpenLunar commit log + our `java/ojbs-helper` | JRE 8 `jre-legacy`, helper class major 52; `SHIM_MCCOMPAT`; window flag caveat | Adopt caveats as launcher checks |

---

## 8. Top 10 things to adopt later (ranked)

1. **Vendor `image-webp 0.2.5` + `byteorder-lite 0.1.0` + `quick-error 2.0.1` under `vendor/`** and add a `ojbs-core`/`ojbs-cosmetics` WebP decoder wrapper with dimension/memory caps and mcmeta strip-frame cropping. Verified: 266/266 cosmetics + 345/345 other Lunar WebPs decode offline, zero failures; ~113 KB crates; MIT/Apache + Unlicense/MIT. (Thread 1)
2. **Parse local `.kin` mappings from `lunar-platform-mappings-v1_8.jar` in `ojbs-decomp`** using the documented binary layout (magic `0x05E8F046`, version 1, class/field/method tables) to get accurate obf->deobf names for **this** build (`2.23.41-2651`, 310 `.kin` entries across 47 modules). Reimplement from the format spec; don't copy GPL tools. (Thread 3)
3. **Add Feather `1.8.9+build.2` `mergedv2` mapping (CC0) under `research/mappings/`** for readable class/member/param names (13,472 params + comments), keeping `research/mcp` stable_22 + `joined.srg` as-is; skip MCP snapshot 2016-03-01 (subset). (Thread 2)
4. **ServerMappings (MIT/CDN) for the launcher Servers tab**: fetch/cache trimmed `servers.json` (1,499 entries, 5.1 MB), lazy-load `logos/<id>.png` via CDN, honor `inactive`, map `primaryAddress` -> launch; add `ojbs://play?serverId|serverAddress|serverPort|forceRecommendedVersion` + HKCU `URL:ojbs` registration. (Thread 5/6)
5. **Apollo server-side exactness pass:** verify handshake `MinecraftVersion.enum` casing (`v1_8` vs `V1_8`/`v1_8_9`) live; send REGISTER `lunar:apollo\0apollo:json\0lunarclient:pm` only after join; handle reply-channel rule; send `PlayerHandshakeMessage` once per join; don't spoof brand by default. (Thread 4)
6. **Hypixel-safe profile + mod locks:** on `*.hypixel.net` (and default), disable Apollo/legacy channel registration, auto-sprint/toggle-sneak, automation, X-ray/staff mods, ESP-like overlays, and any "other player health/distance" HUD that Hypixel's allowed-mods page names as disallowed; keep packet stream strictly vanilla; document risk in UI. (Thread 4)
7. **Player/identity data stack:** Mojang `sessionserver` (skin/cape URLs via base64 `textures`) + `api.minecraftservices.com` name/UUID lookup with 24 h disk cache + PlayerDB fallback + 429 backoff; delete any Ashcon code path (dead since 2025-06-23); no bundled/shared Hypixel key; only keyless `/v2/*` endpoints if any. (Thread 5)
8. **Release packaging + updater:** `scripts/package.ps1` producing portable ZIP + `SHA256SUMS` + `manifest.json`; in-app update check via existing `ureq`/`rustls`; SHA-256 via `ring` (already locked) or own `sha256.rs`; apply-on-exit helper (`ojbs-launch.exe --apply-update <staging> --wait-pid`) with `.old` rollback; optional `semver 1.0.28` vendored; skip `self_update`/`zip`/Inno (winget install later if installer wanted). (Thread 6)
9. **Single-instance + deep-link + crash handling + signing:** `CreateMutexW("Local\\ojbs-launcher")` + `WM_COPYDATA` arg forwarding; panic hook + `crash-*.log` (last 10) + optional `MiniDumpWriteDump`; sign with existing local `rbx-bench local signing` cert for smoke tests, plan real OV/EV/cloud cert for public releases; add needed `windows 0.58` features (Threading/Registry/Diagnostics_Debug/SystemInformation). (Thread 6)
10. **Windows/Lunar runtime gotchas from OpenLunar:** test whether `CREATE_NO_WINDOW` on the spawned `java.exe`/`javaw.exe` (`worker.rs:916`) hides LWJGL's window on Windows 11 (OpenLunar found `windowsHide` does); expose optional `SHIM_MCCOMPAT=0x800000001` env for Optimus laptops; adopt OpenLunar MIT docs as behavioural reference for Apollo/cosmetics WS services; keep all Lunar assets/models personal-use-only. (Threads 3/7)

---

## 9. Open probes (live/harness)

- **P0b** - Actual `MC|Brand` string from a real Lunar 1.8.9 client on this machine (docs say `lunarclient:<VERSION>`; OpenLunar says 1.8.9 jar keeps vanilla brand). Also capture brand on a vanilla 1.8.9 launch for baseline.
- **P0c** - Exact `PlayerHandshakeMessage.minecraftVersion.enum` string sent by current Lunar 1.8.9 (`v1_8` per Moonlight, `V1_8` in docs enum list, `v1_8_9` in report 01).
- **P0d** - Exact REGISTER payload bytes of real Lunar 1.8.9 (order/separators/channels), and server REGISTER trigger behavior for `apollo:json` vs `lunarclient:pm`.
- **P0e** - Whether Lunar 1.8.9 sends a `PlayerHandshakeMessage` only after server registers `lunar:apollo`/responds, or immediately on join (Moonlight sends immediately).
- **P6** - Visual test of `CREATE_NO_WINDOW` spawn of 1.8.9 on Windows 11 with our launcher (`ojbs-launch-gui.exe launch`), and optional `SHIM_MCCOMPAT` behavior on Optimus hardware (not testable here).
- **P7** - Confirm TwelveMonkeys `imageio-webp` 3.15.0 exact jar set if Java-side decoding is ever selected (pom depends on imageio-core + imageio-metadata, README lists 6 jars total).
- **P8** - Verify `PrismarineJS/minecraft-data` license file before any vendoring (GitHub API returned none; package.json path differs on default branch).

## 10. Temp artifacts left for inspection (outside repo)

- `%LOCALAPPDATA%\Temp\opencode\webp-vendor-test\` - extracted `image-webp-0.2.5`, `byteorder-lite-0.1.0`, `quick-error-2.0.1`, `harness\` with working offline decoder and compiled exe.
- `%LOCALAPPDATA%\Temp\opencode\mappings-recon\` - `feather-1.8.9-tiny.gz`, `feather-mergedv2.jar`, `feather-javadoc.jar`, `legacy-yarn-1.8.9-tiny.gz`, `mcp_snapshot-20160301-1.8.9.zip` + extracted CSVs, `lmp-mappings.tiny`.
- `%LOCALAPPDATA%\Temp\opencode\{lcr-tree.json,openlunar-repo.json,openlunar-README.md,ol-*.md,apollo-events.html}`.
