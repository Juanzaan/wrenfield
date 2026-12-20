//! Natural selection for kernel implementations.
//!
//! Several implementations of the same kernel (a Lunar-style one, a
//! OneClient-style one, ours) compete on the same fixtures. The harness
//! measures each one, ranks by evidence, and reports a Pareto frontier so a
//! trade-off is visible instead of being averaged away.
//!
//! # The nouns
//!
//! - [`Variant`] - one implementation of a kernel: a name and `run(&input) -> output`.
//! - [`FixtureSet`] - inputs plus the expected output for each input (parity).
//! - [`Score`] - correctness, median/p95 latency, peak allocation, panics.
//! - [`Harness`] - runs every variant on every fixture and ranks the results.
//! - [`CompositeSpace`] - a variant assembled from per-stage choices, with an
//!   exhaustive search over the stage combinations when the space is small.
//!
//! # Adding a kernel
//!
//! 1. Make a module under `src/kernels/` (see `hsb.rs`, `text_width.rs`, `wrap.rs`).
//! 2. Define the input and output types. Both need to be comparable
//!    (`O: PartialEq + Debug` for the harness) and `'static` for the composite search.
//! 3. Implement `fn fixtures() -> FixtureSet<I, O>` and
//!    `fn variants() -> Vec<Box<dyn Variant<I, O>>>`.
//! 4. Implement [`kernels::Kernel`] with a `run` that calls `harness.evaluate(...)`
//!    and returns a [`kernels::KernelReport`].
//! 5. Register it in `kernels::all()`.
//!
//! # Adding a variant
//!
//! ```ignore
//! let fast = variant_select::variant::boxed("fixed-point", |input: &Hsb| {
//!     convert_fixed(input)
//! });
//! ```
//!
//! A variant that needs state (a lookup table, a cache) implements [`Variant`]
//! directly on a struct and does the state setup in its constructor.
//!
//! # Adding a fixture
//!
//! ```ignore
//! let mut fixtures = FixtureSet::new("hsb");
//! fixtures.push(Hsb { h: 30.0, s: 0.5, b: 1.0 }, Rgb { r: 255, g: 128, b: 128 });
//! ```
//!
//! Fixtures should stay in the domain where the expected output is exact:
//! dyadic floats, char-boundary byte ranges, ASCII wrap text. A fixture the
//! oracle cannot state exactly is a fixture that measures rounding, not the
//! kernel.
//!
//! # Running
//!
//! ```text
//! cargo run -p variant-select --release --offline
//! cargo test -p variant-select --offline
//! ```
//!
//! # Deterministic timing
//!
//! The clock is injectable: [`Harness`] is generic over [`Clock`]. The binary
//! uses [`StdClock`]; tests use [`ManualClock`] or [`ScriptedClock`], so a
//! ranking test can encode operation counts as ticks and never depend on the
//! machine's wall clock.

pub mod alloc_count;
pub mod clock;
pub mod composite;
pub mod harness;
pub mod kernels;
pub mod pareto;
pub mod variant;

pub use clock::{Clock, ManualClock, ScriptedClock, StdClock};
pub use composite::{CompositeSelection, CompositeSpace, PlanScore, Stage, StageOption};
pub use harness::{rank, winner, Evaluation, Failure, FailureKind, Harness};
pub use pareto::pareto_indices;
pub use variant::{boxed, FnVariant, Fixture, FixtureSet, Score, Variant};

#[cfg(test)]
#[global_allocator]
static TEST_ALLOC: alloc_count::CountingAllocator = alloc_count::CountingAllocator::new();

#[cfg(test)]
mod tests;
