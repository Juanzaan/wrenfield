//! Kernel: display width of byte ranges in a string.
//!
//! The query carries a text and several char-boundary byte ranges; the output
//! is one width per range. Three strategies: match per char, an ASCII width
//! table, and a prefix-sum array that answers every range in O(1).

use crate::clock::Clock;
use crate::harness::Harness;
use crate::kernels::{Kernel, KernelReport};
use crate::variant::{FixtureSet, Variant};

#[derive(Clone, Copy, Debug)]
pub struct TextQuery {
    pub text: &'static str,
    pub ranges: &'static [(usize, usize)],
}

pub type TextWidths = Vec<usize>;

/// One width policy for every variant: combining marks 0, wide ranges 2,
/// controls 0, everything else 1.
pub fn char_width(c: char) -> usize {
    match c as u32 {
        0x0300..=0x036F => 0,
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1FAFF => 2,
        0x0000..=0x001F => 0,
        _ => 1,
    }
}

const SAMPLES: [&str; 5] = [
    "Mod Menu  Settings  Cosmetics  HUD  Friends  Servers",
    "FPS 240 | Ping 18ms | XYZ 128 64 -512",
    "Lunar \u{6708}\u{5149} HUD \u{1F300} sharp",
    "Cafe\u{301} na\u{EF}ve",
    "",
];

/// Split a text into `parts` ranges snapped to char boundaries.
fn split_ranges(text: &'static str, parts: usize) -> &'static [(usize, usize)] {
    let boundaries: Vec<usize> = std::iter::once(0)
        .chain(text.char_indices().map(|(index, c)| index + c.len_utf8()))
        .collect();
    let chars = boundaries.len() - 1;
    let per = (chars + parts - 1) / parts.max(1);

    let mut ranges = Vec::new();
    let mut start = 0;
    while start < chars {
        let end = (start + per).min(chars);
        ranges.push((boundaries[start], boundaries[end]));
        start = end;
    }
    Box::leak(ranges.into_boxed_slice())
}

pub fn fixtures() -> FixtureSet<TextQuery, TextWidths> {
    let mut set = FixtureSet::new("text-width");
    for text in SAMPLES {
        let ranges = split_ranges(text, 4);
        let query = TextQuery { text, ranges };
        let expected: TextWidths = ranges
            .iter()
            .map(|&(start, end)| text[start..end].chars().map(char_width).sum())
            .collect();
        set.push(query, expected);
    }
    set
}

struct PerChar;

impl Variant<TextQuery, TextWidths> for PerChar {
    fn name(&self) -> &'static str {
        "per-char loop"
    }

    fn run(&self, query: &TextQuery) -> TextWidths {
        query
            .ranges
            .iter()
            .map(|&(start, end)| query.text[start..end].chars().map(char_width).sum())
            .collect()
    }
}

/// ASCII widths in a dense table; only non-ASCII pays for the range match.
struct CachedTable {
    ascii: [u8; 128],
}

impl CachedTable {
    fn new() -> Self {
        let mut ascii = [1u8; 128];
        for (code, slot) in ascii.iter_mut().enumerate() {
            *slot = char_width(char::from_u32(code as u32).expect("ascii is valid")) as u8;
        }
        Self { ascii }
    }

    #[inline]
    fn width(&self, c: char) -> usize {
        let code = c as u32;
        if code < 128 {
            self.ascii[code as usize] as usize
        } else {
            char_width(c)
        }
    }
}

impl Variant<TextQuery, TextWidths> for CachedTable {
    fn name(&self) -> &'static str {
        "cached table"
    }

    fn run(&self, query: &TextQuery) -> TextWidths {
        query
            .ranges
            .iter()
            .map(|&(start, end)| query.text[start..end].chars().map(|c| self.width(c)).sum())
            .collect()
    }
}

/// Build one prefix array per text, then every range is a subtraction.
struct PrefixSums;

impl Variant<TextQuery, TextWidths> for PrefixSums {
    fn name(&self) -> &'static str {
        "prefix sums"
    }

    fn run(&self, query: &TextQuery) -> TextWidths {
        let mut prefix = vec![0usize; query.text.len() + 1];
        let mut running = 0usize;
        for (index, c) in query.text.char_indices() {
            for slot in &mut prefix[index..index + c.len_utf8()] {
                *slot = running;
            }
            running += char_width(c);
        }
        prefix[query.text.len()] = running;

        query
            .ranges
            .iter()
            .map(|&(start, end)| prefix[end] - prefix[start])
            .collect()
    }
}

pub fn variants() -> Vec<Box<dyn Variant<TextQuery, TextWidths>>> {
    vec![
        Box::new(PerChar),
        Box::new(CachedTable::new()),
        Box::new(PrefixSums),
    ]
}

pub struct TextWidthKernel;

impl Kernel for TextWidthKernel {
    fn name(&self) -> &'static str {
        "text width over ranges"
    }

    fn run(&self, harness: &mut Harness<Box<dyn Clock>>) -> KernelReport {
        let fixtures = fixtures();
        let variants = variants();
        let evaluations = harness.evaluate(&variants, &fixtures);
        let notes = vec![format!(
            "{} texts, 4 char-boundary ranges each; ASCII+CJK+combining width policy",
            fixtures.len()
        )];
        KernelReport {
            kernel: self.name(),
            evaluations,
            notes,
        }
    }
}
