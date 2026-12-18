//! `lunarclient.apollo.transfer.v1` — server ping and transfer requests.
//!
//! `PingData`: 1 `server_ip`, 2 `status` (`Status`), 3 `ping` (int32).
//! `PingRequest`: 1 `request_id` (bytes), 2 `repeated server_ips` (string).
//! `PingResponse`: 1 `request_id`, 2 `repeated ping_data` (`PingData`).
//! `TransferRequest`: 1 `request_id`, 2 `server_ip`.
//! `TransferResponse`: 1 `request_id`, 2 `status` (`Status`).

use serde::{Deserialize, Serialize};

use super::wire::{check_capacity, guard_len, put_bytes, read_repeated_string};
use super::{expect_wire, put_int32, put_message, put_string, ApolloError, Reader};

pub const PING_DATA_TYPE: &str = "lunarclient.apollo.transfer.v1.PingData";
pub const PING_REQUEST_TYPE: &str = "lunarclient.apollo.transfer.v1.PingRequest";
pub const PING_RESPONSE_TYPE: &str = "lunarclient.apollo.transfer.v1.PingResponse";
pub const TRANSFER_REQUEST_TYPE: &str = "lunarclient.apollo.transfer.v1.TransferRequest";
pub const TRANSFER_RESPONSE_TYPE: &str = "lunarclient.apollo.transfer.v1.TransferResponse";

/// `PingData.Status` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PingStatus {
    Unspecified = 0,
    Success = 1,
    TimedOut = 2,
}

/// `TransferResponse.Status` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransferStatus {
    Unspecified = 0,
    Accepted = 1,
    Rejected = 2,
}

/// `lunarclient.apollo.transfer.v1.PingData`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PingData {
    pub server_ip: String,
    pub status: i32,
    pub ping: i32,
}

pub fn decode_ping_data(bytes: &[u8]) -> Result<PingData, ApolloError> {
    guard_len(bytes)?;
    let mut out = PingData::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.server_ip = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.status = r.int32()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.ping = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_ping_data(msg: &PingData) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.server_ip);
    if msg.status != 0 {
        put_int32(&mut out, 2, msg.status);
    }
    if msg.ping != 0 {
        put_int32(&mut out, 3, msg.ping);
    }
    out
}

/// `lunarclient.apollo.transfer.v1.PingRequest`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PingRequest {
    pub request_id: Vec<u8>,
    pub server_ips: Vec<String>,
}

pub fn decode_ping_request(bytes: &[u8]) -> Result<PingRequest, ApolloError> {
    guard_len(bytes)?;
    let mut out = PingRequest::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            2 => read_repeated_string(&mut r, field, wire, &mut out.server_ips)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_ping_request(msg: &PingRequest) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, &msg.request_id);
    for ip in &msg.server_ips {
        super::put_bytes_field(&mut out, 2, ip.as_bytes());
    }
    out
}

/// `lunarclient.apollo.transfer.v1.PingResponse`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PingResponse {
    pub request_id: Vec<u8>,
    pub ping_data: Vec<PingData>,
}

pub fn decode_ping_response(bytes: &[u8]) -> Result<PingResponse, ApolloError> {
    guard_len(bytes)?;
    let mut out = PingResponse::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.ping_data.len(), 1)?;
                out.ping_data.push(decode_ping_data(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_ping_response(msg: &PingResponse) -> Vec<u8> {
    let mut out = Vec::new();
    if !msg.request_id.is_empty() {
        super::put_bytes_field(&mut out, 1, &msg.request_id);
    }
    for data in &msg.ping_data {
        put_message(&mut out, 2, &encode_ping_data(data));
    }
    out
}

/// `lunarclient.apollo.transfer.v1.TransferRequest`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TransferRequest {
    pub request_id: Vec<u8>,
    pub server_ip: String,
}

pub fn decode_transfer_request(bytes: &[u8]) -> Result<TransferRequest, ApolloError> {
    guard_len(bytes)?;
    let mut out = TransferRequest::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.server_ip = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_transfer_request(msg: &TransferRequest) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, &msg.request_id);
    put_string(&mut out, 2, &msg.server_ip);
    out
}

/// `lunarclient.apollo.transfer.v1.TransferResponse`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TransferResponse {
    pub request_id: Vec<u8>,
    pub status: i32,
}

pub fn decode_transfer_response(bytes: &[u8]) -> Result<TransferResponse, ApolloError> {
    guard_len(bytes)?;
    let mut out = TransferResponse::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.status = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_transfer_response(msg: &TransferResponse) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, &msg.request_id);
    if msg.status != 0 {
        put_int32(&mut out, 2, msg.status);
    }
    out
}

/// Decoded `lunarclient.apollo.transfer.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferMessage {
    PingData(PingData),
    PingRequest(PingRequest),
    PingResponse(PingResponse),
    TransferRequest(TransferRequest),
    TransferResponse(TransferResponse),
}

pub fn type_name(msg: &TransferMessage) -> &'static str {
    match msg {
        TransferMessage::PingData(_) => PING_DATA_TYPE,
        TransferMessage::PingRequest(_) => PING_REQUEST_TYPE,
        TransferMessage::PingResponse(_) => PING_RESPONSE_TYPE,
        TransferMessage::TransferRequest(_) => TRANSFER_REQUEST_TYPE,
        TransferMessage::TransferResponse(_) => TRANSFER_RESPONSE_TYPE,
    }
}

pub fn summary(msg: &TransferMessage) -> String {
    match msg {
        TransferMessage::PingData(m) => format!(
            "transfer ping data ip=\"{}\" status={} ping={}",
            m.server_ip, m.status, m.ping
        ),
        TransferMessage::PingRequest(m) => format!(
            "transfer ping request id={} bytes ips={}",
            m.request_id.len(),
            m.server_ips.len()
        ),
        TransferMessage::PingResponse(m) => format!(
            "transfer ping response id={} bytes results={}",
            m.request_id.len(),
            m.ping_data.len()
        ),
        TransferMessage::TransferRequest(m) => format!(
            "transfer request id={} bytes server=\"{}\"",
            m.request_id.len(),
            m.server_ip
        ),
        TransferMessage::TransferResponse(m) => format!(
            "transfer response id={} bytes status={}",
            m.request_id.len(),
            m.status
        ),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<TransferMessage>, ApolloError> {
    let msg = match name {
        PING_DATA_TYPE => TransferMessage::PingData(decode_ping_data(body)?),
        PING_REQUEST_TYPE => TransferMessage::PingRequest(decode_ping_request(body)?),
        PING_RESPONSE_TYPE => TransferMessage::PingResponse(decode_ping_response(body)?),
        TRANSFER_REQUEST_TYPE => TransferMessage::TransferRequest(decode_transfer_request(body)?),
        TRANSFER_RESPONSE_TYPE => TransferMessage::TransferResponse(decode_transfer_response(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &TransferMessage) -> (&'static str, Vec<u8>) {
    match msg {
        TransferMessage::PingData(m) => (PING_DATA_TYPE, encode_ping_data(m)),
        TransferMessage::PingRequest(m) => (PING_REQUEST_TYPE, encode_ping_request(m)),
        TransferMessage::PingResponse(m) => (PING_RESPONSE_TYPE, encode_ping_response(m)),
        TransferMessage::TransferRequest(m) => (TRANSFER_REQUEST_TYPE, encode_transfer_request(m)),
        TransferMessage::TransferResponse(m) => (TRANSFER_RESPONSE_TYPE, encode_transfer_response(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_messages_round_trip() {
        let response = PingResponse {
            request_id: vec![1, 2],
            ping_data: vec![
                PingData {
                    server_ip: "a.example:25565".to_string(),
                    status: PingStatus::Success as i32,
                    ping: 42,
                },
                PingData::default(),
            ],
        };
        let bytes = encode_ping_response(&response);
        assert_eq!(decode_ping_response(&bytes).unwrap(), response);
        assert_eq!(encode_ping_response(&decode_ping_response(&bytes).unwrap()), bytes);

        let request = PingRequest {
            request_id: vec![9],
            server_ips: vec!["a".to_string(), String::new()],
        };
        let bytes = encode_ping_request(&request);
        assert_eq!(decode_ping_request(&bytes).unwrap(), request);

        let transfer = TransferResponse {
            request_id: vec![7],
            status: TransferStatus::Rejected as i32,
        };
        let bytes = encode_transfer_response(&transfer);
        assert_eq!(decode_transfer_response(&bytes).unwrap(), transfer);
        assert_eq!(
            decode_body(TRANSFER_RESPONSE_TYPE, &bytes).unwrap(),
            Some(TransferMessage::TransferResponse(transfer))
        );
        assert_eq!((PingStatus::Success as i32, TransferStatus::Accepted as i32), (1, 1));
    }

    #[test]
    fn transfer_matches_golden_bytes() {
        let data = PingData {
            server_ip: "h".to_string(),
            status: PingStatus::TimedOut as i32,
            ping: 0,
        };
        assert_eq!(encode_ping_data(&data), vec![0x0a, 0x01, b'h', 0x10, 0x02]);
        let request = PingRequest {
            request_id: vec![0xaa],
            server_ips: vec!["x".to_string()],
        };
        assert_eq!(
            encode_ping_request(&request),
            vec![0x0a, 0x01, 0xaa, 0x12, 0x01, b'x']
        );
    }

    #[test]
    fn transfer_empty_message_uses_defaults() {
        assert_eq!(decode_ping_data(&[]).unwrap(), PingData::default());
        assert!(encode_transfer_request(&TransferRequest::default()).is_empty());
        assert_eq!(decode_ping_response(&[]).unwrap(), PingResponse::default());
    }

    #[test]
    fn transfer_rejects_malformed_input() {
        assert_eq!(
            decode_ping_data(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_ping_response(&[0x12, 0x02, 0x0a]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_ping_request(&[0x12, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
    }
}
