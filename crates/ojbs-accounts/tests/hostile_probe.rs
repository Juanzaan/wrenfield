//! Adversarial probes: hostile text must produce errors or defaults, never panics.

use ojbs_accounts::cookie::{decode_bytes, parse_records, parse_text};
use ojbs_accounts::jwt::{format_iso8601, parse_iso8601};
use ojbs_accounts::redact::redact;
use ojbs_accounts::skins::parse_profile_textures;
use ojbs_accounts::token::canonical_uuid;

fn xorshift(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn random_text(seed: &mut u64, max_len: usize) -> String {
    const ALPHABET: &[char] = &[
        'a', 'Z', '0', '9', '-', ':', ';', '=', '.', '\t', '\n', ' ', '"', '\'',
        'é', '€', '🎮', '%', '+', '/', '#', 'M', 'C', '\\', '{', '}', '§', '\u{feff}',
    ];
    let len = (xorshift(seed) as usize) % max_len;
    (0..len).map(|_| ALPHABET[(xorshift(seed) as usize) % ALPHABET.len()]).collect()
}

#[test]
fn random_text_never_panics_in_parsers() {
    let mut seed = 0x1234_5678_9abc_def0u64;
    for _ in 0..20_000 {
        let text = random_text(&mut seed, 48);
        let _ = parse_text(&text);
        let _ = parse_records(&text);
        let _ = redact(&text);
        let _ = parse_iso8601(&text);
        let _ = canonical_uuid(&text);
        let _ = parse_profile_textures(&text);
        let bytes = text.as_bytes();
        let _ = decode_bytes(bytes);
        let _ = decode_bytes(&{
            let (a, b) = (xorshift(&mut seed), xorshift(&mut seed));
            [a as u8, b as u8, 0, 1, 2]
        });
    }
}

#[test]
fn iso8601_round_trips_across_the_representable_range() {
    // A stride that is not a day multiple samples every time of day and every
    // calendar shape (leap years, month lengths) up to year 9999.
    let mut t = 0u64;
    while t < 253_402_300_799 {
        let text = format_iso8601(t);
        assert_eq!(parse_iso8601(&text), Some(t), "{t} {text}");
        t += 86_400 * 97 + 3_599;
    }
}
