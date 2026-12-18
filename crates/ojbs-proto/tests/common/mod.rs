//! A canned 1.8.9 status server for the integration tests: accepts one client,
//! answers the status request with fixed JSON and echoes the ping payload as a pong.

use std::io::Write;
use std::net::{SocketAddr, TcpListener};
use std::thread::{self, JoinHandle};

use ojbs_proto::frame::{read_frame, FrameCodec};
use ojbs_proto::packet::{Direction, NextState, Packet, State};

pub fn spawn_status_server(json: &str) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let json = json.to_string();
    let handle = thread::spawn(move || {
        let (mut stream, peer) = listener.accept().expect("accept");
        assert_eq!(peer.ip(), addr.ip());
        let codec = FrameCodec::new();

        let frame = read_frame(&mut stream, &codec).expect("read handshake");
        let handshake = Packet::decode(
            State::Handshaking,
            Direction::Serverbound,
            frame.id,
            &frame.payload,
        )
        .expect("decode handshake");
        match handshake {
            Packet::Handshake {
                protocol_version,
                server_address,
                server_port,
                next_state,
            } => {
                assert_eq!(protocol_version, 47);
                assert_eq!(server_address, "127.0.0.1");
                assert_eq!(server_port, addr.port());
                assert_eq!(next_state, NextState::Status);
            }
            other => panic!("expected handshake, got {other:?}"),
        }

        let frame = read_frame(&mut stream, &codec).expect("read status request");
        assert_eq!(frame.id, 0x00);
        assert!(frame.payload.is_empty());

        let raw = Packet::StatusResponse { json }
            .encode()
            .expect("encode status response");
        stream
            .write_all(&codec.encode(raw.id, &raw.payload).expect("frame response"))
            .expect("write response");

        let frame = read_frame(&mut stream, &codec).expect("read ping");
        assert_eq!(frame.id, 0x01);
        assert_eq!(frame.payload.len(), 8);
        let payload = i64::from_be_bytes(frame.payload[..8].try_into().expect("8 bytes"));
        let raw = Packet::Pong { payload }.encode().expect("encode pong");
        stream
            .write_all(&codec.encode(raw.id, &raw.payload).expect("frame pong"))
            .expect("write pong");
    });
    (addr, handle)
}
