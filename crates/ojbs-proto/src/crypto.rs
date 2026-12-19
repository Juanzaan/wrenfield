//! Self-contained crypto for the 1.8.9 login handshake: AES-128, AES-128/CFB8,
//! SHA-1, the Minecraft joinServer hash, and RSA-1024 PKCS#1 v1.5 encryption
//! (the fixed test keypair the mock server uses plus the client-side helpers
//! that encrypt a shared secret and verify token against a server's DER key).
//!
//! The workspace carries no AES or RSA crate offline, so AES (FIPS-197) and
//! SHA-1 (FIPS-180-4) are implemented here and checked against their published
//! vectors. RSA modular exponentiation uses Montgomery multiplication over
//! fixed-width little-endian limbs.
//!
//! The mock server's RSA keypair is fixed on purpose: deterministic tests, no
//! key generation cost, and the private exponent never leaves the test fixture.
//! It is a test key and nothing else.

use std::fmt;
use std::io::{self, Read, Write};

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    /// The RSA key bytes were not a well-formed SubjectPublicKeyInfo / RSAPublicKey.
    InvalidKey(&'static str),
    /// PKCS#1 v1.5 decryption padding was malformed.
    BadPadding,
    /// The ciphertext integer was not smaller than the modulus.
    CiphertextOutOfRange,
    /// The message does not fit the modulus under PKCS#1 v1.5 (k - 11 bytes max).
    MessageTooLong { len: usize, max: usize },
    /// The OS random source failed.
    Random(String),
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey(why) => write!(f, "invalid RSA public key: {why}"),
            Self::BadPadding => write!(f, "malformed PKCS#1 v1.5 padding"),
            Self::CiphertextOutOfRange => write!(f, "RSA ciphertext is not below the modulus"),
            Self::MessageTooLong { len, max } => {
                write!(f, "RSA message of {len} bytes exceeds the {max} byte limit")
            }
            Self::Random(why) => write!(f, "random source failed: {why}"),
        }
    }
}

impl std::error::Error for CryptoError {}

// ---------------------------------------------------------------------------
// AES-128 (FIPS-197)
// ---------------------------------------------------------------------------

const AES_SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const AES_RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

/// An expanded AES-128 key (11 round keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes128 {
    round_keys: [u8; 176],
}

impl Aes128 {
    pub fn new(key: &[u8; 16]) -> Self {
        let mut w = [0u32; 44];
        for (index, chunk) in key.chunks_exact(4).enumerate() {
            w[index] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for index in 4..44 {
            let mut temp = w[index - 1];
            if index % 4 == 0 {
                temp = temp.rotate_left(8);
                temp = u32::from_be_bytes([
                    AES_SBOX[(temp >> 24) as usize & 0xff],
                    AES_SBOX[(temp >> 16) as usize & 0xff],
                    AES_SBOX[(temp >> 8) as usize & 0xff],
                    AES_SBOX[temp as usize & 0xff],
                ]) ^ (u32::from(AES_RCON[index / 4 - 1]) << 24);
            }
            w[index] = w[index - 4] ^ temp;
        }
        let mut round_keys = [0u8; 176];
        for (index, word) in w.iter().enumerate() {
            round_keys[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        Self { round_keys }
    }

    pub fn encrypt_block(&self, block: &mut [u8; 16]) {
        let mut state = *block;
        add_round_key(&mut state, &self.round_keys[0..16]);
        for round in 1..=10 {
            for byte in state.iter_mut() {
                *byte = AES_SBOX[*byte as usize];
            }
            shift_rows(&mut state);
            if round != 10 {
                mix_columns(&mut state);
            }
            add_round_key(&mut state, &self.round_keys[round * 16..round * 16 + 16]);
        }
        *block = state;
    }
}

fn add_round_key(state: &mut [u8; 16], key: &[u8]) {
    for (byte, key_byte) in state.iter_mut().zip(key) {
        *byte ^= *key_byte;
    }
}

/// Row `r` is shifted left by `r` columns; state is column-major `r + 4*c`.
fn shift_rows(state: &mut [u8; 16]) {
    let old = *state;
    for row in 1..4 {
        for column in 0..4 {
            state[row + 4 * column] = old[row + 4 * ((column + row) % 4)];
        }
    }
}

fn xtime(value: u8) -> u8 {
    let shifted = value << 1;
    if value & 0x80 != 0 {
        shifted ^ 0x1b
    } else {
        shifted
    }
}

fn mix_columns(state: &mut [u8; 16]) {
    for column in 0..4 {
        let offset = column * 4;
        let a0 = state[offset];
        let a1 = state[offset + 1];
        let a2 = state[offset + 2];
        let a3 = state[offset + 3];
        let t = a0 ^ a1 ^ a2 ^ a3;
        state[offset] = a0 ^ t ^ xtime(a0 ^ a1);
        state[offset + 1] = a1 ^ t ^ xtime(a1 ^ a2);
        state[offset + 2] = a2 ^ t ^ xtime(a2 ^ a3);
        state[offset + 3] = a3 ^ t ^ xtime(a3 ^ a0);
    }
}

// ---------------------------------------------------------------------------
// AES-128/CFB8 stream cipher (the Minecraft 1.8 transport cipher)
// ---------------------------------------------------------------------------

/// AES-128 in CFB8 mode with a 16-byte shift register. One instance per
/// direction: the encrypt state and decrypt state are independent even though
/// they start from the same key/IV (the shared secret).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cfb8 {
    aes: Aes128,
    shift: [u8; 16],
    encrypt: bool,
}

impl Cfb8 {
    /// Encrypting direction, IV = `iv`.
    pub fn encryptor(key: &[u8; 16], iv: &[u8; 16]) -> Self {
        Self {
            aes: Aes128::new(key),
            shift: *iv,
            encrypt: true,
        }
    }

    /// Decrypting direction, IV = `iv`.
    pub fn decryptor(key: &[u8; 16], iv: &[u8; 16]) -> Self {
        Self {
            aes: Aes128::new(key),
            shift: *iv,
            encrypt: false,
        }
    }

    /// Transform `data` in place. Encryption replaces plaintext with ciphertext;
    /// decryption replaces ciphertext with plaintext. The shift register always
    /// takes the ciphertext byte, which is what keeps both directions in step.
    pub fn process(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut() {
            let mut block = self.shift;
            self.aes.encrypt_block(&mut block);
            let key_stream_byte = block[0];
            let input = *byte;
            let output = input ^ key_stream_byte;
            let ciphertext_byte = if self.encrypt { output } else { input };
            self.shift.copy_within(1..16, 0);
            self.shift[15] = ciphertext_byte;
            *byte = output;
        }
    }
}

/// A `Read` adapter that decrypts AES-128/CFB8 bytes coming off `inner`.
pub struct Cfb8Reader<R> {
    inner: R,
    cipher: Cfb8,
}

impl<R> Cfb8Reader<R> {
    pub fn new(inner: R, cipher: Cfb8) -> Self {
        Self { inner, cipher }
    }

    pub fn cipher(&self) -> &Cfb8 {
        &self.cipher
    }

    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl<R: Read> Read for Cfb8Reader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.cipher.process(&mut buf[..read]);
        Ok(read)
    }
}

/// A `Write` adapter that encrypts AES-128/CFB8 bytes before handing them to `inner`.
pub struct Cfb8Writer<W> {
    inner: W,
    cipher: Cfb8,
    scratch: Vec<u8>,
}

impl<W> Cfb8Writer<W> {
    pub fn new(inner: W, cipher: Cfb8) -> Self {
        Self {
            inner,
            cipher,
            scratch: Vec::new(),
        }
    }

    pub fn cipher(&self) -> &Cfb8 {
        &self.cipher
    }

    pub fn into_inner(self) -> W {
        self.inner
    }
}

impl<W: Write> Write for Cfb8Writer<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.scratch.clear();
        self.scratch.extend_from_slice(buf);
        self.cipher.process(&mut self.scratch);
        self.inner.write_all(&self.scratch)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

// ---------------------------------------------------------------------------
// SHA-1 (FIPS 180-4)
// ---------------------------------------------------------------------------

/// A streaming SHA-1 digest.
#[derive(Debug, Clone)]
pub struct Sha1 {
    state: [u32; 5],
    buffer: [u8; 64],
    buffered: usize,
    length_bytes: u64,
}

impl Default for Sha1 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha1 {
    pub fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0],
            buffer: [0u8; 64],
            buffered: 0,
            length_bytes: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.length_bytes = self.length_bytes.wrapping_add(data.len() as u64);
        if self.buffered > 0 {
            let take = (64 - self.buffered).min(data.len());
            self.buffer[self.buffered..self.buffered + take].copy_from_slice(&data[..take]);
            self.buffered += take;
            data = &data[take..];
            if self.buffered == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffered = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffered = data.len();
        }
    }

    pub fn finalize(mut self) -> [u8; 20] {
        let bit_length = self.length_bytes.wrapping_mul(8);
        self.buffer[self.buffered] = 0x80;
        self.buffered += 1;
        if self.buffered > 56 {
            for byte in &mut self.buffer[self.buffered..] {
                *byte = 0;
            }
            let block = self.buffer;
            self.compress(&block);
            self.buffered = 0;
        }
        for byte in &mut self.buffer[self.buffered..56] {
            *byte = 0;
        }
        self.buffer[56..64].copy_from_slice(&bit_length.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);
        let mut out = [0u8; 20];
        for (index, word) in self.state.iter().enumerate() {
            out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 80];
        for (index, chunk) in block.chunks_exact(4).enumerate() {
            w[index] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for index in 16..80 {
            w[index] = (w[index - 3] ^ w[index - 8] ^ w[index - 14] ^ w[index - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = self.state;
        for (index, word) in w.iter().enumerate() {
            let (f, k) = match index {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
    }
}

/// One-shot SHA-1.
pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(data);
    hasher.finalize()
}

/// The Minecraft joinServer hash: SHA-1 over `server_id || shared_secret ||
/// public_key_der`, rendered as a signed two's-complement hex string (the
/// format `sessionserver.mojang.com/.../hasJoined?serverId=` expects).
pub fn minecraft_server_hash(
    server_id: &str,
    shared_secret: &[u8],
    public_key_der: &[u8],
) -> String {
    let mut hasher = Sha1::new();
    hasher.update(server_id.as_bytes());
    hasher.update(shared_secret);
    hasher.update(public_key_der);
    let digest = hasher.finalize();

    let negative = digest[0] & 0x80 != 0;
    let mut magnitude = digest;
    if negative {
        let mut carry = 1u16;
        for byte in magnitude.iter_mut().rev() {
            let sum = u16::from(!*byte) + carry;
            *byte = sum as u8;
            carry = sum >> 8;
        }
    }
    let first_nonzero = magnitude.iter().position(|byte| *byte != 0);
    let mut out = String::with_capacity(41);
    if negative {
        out.push('-');
    }
    match first_nonzero {
        None => out.push('0'),
        Some(start) => {
            // Java formats this with BigInteger.toString(16), which drops the
            // leading zero nibble of the most significant byte: 0x064d... is
            // "64d...", not "064d...". The session server compares the exact
            // string, so keeping the zero would fail verification.
            out.push_str(&format!("{:x}", magnitude[start]));
            for byte in &magnitude[start + 1..] {
                out.push_str(&format!("{byte:02x}"));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Fixed RSA-1024 test keypair
// ---------------------------------------------------------------------------

/// 1024-bit test modulus, big-endian (two 512-bit primes, e = 65537).
const TEST_RSA_MODULUS: [u8; 128] = [
    0xc8, 0x4e, 0x21, 0xea, 0x9e, 0x70, 0x16, 0x23, 0x00, 0x66, 0x8e, 0x22,
    0x36, 0x66, 0x18, 0x9c, 0xf1, 0xc1, 0xd0, 0x06, 0xc4, 0x8b, 0x73, 0xbc,
    0xc7, 0x55, 0x97, 0x3c, 0x3e, 0x89, 0x94, 0x62, 0xeb, 0xdc, 0xa9, 0x57,
    0x4e, 0xa8, 0xe1, 0x80, 0xc5, 0x99, 0x74, 0x1e, 0x73, 0xa0, 0x47, 0x8c,
    0x2f, 0xa0, 0x5f, 0x00, 0xfc, 0x95, 0xd9, 0x0e, 0xb5, 0x69, 0xbb, 0x15,
    0xd1, 0x9a, 0x27, 0x3f, 0x8f, 0x34, 0xff, 0xc3, 0xf0, 0x38, 0xea, 0x2a,
    0x2e, 0x30, 0x64, 0x8f, 0xf5, 0x55, 0x9a, 0xa1, 0xa4, 0xfe, 0x07, 0x52,
    0x81, 0xd6, 0x90, 0x7d, 0xaf, 0x59, 0xbb, 0x5e, 0xeb, 0xad, 0xca, 0xeb,
    0xb9, 0x37, 0xcd, 0xca, 0x8b, 0x9b, 0xcf, 0xd5, 0x5e, 0xd7, 0x02, 0xe2,
    0xf8, 0x93, 0x61, 0xe8, 0xc9, 0x7a, 0xbf, 0xea, 0x81, 0xbf, 0x1c, 0xcc,
    0x9a, 0x60, 0xe6, 0xfb, 0x94, 0x0b, 0x7d, 0x9f,
];

/// Private exponent d = e^-1 mod lcm(p-1, q-1) for the test modulus.
const TEST_RSA_PRIVATE_EXPONENT: [u8; 128] = [
    0x5c, 0xe1, 0x45, 0xfe, 0xd9, 0xea, 0xd5, 0x88, 0xf3, 0x65, 0x9a, 0xa0,
    0xa8, 0xa2, 0xdc, 0xe4, 0xe1, 0x81, 0x62, 0x69, 0xd0, 0xf7, 0x6c, 0xfa,
    0x6b, 0x5f, 0xf7, 0xd9, 0xba, 0x91, 0xe7, 0x19, 0x9b, 0x8e, 0xdd, 0x83,
    0x1b, 0x79, 0x59, 0xdf, 0x71, 0x40, 0xff, 0xc4, 0x23, 0x0f, 0x7e, 0x3d,
    0xb5, 0xd3, 0xe2, 0x59, 0xbd, 0xc5, 0xea, 0x39, 0x54, 0xcb, 0xab, 0x31,
    0xa9, 0xd8, 0x96, 0x3b, 0xa2, 0xad, 0xb1, 0x97, 0xd8, 0x43, 0x1d, 0xb0,
    0x46, 0x70, 0xdc, 0x3f, 0x8f, 0xbc, 0xc4, 0x5f, 0x1b, 0x55, 0x4a, 0x88,
    0xb6, 0x77, 0x05, 0x0a, 0x24, 0x2f, 0xf5, 0x13, 0xae, 0x7a, 0x44, 0x9a,
    0x14, 0x4d, 0xef, 0xba, 0x7e, 0x1d, 0x93, 0x7a, 0x16, 0x82, 0x74, 0xae,
    0xc1, 0x1c, 0x96, 0xcf, 0x07, 0xfc, 0xaf, 0xaa, 0x02, 0x8c, 0x4b, 0x46,
    0x6c, 0x7d, 0x59, 0x2f, 0xc9, 0x48, 0xc2, 0x29,
];

/// Public exponent 65537, big-endian.
const RSA_E: [u8; 3] = [0x01, 0x00, 0x01];

/// A parsed RSA public key (modulus and exponent, both big-endian, no leading zeros).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsaPublicKey {
    pub modulus: Vec<u8>,
    pub exponent: Vec<u8>,
}

/// The mock server's fixed test public key as an X.509 SubjectPublicKeyInfo DER
/// blob (the exact bytes that go in `Encryption Request.public_key`).
pub fn test_public_key_der() -> Vec<u8> {
    let n = strip_leading_zeros(&TEST_RSA_MODULUS);
    let e = strip_leading_zeros(&RSA_E);
    let mut rsa_public = Vec::new();
    rsa_public.extend_from_slice(&der_tlv(0x02, n));
    rsa_public.extend_from_slice(&der_tlv(0x02, e));
    let rsa_public = der_tlv(0x30, &rsa_public);

    let mut bit_string = Vec::with_capacity(rsa_public.len() + 1);
    bit_string.push(0x00); // zero unused bits
    bit_string.extend_from_slice(&rsa_public);

    // AlgorithmIdentifier: rsaEncryption (1.2.840.113549.1.1.1) + NULL parameters.
    const RSA_ALGORITHM: [u8; 15] = [
        0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05,
        0x00,
    ];
    let mut spki = Vec::new();
    spki.extend_from_slice(&RSA_ALGORITHM);
    spki.extend_from_slice(&der_tlv(0x03, &bit_string));
    der_tlv(0x30, &spki)
}

/// Decrypt a 128-byte RSA PKCS#1 v1.5 ciphertext with the mock server's fixed
/// test private key. Returns the unpadded message or [`CryptoError::BadPadding`].
pub fn test_private_key_decrypt(ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let modulus = strip_leading_zeros(&TEST_RSA_MODULUS);
    let k = modulus.len();
    if ciphertext.len() != k {
        return Err(CryptoError::BadPadding);
    }
    if compare_be(ciphertext, &modulus) != std::cmp::Ordering::Less {
        return Err(CryptoError::CiphertextOutOfRange);
    }
    let em = modexp_be(ciphertext, &TEST_RSA_PRIVATE_EXPONENT, &modulus)?;
    pkcs1_unpad(&em)
}

/// Parse an X.509 SubjectPublicKeyInfo DER blob into its RSA modulus/exponent.
pub fn parse_public_key_der(der: &[u8]) -> Result<RsaPublicKey, CryptoError> {
    let (tag, spki_body, rest) = der_read_tlv(der).map_err(CryptoError::InvalidKey)?;
    if tag != 0x30 || !rest.is_empty() {
        return Err(CryptoError::InvalidKey("expected one outer SEQUENCE"));
    }
    let (alg_tag, _alg_body, after_alg) =
        der_read_tlv(spki_body).map_err(CryptoError::InvalidKey)?;
    if alg_tag != 0x30 {
        return Err(CryptoError::InvalidKey("missing AlgorithmIdentifier"));
    }
    let (bits_tag, bits_body, after_bits) =
        der_read_tlv(after_alg).map_err(CryptoError::InvalidKey)?;
    if bits_tag != 0x03 || !after_bits.is_empty() || bits_body.is_empty() || bits_body[0] != 0 {
        return Err(CryptoError::InvalidKey("missing RSAPublicKey BIT STRING"));
    }
    let (rsa_tag, rsa_body, rsa_rest) =
        der_read_tlv(&bits_body[1..]).map_err(CryptoError::InvalidKey)?;
    if rsa_tag != 0x30 || !rsa_rest.is_empty() {
        return Err(CryptoError::InvalidKey("expected RSAPublicKey SEQUENCE"));
    }
    let (n_tag, n_body, after_n) = der_read_tlv(rsa_body).map_err(CryptoError::InvalidKey)?;
    let (e_tag, e_body, after_e) = der_read_tlv(after_n).map_err(CryptoError::InvalidKey)?;
    if n_tag != 0x02 || e_tag != 0x02 || !after_e.is_empty() {
        return Err(CryptoError::InvalidKey("expected modulus and exponent INTEGERs"));
    }
    let modulus = strip_leading_zeros(n_body);
    let exponent = strip_leading_zeros(e_body);
    if modulus.len() < 64 || modulus.len() > 512 {
        return Err(CryptoError::InvalidKey("modulus size out of range"));
    }
    if modulus.last().map(|byte| byte & 1) != Some(1) {
        return Err(CryptoError::InvalidKey("modulus must be odd"));
    }
    if exponent.is_empty() || exponent.last() == Some(&0) || exponent.len() > 8 {
        return Err(CryptoError::InvalidKey("invalid public exponent"));
    }
    Ok(RsaPublicKey {
        modulus: modulus.to_vec(),
        exponent: exponent.to_vec(),
    })
}

/// RSA PKCS#1 v1.5 type 2 encryption of `message` under `key`, returning a
/// big-endian ciphertext exactly `key.modulus.len()` bytes long.
pub fn rsa_encrypt_pkcs1(key: &RsaPublicKey, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let k = key.modulus.len();
    if message.len() + 11 > k {
        return Err(CryptoError::MessageTooLong {
            len: message.len(),
            max: k - 11,
        });
    }
    let padding_len = k - message.len() - 3;
    let mut em = vec![0u8; k];
    em[0] = 0x00;
    em[1] = 0x02;
    let mut filled = 0;
    while filled < padding_len {
        let mut chunk = vec![0u8; padding_len - filled];
        getrandom::getrandom(&mut chunk).map_err(|err| CryptoError::Random(err.to_string()))?;
        for byte in chunk {
            if byte != 0 && filled < padding_len {
                em[2 + filled] = byte;
                filled += 1;
            }
        }
    }
    em[2 + padding_len] = 0x00;
    em[3 + padding_len..].copy_from_slice(message);
    modexp_be(&em, &key.exponent, &key.modulus)
}

/// Encrypt a handshake response the way the vanilla client does: RSA PKCS#1
/// v1.5 under the server's DER public key, shared secret and verify token each
/// encrypted separately.
pub fn encrypt_handshake_response(
    public_key_der: &[u8],
    shared_secret: &[u8; 16],
    verify_token: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
    let key = parse_public_key_der(public_key_der)?;
    let encrypted_secret = rsa_encrypt_pkcs1(&key, shared_secret)?;
    let encrypted_token = rsa_encrypt_pkcs1(&key, verify_token)?;
    Ok((encrypted_secret, encrypted_token))
}

/// A random 16-byte AES shared secret.
pub fn random_shared_secret() -> Result<[u8; 16], CryptoError> {
    let mut secret = [0u8; 16];
    getrandom::getrandom(&mut secret).map_err(|err| CryptoError::Random(err.to_string()))?;
    Ok(secret)
}

/// A random 4-byte verify token.
pub fn random_verify_token() -> Result<[u8; 4], CryptoError> {
    let mut token = [0u8; 4];
    getrandom::getrandom(&mut token).map_err(|err| CryptoError::Random(err.to_string()))?;
    Ok(token)
}

/// Length-checked constant-time comparison for the verify token.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right) {
        diff |= a ^ b;
    }
    diff == 0
}

// ---------------------------------------------------------------------------
// PKCS#1 v1.5 unpadding
// ---------------------------------------------------------------------------

fn pkcs1_unpad(em: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if em.len() < 11 || em[0] != 0x00 || em[1] != 0x02 {
        return Err(CryptoError::BadPadding);
    }
    // At least 8 non-zero padding bytes before the 0x00 separator.
    let separator = em[2..]
        .iter()
        .position(|byte| *byte == 0)
        .map(|offset| offset + 2);
    match separator {
        Some(index) if index >= 10 => Ok(em[index + 1..].to_vec()),
        _ => Err(CryptoError::BadPadding),
    }
}

// ---------------------------------------------------------------------------
// DER helpers
// ---------------------------------------------------------------------------

fn der_tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 6);
    out.push(tag);
    let len = body.len();
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes = len.to_be_bytes();
        let first = bytes.iter().position(|byte| *byte != 0).unwrap_or(bytes.len() - 1);
        out.push(0x80 | (bytes.len() - first) as u8);
        out.extend_from_slice(&bytes[first..]);
    }
    out.extend_from_slice(body);
    out
}

fn der_read_tlv(input: &[u8]) -> Result<(u8, &[u8], &[u8]), &'static str> {
    let (&tag, rest) = input.split_first().ok_or("truncated tag")?;
    let (&first_len, mut rest) = rest.split_first().ok_or("truncated length")?;
    let len = if first_len < 0x80 {
        usize::from(first_len)
    } else {
        let count = usize::from(first_len & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return Err("invalid DER length");
        }
        let mut value = 0usize;
        for byte in &rest[..count] {
            value = (value << 8) | usize::from(*byte);
        }
        rest = &rest[count..];
        value
    };
    if rest.len() < len {
        return Err("truncated DER value");
    }
    Ok((tag, &rest[..len], &rest[len..]))
}

fn strip_leading_zeros(bytes: &[u8]) -> &[u8] {
    let start = bytes.iter().position(|byte| *byte != 0).unwrap_or(bytes.len().saturating_sub(1));
    &bytes[start..]
}

fn compare_be(left: &[u8], right: &[u8]) -> std::cmp::Ordering {
    let left = strip_leading_zeros(left);
    let right = strip_leading_zeros(right);
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

// ---------------------------------------------------------------------------
// Big-integer modular exponentiation (Montgomery, little-endian u32 limbs)
// ---------------------------------------------------------------------------

struct Montgomery {
    n: Vec<u32>,
    k: usize,
    n0inv: u32,
    r2: Vec<u32>,
}

impl Montgomery {
    fn new(modulus_be: &[u8]) -> Result<Self, CryptoError> {
        let modulus_be = strip_leading_zeros(modulus_be);
        let k = modulus_be.len().div_ceil(4);
        if k < 2 {
            return Err(CryptoError::InvalidKey("modulus too small"));
        }
        let n = limbs_from_be(modulus_be, k);
        if n[0] & 1 == 0 {
            return Err(CryptoError::InvalidKey("modulus must be odd"));
        }
        // n0inv = -n[0]^-1 mod 2^32 via Newton iteration.
        let mut inverse = 1u32;
        for _ in 0..5 {
            inverse = inverse.wrapping_mul(2u32.wrapping_sub(n[0].wrapping_mul(inverse)));
        }
        let n0inv = inverse.wrapping_neg();
        // R^2 mod n, R = 2^(32k), by doubling 2 * 32k times from 1.
        let mut r2 = vec![0u32; k];
        r2[0] = 1;
        for _ in 0..(2 * 32 * k) {
            double_mod(&mut r2, &n);
        }
        Ok(Self { n, k, n0inv, r2 })
    }

    fn mul(&self, a: &[u32], b: &[u32]) -> Vec<u32> {
        let k = self.k;
        let mut t = vec![0u32; k + 2];
        for i in 0..k {
            let bi = u64::from(b[i]);
            let mut carry = 0u64;
            for j in 0..k {
                let sum = u64::from(t[j]) + u64::from(a[j]) * bi + carry;
                t[j] = sum as u32;
                carry = sum >> 32;
            }
            let sum = u64::from(t[k]) + carry;
            t[k] = sum as u32;
            t[k + 1] = (sum >> 32) as u32;

            let m = t[0].wrapping_mul(self.n0inv);
            let sum = u64::from(t[0]) + u64::from(m) * u64::from(self.n[0]);
            let mut carry = sum >> 32;
            for j in 1..k {
                let sum = u64::from(t[j]) + u64::from(m) * u64::from(self.n[j]) + carry;
                t[j - 1] = sum as u32;
                carry = sum >> 32;
            }
            let sum = u64::from(t[k]) + carry;
            t[k - 1] = sum as u32;
            let carry_out = (sum >> 32) as u32;
            t[k] = t[k + 1].wrapping_add(carry_out);
            t[k + 1] = 0;
        }
        let mut out = t[..k].to_vec();
        if t[k] != 0 || cmp_limbs(&out, &self.n) != std::cmp::Ordering::Less {
            sub_limbs(&mut out, &self.n);
        }
        out
    }

    fn one_mont(&self) -> Vec<u32> {
        let mut one = vec![0u32; self.k];
        one[0] = 1;
        self.mul(&one, &self.r2)
    }

    fn to_mont(&self, value: &[u32]) -> Vec<u32> {
        self.mul(value, &self.r2)
    }

    fn from_mont(&self, value: &[u32]) -> Vec<u32> {
        let mut one = vec![0u32; self.k];
        one[0] = 1;
        self.mul(value, &one)
    }
}

fn limbs_from_be(bytes: &[u8], k: usize) -> Vec<u32> {
    let mut padded = vec![0u8; k * 4];
    let bytes = strip_leading_zeros(bytes);
    let copy_len = bytes.len().min(k * 4);
    padded[k * 4 - copy_len..].copy_from_slice(&bytes[bytes.len() - copy_len..]);
    let mut limbs = vec![0u32; k];
    for (index, chunk) in padded.chunks_exact(4).enumerate() {
        limbs[k - 1 - index] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    limbs
}

fn limbs_to_be(limbs: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(limbs.len() * 4);
    for limb in limbs.iter().rev() {
        out.extend_from_slice(&limb.to_be_bytes());
    }
    out
}

fn cmp_limbs(a: &[u32], b: &[u32]) -> std::cmp::Ordering {
    for (x, y) in a.iter().rev().zip(b.iter().rev()) {
        match x.cmp(y) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

fn sub_limbs(a: &mut [u32], b: &[u32]) {
    let mut borrow = 0i64;
    for (x, y) in a.iter_mut().zip(b) {
        let diff = i64::from(*x) - i64::from(*y) - borrow;
        if diff < 0 {
            *x = (diff + (1i64 << 32)) as u32;
            borrow = 1;
        } else {
            *x = diff as u32;
            borrow = 0;
        }
    }
}

fn double_mod(value: &mut [u32], modulus: &[u32]) {
    let mut carry = 0u32;
    for limb in value.iter_mut() {
        let next_carry = *limb >> 31;
        *limb = (*limb << 1) | carry;
        carry = next_carry;
    }
    if carry != 0 || cmp_limbs(value, modulus) != std::cmp::Ordering::Less {
        sub_limbs(value, modulus);
    }
}

/// `base^exponent mod modulus`, all big-endian; returns a big-endian value
/// padded to the modulus width.
pub fn modexp_be(base: &[u8], exponent: &[u8], modulus: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mont = Montgomery::new(modulus)?;
    let k = mont.k;
    let mut base_limbs = limbs_from_be(base, k);
    // Base must be < modulus; RSA inputs already are, subtract once if not.
    if cmp_limbs(&base_limbs, &mont.n) != std::cmp::Ordering::Less {
        sub_limbs(&mut base_limbs, &mont.n);
    }
    let exponent_limbs = limbs_from_be(exponent, k);
    let base_mont = mont.to_mont(&base_limbs);
    let mut result = mont.one_mont();
    for limb in exponent_limbs.iter().rev() {
        for bit in (0..32).rev() {
            result = mont.mul(&result, &result);
            if (limb >> bit) & 1 == 1 {
                result = mont.mul(&result, &base_mont);
            }
        }
    }
    let plain = mont.from_mont(&result);
    Ok(limbs_to_be(&plain))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes128_fips197_vector() {
        let key: [u8; 16] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        let mut block: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let aes = Aes128::new(&key);
        aes.encrypt_block(&mut block);
        assert_eq!(
            block,
            [
                0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30, 0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4,
                0xc5, 0x5a
            ]
        );
    }

    #[test]
    fn cfb8_nist_vector_and_round_trip() {
        // NIST SP 800-38A, F.3.13 CFB8-AES128.Encrypt, first block.
        let key: [u8; 16] = [
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf,
            0x4f, 0x3c,
        ];
        let iv: [u8; 16] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        let plaintext: [u8; 16] = [
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93,
            0x17, 0x2a,
        ];
        let expected: [u8; 16] = [
            0x3b, 0x79, 0x42, 0x4c, 0x9c, 0x0d, 0xd4, 0x36, 0xba, 0xce, 0x9e, 0x0e, 0xd4, 0x58,
            0x6a, 0x4f,
        ];
        let mut buffer = plaintext;
        let mut encryptor = Cfb8::encryptor(&key, &iv);
        encryptor.process(&mut buffer);
        assert_eq!(buffer, expected);

        let mut decryptor = Cfb8::decryptor(&key, &iv);
        decryptor.process(&mut buffer);
        assert_eq!(buffer, plaintext);
    }

    #[test]
    fn cfb8_is_byte_granular() {
        let key = [0x11u8; 16];
        let iv = [0x22u8; 16];
        let message: Vec<u8> = (0..97u8).collect();
        let mut whole = message.clone();
        Cfb8::encryptor(&key, &iv).process(&mut whole);

        let mut piecewise = Vec::new();
        let mut encryptor = Cfb8::encryptor(&key, &iv);
        for chunk in message.chunks(7) {
            let mut part = chunk.to_vec();
            encryptor.process(&mut part);
            piecewise.extend_from_slice(&part);
        }
        assert_eq!(whole, piecewise);

        let mut decrypted = whole;
        Cfb8::decryptor(&key, &iv).process(&mut decrypted);
        assert_eq!(decrypted, message);
    }

    #[test]
    fn cfb8_stream_adapters_match_in_memory() {
        let key = [0x5au8; 16];
        let iv = [0xa5u8; 16];
        let message: Vec<u8> = (0..200u16).map(|value| (value * 7) as u8).collect();
        let mut encrypted = Vec::new();
        {
            let mut writer = Cfb8Writer::new(&mut encrypted, Cfb8::encryptor(&key, &iv));
            writer.write_all(&message[..13]).unwrap();
            writer.write_all(&message[13..]).unwrap();
            writer.flush().unwrap();
        }
        let mut reader = Cfb8Reader::new(&encrypted[..], Cfb8::decryptor(&key, &iv));
        let mut decrypted = Vec::new();
        reader.read_to_end(&mut decrypted).unwrap();
        assert_eq!(decrypted, message);
    }

    #[test]
    fn sha1_vectors() {
        assert_eq!(
            sha1(b"abc"),
            [
                0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78, 0x50,
                0xc2, 0x6c, 0x9c, 0xd0, 0xd8, 0x9d
            ]
        );
        assert_eq!(
            sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            [
                0x84, 0x98, 0x3e, 0x44, 0x1c, 0x3b, 0xd2, 0x6e, 0xba, 0xae, 0x4a, 0xa1, 0xf9, 0x51,
                0x29, 0xe5, 0xe5, 0x46, 0x70, 0xf1
            ]
        );
        // Streaming must match one-shot across block boundaries.
        let long = vec![0x61u8; 1000];
        let mut streaming = Sha1::new();
        for chunk in long.chunks(37) {
            streaming.update(chunk);
        }
        assert_eq!(streaming.finalize(), sha1(&long));
    }

    #[test]
    fn server_hash_is_signed_twos_complement_hex() {
        // Two's complement formatting: a digest with the top bit set gets a minus
        // sign and leading zeros in the magnitude are dropped.
        let hash = minecraft_server_hash("", &[0u8; 16], b"");
        let digest = {
            let mut h = Sha1::new();
            h.update(&[0u8; 16]);
            h.finalize()
        };
        if digest[0] & 0x80 != 0 {
            assert!(hash.starts_with('-'));
            assert!(!hash[1..].starts_with('0'));
        } else {
            assert!(!hash.starts_with('-'));
        }
        assert!(hash[1..].chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!hash.ends_with('\n'));
    }

    #[test]
    fn server_hash_matches_java_big_integer_hex() {
        // Both digests have a most significant byte below 0x10, which is where
        // BigInteger.toString(16) drops a nibble that a byte-wise hex dump keeps.
        // sha1("probe-9") = 064d59d284a65b520ab923a185711b62197f0c3f
        assert_eq!(
            minecraft_server_hash("probe-9", &[], b""),
            "64d59d284a65b520ab923a185711b62197f0c3f"
        );
        // sha1("neg-7") = f937fe2df18b37b48a434de51d8b6c024f28ba47,
        // magnitude 06c801d20e74c84b75bcb21ae27493fdb0d745b9.
        assert_eq!(
            minecraft_server_hash("neg-7", &[], b""),
            "-6c801d20e74c84b75bcb21ae27493fdb0d745b9"
        );
    }

    #[test]
    fn test_public_key_der_parses_and_round_trips_pkcs1() {
        let der = test_public_key_der();
        let key = parse_public_key_der(&der).expect("parses");
        assert_eq!(key.modulus.len(), 128);
        assert_eq!(key.exponent, vec![0x01, 0x00, 0x01]);
        assert_eq!(key.modulus.as_slice(), strip_leading_zeros(&TEST_RSA_MODULUS));

        for message in [&b""[..], &b"hello"[..], &[0x42u8; 117][..]] {
            let ciphertext = rsa_encrypt_pkcs1(&key, message).expect("encrypt");
            assert_eq!(ciphertext.len(), 128);
            let decrypted = test_private_key_decrypt(&ciphertext).expect("decrypt");
            assert_eq!(decrypted, message);
        }
        // 118 bytes exceeds the 128 - 11 PKCS#1 v1.5 limit.
        assert!(matches!(
            rsa_encrypt_pkcs1(&key, &[0u8; 118]),
            Err(CryptoError::MessageTooLong { .. })
        ));
    }

    #[test]
    fn malformed_pkcs1_and_keys_are_rejected() {
        let der = test_public_key_der();
        let key = parse_public_key_der(&der).unwrap();
        let mut ciphertext = rsa_encrypt_pkcs1(&key, b"secret").unwrap();
        ciphertext[0] ^= 0xff;
        assert!(test_private_key_decrypt(&ciphertext).is_err());

        // Wrong length, garbage, and out-of-range ciphertexts all fail closed.
        assert_eq!(test_private_key_decrypt(&[0u8; 127]), Err(CryptoError::BadPadding));
        assert!(test_private_key_decrypt(&[0u8; 128]).is_err());
        assert!(test_private_key_decrypt(&[0xffu8; 128]).is_err());

        assert!(parse_public_key_der(&[]).is_err());
        assert!(parse_public_key_der(&der[..der.len() - 1]).is_err());
        assert!(parse_public_key_der(&[0x30, 0x00]).is_err());
        assert!(parse_public_key_der(b"not der").is_err());
    }

    #[test]
    fn pkcs1_unpad_rejects_short_or_misplaced_padding() {
        // Valid: 00 02 <8 non-zero> 00 payload.
        let mut em = vec![0x00, 0x02];
        em.extend_from_slice(&[0xaa; 8]);
        em.push(0x00);
        em.extend_from_slice(b"ok");
        assert_eq!(pkcs1_unpad(&em).unwrap(), b"ok");

        // Only 7 padding bytes.
        let mut short = vec![0x00, 0x02];
        short.extend_from_slice(&[0xaa; 7]);
        short.push(0x00);
        short.extend_from_slice(b"ok");
        assert_eq!(pkcs1_unpad(&short), Err(CryptoError::BadPadding));

        // Wrong block type / leading byte.
        let mut wrong_type = em.clone();
        wrong_type[1] = 0x01;
        assert_eq!(pkcs1_unpad(&wrong_type), Err(CryptoError::BadPadding));
        let mut wrong_lead = em.clone();
        wrong_lead[0] = 0x01;
        assert_eq!(pkcs1_unpad(&wrong_lead), Err(CryptoError::BadPadding));
    }

    #[test]
    fn handshake_response_encrypts_both_fields() {
        let der = test_public_key_der();
        let secret = [0x33u8; 16];
        let token = [0xde, 0xad, 0xbe, 0xef];
        let (encrypted_secret, encrypted_token) =
            encrypt_handshake_response(&der, &secret, &token).unwrap();
        assert_eq!(encrypted_secret.len(), 128);
        assert_eq!(encrypted_token.len(), 128);
        assert_ne!(encrypted_secret, encrypted_token);
        assert_eq!(test_private_key_decrypt(&encrypted_secret).unwrap(), secret);
        assert_eq!(test_private_key_decrypt(&encrypted_token).unwrap(), token);
    }
}
