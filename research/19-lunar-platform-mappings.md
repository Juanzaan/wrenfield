# 19 - Lunar platform mappings (`lunar-platform-mappings-v1_8.jar`)

[LOCAL] Everything below was read from this machine, read-only: `%USERPROFILE%\.lunarclient\offline\multiver\lunar-platform-mappings-v1_8.jar` (17,748,600 bytes). No web source was needed.

This corrects `ARCHITECT-CHECK.md` §3.1 ("NOT a name map"): the jar is mostly mapping data. 309 of its 384 entries are binary `.kin` mapping payloads; the 23 `com.moonsworth.ichor.merge.*` classes are only shims.

## 1. Inventory

| | |
|---|---|
| entries | 384 |
| `.kin` | 309 (292 library, 9 shared, 4 1.8 root, 3 `lunar/`, 1 `forge/`) |
| `scope.txt` | 49 |
| `.class` | 23 |
| metadata | 3: `lunar-inflight-mc.kin-index`, `lunar-inflight-mc.modules`, `lunar-merged-roots.txt` |
| manifest / LICENSE / README | none |

`lunar-inflight-mc.modules` names 54 Lunar modules; `kin-index` has 109 module/platform lines pointing at 9 deduplicated `.kin` payloads. `scope.txt` files list the Lunar classes belonging to each module - module inventories, not MC hook lists. The 1.8-relevant payloads are the four `v1_8_inflight_*`, the three `lunar/*_1.8.9` and `forge/mcp_searge_1.8.9`. Full entry list: `research/19/entries.tsv`.

## 2. Format

`.kin` is a custom binary format - not CSV, JSON, SRG or plain text.

Header, 13 bytes: `05 E8 F0 46` (magic), `01 00 00 00` (version word), `00` (reserved), `u32` big-endian class count.

Then one nested record per class:

- `name` (string), `named` (string)
- `inners` u32, followed by that many class records (recursive; inner names become `Outer$Inner`)
- `fields` u32, each: name, JVM descriptor, named
- `methods` u32, each: name, JVM descriptor, named

Strings are `u16` big-endian length + UTF-8. There are no parameter names, access flags, line numbers, local variables or annotations. Descriptors are full JVM type descriptors, so types are included, not just names. All eight 1.8 payloads parsed exactly to EOF.

## 3. What each 1.8 mapping is

| entry | bytes | left (key) | right (value) | classes | fields | methods |
|---|---|---|---|---|---|---|
| `forge/mcp_searge_1.8.9.kin` | 825,826 | obf | SRG (`field_`/`func_`) | 2,517 | 8,737 | 15,072 |
| `lunar/lunar_named_b5_1.8.9.kin` | 835,944 | obf | MCP named | 2,517 | 8,737 | 15,072 |
| `lunar/lunar2searge_1.8.9.kin` | 6,514,063 | MCP named | SRG | 2,046 | 27,925 | 73,179 |
| `lunar/searge2lunar_1.8.9.kin` | 6,514,067 | SRG | MCP named | 2,046 | 27,925 | 73,179 |
| `v1_8_inflight_vanilla.kin` | 4,489,663 | merged runtime | vanilla source | 2,092 | 3,716 | 45,442 |
| `v1_8_inflight_forge.kin` | 5,840,582 | merged runtime | Forge source | 2,125 | 3,698 | 53,153 |
| `v1_8_inflight_optifine.kin` | 4,532,108 | merged runtime | OptiFine source | 2,095 | 3,870 | 45,831 |
| `v1_8_inflight_optiforge.kin` | 5,869,062 | merged runtime | Forge+OptiFine source | 2,121 | 3,821 | 53,459 |

Namespaces: Notch/obf, SRG, MCP named, and Lunar's merge-stage runtime. No Mojang names (`class_` count: 0). No `net/optifine` class entries and no Lunar client class entries in any file - every class on the named side is `net/minecraft/...`.

`lunar_named_b5` and `mcp_searge` are the same 2,517 classes; only the right-hand names differ (MCP vs SRG). `b5` is Lunar's mapping build number (undocumented). `lunar2searge` is flattened: every class lists inherited members too - 73,179 method rows but only 6,832 distinct method triples.

## 4. Coverage

- 2,517 MC classes in the obf table, 911 inner classes.
- 2,046 classes in the named<->SRG table, 489 inner (the obf table has 2,517 / 911): it keeps the outer-class hierarchy and 489 of the 911 inner classes.
- Runtime table: 2,092-2,125 classes per platform variant.
- Version tags: 96.7% of vanilla runtime rows carry `$v1_8`/`$v1_7` (33,830 `$v1_8`, 13,707 `$v1_7` of 49,158 member rows); OptiFine 48,089/49,701; Forge 55,556/56,851 (46,581 `$v1_8`, 8,975 `$v1_7`).
- OptiFine variant vs vanilla: +591 rows / -45 (3 classes, 154 fields and 389 methods net). Forge vs vanilla: +16,836 / -9,110. OptiForge vs Forge: +508.
- OptiFine-added members on MC classes include `EntityRenderer.frameInit$v1_8`, `checkLoadVisibleChunks$v1_8`, `loadAllVisibleChunks$v1_8`, `RenderGlobal.renderEnv$v1_8`, `ModelRenderer.modelUpdater$v1_8`, `FontRenderer.oldBlendState$v1_8`.
- 9 distinct `net/optifine/*` types appear in descriptors: BlockPosM, CustomLoadingScreen, ModelUpdater, CloudRenderer, GlBlendState, RenderEnv, MultiTexID, SVertexBuilder, CounterInt.

## 5. Against joined.srg

[LOCAL] `research/mcp/1.8.9/joined.srg`: 2,541 CL, 8,917 FD, 16,426 MD lines (7,980 distinct method names).

`forge/mcp_searge` is a near-subset of it:

- 24 classes absent: 21 Realms classes, `ClientBrandRetriever`, `Main$2`, `MinecraftServer$2`.
- 180 fields and 1,354 methods absent, overwhelmingly compiler synthetics/bridges (`equals`, `hashCode`, `values`, `call`, `compareTo`, `serialize`, `deserialize`) and Realms members.
- 2 obf swaps for anonymous classes: `BiomeGenForest$1` `aeg$2` vs `aeg$1`.

What the Lunar jar adds over that:

- Complete MCP-named <-> SRG member pairs for 2,046 classes (6,517 distinct fields, 6,832 distinct methods), including inherited members per class. The MCP CSVs only give SRG -> name, and joined.srg only gives obf -> SRG declared members.
- The merge-stage runtime namespace with `$v1_8`/`$v1_7` tags for 1.8, Forge and OptiFine; joined.srg has no tags.
- Per-platform OptiFine/Forge member additions that exist only in the merged runtime (the 591 OptiFine rows).
- The merged runtime class list, including Forge 1.7 API duplicates such as `net/minecraft/block/Block_v1_7` and `Minecraft$10_v1_8`.

## 6. Using it for deeper 1.8.9 hooks

Resolution chain (class by name, member by name then descriptor):

```
runtime symbol  renderWorldPass$v1_8
  -> strip tag  renderWorldPass        (inflight right column)
  -> MCP -> SRG func_175068_a        (lunar2searge)
  -> SRG -> obf bfk/a (IFJ)V         (mcp_searge, reverse)
```

The merged runtime is what the agent hooks at class load, so its names are the ones to match - not plain MCP names. Evidence: Lunar's own legacy bundle (`legacy-...nomappings.jar`) has 1,823 distinct `$v1_8`/`$v1_7` tokens in class constant pools, including `thePlayer$v1_8`, `getRenderViewEntity$v1_8`, `renderGameOverlay$v1_8` and `renderWorldPass$v1_8`. The tag can be separate from the base: `player$v1_8 -> thePlayer` in the table, `thePlayer$v1_8` in the runtime references. Resolve by descriptor and accept both `base` and `base$tag`.

Rust sketch (compiled and run with `rustc --edition 2021` against the files above):

```rust
//! Minimal `.kin` reader. Grammar: file := magic:u32 version:u32 zero:u8 n:u32 class*;
//! class := name:str named:str inners:u32 class* fields:u32 field* methods:u32 method*;
//! str := len:u16 utf8; field|method := name:str descriptor:str named:str.
use std::collections::HashMap;
use std::env;
use std::fs;

struct R<'a> { b: &'a [u8], i: usize }

impl<'a> R<'a> {
    fn u8(&mut self) -> u8 { self.i += 1; self.b[self.i - 1] }
    fn u16(&mut self) -> u16 {
        let v = u16::from_be_bytes([self.b[self.i], self.b[self.i + 1]]);
        self.i += 2;
        v
    }
    fn u32(&mut self) -> u32 {
        let mut v = [0; 4];
        v.copy_from_slice(&self.b[self.i..self.i + 4]);
        self.i += 4;
        u32::from_be_bytes(v)
    }
    fn s(&mut self) -> String {
        let n = self.u16() as usize;
        let s = String::from_utf8_lossy(&self.b[self.i..self.i + n]).into_owned();
        self.i += n;
        s
    }
}

#[derive(Default)]
struct Map { m: HashMap<(String, String, String), String>, rows: usize }

impl Map {
    fn pair(&mut self, ca: &str, cb: &str, a: String, d: &str, b: String) {
        self.m.insert((ca.into(), a.clone(), d.into()), b.clone());
        self.m.insert((cb.into(), b, d.into()), a);
        self.rows += 1;
    }
    /// Tolerant of the merge's `$v1_8` / `$v1_7` tags.
    fn resolve(&self, c: &str, n: &str, d: &str) -> Vec<String> {
        ["", "$v1_8", "$v1_7"].iter().filter_map(|t| {
            self.m.get(&(c.to_string(), format!("{n}{t}"), d.to_string())).cloned()
        }).collect()
    }
}

fn class(r: &mut R, m: &mut Map, p: &str, q: &str) {
    let x = r.s();
    let y = r.s();
    let (a, b) = (format!("{p}{x}"), format!("{q}{y}"));
    for _ in 0..r.u32() { class(r, m, &format!("{a}$"), &format!("{b}$")); }
    for _ in 0..2 { // fields, then methods
        for _ in 0..r.u32() {
            let (n, d, v) = (r.s(), r.s(), r.s());
            m.pair(&a, &b, n, &d, v);
        }
    }
}

fn parse(b: &[u8]) -> Map {
    let mut r = R { b, i: 0 };
    r.u32(); r.u32(); r.u8();
    let n = r.u32();
    let mut m = Map::default();
    for _ in 0..n { class(&mut r, &mut m, "", ""); }
    assert_eq!(r.i, b.len());
    m
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let m = parse(&fs::read(&a[1]).unwrap());
    println!("member rows={}", m.rows);
    if a.len() >= 5 {
        for v in m.resolve(&a[2], &a[3], &a[4]) { println!("{} -> {v}", a[3]); }
    }
}
```

Joining with ojbs-decomp: `ojbs_decomp::classfile::ClassFile::parse(&bytes)` returns a `ClassFile` whose `name` is the internal class name and whose `fields`/`methods` are `Vec<Field>`/`Vec<Method>` with `name` and `descriptor`. Key the kin index by `(class.name, member.name, member.descriptor)`; then `cf.method("renderWorldPass", "(IFJ)V")` (or iterate over `cf.methods`) gives the exact overload. Since `ClassFile` preserves obfuscated names byte for byte, the same join works on Lunar's obfuscated `lunar.jar` classes as on the merged game jar.

Example lookups:

| hook | our map (joined.srg) | Lunar jar | what it adds |
|---|---|---|---|
| EntityRenderer.renderWorldPass | `bfk/a (IFJ)V` -> `func_175068_a` | runtime `renderWorldPass$v1_8`; OptiFine adds `checkLoadVisibleChunks$v1_8`, `frameInit$v1_8`, `loadAllVisibleChunks$v1_8`, fields `clipDistance$v1_8`, `loadVisibleChunks$v1_8`, `showDebugInfo$v1_7` | runtime tag + OptiFine-only hook points |
| ModelBiped.setRotationAngles | `bbj/a (FFFFFFLpk;)V` -> `func_78087_a` | not in the rename table -> stays `setRotationAngles`; `aimedBow` exists as `aimedBow$v1_7`; `postRenderArm$v1_8` | shows untouched vs tagged names; 1.7 field survives |
| GuiIngame.renderGameOverlay | `avo/a (F)V` -> `func_175180_a` | runtime `renderGameOverlay$v1_8`; `displayTitle$v1_8`, `renderTooltip$v1_8` | tag needed for a working hook |

## 7. OptiFine 1.8 runtime findings

[LOCAL] Under `offline/multiver/`:

- `OptiFine_v1_8.jar` - 2,584,186 B, 2,683 entries: 408 `net/optifine` classes, 1,050 xdelta patches + md5 (1,070,863 B of patches). 218 patches target MC `.class` files (all present in vanilla 1.8.9.jar), 832 target assets (812 new). Manifest: `Main-Class: optifine.InstallerFrame`, `TweakClass: optifine.OptiFineForgeTweaker`. Version string in Config.class: `OptiFine_1.8.9_HD_U_M6_pre2`.
- `optifine-0.1.0-SNAPSHOT-all.jar` - 93,438 B, 72 entries, 44 delta-related: `at.spardat.xma.xdelta.JarDelta/JarPatcher`, `com.nothome.delta.*` (javaxdelta/jbsdiff), plus Lunar's wrapper (`com.moonsworth.lunar.qgnojzxihvzndy.gkjzmuyjusnvsd`, the registered `ichor` provider).
- No separate xdelta set beyond the one inside OptiFine_v1_8.jar; no prebuilt OptiFine 1.8.9 runtime jar.
- Vanilla inputs are present: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar` (8,461,484 B), its JSON, natives and LWJGL 2.9.4 libraries; JDK 8 at `C:\Users\jpzan\tools\jdk8`.

So yes - a plain OptiFine 1.8.9 runtime is reconstructible for testing: copy the 1.8.9 profile to a temp dir and run the OptiFine installer/patcher (`java -jar OptiFine_v1_8.jar`, or drive the patcher classes non-interactively). It applies the 218 class patches and 832 asset patches and adds the 408 OptiFine classes. Not exercised in this session - the reconstruction path is inferred from the complete patch set and the patcher classes. Do not point it at the real `.minecraft` or the Lunar install.

## 8. License and format restrictions

[LOCAL] The mappings jar contains no LICENSE, README or MANIFEST entry to quote - the only text entries are the module list, the kin index and scope inventories. The `.kin` files are proprietary compiled data with no published schema; the grammar above is reverse-engineered from the bytes (eight files parse exactly). `%USERPROFILE%\.lunarclient\licenses` holds third-party licenses (MCP.txt, LWJGL.txt, ...) but nothing covering the mapping payloads. Treat as read-only reference; do not redistribute or vendor it.

## 9. Confidence

- Format and counts: confirmed - the parser consumes all 8 files exactly and the Rust sketch reproduces the row counts.
- Direction (left = merged runtime): confirmed by exact constant-pool references in Lunar's legacy bundle for `renderWorldPass$v1_8`, `renderGameOverlay$v1_8`, `getRenderViewEntity$v1_8`, `thePlayer$v1_8`.
- Purpose of the `$v1_8`/`$v1_7` tag policy: inferred from names and references; the table is the authority, not the policy.
- The `inflight_*` files are rename tables, not complete member lists: a member absent from them keeps its source name.
