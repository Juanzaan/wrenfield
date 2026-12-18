//! Crypto primitives for the Lunar authenticator exchange.
//!
//! - [`minecraft_server_hash`] is the Mojang `joinServer` hash: SHA-1 over the
//!   RSA public key and the fresh AES secret, printed the way Java's
//!   `BigInteger.toString(16)` prints it (signed, so a high-bit digest is negative).
//! - [`AesKey`] is the per-connection AES key. The server's `encrypted_jwt` is
//!   `IV(12) || ciphertext || tag(16)` under AES-GCM, minimum 28 bytes.
//! - [`rsa_encrypt_pkcs1_v15`] encrypts the AES key and the server's random bytes
//!   with the server's RSA public key (X.509 SubjectPublicKeyInfo or PKCS#1 DER).
//!
//! `ring` supplies SHA-1, AES-GCM and randomness; RSA *encryption* is not part of
//! ring's public API, so the PKCS#1 v1.5 public-key operation is implemented here
//! on Montgomery multiplication over fixed-width `u64` limbs. Key material stays
//! in `Zeroizing` buffers and never appears in `Debug` output.

use std::fmt;

use ring::aead;
use ring::digest;
use ring::rand::{SecureRandom, SystemRandom};
use zeroize::Zeroizing;

/// AES key length the client generates (AES-128-GCM, matching `AES_128_GCM`).
pub const AES_KEY_BYTES: usize = 16;
/// GCM nonce length: the first 12 bytes of `encrypted_jwt`.
pub const AES_GCM_IV_BYTES: usize = 12;
/// GCM authentication tag length in bytes (128 bits).
pub const AES_GCM_TAG_BYTES: usize = 16;
/// Smallest `encrypted_jwt`: IV + tag with an empty plaintext.
pub const MIN_ENCRYPTED_JWT_BYTES: usize = AES_GCM_IV_BYTES + AES_GCM_TAG_BYTES;
/// Smallest RSA modulus accepted (bits).
pub const MIN_RSA_BITS: usize = 512;
/// Largest RSA modulus accepted (bits).
pub const MAX_RSA_BITS: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    Random,
    Aead,
    EncryptedJwtTooShort { len: usize, min: usize },
    InvalidUtf8,
    InvalidRsaKey(&'static str),
    MessageTooLong { len: usize, max: usize },
    InvalidAesKey,
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CryptoError::Random => write!(f, "the system random source failed"),
            CryptoError::Aead => write!(f, "the encrypted JWT failed AES-GCM authentication"),
            CryptoError::EncryptedJwtTooShort { len, min } => {
                write!(f, "encrypted JWT is {len} bytes; at least {min} are required")
            }
            CryptoError::InvalidUtf8 => write!(f, "the decrypted JWT is not valid UTF-8"),
            CryptoError::InvalidRsaKey(reason) => write!(f, "RSA public key is not usable: {reason}"),
            CryptoError::MessageTooLong { len, max } => {
                write!(f, "message is {len} bytes; this RSA key can encrypt at most {max}")
            }
            CryptoError::InvalidAesKey => {
                write!(f, "AES key must be exactly {AES_KEY_BYTES} bytes")
            }
        }
    }
}

impl std::error::Error for CryptoError {}

// ---------------------------------------------------------------------------
// SHA-1 and the Mojang server hash
// ---------------------------------------------------------------------------

pub fn sha1(data: &[u8]) -> [u8; 20] {
    let digest = digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, data);
    let mut out = [0u8; 20];
    out.copy_from_slice(digest.as_ref());
    out
}

/// The `joinServer` server hash.
///
/// `research/66` records the client as hashing `"" + publicKey + secret`, so the
/// DER key comes first and the shared secret second. The digest is rendered as
/// Java's signed `BigInteger` hex (a leading `-` when the top bit is set).
pub fn minecraft_server_hash(public_key_der: &[u8], secret_key: &[u8]) -> String {
    let mut data = Vec::with_capacity(public_key_der.len() + secret_key.len());
    data.extend_from_slice(public_key_der);
    data.extend_from_slice(secret_key);
    java_signed_hex(&sha1(&data))
}

/// Renders a digest like `new BigInteger(digest).toString(16)`.
pub fn java_signed_hex(digest: &[u8; 20]) -> String {
    if digest[0] & 0x80 == 0 {
        let mut hex = String::with_capacity(40);
        for byte in digest {
            hex.push_str(&format!("{byte:02x}"));
        }
        let trimmed = hex.trim_start_matches('0');
        if trimmed.is_empty() {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    } else {
        // Negative: magnitude = 2^160 - value, i.e. invert and add one.
        let mut magnitude = *digest;
        for byte in magnitude.iter_mut() {
            *byte = !*byte;
        }
        let mut carry = 1u16;
        for byte in magnitude.iter_mut().rev() {
            let sum = u16::from(*byte) + carry;
            *byte = sum as u8;
            carry = sum >> 8;
        }
        let mut hex = String::with_capacity(41);
        hex.push('-');
        for byte in magnitude {
            hex.push_str(&format!("{byte:02x}"));
        }
        let digits = &hex[1..];
        let trimmed = digits.trim_start_matches('0');
        if trimmed.is_empty() {
            "-0".to_string()
        } else {
            format!("-{trimmed}")
        }
    }
}

// ---------------------------------------------------------------------------
// AES-GCM
// ---------------------------------------------------------------------------

/// The per-connection AES key. `Debug` never prints it.
#[derive(Clone)]
pub struct AesKey(Zeroizing<[u8; AES_KEY_BYTES]>);

impl fmt::Debug for AesKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AesKey(<redacted>)")
    }
}

impl AesKey {
    pub fn generate() -> Result<Self, CryptoError> {
        let mut key = [0u8; AES_KEY_BYTES];
        SystemRandom::new().fill(&mut key).map_err(|_| CryptoError::Random)?;
        Ok(Self(Zeroizing::new(key)))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CryptoError> {
        let key: [u8; AES_KEY_BYTES] = bytes.try_into().map_err(|_| CryptoError::InvalidAesKey)?;
        Ok(Self(Zeroizing::new(key)))
    }

    pub fn as_bytes(&self) -> &[u8; AES_KEY_BYTES] {
        &self.0
    }

    /// Decrypts `IV(12) || ciphertext || tag(16)` (Java `AES/GCM/NoPadding`).
    pub fn decrypt_gcm(&self, blob: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if blob.len() < MIN_ENCRYPTED_JWT_BYTES {
            return Err(CryptoError::EncryptedJwtTooShort {
                len: blob.len(),
                min: MIN_ENCRYPTED_JWT_BYTES,
            });
        }
        let (iv, sealed) = blob.split_at(AES_GCM_IV_BYTES);
        let unbound = aead::UnboundKey::new(&aead::AES_128_GCM, &self.0[..])
            .map_err(|_| CryptoError::Aead)?;
        let key = aead::LessSafeKey::new(unbound);
        let nonce =
            aead::Nonce::try_assume_unique_for_key(iv).map_err(|_| CryptoError::Aead)?;
        let mut in_out = sealed.to_vec();
        let plain = key
            .open_in_place(nonce, aead::Aad::empty(), &mut in_out)
            .map_err(|_| CryptoError::Aead)?;
        Ok(plain.to_vec())
    }
}

/// Decrypts an `AuthSuccessMessage.encrypted_jwt` into the authenticator JWT string.
pub fn decrypt_auth_jwt(key: &AesKey, encrypted_jwt: &[u8]) -> Result<String, CryptoError> {
    let plain = key.decrypt_gcm(encrypted_jwt)?;
    String::from_utf8(plain).map_err(|_| CryptoError::InvalidUtf8)
}

// ---------------------------------------------------------------------------
// RSA public-key encryption (PKCS#1 v1.5)
// ---------------------------------------------------------------------------

/// A parsed RSA public key: modulus (little-endian `u64` limbs) and exponent.
#[derive(Clone)]
pub struct RsaPublicKey {
    modulus: Vec<u64>,
    exponent: u64,
}

impl fmt::Debug for RsaPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RsaPublicKey")
            .field("bits", &self.bits())
            .field("exponent", &self.exponent)
            .finish()
    }
}

impl RsaPublicKey {
    pub fn bits(&self) -> usize {
        limb_bits(&self.modulus)
    }

    pub fn modulus_len_bytes(&self) -> usize {
        (self.bits() + 7) / 8
    }

    pub fn exponent(&self) -> u64 {
        self.exponent
    }
}

/// Parses an X.509 SubjectPublicKeyInfo or a bare PKCS#1 `RSAPublicKey` DER blob.
pub fn parse_rsa_public_key(der: &[u8]) -> Result<RsaPublicKey, CryptoError> {
    let mut outer = DerReader::new(der);
    let (tag, content) = outer.read_tlv()?;
    if tag != 0x30 {
        return Err(CryptoError::InvalidRsaKey("outer value is not a SEQUENCE"));
    }
    let mut inner = DerReader::new(content);
    let (first_tag, first_value) = inner.read_tlv()?;
    match first_tag {
        // SubjectPublicKeyInfo: AlgorithmIdentifier SEQUENCE, then BIT STRING.
        0x30 => {
            let _algorithm = first_value;
            let (tag, bits) = inner.read_tlv()?;
            if tag != 0x03 {
                return Err(CryptoError::InvalidRsaKey("missing subjectPublicKey BIT STRING"));
            }
            let bits = bits
                .split_first()
                .filter(|(unused, _)| **unused == 0)
                .map(|(_, rest)| rest)
                .ok_or(CryptoError::InvalidRsaKey("BIT STRING is not byte-aligned"))?;
            let mut key_reader = DerReader::new(bits);
            let (tag, key_content) = key_reader.read_tlv()?;
            if tag != 0x30 {
                return Err(CryptoError::InvalidRsaKey("RSAPublicKey is not a SEQUENCE"));
            }
            parse_pkcs1(key_content)
        }
        // Bare PKCS#1: the first INTEGER is the modulus.
        0x02 => {
            let modulus_bytes = parse_integer(first_value)?;
            let (tag, exponent_bytes) = inner.read_tlv()?;
            if tag != 0x02 {
                return Err(CryptoError::InvalidRsaKey("missing public exponent INTEGER"));
            }
            build_key(modulus_bytes, parse_integer(exponent_bytes)?)
        }
        _ => Err(CryptoError::InvalidRsaKey("unexpected first element")),
    }
}

fn parse_pkcs1(content: &[u8]) -> Result<RsaPublicKey, CryptoError> {
    let mut reader = DerReader::new(content);
    let (tag, modulus) = reader.read_tlv()?;
    if tag != 0x02 {
        return Err(CryptoError::InvalidRsaKey("missing modulus INTEGER"));
    }
    let modulus = parse_integer(modulus)?;
    let (tag, exponent) = reader.read_tlv()?;
    if tag != 0x02 {
        return Err(CryptoError::InvalidRsaKey("missing public exponent INTEGER"));
    }
    build_key(modulus, parse_integer(exponent)?)
}

fn build_key(modulus: &[u8], exponent: &[u8]) -> Result<RsaPublicKey, CryptoError> {
    if modulus.is_empty() {
        return Err(CryptoError::InvalidRsaKey("modulus is zero"));
    }
    let bits = (modulus.len() - 1) * 8 + (8 - modulus[0].leading_zeros() as usize);
    if bits < MIN_RSA_BITS {
        return Err(CryptoError::InvalidRsaKey("modulus is shorter than 512 bits"));
    }
    if bits > MAX_RSA_BITS {
        return Err(CryptoError::InvalidRsaKey("modulus is longer than 8192 bits"));
    }
    if modulus.last().map(|byte| byte & 1) != Some(1) {
        return Err(CryptoError::InvalidRsaKey("modulus is even"));
    }
    let limbs = limbs_from_be_bytes(modulus);
    if exponent.is_empty() || exponent.len() > 8 {
        return Err(CryptoError::InvalidRsaKey("public exponent is not a small integer"));
    }
    let mut e = 0u64;
    for byte in exponent {
        e = (e << 8) | u64::from(*byte);
    }
    if e < 3 || e & 1 == 0 {
        return Err(CryptoError::InvalidRsaKey("public exponent must be odd and at least 3"));
    }
    Ok(RsaPublicKey { modulus: limbs, exponent: e })
}

/// Strips DER INTEGER sign padding and returns the big-endian magnitude.
fn parse_integer(bytes: &[u8]) -> Result<&[u8], CryptoError> {
    let start = bytes.iter().position(|byte| *byte != 0).unwrap_or(bytes.len());
    Ok(&bytes[start..])
}

struct DerReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> DerReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn read_tlv(&mut self) -> Result<(u8, &'a [u8]), CryptoError> {
        let tag = *self
            .bytes
            .get(self.pos)
            .ok_or(CryptoError::InvalidRsaKey("truncated DER tag"))?;
        self.pos += 1;
        let first = *self
            .bytes
            .get(self.pos)
            .ok_or(CryptoError::InvalidRsaKey("truncated DER length"))?;
        self.pos += 1;
        let len = if first & 0x80 == 0 {
            usize::from(first)
        } else {
            let count = usize::from(first & 0x7f);
            // Indefinite length and anything over four bytes is not a key we accept.
            if count == 0 || count > 4 {
                return Err(CryptoError::InvalidRsaKey("unsupported DER length"));
            }
            let mut len = 0usize;
            for _ in 0..count {
                let byte = *self
                    .bytes
                    .get(self.pos)
                    .ok_or(CryptoError::InvalidRsaKey("truncated DER length"))?;
                self.pos += 1;
                len = (len << 8) | usize::from(byte);
            }
            len
        };
        let remaining = self.bytes.len() - self.pos;
        if len > remaining {
            return Err(CryptoError::InvalidRsaKey("DER value runs past the buffer"));
        }
        let value = &self.bytes[self.pos..self.pos + len];
        self.pos += len;
        Ok((tag, value))
    }
}

/// RSAES-PKCS1-v1_5 encryption of `message` under the parsed public key.
pub fn rsa_encrypt_pkcs1_v15(
    public_key_der: &[u8],
    message: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let key = parse_rsa_public_key(public_key_der)?;
    let k = key.modulus_len_bytes();
    let max = k.saturating_sub(11);
    if message.len() > max {
        return Err(CryptoError::MessageTooLong { len: message.len(), max });
    }
    let mut ps = vec![0u8; k - 3 - message.len()];
    fill_nonzero(&mut ps)?;
    let encoded = pkcs1_pad(message, &ps);
    rsa_encrypt_block(&key, &encoded)
}

/// `EM = 0x00 || 0x02 || PS || 0x00 || M`.
fn pkcs1_pad(message: &[u8], ps: &[u8]) -> Vec<u8> {
    let mut em = Vec::with_capacity(3 + ps.len() + message.len());
    em.push(0x00);
    em.push(0x02);
    em.extend_from_slice(ps);
    em.push(0x00);
    em.extend_from_slice(message);
    em
}

fn fill_nonzero(buffer: &mut [u8]) -> Result<(), CryptoError> {
    let random = SystemRandom::new();
    random.fill(buffer).map_err(|_| CryptoError::Random)?;
    for byte in buffer.iter_mut() {
        if *byte == 0 {
            *byte = 1;
        }
    }
    Ok(())
}

fn rsa_encrypt_block(key: &RsaPublicKey, encoded: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mont = Montgomery::new(key.modulus.clone())?;
    let k = key.modulus_len_bytes();
    let mut message = limbs_from_be_bytes(encoded);
    message.resize(mont.limb_count(), 0);
    if compare_limbs(&message, &key.modulus) != std::cmp::Ordering::Less {
        return Err(CryptoError::InvalidRsaKey("encoded message is not below the modulus"));
    }
    let cipher = mont.pow(&message, key.exponent);
    Ok(to_be_bytes(&cipher, k))
}

// ---------------------------------------------------------------------------
// Fixed-width unsigned arithmetic + Montgomery multiplication
// ---------------------------------------------------------------------------

fn limbs_from_be_bytes(bytes: &[u8]) -> Vec<u64> {
    let mut limbs = vec![0u64; (bytes.len() + 7) / 8];
    for (index, byte) in bytes.iter().rev().enumerate() {
        limbs[index / 8] |= u64::from(*byte) << ((index % 8) * 8);
    }
    while limbs.len() > 1 && *limbs.last().expect("non-empty") == 0 {
        limbs.pop();
    }
    limbs
}

fn to_be_bytes(limbs: &[u64], len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    for (index, slot) in out.iter_mut().enumerate() {
        let limb = limbs.get(index / 8).copied().unwrap_or(0);
        *slot = (limb >> ((index % 8) * 8)) as u8;
    }
    out.reverse();
    out
}

fn limb_bits(limbs: &[u64]) -> usize {
    let Some(top) = limbs.last() else { return 0 };
    if *top == 0 {
        return 0;
    }
    (limbs.len() - 1) * 64 + (64 - top.leading_zeros() as usize)
}

fn compare_limbs(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let len = a.len().max(b.len());
    for index in (0..len).rev() {
        let x = a.get(index).copied().unwrap_or(0);
        let y = b.get(index).copied().unwrap_or(0);
        match x.cmp(&y) {
            std::cmp::Ordering::Equal => {}
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

/// `a -= b`; requires `a >= b`. The final borrow is discarded by the caller's invariant.
fn sub_assign(a: &mut [u64], b: &[u64]) {
    let mut borrow = 0u64;
    for (index, slot) in a.iter_mut().enumerate() {
        let rhs = b.get(index).copied().unwrap_or(0);
        let (value, borrow1) = slot.overflowing_sub(rhs);
        let (value, borrow2) = value.overflowing_sub(borrow);
        *slot = value;
        borrow = u64::from(borrow1) + u64::from(borrow2);
    }
}

fn mul_full(a: &[u64], b: &[u64]) -> Vec<u64> {
    let k = a.len();
    let mut product = vec![0u64; 2 * k + 1];
    for (i, &ai) in a.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &bj) in b.iter().enumerate() {
            let current = product[i + j] as u128 + (ai as u128) * (bj as u128) + carry;
            product[i + j] = current as u64;
            carry = current >> 64;
        }
        let mut index = i + k;
        while carry != 0 {
            let current = product[index] as u128 + carry;
            product[index] = current as u64;
            carry = current >> 64;
            index += 1;
        }
    }
    product
}

struct Montgomery {
    modulus: Vec<u64>,
    /// `-modulus^{-1} mod 2^64`.
    n0inv: u64,
    /// `2^(128k) mod modulus`.
    r2: Vec<u64>,
}

impl Montgomery {
    fn new(modulus: Vec<u64>) -> Result<Self, CryptoError> {
        if modulus.is_empty() || modulus[0] & 1 == 0 {
            return Err(CryptoError::InvalidRsaKey("modulus is not odd"));
        }
        let k = modulus.len();
        let mut inverse = 1u64;
        for _ in 0..6 {
            inverse = inverse.wrapping_mul(2u64.wrapping_sub(modulus[0].wrapping_mul(inverse)));
        }
        let n0inv = inverse.wrapping_neg();
        // r2 = 2^(128k) mod modulus, by doubling 1 in the modulus' own width.
        let mut r2 = vec![0u64; k];
        r2[0] = 1;
        for _ in 0..128 * k {
            let mut carry = 0u64;
            for limb in r2.iter_mut() {
                let next = (*limb << 1) | carry;
                carry = *limb >> 63;
                *limb = next;
            }
            if carry != 0 || compare_limbs(&r2, &modulus) != std::cmp::Ordering::Less {
                sub_assign(&mut r2, &modulus);
            }
        }
        Ok(Self { modulus, n0inv, r2 })
    }

    fn limb_count(&self) -> usize {
        self.modulus.len()
    }

    /// Montgomery product: `a * b * R^{-1} mod n` for `a, b < n`.
    fn mul(&self, a: &[u64], b: &[u64]) -> Vec<u64> {
        let k = self.modulus.len();
        let mut t = mul_full(a, b);
        for i in 0..k {
            let m = t[i].wrapping_mul(self.n0inv);
            let mut carry = 0u128;
            for (j, &nj) in self.modulus.iter().enumerate() {
                let current = t[i + j] as u128 + (m as u128) * (nj as u128) + carry;
                t[i + j] = current as u64;
                carry = current >> 64;
            }
            let mut index = i + k;
            while carry != 0 {
                let current = t[index] as u128 + carry;
                t[index] = current as u64;
                carry = current >> 64;
                index += 1;
            }
        }
        // The value is below 2n; one conditional subtraction reduces it.
        let mut result: Vec<u64> = t[k..=2 * k].to_vec();
        if result[k] != 0 || compare_limbs(&result[..k], &self.modulus) != std::cmp::Ordering::Less
        {
            sub_assign(&mut result[..k], &self.modulus);
            result[k] = result[k].saturating_sub(1);
        }
        result.truncate(k);
        result
    }

    /// `x * R mod n`.
    fn to_montgomery(&self, x: &[u64]) -> Vec<u64> {
        self.mul(x, &self.r2)
    }

    /// `x * R^{-1} mod n`.
    fn from_montgomery(&self, x: &[u64]) -> Vec<u64> {
        let mut one = vec![0u64; self.limb_count()];
        one[0] = 1;
        self.mul(x, &one)
    }

    /// `base^exponent mod n`.
    fn pow(&self, base: &[u64], exponent: u64) -> Vec<u64> {
        let base = self.to_montgomery(base);
        let mut acc = self.to_montgomery(&{
            let mut one = vec![0u64; self.limb_count()];
            one[0] = 1;
            one
        });
        if exponent == 0 {
            return self.from_montgomery(&acc);
        }
        let top = 63 - exponent.leading_zeros();
        for bit in (0..=top).rev() {
            acc = self.mul(&acc, &acc);
            if (exponent >> bit) & 1 == 1 {
                acc = self.mul(&acc, &base);
            }
        }
        self.from_montgomery(&acc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_to_bytes(hex: &str) -> Vec<u8> {
        let clean: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(clean.len() % 2 == 0);
        (0..clean.len() / 2)
            .map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    fn bytes_to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha1_matches_known_vectors() {
        assert_eq!(bytes_to_hex(&sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            bytes_to_hex(&sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
    }

    #[test]
    fn java_signed_hex_handles_high_bit_digests() {
        let mut positive = [0u8; 20];
        positive[19] = 0x2a;
        assert_eq!(java_signed_hex(&positive), "2a");

        let mut negative = [0u8; 20];
        negative[0] = 0xff;
        // 0xff00..00 as a signed 160-bit value is -(2^160 - 0xff00..00) = -2^152.
        let expected = format!("-1{}", "0".repeat(38));
        assert_eq!(java_signed_hex(&negative), expected);
    }

    #[test]
    fn small_montgomery_pow_matches_hand_arithmetic() {
        // 65^17 mod 3233 = 2790 (RSA toy example).
        let mont = Montgomery::new(vec![3233]).unwrap();
        let result = mont.pow(&[65], 17);
        assert_eq!(result, vec![2790]);
        // 4^13 mod 497 = 445.
        let mont = Montgomery::new(vec![497]).unwrap();
        assert_eq!(mont.pow(&[4], 13), vec![445]);
    }

    #[test]
    fn aes_gcm_decrypt_round_trips_and_rejects_tampering() {
        let key = AesKey::from_bytes(&[7u8; 16]).unwrap();
        let iv = [3u8; 12];
        let plaintext = b"eyJhbGciOiJSUzI1NiJ9.payload.signature";
        let unbound = aead::UnboundKey::new(&aead::AES_128_GCM, key.as_bytes()).unwrap();
        let sealing = aead::LessSafeKey::new(unbound);
        let mut sealed = plaintext.to_vec();
        sealing
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(iv),
                aead::Aad::empty(),
                &mut sealed,
            )
            .unwrap();
        let mut blob = iv.to_vec();
        blob.extend_from_slice(&sealed);

        assert_eq!(key.decrypt_gcm(&blob).unwrap(), plaintext);
        assert_eq!(decrypt_auth_jwt(&key, &blob).unwrap(), String::from_utf8_lossy(plaintext));

        let mut tampered = blob.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(key.decrypt_gcm(&tampered), Err(CryptoError::Aead));
        assert!(matches!(
            key.decrypt_gcm(&blob[..MIN_ENCRYPTED_JWT_BYTES - 1]),
            Err(CryptoError::EncryptedJwtTooShort { .. })
        ));
        assert!(matches!(AesKey::from_bytes(&[0u8; 15]), Err(CryptoError::InvalidAesKey)));
    }

    #[test]
    fn rejects_malformed_rsa_keys() {
        for bad in [
            &b""[..],
            &[0x30, 0x00][..],
            &[0x30, 0x03, 0x02, 0x01, 0x01][..],
            &[0xff, 0xff][..],
        ] {
            assert!(matches!(parse_rsa_public_key(bad), Err(CryptoError::InvalidRsaKey(_))));
        }
    }

    // A 2048-bit RSA key generated for this test only. n, e, d.
    const TEST_N: &str = "bc1bcb0703bc173f6b082b4005e9e1d8830e42e4a8af5b0c9315c201040aaeaeedea63db08bdef70a6c4956f7115602d28410c70ffbb45f7d21f2da5033afac0c83bcc7676bf4cea0d5da9bf27bffc9fde4ff8f93f07766d5817b5c894fa27dade07be34c85d4f660ddb04f315a729b8a29f4eb43e29ae7f739b616515ac4d1038d893b5738874650af1132a7147d507d08e234102ef39866e16b1fc9847912bc0043543788e25a5e8c922f16a35d9e402a4ee60fdd5652dd6f2b78b4aad9fcbfbff9ed870d3e9738ddc931dd7c56dc63f15900fad89a801d81bbcf6adcbea03e502550d5921724adccda4a7e53b785171cf0efcf6b8e46bec3ff32707320e55";
    const TEST_E: u64 = 65537;
    const TEST_D: &str = "5e30106db7ba036df6bac5652e50d88bdfbb51554afd5abaa61f3bdfe45530f8581a87db51ba40dd0833e09b47652b9e10ccd95cef3fa71e1a71101ad2ce42662b1c7e1947062c8df9194ff86dffdc8f73f25938fc0d51881896eea7bba8b2320e009485bb59b57ae52f28804af44398b69ccbfcc62f7ab7487ca1bccaa856811021b6934456e125bb623d6b28036c735cae493b0d91ef773d0e9c4448fe0404e3e9b63ffabda4bc2b47e79466901f4c3b7d32af364a2b18bd7206cb30b9751c189e93697d2ca048cb588097b5c25245d0b1039c8919bdbaa8057360a96222c571de4ac8b060577a4bb2fd5743d0d759d71b964ce052e5c53336b8d3789979b5";
    /// PKCS#1 padded block `00 02 AA.. 00 "ojbs-rsa-vector"`.
    const TEST_EM: &str = "0002aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa006f6a62732d7273612d766563746f72";
    /// `TEST_EM ^ TEST_E mod TEST_N`, computed independently with .NET BigInteger.
    const TEST_CIPHERTEXT: &str = "3fbfe18cff5bf74c27f733c7c192d373e39b099e0687d115d5d343fc0a7e2e56b095d84a1186e94d9a1a99ebb191ab0ee8fab1e3d2645aa340c9f4908aee03c76b9ce82b9af6f73f25cefb0159c35f3b26527a8d9157482676b9b203219841d8ae1ef355ac52d6108824a5e447807d4cd0fcdf6fa9cd66e98c2d5c41b9915a763cff8d50eaf0b30876f1e50f1dad78202f2c05d4e7b91bb8506ff696dfa91e887ac270276be419e3282a5863bdaac47188db7b45a1f6cf4072446784e1fa05cc9ab37cc6cc640ab9ea984048c8470d3460149ecff557176dc9acc065b8855ab7ba504406d1a1f53d429ad7136d0d8673a1915608bb1f63cf62c7844141226e16";

    fn der_tlv(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        let len = content.len();
        if len < 0x80 {
            out.push(len as u8);
        } else if len <= 0xff {
            out.extend_from_slice(&[0x81, len as u8]);
        } else {
            out.extend_from_slice(&[0x82, (len >> 8) as u8, len as u8]);
        }
        out.extend_from_slice(content);
        out
    }

    fn der_integer(be: &[u8]) -> Vec<u8> {
        let mut content = Vec::new();
        if be.first().map(|byte| byte & 0x80 != 0).unwrap_or(false) {
            content.push(0);
        }
        content.extend_from_slice(be);
        der_tlv(0x02, &content)
    }

    /// X.509 SubjectPublicKeyInfo for the test key.
    fn test_key_der() -> Vec<u8> {
        let n = hex_to_bytes(TEST_N);
        let mut pkcs1 = der_integer(&n);
        pkcs1.extend_from_slice(&der_integer(&hex_to_bytes("010001")));
        let pkcs1 = der_tlv(0x30, &pkcs1);
        let mut bits = vec![0u8];
        bits.extend_from_slice(&pkcs1);
        let bits = der_tlv(0x03, &bits);
        let mut algorithm = der_tlv(0x06, &hex_to_bytes("2a864886f70d010101"));
        algorithm.extend_from_slice(&[0x05, 0x00]);
        let algorithm = der_tlv(0x30, &algorithm);
        let mut inner = algorithm;
        inner.extend_from_slice(&bits);
        der_tlv(0x30, &inner)
    }

    #[test]
    fn rsa_modpow_matches_an_independent_bigint() {
        let n = limbs_from_be_bytes(&hex_to_bytes(TEST_N));
        let mont = Montgomery::new(n).unwrap();
        let em = limbs_from_be_bytes(&hex_to_bytes(TEST_EM));
        let expected = limbs_from_be_bytes(&hex_to_bytes(TEST_CIPHERTEXT));
        assert_eq!(mont.pow(&em, TEST_E), expected);
    }

    #[test]
    fn rsa_encrypts_a_pkcs1_block_that_the_private_key_recovers() {
        let der = test_key_der();
        let key = parse_rsa_public_key(&der).unwrap();
        assert_eq!(key.bits(), 2048);
        assert_eq!(key.exponent(), TEST_E);

        let message = b"ojbs-rsa-vector";
        let ciphertext = rsa_encrypt_pkcs1_v15(&der, message).unwrap();
        assert_eq!(ciphertext.len(), 256);

        // Decrypt with the private exponent and inspect the PKCS#1 v1.5 block.
        let mont = Montgomery::new(limbs_from_be_bytes(&hex_to_bytes(TEST_N))).unwrap();
        let c = limbs_from_be_bytes(&ciphertext);
        let d = limbs_from_be_bytes(&hex_to_bytes(TEST_D));
        // The exponent does not fit u64; run square-and-multiply over its limbs.
        let decrypted = private_pow(&mont, &c, &d);
        let em = to_be_bytes(&decrypted, 256);
        assert_eq!(&em[..2], &[0x00, 0x02]);
        let separator = em[2..].iter().position(|byte| *byte == 0).unwrap() + 2;
        assert!(separator >= 10, "padding must be at least 8 bytes");
        assert!(em[2..separator].iter().all(|byte| *byte != 0));
        assert_eq!(&em[separator + 1..], message);

        // A message that cannot fit is refused, not truncated.
        assert!(matches!(
            rsa_encrypt_pkcs1_v15(&der, &[0u8; 246]),
            Err(CryptoError::MessageTooLong { .. })
        ));
    }

    /// `base^exponent mod n` for a multi-limb exponent (test only).
    fn private_pow(mont: &Montgomery, base: &[u64], exponent: &[u64]) -> Vec<u64> {
        let base = mont.to_montgomery(base);
        let mut one = vec![0u64; mont.limb_count()];
        one[0] = 1;
        let mut acc = mont.to_montgomery(&one);
        for &limb in exponent.iter().rev() {
            for bit in (0..64).rev() {
                acc = mont.mul(&acc, &acc);
                if (limb >> bit) & 1 == 1 {
                    acc = mont.mul(&acc, &base);
                }
            }
        }
        mont.from_montgomery(&acc)
    }
}
