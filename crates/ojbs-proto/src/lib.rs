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
//! - [`mock`]: a minimal 1.8.9 mock server (status, offline login, join, flat
//!   chunk, keep-alives, scripted Apollo/chat traffic) for exercising clients
//!   without a real server.
//!
//! Deferred on purpose: AES-128-CFB8 stream encryption (needs crypto crates the
//! workspace does not carry yet), DNS SRV record lookup for server addresses,
//! and the Mojang session join (owned by `ojbs-accounts`). Compression uses
//! `flate2`, which is already in the workspace graph via `ojbs-decomp`, so this
//! crate adds no new dependency.

pub mod capture;
pub mod frame;
pub mod import;
pub mod inspect;
pub mod mock;
pub mod packet;
pub mod play;
pub mod registry;
pub mod status;
pub mod varint;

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
pub use mock::{
    serve as serve_mock, spawn as spawn_mock, ApolloFixture, MockConfig, MockHandle, MockStats,
};
pub use packet::{
    Direction, NextState, Packet, PacketError, RawPacket, State, MAX_SERVER_ADDRESS_CHARS,
    MAX_STRING_CHARS, PROTOCOL_VERSION,
};
pub use play::{ClientboundPacket, PlayError, ServerboundPacket};
pub use registry::{id_of, kinds, lookup, name_of, PacketKind, PACKET_KINDS};
pub use status::{motd_plain, parse_status, ping, strip_format_codes, StatusError, StatusInfo, DEFAULT_PORT};
pub use varint::{
    read_varint, read_varlong, varint_len, varlong_len, write_varint, write_varlong, BlockPos,
    Cursor, CursorError, Slot, VarIntError, Writer, MAX_NBT_DEPTH, MAX_VARINT_BYTES, MAX_VARLONG_BYTES,
};
