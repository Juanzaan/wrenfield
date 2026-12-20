//! Seeded kernels: colour conversion, text measurement, word wrapping.

pub mod hsb;
pub mod text_width;
pub mod wrap;

use crate::clock::Clock;
use crate::harness::{Evaluation, Harness};
use crate::pareto::pareto_indices;

/// What one kernel run produced.
pub struct KernelReport {
    pub kernel: &'static str,
    /// Ranked best first.
    pub evaluations: Vec<Evaluation>,
    /// Extra evidence: stage-search winner, fixture counts, parity notes.
    pub notes: Vec<String>,
}

impl KernelReport {
    pub fn winner(&self) -> Option<&Evaluation> {
        self.evaluations.first()
    }

    /// Indices into `evaluations` of the non-dominated variants.
    pub fn frontier(&self) -> Vec<usize> {
        let scores: Vec<_> = self.evaluations.iter().map(|evaluation| evaluation.score).collect();
        pareto_indices(&scores)
    }
}

/// A seeded kernel that knows how to run its own selection.
pub trait Kernel {
    fn name(&self) -> &'static str;
    fn run(&self, harness: &mut Harness<Box<dyn Clock>>) -> KernelReport;
}

/// Every seeded kernel, in report order.
pub fn all() -> Vec<Box<dyn Kernel>> {
    vec![
        Box::new(hsb::HsbKernel),
        Box::new(text_width::TextWidthKernel),
        Box::new(wrap::WrapKernel),
    ]
}
