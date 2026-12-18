//! Adversarial probes: hostile bytes must produce errors, never panics.

use ojbs_proto::frame::{FrameCodec, MAX_PACKET_SIZE};
use ojbs_proto::packet::{Direction, Packet, State};
use ojbs_proto::varint::{read_varlong, Cursor, Writer};

fn xorshift(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[test]
fn random_bytes_never_panic_in_frame_or_cursor() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let codecs = [
        FrameCodec::new(),
        FrameCodec::with_compression(0),
        FrameCodec::with_compression(16),
        FrameCodec::with_compression(MAX_PACKET_SIZE),
    ];
    for _ in 0..20_000 {
        let len = (xorshift(&mut seed) % 64) as usize;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push((xorshift(&mut seed) & 0xff) as u8);
        }
        for codec in &codecs {
            let _ = codec.decode(&bytes);
            let _ = codec.decode_prefix(&bytes);
        }
        let mut cursor = Cursor::new(&bytes);
        let _ = cursor.read_string(32);
        let mut cursor = Cursor::new(&bytes);
        let _ = cursor.read_byte_array();
        let mut cursor = Cursor::new(&bytes);
        let _ = cursor.read_position();
        let _ = read_varlong(&bytes);
        let _ = Packet::decode(State::Handshaking, Direction::Serverbound, 0x00, &bytes);
        let _ = Packet::decode(State::Login, Direction::Clientbound, 0x01, &bytes);
    }
}

#[test]
fn writer_round_trips_hostile_strings() {
    for text in ["", "é", "€", "🎮", "a\u{0}b"] {
        let mut w = Writer::new();
        w.write_string(text);
        let bytes = w.into_inner();
        let mut c = Cursor::new(&bytes);
        assert_eq!(c.read_string(32767).unwrap(), text);
    }
}
