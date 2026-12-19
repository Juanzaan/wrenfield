# auto-intel 2026-12-19 19:22 - Apollo protocol schemas: BSR freshness, docs inventory, codec delta

**Scope:** one focused intel/steal/RE pass over the Apollo protobuf schema surface: the public Buf
Schema Registry module, the `apollo-protos` Maven artifact, the official `LunarClient/Apollo` docs
source, the public `ohlunaaa/lunar-protocol` inventory, and our own Apollo crate.
**Method:** GitHub REST reads, the BSR archive zip (text `.proto` files only), and shallow `git clone`
of two public source repos into scratch. No jar, game binary, installer or release asset was
downloaded into this repository, and nothing downloaded was executed.
**Scratch:** `%TEMP%\swarm\auto\` (`apollo-bsr.zip`, `apollo-bsr\`, `apollo\`, `lcd\`) - not committed.
**Writes:** this file only. `crates/`, `java/`, `assets/` and existing `research/*.md` untouched.
**Stop check:** `docs/SWARM-STOP` does not exist `[LOCAL]`.

Tags: **[WEB]** = verified from the URL/API/file fetched this pass. **[LOCAL]** = verified in this
repo or on this machine. **[INFERRED]** = deduction from the two.

---

## 0. TL;DR

1. **The BSR schema is unchanged and byte-identical to our vendored copy.** `buf.build/lunarclient/apollo`
   `main` archive is **29,634 bytes**, **60 `.proto` files**, and every file's SHA-256 matches
   `research/apollo/protos` - **60/60 identical, 0 differing, 0 missing** `[WEB]`+`[LOCAL]`.
2. **`apollo-protos` Maven is still 0.2.10** (`lastUpdated 20261216015716`), so no new wire schema has
   shipped since dossier 03 recorded it `[WEB]`.
3. **Apollo server is still on release v1.3.0** (2026-10-14, MIT): Totem Counter module, Private Mod
   Status API, additional Staff Mods, Lunar mod/option sync. No 1.3.1 exists `[WEB]`.
4. **The official docs source is public and countable:** 35 developer module pages, 2 private module
   pages (`cosmetic`, `modstatus`), 22 public module dirs with per-platform examples, 6 protobuf
   integration pages `[WEB]` (`LunarClient/Apollo`, `docs/`).
5. **Seven proto families have no docs page:** `button`, `common`, `configurable`, `evnt`, `hud`,
   `pingmarker`, `player` - the proto is the only public contract for them `[WEB]`+`[INFERRED]`.
6. **Our codec now has a top-level arm for all 38 proto families** (`ApolloAnyMessage`, 38 variants +
   `Unsupported`) `[LOCAL]`, so gap-register row 46:L141's "11 families" is stale.
7. **The remaining Apollo work is not schema discovery - it is behaviour:** typed `apollo:json`
   decoders, JSON encode, sticky format, REGISTER intersection, handshake reset, the 32,767 cap,
   roundtrip replies (`modstatus`, `transfer`, `pingmarker`) and packet-enrichment emission
   `[LOCAL: research/46]`.

---

## 1. Coverage check - why this topic

`research/auto-intel-*.md` on disk before this pass: `20261219-1816-lunar-mappings-ecosystem`,
`20261219-0004-renderer-hotpaths`, `20261218-2259-oss-189-clients`, `20261218-2157-launcher-internals`
`[LOCAL]`. Of the eight candidate areas, Apollo/protocol schemas has the oldest full dossier base
(`03`, `14`, `34`, `44`, `50`, `53`, `63`, `93`, `105`) and no auto-intel pass yet; the four existing
auto-intel files cover areas 1, 2, 7 and 8. HUD/menu, cosmetics and performance remain covered by
recent hand dossiers (`119`, `121`, `123`, `114`, `92`, `110`) `[LOCAL]`.

---

## 2. Exact sources

| # | Source | What it gave | Tag |
|---|---|---|---|
| 1 | `https://buf.build/lunarclient/apollo` + `https://buf.build/lunarclient/apollo/archive/main.zip` | 60 protos, 29,634-byte zip, SHA-256 per file | [WEB] |
| 2 | `https://repo.lunarclient.dev/com/lunarclient/apollo-protos/maven-metadata.xml` | latest `0.2.10`, `lastUpdated 20261216015716`, 24 versions | [WEB] |
| 3 | `https://github.com/LunarClient/Apollo` (shallow clone, head `6aea5f9a21c7406deb33631304c33dc1e126a5b3`, 2026-12-02) | MIT, 146 stars, 37 forks, 943 files; `docs/developers/{modules,private-modules,lightweight,mods,utilities}`, `docs/public/modules/*`; release v1.3.0 | [WEB] |
| 4 | `https://github.com/ohlunaaa/lunar-protocol` (API) | unchanged: pushed 2026-11-16T10:36Z, so dossier 93's 180-proto inventory still stands | [WEB] |
| 5 | `research/apollo/protos/lunarclient/apollo/**` | 60 vendored `.proto` files | [LOCAL] |
| 6 | `crates/ojbs-core/src/apollo/*.rs` (41 files) + `crates/ojbs-core/src/apollo.rs` | handled families and top-level dispatch | [LOCAL] |
| 7 | `crates/ojbs-apollo-mock/fixtures` | 38 family dirs, 185 files, `cases.json` = 105 cases, `index.json` manifest | [LOCAL] |
| 8 | `research/46`, `53`, `63`, `81`, `82`, `84`, `85`, `86`, `93`, `105` | parity/gap baselines | [LOCAL] |

---

## 3. Verified inventory

### 3.1 BSR schema (today)

| item | value | Tag |
|---|---:|---|
| `.proto` files | 60 | [WEB] |
| packages / families | 38 | [WEB] |
| `message` declarations (any nesting) | 215 | [WEB] |
| `enum` declarations (any nesting) | 22 | [WEB] |
| `oneof` blocks | 12 | [WEB] |
| `service` / `rpc` | 0 / 0 - Apollo is plugin-channel messages only, no gRPC surface | [WEB] |
| zip size | 29,634 bytes | [WEB] |
| vendored files identical to BSR | 60 of 60 (SHA-256) | [WEB]+[LOCAL] |

Dossier 53's parsed field count (506) is not re-derived here; a naive `= N;` line count gives 606
because it also catches nested-message fields and enum values `[LOCAL]`. Message, enum and oneof
counts above match 53 exactly.

### 3.2 Docs surface (`LunarClient/Apollo` @ `6aea5f9`)

| item | value | Tag |
|---|---:|---|
| developer module pages | 35 | [WEB] |
| private module pages | 2 (`cosmetic`, `modstatus`) | [WEB] |
| public module dirs (per-platform examples) | 22 | [WEB] |
| protobuf integration doc pages | 6 (`adventure-util`, `object-util`, `packet-util`, `player-detection`, `roundtrip-packets`, `serverbound-packets`) | [WEB] |
| latest release | v1.3.0, 2026-10-14 | [WEB] |

35 developer pages: `autotexthotkey, beam, border, chat, coloredfire, combat, cooldown, entity,
glint, glow, heightlimit, hologram, inventory, limb, marker, modsetting, nametag, nickhider,
notification, packetenrichment, paynow, richpresence, saturation, serverlink, serverrule, staffmod,
stopwatch, team, tebex, title, tntcountdown, totemcounter, transfer, vignette, waypoint` `[WEB]`.

Cross-map against the 38 proto families `[INFERRED]`:
- documented: 29 families have a developer page, 2 more are reachable through private pages
  (`cosmetic`), leaving 7 undocumented: `button`, `common`, `configurable`, `evnt`, `hud`,
  `pingmarker`, `player`;
- six module pages have no proto family at all - `autotexthotkey`, `combat`, `glint`, `saturation`,
  `serverrule`, plus the private `modstatus` - they are option-only APIs.

### 3.3 Our side

| item | value | Tag |
|---|---:|---|
| Rust codec files under `crates/ojbs-core/src/apollo/` | 41 (incl. `wire.rs`, `event_bus.rs`, `fixture_tests.rs`) | [LOCAL] |
| proto families referenced in the crate | 38 of 38 (`future` is also referenced and is ours-only) | [LOCAL] |
| `ApolloAnyMessage` variants | 38 handled + `Unsupported(String)` | [LOCAL] |
| fixture families / files / cases | 38 / 185 / 105 | [LOCAL] |

---

## 4. Compared with the parity matrices and gap register

- **Gap 46:L141** (codecs) says `partial` with "11 families". Now all 38 families have a codec
  file and a top-level `ApolloAnyMessage` arm `[LOCAL]`; the row should be re-graded `partial`
  with per-message coverage noted, not "11 families".
- **Gap 46:L142-L155** is where the real delta lives `[LOCAL]`:
  | gap 46 row | item | status today |
  |---|---|---|
  | L142 | typed `apollo:json` decoders per family | partial - one `decode_json_message` |
  | L143 | JSON profile encode | none |
  | L144 | sticky per-session Binary/JSON | none |
  | L145 | REGISTER as reply/intersection | partial - fixed channel list |
  | L146 | handshake once per join generation | partial - sent on join |
  | L147 | plugin payload cap 32,767 | none |
  | L148 | `UpdatePlayerWorldMessage` into render context | partial |
  | L149 | modstatus roundtrip | none |
  | L150 | transfer/ping roundtrip with `request_id` echo | none |
  | L151 | packet-enrichment emission | none |
  | L152 | Apollo override onto module options | partial |
  | L153 | Apollo mock server | **stale** - `crates/ojbs-apollo-mock` now has 105 cases |
  | L154 | enable-flag gating | unknown |
  | L155 | chat popup response | none |
- **81 (module parity)** is about HUD mods, not the Apollo wire; the Apollo-adjacent rows
  (`override chip`, `colour picker`) are untouched by schema work. **82** likewise. **84** rates our
  substrate above Lunar's; the Apollo codec surface is one place that claim is now defensible
  because the schema oracle is byte-stable `[INFERRED]`.
- **86** counts Lunar's advertised developer surface; the BSR + docs inventory above is the exact
  denominator: 38 families, 35+2 module pages, 22 platform module dirs `[WEB]`.
- **93** (protocol inventory) is unaffected: the `lunar-protocol` repo has not moved since
  2026-11-16 `[WEB]`.

---

## 5. What to steal / implement next

1. **Generate typed Rust structs for all 38 families from `research/apollo/protos`.** The BSR copy
   is byte-identical, so the schema is a stable oracle; a small generator (proto parser already in
   the tree per previous work, or `prost-build` in a dev-only tool) removes hand-written drift.
   Then wire `decode_json_message` per family instead of one generic path. Kills gap L142.
2. **JSON profile encode + round-trip tests.** Lunar's client accepts `apollo:json` for every
   message; our fixture corpus (105 cases) can carry JSON variants. Gap L143.
3. **Transport correctness bundle:** sticky Binary/JSON per session (L144), REGISTER intersection
   with the server's list (L145), handshake flag reset on reconnect (L146), and a separate
   32,767-byte `MAX_PLUGIN_PAYLOAD` (L147). Four small, independently testable fixes.
4. **Roundtrip replies the server actually waits on:** modstatus request/response (L149),
   transfer/ping `request_id` echo with a 10 s timeout (L150), and pingmarker - which has **no docs
   page**, so the proto is the whole contract. Gap L149-L150.
5. **Packet-enrichment emission** (attack/chat/inventory/use-item events with option flags).
   Gap L151; the largest behavioural piece left.
6. **Re-grade gap 46 rows L141 and L153** (codec families; mock server) - the register is the
   parity source of truth and two rows are now stale `[LOCAL]`.

---

## 6. Ranked top-5

| rank | item | why | effort |
|---|---|---|---:|
| 1 | Typed per-family JSON decoders generated from the stable BSR schema | biggest coverage win, oracle is byte-stable, unblocks 2 and 4 | M |
| 2 | JSON encode + round-trip fixtures | completes the `apollo:json` channel in both directions | S-M |
| 3 | Transport bundle: sticky format, REGISTER intersection, handshake reset, 32,767 cap | four independent correctness bugs, cheap to test | S |
| 4 | Roundtrip replies: modstatus, transfer `request_id`, pingmarker | server-visible behaviour, proto is the only contract for pingmarker | M |
| 5 | Packet-enrichment emission | largest behaviour gap, needs option-flag plumbing | M |

*(L = days, M = a week or two, S = hours-to-a-day, matching the scale used by research/46.)*

---

## 7. Ten-line summary

1. BSR Apollo schema re-downloaded today: 60 protos, 29,634-byte zip, byte-identical to our vendored copy.
2. `apollo-protos` Maven still 0.2.10; no wire-schema change since dossier 03.
3. Official Apollo repo head `6aea5f9` (2026-12-02), release v1.3.0, MIT; docs source is public.
4. Docs inventory: 35 developer module pages, 2 private pages, 22 public module dirs, 6 protobuf pages.
5. Seven proto families have no docs page; `pingmarker` is the notable one for our roundtrip work.
6. Six module pages are option-only APIs with no proto family (combat, glint, saturation, serverrule, autotexthotkey, modstatus).
7. Our crate references all 38 families and `ApolloAnyMessage` handles 38 variants plus `Unsupported`.
8. Gap 46:L141 "11 families" and L153 "mock server none" are stale; the fixture corpus is 38 families / 105 cases.
9. Remaining Apollo work is behaviour: JSON decoders + encode, sticky format, REGISTER intersection, handshake reset, 32,767 cap, modstatus/transfer/ping roundtrips, packet enrichment.
10. Top pick: generate typed JSON decoders from the now-verified stable schema, then the transport bundle.
