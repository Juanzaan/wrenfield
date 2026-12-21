//! Minecraft 1.8.9 (protocol 47) wire layer: VarInts, packet framing, the
//! packet-id registry, handshake/status/login packets, typed play packets and a
//! server list ping - no renderer, no game state.
//!
//! - [`varint`]: bounded VarInt/VarLong, a cursor and writer for packet fields
//!   (strings, positions, UUIDs, slots, capped byte arrays), plus a bounded NBT
//!   skipper.
//! - [`frame`]: length-prefixed framing, with zlib compression once `Set Compression` lands.
//! - [`registry`]: every 1.8.9 packet id per state and direction, generated from
//!   `data/packets-1.8.9.tsv`.
//! - [`packet`]: ids and payloads for the handshake, status and login phases.
//! - [`play`]: typed clientbound/serverbound play packets (keep-alive, chat,
//!   plugin messages, movement, join/respawn/disconnect, chunk data, entity
//!   spawn/teleport).
//! - [`capture`]: a bounded binary packet capture format (magic, version,
//!   timestamped records) with a reader, a writer and exact replay.
//! - [`inspect`]: decodes capture records through the registry and the typed
//!   decoders, with bounded hex previews for ids this crate does not model.
//! - [`import`]: converts a raw length-prefixed packet log into a capture,
//!   rebuilding handshake/status/login/play state from the traffic.
//! - [`status`]: server list ping over `std::net`.
//! - [`client`]: a blocking 1.8.9 client connection (handshake, status ping,
//!   encrypted offline login, play loop with compression, keep-alive auto-reply,
//!   a bounded event queue and a packet dispatch callback).
//! - [`metrics`]: per-packet counters and rolling round-trip latency windows
//!   for a client connection, with a JSON export.
//! - [`world`]: bounded client-side world tracker over the typed clientbound
//!   play stream (player, entities, sparse chunks, scoreboard/teams).
//! - [`minimap`]: bounded minimap raster over the world tracker (surface
//!   colours, height shading, entity dots, yaw rotation) plus waypoint
//!   distance/bearing/visibility/edge projection helpers.
//! - [`crypto`]: AES-128, AES-128/CFB8, SHA-1, the Minecraft joinServer hash
//!   and RSA-1024 PKCS#1 v1.5 with the mock server's fixed test keypair.
//! - [`mock`]: a minimal 1.8.9 mock server (status, encrypted login with
//!   optional online verification and zlib compression, join, flat chunk,
//!   keep-alives, scripted Apollo/chat traffic) for exercising clients without
//!   a real server.
//!
//! Deferred on purpose: DNS SRV record lookup for server addresses, and the
//! Microsoft/Mojang account login flow (owned by `ojbs-accounts`). Compression
//! uses `flate2`, which is already in the workspace graph via `ojbs-decomp`;
//! `ureq` (for `--online` hasJoined) and `getrandom` are already in the
//! workspace lock via `ojbs-accounts`/`ring`, so this crate adds no new
//! downloaded dependency.

pub mod capture;
pub mod client;
pub mod crypto;
pub mod frame;
pub mod import;
pub mod inspect;
pub mod metrics;
pub mod minimap;
pub mod mock;
pub mod packet;
pub mod play;
pub mod registry;
pub mod status;
pub mod varint;
pub mod world;

pub use capture::{
    decode_capture, direction_from_byte, encode_capture, hex_preview, hex_preview_capped,
    packet_id, read_capture_file, replay_capture, state_from_byte, write_capture_file, CaptureError,
    CaptureReader, CaptureRecord, CaptureWriter, HexPreview, CAPTURE_HEADER_LEN, CAPTURE_MAGIC,
    CAPTURE_RECORD_HEADER_LEN, CAPTURE_VERSION, HEX_PREVIEW_CAP, MAX_CAPTURE_BYTES,
    MAX_CAPTURE_PACKET, MAX_CAPTURE_RECORDS,
};
pub use frame::{read_frame, Frame, FrameCodec, FrameError, MAX_PACKET_SIZE};
pub use import::{import_raw_log, raw_log_to_capture, ImportError, ImportReport};
pub use inspect::{
    capture_json, decode_record, decode_records, DecodeSummary, DecodedBody, DecodedRecord,
};
pub use crypto::{
    encrypt_handshake_response, minecraft_server_hash, parse_public_key_der,
    random_shared_secret, rsa_encrypt_pkcs1, test_public_key_der, Aes128, Cfb8, Cfb8Reader,
    Cfb8Writer, CryptoError, RsaPublicKey, Sha1,
};
pub use client::{
    join_world, login_offline, ping_server, CaptureTap, ClientError, ClientEvent, EventQueue,
    EventStream, Joined, LoginInfo, TapOptions, TcpClient, DEFAULT_EVENT_CAPACITY, DEFAULT_TIMEOUT,
};
pub use metrics::{
    LatencyKind, LatencyStats, LatencyWindow, PacketCounters, PacketKey, PacketMetrics,
    DEFAULT_METRICS_WINDOW, MAX_METRIC_KEYS, MAX_PENDING_RTTS,
};
pub use minimap::{
    height_shade, sorted_waypoints, BlockColorTable, MinimapColor, MinimapConfig, MinimapData,
    MinimapDot, MinimapDotKind, MinimapPixel, Waypoint, WaypointInfo, AIR_COLOR, GRASS_COLOR,
    ITEM_DOT_COLOR, MAX_COLOR_TABLE_ENTRIES, MAX_ENTITY_DOTS, MAX_RASTER_DIM, MAX_RADIUS_CHUNKS,
    MAX_SCALE, MAX_WAYPOINTS, MOB_DOT_COLOR, OTHER_DOT_COLOR, PLAYER_DOT_COLOR, STONE_COLOR,
    TRANSPARENT, UNKNOWN_BLOCK_COLOR, WATER_COLOR,
};
pub use mock::{
    serve as serve_mock, spawn as spawn_mock, ApolloFixture, MockConfig, MockHandle, MockStats,
    DEFAULT_COMPRESSION_THRESHOLD, DEFAULT_SESSION_SERVER, MOCK_PORT,
};
pub use packet::{
    Direction, NextState, Packet, PacketError, RawPacket, State, MAX_SERVER_ADDRESS_CHARS,
    MAX_STRING_CHARS, PROTOCOL_VERSION,
};
pub use play::{ClientboundPacket, PlayError, ServerboundPacket};
pub use registry::{id_of, kinds, lookup, name_of, PacketKind, PACKET_KINDS};
pub use status::{motd_plain, parse_status, ping, strip_format_codes, StatusError, StatusInfo, DEFAULT_PORT};
pub use world::{
    decode_paletted_section, ActiveEffect, ChunkState, Entity, EntityClass, EntityKind,
    LocalPlayer, MetaValue, Objective, Scoreboard, SectionData, SectionFormat, SectionLight,
    SectionSummary, Team, WorldConfig, WorldError, WorldState,
};
pub use varint::{
    read_varint, read_varlong, varint_len, varlong_len, write_varint, write_varlong, BlockPos,
    Cursor, CursorError, Slot, VarIntError, Writer, MAX_NBT_DEPTH, MAX_VARINT_BYTES, MAX_VARLONG_BYTES,
};
