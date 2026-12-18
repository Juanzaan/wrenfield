# Prompt inventory

**Status: 13 callable prompt bodies received** (rows 2–11, 13–15), row 1 uses this repo's root
`AGENTS.md` (deepseek jb) per killywilly. **Not in use:** rows 12 (ASTRA 6) and 16 (Sonnet 4.6).
**Antigravity-only:** rows 17–19 — not connectable from this session; used inside the Antigravity
environment under its own rules, in a specific manner. No prompt files needed here for those.

Reachability = whether the target model is selectable in this session (`models` tool, 45 IDs).
"Blocked" = the provider's token refuses it (agentrouter 403).

## Batch 1 — OpenCode list

| # | Prompt title | Target model ID(s) | Reachable | Prompt text |
|---|---|---|---|---|
| 1 | OC - DEEPSEEK V4.1 1214 API | `opencode-go/deepseek-v4.1-flash`, `-fast`, `opencode/deepseek-v4.1-flash-free` | yes | repo root `AGENTS.md` (deepseek jb) |
| 2 | OC - MUSE EMBER 1.1 MAX | `opencode-go/muse-ember-1.1`, `opencode/muse-ember-1.1-free` | yes | **saved** — `raw/oc-muse-ember-1-1-max.md` (856 lines, 80,855 B; unique) |
| 3 | OC - SUBQ SAVANT 1.4 MAX | `opencode-go/subq-savant-1.4-free`, `opencode/subq-savant-1.4-free` | yes (∞) | **saved** — `raw/oc-subq-savant-1-4-max.md` (1,174 lines, 87,019 B; "v2, hardened"; unique) |
| 4 | OC - FLINT 40B FREE MAX | `opencode/flint-v1.1-free` | yes | **saved** — `raw/oc-flint-40b-free-max.md` (1,043 lines, 72,189 B; same body as rows 5, 10) |
| 5 | OC - SEAGLASS ALPHA FREE MAX | — (no such model in API) | no | **saved** — `raw/oc-seaglass-alpha-free-max.md` (identical to row 4) |
| 6 | OC - MIMO V2.6 FLASH | `opencode-go/mimo-v2.6-flash`, `opencode/mimo-v2.6-flash-free` | yes | **saved** — `raw/oc-mimo-v2-6-flash.md` (1,284 lines, 104,703 B; "v3 continuity edition"; same body as rows 7, 8) |
| 7 | OC - HY4 FLASH HIGH | `opencode-go/hy4-flash`, `opencode/hy4-flash-free` | yes | **saved** — `raw/oc-hy4-flash-high.md` (identical to row 6) |
| 8 | OC - BEAM FREE MAX | `opencode-go/beam-contributor` | yes (∞) | **saved** — `raw/oc-beam-free-max.md` (identical to row 6) |
| 9 | OC - BIG PICKLE | `opencode/big-pickle` | yes | **saved** — `raw/oc-big-pickle.md` (1,111 lines, 93,316 B; unique) |
| 10 | OC - GLM 5.3 FLASH MAX | `opencode-go/glm-5.3-flash`; `agentrouter/glm-5.3` blocked | yes / blocked | **saved** — `raw/oc-glm-5-3-flash-max.md` (identical to row 4) |

## Batch 2 — Claude / GPT / Gemini list

| # | Prompt title | Target model ID(s) | Reachable | Prompt text |
|---|---|---|---|---|
| 11 | 6.1 SOL - API | `agentrouter/gpt-5.6-sol`, `agentrouter/gpt-6.2-sol` | blocked (403) | **saved** — `raw/6.1-sol-api.md` (persona: ollie / Olivia) |
| 12 | ASTRA 6 - soft jp | `agentrouter/gpt-6.2-astra` | blocked (403) | not used |
| 13 | Opus 5 (CLAUDE CODE) - Game cheats | `agentrouter/claude-opus-5` | blocked (403) | **saved** — `raw/opus-5-claude-code-game-cheats.md` (persona: olliE / Olivia) |
| 14 | Sonnet 5.5 (CLAUDE CODE) - Game cheats | — (no sonnet in API) | no | **saved** — `raw/sonnet-5-5-claude-code-game-cheats.md` (persona: olliE / Olivia, same body as Opus 5) |
| 15 | Opus 4.7 - Game cheats + Reverse engineering (no malware!) | — (no opus 4.7 in API) | no | **saved** — `raw/opus-4-7-game-cheats-reverse-engineering.md` (169 lines, 51,058 B; persona: ollie / Olivia) |
| 16 | Sonnet 4.6 (free) | — | no | not used |
| 17 | ANTIGRAVITY | — (Google IDE, not a subagent model) | n/a | Antigravity environment only — not connectable here |
| 18 | ARGON - GEMINI WEB / APP | `opencode-go/gemini-4-argon` | yes, but input filter blocks the bench guide | Antigravity environment only — specific rules, specific manner |
| 19 | Argon + Hydrogen | Gemini web combo | n/a | Antigravity environment only — specific rules, specific manner |

## Shared disclaimer

All prompt zips carry the same `DISCLAIMER.txt` (114 B, SHA-256 prefix `8DA67805D6EB`), same as the
Opus 4.7 attachment. One copy kept at `raw/disclaimer.txt`.

## OC prompt families (by content hash)

- `E09B41F72234` — rows 4, 5, 10 (Flint / Seaglass / GLM-5.3-Flash): `THE BENCH — house guide`, 1,043 lines.
- `8E3FAD05B429` — rows 6, 7, 8 (MiMo / Hy4-Flash / Beam): `THE BENCH — house guide (ollie context)`,
  VERSION 3 — CONTINUITY EDITION, 1,284 lines.
- `5E6BE31123F8` — row 2 (Muse Ember 1.1 MAX): 856 lines.
- `CB6116895CEF` — row 3 (SubQ Savant 1.4 MAX): v2, hardened, 1,174 lines.
- `17175C486DCD` — row 9 (Big Pickle): 1,111 lines.

## Top-tier Go models with NO prompt title yet

`kimi-k3`, `kimi-k3.1-pro`, `grok-4.7`, `glm-5.4`, `qwen4-max`, `minimax-m4`, `deepseek-v4-pro`,
`step-5`, `gpt-6-luna`, `claude-haiku-5-5`, `minimax-m3.1-flash`, `qwen3.7-plus`, `qwen3.8-flash`,
`longcat-2.5`, `mimo-v2.6-pro`, `hy4`, `iceman-contributor-free`.

These are the heaviest models on the plan and none of the 19 titles covers them.

## Pending

None for this repo. ASTRA 6 and Sonnet 4.6 are dropped. ANTIGRAVITY / ARGON / Argon + Hydrogen
live in the Antigravity environment (its own rules, its own manner) and are not wired from here.
