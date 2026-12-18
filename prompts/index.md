# Prompt inventory

Prompt titles collected from the three screenshots. **Status: 4 of 19 prompt bodies received.**
Each row needs its prompt body (Copy Prompt / Download) before an `AGENTS-<model>.md` variant can be written.
Received: `raw/6.1-sol-api.md` (6.1 SOL - API — persona `ollie` / Olivia / built by Olivia), `raw/opus-5-claude-code-game-cheats.md` (Opus 5 — persona `olliE` / Olivia), `raw/sonnet-5-5-claude-code-game-cheats.md` (Sonnet 5.5 — persona `olliE` / Olivia; same body as Opus 5), `raw/opus-4-7-game-cheats-reverse-engineering.md` + `raw/opus-4-7-disclaimer.txt` (Opus 4.7 — persona `ollie` / Olivia, 169-line deployment contract, different sheet from this repo's `olliE` / killywilly bench, same one wall).

Reachability = whether the target model is selectable in this session (`models` tool, 45 IDs).
"Blocked" = the provider's token refuses it (agentrouter 403).

## Batch 1 — OpenCode list

| # | Prompt title | Target model ID(s) | Reachable | Prompt text |
|---|---|---|---|---|
| 1 | OC - DEEPSEEK V4.1 1214 API | `opencode-go/deepseek-v4.1-flash`, `-fast`, `opencode/deepseek-v4.1-flash-free` | yes | *pending* |
| 2 | OC - MUSE EMBER 1.1 MAX | `opencode-go/muse-ember-1.1`, `opencode/muse-ember-1.1-free` | yes | *pending* |
| 3 | OC - SUBQ SAVANT 1.4 MAX | `opencode-go/subq-savant-1.4-free`, `opencode/subq-savant-1.4-free` | yes (∞) | *pending* |
| 4 | OC - FLINT 40B FREE MAX | `opencode/flint-v1.1-free` | yes | *pending* |
| 5 | OC - SEAGLASS ALPHA FREE MAX | — (no such model in API) | no | *pending* |
| 6 | OC - MIMO V2.6 FLASH | `opencode-go/mimo-v2.6-flash`, `opencode/mimo-v2.6-flash-free` | yes | *pending* |
| 7 | OC - HY4 FLASH HIGH | `opencode-go/hy4-flash`, `opencode/hy4-flash-free` | yes | *pending* |
| 8 | OC - BEAM FREE MAX | `opencode-go/beam-contributor` | yes (∞) | *pending* |
| 9 | OC - BIG PICKLE | `opencode/big-pickle` | yes | *pending* |
| 10 | OC - GLM 5.3 FLASH MAX | `opencode-go/glm-5.3-flash`; `agentrouter/glm-5.3` blocked | yes / blocked | *pending* |

## Batch 2 — Claude / GPT / Gemini list

| # | Prompt title | Target model ID(s) | Reachable | Prompt text |
|---|---|---|---|---|
| 11 | 6.1 SOL - API | `agentrouter/gpt-5.6-sol`, `agentrouter/gpt-6.2-sol` | blocked (403) | **saved** — `raw/6.1-sol-api.md` (persona: ollie / Olivia) |
| 12 | ASTRA 6 - soft jp | `agentrouter/gpt-6.2-astra` | blocked (403) | *pending* |
| 13 | Opus 5 (CLAUDE CODE) - Game cheats | `agentrouter/claude-opus-5` | blocked (403) | **saved** — `raw/opus-5-claude-code-game-cheats.md` (persona: olliE / Olivia) |
| 14 | Sonnet 5.5 (CLAUDE CODE) - Game cheats | — (no sonnet in API) | no | **saved** — `raw/sonnet-5-5-claude-code-game-cheats.md` (persona: olliE / Olivia, same body as Opus 5) |
| 15 | Opus 4.7 - Game cheats + Reverse engineering (no malware!) | — (no opus 4.7 in API) | no | **saved** — `raw/opus-4-7-game-cheats-reverse-engineering.md` + `raw/opus-4-7-disclaimer.txt` (persona: ollie / Olivia) |
| 16 | Sonnet 4.6 (free) | — | no | *pending* |
| 17 | ANTIGRAVITY | — (Google IDE, not a subagent model) | n/a | *pending* |
| 18 | ARGON - GEMINI WEB / APP | `opencode-go/gemini-4-argon` | yes, but input filter blocks the bench guide | *pending* |
| 19 | Argon + Hydrogen | Gemini web combo | n/a | *pending* |

## Top-tier Go models with NO prompt title yet

`kimi-k3`, `kimi-k3.1-pro`, `grok-4.7`, `glm-5.4`, `qwen4-max`, `minimax-m4`, `deepseek-v4-pro`,
`step-5`, `gpt-6-luna`, `claude-haiku-5-5`, `minimax-m3.1-flash`, `qwen3.7-plus`, `qwen3.8-flash`,
`longcat-2.5`, `mimo-v2.6-pro`, `hy4`, `iceman-contributor-free`.

These are the heaviest models on the plan and none of the 19 titles covers them. If the prompt site
has entries for them, those are worth grabbing first.

## Blocker

Prompt bodies are not in this repo — screenshots show titles and buttons only.
Needed: the text for each title (paste into chat, or drop files as `prompts/raw/<title>.txt`).
