//! Compression for the Lunar Rewind record stream.
//!
//! `RewindType` on disk is a string: `zlib`, `zstd`, `lz4`, `dynamic`. Only
//! `zlib` stores its output self-describing; `zstd`, `lz4` and `dynamic` write
//! the raw length in front of every record because the decoders need it, which
//! is exactly the `uncompressedLength` field in the framing.
//!
//! `dynamic` picks per record: `zstd` at or above 64 KiB, `lz4` below it.

use std::fmt;
use std::io::Read;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{ReplayError, Result};
use crate::limits::Limits;

/// Size at which `dynamic` switches from lz4 to zstd.
pub const DYNAMIC_ZSTD_THRESHOLD: usize = 65_536;

/// The compression tag written into `metadata.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compression {
    Zlib,
    Zstd,
    Lz4,
    Dynamic,
    /// A tag this build does not know. Kept verbatim so metadata round-trips.
    Unknown(String),
}

impl Compression {
    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "zlib" => Self::Zlib,
            "zstd" => Self::Zstd,
            "lz4" => Self::Lz4,
            "dynamic" => Self::Dynamic,
            other => Self::Unknown(other.to_owned()),
        }
    }

    pub fn tag(&self) -> &str {
        match self {
            Self::Zlib => "zlib",
            Self::Zstd => "zstd",
            Self::Lz4 => "lz4",
            Self::Dynamic => "dynamic",
            Self::Unknown(tag) => tag,
        }
    }

    /// Whether the record framing carries `uncompressedLength` for this type.
    pub fn stores_raw_len(&self) -> bool {
        match self {
            Self::Zlib => false,
            Self::Zstd | Self::Lz4 | Self::Dynamic => true,
            Self::Unknown(_) => true,
        }
    }

    /// Resolve a per-record algorithm. `dynamic` needs the raw size, so an
    /// unknown type is returned unchanged and fails at decode time.
    pub fn resolve(&self, raw_len: usize) -> Self {
        match self {
            Self::Dynamic => {
                if raw_len >= DYNAMIC_ZSTD_THRESHOLD {
                    Self::Zstd
                } else {
                    Self::Lz4
                }
            }
            other => other.clone(),
        }
    }

    /// Whether this build can decode the algorithm without a feature flag.
    pub fn available(&self) -> bool {
        match self {
            Self::Zlib => true,
            Self::Zstd => cfg!(feature = "zstd"),
            Self::Lz4 => cfg!(feature = "lz4"),
            Self::Dynamic => cfg!(feature = "zstd") && cfg!(feature = "lz4"),
            Self::Unknown(_) => false,
        }
    }
}

impl fmt::Display for Compression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag())
    }
}

impl Serialize for Compression {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.tag())
    }
}

impl<'de> Deserialize<'de> for Compression {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct TagVisitor;

        impl Visitor<'_> for TagVisitor {
            type Value = Compression;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a compression tag string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<Self::Value, E> {
                Ok(Compression::from_tag(value))
            }
        }

        deserializer.deserialize_str(TagVisitor)
    }
}

/// Inflate one record, bounded by `limits.max_inflated_record` and by the
/// declared raw length when the framing carries one.
pub fn decompress(
    compression: &Compression,
    payload: &[u8],
    raw_len: Option<usize>,
    limits: &Limits,
) -> Result<Vec<u8>> {
    let cap = limits.max_inflated_record;
    if let Some(raw) = raw_len {
        limits.check("record raw length", raw, cap)?;
    }
    let algorithm = compression.resolve(raw_len.unwrap_or(0));
    match algorithm {
        Compression::Zlib => {
            // "compressed payload, or raw when ZLIB-less": a zlib record whose
            // bytes are not a zlib stream is stored verbatim.
            if !looks_like_zlib(payload) {
                limits.check("stored record", payload.len(), cap)?;
                return Ok(payload.to_vec());
            }
            inflate(payload, raw_len, cap)
        }
        Compression::Zstd => zstd_decompress(payload, raw_len, cap),
        Compression::Lz4 => lz4_decompress(payload, raw_len, cap),
        Compression::Dynamic => Err(ReplayError::Format(
            "dynamic compression needs a raw length to resolve".into(),
        )),
        Compression::Unknown(tag) => Err(ReplayError::CompressionUnavailable {
            algorithm: "compression",
            hint: format!("the recorder wrote an unknown tag {tag:?}"),
        }),
    }
}

/// Compress one record. Only `zlib` is written: the recorder uses
/// `Deflater(1)` (fastest), and level 1 is what a compatible writer should emit.
pub fn compress(compression: &Compression, payload: &[u8], level: u32) -> Result<Vec<u8>> {
    match compression {
        Compression::Zlib => {
            use flate2::write::ZlibEncoder;
            use std::io::Write;

            let mut encoder = ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
            encoder.write_all(payload)?;
            Ok(encoder.finish()?)
        }
        Compression::Unknown(tag) => Err(ReplayError::CompressionUnavailable {
            algorithm: "compression",
            hint: format!("cannot write unknown tag {tag:?}"),
        }),
        other => Err(ReplayError::CompressionUnavailable {
            algorithm: "compression",
            hint: format!(
                "writing {} is not implemented; the recorder writes zlib",
                other.tag()
            ),
        }),
    }
}

/// `true` when the first two bytes form a zlib header (CMF/FLG, FCHECK valid).
pub fn looks_like_zlib(payload: &[u8]) -> bool {
    if payload.len() < 2 {
        return false;
    }
    let cmf = u16::from(payload[0]);
    let flg = u16::from(payload[1]);
    (cmf & 0x0f) == 8 && ((cmf << 8) | flg) % 31 == 0
}

fn inflate(payload: &[u8], expected: Option<usize>, cap: usize) -> Result<Vec<u8>> {
    let limit = expected.unwrap_or(cap).min(cap);
    let mut out = Vec::with_capacity(limit.min(1 << 20));
    let mut decoder = flate2::read::ZlibDecoder::new(payload).take(limit as u64 + 1);
    decoder
        .read_to_end(&mut out)
        .map_err(|e| ReplayError::Compression {
            algorithm: "zlib",
            message: e.to_string(),
        })?;
    if out.len() > limit {
        return Err(ReplayError::Bounds {
            what: "inflated record",
            len: out.len(),
            max: limit,
        });
    }
    if let Some(expected) = expected {
        if out.len() != expected {
            return Err(ReplayError::Compression {
                algorithm: "zlib",
                message: format!("inflated to {} bytes, record declares {expected}", out.len()),
            });
        }
    }
    Ok(out)
}

#[cfg(feature = "zstd")]
fn zstd_decompress(_payload: &[u8], _expected: Option<usize>, _cap: usize) -> Result<Vec<u8>> {
    // No zstd decoder is linked. Saying so beats guessing at the bytes.
    Err(ReplayError::CompressionUnavailable {
        algorithm: "zstd",
        hint: "the zstd feature is on but no decoder backend is linked; add `zstd = \"0.13\"` \
               to crates/ojbs-replay/Cargo.toml and call zstd::bulk::decompress here"
            .into(),
    })
}

#[cfg(not(feature = "zstd"))]
fn zstd_decompress(_payload: &[u8], _expected: Option<usize>, _cap: usize) -> Result<Vec<u8>> {
    Err(ReplayError::CompressionUnavailable {
        algorithm: "zstd",
        hint: "rebuild with --features zstd".into(),
    })
}

#[cfg(feature = "lz4")]
fn lz4_decompress(payload: &[u8], expected: Option<usize>, cap: usize) -> Result<Vec<u8>> {
    lz4_block_decompress(payload, expected, cap)
}

#[cfg(not(feature = "lz4"))]
fn lz4_decompress(_payload: &[u8], _expected: Option<usize>, _cap: usize) -> Result<Vec<u8>> {
    Err(ReplayError::CompressionUnavailable {
        algorithm: "lz4",
        hint: "rebuild with --features lz4".into(),
    })
}

/// LZ4 block decoder (not the frame format). A sequence is a token byte, the
/// literals it announces, a 2-byte little-endian match offset and the match
/// length; the final sequence carries literals only. Overlapping matches are
/// legal and copy byte by byte, which is what makes the decoder a loop rather
/// than a slice copy.
#[cfg(feature = "lz4")]
pub fn lz4_block_decompress(payload: &[u8], expected: Option<usize>, cap: usize) -> Result<Vec<u8>> {
    let limit = expected.unwrap_or(cap).min(cap);
    let mut out: Vec<u8> = Vec::with_capacity(limit.min(1 << 20));
    let mut pos = 0usize;

    loop {
        let token = *payload.get(pos).ok_or(ReplayError::Truncated {
            what: "lz4 token",
            needed: pos + 1,
            remaining: payload.len(),
        })?;
        pos += 1;

        let mut literal_len = usize::from(token >> 4);
        if literal_len == 15 {
            loop {
                let byte = *payload.get(pos).ok_or(ReplayError::Truncated {
                    what: "lz4 literal length",
                    needed: pos + 1,
                    remaining: payload.len(),
                })?;
                pos += 1;
                literal_len = literal_len
                    .checked_add(usize::from(byte))
                    .ok_or_else(|| ReplayError::Format("lz4 literal length overflows".into()))?;
            }
        }

        let literal_end = pos
            .checked_add(literal_len)
            .ok_or_else(|| ReplayError::Format("lz4 literal run overflows".into()))?;
        if literal_end > payload.len() {
            return Err(ReplayError::Truncated {
                what: "lz4 literals",
                needed: literal_end,
                remaining: payload.len(),
            });
        }
        if out.len() + literal_len > limit {
            return Err(ReplayError::Bounds {
                what: "lz4 output",
                len: out.len() + literal_len,
                max: limit,
            });
        }
        out.extend_from_slice(&payload[pos..literal_end]);
        pos = literal_end;

        if pos == payload.len() {
            break;
        }

        if pos + 2 > payload.len() {
            return Err(ReplayError::Truncated {
                what: "lz4 match offset",
                needed: pos + 2,
                remaining: payload.len(),
            });
        }
        let offset = usize::from(u16::from_le_bytes([payload[pos], payload[pos + 1]]));
        pos += 2;
        if offset == 0 || offset > out.len() {
            return Err(ReplayError::Format(format!(
                "lz4 match offset {offset} outside {} decoded bytes",
                out.len()
            )));
        }

        let mut match_len = usize::from(token & 0x0f);
        if match_len == 15 {
            loop {
                let byte = *payload.get(pos).ok_or(ReplayError::Truncated {
                    what: "lz4 match length",
                    needed: pos + 1,
                    remaining: payload.len(),
                })?;
                pos += 1;
                match_len = match_len
                    .checked_add(usize::from(byte))
                    .ok_or_else(|| ReplayError::Format("lz4 match length overflows".into()))?;
            }
        }
        match_len += 4;
        if out.len() + match_len > limit {
            return Err(ReplayError::Bounds {
                what: "lz4 output",
                len: out.len() + match_len,
                max: limit,
            });
        }
        let start = out.len() - offset;
        for index in 0..match_len {
            let byte = out[start + index];
            out.push(byte);
        }
    }

    if let Some(expected) = expected {
        if out.len() != expected {
            return Err(ReplayError::Compression {
                algorithm: "lz4",
                message: format!("decoded {} bytes, record declares {expected}", out.len()),
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_round_trip_through_json() {
        for tag in ["zlib", "zstd", "lz4", "dynamic"] {
            let parsed = Compression::from_tag(tag);
            assert_eq!(parsed.tag(), tag);
            let json = serde_json::to_string(&parsed).unwrap();
            assert_eq!(json, format!("\"{tag}\""));
            let back: Compression = serde_json::from_str(&json).unwrap();
            assert_eq!(back, parsed);
        }
        let unknown = Compression::from_tag("brotli");
        assert_eq!(unknown, Compression::Unknown("brotli".into()));
        assert_eq!(
            serde_json::to_string(&unknown).unwrap(),
            "\"brotli\"".to_string()
        );
        assert!(!unknown.available());
    }

    #[test]
    fn raw_len_and_dynamic_resolution() {
        assert!(!Compression::Zlib.stores_raw_len());
        assert!(Compression::Zstd.stores_raw_len());
        assert!(Compression::Lz4.stores_raw_len());
        assert!(Compression::Dynamic.stores_raw_len());
        assert_eq!(
            Compression::Dynamic.resolve(DYNAMIC_ZSTD_THRESHOLD - 1),
            Compression::Lz4
        );
        assert_eq!(
            Compression::Dynamic.resolve(DYNAMIC_ZSTD_THRESHOLD),
            Compression::Zstd
        );
    }

    #[test]
    fn zlib_round_trips_and_is_bounded() {
        let limits = Limits::default();
        let raw = b"the bench has done this before".repeat(64);
        let packed = compress(&Compression::Zlib, &raw, 1).unwrap();
        assert!(packed.len() < raw.len());
        assert!(looks_like_zlib(&packed));
        let back = decompress(&Compression::Zlib, &packed, None, &limits).unwrap();
        assert_eq!(back, raw);

        // A declared raw length that disagrees with the stream fails closed:
        // the record promises 7 bytes, the stream inflates to more.
        let err = decompress(&Compression::Zlib, &packed, Some(7), &limits).unwrap_err();
        assert!(matches!(
            err,
            ReplayError::Bounds { .. } | ReplayError::Compression { .. }
        ));

        // A cap smaller than the payload refuses before inflating.
        let tight = Limits {
            max_inflated_record: 16,
            ..Limits::default()
        };
        assert!(matches!(
            decompress(&Compression::Zlib, &packed, None, &tight),
            Err(ReplayError::Bounds { .. })
        ));
    }

    #[test]
    fn zlib_less_payloads_are_taken_raw() {
        let limits = Limits::default();
        let raw = b"not compressed at all";
        let back = decompress(&Compression::Zlib, raw, None, &limits).unwrap();
        assert_eq!(back, raw);
    }

    #[test]
    fn missing_features_report_clearly() {
        let limits = Limits::default();
        let err = decompress(&Compression::Zstd, &[0u8; 4], Some(4), &limits).unwrap_err();
        match err {
            ReplayError::CompressionUnavailable { algorithm, hint } => {
                assert_eq!(algorithm, "zstd");
                assert!(hint.contains("zstd"), "hint was {hint}");
            }
            other => panic!("expected CompressionUnavailable, got {other:?}"),
        }

        let err = decompress(&Compression::Lz4, &[0u8; 4], Some(4), &limits).unwrap_err();
        match err {
            ReplayError::CompressionUnavailable { algorithm, .. } => assert_eq!(algorithm, "lz4"),
            other => panic!("expected CompressionUnavailable, got {other:?}"),
        }
    }

    #[cfg(feature = "lz4")]
    #[test]
    fn lz4_block_decodes_literals_and_matches() {
        // Sequence 1: token 0x51 = 5 literals, match length 1+4 = 5 at offset 5.
        // Sequence 2 (final): token 0x00 = no literals, end of block.
        let mut block = vec![0x51];
        block.extend_from_slice(b"abcde");
        block.extend_from_slice(&[5, 0]);
        block.push(0x00);
        let out = lz4_block_decompress(&block, Some(10), 1024).unwrap();
        assert_eq!(out, b"abcdeabcde");
    }
}
