# Vendored crates

Offline vendoring for the ojbs texture pipeline (`crates/ojbs-render`). All three
crates are pure Rust with no build script and no `unsafe` (upstream `#![forbid(unsafe_code)]`).
They are excluded from the Cargo workspace in the root `Cargo.toml` and pulled in
by path dependency from `crates/ojbs-render`.

| Directory | Crate | Version | License | Source archive (SHA-256) |
|---|---|---|---|---|
| `image-webp/` | `image-webp` | 0.2.5 | MIT OR Apache-2.0 | `https://static.crates.io/crates/image-webp/image-webp-0.2.5.crate` — `7c8d2831f3eb9706eeac62164959a288f12c047a3c53b353c6c00d5d60eb5c7f` |
| `byteorder-lite/` | `byteorder-lite` | 0.1.0 | Unlicense OR MIT | `https://static.crates.io/crates/byteorder-lite/byteorder-lite-0.1.0.crate` — `8f1fe948ff07f4bd06c30984e69f5b4899c516a3ef74f34df92a2df2ab535495` |
| `quick-error/` | `quick-error` | 2.0.1 | MIT/Apache-2.0 | `https://static.crates.io/crates/quick-error/quick-error-2.0.1.crate` — `a993555f31e5a609f617c12db6250dedcac1b0a85076912c436e6fc9b2c8e6a3` |

License files kept verbatim next to each crate:
`image-webp/LICENSE-MIT`, `image-webp/LICENSE-APACHE`,
`byteorder-lite/LICENSE-MIT`, `byteorder-lite/UNLICENSE`,
`quick-error/LICENSE-MIT`, `quick-error/LICENSE-APACHE`.

## Local modifications to the extracted crates

- `image-webp/Cargo.toml`: `byteorder-lite` and `quick-error` dependencies now
  point at `../byteorder-lite` and `../quick-error` via `path`; dev-dependencies
  (`paste`, `png`, `rand`, `webp`) removed because they are not vendored and are
  not needed to build the library. `Cargo.lock` removed.
- `byteorder-lite/Cargo.toml`: dev-dependencies (`quickcheck`, `rand`) removed.
  No dependency graph change (none).
- `quick-error/Cargo.toml`: normalized from upstream `Cargo.toml.orig`, no
  dependency change. `Cargo.lock` removed.
- No source files (`src/**`) were modified.

`image-webp` is used both for decoding (library) and for generating tiny
lossless WebP fixtures inside `crates/ojbs-render` tests — no binary fixtures
are checked in, so no upstream test data is redistributed.
