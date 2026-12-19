//! A canned 1.8.9 status server for the integration tests: accepts one client,
//! answers the status request with fixed JSON and echoes the ping payload as a pong.
#![allow(dead_code)]

use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ojbs_proto::crypto::{encrypt_handshake_response, random_shared_secret, Cfb8, Cfb8Reader, Cfb8Writer};
use ojbs_proto::frame::{read_frame, Frame, FrameCodec, FrameError};
use ojbs_proto::mock::MockHandle;
use ojbs_proto::packet::{Direction, NextState, Packet, State};
use ojbs_proto::play::{ClientboundPacket, ServerboundPacket};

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
            State::Handshake,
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

/// A 1.8.9 test client using this crate's own framing, crypto and decoders:
/// handshake, encrypted login (RSA handshake + AES-128/CFB8), optional
/// `Set Compression`, then play packets through the active cipher and codec.
pub struct LoginClient {
    pub stream: TcpStream,
    pub codec: FrameCodec,
    pub inbound: Option<Cfb8>,
    pub outbound: Option<Cfb8>,
}

impl LoginClient {
    pub fn connect(addr: SocketAddr) -> Self {
        let stream = TcpStream::connect(addr).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        Self {
            stream,
            codec: FrameCodec::new(),
            inbound: None,
            outbound: None,
        }
    }

    /// Full offline/online login: handshake, Login Start, Encryption Request,
    /// Encryption Response, optional Set Compression, Login Success.
    pub fn login(server: &MockHandle, name: &str) -> Self {
        let mut client = Self::connect(server.addr());
        client.start_login(server, name);
        match client.read_login() {
            Packet::EncryptionRequest {
                public_key,
                verify_token,
                ..
            } => {
                let secret = random_shared_secret().expect("secret");
                let (shared_secret, verify_token) =
                    encrypt_handshake_response(&public_key, &secret, &verify_token)
                        .expect("encrypt response");
                client.write_packet(&Packet::EncryptionResponse {
                    shared_secret,
                    verify_token,
                });
                client.enable_encryption(&secret);
            }
            other => panic!("expected encryption request, got {other:?}"),
        }
        match client.read_login() {
            Packet::LoginSuccess { username, uuid } => {
                assert_eq!(username, name);
                assert_eq!(uuid.len(), 36);
            }
            other => panic!("expected login success, got {other:?}"),
        }
        client
    }

    pub fn start_login(&mut self, server: &MockHandle, name: &str) {
        self.write_packet(&Packet::handshake(
            "127.0.0.1",
            server.port(),
            NextState::Login,
        ));
        self.write_packet(&Packet::LoginStart {
            name: name.to_string(),
        });
    }

    pub fn enable_encryption(&mut self, secret: &[u8; 16]) {
        self.inbound = Some(Cfb8::decryptor(secret, secret));
        self.outbound = Some(Cfb8::encryptor(secret, secret));
    }

    /// Write a login/status packet framed with the current codec and cipher.
    pub fn write_packet(&mut self, packet: &Packet) {
        let raw = packet.encode().expect("encode packet");
        self.write_raw(raw.id, &raw.payload);
    }

    /// Write one framed packet with an explicit id and payload.
    pub fn write_raw(&mut self, id: i32, payload: &[u8]) {
        let wire = self.codec.encode(id, payload).expect("frame packet");
        match self.outbound.clone() {
            Some(cipher) => {
                let mut writer = Cfb8Writer::new(&mut self.stream, cipher);
                writer.write_all(&wire).expect("write encrypted packet");
                let updated = writer.cipher().clone();
                drop(writer);
                self.outbound = Some(updated);
            }
            None => self.stream.write_all(&wire).expect("write packet"),
        }
    }

    pub fn read_frame(&mut self) -> Result<Frame, FrameError> {
        match self.inbound.clone() {
            Some(cipher) => {
                let mut reader = Cfb8Reader::new(&mut self.stream, cipher);
                let frame = read_frame(&mut reader, &self.codec);
                let updated = reader.cipher().clone();
                drop(reader);
                self.inbound = Some(updated);
                frame
            }
            None => read_frame(&mut self.stream, &self.codec),
        }
    }

    /// Read the next login-phase packet, applying `Set Compression` and
    /// skipping it so callers see the next real packet.
    pub fn read_login(&mut self) -> Packet {
        loop {
            let frame = self.read_frame().expect("read login");
            let packet = Packet::decode(State::Login, Direction::Clientbound, frame.id, &frame.payload)
                .expect("decode login");
            match packet {
                Packet::SetCompression { threshold } => {
                    self.codec.apply_compression(threshold);
                }
                other => return other,
            }
        }
    }

    pub fn read_play(&mut self) -> ClientboundPacket {
        let frame = self.read_frame().expect("read play");
        ClientboundPacket::decode(frame.id, &frame.payload).expect("decode play")
    }

    pub fn send_play(&mut self, packet: &ServerboundPacket) {
        let payload = packet.encode().expect("encode serverbound");
        self.write_raw(packet.id(), &payload);
    }
}
