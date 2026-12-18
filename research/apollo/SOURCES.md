# research/apollo provenance

Collected 2026-12-17 for `research/03-apollo-protos.md`.

- `protos/` — verbatim copy of the Buf Schema Registry module archive
  <https://buf.build/lunarclient/apollo/archive/main.zip> (module page <https://buf.build/lunarclient/apollo>).
  60 `.proto` files.
- `descriptor_set.bin`, `catalog.json` — reconstructed from the generated Java classes inside
  `com.lunarclient:apollo-protos:0.2.10`
  (<https://repo.lunarclient.dev/com/lunarclient/apollo-protos/0.2.10/apollo-protos-0.2.10.jar>).
  Verified structurally identical (0 diffs) to the BSR archive compiled with `protoc 35.1`.
- `fixtures.json` — canonical Any/body hex + proto JSON fixtures generated from the BSR `.proto` files
  using the field values in the official `LunarClient/Apollo` examples
  (<https://github.com/LunarClient/Apollo>, commit `6aea5f9a21c7406deb33631304c33dc1e126a5b3`).
  Fixture 1 (`DisplayWaypointMessage`) re-encodes byte-for-byte to the `JAVA_DISPLAY` vector in
  `crates/ojbs-core/src/apollo.rs`.
- `mod-options.json` — extracted from `api/src/main/java/com/lunarclient/apollo/mods/impl/Mod*.java`
  at the commit above (102 mod classes, 1,553 option paths).
- `mod-options.docs.json` — extracted from the 99 `https://lunarclient.dev/apollo/developers/mods/*` pages
  (types + defaults).
- `module-options.json` — extracted from `api/src/main/java/com/lunarclient/apollo/module/**/*Module.java`
  (36 modules, option paths + `isClientNotify`).

License: the Apollo project is MIT (`license.txt`, Copyright (c) 2026 Moonsworth). The BSR `.proto` files carry
no separate header; treat them under the same MIT terms with attribution.
