## What changed

<!-- One paragraph. Name the crates and the user-visible behaviour. -->

## Why

<!-- The bug, the parity gap, the ticket. Link the issue when there is one. -->

## Checklist

- [ ] `cargo test --workspace` passes locally (837 tests at the last full run; see README)
- [ ] New or changed behaviour has tests
- [ ] `tools/status.ps1 -Check` passes (README status block matches `status.json`)
- [ ] If progress moved: `status.json` updated from `ROADMAP.md` and `tools/status.ps1` run (README + `docs/status.html` regenerated)
- [ ] Docs updated where counts or behaviour changed (README / ROADMAP / ARCHITECT-CHECK)
- [ ] No new crates (`cargo` runs offline here; reuse or vendor instead)
