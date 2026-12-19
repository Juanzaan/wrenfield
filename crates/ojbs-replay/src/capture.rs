//! Bridging `ojbs-proto` packet captures (`OJBSPCAP`) into replay containers.
//!
//! A capture is a flat list of timestamped raw Minecraft packets
//! (`direction, state, timestamp_ms, varint id + payload`). Both replay
//! containers carry the same packet plus a relative millisecond timeline:
//!
//! - **`.mcpr`**: each capture record becomes one `recording.tmcpr` record
//!   (`int32 time, int32 length, varint id + body`).
//! - **`.rewind`**: each capture record becomes a group-0 `RawNetwork` event
//!   carrying the packet id, payload, direction and state; `TickMarker` events
//!   are interleaved from the timestamps by the Rewind stream encoder.
//!
//! Capture timestamps are milliseconds since an arbitrary epoch, so the first
//! record's timestamp becomes the zero point of the replay timeline. A capture
//! that starts at zero round-trips its timestamps unchanged. An empty capture
//! is refused: there is nothing to replay.

use std::path::Path;

use serde::Serialize;

use ojbs_proto::capture::{CaptureError, CaptureRecord};
use ojbs_proto::{Direction, State};

use crate::error::{ReplayError, Result};
use crate::loader::{
    self, RawNetworkPacket, DIRECTION_CLIENTBOUND, DIRECTION_SERVERBOUND, STATE_PLAY,
};
use crate::metadata::{
    McprMetadata, ReplayFormat, RewindMetadata, MC_VERSION_1_8_9, PROTOCOL_1_8_9,
};
use crate::registry::RAW_NETWORK;
use crate::stream::StreamRecord;
use crate::writer::{self, ReplayDocument};

/// Recording settings used to assemble container metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureConfig {
    /// Server name written to `metaData.json` (`serverName`).
    pub server_name: Option<String>,
    /// Minecraft version; 1.8.9 by default.
    pub mc_version: String,
    /// Player name written to `metadata.json` (`playerName`).
    pub username: Option<String>,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            server_name: None,
            mc_version: MC_VERSION_1_8_9.to_owned(),
            username: None,
        }
    }
}

impl CaptureConfig {
    /// Defaults for a 1.8.9 capture.
    pub fn new_1_8_9() -> Self {
        Self::default()
    }

    /// Set the server name.
    pub fn with_server(mut self, server: impl Into<String>) -> Self {
        self.server_name = Some(server.into());
        self
    }

    /// Set the player name.
    pub fn with_user(mut self, user: impl Into<String>) -> Self {
        self.username = Some(user.into());
        self
    }

    /// Set the Minecraft version.
    pub fn with_mc_version(mut self, version: impl Into<String>) -> Self {
        self.mc_version = version.into();
        self
    }
}

/// What a capture conversion did, for the CLI and for tests.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureReport {
    pub source: String,
    pub target: String,
    pub target_format: String,
    pub mc_version: String,
    pub server: Option<String>,
    pub user: Option<String>,
    /// Capture records read.
    pub packets_in: usize,
    /// Stream records written; for `.rewind` this includes `TickMarker`s.
    pub packets_out: usize,
    /// `TickMarker` events interleaved into a Rewind stream.
    pub tick_markers: usize,
    pub bytes_out: usize,
}

/// Map a capture direction to the `RawNetwork` direction ordinal.
///
/// Capture bytes and MCProtocolLib ordinals use opposite orders: capture
/// `0 = serverbound, 1 = clientbound`; `RawNetwork` `0 = clientbound,
/// 1 = serverbound`.
pub const fn raw_direction(direction: Direction) -> i32 {
    match direction {
        Direction::Serverbound => DIRECTION_SERVERBOUND,
        Direction::Clientbound => DIRECTION_CLIENTBOUND,
    }
}

/// Map a capture state to the `RawNetwork` state ordinal.
pub const fn raw_state(state: State) -> i32 {
    match state {
        State::Handshake => 0,
        State::Status => 1,
        State::Login => 2,
        State::Play => STATE_PLAY,
    }
}

/// Assemble both metadata blocks from the config and the recording length.
pub fn assemble_metadata(
    config: &CaptureConfig,
    duration_ms: i64,
) -> (McprMetadata, RewindMetadata) {
    let mc_version = if config.mc_version.is_empty() {
        MC_VERSION_1_8_9.to_owned()
    } else {
        config.mc_version.clone()
    };

    let mut upstream = McprMetadata {
        duration: duration_ms,
        mcversion: mc_version.clone(),
        protocol: PROTOCOL_1_8_9,
        generator: Some("ojbs-replay".to_owned()),
        ..McprMetadata::default()
    };
    upstream.server_name = config.server_name.clone();

    let mut rewind = RewindMetadata::new_1_8_9(duration_ms, -1);
    rewind.minecraft_version = mc_version;
    rewind.player_name = config
        .username
        .clone()
        .unwrap_or_else(|| "Unknown".to_owned());

    (upstream, rewind)
}

/// Build a replay document from capture records for `target`.
pub fn document_from_capture(
    records: &[CaptureRecord],
    target: ReplayFormat,
    config: &CaptureConfig,
) -> Result<(ReplayDocument, usize)> {
    if records.is_empty() {
        return Err(ReplayError::Format(
            "capture has no records to replay".into(),
        ));
    }

    let base = records[0].timestamp_ms;
    let mut packets = Vec::with_capacity(records.len());
    let mut last_time: Option<i64> = None;
    let mut tick_markers = 0usize;

    for (index, record) in records.iter().enumerate() {
        let (packet_id, used) = ojbs_proto::varint::read_varint(&record.raw)
            .map_err(|err| ReplayError::Format(format!("capture record {index}: {err}")))?;
        let payload = &record.raw[used..];
        let relative = record.timestamp_ms.saturating_sub(base);
        let time_ms = i64::try_from(relative).map_err(|_| {
            ReplayError::Format(format!(
                "capture record {index}: timestamp {} is out of range",
                record.timestamp_ms
            ))
        })?;

        if last_time != Some(time_ms) {
            tick_markers += 1;
            last_time = Some(time_ms);
        }

        match target {
            ReplayFormat::UpstreamMcpr => {
                packets.push(StreamRecord::new(time_ms, packet_id, payload.to_vec()));
            }
            ReplayFormat::LunarRewind => {
                let raw = RawNetworkPacket {
                    packet_id,
                    data: payload.to_vec(),
                    direction: raw_direction(record.direction),
                    state: raw_state(record.state),
                };
                packets.push(StreamRecord::new(
                    time_ms,
                    RAW_NETWORK,
                    loader::encode_raw_network(&raw),
                ));
            }
        }
    }

    let mut doc = ReplayDocument::new(target);
    let duration = packets.iter().map(|record| record.time_ms).max().unwrap_or(0);
    let (upstream, rewind) = assemble_metadata(config, duration);
    doc.upstream = upstream;
    doc.rewind = rewind;
    doc.packets = packets;
    Ok((doc, tick_markers))
}

/// Convert capture records in memory and return the document plus report fields.
pub fn document_for_target(
    records: &[CaptureRecord],
    target: ReplayFormat,
    config: &CaptureConfig,
) -> Result<(ReplayDocument, usize)> {
    document_from_capture(records, target, config)
}

/// Read a capture file and write the replay container its output extension names.
pub fn from_capture(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    config: &CaptureConfig,
) -> Result<CaptureReport> {
    let source = source.as_ref();
    let target = target.as_ref();
    let out_format = crate::convert::target_format(target)?;
    let records = ojbs_proto::read_capture_file(source).map_err(capture_error)?;
    let (document, tick_markers) = document_from_capture(&records, out_format, config)?;

    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let bytes_out = writer::write(&document, target)?;
    let packets_out = match out_format {
        ReplayFormat::LunarRewind => {
            crate::stream::rewind_record_count(&document.packets, true)
        }
        ReplayFormat::UpstreamMcpr => document.packets.len(),
    };

    Ok(CaptureReport {
        source: source.display().to_string(),
        target: target.display().to_string(),
        target_format: out_format.as_str().to_owned(),
        mc_version: document.upstream.mcversion.clone(),
        server: config.server_name.clone(),
        user: config.username.clone(),
        packets_in: records.len(),
        packets_out,
        tick_markers,
        bytes_out,
    })
}

fn capture_error(err: CaptureError) -> ReplayError {
    match err {
        CaptureError::Io { kind, message } => {
            ReplayError::Io(std::io::Error::new(kind, message))
        }
        other => ReplayError::Format(format!("capture: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_and_states_map_to_raw_network_ordinals() {
        assert_eq!(raw_direction(Direction::Clientbound), DIRECTION_CLIENTBOUND);
        assert_eq!(raw_direction(Direction::Serverbound), DIRECTION_SERVERBOUND);
        assert_eq!(raw_state(State::Handshake), 0);
        assert_eq!(raw_state(State::Status), 1);
        assert_eq!(raw_state(State::Login), 2);
        assert_eq!(raw_state(State::Play), STATE_PLAY);
    }

    #[test]
    fn metadata_takes_the_configured_values() {
        let config = CaptureConfig::default()
            .with_server("mc.example.net")
            .with_user("killywilly");
        let (upstream, rewind) = assemble_metadata(&config, 1500);
        assert_eq!(upstream.server_name.as_deref(), Some("mc.example.net"));
        assert_eq!(upstream.mcversion, "1.8.9");
        assert_eq!(upstream.protocol, 47);
        assert_eq!(upstream.duration, 1500);
        assert_eq!(rewind.player_name, "killywilly");
        assert_eq!(rewind.minecraft_version, "1.8.9");
        assert_eq!(rewind.minecraft_protocol_version, 47);
        assert_eq!(rewind.duration, 1500);
    }

    #[test]
    fn empty_records_fail_closed() {
        for target in [ReplayFormat::LunarRewind, ReplayFormat::UpstreamMcpr] {
            assert!(matches!(
                document_from_capture(&[], target, &CaptureConfig::default()),
                Err(ReplayError::Format(_))
            ));
        }
    }
}
