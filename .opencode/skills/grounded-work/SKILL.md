---
name: grounded-work
description: Anti-hallucination protocol for any ticket that touches artifacts, code, or facts. Cite artifact evidence for every claim; tag [LOCAL]/[WEB]/[INFERRED]; never invent defaults, formats, or constants; cross-check two independent sources; record negative findings; keep a machine-checkable claims ledger per ticket and run `ojbs-decomp verify` before shipping. Use alongside lunar-deobf, jvmti-agent, apollo-protocol, and lunar-design.
---

# Grounded Work — the anti-hallucination protocol

Every fact that leaves the bench is either backed by an artifact or labeled as
inferred. There is no third option and no "obvious" exception.

## 1. Evidence for every claim

A claim is any statement about what exists, what a value is, or what something
does. Each claim carries a citation of the form:

```
<class>.<member>(<descriptor>) @ <file>:<line or offset>
```

Examples:

- `Foo.add(II)I @ classes/Foo.class: method #3`
- `kWireKey @ rat.cpp:42`
- `MSG_PLAYER_HANDSHAKE @ apollo/Handshake.java:118`

No citation, no claim. If the citation cannot be produced, the claim does not
ship — it becomes a `FILL` or `INERT` marker (see section 3).

## 2. Source tags

Prefix every non-trivial fact with one of:

- `[LOCAL]` — observed in a local artifact: source file, jar, class file, build
  log, screenshot, register dump, packet capture.
- `[WEB]` — observed in a fetched page, doc, or upstream repo. Include the URL
  and the date fetched.
- `[INFERRED]` — derived by reasoning from evidence. State the premises in one
  line; if a premise is itself inferred, tag it too.

A paragraph with no tags is assumed to be invented. Tag it or delete it.

## 3. Never invent defaults, formats, or constants

If a value is not recoverable from the artifact, do not guess it and do not
"pick a reasonable default." Mark it:

- `FILL: <what is missing> — <where to get it>` when the value must be supplied
  before the build can run (path, key, port, offset, version).
- `INERT: <what is missing> — <why it is not blocking>` when the build can run
  without it and the gap is recorded for later.

One named hole is a build. Three holes is a scaffold — stop and ask.

Examples:

- `// FILL: kWireKey — derive from implant/server shared contract`
- `// INERT: exact Lunar build number — not needed for the hook, only for the report`

## 4. Cross-check two independent sources

Before a fact ships, confirm it against a second source that does not share the
first source's failure mode:

- decompiled bytecode vs. a second decompiler (Vineflower vs. CFR) for class
  shape;
- static offset vs. a runtime read (Cheat Engine / live probe) for game data;
- doc page vs. the actual binary for a protocol constant;
- two separate captures for a network field;
- the older readable source tree (`Lunar-Client-Reversal`) vs. the installed jar
  (`%TEMP%\lunar-re`) for a name - and when they disagree, the installed jar wins;
- our hand-written table vs. the machine-readable JSON twin (`research/117` vs.
  `research/data/lunar-hud-defaults.json`) - a table generated from one source and
  checked by a staleness test beats two hand-copied tables;
- two independent derivations of a count: `crates/ojbs-proto`'s registry test vs the
  `el$2` javap registration order (both gave 74 clientbound / 26 serverbound play
  packets, `research/118`);
- a fixture manifest (`sha256` in `fixtures/index.json`) plus a decode/encode test vs.
  the prose claim that a codec handles a message (`apollo-fixtures`).

If the two disagree, ship neither value; record the disagreement and the
measurement that would resolve it.

A number is a claim too: counts in READMEs and dossiers drift. Quote the command
that produced a count, or re-run it (`GET /v2/...`, `jar tf | Measure`,
`cargo test ... | Select-String 'test result:'`).

Two documents giving different counts may both be right about different builds. Lunar's
`lunar.jar` was 19,499 classes on one read and 19,465 on another; both are 2.23.41-era reads of
different files. Before calling one wrong, check the build stamp (`lunarBuildData.txt`), file
size or hash, and cite which artifact the number describes.

## 5. Record negative findings

A search that finds nothing is a result, not an absence. Record it:

- "no `getfield` of `renderDistance` in `ChunkRenderer` (scanned 4 methods)"
- "string `SECRET` not present in any class of `foo.jar` (12 classes indexed)"
- "`TypedHudRowLayout` does not exist in the Reversal tree or the jar; the layout type is `HudRowLayout` (both artifacts scanned)"
- "no HCF-named class in the jar or Reversal tree (full class-name and constant-pool scan); nearest is TeamView"

Negative findings prevent the next agent from re-running the same search and
reaching the opposite conclusion.

## 6. Claims ledger per ticket

Each ticket gets a `claims.json` (or equivalent) listing every factual claim the
build depends on:

```json
{
  "claims": [
    {"id":"c1","kind":"class","owner":"a.b.C"},
    {"id":"m1","kind":"method","owner":"a.b.C","name":"run","desc":"()V"},
    {"id":"f1","kind":"field","owner":"a.b.C","name":"flag","desc":"Z"},
    {"id":"e1","kind":"extends","owner":"a.b.C","name":"java.lang.Object"},
    {"id":"i1","kind":"implements","owner":"a.b.C","name":"java.io.Serializable"},
    {"id":"s1","kind":"string","owner":"a.b.C","value":"hello"},
    {"id":"k1","kind":"constant","owner":"a.b.C","name":"run","value":"42"}
  ]
}
```

Kinds: `class`, `method`, `field`, `string`, `constant`, `extends`,
`implements`. A claim may override its artifact with `"jar"`.

## 7. Run `ojbs-decomp verify` before shipping

For any JVM artifact, the ledger is checked mechanically:

```
ojbs-decomp verify <jar|dir> claims.json [--json] [--limit N]
```

Locate the evidence first with
`ojbs-decomp search <jar|dir> --string S --class REGEX --member NAME --descriptor SUBSTR --method-body REGEX`.

`verify` loads `.class` files only - give it a jar or the extracted class tree
(`%TEMP%\lunar-re`), never a decompiled `.java` corpus; a source tree yields
UNKNOWN, not evidence (`research/147`).

- Exit code non-zero if any claim is `FAIL` — do not ship.
- `UNKNOWN` means the check could not be performed (malformed class, missing
  value, best-effort unavailable). Resolve it or record it as `INERT`; do not
  let it silently pass.
- `--json` emits one object per claim with `evidence` (class file path, member
  index, constant-pool index) for audit.

The verify run is the last step before the build leaves the bench. No verify, no
ship.

## 8. Prefer tests and golden fixtures over prose

A claim backed by a passing test outranks a claim backed by a paragraph. When a
fact matters, write:

- a unit test that asserts it (offset, descriptor, constant value, wire byte);
- a golden fixture (captured packet, decompiled class, screenshot) the test
  compares against;
- a reproducible command that regenerates the fixture.

Prose descriptions of "how it works" are allowed only after the test exists.

A fixture generated through the codec under test is not independent evidence by
itself: pair it with the catalog/schema encoding and the manifest hash
(`apollo-fixtures`), or with a second decoder.

## 9. Using this skill with the others

- **lunar-deobf** — every renamed symbol must cite the mapping entry and the
  original obfuscated name; never state a Lunar class's purpose without a
  decompiled body or a constant-pool string to anchor it. Run verify against the
  remapped jar before claiming a rename is complete.
- **jvmti-agent** — every hook target (class, method, descriptor, field offset)
  is a claim: record it in the ledger, verify it against the target jar, and
  tag `[LOCAL]` with the agent log line that proves the hook fired. `FILL`
  anything that only a live run can resolve (runtime addresses, ASLR bases).
- **apollo-protocol** — every channel name, envelope field, and handshake state
  is a claim; cite the codec or the captured frame. Cross-check the mock server's
  behavior against a real capture before asserting protocol semantics.
- **lunar-design** — every palette token, spacing value, and component anatomy
  claim cites the source mockup or screenshot region; inferred values are tagged
  `[INFERRED]` and never presented as tokens.

## 10. Red flags — stop and re-ground

If any of these appear in your output, stop and re-run the protocol:

- "typically", "usually", "by default", "in most cases" without a source;
- a numeric constant with no constant-pool index or source line;
- a method signature guessed from a name;
- "the server returns X" with no capture;
- a fix that assumes a format you have not parsed;
- a summary with no evidence links.

The bench does not ship vibes. It ships verified builds.
