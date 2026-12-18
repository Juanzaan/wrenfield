# 18 — OSS Harvest: Lunar-published and Lunar-adjacent projects we can legitimately reuse

**Desk:** research (web + GitHub). **Date:** 2026-12-18. **Writes:** this file only.

**Method.** GitHub REST API (`/orgs/{org}/repos`, `/repos/{owner}/{repo}`, git trees), raw license files,
and the public docs/Maven pages. Every row in §1–§3 is `[GH]` evidence read from the listed repo URL on
2026-12-18; stars and last-push change, so re-check before acting. `[WEB]` claims carry the URL and
access date inline. License = exact SPDX plus the file it was read from; "NO LICENSE" means no license
file exists (all rights reserved by default, regardless of what a README says).

Evidence summary: `github.com/LunarClient` has exactly 20 public repos (`public_repos: 20`), plus an
archive org `github.com/MoonsworthArchives` (8 repos, all archived) and `github.com/Moonsworth` (1).

---

## 1. Lunar Client org — all 20 public repos

All `[GH]`, read from `https://github.com/LunarClient/<repo>` (API + raw files) on 2026-12-18.
Order: alphabetical. ★ = stars, push = last push date.

| Repo | License (file) | Lang | ★ | Push | What it contains | How we use it |
|---|---|---|---|---|---|---|
| `LunarClient/Apollo` | MIT (`license.txt`, Moonsworth) | Java | 146 | 2026-12-16 | Next-gen server API: `api/`, `common/`, `extra/`, `platform/{bukkit,bungee,folia,minestom,velocity}`, `example/`, `docs/`. No `.proto` in tree — protos ship via BSR/`apollo-protos`. | **Reuse.** Port module/option semantics and the example plugin into `crates/ojbs-core/src/apollo/`; we already vendor the BSR protos. |
| `LunarClient/apollo-bucket-desync-fix` | NO LICENSE | Java | 1 | 2026-02-17 | Demo Apollo plugin fixing 1.7/1.8 bucket-placement desync with client-side ray-trace data. | **Reference only** (no license). Good read for how Apollo exposes client interaction. |
| `LunarClient/Atlas` | MPL-2.0 (`LICENSE.txt`) | Java | 0 | 2026-12-03 | Binary transformation framework for Java. | **Borrow ideas** for `ojbs-agent` class transforms; MPL is file-level if vendored. |
| `LunarClient/Bombe` | BSD-3-Clause (`LICENSE.txt`, Jamie Mansfield) | Java | 0 | 2026-12-03 | Java type model per the JVMS spec. | **Reuse** as a type-model reference for `ojbs-decomp`; BSD-3 is vendor-safe with notice. |
| `LunarClient/Configurate` | Apache-2.0 (`LICENSE`) | Java | 2 | 2026-12-03 | Fork of Sponge Configurate: node-structured config with many formats. | **Nothing** for now — our config is Rust/serde_json; only relevant if the Java helper grows config. |
| `LunarClient/jGui` | MIT (`LICENSE`, `HEADER.txt`) | Java | 0 | 2021-05-03 | Immediate-mode Minecraft GUI toolkit (ReplayMod's): containers, vertical list, scrollable, scrollbar, buttons, checkbox, slider, text/password/number fields, tooltip, image, label. | **Reuse/port** into `java/ojbs-helper` for the `OjbsScreen` menu, or port the list/scroll/tooltip model to the Win32 GUI. |
| `LunarClient/LegacyLauncher` | MIT (`LICENSE`) | Java | 7 | 2026-03-09 | Fork of mikroskeem's launchwrapper: classloader with class-name mapping and bytecode transforming. | **Reference** for `ojbs-agent` transform + rename wiring; MIT means vendoring is allowed if needed. |
| `LunarClient/list-pull-requests` | MIT (`LICENSE`, masahata) | JS | 0 | 2021-02-18 | Tiny GitHub PR-listing utility. | **Nothing.** |
| `LunarClient/Lorenz` | MIT (`LICENSE.txt`, Jamie Mansfield) | Java | 1 | 2026-12-03 | Mapping model + IO for SRG/CSRG/TSRG/XSRG, Enigma, JAM, Kin; ProGuard read-only. No mapping data in the repo. | **Reuse** in mapping tooling to parse/convert mapping sets. |
| `LunarClient/lunarclient.dev` | NO LICENSE | MDX | 3 | 2026-12-03 | Markdown source of the developer docs site. | **Reference only**; no license means no copying doc text or assets. |
| `LunarClient/Mercury` | EPL-2.0 (`LICENSE`) | Java | 2 | 2026-12-03 | JDT-based Java source transformation framework + remapper, built on Lorenz. | **Use as an external dev tool** for remapping research jars; do not link or vendor into shipped code. |
| `LunarClient/molangkit` | MIT (`LICENSE.txt`, Eliot Lash) | Java | 4 | 2026-12-03 | Lunar's fork of particleman: full Molang lexer/parser/AST/evaluator, keywords (`this/return/loop/for_each/if/...`), variable flavors `c/q/t/v/r` plus **`lunar`/`l`** and **`option`/`o`**. | **Port semantics** into `crates/ojbs-render/src/molang.rs`; this is Lunar's actual engine, highest-value Molang grab. |
| `LunarClient/pyretrace` | BSD-style (`LICENSE`, DoAT 2015; GitHub says NOASSERTION) | Python | 0 | 2023-05-13 | Python reimplementation of ProGuard Retrace. | **Reference** for deobf stack-trace mapping; permissive enough to reuse with notice. |
| `LunarClient/ReplayMod` | GPL-3.0 | Java | 4 | 2022-08-05 | Old ReplayMod fork. | **Reference only** (copyleft). |
| `LunarClient/ReplayMod-new` | GPL-3.0 | Java | 3 | 2022-08-05 | Source for the ReplayMod Lunar redistributes. | **Reference only** (copyleft). |
| `LunarClient/ReplayModMixins` | MIT (`LICENSE.txt`, Moonsworth) | Java | 5 | 2026-12-16 | Mixins into ReplayMod for Lunar cosmetics/compat. Not buildable as-is. | **Read** for mixin technique; combined with ReplayMod it is GPL-bound in practice. |
| `LunarClient/ServerMappings` | MIT (`LICENSE`, Moonsworth) | Python | 219 | 2026-12-17 | Server IP ↔ pretty display name metadata: `servers/<slug>/metadata.json` + icons (7,637 files), JSON schemas, docs, Python validators. | **Reuse.** Vendor a metadata subset for the launcher Servers tab and HUD server-name display; keep the MIT notice. |
| `LunarClient/WebCore` | LGPL-2.1 (`LICENSE`) | — | 0 | 2026-12-16 | Fork of WebKit's WebCore module (parsing, styling, layout) for a desktop port. | **Avoid** — LGPL plus huge surface. |
| `LunarClient/WebCore-deps` | NO LICENSE | — | 0 | 2026-12-16 | Third-party deps for the WebCore desktop port. | **Avoid.** |
| `LunarClient/wintersky` | MIT (`LICENSE`, JannisX11) | JS | 0 | 2023-05-27 | Lunar's fork of Wintersky, a THREE.js particle-effect renderer (`@lunarclient/wintersky` in `package.json`). | **Port ideas** for particles/smoke in `crates/ojbs-render`; MIT so code reuse is allowed with notice. |

---

## 2. MoonsworthArchives — Lunar's archive org (8 repos, all archived)

`[GH] https://github.com/MoonsworthArchives` read 2026-12-18. These are the old homes of repos the
Maven docs still reference; `LunarClient/<name>` redirects here for several of them.

| Repo | License (file) | Lang | ★ | Push | What it contains | How we use it |
|---|---|---|---|---|---|---|
| `MoonsworthArchives/geckolib-core` | MIT (`LICENSE`) | Java | 0 | 2026-12-02 | Lunar's fork of GeckoLib Core (Bedrock model/animation renderer). | **Reuse/port** semantics for `crates/ojbs-render` GeckoLib posing (`gecko.rs`); MIT. |
| `MoonsworthArchives/Mixin` | MIT (`LICENSE`) | Java | 2 | 2025-10-16 | Fork of SpongePowered Mixin (ASM weaving). | **Reference** for future agent bytecode transforms; MIT if vendored. |
| `MoonsworthArchives/MercuryMixin` | MPL-2.0 (`LICENSE`) | Java | 2 | 2025-05-14 | Processor that remaps Mixins using Mercury. | **Reference**; MPL file-level. |
| `MoonsworthArchives/lunar-adventure` | MIT (`LICENSE`) | — | 0 | 2026-12-01 | Fork of Adventure (UI/text component library, "formerly known as text"). | **Reference** for component styling in the Java helper; it is text/UI, not widgets. |
| `MoonsworthArchives/node-molang` | MIT (`LICENSE`) | TypeScript | 2 | 2025-10-29 | Fast MoLang parser for JS/TS (same description as `bridge-core/molang`). | **Reference** for Molang parser edge cases; MIT. |
| `MoonsworthArchives/fabric-loader` | Apache-2.0 (`LICENSE`) | Java | 2 | 2026-02-26 | Lunar's fabric-loader fork. | **Reference** for loader architecture; Apache-2.0 is vendor-safe. |
| `MoonsworthArchives/sodium-fabric` | LGPL-3.0 (`LICENSE`) | Java | 2 | 2026-12-01 | Sodium source Lunar redistributes. | **Reference only** (LGPL-3.0). |
| `MoonsworthArchives/discord-hono` | MIT (`LICENSE`) | TypeScript | 1 | 2025-03-31 | Fork of a Discord bot library for Cloudflare Workers. | **Nothing.** |

`Moonsworth/renovate-config` (NO LICENSE, 2★, 2024-09-29) — nothing.

---

## 3. Community / adjacent projects

All `[GH]`, read from the listed URL on 2026-12-18.

| Repo | License (file) | Lang | ★ | Push | What it contains | How we use it |
|---|---|---|---|---|---|---|
| `uranometrical/solstice` | **CC0-1.0** (`LICENSE`) | mapping files | 5 | 2022-02-02 | "Comprehensive mappings for Moonsworth/Lunar Client software": `mappings/vpatcher-prod/*.mapping` plus markdown notes; more Lunar versions planned. | **Reuse directly** as mapping data (CC0) to annotate Lunar obfuscated names; cross-check against our hook map. |
| `SleepyFish-YT/SimpleInjectionClientBase` | NO LICENSE | C++ | 14 | 2026-07-03 | Injectable client base using Lunar mappings. | **Reference only** (no license); read for injection structure. |
| `DumbDev69420/LunarExpansion` | NO LICENSE | C++ | 0 | 2024-07-25 | Injectable "ghost client" for Lunar 1.21. | **Reference only.** |
| `al3xwarrior/LunarSkript` | NO LICENSE | Java | 0 | 2024-09-21 | Skript add-on exposing the Lunar Apollo API (beams, staff mods, notifications, nametags). | **Reference only** for Apollo usage patterns. |
| `JannisX11/MolangJS` | MIT (`LICENSE`) | JS | 28 | 2026-09-17 | Molang parser for JavaScript. | **Reference/port tests** for the Rust Molang evaluator. |
| `bridge-core/molang` | MIT (`LICENSE`) | TS | 28 | 2025-10-11 | Fast Molang parser for JS/TS. | **Reference**; same family as `node-molang`. |
| `unnamed/mocha` | MIT (`LICENSE`) | Java | 39 | 2026-12-10 | Molang lexer, parser, interpreter and JVM-bytecode compiler (Java 8+), benchmarks vs other Molang libs. | **Reference**, or vendor into the Java helper if we ever need Molang at runtime; MIT allows it. |
| `Ocelot5836/molang-compiler` | MIT (`LICENSE`) | Java | 25 | 2025-04-21 | High-speed Molang compiler/executor. | **Reference** for compile-time optimisations. |
| `ConcreteMC/Alex` | MPL-2.0 (`LICENSE`) | C# | 604 | 2024-03-05 | Minecraft-compatible client in C# (Java + Bedrock), includes a Molang implementation. | **Reference**; MPL is file-level if any file is adapted. |
| `mchorse/io_export_bobj` | GPL-2.0-or-later per source header; NO LICENSE file | Python | 5 | 2021-10-09 | Blender 2.7 add-on exporting BOBJ (OBJ + vertex weights, armature, bone keyframes). | **Format reference only** for our `.bobj` parser; do not copy add-on code into our tree. |

Also seen in earlier sweeps: `Nilsen84/lcqt` now returns HTTP 404 (`[GH]`, 2026-12-18) — not available.

---

## 4. Maven repository and developer docs

- `[WEB] https://lunarclient.dev/maven-repository` (2026-12-18): public Maven repo at `https://repo.lunarclient.dev`; documented artifacts include `com.lunarclient:apollo-api`, `apollo-extra-adventure4`, `apollo-common`, `apollo-protos` (protos sourced from `https://buf.build/lunarclient/apollo`), legacy `BukkitImpl`/`bukkitapi`/`bukkitapi-nethandler`, and forks `org.cadixdev:mercury`, `mercurymixin`, `org.spongepowered:mixin`, `com.eliotlash.molang:particleman`, `software.bernie.geckolib3:core`.
- `[WEB] https://repo.lunarclient.dev/com/lunarclient/apollo-api/maven-metadata.xml` (2026-12-18): `latest 1.3.1-SNAPSHOT`, `release 1.3.0` (1.2.3, 1.2.4, 1.2.5 … also present).
- The Maven page's repo links do not all resolve: `LunarClient/BukkitAPI` is 404, `LunarClient/particleman` redirects to `molangkit`, `geckolib-core`/`Mixin`/`MercuryMixin` redirect to `MoonsworthArchives` (`[GH]`, 2026-12-18). Artifacts may still be downloadable even where source is gone.
- `[WEB] https://lunarclient.dev/apollo/introduction` and `https://lunarclient.dev/server-mappings/introduction` (2026-12-18): docs pages exist for Apollo modules and the Server Mappings API/JSON schema. Docs text itself is not licensed for reuse.

---

## 5. Tier list

**Tier A — reuse directly (permissive, vendor/port legal with notice):**
`uranometrical/solstice` (CC0), `LunarClient/molangkit`, `LunarClient/Apollo`, `LunarClient/ServerMappings`,
`LunarClient/jGui`, `LunarClient/Lorenz`, `LunarClient/wintersky`, `MoonsworthArchives/geckolib-core`,
`MoonsworthArchives/Mixin`, `MoonsworthArchives/node-molang`, `MoonsworthArchives/lunar-adventure`,
`MoonsworthArchives/fabric-loader`, `unnamed/mocha`, `Ocelot5836/molang-compiler`, `JannisX11/MolangJS`,
`bridge-core/molang`, `LunarClient/LegacyLauncher`, `LunarClient/Bombe`, `LunarClient/Configurate`,
`LunarClient/pyretrace`, `LunarClient/list-pull-requests`.

**Tier B — borrow ideas only (file-level / weak copyleft; keep isolated):**
`LunarClient/Mercury` (EPL-2.0), `LunarClient/Atlas` (MPL-2.0), `ConcreteMC/Alex` (MPL-2.0),
`MoonsworthArchives/MercuryMixin` (MPL-2.0), `LunarClient/WebCore` (LGPL-2.1),
`MoonsworthArchives/sodium-fabric` (LGPL-3.0), `LunarClient/ReplayModMixins` (MIT, but GPL-bound
when combined with ReplayMod).

**Tier C — reference only (no license or strong copyleft; never copy code):**
`SleepyFish-YT/SimpleInjectionClientBase`, `DumbDev69420/LunarExpansion`, `al3xwarrior/LunarSkript`,
`LunarClient/lunarclient.dev`, `LunarClient/apollo-bucket-desync-fix`, `LunarClient/WebCore-deps`,
`LunarClient/ReplayMod`, `LunarClient/ReplayMod-new`, `mchorse/io_export_bobj` (GPL code).

---

## 6. Top 10 highest-value grabs for our client

1. **`uranometrical/solstice` mappings (CC0).** Copy the `.mapping` files for Lunar's obfuscated
   classes/members. Lands in a new `crates/ojbs-agent/src/mappings/` table (one module per MC version,
   per the README rule) and feeds `ARCHITECT-CHECK.md` constants. This is the only public, legally
   clean source of Lunar names we found.
2. **`LunarClient/molangkit` (MIT).** Port the evaluator's Lunar dialect: `lunar`/`option` variable
   flavours, keyword grammar (`this/return/loop/for_each/break/if`), and the builtin function table
   (`math.*`, interpolation). Lands in `crates/ojbs-render/src/molang.rs` + a conformance test corpus.
3. **`LunarClient/Apollo` (MIT).** Use the `api/` sources and `example/` plugin to mirror module
   option names, defaults and event timing; protos stay from the BSR. Lands in `crates/ojbs-core/src/apollo/`
   and `research/apollo/`.
4. **`LunarClient/ServerMappings` (MIT).** Vendor `metadata.json` (name, regions, icon refs) for popular
   servers. Lands in the launcher Servers tab (`crates/ojbs-launch-gui` seeds `%APPDATA%\ojbs\servers.json`)
   and the HUD `server-address` pretty-name lookup; keep the MIT notice.
5. **`LunarClient/jGui` (MIT).** Reuse the container/element model (vertical list, scrollbar, tooltip,
   checkbox, slider) for `java/ojbs-helper`'s `OjbsScreen`, or port the layout model into the Win32
   launcher GUI. It is the only complete widget kit in the harvest.
6. **`MoonsworthArchives/geckolib-core` (MIT).** Read the Java renderer for state-machine/`plays_when`
   evaluation, bone transform order and Molang query defaults; use it as the oracle when extending
   `crates/ojbs-render`'s `.geo/.anim/.gek` posing.
7. **`unnamed/mocha` (MIT).** Use its parser/interpreter tests as a cross-check corpus for our Molang
   evaluator; if the Java helper ever needs runtime Molang, vendor the library instead of rewriting.
8. **`LunarClient/Lorenz` (MIT).** Use the mapping model + format readers to convert solstice
   `.mapping`/Tiny/SRG into our tables; run as a dev tool from `tools/mapping-lab/` rather than
   shipping Java in the client.
9. **`LunarClient/Mercury` + `Atlas` + `Bombe` (EPL-2.0 / MPL-2.0 / BSD-3).** Build a research-only
   remap pipeline (apply Lunar mappings to jars before decompiling). Keep it in `tools/remap/` as a
   separate process; BSD-3 `Bombe` is the only part safe to vendor into shipped code.
10. **`LunarClient/wintersky` (MIT).** Port the particle-system data model (emitters, lifetime curves)
    for cosmetic/HUD effects into `crates/ojbs-render`; it is Lunar's own fork, so it matches the look
    they actually ship.

Honourable mention: `LunarClient/LegacyLauncher` (MIT) for class-name-mapping + transform wiring when
the agent moves from breakpoints to `ClassFileLoadHook` transforms (M2).

---

## 7. License compatibility: private now, public later

**Private repo (no distribution).** Every license in this harvest is usable internally, including
GPL and LGPL: copyleft obligations trigger on distribution, not private use. Still keep provenance
clean now (`THIRD-PARTY-NOTICES` + a note per vendored file) so a later public release is not a
rewrite. Rule of thumb: only Tier A enters shipped crates; Tier B/C stay in `tools/` or `research/`.

**Future public release.**

| Borrowed piece | Survives going public? | Condition |
|---|---|---|
| MIT / CC0 / Apache-2.0 / BSD-3 (solstice, molangkit, Apollo, ServerMappings, jGui, Lorenz, wintersky, geckolib-core, mocha, Bombe, fabric-loader) | Yes | Keep copyright + license text in `THIRD-PARTY-NOTICES`; CC0 needs nothing but a courtesy note. |
| EPL-2.0 (`Mercury`) | Only as a separate tool | Do not link into our binary. If we distribute Mercury-derived files, publish those EPL files and their source. |
| MPL-2.0 (`Atlas`, `Alex`, `MercuryMixin`) | Yes, file-level | Modified MPL files stay MPL and their source must be available; they can live inside a larger MIT/Apache work. |
| LGPL-2.1/3.0 (`WebCore`, `sodium-fabric`) | Only as dynamically linked, unmodified deps | Avoid for now; static/vendored copies would force source release of our linked code. |
| GPL-3.0 (`ReplayMod`, `ReplayMod-new`) / GPL-2.0+ code (`io_export_bobj`) | No | Never include in a distributed binary unless the whole work is GPL. Read-only reference. |
| NO LICENSE (`SimpleInjectionClientBase`, `LunarExpansion`, `LunarSkript`, `lunarclient.dev`, `apollo-bucket-desync-fix`, `WebCore-deps`) | No | All rights reserved: we may not copy or redistribute. Reference the ideas (facts/techniques), not the files. |

Our own repo currently has no `LICENSE` (only `DISCLAIMER.txt`): decide MIT vs Apache-2.0 before the
rename/public-release checklist item in `ROADMAP.md` is ticked.

---

## 8. UI / widget library for the Lunar look

- **`LunarClient/jGui` (MIT)** is the only complete widget library in the harvest: containers,
  vertical lists, scrollables, scrollbars, buttons, checkboxes, sliders, text/password/number fields,
  tooltips, images, labels (`[GH]` tree, 2026-12-18). It is ReplayMod's immediate-mode Minecraft GUI,
  not Lunar's proprietary look, but it is a solid structural base for `OjbsScreen`.
- **`MoonsworthArchives/lunar-adventure` (MIT)** is Adventure-style text/component handling, useful
  for styled chat/HUD strings, not widgets.
- **`LunarClient/Apollo` `common/`** has `ApolloButton`/`Icon`/`Cuboid` classes, but they are a
  server-facing API for describing buttons inside Minecraft, not a renderer we can drop into our HUD.
- **`LunarClient/wintersky` (MIT)** covers particle effects, not widgets.
- **`LunarClient/WebCore`** could technically host an HTML/CSS UI, but it is WebKit plus LGPL-2.1 plus
  an unlicensed deps repo: not worth it.

**Verdict:** there is no public Lunar-styled widget library. Take `jGui` for structure, draw the Lunar
look ourselves with our own assets (the current Win32/GDI and Java-helper paths already do this).

---

## 9. Caveats

- Inventory is a 2026-12-18 snapshot; repos get added, archived or made private. `LunarClient` had 20
  public repos on that date, `MoonsworthArchives` 8 (all archived).
- GitHub's detected license can differ from a careful read: `pyretrace` is a BSD-style DoAT license
  flagged NOASSERTION; `LegacyLauncher`'s LICENSE is a quirky "I don't care" text but GitHub reads it
  as MIT; `io_export_bobj` has GPL headers in source but no LICENSE file.
- Stars are popularity, not quality or relevance.
- Mapping files are factual names, but the file text is still copyrighted; solstice is CC0 so this is
  moot there, and Lunar's own `lunar-platform-mappings-v1_8.jar` remains proprietary and is not in the
  org.
