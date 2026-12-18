//! Minimal jmh-free timing: calibrate to a target duration, warm up, then
//! report the median of N rounds.

use std::time::Instant;

pub const ROUNDS: usize = 9;
pub const WARMUP_ROUNDS: usize = 3;

#[derive(Debug, Clone, Copy)]
pub struct Measurement {
    /// Nanoseconds per call (median round).
    pub ns_per_call: f64,
    /// Calls per second, derived from the median.
    pub calls_per_sec: f64,
    /// XOR of every call's return value, so the optimiser cannot elide work.
    pub checksum: u64,
}

impl Measurement {
    pub fn per_element_ns(&self, elements: usize) -> f64 {
        self.ns_per_call / elements.max(1) as f64
    }
}

/// Run `f` until it is warm, then measure. `f` must return a value that
/// depends on its output; the checksum threads it back to the caller.
pub fn measure(target_ns: u64, mut f: impl FnMut() -> u64) -> Measurement {
    // Warm the call site, then calibrate on a batch: a single cold call would
    // size the rounds wrong.
    let mut checksum = 0u64;
    for _ in 0..16 {
        checksum ^= f();
    }
    let start = Instant::now();
    for _ in 0..16 {
        checksum ^= f();
    }
    let batch = start.elapsed().as_nanos().max(1) as u64;
    let iters = (target_ns.saturating_mul(16) / batch).clamp(4, 10_000_000);

    for _ in 0..WARMUP_ROUNDS {
        for _ in 0..iters {
            checksum ^= f();
        }
    }

    let mut samples = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        let start = Instant::now();
        for _ in 0..iters {
            checksum ^= f();
        }
        samples.push(start.elapsed().as_nanos() as f64 / iters as f64);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite timings"));

    let ns_per_call = samples[ROUNDS / 2];
    Measurement {
        ns_per_call,
        calls_per_sec: 1e9 / ns_per_call.max(1e-9),
        checksum,
    }
}

/// Format a row of the results table.
pub fn row(kernel: &str, size: &str, m: &Measurement, elements: usize) -> String {
    format!(
        "| {kernel} | {size} | {:>12.0} | {:>10.1} | {:>10.1} |",
        m.calls_per_sec,
        m.ns_per_call,
        elements as f64 / m.ns_per_call * 1e3
    )
}

pub const TABLE_HEADER: &str = "| kernel | size | calls/sec | ns/call | Melem/s |\n|---|---:|---:|---:|---:|";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_a_known_body() {
        let mut x = 0u64;
        let m = measure(2_000_000, || {
            x = x.wrapping_add(1);
            std::hint::black_box(x)
        });
        assert!(m.ns_per_call.is_finite() && m.ns_per_call > 0.0);
        assert!(m.calls_per_sec > 0.0);
    }
}
