---
name: apollo-fixtures
description: Work the Apollo fixture corpus in crates/ojbs-apollo-mock/fixtures - 105 fixtures across 38 module families, cases.json as input, index.json manifest with sha256, the regeneration example and the scenario runner. Use when adding or changing an Apollo fixture, verifying the manifest, or wiring a fixture into a mock scenario.
---

# Apollo fixtures

The checked-in corpus that proves every Apollo module family decodes and
re-encodes: `crates/ojbs-apollo-mock/fixtures/`.

| File | Role |
|---|---|
| `fixtures/cases.json` | **input** - the hand-written case list: `module`, `case`, `type`, `kind` (`any` or `raw`), `fields`, `notes` |
| `fixtures/<module>/<case>.bin` | the fixture bytes (an Apollo `Any` envelope, or a raw common/hud message body) |
| `fixtures/<module>/<case>.json` | the `apollo:json` twin, written only where a JSON arm exists |
| `fixtures/index.json` | **generated** manifest: `schema`, `generated_from`, `module_count`, `fixture_count`, `modules` counts and one entry per fixture (`module`, `case`, `type_url`, `sha256`, `notes`, `kind`, `json`, `canonical`) |

Current corpus: 105 fixtures, 38 modules (2-3 each), 80 JSON twins. Every
module family in `crates/ojbs-core/src/apollo/` is covered.

## Regenerate

```powershell
cargo run -p ojbs-apollo-mock --example gen_fixtures
```

`crates/ojbs-apollo-mock/examples/gen_fixtures.rs`:

1. loads the proto schema from `research/apollo/catalog.json`;
2. clears the per-module fixture directories (keeps `cases.json`);
3. encodes every case from `cases.json` field values against the catalog
   schema - independent of our decoder;
4. for `kind: any`, normalises through `ojbs-core` `decode_any_ext` /
   `encode_any_ext`, asserts decode-equal and the 32,767-byte plugin payload
   cap, and records `canonical: false` when the codec's field order differs
   from the catalog encoding;
5. writes the JSON twin through the mock's `json_encode` / `json_encode_module`
   and round-trips it for byte stability;
6. writes `index.json` with the sha256 of every `.bin`.

`kind: raw` fixtures are the common/hud bodies recoded through the raw core
codec (`PlayerLocation`, `ItemStackIcon`, `Component`, `HudPosition`).

## Verify

```powershell
cargo test -p ojbs-apollo-mock --offline fixtures
```

`crates/ojbs-apollo-mock/tests/fixtures.rs` reads `index.json` and asserts:

- all 38 modules have 2-3 fixtures, `fixture_count` equals the entry count;
- every manifest entry has the required string fields and a 64-hex sha256;
- every `.bin`'s sha256 matches the manifest;
- every fixture decodes through `handle_inbound` and re-encodes byte-identically;
- every JSON fixture traverses the mock's JSON handler;
- 5 raw fixtures (common 3 + hud 2) go through their raw codecs.

A fixture change without a matching `index.json` fails here - never hand-edit
either file.

## Use in a scenario

Scenarios are `crates/ojbs-apollo-mock/scenarios/*.json`; the runner is
`crates/ojbs-apollo-mock/src/{scenario,runner}.rs`.

```powershell
cargo run -p ojbs-apollo-mock -- run crates\ojbs-apollo-mock\scenarios --agent in-process --verbose
cargo run -p ojbs-apollo-mock -- run crates\ojbs-apollo-mock\scenarios\team_update.json
cargo run -p ojbs-apollo-mock -- --bind 127.0.0.1:25565 --scenario crates\ojbs-apollo-mock\scenarios\team_update.json
```

Scenario steps (`scenario.rs`): `expect_client_register`, `send_fixture`
(`fixture: "module/case"`, `encoding: auto|binary|json`), `send_raw`,
`expect_agent_state`, `sleep_ms` (0..=10000), `expect_reply`, `disconnect`,
`reconnect`. Both spellings work: `{"step":"send_fixture","fixture":"team/update"}`
and the terse `{"send_fixture":"team/update"}`. Unknown steps and fields,
oversized files and `..` fixture names are rejected before any step runs.

Every `scenarios/*.json` runs in `cargo test -p ojbs-apollo-mock`. Read
`scenarios/README.md` for the coverage table.

## Add a fixture

1. Make sure the message type is in the codec (`apollo-protocol` skill) and the
   family test passes.
2. Add one case object to `fixtures/cases.json` with real field values from the
   proto (number, zigzag, fixed, repeated, enum name or number, nested message,
   `{"$bytes":"hex"}` for bytes).
3. Regenerate and check the output count grew by one.
4. `cargo test -p ojbs-apollo-mock --offline`.
5. If a scenario should exercise it, add a `send_fixture` step and any probe.

## Rules

- `cases.json` is the source; `.bin`, `.json` twins and `index.json` are
  generated. Never edit them by hand.
- The catalog schema is the independent encoder; the codec normalisation is a
  check on top, not the source. When `canonical` is false, the note says why.
- Fixtures are byte-exact evidence: never regenerate from a changed decoder just
  to make a test pass.
- Keep fixtures committed under the 32,767-byte plugin payload cap.
- A new family means a codec, a case, a scenario where stateful, and a green
  `cargo test -p ojbs-core -p ojbs-apollo-mock -p ojbs-agent`.
