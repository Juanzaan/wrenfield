//! Minimal in-memory ZIP reader and writer.
//!
//! `ojbs-decomp::zip` already reads jars, but it is seek-based over a `File`,
//! read-only, and lives in a crate this one does not own. A replay is small
//! enough to hold in memory, and tests build archives in memory, so this module
//! reads from a byte slice and writes one back. Stored and deflated members
//! only; zip64 is refused rather than half-supported.

use std::io::Read;
use std::path::Path;

use crate::error::{ReplayError, Result};
use crate::limits::Limits;

const LOCAL_SIG: u32 = 0x0403_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const EOCD_SIG: u32 = 0x0605_4b50;
const EOCD_LEN: usize = 22;
const MAX_COMMENT: usize = 0xffff;
const ZIP64_MARKER32: u32 = 0xffff_ffff;
const ZIP64_MARKER16: u16 = 0xffff;

/// Fixed DOS timestamp (2020-01-01 00:00:00) so a written archive is byte-stable.
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = 0x2821;

/// One central-directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub crc32: u32,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub local_offset: u64,
}

impl ZipEntry {
    /// 0 = stored, 8 = deflate.
    pub fn method_name(&self) -> &'static str {
        match self.method {
            0 => "stored",
            8 => "deflate",
            _ => "other",
        }
    }
}

/// A whole archive held in memory.
#[derive(Debug, Clone)]
pub struct ZipArchive {
    data: Vec<u8>,
    entries: Vec<ZipEntry>,
}

impl ZipArchive {
    /// Read a `.mcpr` / `.rewind` from disk.
    pub fn open(path: impl AsRef<Path>, limits: &Limits) -> Result<Self> {
        let path = path.as_ref();
        let meta = std::fs::metadata(path)?;
        limits.check(
            "archive",
            usize::try_from(meta.len()).unwrap_or(usize::MAX),
            limits.max_archive_bytes,
        )?;
        Self::from_bytes(std::fs::read(path)?, limits)
    }

    pub fn from_bytes(data: Vec<u8>, limits: &Limits) -> Result<Self> {
        limits.check("archive", data.len(), limits.max_archive_bytes)?;
        let eocd = find_eocd(&data)?;
        let disk_entries = le_u16(&data, eocd + 10)?;
        let total_entries = le_u16(&data, eocd + 8)?;
        let cd_size = le_u32(&data, eocd + 12)?;
        let cd_offset = le_u32(&data, eocd + 16)?;

        if disk_entries != total_entries {
            return Err(ReplayError::Zip(format!(
                "multi-disk archive ({disk_entries} of {total_entries} entries on disk 0)"
            )));
        }
        if cd_offset == ZIP64_MARKER32 || cd_size == ZIP64_MARKER32 || total_entries == ZIP64_MARKER16
        {
            return Err(ReplayError::Zip(
                "zip64 archives are not supported".into(),
            ));
        }
        let count = usize::from(total_entries);
        limits.check("zip entries", count, limits.max_entries)?;

        let cd_start = cd_offset as usize;
        let cd_end = cd_start
            .checked_add(cd_size as usize)
            .ok_or_else(|| ReplayError::Zip("central directory size overflows".into()))?;
        if cd_end > data.len() {
            return Err(ReplayError::Truncated {
                what: "central directory",
                needed: cd_end,
                remaining: data.len(),
            });
        }

        let mut entries = Vec::with_capacity(count);
        let mut cursor = cd_start;
        for index in 0..count {
            if le_u32(&data, cursor)? != CENTRAL_SIG {
                return Err(ReplayError::Zip(format!(
                    "entry {index}: bad central directory signature at {cursor}"
                )));
            }
            let method = le_u16(&data, cursor + 10)?;
            let crc32 = le_u32(&data, cursor + 16)?;
            let compressed_size = u64::from(le_u32(&data, cursor + 20)?);
            let uncompressed_size = u64::from(le_u32(&data, cursor + 24)?);
            let name_len = usize::from(le_u16(&data, cursor + 28)?);
            let extra_len = usize::from(le_u16(&data, cursor + 30)?);
            let comment_len = usize::from(le_u16(&data, cursor + 32)?);
            let local_offset = u64::from(le_u32(&data, cursor + 42)?);

            let name_start = cursor + 46;
            let name_end = name_start + name_len;
            if name_end > data.len() {
                return Err(ReplayError::Truncated {
                    what: "zip entry name",
                    needed: name_end,
                    remaining: data.len(),
                });
            }
            let name = String::from_utf8_lossy(&data[name_start..name_end]).into_owned();
            entries.push(ZipEntry {
                name,
                method,
                crc32,
                compressed_size,
                uncompressed_size,
                local_offset,
            });

            cursor = name_end + extra_len + comment_len;
            if cursor > cd_end {
                return Err(ReplayError::Zip(format!(
                    "entry {index}: fields run past the central directory"
                )));
            }
        }

        Ok(Self { data, entries })
    }

    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    pub fn find(&self, name: &str) -> Option<&ZipEntry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Extract a member, verifying size and CRC.
    pub fn read(&self, name: &str, limits: &Limits) -> Result<Vec<u8>> {
        let entry = self
            .find(name)
            .ok_or_else(|| ReplayError::Zip(format!("no member named {name}")))?;
        self.read_entry(entry, limits)
    }

    /// Extract a member if present.
    pub fn read_opt(&self, name: &str, limits: &Limits) -> Result<Option<Vec<u8>>> {
        match self.find(name) {
            Some(entry) => {
                let entry = entry.clone();
                self.read_entry(&entry, limits).map(Some)
            }
            None => Ok(None),
        }
    }

    fn read_entry(&self, entry: &ZipEntry, limits: &Limits) -> Result<Vec<u8>> {
        let offset = usize::try_from(entry.local_offset)
            .map_err(|_| ReplayError::Zip(format!("{}: local offset out of range", entry.name)))?;
        if le_u32(&self.data, offset)? != LOCAL_SIG {
            return Err(ReplayError::Zip(format!(
                "{}: bad local header at {offset}",
                entry.name
            )));
        }
        let name_len = usize::from(le_u16(&self.data, offset + 26)?);
        let extra_len = usize::from(le_u16(&self.data, offset + 28)?);
        let start = offset + 30 + name_len + extra_len;
        let compressed = usize::try_from(entry.compressed_size).map_err(|_| {
            ReplayError::Zip(format!("{}: compressed size out of range", entry.name))
        })?;
        let end = start
            .checked_add(compressed)
            .ok_or_else(|| ReplayError::Zip(format!("{}: member size overflows", entry.name)))?;
        if end > self.data.len() {
            return Err(ReplayError::Truncated {
                what: "zip member",
                needed: end,
                remaining: self.data.len(),
            });
        }
        let expected = usize::try_from(entry.uncompressed_size).map_err(|_| {
            ReplayError::Zip(format!("{}: uncompressed size out of range", entry.name))
        })?;
        limits.check("zip member", expected, limits.max_packet_stream_bytes.max(limits.max_metadata_bytes))?;

        let slice = &self.data[start..end];
        let out = match entry.method {
            0 => {
                if compressed != expected {
                    return Err(ReplayError::Zip(format!(
                        "{}: stored member declares {expected} bytes but carries {compressed}",
                        entry.name
                    )));
                }
                slice.to_vec()
            }
            8 => {
                let mut out = Vec::with_capacity(expected.min(1 << 20));
                // One byte past the declared size is what turns an
                // under-declared member into an error instead of an unbounded
                // inflate.
                let mut decoder = flate2::read::DeflateDecoder::new(slice).take(expected as u64 + 1);
                decoder.read_to_end(&mut out).map_err(|e| {
                    ReplayError::Zip(format!("{}: inflate failed: {e}", entry.name))
                })?;
                if out.len() != expected {
                    return Err(ReplayError::Zip(format!(
                        "{}: inflated to {} bytes, header says {expected}",
                        entry.name,
                        out.len()
                    )));
                }
                out
            }
            other => {
                return Err(ReplayError::Zip(format!(
                    "{}: compression method {other} is not supported",
                    entry.name
                )))
            }
        };

        let crc = crc32fast::hash(&out);
        if crc != entry.crc32 {
            return Err(ReplayError::Zip(format!(
                "{}: crc32 mismatch (header {:08x}, data {:08x})",
                entry.name, entry.crc32, crc
            )));
        }
        Ok(out)
    }
}

/// Builds an archive in memory.
#[derive(Debug, Default)]
pub struct ZipWriter {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl ZipWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.out.len()
    }

    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }

    /// Add a member stored verbatim.
    pub fn add_stored(&mut self, name: &str, data: &[u8]) -> Result<()> {
        self.add(name, data, 0)
    }

    /// Add a member deflated at `level` (1 = fastest, 9 = smallest).
    pub fn add_deflated(&mut self, name: &str, data: &[u8], level: u32) -> Result<()> {
        self.add(name, data, level)
    }

    /// Add a member, keeping whichever of stored/deflated is smaller. Matches
    /// what ReplayMod's zip writer ends up doing for tiny JSON sidecars.
    pub fn add_best(&mut self, name: &str, data: &[u8]) -> Result<()> {
        let deflated = deflate(data, 6)?;
        if deflated.len() < data.len() {
            self.add_prepared(name, data, &deflated, 8)
        } else {
            self.add_prepared(name, data, data, 0)
        }
    }

    fn add(&mut self, name: &str, data: &[u8], level: u32) -> Result<()> {
        if level == 0 {
            let owned = data.to_vec();
            self.add_prepared(name, data, &owned, 0)
        } else {
            let deflated = deflate(data, level)?;
            self.add_prepared(name, data, &deflated, 8)
        }
    }

    fn add_prepared(
        &mut self,
        name: &str,
        raw: &[u8],
        stored: &[u8],
        method: u16,
    ) -> Result<()> {
        if self.count == u16::MAX {
            return Err(ReplayError::Zip(
                "more than 65535 members; refusing to write a zip64 archive".into(),
            ));
        }
        let crc = crc32fast::hash(raw);
        let local_offset = u32::try_from(self.out.len())
            .map_err(|_| ReplayError::Zip("archive exceeds 4 GiB; zip64 is not written".into()))?;
        let name_bytes = name.as_bytes();
        let name_len = u16::try_from(name_bytes.len())
            .map_err(|_| ReplayError::Zip(format!("member name too long: {name}")))?;
        let compressed_size = u32::try_from(stored.len())
            .map_err(|_| ReplayError::Zip(format!("{name}: member exceeds 4 GiB")))?;
        let uncompressed_size = u32::try_from(raw.len())
            .map_err(|_| ReplayError::Zip(format!("{name}: member exceeds 4 GiB")))?;

        push_u32(&mut self.out, LOCAL_SIG);
        push_u16(&mut self.out, 20); // version needed: 2.0 (deflate)
        push_u16(&mut self.out, 0); // flags
        push_u16(&mut self.out, method);
        push_u16(&mut self.out, DOS_TIME);
        push_u16(&mut self.out, DOS_DATE);
        push_u32(&mut self.out, crc);
        push_u32(&mut self.out, compressed_size);
        push_u32(&mut self.out, uncompressed_size);
        push_u16(&mut self.out, name_len);
        push_u16(&mut self.out, 0); // extra len
        self.out.extend_from_slice(name_bytes);
        self.out.extend_from_slice(stored);

        push_u32(&mut self.central, CENTRAL_SIG);
        push_u16(&mut self.central, 20); // version made by
        push_u16(&mut self.central, 20); // version needed
        push_u16(&mut self.central, 0); // flags
        push_u16(&mut self.central, method);
        push_u16(&mut self.central, DOS_TIME);
        push_u16(&mut self.central, DOS_DATE);
        push_u32(&mut self.central, crc);
        push_u32(&mut self.central, compressed_size);
        push_u32(&mut self.central, uncompressed_size);
        push_u16(&mut self.central, name_len);
        push_u16(&mut self.central, 0); // extra len
        push_u16(&mut self.central, 0); // comment len
        push_u16(&mut self.central, 0); // disk number
        push_u16(&mut self.central, 0); // internal attrs
        push_u32(&mut self.central, 0); // external attrs
        push_u32(&mut self.central, local_offset);
        self.central.extend_from_slice(name_bytes);

        self.count += 1;
        Ok(())
    }

    /// Close the archive and return its bytes.
    pub fn finish(mut self) -> Vec<u8> {
        let cd_offset = self.out.len() as u32;
        let cd_size = self.central.len() as u32;
        let mut out = std::mem::take(&mut self.out);
        out.extend_from_slice(&self.central);
        push_u32(&mut out, EOCD_SIG);
        push_u16(&mut out, 0); // disk
        push_u16(&mut out, 0); // cd disk
        push_u16(&mut out, self.count);
        push_u16(&mut out, self.count);
        push_u32(&mut out, cd_size);
        push_u32(&mut out, cd_offset);
        push_u16(&mut out, 0); // comment len
        out
    }
}

fn deflate(data: &[u8], level: u32) -> Result<Vec<u8>> {
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    let mut encoder = DeflateEncoder::new(Vec::new(), flate2::Compression::new(level));
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

fn find_eocd(data: &[u8]) -> Result<usize> {
    if data.len() < EOCD_LEN {
        return Err(ReplayError::Truncated {
            what: "zip end-of-central-directory",
            needed: EOCD_LEN,
            remaining: data.len(),
        });
    }
    let first = data.len() - EOCD_LEN;
    let last = first.saturating_sub(MAX_COMMENT);
    let mut offset = first;
    loop {
        if le_u32(data, offset)? == EOCD_SIG {
            let comment = usize::from(le_u16(data, offset + 20)?);
            if offset + EOCD_LEN + comment == data.len() {
                return Ok(offset);
            }
        }
        if offset == last {
            break;
        }
        offset -= 1;
    }
    Err(ReplayError::Zip(
        "no end-of-central-directory record; not a zip archive".into(),
    ))
}

fn le_u16(data: &[u8], offset: usize) -> Result<u16> {
    let end = offset + 2;
    if end > data.len() {
        return Err(ReplayError::Truncated {
            what: "zip header",
            needed: end,
            remaining: data.len(),
        });
    }
    Ok(u16::from_le_bytes([data[offset], data[offset + 1]]))
}

fn le_u32(data: &[u8], offset: usize) -> Result<u32> {
    let end = offset + 4;
    if end > data.len() {
        return Err(ReplayError::Truncated {
            what: "zip header",
            needed: end,
            remaining: data.len(),
        });
    }
    Ok(u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> Limits {
        Limits::default()
    }

    #[test]
    fn round_trips_stored_and_deflated_members() {
        let mut writer = ZipWriter::new();
        writer.add_stored("a.txt", b"stored").unwrap();
        writer.add_deflated("b.txt", &vec![b'x'; 4096], 1).unwrap();
        writer.add_best("c.txt", b"best").unwrap();
        let bytes = writer.finish();

        let archive = ZipArchive::from_bytes(bytes, &limits()).unwrap();
        assert_eq!(archive.names(), vec!["a.txt", "b.txt", "c.txt"]);
        assert_eq!(archive.read("a.txt", &limits()).unwrap(), b"stored");
        assert_eq!(archive.read("b.txt", &limits()).unwrap(), vec![b'x'; 4096]);
        assert_eq!(archive.read("c.txt", &limits()).unwrap(), b"best");
        assert!(archive.read_opt("missing", &limits()).unwrap().is_none());
        assert_eq!(archive.find("b.txt").unwrap().method_name(), "deflate");
        assert_eq!(archive.find("a.txt").unwrap().method_name(), "stored");
    }

    #[test]
    fn reads_a_hand_built_archive() {
        // One stored member, assembled byte by byte: the reader must not depend
        // on our own writer's layout.
        let name = b"x";
        let payload = b"hi";
        let crc = crc32fast::hash(payload);
        let mut bytes = Vec::new();
        push_u32(&mut bytes, LOCAL_SIG);
        push_u16(&mut bytes, 20);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0x2821);
        push_u32(&mut bytes, crc);
        push_u32(&mut bytes, payload.len() as u32);
        push_u32(&mut bytes, payload.len() as u32);
        push_u16(&mut bytes, name.len() as u16);
        push_u16(&mut bytes, 0);
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(payload);
        let cd_offset = bytes.len() as u32;

        push_u32(&mut bytes, CENTRAL_SIG);
        push_u16(&mut bytes, 20);
        push_u16(&mut bytes, 20);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0x2821);
        push_u32(&mut bytes, crc);
        push_u32(&mut bytes, payload.len() as u32);
        push_u32(&mut bytes, payload.len() as u32);
        push_u16(&mut bytes, name.len() as u16);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        bytes.extend_from_slice(name);
        let cd_size = bytes.len() as u32 - cd_offset;

        push_u32(&mut bytes, EOCD_SIG);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 1);
        push_u16(&mut bytes, 1);
        push_u32(&mut bytes, cd_size);
        push_u32(&mut bytes, cd_offset);
        push_u16(&mut bytes, 0);

        let archive = ZipArchive::from_bytes(bytes, &limits()).unwrap();
        assert_eq!(archive.read("x", &limits()).unwrap(), b"hi");
    }

    #[test]
    fn rejects_crc_mismatch_and_truncation() {
        let mut writer = ZipWriter::new();
        writer.add_stored("a", b"payload").unwrap();
        let mut bytes = writer.finish();
        // Corrupt one payload byte; the CRC check must catch it.
        let index = bytes.windows(7).position(|w| w == b"payload").unwrap();
        bytes[index] ^= 0xff;
        let archive = ZipArchive::from_bytes(bytes, &limits()).unwrap();
        assert!(matches!(
            archive.read("a", &limits()),
            Err(ReplayError::Zip(m)) if m.contains("crc32")
        ));
    }

    #[test]
    fn fails_closed_on_bad_input() {
        assert!(matches!(
            ZipArchive::from_bytes(vec![0u8; 8], &limits()),
            Err(ReplayError::Truncated { .. })
        ));
        assert!(matches!(
            ZipArchive::from_bytes(vec![0u8; 512], &limits()),
            Err(ReplayError::Zip(_))
        ));

        // EOCD pointing at a directory past the end of the file.
        let mut bytes = Vec::new();
        push_u32(&mut bytes, EOCD_SIG);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 4);
        push_u16(&mut bytes, 4);
        push_u32(&mut bytes, 4096);
        push_u32(&mut bytes, 1 << 20);
        push_u16(&mut bytes, 0);
        assert!(matches!(
            ZipArchive::from_bytes(bytes, &limits()),
            Err(ReplayError::Truncated { .. })
        ));
    }

    #[test]
    fn refuses_zip64_and_member_caps() {
        let mut bytes = Vec::new();
        push_u32(&mut bytes, EOCD_SIG);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 1);
        push_u16(&mut bytes, 1);
        push_u32(&mut bytes, ZIP64_MARKER32);
        push_u32(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        assert!(matches!(
            ZipArchive::from_bytes(bytes, &limits()),
            Err(ReplayError::Zip(m)) if m.contains("zip64")
        ));

        let mut writer = ZipWriter::new();
        writer.add_stored("big", &vec![0u8; 128]).unwrap();
        let bytes = writer.finish();
        let tight = Limits {
            max_entries: 0,
            ..Limits::default()
        };
        assert!(matches!(
            ZipArchive::from_bytes(bytes, &tight),
            Err(ReplayError::Bounds { .. })
        ));
    }
}
