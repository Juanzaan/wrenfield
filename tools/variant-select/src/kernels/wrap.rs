//! Kernel: greedy word wrap to a column width.
//!
//! All three packers make the same decision (the longest run of words whose
//! visible width fits) but get there differently: re-measuring the candidate
//! line, carrying a running width, or binary-searching a prefix-sum array.
//! The stage search composes a splitter with a packer.

use crate::clock::Clock;
use crate::composite::{CompositeSpace, Stage};
use crate::harness::Harness;
use crate::kernels::{Kernel, KernelReport};
use crate::variant::{boxed, FixtureSet, Variant};

#[derive(Clone, Copy, Debug)]
pub struct WrapInput {
    pub text: &'static str,
    pub width: usize,
}

pub type WrapLines = Vec<&'static str>;

const TEXTS: [&str; 5] = [
    "the quick brown fox jumps over the lazy dog",
    "Lunar One HUD anchors clamp to the nearest corner",
    "Supercalifragilisticexpialidocious sits alone",
    "one two three four five six seven eight nine ten",
    "",
];

const WIDTHS: [usize; 3] = [10, 20, 40];

fn word_spans(text: &'static str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let start = index;
        while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index > start {
            spans.push((start, index));
        }
    }
    spans
}

fn visible_width(text: &str, span: (usize, usize)) -> usize {
    text[span.0..span.1].chars().count()
}

fn pack_greedy(text: &'static str, spans: &[(usize, usize)], width: usize) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    while start < spans.len() {
        let mut end = start + 1;
        while end < spans.len() {
            let candidate = &text[spans[start].0..spans[end].1];
            if candidate.chars().count() <= width {
                end += 1;
            } else {
                break;
            }
        }
        lines.push((spans[start].0, spans[end - 1].1));
        start = end;
    }
    lines
}

fn pack_incremental(text: &'static str, spans: &[(usize, usize)], width: usize) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    while start < spans.len() {
        let mut used = visible_width(text, spans[start]);
        let mut end = start + 1;
        while end < spans.len() {
            let word = visible_width(text, spans[end]);
            if used + 1 + word <= width {
                used += 1 + word;
                end += 1;
            } else {
                break;
            }
        }
        lines.push((spans[start].0, spans[end - 1].1));
        start = end;
    }
    lines
}

fn pack_binary(text: &'static str, spans: &[(usize, usize)], width: usize) -> Vec<(usize, usize)> {
    let widths: Vec<usize> = spans.iter().map(|&span| visible_width(text, span)).collect();
    let mut prefix = vec![0usize; widths.len() + 1];
    for (index, width) in widths.iter().enumerate() {
        prefix[index + 1] = prefix[index] + width;
    }

    let mut lines = Vec::new();
    let mut start = 0;
    while start < spans.len() {
        let mut low = start + 1;
        let mut high = spans.len();
        let mut best = start + 1;
        while low <= high {
            let mid = low + (high - low) / 2;
            let used = prefix[mid] - prefix[start] + (mid - start - 1);
            if used <= width {
                best = mid;
                low = mid + 1;
            } else {
                high = mid - 1;
            }
        }
        lines.push((spans[start].0, spans[best - 1].1));
        start = best;
    }
    lines
}

fn slice_lines(text: &'static str, lines: Vec<(usize, usize)>) -> WrapLines {
    lines
        .into_iter()
        .map(|(start, end)| &text[start..end])
        .collect()
}

fn reference(input: WrapInput) -> WrapLines {
    let spans = word_spans(input.text);
    slice_lines(input.text, pack_incremental(input.text, &spans, input.width))
}

pub fn fixtures() -> FixtureSet<WrapInput, WrapLines> {
    let mut set = FixtureSet::new("wrap");
    for text in TEXTS {
        for width in WIDTHS {
            let input = WrapInput { text, width };
            set.push(input, reference(input));
        }
    }
    set
}

pub fn variants() -> Vec<Box<dyn Variant<WrapInput, WrapLines>>> {
    vec![
        boxed("greedy", |input: &WrapInput| {
            let spans = word_spans(input.text);
            slice_lines(input.text, pack_greedy(input.text, &spans, input.width))
        }),
        boxed("incremental", |input: &WrapInput| {
            let spans = word_spans(input.text);
            slice_lines(input.text, pack_incremental(input.text, &spans, input.width))
        }),
        boxed("binary-prefix", |input: &WrapInput| {
            let spans = word_spans(input.text);
            slice_lines(input.text, pack_binary(input.text, &spans, input.width))
        }),
    ]
}

/// State shared between the composite stages.
pub struct WrapState {
    pub text: &'static str,
    pub spans: Vec<(usize, usize)>,
    pub lines: Vec<(usize, usize)>,
}

/// Split (2 options) x pack (3 options) = 6 stage combinations.
pub fn composite_space() -> CompositeSpace<WrapInput, WrapState, WrapLines> {
    CompositeSpace::new(
        "wrap",
        || WrapState {
            text: "",
            spans: Vec::new(),
            lines: Vec::new(),
        },
        |state| {
            let text = state.text;
            state.lines.iter().map(|&(start, end)| &text[start..end]).collect()
        },
    )
    .stage(
        Stage::new("split")
            .option("split-whitespace", |input: &WrapInput, state: &mut WrapState| {
                state.text = input.text;
                let base = input.text.as_ptr() as usize;
                state.spans = input
                    .text
                    .split_whitespace()
                    .map(|word| {
                        let start = word.as_ptr() as usize - base;
                        (start, start + word.len())
                    })
                    .collect();
            })
            .option("manual-scan", |input: &WrapInput, state: &mut WrapState| {
                state.text = input.text;
                state.spans = word_spans(input.text);
            }),
    )
    .stage(
        Stage::new("pack")
            .option("greedy", |input: &WrapInput, state: &mut WrapState| {
                let lines = pack_greedy(state.text, &state.spans, input.width);
                state.lines = lines;
            })
            .option("incremental", |input: &WrapInput, state: &mut WrapState| {
                let lines = pack_incremental(state.text, &state.spans, input.width);
                state.lines = lines;
            })
            .option("binary-prefix", |input: &WrapInput, state: &mut WrapState| {
                let lines = pack_binary(state.text, &state.spans, input.width);
                state.lines = lines;
            }),
    )
}

pub struct WrapKernel;

impl Kernel for WrapKernel {
    fn name(&self) -> &'static str {
        "word wrap"
    }

    fn run(&self, harness: &mut Harness<Box<dyn Clock>>) -> KernelReport {
        let fixtures = fixtures();
        let variants = variants();
        let evaluations = harness.evaluate(&variants, &fixtures);

        let mut notes = vec![format!(
            "{} text/width fixtures; ASCII, visible width = chars",
            fixtures.len()
        )];
        match composite_space().select(harness, &fixtures) {
            Ok(selection) => {
                if let Some(winner) = &selection.winner {
                    notes.push(format!(
                        "stage search: {} combinations, best split '{}' ({})",
                        selection.combinations, winner.plan, winner.score
                    ));
                }
                if let Some(runner_up) = selection.ranked.get(1) {
                    notes.push(format!(
                        "stage search runner-up: '{}' ({})",
                        runner_up.plan, runner_up.score
                    ));
                }
            }
            Err(error) => notes.push(format!("stage search skipped: {error}")),
        }

        KernelReport {
            kernel: self.name(),
            evaluations,
            notes,
        }
    }
}
