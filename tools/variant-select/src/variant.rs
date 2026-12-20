//! The three nouns the harness works with: a variant, a fixture set, a score.

use std::fmt;
use std::marker::PhantomData;

/// One competing implementation of a kernel.
pub trait Variant<I, O> {
    /// Stable name shown in the selection table.
    fn name(&self) -> &'static str;
    /// Run the implementation on one input.
    fn run(&self, input: &I) -> O;
}

/// A [`Variant`] built from a closure.
pub struct FnVariant<I, O, F> {
    name: &'static str,
    f: F,
    _marker: PhantomData<fn(&I) -> O>,
}

impl<I, O, F> FnVariant<I, O, F>
where
    F: Fn(&I) -> O,
{
    pub fn new(name: &'static str, f: F) -> Self {
        Self {
            name,
            f,
            _marker: PhantomData,
        }
    }
}

impl<I, O, F> Variant<I, O> for FnVariant<I, O, F>
where
    F: Fn(&I) -> O,
{
    fn name(&self) -> &'static str {
        self.name
    }

    fn run(&self, input: &I) -> O {
        (self.f)(input)
    }
}

/// Box a closure as a [`Variant`].
pub fn boxed<I, O, F>(name: &'static str, f: F) -> Box<dyn Variant<I, O>>
where
    I: 'static,
    O: 'static,
    F: Fn(&I) -> O + 'static,
{
    Box::new(FnVariant::new(name, f))
}

/// One input and the output a correct implementation must produce.
pub struct Fixture<I, O> {
    pub input: I,
    pub expected: O,
}

impl<I, O> Fixture<I, O> {
    pub fn new(input: I, expected: O) -> Self {
        Self { input, expected }
    }
}

/// A named collection of fixtures: the parity contract for a kernel.
pub struct FixtureSet<I, O> {
    name: &'static str,
    fixtures: Vec<Fixture<I, O>>,
}

impl<I, O> FixtureSet<I, O> {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            fixtures: Vec::new(),
        }
    }

    pub fn push(&mut self, input: I, expected: O) -> &mut Self {
        self.fixtures.push(Fixture::new(input, expected));
        self
    }

    pub fn extend(&mut self, fixtures: impl IntoIterator<Item = Fixture<I, O>>) -> &mut Self {
        self.fixtures.extend(fixtures);
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn len(&self) -> usize {
        self.fixtures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fixtures.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Fixture<I, O>> {
        self.fixtures.get(index)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Fixture<I, O>> {
        self.fixtures.iter()
    }
}

impl<I, O> std::ops::Index<usize> for FixtureSet<I, O> {
    type Output = Fixture<I, O>;

    fn index(&self, index: usize) -> &Self::Output {
        &self.fixtures[index]
    }
}

/// What one variant cost on one fixture set.
///
/// Ranking order is correctness first, then median latency, then peak
/// allocation, then p95, then panics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    /// Fixtures that matched the expected output.
    pub correctness: usize,
    /// Fixtures attempted.
    pub total: usize,
    /// Median latency over all timed samples.
    pub median_ns: u128,
    /// 95th percentile latency over all timed samples.
    pub p95_ns: u128,
    /// Peak live bytes observed while the fixture set ran, when a
    /// [`crate::alloc_count::CountingAllocator`] is installed.
    pub peak_alloc: usize,
    /// Fixtures that panicked.
    pub panics: usize,
}

impl Score {
    pub fn all_correct(&self) -> bool {
        self.correctness == self.total && self.panics == 0
    }

    /// The selection order: correctness, latency, allocation, tail latency, panics.
    pub fn cmp_rank(&self, other: &Self) -> std::cmp::Ordering {
        other
            .correctness
            .cmp(&self.correctness)
            .then(self.median_ns.cmp(&other.median_ns))
            .then(self.peak_alloc.cmp(&other.peak_alloc))
            .then(self.p95_ns.cmp(&other.p95_ns))
            .then(self.panics.cmp(&other.panics))
    }

    /// True when this score is not worse on every axis and better on at least one.
    pub fn dominates(&self, other: &Self) -> bool {
        let not_worse = self.correctness >= other.correctness
            && self.median_ns <= other.median_ns
            && self.p95_ns <= other.p95_ns
            && self.peak_alloc <= other.peak_alloc
            && self.panics <= other.panics;
        let strictly_better = self.correctness > other.correctness
            || self.median_ns < other.median_ns
            || self.p95_ns < other.p95_ns
            || self.peak_alloc < other.peak_alloc
            || self.panics < other.panics;
        not_worse && strictly_better
    }
}

impl fmt::Display for Score {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}/{} correct, median {} ns, p95 {} ns, peak {} B, {} panic(s)",
            self.correctness,
            self.total,
            self.median_ns,
            self.p95_ns,
            self.peak_alloc,
            self.panics
        )
    }
}
