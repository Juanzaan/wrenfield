//! Buffer hashing and chunk compression.
//!
//! Hash is FNV-1a 64 over the raw bytes. Deflate uses zlib's raw deflate stream
//! (`Deflater` on the Java side, `flate2`/miniz_oxide here), level-configurable,
//! with the compressor reused across calls exactly like a `Deflater` instance.

use std::io::Write;

pub fn fnv1a64(data: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in data {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Reusable raw-deflate compressor.
pub struct Deflater {
    inner: flate2::Compress,
}

impl Deflater {
    pub fn new(level: u32) -> Self {
        Deflater {
            // `true` = zlib header/trailer, matching Java's `Deflater` default.
            inner: flate2::Compress::new(flate2::Compression::new(level), true),
        }
    }

    /// Compress `data` into `out`, returning the compressed length (0 when
    /// `out` is too small or the stream did not finish).
    pub fn deflate(&mut self, data: &[u8], out: &mut [u8]) -> usize {
        self.inner.reset();
        match self
            .inner
            .compress(data, out, flate2::FlushCompress::Finish)
        {
            Ok(flate2::Status::StreamEnd) => self.inner.total_out() as usize,
            _ => 0,
        }
    }

    /// Convenience for tests: stream through a `Vec` writer.
    pub fn deflate_to_vec(level: u32, data: &[u8]) -> Vec<u8> {
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
        enc.write_all(data).expect("in-memory write cannot fail");
        enc.finish().expect("in-memory finish cannot fail")
    }
}

/// Compressible chunk-like payload: runs of a repeated block id with noise,
/// the shape of flattened section arrays before the NBT/region write.
pub fn chunk_payload(len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut rng = crate::rng::Rng::new(0x5eed_1234);
    while out.len() < len {
        let run = 1 + rng.next_below(24) as usize;
        let value = (rng.next_u32() & 0x0f) as u8;
        for _ in 0..run.min(len - out.len()) {
            out.push(value);
        }
        if rng.next_below(8) == 0 {
            out.push((rng.next_u32() & 0xff) as u8);
        }
    }
    out.truncate(len);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_matches_reference_value() {
        // FNV-1a 64 of "a" is well known.
        assert_eq!(fnv1a64(b"a"), 0xaf63dc4c8601ec8c);
        assert_eq!(fnv1a64(b""), 0xcbf29ce484222325);
    }

    #[test]
    fn deflate_roundtrips() {
        use std::io::Read;
        let data = chunk_payload(4096);
        let packed = Deflater::deflate_to_vec(6, &data);
        assert!(packed.len() < data.len());
        let mut dec = flate2::read::ZlibDecoder::new(&packed[..]);
        let mut back = Vec::new();
        dec.read_to_end(&mut back).unwrap();
        assert_eq!(back, data);
    }

    #[test]
    fn reusable_deflater_matches_writer() {
        let data = chunk_payload(8192);
        let reference = Deflater::deflate_to_vec(6, &data);
        let mut deflater = Deflater::new(6);
        let mut out = vec![0u8; reference.len() + 64];
        assert_eq!(deflater.deflate(&data, &mut out), reference.len());
        assert_eq!(&out[..reference.len()], &reference[..]);
        // Same instance, second call: reset must make it independent.
        assert_eq!(deflater.deflate(&data, &mut out), reference.len());
    }
}
