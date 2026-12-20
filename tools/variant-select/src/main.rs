//! Selection table for the seeded kernels, printed one kernel at a time.

use variant_select::alloc_count::CountingAllocator;
use variant_select::clock::{Clock, StdClock};
use variant_select::harness::Harness;
use variant_select::kernels::{self, KernelReport};

// Opt-in allocation accounting; without it `peak B` would be zeros.
#[global_allocator]
static ALLOC: CountingAllocator = CountingAllocator::new();

fn main() {
    let clock: Box<dyn Clock> = Box::new(StdClock::new());
    let mut harness = Harness::new(clock)
        .with_warmup(3)
        .with_samples(21)
        .with_batch(256);

    for kernel in kernels::all() {
        let report = kernel.run(&mut harness);
        print_report(&report);
    }
}

fn print_report(report: &KernelReport) {
    let frontier = report.frontier();

    println!();
    println!("== {} ==", report.kernel);
    println!(
        "{:>3}  {:<22} {:>9} {:>12} {:>12} {:>10} {:>7}  {}",
        "#", "variant", "correct", "median ns", "p95 ns", "peak B", "panics", "pareto"
    );
    for (index, evaluation) in report.evaluations.iter().enumerate() {
        let score = &evaluation.score;
        println!(
            "{:>3}  {:<22} {:>9} {:>12} {:>12} {:>10} {:>7}  {}",
            index + 1,
            evaluation.name,
            format!("{}/{}", score.correctness, score.total),
            score.median_ns,
            score.p95_ns,
            score.peak_alloc,
            score.panics,
            if frontier.contains(&index) { "*" } else { "" }
        );
    }
    if let Some(winner) = report.winner() {
        println!("winner: {} ({})", winner.name, winner.score);
    }
    for note in &report.notes {
        println!("note: {note}");
    }
}
