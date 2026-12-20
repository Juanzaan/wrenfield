//! Evaluates variants against fixtures and ranks them by evidence.

use crate::alloc_count;
use crate::clock::Clock;
use crate::pareto::pareto_indices;
use crate::variant::{FixtureSet, Score, Variant};

use std::any::Any;
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Why one fixture did not pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// The variant returned an output that is not the expected one.
    Mismatch { expected: String, actual: String },
    /// The variant panicked; the message is what the panic payload carried.
    Panic { message: String },
}

/// One failed fixture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub fixture: usize,
    pub kind: FailureKind,
}

/// A variant's full result: score plus the fixtures it failed and why.
#[derive(Clone, Debug)]
pub struct Evaluation {
    pub name: &'static str,
    pub score: Score,
    pub failures: Vec<Failure>,
}

impl Evaluation {
    pub fn passed(&self) -> bool {
        self.score.all_correct()
    }
}

impl fmt::Display for Evaluation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.score)
    }
}

/// Runs variants, catches panics, times them and ranks them.
///
/// `evaluate` is generic over the clock `C`; the binary uses [`crate::clock::StdClock`]
/// and tests inject [`crate::clock::ManualClock`] or [`crate::clock::ScriptedClock`].
pub struct Harness<C: Clock> {
    clock: C,
    warmup: usize,
    samples: usize,
    batch: usize,
}

impl<C: Clock> Harness<C> {
    pub fn new(clock: C) -> Self {
        Self {
            clock,
            warmup: 2,
            samples: 9,
            batch: 1,
        }
    }

    pub fn with_warmup(mut self, warmup: usize) -> Self {
        self.warmup = warmup;
        self
    }

    pub fn with_samples(mut self, samples: usize) -> Self {
        assert!(samples > 0, "need at least one sample");
        self.samples = samples;
        self
    }

    /// Runs per timed sample. The reported latency is the sample duration
    /// divided by this, so a kernel shorter than the clock's resolution still
    /// produces a real number. Defaults to 1.
    pub fn with_batch(mut self, batch: usize) -> Self {
        assert!(batch > 0, "batch must be at least one run");
        self.batch = batch;
        self
    }

    pub fn clock(&self) -> &C {
        &self.clock
    }

    pub fn clock_mut(&mut self) -> &mut C {
        &mut self.clock
    }

    pub fn warmup(&self) -> usize {
        self.warmup
    }

    pub fn samples(&self) -> usize {
        self.samples
    }

    pub fn batch(&self) -> usize {
        self.batch
    }

    /// Run every variant on every fixture, then rank the results.
    ///
    /// Each fixture is run `samples` times (each sample `batch` runs) after
    /// `warmup` untimed passes. A panic is isolated with `catch_unwind`: it
    /// becomes a counted failure and the other fixtures and variants keep
    /// running.
    pub fn evaluate<I, O>(
        &mut self,
        variants: &[Box<dyn Variant<I, O>>],
        fixtures: &FixtureSet<I, O>,
    ) -> Vec<Evaluation>
    where
        O: PartialEq + fmt::Debug,
    {
        let mut evaluations = Vec::with_capacity(variants.len());

        for variant in variants {
            let mut failures = Vec::new();
            let mut correctness = 0usize;
            let mut panics = 0usize;

            for (index, fixture) in fixtures.iter().enumerate() {
                match catch_unwind(AssertUnwindSafe(|| variant.run(&fixture.input))) {
                    Ok(output) if output == fixture.expected => correctness += 1,
                    Ok(output) => failures.push(Failure {
                        fixture: index,
                        kind: FailureKind::Mismatch {
                            expected: format!("{:?}", fixture.expected),
                            actual: format!("{:?}", output),
                        },
                    }),
                    Err(payload) => {
                        panics += 1;
                        failures.push(Failure {
                            fixture: index,
                            kind: FailureKind::Panic {
                                message: panic_message(payload),
                            },
                        });
                    }
                }
            }

            let mut durations = Vec::with_capacity(fixtures.len() * self.samples);
            for fixture in fixtures.iter() {
                for _ in 0..self.warmup.saturating_mul(self.batch) {
                    let _ = catch_unwind(AssertUnwindSafe(|| variant.run(&fixture.input)));
                }
                for _ in 0..self.samples {
                    let start = self.clock.now_ns();
                    let mut panicked = false;
                    for _ in 0..self.batch {
                        if catch_unwind(AssertUnwindSafe(|| variant.run(&fixture.input))).is_err() {
                            panicked = true;
                            break;
                        }
                    }
                    let end = self.clock.now_ns();
                    if panicked {
                        break;
                    }
                    durations.push(end.saturating_sub(start) / self.batch as u128);
                }
            }

            // Peak allocation over one full pass. Meaningful only when the
            // binary installed a CountingAllocator; otherwise this stays zero.
            alloc_count::reset();
            for fixture in fixtures.iter() {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    let output = variant.run(&fixture.input);
                    std::hint::black_box(&output);
                }));
            }
            let peak_alloc = alloc_count::stats().peak;

            let mut sorted = durations;
            let score = Score {
                correctness,
                total: fixtures.len(),
                median_ns: median(&mut sorted),
                p95_ns: p95(&mut sorted),
                peak_alloc,
                panics,
            };

            evaluations.push(Evaluation {
                name: variant.name(),
                score,
                failures,
            });
        }

        rank(&mut evaluations);
        evaluations
    }
}

/// Sort evaluations by the selection order, with the variant name as the
/// deterministic tie-break.
pub fn rank(evaluations: &mut [Evaluation]) {
    evaluations.sort_by(|a, b| a.score.cmp_rank(&b.score).then_with(|| a.name.cmp(b.name)));
}

/// The first evaluation of a ranked list.
pub fn winner(evaluations: &[Evaluation]) -> Option<&Evaluation> {
    evaluations.first()
}

/// Indices of the non-dominated evaluations, in ranked order.
pub fn pareto_frontier(evaluations: &[Evaluation]) -> Vec<usize> {
    let scores: Vec<Score> = evaluations.iter().map(|e| e.score).collect();
    pareto_indices(&scores)
}

/// Median of the values, sorting in place. Zero for an empty slice.
pub fn median(values: &mut [u128]) -> u128 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2
    }
}

/// 95th percentile (nearest rank) of the values, sorting in place.
pub fn p95(values: &mut [u128]) -> u128 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let n = values.len();
    let rank = ((n as u128 * 95 + 99) / 100) as usize;
    values[rank.saturating_sub(1).min(n - 1)]
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "<non-string panic payload>".to_string()
    }
}
