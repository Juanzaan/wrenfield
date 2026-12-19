# Apollo mock scenarios

Replayable sequences for `ojbs-apollo-mock run`. Every `*.json` here is run as
part of `cargo test -p ojbs-apollo-mock`.

| file | covers |
|---|---|
| `handshake.json` | server `REGISTER`, client `REGISTER` + `PlayerHandshakeMessage`, first push over the intersection |
| `team_update.json` | team roster update and reset |
| `waypoint_display_reset.json` | two waypoint displays (hidden flag), probe of location/color, raw reset |
| `hologram.json` | hologram display, second display, reset |
| `chat.json` | chat tabs, popup, live message, `sleep_ms` |
| `reconnect.json` | disconnect, reconnect, re-`REGISTER`, state persistence across sessions |

Format and probes are documented in `src/scenario.rs` and `run --help`.

## Agent mode

`--agent in-process` (default) decodes every push with the `ojbs_core` Apollo
codecs and applies it to a bounded in-process model (`AgentModel` in
`src/runner.rs`): typed state for waypoints, beams, borders, cooldowns,
notifications, titles, team, staff mods, holograms and chat, plus per-module
counters and last summaries for every other family. `expect_agent_state`
probes that model.

`--agent <ojbs_agent.dll>` is accepted for interface compatibility and the
path is checked, but live DLL driving is not wired: the agent needs the client
process, not just the DLL. The run still asserts with the in-process model and
the summary says `agent=external dll ... (not driven)` so the difference is
visible in the output.

What in-process mode does not prove: the agent's own `ApolloModuleState`
(JNI/render push, expiry deadlines at a wall clock, its per-family caps).
