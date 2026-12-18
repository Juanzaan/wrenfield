//! Minecraft 1.8.9 (protocol 47) wire layer: VarInts, packet framing, the
//! handshake/status/login packets and a server list ping - no renderer, no game state.
//!
//! - [`varint`]: bounded VarInt/VarLong plus a cursor and writer for packet fields.
//! - [`frame`]: length-prefixed framing, with zlib compression once `Set Compression` lands.
//! - [`packet`]: ids and payloads for the handshake, status and login phases.
//! - [`status`]: server list ping over `std::net`.
//!
//! Deferred on purpose: the rest of the play-phase packet set (only Disconnect is
//! modelled), AES-128-CFB8 stream encryption (needs crypto crates the workspace does not
//! carry yet), DNS SRV record lookup for server addresses, and the Mojang session join
//! (owned by `ojbs-accounts`). Compression uses `flate2`, which is already in the
//! workspace graph via `ojbs-decomp`, so this crate adds no new dependency.

pub mod frame;
pub mod packet;
pub mod status;
pub mod varint;

pub use frame::{read_frame, Frame, FrameCodec, FrameError, MAX_PACKET_SIZE};
pub use packet::{
    Direction, NextState, Packet, PacketError, RawPacket, State, MAX_SERVER_ADDRESS_CHARS,
    MAX_STRING_CHARS, PROTOCOL_VERSION,
};
pub use status::{motd_plain, parse_status, ping, strip_format_codes, StatusError, StatusInfo, DEFAULT_PORT};
pub use varint::{
    read_varint, read_varlong, varint_len, varlong_len, write_varint, write_varlong, BlockPos,
    Cursor, CursorError, VarIntError, Writer, MAX_VARINT_BYTES, MAX_VARLONG_BYTES,
};
