# 118 - 1.8.9 networking internals: Netty pipeline, packet ids, plugin messages, compression

Desk: `research/118`. Date: 2026-12-19. Read-only pass. Repo: `C:\Users\jpzan\Downloads\ojbs-lunarclient making`.
Target: Minecraft 1.8.9 (protocol 47) client networking for packet capture and Apollo work.

Evidence tags: **[LOCAL]** = read from the local 1.8.9 jar, local Lunar class dumps, or this repo's
sources; **[WEB]** = public documentation or source fetched this pass; **[INFERRED]** = derived,
not directly observed.

Primary artifact: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar` (8,461,484 B), inspected with
`C:\Users\jpzan\tools\jdk8\bin\javap.exe -p -c -constants -classpath <jar> <classes>`.
An extracted copy of the same jar lives at `%TEMP%\mc189` (2,507 class files). No game files,
`crates/`, `java/` or existing `research/*.md` were modified by this pass.

## 0. TL;DR

- The client pipeline is `timeout -> splitter -> decoder -> prepender -> encoder -> packet_handler`;
  compression is inserted as `decompress`/`compress`, encryption as `decrypt`/`encrypt`. **[LOCAL]**
- `ek` is `NetworkManager`, `el` is `EnumConnectionState`, `fg` is `EnumPacketDirection`,
  `ff` is `Packet`, `em` is `PacketBuffer`. `fg.a` is SERVERBOUND, `fg.b` is CLIENTBOUND. **[LOCAL]**
- Packet ids are assigned by registration order per state and direction, and looked up through a
  Guava `BiMap`: `el.a(fg, ff)` -> `Integer`, `el.a(fg, int)` -> new packet. **[LOCAL]**
- Play state has 74 clientbound and 26 serverbound packets in 1.8.9; this matches
  `crates/ojbs-proto`'s registry test exactly. **[LOCAL]**
- Plugin message ids are `S3F = 0x3F (63)` clientbound and `C17 = 0x17 (23)` serverbound. **[LOCAL]**
- `S3FPacketCustomPayload` accepts up to **1,048,576** payload bytes; `C17PacketCustomPayload`
  accepts up to **32,767**. The channel string is read with a **20-character** cap on both. **[LOCAL]**
- Vanilla 1.8.9 has no REGISTER path of its own: no `REGISTER` string exists in the extracted
  client classes. Lunar and our agent send `C17PacketCustomPayload("REGISTER", ...)` themselves.
  **[LOCAL]**
- Lunar replies to a server `REGISTER` with the intersection of its known channels and the server's
  list, and sends the Apollo handshake once per join generation. **[LOCAL]**
- `lunar:apollo` carries binary `google.protobuf.Any`; `apollo:json` carries the same `Any` as JSON.
  The last inbound Apollo channel selects the outbound format for the session. **[LOCAL]**
- Compression is negotiated by the server (login `S03`, play `S46`); the threshold is a runtime
  value, not a constant. Our mock server defaults to 256. **[WEB]** **[LOCAL]**
- Frame with compression: `[outer length varint][uncompressed length varint][zlib(id + body)]`;
  uncompressed length `0` means the rest is plain. Outer length is capped at a 3-byte varint. **[LOCAL]**
- The decompressor rejects a declared uncompressed length below the threshold, or above 2 MiB.
  It does **not** reject a plain body at or above the threshold. Our `FrameCodec` is stricter. **[LOCAL]**
- Inbound handlers run on the Netty event-loop thread; `PacketThreadUtil` hands the packet to the
  game thread and throws `ThreadQuickExitException` to unwind the Netty thread. **[LOCAL]**
- Outbound `bcy.a(ff)` is the client send queue; `ek.a(ff)` either writes on the event loop or
  schedules a task, under a `ReentrantReadWriteLock`. **[LOCAL]**
- Our agent already hooks chat, plugin in/out, tick, frame and entity render, plus whole-packet
  inbound replay; it injects REGISTER + PlayerHandshake on `MC|Brand`. **[LOCAL]**
- The useful raw-capture hook we do **not** yet have is `en.decode` (id + body before packet
  deserialization) and `eo.a(...)` (id + body at outbound serialization). **[LOCAL]**

## 1. Sources and method

| Source | What it gave | Tag |
|---|---|---|
| `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar` | authoritative class/method/limit evidence for this pass | **[LOCAL]** |
| `javap -p -c -constants` on `ek el em eu ff fg gg im bcy 'ek$5' 'ek$6' ei ej eg eh eq en er eo` | pipeline names/order, packet registry, payload limits | **[LOCAL]** |
| `%TEMP%\mc189` (2,507 extracted classes) | string search: `MC|Brand`, no `REGISTER` | **[LOCAL]** |
| `%TEMP%\lunar-javap\*.txt` (prior javap dumps of the installed Lunar jar) | Lunar REGISTER/Apollo class behaviour | **[LOCAL]** |
| `%TEMP%\lunar-re` (19,499 classes) | **absent in this session's TEMP**; not re-read. Claims attributed to `research/37` instead | **[LOCAL] negative** |
| `research/37-lunar-networking-re.md` | Lunar channel manager, Apollo manager, REGISTER semantics | **[LOCAL]** (prior pass) |
| `research/59-lunar-vanilla-patches-re.md` | Lunar mixin counts on `ek`/`bcy`/`im`/`gg` | **[LOCAL]** (prior pass) |
| `research/01-protocol-dossier.md` | Apollo channel names, protobuf envelopes, legacy `lunarclient:pm` | **[LOCAL]** / **[WEB]** mix |
| `crates/ojbs-agent`, `crates/ojbs-proto`, `crates/ojbs-core` | what we have implemented, our caps and codec behaviour | **[LOCAL]** |
| [minecraft.wiki Java Edition protocol](https://minecraft.wiki/w/Java_Edition_protocol) | protocol hub and links | **[WEB]** |
| [mc-packet-reference 1.8.9](https://mc-packet-reference.netlify.app/1.8.9/) | MCP source cross-check of `NetworkManager` pipeline names, `C17`/`S3F` ids | **[WEB]** |
| [Netty 4.0 ByteToMessageDecoder](https://netty.io/4.0/api/io/netty/handler/codec/ByteToMessageDecoder.html) | decoder contract, reader-index rules, leak pitfalls | **[WEB]** |
| [Spigot thread on custom payload sizes](https://www.spigotmc.org/threads/server-accepting-too-large-packets.251522/) | independent confirmation that C17 is 32,767 and S3F accepts 1 MiB | **[WEB]** |

OptiFine: **no OptiFine jar was found** under `%APPDATA%\.minecraft`, the Gradle Minecraft cache, or
`Downloads` (depth-bounded search). This pass therefore has no OptiFine networking evidence. Prior
work (`research/32-optifine-runtime.md`) covers OptiFine's runtime patching; nothing there suggests a
network pipeline change. **[LOCAL] negative** / **[INFERRED]**

## 2. Obfuscated class map (networking)

| Notch name | MCP / protocol role | Notes | Tag |
|---|---|---|---|
| `ek` | `NetworkManager` | `SimpleChannelInboundHandler<ff>`; owns channel, listener, direction, send queue | **[LOCAL]** |
| `el` | `EnumConnectionState` | per-state, per-direction `BiMap<Integer, Class<? extends ff>>` | **[LOCAL]** |
| `fg` | `EnumPacketDirection` | `a = SERVERBOUND`, `b = CLIENTBOUND` | **[LOCAL]** |
| `ff` | `Packet<T extends ep>` | `a(em)` read, `b(em)` write, `a(T)` handle | **[LOCAL]** |
| `em` | `PacketBuffer` | extends Netty `ByteBuf`; varint/string/UUID/etc. helpers | **[LOCAL]** |
| `ep` | `INetHandler` | packet handler interface | **[LOCAL]** |
| `eu` | `IChatComponent` | e.g. disconnect reason, chat text | **[LOCAL]** |
| `bj`/`fj`/`ic` | handler interfaces | `fj = INetHandlerPlayClient`, `ic = INetHandlerPlayServer` | **[LOCAL]** |
| `bcy` | `NetHandlerPlayClient` | all inbound play handlers; also the outbound send queue | **[LOCAL]** |
| `gg` | `S3FPacketCustomPayload` | server -> client plugin message | **[LOCAL]** |
| `im` | `C17PacketCustomPayload` | client -> server plugin message | **[LOCAL]** |
| `eq` | `MessageDeserializer2` | pipeline `splitter`: varint length framing | **[LOCAL]** |
| `en` | `MessageDeserializer` | pipeline `decoder`: id -> packet -> `a(em)` | **[LOCAL]** |
| `er` | `MessageSerializer2` | pipeline `prepender`: length prefix | **[LOCAL]** |
| `eo` | `MessageSerializer` | pipeline `encoder`: id + `b(em)` | **[LOCAL]** |
| `ei` | `NettyCompressionDecoder` | `Inflater`, threshold, 2 MiB cap | **[LOCAL]** |
| `ej` | `NettyCompressionEncoder` | `Deflater`, threshold | **[LOCAL]** |
| `eg` / `eh` | `NettyEncryptingDecoder` / `Encoder` | wrap `ef` | **[LOCAL]** |
| `ef` | `NettyEncryptionTranslator` | cipher operation | **[LOCAL]** |
| `fh` | `PacketThreadUtil` | `checkThreadAndEnqueue` | **[LOCAL]** |
| `ki` | `ThreadQuickExitException` | thrown after scheduling to game thread (MCP name) | **[LOCAL]** / **[WEB]** |
| `ave` | `Minecraft` | game thread / `addScheduledTask` | **[LOCAL]** |
| `od` | `IThreadListener` | `a(Runnable)`, `aJ()` | **[LOCAL]** |

## 3. The Netty pipeline

### 3.1 Handlers in list order

Built by `ek$5.initChannel` for the TCP client and `ek$6.initChannel` for the local channel. **[LOCAL]**

List order after all insertions (head -> tail):

| # | Pipeline name | Class | Obf | Inbound role | Outbound role | Tag |
|---|---|---|---|---|---|---|
| 1 | `timeout` | `ReadTimeoutHandler(30)` | - | 30 s read timeout | - | **[LOCAL]** |
| 2 | `decrypt` | `NettyEncryptingDecoder` | `eg` | AES/CFB8 decrypt | - | **[LOCAL]** |
| 3 | `splitter` | `MessageDeserializer2` | `eq` | varint length -> exactly one frame | - | **[LOCAL]** |
| 4 | `decompress` | `NettyCompressionDecoder` | `ei` | inflate | - | **[LOCAL]** |
| 5 | `decoder` | `MessageDeserializer` | `en` | id -> packet, `packet.a(em)` | - | **[LOCAL]** |
| 6 | `encrypt` | `NettyEncryptingEncoder` | `eh` | - | AES/CFB8 encrypt | **[LOCAL]** |
| 7 | `prepender` | `MessageSerializer2` | `er` | - | varint length prefix | **[LOCAL]** |
| 8 | `compress` | `NettyCompressionEncoder` | `ej` | - | deflate | **[LOCAL]** |
| 9 | `encoder` | `MessageSerializer` | `eo` | - | id + `packet.b(em)` | **[LOCAL]** |
| 10 | `packet_handler` | `NetworkManager` | `ek` | `channelRead0` -> `packet.a(listener)` | `sendPacket` entry | **[LOCAL]** |

The local channel (`ek$6`) has only `packet_handler`. **[LOCAL]**

Public MCP cross-check of the base names and order (`timeout`, `splitter`, `decoder`, `prepender`,
`encoder`, `packet_handler`) is on mc-packet-reference's `NetworkManager` page. **[WEB]**

### 3.2 Inbound path

```
socket
  -> timeout            ReadTimeoutHandler(30)
  -> decrypt            eg   (only after encryption is enabled)
  -> splitter           eq   read varint outer length, emit exactly that many bytes
  -> decompress         ei   (only when compression is enabled)
  -> decoder            en   new em(buf); int id = em.e();
                            ff p = el.a(fg.b, id); if null -> IOException "Bad packet id";
                            p.a(em); if em.readableBytes() > 0 -> IOException;
                            out.add(p)
  -> packet_handler     ek.channelRead0(ctx, p)
                            -> p.a(this.m)   // INetHandler dispatch
                            (catches ki = ThreadQuickExitException)
```

`ek.channelRead0(ChannelHandlerContext, Object)` casts to `ff` and calls
`a(ChannelHandlerContext, ff)`, whose locals are `0 = this, 1 = ctx, 2 = packet`. **[LOCAL]**

### 3.3 Outbound path

```
game code
  -> bcy.a(ff)          NetHandlerPlayClient.addToSendQueue -> ek.a(ff)
  -> ek.a(ff)           if channel open: drain queue + write, else enqueue (ReentrantReadWriteLock)
  -> encoder            eo   Integer id = el.a(fg.a, p);
                            if null -> IOException "Can't serialize unregistered packet";
                            em.b(id); p.b(em)
  -> compress           ej   (only when compression is enabled)
  -> prepender          er   em.b(varintSize(len)); write len; write frame
  -> encrypt            eh   (only after encryption is enabled)
  -> socket
```

`er` rejects frames whose length needs more than 3 varint bytes:
`IllegalArgumentException("unable to fit <n> into 3")`. **[LOCAL]**

### 3.4 Where encryption and compression are inserted

| Trigger | Method | Insert | Tag |
|---|---|---|---|
| Encryption | `ek.a(javax.crypto.SecretKey)` | `addBefore("splitter","decrypt", new eg(ng.a(2,key)))`, `addBefore("prepender","encrypt", new eh(ng.a(1,key)))` | **[LOCAL]** |
| Compression on | `ek.a(int threshold)` with `threshold >= 0` | `addBefore("decoder","decompress", new ei(t))`, `addBefore("encoder","compress", new ej(t))` | **[LOCAL]** |
| Compression off | `ek.a(int)` with `threshold < 0` | remove `decompress` and `compress` | **[LOCAL]** |

The cipher factory is `ng.a(int mode, Key)`; mode 2 is decrypt, mode 1 is encrypt. AES/CFB8 is the
1.8.9 cipher **[INFERRED]** (this pass verified the factory call and modes, not the algorithm string).

### 3.5 Where to hook

| Hook point | What you see | Advantages | Costs | Tag |
|---|---|---|---|---|
| `en.decode(ctx, ByteBuf in, List out)` head | state from `ek.c` attr; varint id at `in.readerIndex()`; body = rest of frame | exact wire bytes, before deserialization; one frame per call | must parse varint yourself; no packet object | **[LOCAL]** |
| `ek.a(ctx, ff)` head | deserialized packet object | id via `el.a(fg.b,p)`, state via `el.a(p).a()`, body via `ff.b(em)` | `b(em)` is a re-serialization, not guaranteed byte-identical; runs per packet | **[LOCAL]** |
| `bcy.a(gg)` head | `S3FPacketCustomPayload` | channel + payload directly; before vanilla/Lunar handling | Netty thread; packet is clientbound play only | **[LOCAL]** |
| `bcy.a(ff)` head | any outbound packet; filter runtime class `im` for plugin messages | game-thread call site; exact packet fields | all outbound packets hit it | **[LOCAL]** |
| `eo.a(ctx, ff, ByteBuf out)` head / return | id at head; id + body in `out` at return | exact outbound bytes pre-compression | Netty thread; return breakpoint needed for body | **[LOCAL]** |
| `ei.decode` / `ej.a` | compressed bytes / threshold | compression diagnostics | not packet-aware | **[LOCAL]** |
| `ek.a(int)` | threshold changes | observe compression negotiation | rare event | **[LOCAL]** |

Recommended split:

- **Protocol work (Apollo, REGISTER):** hook `bcy.a(gg)` and `bcy.a(ff)` as today - packet fields are
  typed and the caps are enforced by the packet itself.
- **Replay / forensic capture:** hook `en.decode` for exact inbound bytes, and `eo.a` return for
  exact outbound bytes. The object path (`ek.a(ctx,ff)` + `ff.b(em)`) is what ReplayMod itself does
  and is adequate for replay, but it normalizes the body.
- **Avoid** hooking `splitter`/`prepender` for packet work: they have no packet id and run before/after
  compression.

### 3.6 Getting the packet id and serializing a body

Inbound, object path:

- `int id = el.a(fg.b, packet)` (`el.a(fg, ff)` returns `Integer`, may be null).
- `int state = el.a(packet).a()` (`el.a(ff)` -> `el`, `el.a()` -> int).
- Body: `em scratch = new em(Unpooled.buffer(1024)); packet.b(scratch);` then copy
  `scratch.readableBytes()` out. `ff.b(em)` writes only the body; the id is not included.

Inbound, raw path at `en.decode`:

- `int id = readVarInt(in, in.readerIndex())`; body starts after the varint and runs to
  `in.writerIndex()`. Use `getByte`/`getBytes`, never `read*`, so the decoder still sees the frame.
- State id is `((el) channel.attr(ek.c).get()).a()`.

Outbound:

- At `bcy.a(ff)` / `ek.a(ff)`: `int id = el.a(fg.a, packet)`; body via `packet.b(em)`.
- At `eo.a(...)`: the id is available at head; at return `out` holds `varint id + body`.

The id is always per `(state, direction)`. The same integer means different packets in different
states or directions. **[LOCAL]**

## 4. Packet id mapping

### 4.1 `el` = EnumConnectionState

Fields and methods (javap): **[LOCAL]**

| Member | Descriptor / value | Meaning |
|---|---|---|
| `i` | `int` | state id: HANDSHAKING `-1`, PLAY `0`, STATUS `1`, LOGIN `2` |
| `j` | `Map<fg, BiMap<Integer, Class<? extends ff>>>` | id table per direction |
| `h` | `static Map<Class<? extends ff>, el>` | packet class -> state |
| `a(fg, Class)` | `(Lfg;Ljava/lang/Class;)Lel;` | register; id = current `BiMap.size()` |
| `a(fg, ff)` | `(Lfg;Lff;)Ljava/lang/Integer;` | packet -> id (`BiMap.inverse().get(class)`) |
| `a(fg, int)` | `(Lfg;I)Lff;` | id -> `Class.newInstance()`; null if unregistered |
| `a(ff)` | static `(Lff;)Lel;` | packet -> state via `h` |
| `a()` | `()I` | state id |
| `a(int)` | static `(I)Lel;` | state by id |

Registration happens in each enum constant's instance initializer (`el$1` HANDSHAKING,
`el$2` PLAY, `el$3` STATUS, `el$4` LOGIN), in declaration order. Ids are contiguous from 0 per
state and direction. **[LOCAL]**

### 4.2 Counts (independent cross-check)

| State | Serverbound | Clientbound | Source |
|---|---:|---:|---|
| Handshake | 1 | 0 | `crates/ojbs-proto/src/registry.rs:82-83` test, from 1.8.9 protocol data **[LOCAL]** |
| Status | 2 | 2 | same, lines 84-85 **[LOCAL]** |
| Login | 2 | 4 | same, lines 86-87 **[LOCAL]** |
| Play | 26 | 74 | same, lines 88-89; **also counted from `el$2` javap registration order in this pass** **[LOCAL]** |
| Total | - | - | 111 registered kinds in `ojbs-proto` **[LOCAL]** |

The Play counts were re-derived independently from the `el$2` constructor: 74 `fg.b` registrations
and 26 `fg.a` registrations. Two sources, same numbers. **[LOCAL]**

### 4.3 Plugin message ids

| Packet | Class | Direction | Id | Tag |
|---|---|---|---:|---|
| `S3FPacketCustomPayload` | `gg` | clientbound | `0x3F` (63) | **[LOCAL]** counted from `el$2`; **[WEB]** mc-packet-reference |
| `C17PacketCustomPayload` | `im` | serverbound | `0x17` (23) | **[LOCAL]** counted from `el$2`; `crates/ojbs-proto/src/registry.rs:135` asserts 0x17 |

### 4.4 `em` = PacketBuffer (the serialization surface)

| Method | Descriptor | Behaviour | Tag |
|---|---|---|---|
| `a(int)` | `(I)I` static | varint size, 1..5 | **[LOCAL]** |
| `b(int)` | `(I)V` | write varint | **[LOCAL]** |
| `e()` | `()I` | read varint; > 5 bytes -> `RuntimeException("VarInt too big")` | **[LOCAL]** |
| `b(long)` / `f()` | `(J)V` / `()J` | varlong | **[LOCAL]** |
| `a(String)` | `(Ljava/lang/String;)Lem;` | UTF-8; > 32,767 bytes -> `EncoderException` | **[LOCAL]** |
| `c(int)` | `(I)Ljava/lang/String;` | read varint length; reject `< 0` or `> max*4`; then read bytes | **[LOCAL]** |
| `a(byte[])` / `a()` | `([B)V` / `()[B` | length-prefixed byte array | **[LOCAL]** |
| `<init>(ByteBuf)` | `(Lio/netty/buffer/ByteBuf;)V` | wraps without copy | **[LOCAL]** |

### 4.5 Pitfalls

- Do not hardcode ids from memory: they are state+direction scoped and change between versions.
  Use `el.a(fg, ff)` at runtime, or our `ojbs-proto` registry for offline parsing. **[LOCAL]**
- `el.a(fg, ff)` returns `null` for unregistered packets; `eo` turns that into
  `IOException("Can't serialize unregistered packet")`, `en` into `IOException("Bad packet id...")`.
  **[LOCAL]**
- `el.a(fg, int)` uses `Class.newInstance()`, so every packet needs a no-arg constructor. **[LOCAL]**
- `ff.b(em)` may not round-trip every packet byte-for-byte (optional fields, normalized values).
  Use raw capture at `en.decode` when exact bytes matter. **[INFERRED]**

## 5. Plugin messages, REGISTER and Apollo

### 5.1 Packet shapes and limits

Both `gg` and `im` have exactly two fields: `a` (`Ljava/lang/String;` channel) and `b` (`Lem;` data).

| Check | `S3FPacketCustomPayload` (`gg`) | `C17PacketCustomPayload` (`im`) | Tag |
|---|---:|---:|---|
| Channel read cap | 20 chars (`em.c(20)`) | 20 chars | **[LOCAL]** |
| Channel write cap | 32,767 bytes (`em.a(String)`) | same | **[LOCAL]** |
| Payload read cap | 1,048,576 | 32,767 | **[LOCAL]** |
| Payload constructor cap | 1,048,576 | 32,767 | **[LOCAL]** |
| Read implementation | `readableBytes()` after channel | `readableBytes()` after channel | **[LOCAL]** |

The 1 MiB figure is `0x100000`; the 32,767 figure is `Short.MAX_VALUE`. Independent public
confirmation: the Spigot thread "Server accepting too large packets" (2017) and Forge's
`Payload may not be larger than 1048576 bytes` error. **[WEB]**

### 5.2 Vanilla 1.8.9 handling of custom payloads

`bcy.a(gg)` handles only three channels, then returns: **[LOCAL]**

| Channel | Action |
|---|---|
| `MC|TrList` | villager trade list into the open merchant GUI |
| `MC|Brand` | `bew.f(String)` - client brand on the player |
| `MC|BOpen` | open the held written book |

No `REGISTER` branch exists in vanilla 1.8.9, and the string `REGISTER` is absent from the
extracted client classes (`rg -a "REGISTER" %TEMP%\mc189` -> no matches). A client that needs to
register channels sends `C17PacketCustomPayload("REGISTER", ...)` itself; on the server side the
channel list is server software bookkeeping, not a client-jar packet class. **[LOCAL]**

Every `bcy` inbound handler starts with `fh.a(packet, this, minecraft)`
(`PacketThreadUtil.checkThreadAndEnqueue`): if the call is not on the game thread, it schedules
`fh$1` on the game thread and throws `ki.a` (`ThreadQuickExitException`) to abort the Netty
thread. A breakpoint at method head is therefore on the **Netty thread**, before the handoff.
**[LOCAL]**

### 5.3 Lunar's REGISTER flow

Evidence: `%TEMP%\lunar-javap\{mobdkczbazfcjd,ssjkmhglnxnvhc,sdsepimecbmfue,lgyrynduhxnqdf}.txt`
and `research/37` sections 2.1-2.4. **[LOCAL]**

- `lgyrynduhxnqdf.duoiufskwwikar(packet)` turns the packet into an event: channel is normalized
  (`minecraft` domain keeps the raw name; other domains become `domain:path`) and the buffer data
  is copied into a `byte[]`.
- `mobdkczbazfcjd.xhlblpbyomhtpb(event)` handles the server's REGISTER: channel must equal the
  client packet listener's `bridge$getRegisterPacketName()` (the `REGISTER` string), then
  `new String(data, UTF-8).split("\u0000")` -> `uktizilwzsmtkjj`.
- `uktizilwzsmtkjj`: start from the desired set (`lunar:apollo`, `apollo:json`); add
  `lunarclient:pm` if the server listed it, else the client's `bridge$getLCChannelName()` if listed;
  filter to channels the server has; NUL-join; if non-empty, construct a custom payload on
  `REGISTER` and call `bridge$addToSendQueue`.
- `mobdkczbazfcjd.rrwckugzrhprss()` runs on join: sets the joined flag, bumps the join generation,
  and flushes any queued server REGISTER list.
- `ssjkmhglnxnvhc` is the `lunarclient:pm` facade (`jtnzsqrafsprpk = "lunarclient:pm"`); on world
  join `gistuzrcgmbfvh` resets the server address and clears queued channels.

So a server that advertises `lunar:apollo` gets a `REGISTER` reply listing the intersection;
a server that advertises nothing gets no reply. **[LOCAL]**

### 5.4 Apollo inbound and outbound

`jfsirfzndwwttr` is the Apollo manager (`research/37` section 2.2-2.4). **[LOCAL]**

Inbound (`xhlblpbyomhtpb(lgyrynduhxnqdf)`):

1. Channel must be `lunar:apollo` or `apollo:json`, else return.
2. Mark Apollo live for the session, `event.cancel()`.
3. `shmgqpkyjvobgs = channel.equals("apollo:json")` - **the inbound channel selects the outbound
   format**.
4. JSON: `JsonFormat.Parser` with the TypeRegistry into `Any.newBuilder()`;
   binary: `Any.parseFrom(data)`.
5. Dispatch through `qcnnugebhfwhks.ifqbgphoxulqod(any)`: exact `typeUrl` lookup, then
   `type.googleapis.com/<last path segment>` fallback; parse and run registered consumers.
   Unknown types are logged and ignored.

Outbound (`ryhlmokyrksmmj(Message, String)`):

- `Any.pack(message)`.
- If the sticky JSON flag is set, print with `JsonFormat.printer().usingTypeRegistry(...)
  .preservingProtoFieldNames().includingDefaultValueFields()` to UTF-8 and send on `apollo:json`.
- Else `any.toByteArray()` on `lunar:apollo`.
- Wrap in `Unpooled.wrappedBuffer`, construct a custom payload with the channel name, and call
  `bridge$addToSendQueue` (the same `bcy.a(ff)` path our agent hooks).

### 5.5 Handshake gate

`jfsirfzndwwttr.fophhnrtxnrwyu()` builds
`PlayerHandshakeMessage{minecraft_version, lunar_client_version{git_branch, git_commit, semver},
embedded_checkout_support, ...}` and sends it.
`sdsepimecbmfue.neovhuvgmhkigg(serverChannels, active, generation)` returns true only when the
server listed one of the three Apollo/legacy channels and no handshake was sent for this join
generation (`Integer.MIN_VALUE` means none). One handshake per join. **[LOCAL]**

### 5.6 Where our agent injects

`crates/ojbs-agent/src/lib.rs`:

- Outbound intercept: breakpoint on `bcy.a(ff)` (`PayloadOut`). When the packet is
  `C17PacketCustomPayload` and the channel is `MC|Brand`, the agent constructs
  `C17PacketCustomPayload("REGISTER", reg)` and `C17PacketCustomPayload("lunar:apollo", handshake)`
  through `send_custom_payload_raw` and calls `bcy.a(ff)` again. Lines 1684-1758, 3648-3730.
- Inbound intercept: breakpoint on `bcy.a(gg)` (`PayloadIn`). Lines 1320-1518.
- On a server `REGISTER`, the agent parses the NUL list, computes the intersection, sends the
  `REGISTER` reply, and sends the handshake if any Apollo channel was named. Lines 1473-1513.
- The handshake latch is an `AtomicBool` (`apollo_handshake_sent`), reset on `MC|Brand` and checked
  before sending, so a re-entrant payload event cannot double-send. Lines 1746-1754, 1801-1819.

### 5.7 Where Lunar and our agent diverge

- Lunar sends no `REGISTER` until the server sends one. Our agent also sends a fixed
  `REGISTER` on `MC|Brand` (`apollo_client::REGISTER_PAYLOAD`, 39 bytes:
  `lunar:apollo\0apollo:json\0lunarclient:pm`). **[LOCAL]** `research/37` "Match it" item 1
  recommends making it server-list-driven.
- Lunar adds `lunarclient:pm` only when the server listed it. Our server-REGISTER reply path
  already uses `register_intersection_reply_bytes`; the `MC|Brand` path does not. **[LOCAL]**
- Lunar's REGISTER reply goes through the same `bcy.a(ff)` hook we intercept, so our own injected
  REGISTER re-enters our outbound hook. It terminates because the channel is `REGISTER`, not
  `MC|Brand`; this reentrancy must stay guarded. **[LOCAL]**

## 6. Compression

### 6.1 Negotiation

- Login: server sends `S03PacketEnableCompression(threshold)`; the client login handler calls
  `ek.a(threshold)`.
- Play: `S46PacketSetCompressionLevel(threshold)` can change it mid-game; `ek.a(threshold)` again.
- `threshold >= 0` installs or updates `decompress`/`compress`; negative removes them.
- The threshold is server-chosen. Common value is 256; our mock server defaults to 256
  (`--compression-threshold`, packet-hunting skill / `crates/ojbs-proto/src/mock.rs`). Never assume
  the value. **[LOCAL]** / **[WEB]**

### 6.2 Frame layout

Without compression:

```
[outer length varint][packet id varint][body]
```

With compression (`t` = threshold):

```
[outer length varint][uncompressed length varint][data]
```

| Case | uncompressed length | data |
|---|---|---|
| `size < t` | `0` | `[packet id varint][body]` plain |
| `size >= t` | `size` | zlib(`[packet id varint][body]`) |

`outer length` counts the uncompressed-length varint plus the data. It is written by `er` and read
by `eq`. `uncompressed length` is written/read by `ej`/`ei`. **[LOCAL]**

### 6.3 Codec behaviour

`ei` (`NettyCompressionDecoder`, extends `ByteToMessageDecoder`): **[LOCAL]**

- Wraps the inbound `ByteBuf` in `em`; reads `dataLength = em.e()`.
- `dataLength == 0`: emits all remaining bytes unchanged (plain).
- `dataLength < threshold`: `DecoderException("Badly compressed packet - size of ... is below
  server threshold of ...")`.
- `dataLength > 2,097,152`: `DecoderException("... larger than protocol maximum of 2097152")`.
- Else: reads the compressed bytes, `Inflater.setInput`, inflates exactly `dataLength` bytes,
  wraps the result, `Inflater.reset()`.

`ej` (`NettyCompressionEncoder`): **[LOCAL]**

- `size < threshold`: writes varint `0`, then the raw bytes.
- Else: writes varint `size`, then deflates with a reusable `Deflater` and 8,192-byte scratch
  buffer until `finished()`, then `Deflater.reset()`.

### 6.4 Limits

| Limit | Value | Source |
|---|---:|---|
| Outer frame length | max 2,097,151 (3-byte varint) | `er` throws above 3 varint bytes **[LOCAL]** |
| Declared uncompressed length | max 2,097,152 | `ei` constant `2097152` **[LOCAL]** |
| Our `MAX_PACKET_SIZE` | 2,097,152 | `crates/ojbs-proto/src/frame.rs:38` **[LOCAL]** |
| C17 payload | 32,767 | `im` **[LOCAL]** |
| S3F payload | 1,048,576 | `gg` **[LOCAL]** |

### 6.5 Pitfalls

- **Threshold is state, not a constant.** Read it from `ek.a(int)` or the pipeline handler; do not
  hardcode 256. Proxies and servers differ. **[LOCAL]**
- **The vanilla decoder accepts a plain body at or above the threshold.** It only rejects a
  *declared* length below the threshold. Our `FrameCodec` is stricter and rejects both
  `BelowThreshold` and `BadlyCompressed` (`crates/ojbs-proto/src/frame.rs:10-23,64-67`). Captures
  from lenient implementations may fail our codec even though the vanilla client accepted them.
  **[LOCAL]**
- **Zlib stream per packet.** The deflater is finished and reset for each frame; never carry an
  inflater across a frame boundary or across threads. **[LOCAL]**
- **The outer length is not the uncompressed size.** With compression, `outer length =
  varintSize(uncompressed) + compressed length`. A capture reader that treats it as uncompressed
  length will mis-slice. **[LOCAL]**
- **Encryption is outside compression and framing.** `encrypt` sits between `prepender` and the
  socket, so the outer length is encrypted too. You cannot parse lengths from a raw socket dump of
  an encrypted session without the shared secret. Hook inside the pipeline instead. **[LOCAL]**
- **A compressed frame can be larger than the plain one.** For small packets above the threshold,
  zlib overhead can exceed savings; the protocol still requires the compressed form.
  **[INFERRED]**
- **Mid-game threshold changes exist** (`S46`), and the 1.8.9 client's `ek.a(int)` has a
  copy-paste bug: when `compress` already exists it fetches the `decompress` handler and casts it
  to `ej` (`ClassCastException`). Initial login negotiation takes the safe branch, so this only
  bites on a second `Set Compression`. **[LOCAL]** / **[WEB]**

## 7. Hook design table

Locals are at breakpoint entry; `this` is slot 0 for instance methods. Descriptors are exact
javap strings. Tags: **[LOCAL]** for the signature.

| Purpose | Target (class#name descriptor) | Point | Locals | Read | Bound | Thread | In our agent |
|---|---|---|---|---|---|---|---|
| Inbound chat | `bcy#a(Lfy;)V` | head | 0=this, 1=packet | `fy.a` (`Leu;`), `fy.b` (`B`) | chat string 32,767 B (`em.c(32767)`) | Netty | **yes** (`hooks.rs:8-17`, `lib.rs:4179`) |
| Inbound plugin msg | `bcy#a(Lgg;)V` | head | 0=this, 1=packet | `gg.a` String, `gg.b` `Lem;` | 1 MiB payload, 20-char channel | Netty | **yes** (`lib.rs:4182`, `1320-1518`) |
| Outbound packet (all) | `bcy#a(Lff;)V` | head | 0=this, 1=packet | runtime class; `el.a(fg.a,p)`; `p.b(em)` | 2 MiB record | game thread* | **yes** (`lib.rs:4185`, replay) |
| Outbound plugin msg | `bcy#a(Lff;)V` + class `Lim;` | head | 0=this, 1=packet | `im.a` String, `im.b` `Lem;` | 32,767 payload | game thread* | **yes** (`lib.rs:1684-1758`) |
| Inbound whole packet | `ek#a(Lio/netty/channel/ChannelHandlerContext;Lff;)V` | head | 0=this, 1=ctx, 2=packet | `el.a(fg.b,p)`, `el.a(p).a()`, `p.b(em)` | 2 MiB | Netty | **yes, only with `replay=`** (`lib.rs:2048-2127`) |
| Outbound send (post-queue) | `ek#a(Lff;)V` | head | 0=this, 1=packet | same as above | 2 MiB | any; write on event loop | rule only (`lunar-v1_8.rules:126`) |
| Channel open/close | `ek#channelActive(Lio/netty/channel/ChannelHandlerContext;)V` / `channelInactive(...)` | head | 0=this, 1=ctx | channel, remote address | - | Netty | rule + helper (`Hooks.java:558-574`) |
| Raw inbound decode | `en#decode(Lio/netty/channel/ChannelHandlerContext;Lio/netty/buffer/ByteBuf;Ljava/util/List;)V` | head | 0=this, 1=ctx, 2=in, 3=out | varint id at `readerIndex`; body to `writerIndex`; state from `ek.c` | 2,097,151 frame | Netty | **no** |
| Raw outbound encode | `eo#a(Lio/netty/channel/ChannelHandlerContext;Lff;Lio/netty/buffer/ByteBuf;)V` | head / return | 0=this, 1=ctx, 2=packet, 3=out | id at head; id+body in `out` at return | 2 MiB | Netty | **no** |
| Compression change | `ek#a(I)V` | head | 0=this, 1=threshold | threshold int | - | game/Netty | **no** |
| Encryption enable | `ek#a(Ljavax/crypto/SecretKey;)V` | head | 0=this, 1=key | key ref (do not copy) | - | game | **no** |
| State change | `ek#a(Lel;)V` | head | 0=this, 1=state | `state.a()` | - | Netty | **no** |
| Packet id helper | `el#a(Lfg;Lff;)Ljava/lang/Integer;` | return | 0=fg, 1=packet | returned id | - | any | helper via JNI (`lib.rs:3854-3895`) |
| Packet state helper | `el#a(Lff;)Lel;` | return | 0=packet | state object | - | any | helper via JNI (`lib.rs:3897-3929`) |
| Inbound packet create | `el#a(Lfg;I)Lff;` | return | 0=fg, 1=id | new packet | - | Netty | not directly |
| Lunar REGISTER | `mobdkczbazfcjd#xhlblpbyomhtpb(Lgyrynduhxnqdf;)V` | head | 0=this, 1=event | event channel/data | 1 MiB | game thread | reference only |
| Lunar Apollo in | `jfsirfzndwwttr#xhlblpbyomhtpb(Lgyrynduhxnqdf;)V` | head | 0=this, 1=event | channel/data, sticky flag | 1 MiB | game thread | reference only |

\* `bcy.a(ff)` is normally called from game code, but the method itself is not thread-confined;
`ek.a(ff)` makes the actual write thread-safe.

## 8. Bounded and threading rules

### 8.1 Threads involved

| Thread | Runs | Source |
|---|---|---|
| Netty event loop (`NioEventLoopGroup` or `EpollEventLoopGroup`, lazy `ek.d`/`ek.e`) | splitter, decompress, decoder, encoder, compress, prepender, encrypt/decrypt, `ek.channelRead0`, head of every `bcy` inbound handler | `ek` fields `d/e/f`, `ek$5` **[LOCAL]** |
| Game thread (`Minecraft`) | `bcy` inbound handler bodies after `PacketThreadUtil` handoff; most outbound `bcy.a(ff)` calls; tick/render hooks | `fh`, `ave`, `od` **[LOCAL]** |
| Background writers (ours) | replay/snapshot/state file IO | `replay_recording.rs`, `lib.rs` **[LOCAL]** |

### 8.2 The inbound handoff

`fh.a(Packet p, INetHandler h, IThreadListener mc)`:

- If `mc.aJ()` (already on the game thread), return and run inline.
- Else `mc.a(new fh$1(p, h))` schedules the handler on the game thread and throws
  `ki.a` (`ThreadQuickExitException`). `ek.a(ctx,ff)` catches `ki` and returns silently.
  **[LOCAL]**

Consequences for a hook at `bcy.a(gg)` head: you are on the Netty thread, holding the packet before
the handoff. Read only packet fields; copy bytes; do not touch `Minecraft`, `World`, entities,
screens or the player. If you need game-thread state, enqueue a task with `Minecraft.addScheduledTask`.

### 8.3 ByteBuf, PacketBuffer and JNI rules

- `em` extends `ByteBuf` and wraps the pipeline buffer. `gg.b` / `im.b` are owned by the packet and
  released when the packet is reclaimed. **Do not retain, release, read or store them.** Copy with
  `getByte`/`getBytes` (non-consuming) and drop the reference at callback exit. **[LOCAL]**
- Never call `read*` on a buffer the game owns: it advances the shared `readerIndex` and corrupts
  the packet for the next handler. At `en.decode` head use `getByte(index)` and
  `getBytes(readerIndex, ...)`.
- `ff.b(em)` writes into a **fresh** scratch `PacketBuffer`; it does not mutate the packet.
  `PacketBuffer` is stateful and not thread-safe, so a scratch buffer per callback is mandatory.
  **[LOCAL]**
- Every JNI local reference must be deleted on every path; every pending exception must be
  cleared before returning into the game. Our helpers follow this (`lib.rs:3780-3792`,
  `send_custom_payload_raw` error paths). **[LOCAL]**
- Never throw from a breakpoint callback. A JVMTI hook that throws into the Netty thread kills the
  connection.
- Do not hold a lock across JNI or across a call into game code. Our `send_apollo_handshake` takes
  the atomic latch before JNI for exactly this reason (`lib.rs:1801-1806`). **[LOCAL]**

### 8.4 Caps to enforce at every boundary

| Boundary | Cap | Where |
|---|---:|---|
| Outer frame | 2,097,151 | `er` 3-byte varint **[LOCAL]** |
| Decompressed frame | 2,097,152 | `ei` **[LOCAL]** |
| S3F plugin payload | 1,048,576 | `gg` **[LOCAL]** |
| C17 plugin payload | 32,767 | `im` **[LOCAL]** |
| Channel name (read) | 20 chars | `em.c(20)` **[LOCAL]** |
| Apollo message (ours) | 1 MiB | `ojbs-core::apollo::MAX_MESSAGE_BYTES` **[LOCAL]** |
| `apollo:json` (ours) | 1 MiB | `apollo_client::MAX_JSON_BYTES` **[LOCAL]** |
| REGISTER list (ours) | 4 KiB | `apollo_client::MAX_REGISTER_BYTES` **[LOCAL]** |
| One replay record | 2 MiB | `replay_recording::MAX_RECORD_BYTES` **[LOCAL]** |

Check a length prefix against the cap **before** allocating or copying. A corrupt length is a
dropped connection or a dropped record, never a resize.

### 8.5 Queueing and backpressure

Our replay path: bounded ring (4,096 records / 64 MiB), non-blocking handoff to one writer thread;
when the ring or writer is full, the record is dropped and a marker is written. The game thread
never waits on IO. **[LOCAL]** (`replay_recording.rs:45-53,101-119`)

For any new hook: same shape - bounded channel, `try_send`, explicit drop counter. No unbounded
`Vec`, no `Mutex` held across IO, no blocking receive in the callback.

### 8.6 Reentrancy

Injecting a packet by calling the method you are hooked on re-enters the hook. Our outbound path
does this (breakpoint on `bcy.a(ff)` -> constructs `im` -> calls `bcy.a(ff)`). It terminates because
the injected channel is `REGISTER`/`lunar:apollo`, not `MC|Brand`, and because the handshake latch
is taken before sending. Any new injection needs an equivalent guard: a channel/flag test, not an
"am I inside" assumption. **[LOCAL]**

### 8.7 Local channel and multiple NetworkManagers

Singleplayer uses an in-JVM `LocalChannel`; both the client and the integrated server own an `ek`
instance. The local pipeline has only `packet_handler` (`ek$6`). A breakpoint on `ek.a(ctx,ff)` fires
for both sides. Our replay hook derives the id with `fg.b` (clientbound); a server-side inbound
packet is serverbound and maps to null, so it is dropped rather than duplicated. Filter explicitly
on `Channel.remoteAddress()` / `LocalChannel` or on the `ek.c` state attribute if you need stricter
separation. **[LOCAL]** / **[INFERRED]**

## 9. What we have implemented in crates/ojbs-agent

- JVMTI agent with class-load inspection, `ClassPrepare`-armed breakpoints and `Breakpoint`
  dispatch (`lib.rs:1-23`, `4223-4251`). **[LOCAL]**
- Runtime hook flags `chat | payload-in | payload-out | tick | frame | entity`, default
  `chat|payload|send` (`hooks.rs:23-91`). **[LOCAL]**
- Armed breakpoints (`lib.rs:4179-4196`):
  - `bcy.a(Lfy;)V` chat
  - `bcy.a(Lgg;)V` inbound plugin message
  - `bcy.a(Lff;)V` outbound packet, filtered to `im` for plugin-message logging
  - `ave.s()V` tick
  - `ave.h()V` frame
  - `biu.a(Lpk;DDDFFZ)Z` entity render
- Replay inbound whole-packet hook `ek.a(ChannelHandlerContext, ff)` armed only with `replay=`
  (`lib.rs:2048-2102`), reading id `el.a(fg,ff)`, state `el.a(ff).a()`, body `ff.b(em)`, capped at
  2 MiB (`lib.rs:2104-2128`, `replay_recording.rs:123-126`). **[LOCAL]**
- Apollo outbound: on `MC|Brand`, send `REGISTER` (fixed 39-byte list) then `PlayerHandshakeMessage`
  (`lib.rs:1743-1754`, `1783-1819`). **[LOCAL]**
- Apollo inbound: parse server `REGISTER`, reply with the intersection, trigger the handshake;
  decode `lunar:apollo` `Any` and `apollo:json` `@type`, apply waypoint/module state and write
  snapshots (`lib.rs:1320-1518`, `1521-1638`). **[LOCAL]**
- Declarative patch rules wiring `bcy`/`ek`/`ave` hooks into `ojbs.Hooks`
  (`patches/lunar-v1_8.rules:82-127`), with the Java helpers at `java/ojbs-helper/src/Hooks.java`
  (`onChat` 440, `onCustomPayload` 451, `onChannelActive` 558, `onSendPacket` 577). **[LOCAL]**
- Missing today: pipeline-level raw hooks (`en.decode`, `eo.a`), compression-state tracking,
  packet-id caching, and encryption-state tracking. The design table in section 7 marks these
  "no".

## 10. Negative findings and open items

- `%TEMP%\lunar-re` did not exist in this session; Lunar claims come from prior dumps and
  `research/37`, not a fresh read of the 19,499-class tree. **[LOCAL] negative**
- No OptiFine jar was found in the searched roots; OptiFine networking behaviour is unverified
  here. **[LOCAL] negative** / **[INFERRED]**
- No `REGISTER` string exists in the extracted vanilla 1.8.9 client classes. The REGISTER flow is
  Lunar/loader/agent-side, not vanilla. **[LOCAL]**
- The exact Lunar patch site that feeds `bcy.a(gg)` into `lgyrynduhxnqdf.duoiufskwwikar` is
  **[INFERRED]** from the bridge interface the packet implements; `research/59` records
  `@Inject` hooks on `bcy#a(Lgg;)V`, so the handler is Lunar-patched there.
- No live capture was produced in this pass. The caps and ids above are static evidence; a live
  session should confirm them with `ojbs-proto capture` or the agent's `replay=`.
- Our clientbound plugin read path allows up to 2 MiB (`MAX_PACKET_SIZE`) while vanilla `gg` rejects
  above 1 MiB. This is a deliberate looser capture path, but it is a divergence worth knowing when
  comparing against vanilla behaviour. **[LOCAL]**

## 11. Evidence index

- Vanilla jar: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar`
- javap of `ek el em eu ff fg gg im bcy 'ek$5' 'ek$6' ei ej eg eh eq en er eo` (this pass)
- Extracted classes: `%TEMP%\mc189` (2,507 files)
- Lunar javap dumps: `%TEMP%\lunar-javap\{jfsirfzndwwttr,mobdkczbazfcjd,ssjkmhglnxnvhc,sdsepimecbmfue,lgyrynduhxnqdf}.txt`
- Prior desks: `research/37-lunar-networking-re.md`, `research/59-lunar-vanilla-patches-re.md`,
  `research/01-protocol-dossier.md`, `research/32-optifine-runtime.md`
- Repo sources: `crates/ojbs-agent/src/{lib.rs,hooks.rs,replay_recording.rs,apollo_client.rs}`,
  `crates/ojbs-agent/patches/lunar-v1_8.rules`, `crates/ojbs-proto/src/{frame.rs,registry.rs,play.rs}`,
  `crates/ojbs-core/src/apollo.rs`, `java/ojbs-helper/src/Hooks.java`
- Web: minecraft.wiki Java Edition protocol; mc-packet-reference 1.8.9 `NetworkManager` and packet
  index; Netty 4.0 `ByteToMessageDecoder`; Spigot "Server accepting too large packets" thread.
