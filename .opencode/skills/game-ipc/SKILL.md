---
name: game-ipc
description: Work on Lunar's launcher<->game IPC - port 28190, the lunarclient.gameipc protobuf services, handshake, our crates/ojbs-launch/src/game_ipc implementation, loopback-only security and how to test it. Use when adding a GameIPC message or service, debugging the handshake or framing, or deciding what the real Lunar transport does differently.
---

# GameIPC (launcher <-> game)

Lunar's launcher and game talk over a local socket. Our implementation is the
library module `crates/ojbs-launch/src/game_ipc/` (exported as `ojbs_launch::game_ipc`,
`pub mod game_ipc;` in `crates/ojbs-launch/src/lib.rs`). It is not yet wired into the
`ojbs-launch` CLI/launch command - it is a tested library, not a live channel.

## Port and direction

| Fact | Value |
|---|---|
| Default port | `28190` (`DEFAULT_PORT`; Lunar's `--ipcPort` launch argument, `research/43`) |
| Port range | `28190..=28219` (`PORT_RANGE`; the launcher walks it, `research/88`) |
| Who listens | Lunar's launcher hosts the server; the game connects as the client |
| Address | loopback only, `127.0.0.1` |

`GameIpcServer::bind` refuses a non-loopback address with `Error::NonLoopback`. The
protocol has **no authentication** beyond the identifiers in the handshake
(`launch_id`, `process_id`, `installation_id`), so never expose it on a real
interface and never log the identifiers or any token near it (`research/09`
records the public audit of Lunar's unauthenticated `ws://127.0.0.1:28190`).

## Protos

Harvested under `lunarclient.gameipc.*` (see `research/93` and
`research/data/lunar-protocol-protos/proto/extracted/`):

- services: `handshake`, `launch`, `auth`, `browser`, `chat`, `location`, `paynow`,
  `promotion`, `store`, `styngr` (`StyngrRadioService`), `tebex` - the `Service`
  enum in `services.rs` carries each package and short name.
- handshake payload: `handshake.v1.Handshake{ 1 launch_id, 2 process_id,
  3 installation_id }`.
- RPC envelope: `protocol.v1.LauncherboundIPCMessage{ request_id, service, method,
  input, full_method, input_name, input_full_name }` and
  `GameboundIPCMessage{ rpc_response | push_notification (Any) }`.
- pushes use `google.protobuf.Any` type URLs `type.googleapis.com/<package>.<Message>`
  (`Service::type_url`).

## Transport - ours vs Lunar's

The harvested protos define the payloads, not the framing. Research says the real
Lunar transport is a WebSocket (`ws://127.0.0.1:28190`) with the handshake in the
`lc-handshake` subprotocol header as base64 protobuf. Our module implements the
protobuf payloads faithfully and adds a documented transport of its own:

- TCP with a **4-byte big-endian length prefix** (`LENGTH_PREFIX_BYTES`);
- the handshake is the first RPC frame
  (`HANDSHAKE_SERVICE = lunarclient.gameipc.handshake.v1.HandshakeService`,
  method `Handshake`);
- the server replies `HandshakeResponse{ protocol_version, minimum_protocol_version }`
  which is **ours, not Lunar's** - the dump has no reply message, version field or
  framing;
- `PROTOCOL_VERSION = 1`, `MIN_PROTOCOL_VERSION = 1`.

Do not claim wire compatibility with real Lunar. The payloads are faithful; the
transport is ours.

## Bounds - never lift them

| Cap | Value |
|---|---|
| `MAX_FRAME_BYTES` | 1 MiB |
| varint length | max 10 bytes, overlong fails closed |
| nesting | capped by the wire codec |
| connect / read / write timeout | 3 s / 10 s / 10 s (`TransportConfig`) |
| push queue | bounded, drops counted (`dropped_pushes`) |

Every length-delimited field is checked against the bytes remaining before
allocation; a bad frame is `Error::Wire`, an oversized prefix `Error::FrameTooLarge`,
never a resize. Hostile input fails closed.

## API shape

Client (`client.rs`):

```rust
ClientConfig::new(Handshake { launch_id, process_id, installation_id })
    .with_addr(addr)          // default 127.0.0.1:28190
    .with_transport(TransportConfig::default())
    .with_retry(RetryPolicy::default());
GameIpcClient::connect(config)?;          // or connect_with_retry
client.call::<Res>(RpcCall::new(Service::Launch, "LaunchGame", &request))?;
client.send_push(Service::Chat, &message)?;
let mut session = client.into_session()?; // background reader, call() from any thread
```

Server (`server.rs`):

```rust
let server = GameIpcServer::bind(addr, ServerConfig::default())?;
let mut connection = server.accept(&mut handler)?;
connection.handshake();                 // verified Handshake
connection.send_response(request_id, &reply)?;
connection.send_push(Service::Launch, &push)?;
connection.serve(&mut handler)?;
```

`GameIpcHandler` implements `handshake(&Handshake) -> HandshakeResponse` and
`on_request(&LauncherboundIpcMessage) -> Vec<Outbound>`; `Outbound::response` /
`Outbound::push` build the envelopes.

## How to test

```powershell
cargo test -p ojbs-launch --offline game_ipc
```

Tests live in `crates/ojbs-launch/src/game_ipc/tests.rs` (wire hostile input, framing,
handshake + version negotiation, reconnect/retry, loopback refusal, session pushes,
every message family round trip). Bind port 0 in new tests - never 28190 - so parallel
agents and a real Lunar launcher cannot collide. On 2026-12-19 `ojbs-launch` ran 383
tests green.

## Pitfalls

- The handshake response and framing are ours; a real Lunar launcher will not speak
  this TCP transport. Say "payload-faithful, transport-ours" in any report.
- Never bind `0.0.0.0`; the `NonLoopback` check is the only thing standing between an
  unauthenticated RPC surface and the LAN.
- Check the length prefix before allocating; a peer that announces a 4 GiB frame must
  get `FrameTooLarge`, not an OOM.
- A version mismatch is a handshake error, not a retry: `connect_with_retry` gives up
  on `VersionMismatch` and `UnexpectedHandshake`.
- The service name in field 2 may be short or fully qualified - the dump does not
  say, and `RpcCall::to_message` documents its choice (fully qualified). Do not
  silently change it; both sides must agree.
