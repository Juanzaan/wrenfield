//! Length-prefixed framing over a `TcpStream`.
//!
//! Research says Lunar's real GameIPC is a WebSocket (`ws://127.0.0.1:28190`,
//! handshake in the `lc-handshake` subprotocol header). This module implements
//! the protobuf payload exchange over plain TCP for in-process use and tests:
//! each frame is a 4-byte big-endian length followed by the protobuf body.
//! The frame cap is enforced from the length prefix *before* the body is
//! allocated, and every socket carries connect/read/write timeouts.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use super::{Error, Result, LENGTH_PREFIX_BYTES, MAX_FRAME_BYTES};

/// Default deadline for opening the TCP connection (research notes 3 s).
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Default deadline for one frame read.
pub const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Default deadline for one frame write.
pub const DEFAULT_WRITE_TIMEOUT: Duration = Duration::from_secs(10);

/// Socket and framing knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportConfig {
    pub connect_timeout: Duration,
    pub read_timeout: Duration,
    pub write_timeout: Duration,
    pub max_frame_bytes: usize,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            read_timeout: DEFAULT_READ_TIMEOUT,
            write_timeout: DEFAULT_WRITE_TIMEOUT,
            max_frame_bytes: MAX_FRAME_BYTES,
        }
    }
}

/// Write one length-prefixed frame.
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8], max_frame: usize) -> Result<()> {
    if payload.len() > max_frame {
        return Err(Error::FrameTooLarge {
            len: payload.len(),
            max: max_frame,
        });
    }
    let len = payload.len() as u32;
    writer.write_all(&len.to_be_bytes())?;
    writer.write_all(payload)?;
    writer.flush()?;
    Ok(())
}

/// Read one length-prefixed frame, rejecting an oversized length before
/// allocating the body.
pub fn read_frame<R: Read>(reader: &mut R, max_frame: usize) -> Result<Vec<u8>> {
    let mut header = [0u8; LENGTH_PREFIX_BYTES];
    reader.read_exact(&mut header)?;
    let len = u32::from_be_bytes(header) as usize;
    if len > max_frame {
        return Err(Error::FrameTooLarge {
            len,
            max: max_frame,
        });
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    Ok(body)
}

/// A connected GameIPC socket with this module's framing and timeouts.
#[derive(Debug)]
pub struct TcpTransport {
    stream: TcpStream,
    config: TransportConfig,
}

impl TcpTransport {
    /// Connect to `addr` with the configured deadline and timeouts.
    pub fn connect(addr: SocketAddr, config: &TransportConfig) -> Result<Self> {
        let stream = TcpStream::connect_timeout(&addr, config.connect_timeout)?;
        Self::from_stream(stream, *config)
    }

    /// Adopt an already-connected stream (used by the server accept path).
    pub fn from_stream(stream: TcpStream, config: TransportConfig) -> Result<Self> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(config.read_timeout))?;
        stream.set_write_timeout(Some(config.write_timeout))?;
        Ok(Self { stream, config })
    }

    /// Send one protobuf frame.
    pub fn send(&mut self, payload: &[u8]) -> Result<()> {
        write_frame(&mut self.stream, payload, self.config.max_frame_bytes)
    }

    /// Receive one protobuf frame.
    pub fn recv(&mut self) -> Result<Vec<u8>> {
        read_frame(&mut self.stream, self.config.max_frame_bytes)
    }

    /// A second handle on the same socket (for a reader thread).
    pub fn try_clone(&self) -> Result<TcpStream> {
        Ok(self.stream.try_clone()?)
    }

    /// The underlying stream.
    pub fn stream(&self) -> &TcpStream {
        &self.stream
    }

    /// The framing configuration.
    pub fn config(&self) -> TransportConfig {
        self.config
    }

    /// Change the read deadline (the server uses a shorter one during the
    /// handshake).
    pub fn set_read_timeout(&self, timeout: Duration) -> Result<()> {
        Ok(self.stream.set_read_timeout(Some(timeout))?)
    }

    /// Shut the socket down for both directions.
    pub fn shutdown(&mut self) -> Result<()> {
        match self.stream.shutdown(std::net::Shutdown::Both) {
            Ok(()) => Ok(()),
            // Already closed by the peer: not an error at this layer.
            Err(e) if e.kind() == io::ErrorKind::NotConnected => Ok(()),
            Err(e) => Err(Error::Io(e)),
        }
    }
}
