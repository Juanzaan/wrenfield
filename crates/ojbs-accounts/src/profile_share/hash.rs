//! The profile-share content hash (`research/147` §1.3).
//!
//! Lunar hashes the profile's **display name** and then every shared file as
//!
//! ```text
//! SHA-256( displayName NUL (path NUL content NUL)* )
//! ```
//!
//! over UTF-8, with the files in the sorted walk order and paths relative with
//! `/` separators. The digest is stored as `shareHash` in `profile_manager.json`
//! and is **never sent to the server** - it only decides whether an existing
//! share can be reused. The NUL separators make the encoding unambiguous.

use ring::digest;

use super::ShareFile;

/// Computes the 64-character lowercase hex `shareHash` for a display name and
/// its files. Order matters; callers pass the sorted file list produced by
/// [`collect_profile_files`](super::collect_profile_files).
pub fn share_hash(display_name: &str, files: &[ShareFile]) -> String {
    let mut context = digest::Context::new(&digest::SHA256);
    context.update(display_name.as_bytes());
    context.update(&[0]);
    for file in files {
        context.update(file.path.as_bytes());
        context.update(&[0]);
        context.update(file.content.as_bytes());
        context.update(&[0]);
    }
    to_hex(context.finish().as_ref())
}

/// Lowercase hex for arbitrary bytes (same encoding as the digest).
pub fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, content: &str) -> ShareFile {
        ShareFile { path: path.to_string(), content: content.to_string() }
    }

    #[test]
    fn hash_vectors() {
        // Generated independently with .NET SHA256 over the exact UTF-8 byte
        // strings (name NUL, then path NUL content NUL per file).
        assert_eq!(
            share_hash("", &[]),
            "6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d"
        );
        assert_eq!(
            share_hash("Steve", &[]),
            "58402edd5aa4939c393a4a7ab5d22549909bb9e2b92a4b8ded450d33134c7ff0"
        );
        assert_eq!(
            share_hash("Steve", &[file("general.json", "{\"a\":1}")]),
            "d236f09d0125d0432c4d27ad042a8c92df26eb22fdcbbf63c5c43088a60646b5"
        );
    }

    #[test]
    fn hash_is_order_sensitive_and_separator_unambiguous() {
        let a = file("a.json", "{}");
        let b = file("b.json", "{}");
        assert_ne!(share_hash("P", &[a.clone(), b.clone()]), share_hash("P", &[b.clone(), a.clone()]));
        // The NUL after the name keeps ("ab", no files) distinct from ("a", ["b.json"]).
        assert_ne!(share_hash("ab", &[]), share_hash("a", &[file("b.json", "")]));
        // Content boundaries matter too: one file with "xy" is not "x" then "y".
        assert_ne!(
            share_hash("P", &[file("a.json", "xy")]),
            share_hash("P", &[file("a.json", "x"), file("b.json", "y")])
        );
    }

    #[test]
    fn hash_is_64_lowercase_hex() {
        let hash = share_hash("P", &[file("a.json", "{}")]);
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }

    #[test]
    fn hex_encoding() {
        assert_eq!(to_hex(&[]), "");
        assert_eq!(to_hex(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
    }
}
