//! Minimal, seek-based ZIP/JAR reader.
//!
//! Only what the decompiler needs: central directory walk, per-entry local header,
//! stored and deflated members. Zip64 end-of-central-directory records are honoured
//! for archives whose directory offset needs them. CRC-32 is verified on extraction —
//! a corrupt member returns an error instead of feeding the parser garbage.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};

use crate::{Error, Result};

const EOCD_SIG: u32 = 0x0605_4b50;
const EOCD64_LOCATOR_SIG: u32 = 0x0706_4b50;
const EOCD64_SIG: u32 = 0x0606_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const LOCAL_SIG: u32 = 0x0403_4b50;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub method: u16,
    pub crc32: u32,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub local_offset: u64,
}

impl Entry {
    pub fn is_class(&self) -> bool {
        self.name.ends_with(".class")
    }

    /// `com/example/Foo.class` -> `com.example.Foo`.
    pub fn class_name(&self) -> Option<String> {
        if !self.is_class() {
            return None;
        }
        let stem = self.name.trim_end_matches(".class").replace('/', ".");
        if stem == "module-info" || stem.ends_with(".module-info") {
            return None;
        }
        Some(stem)
    }
}

pub struct ZipArchive {
    file: BufReader<File>,
    entries: Vec<Entry>,
}

impl ZipArchive {
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = File::open(path)?;
        let mut file = BufReader::with_capacity(1 << 20, file);
        let entries = read_directory(&mut file)?;
        Ok(Self { file, entries })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// Extracts a member by name and verifies its CRC.
    pub fn read_named(&mut self, name: &str) -> Result<Vec<u8>> {
        let index = self
            .find(name)
            .ok_or_else(|| Error::Zip(format!("no member named {name}")))?;
        self.read_index(index)
    }

    /// Extracts a member by index and verifies its CRC.
    pub fn read_index(&mut self, index: usize) -> Result<Vec<u8>> {
        let entry = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| Error::Zip(format!("member index {index} out of range")))?;

        self.file.seek(SeekFrom::Start(entry.local_offset))?;
        let mut local = [0u8; 30];
        self.file.read_exact(&mut local)?;
        if u32::from_le_bytes(local[0..4].try_into().unwrap()) != LOCAL_SIG {
            return Err(Error::Zip(format!("{}: bad local header", entry.name)));
        }
        let name_len = u16::from_le_bytes(local[26..28].try_into().unwrap()) as u64;
        let extra_len = u16::from_le_bytes(local[28..30].try_into().unwrap()) as u64;
        self.file
            .seek(SeekFrom::Start(entry.local_offset + 30 + name_len + extra_len))?;

        let limit = entry.compressed_size;
        let mut data = Vec::with_capacity(entry.uncompressed_size.min(64 << 20) as usize);
        match entry.method {
            0 => {
                let mut take = (&mut self.file).take(limit);
                take.read_to_end(&mut data)?;
            }
            8 => {
                let mut decoder = flate2::read::DeflateDecoder::new((&mut self.file).take(limit));
                decoder.read_to_end(&mut data).map_err(|e| {
                    Error::Zip(format!("{}: inflate failed: {e}", entry.name))
                })?;
            }
            other => {
                return Err(Error::Zip(format!(
                    "{}: unsupported compression method {other}",
                    entry.name
                )))
            }
        }

        if entry.uncompressed_size != 0 && data.len() as u64 != entry.uncompressed_size {
            return Err(Error::Zip(format!(
                "{}: size mismatch ({} != {})",
                entry.name,
                data.len(),
                entry.uncompressed_size
            )));
        }
        let crc = crc32fast::hash(&data);
        if crc != entry.crc32 {
            return Err(Error::Zip(format!(
                "{}: crc mismatch ({crc:08x} != {:08x})",
                entry.name, entry.crc32
            )));
        }
        Ok(data)
    }
}

fn read_directory(file: &mut BufReader<File>) -> Result<Vec<Entry>> {
    let size = file.seek(SeekFrom::End(0))?;
    if size < 22 {
        return Err(Error::Zip("file is too small to be a zip".into()));
    }
    let tail_len = size.min(66_000) as usize;
    file.seek(SeekFrom::Start(size - tail_len as u64))?;
    let mut tail = vec![0u8; tail_len];
    file.read_exact(&mut tail)?;

    let eocd_pos = (0..tail.len().saturating_sub(3))
        .rev()
        .find(|&i| u32::from_le_bytes(tail[i..i + 4].try_into().unwrap()) == EOCD_SIG)
        .ok_or_else(|| Error::Zip("end-of-central-directory record not found".into()))?;

    let mut count = u16::from_le_bytes(tail[eocd_pos + 10..eocd_pos + 12].try_into().unwrap()) as u64;
    let mut dir_offset =
        u32::from_le_bytes(tail[eocd_pos + 16..eocd_pos + 20].try_into().unwrap()) as u64;

    // Zip64: the 32-bit fields saturate at 0xFFFF/0xFFFFFFFF and a locator follows.
    if dir_offset == 0xFFFF_FFFF || count == 0xFFFF {
        if let Some((cd_entries, cd_offset)) = read_zip64(file, size, eocd_pos, &tail)? {
            count = cd_entries;
            dir_offset = cd_offset;
        }
    }

    file.seek(SeekFrom::Start(dir_offset))?;
    let mut header = [0u8; 46];
    let mut entries = Vec::with_capacity(count as usize);
    for index in 0..count {
        file.read_exact(&mut header).map_err(|e| {
            Error::Zip(format!("central directory truncated at entry {index}: {e}"))
        })?;
        if u32::from_le_bytes(header[0..4].try_into().unwrap()) != CENTRAL_SIG {
            return Err(Error::Zip(format!(
                "bad central directory signature at entry {index}"
            )));
        }
        let method = u16::from_le_bytes(header[10..12].try_into().unwrap());
        let crc32 = u32::from_le_bytes(header[16..20].try_into().unwrap());
        let compressed_size = u32::from_le_bytes(header[20..24].try_into().unwrap()) as u64;
        let uncompressed_size = u32::from_le_bytes(header[24..28].try_into().unwrap()) as u64;
        let name_len = u16::from_le_bytes(header[28..30].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(header[30..32].try_into().unwrap()) as usize;
        let comment_len = u16::from_le_bytes(header[32..34].try_into().unwrap()) as usize;
        let local_offset = u32::from_le_bytes(header[42..46].try_into().unwrap()) as u64;

        let mut name = vec![0u8; name_len];
        file.read_exact(&mut name)?;
        let mut extra = vec![0u8; extra_len];
        if extra_len > 0 {
            file.read_exact(&mut extra)?;
        }
        if comment_len > 0 {
            file.seek(SeekFrom::Current(comment_len as i64))?;
        }
        let name = String::from_utf8_lossy(&name).into_owned();

        // The zip64 extended-information extra field may override any saturated field.
        let (compressed_size, uncompressed_size, local_offset) =
            apply_zip64_extra(&extra, compressed_size, uncompressed_size, local_offset);

        entries.push(Entry {
            name,
            method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_offset,
        });
    }
    Ok(entries)
}

fn read_zip64(
    file: &mut BufReader<File>,
    size: u64,
    eocd_pos: usize,
    tail: &[u8],
) -> Result<Option<(u64, u64)>> {
    // The locator sits 20 bytes before the classic EOCD record.
    let Some(locator_in_tail) = eocd_pos.checked_sub(20) else {
        return Ok(None);
    };
    if u32::from_le_bytes(tail[locator_in_tail..locator_in_tail + 4].try_into().unwrap())
        != EOCD64_LOCATOR_SIG
    {
        return Ok(None);
    }
    let eocd64_offset =
        u64::from_le_bytes(tail[locator_in_tail + 8..locator_in_tail + 16].try_into().unwrap());
    if eocd64_offset >= size {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(eocd64_offset))?;
    let mut record = [0u8; 56];
    file.read_exact(&mut record)?;
    if u32::from_le_bytes(record[0..4].try_into().unwrap()) != EOCD64_SIG {
        return Ok(None);
    }
    let count = u64::from_le_bytes(record[32..40].try_into().unwrap());
    let offset = u64::from_le_bytes(record[48..56].try_into().unwrap());
    Ok(Some((count, offset)))
}

fn apply_zip64_extra(
    extra: &[u8],
    compressed: u64,
    uncompressed: u64,
    local_offset: u64,
) -> (u64, u64, u64) {
    let mut cursor = 0usize;
    while cursor + 4 <= extra.len() {
        let id = u16::from_le_bytes(extra[cursor..cursor + 2].try_into().unwrap());
        let size = u16::from_le_bytes(extra[cursor + 2..cursor + 4].try_into().unwrap()) as usize;
        let body = &extra[cursor + 4..(cursor + 4 + size).min(extra.len())];
        if id == 0x0001 {
            let mut at = 0usize;
            let mut next = |current: u64| -> u64 {
                if current == 0xFFFF_FFFF || current == 0xFFFF {
                    if at + 8 <= body.len() {
                        let v = u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                        at += 8;
                        return v;
                    }
                }
                current
            };
            let uncompressed = next(uncompressed);
            let compressed = next(compressed);
            let local_offset = next(local_offset);
            return (compressed, uncompressed, local_offset);
        }
        cursor += 4 + size;
    }
    (compressed, uncompressed, local_offset)
}

/// Convenience: open a file and stream every `.class` member to `visit`.
pub fn for_each_class<F>(path: impl AsRef<std::path::Path>, mut visit: F) -> Result<usize>
where
    F: FnMut(&Entry, Vec<u8>) -> Result<()>,
{
    let mut archive = ZipArchive::open(path)?;
    let mut seen = 0usize;
    let entries: Vec<Entry> = archive.entries().to_vec();
    for (index, entry) in entries.iter().enumerate() {
        if !entry.is_class() {
            continue;
        }
        let data = archive.read_index(index)?;
        visit(entry, data)?;
        seen += 1;
    }
    Ok(seen)
}

/// Kept for callers that want the error type without importing `io` themselves.
pub fn io_error(e: io::Error) -> Error {
    Error::Io(e)
}
