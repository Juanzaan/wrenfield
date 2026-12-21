---
name: gameipc-auth
description: Lunar's launcher<->game auth over GameIPC - the loopback WebSocket on 28190-28219, the lc-handshake protobuf header, the game's READY gate, AuthService RefreshAccount/AddAccount, our game_ipc and IpcServe implementation, token redaction rules and how to test it.
---

# GameIPC auth (launcher <-> game)

The Lunar launcher hosts a loopback WebSocket; the game connects to it and
the two exchange protobuf frames. The game treats the launcher as "open" only
while that connection is **READY**: `lirmqdabnqhqnc` (the game's GameIPC client)
is ready once the socket is open, and `dvrteddoskzfmj` reports `launcher_not_open`
when it is null or not ready. That READY gate - not a file or process scan - is
what makes login work, so a launcher-side host must actually be serving when
Genesis starts.

## Address and transport

- `ws://127.0.0.1:<ipcPort>`, default **28190**, range **28190..=28219**. The
  launcher walks the range; the chosen port is passed as Genesis `--ipcPort`.
- Loopback only. There is no authentication beyond the handshake identifiers,
  so never bind a real interface and never expose it.
- Lunar's own sockets split by namespace: `/game` for the game and
  `/launcher-v3` for the launcher, with matching authenticator initiators
  `GAME_WEBSOCKET` vs `LAUNCHER_WEBSOCKET`. Details: `lunar-network`.
- The HTTP upgrade carries the **`lc-handshake`** header: base64 of
  `lunarclient.gameipc.handshake.v1.Handshake{1 launch_id, 2 process_id,
  3 installation_id}`. Identity comes from `--launchId` and `--installationId`.
  Lunar's launcher closes with **4401** on an installation-id mismatch.
- Frames are binary protobuf envelopes:
  `LauncherboundIPCMessage{request_id, service, method, input, full_method,
  input_name, input_full_name}` and `GameboundIPCMessage{rpc_response |
  push_notification(Any)}`.

## Auth RPCs

- `AuthService.RefreshAccount` - the game asks the launcher to rotate its
  token. The launcher resolves the account from `accounts.json` (by UUID or the
  active id), calls the Microsoft -> Xbox -> Minecraft refresh, writes the new
  profile back to the store, and replies `RefreshAccountResponse{success,
  error}`. Error enum values include `Unspecified`, `AccountsFileEmpty`,
  `MissingRefreshToken`.
- `AuthService.AddAccount` - the account-adding flow; reply
  `AddAccountResponse`/`AddAccountError`.
- Other services answered by our host: Promotion (`CheckPendingPromotion`),
  Tebex/PayNow capability checks, Location (`UpdateFocus`, `UpdateLocation`),
  Chat (`ReceiveMessage`), Browser (`OpenUrl`), Launch (`LaunchGame`), Styngr
  radio (`FetchState`, `FetchPlaylists`, empty for the rest).
- Independent implementation: Celestial's `GameWebsocketServer` on 28190 answers
  `AuthService` (including `RefreshAccount`), `OpenMicrosoftPopup`, `OpenUrl` and
  `CheckPendingPromotion`; its legacy auth server on 28189 is marked deprecated
  ("Moonsworth changed its auth method since 2024/4") (`research/150` §2.5).

## Our implementation

| Path | Role |
|---|---|
| `crates/ojbs-launch/src/game_ipc/websocket.rs` | RFC 6455 server: reads `lc-handshake`, computes `Sec-WebSocket-Accept`, exchanges binary frames, `CLOSE_INSTALLATION_MISMATCH = 4401` |
| `crates/ojbs-launch/src/game_ipc/wire.rs`, `messages.rs`, `common.rs`, `services.rs` | bounded protobuf codec, all harvested messages, service names/type URLs |
| `crates/ojbs-launch/src/game_ipc/server.rs`, `client.rs`, `transport.rs` | generic hosting/connecting, TCP length-prefixed transport (ours), retry |
| `crates/ojbs-launch/src/genesis.rs` (`IpcServe`, `LauncherIpcHandler`) | the launcher half used by Genesis: binds the port, logs connections, dispatches the RPCs, uses `LunarStore` + `refresh::apply_profile` |

`IpcServe::start` binds the preferred port or walks the range, and the bound
port is what Genesis receives. On connect it logs launchId/installationId/pid.
If the game's installation id differs from ours it logs a note but accepts
(Genesis may not forward ours); Lunar itself would close 4401.

## Token redaction rules

- Tokens never reach a log, an error string, or a summary file. Log only the
  account's display name, the success boolean and the error enum.
- URLs are logged as scheme + host only (`redacted_url` in `genesis.rs`),
  because query strings carry tokens.
- `accounts.json` is backed up/restored as raw bytes; never print its contents.
- Do not put a real access token on a command line you will paste or log. The
  `-KeepAccounts` sentinel is the literal `1`, not a real token.

## How to test

```powershell
cargo test -p ojbs-launch --offline game_ipc
```

Tests live in `crates/ojbs-launch/src/game_ipc/tests.rs`: wire hostile input,
framing bounds, handshake decode, the WebSocket upgrade, every service round
trip, reconnect/retry, loopback refusal, push queue. Bind **port 0** in new
tests, never 28190, so a real Lunar launcher or a parallel agent cannot collide.

End to end:

1. `ojbs-launch genesis --dry-run` - confirm `--ipcPort` and `--launchId` in the argv.
2. `tools\genesis-live.ps1 -DryRun`, then a real run. The launcher log must show
   `gameipc     listening on ws://127.0.0.1:<port>` followed by
   `gameipc     game connected (launchId=... installationId=... pid=...)`.
3. With `-KeepAccounts` (sentinel token) the real account signs in; the game log
   shows the server join. Without it, the offline swap joins and restores.

A run proves the READY gate was satisfied and the auth RPCs were answered. It
does not prove wire compatibility with Lunar's launcher beyond the payloads -
the framing and the handshake reply in the TCP transport are ours.
