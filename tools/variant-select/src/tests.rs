//! Harness behaviour pinned without a wall clock.

use crate::clock::{ManualClock, ScriptedClock};
use crate::composite::{CompositeError, CompositeSpace, Stage};
use crate::harness::{median, p95, FailureKind, Harness};
use crate::kernels;
use crate::pareto::pareto_indices;
use crate::variant::{boxed, FixtureSet, Score};

fn u32_fixtures() -> FixtureSet<u32, u32> {
    let mut fixtures = FixtureSet::new("squares");
    for input in [2u32, 3, 4] {
        fixtures.push(input, input * input);
    }
    fixtures
}

#[test]
fn score_ranks_correctness_then_latency_then_allocation() {
    let correct_fast = Score {
        correctness: 10,
        total: 10,
        median_ns: 10,
        p95_ns: 12,
        peak_alloc: 100,
        panics: 0,
    };
    let correct_slow = Score {
        correctness: 10,
        total: 10,
        median_ns: 20,
        p95_ns: 21,
        peak_alloc: 10,
        panics: 0,
    };
    let correct_lean = Score {
        correctness: 10,
        total: 10,
        median_ns: 10,
        p95_ns: 15,
        peak_alloc: 1,
        panics: 0,
    };
    let wrong_fast = Score {
        correctness: 9,
        total: 10,
        median_ns: 1,
        p95_ns: 1,
        peak_alloc: 1,
        panics: 0,
    };

    let mut scores = vec![wrong_fast, correct_slow, correct_fast, correct_lean];
    scores.sort_by(Score::cmp_rank);

    assert_eq!(scores[0], correct_lean, "same correctness and latency: fewer bytes wins");
    assert_eq!(scores[1], correct_fast);
    assert_eq!(scores[2], correct_slow, "latency beats allocation");
    assert_eq!(scores[3], wrong_fast, "correctness beats speed");
}

#[test]
fn harness_orders_by_correctness_before_speed() {
    let fixtures = u32_fixtures();
    let variants = vec![
        boxed("fast-but-wrong", |input: &u32| input + 1),
        boxed("slow-but-correct", |input: &u32| input * input),
    ];

    // One tick per measured sample, six samples per variant (3 fixtures x 2).
    let ticks = [1u128; 6].into_iter().chain([100u128; 6]);
    let mut harness = Harness::new(ScriptedClock::from_ticks(ticks))
        .with_warmup(1)
        .with_samples(2);

    let evaluations = harness.evaluate(&variants, &fixtures);

    assert_eq!(evaluations[0].name, "slow-but-correct");
    assert_eq!(evaluations[0].score.correctness, 3);
    assert_eq!(evaluations[0].score.median_ns, 100);
    assert_eq!(evaluations[1].name, "fast-but-wrong");
    assert_eq!(evaluations[1].score.correctness, 0);
    assert_eq!(evaluations[1].score.median_ns, 1);
}

#[test]
fn timing_is_deterministic_with_an_injected_clock() {
    fn run() -> Vec<(&'static str, u128, u128)> {
        let fixtures = u32_fixtures();
        let variants = vec![
            boxed("a", |input: &u32| input * input),
            boxed("b", |input: &u32| input.wrapping_mul(*input)),
        ];
        let ticks = [4u128, 8, 4, 8, 4, 8, 40, 40, 40, 40, 40, 40];
        let mut harness = Harness::new(ScriptedClock::from_ticks(ticks))
            .with_warmup(0)
            .with_samples(2);
        harness
            .evaluate(&variants, &fixtures)
            .into_iter()
            .map(|evaluation| (evaluation.name, evaluation.score.median_ns, evaluation.score.p95_ns))
            .collect()
    }

    let first = run();
    let second = run();
    assert_eq!(first, second, "same script, same table");
    assert_eq!(first[0], ("a", 6, 8));
    assert_eq!(first[1], ("b", 40, 40));
}

#[test]
fn panic_is_isolated_and_counted() {
    let mut fixtures = FixtureSet::new("squares");
    for input in [1u32, 2, 3] {
        fixtures.push(input, input * input);
    }
    let variants = vec![
        boxed("panics-on-two", |input: &u32| {
            if *input == 2 {
                panic!("boom");
            }
            input * input
        }),
        boxed("clean", |input: &u32| input * input),
    ];

    let mut harness = Harness::new(ManualClock::operation_counts())
        .with_warmup(1)
        .with_samples(2);
    let evaluations = harness.evaluate(&variants, &fixtures);

    let panicking = evaluations
        .iter()
        .find(|evaluation| evaluation.name == "panics-on-two")
        .expect("panicking variant is still reported");
    assert_eq!(panicking.score.panics, 1);
    assert_eq!(panicking.score.correctness, 2);
    assert_eq!(panicking.score.total, 3);
    assert!(panicking
        .failures
        .iter()
        .any(|failure| matches!(failure.kind, FailureKind::Panic { .. })));

    let clean = evaluations
        .iter()
        .find(|evaluation| evaluation.name == "clean")
        .expect("the other variant keeps running");
    assert_eq!(clean.score.correctness, 3);
    assert_eq!(clean.score.panics, 0);
    assert!(clean.failures.is_empty());
}

#[test]
fn mismatch_is_reported_with_both_values() {
    let fixtures = u32_fixtures();
    let variants = vec![boxed("off-by-one", |input: &u32| input * input + 1)];
    let mut harness = Harness::new(ManualClock::operation_counts()).with_samples(1);
    let evaluations = harness.evaluate(&variants, &fixtures);

    assert_eq!(evaluations[0].score.correctness, 0);
    assert_eq!(evaluations[0].failures.len(), 3);
    match &evaluations[0].failures[0].kind {
        FailureKind::Mismatch { expected, actual } => {
            assert_eq!(expected, "4");
            assert_eq!(actual, "5");
        }
        other => panic!("expected a mismatch, got {other:?}"),
    }
}

#[test]
fn pareto_frontier_keeps_tradeoffs_and_drops_dominated() {
    let balanced = Score {
        correctness: 10,
        total: 10,
        median_ns: 100,
        p95_ns: 120,
        peak_alloc: 10,
        panics: 0,
    };
    let quick = Score {
        correctness: 10,
        total: 10,
        median_ns: 50,
        p95_ns: 90,
        peak_alloc: 20,
        panics: 0,
    };
    let dominated = Score {
        correctness: 10,
        total: 10,
        median_ns: 150,
        p95_ns: 200,
        peak_alloc: 30,
        panics: 0,
    };
    let wrong_but_fast = Score {
        correctness: 9,
        total: 10,
        median_ns: 1,
        p95_ns: 1,
        peak_alloc: 1,
        panics: 0,
    };

    let scores = [balanced, quick, dominated];
    assert_eq!(pareto_indices(&scores), vec![0, 1]);

    // Correctness is an axis too: a fast but wrong variant is a trade-off,
    // not a dominated point.
    assert_eq!(
        pareto_indices(&[balanced, quick, wrong_but_fast]),
        vec![0, 1, 2]
    );
}

#[test]
fn stage_search_picks_the_best_split() {
    struct State {
        value: i64,
    }

    let space: CompositeSpace<i64, State, i64> = CompositeSpace::new(
        "toy",
        || State { value: 0 },
        |state| state.value,
    )
    .stage(
        Stage::new("add")
            .option("plus-one", |_: &i64, state: &mut State| state.value += 1)
            .option("plus-ten", |_: &i64, state: &mut State| state.value += 10),
    )
    .stage(
        Stage::new("scale")
            .option("double", |_: &i64, state: &mut State| state.value *= 2)
            .option("identity", |_: &i64, _: &mut State| {}),
    );

    assert_eq!(space.combinations(), 4);
    assert_eq!(space.plans().len(), 4);

    let mut fixtures = FixtureSet::new("toy");
    fixtures.push(0, 20);

    let mut harness = Harness::new(ManualClock::operation_counts()).with_samples(1);
    let selection = space.select(&mut harness, &fixtures).expect("space is small");

    assert_eq!(selection.combinations, 4);
    assert_eq!(selection.ranked.len(), 4);
    assert_eq!(selection.best_plan(), Some("plus-ten+double"));
    assert_eq!(selection.winner.as_ref().unwrap().score.correctness, 1);
}

#[test]
fn stage_search_refuses_to_explode() {
    struct State;
    let space: CompositeSpace<(), State, ()> = CompositeSpace::new("toy", || State, |_| ())
        .stage(
            Stage::new("a")
                .option("a1", |_: &(), _: &mut State| {})
                .option("a2", |_: &(), _: &mut State| {})
                .option("a3", |_: &(), _: &mut State| {}),
        )
        .max_combinations(2);

    let fixtures: FixtureSet<(), ()> = FixtureSet::new("empty");
    let mut harness = Harness::new(ManualClock::operation_counts()).with_samples(1);
    let error = space
        .select(&mut harness, &fixtures)
        .expect_err("3 combinations do not fit in a limit of 2");

    assert_eq!(error, CompositeError { combinations: 3, max: 2 });
    assert!(error.to_string().contains("exceed the limit"));
}

#[test]
fn peak_allocation_is_observed_when_the_allocator_is_installed() {
    let mut fixtures = FixtureSet::new("alloc");
    fixtures.push(0usize, 4096);

    let variants = vec![boxed("allocates-4k", |_input: &usize| vec![0u8; 4096].len())];
    let mut harness = Harness::new(ManualClock::operation_counts()).with_samples(1);
    let evaluations = harness.evaluate(&variants, &fixtures);

    assert_eq!(evaluations[0].score.correctness, 1);
    assert!(
        evaluations[0].score.peak_alloc >= 4096,
        "peak was {} bytes",
        evaluations[0].score.peak_alloc
    );
}

#[test]
fn batch_divides_the_sample_duration() {
    let mut fixtures = FixtureSet::new("one");
    fixtures.push(2u32, 4);
    let variants = vec![boxed("square", |input: &u32| input * input)];
    let mut harness = Harness::new(ScriptedClock::from_ticks([40u128]))
        .with_warmup(0)
        .with_samples(1)
        .with_batch(4);

    let evaluations = harness.evaluate(&variants, &fixtures);
    assert_eq!(evaluations[0].score.median_ns, 10);
}

#[test]
fn summaries() {
    let mut odd = [3u128, 1, 2];
    assert_eq!(median(&mut odd), 2);
    let mut even = [4u128, 1, 3, 2];
    assert_eq!(median(&mut even), 2);

    let mut values: Vec<u128> = (1..=100).collect();
    assert_eq!(p95(&mut values), 95);
    assert_eq!(p95(&mut [7]), 7);
    assert_eq!(median(&mut []), 0);
}

#[test]
fn seeded_kernels_pass_parity() {
    let clock: Box<dyn crate::Clock> = Box::new(ManualClock::operation_counts());
    let mut harness = Harness::new(clock).with_warmup(0).with_samples(1);

    for kernel in kernels::all() {
        let report = kernel.run(&mut harness);
        assert!(
            !report.evaluations.is_empty(),
            "{} produced no variants",
            report.kernel
        );
        for evaluation in &report.evaluations {
            assert!(
                evaluation.passed(),
                "{}: {} failed {:?}",
                report.kernel,
                evaluation.name,
                evaluation.failures
            );
        }
    }
}

#[test]
fn empty_fixture_set_scores_zero_without_panicking() {
    let fixtures: FixtureSet<u32, u32> = FixtureSet::new("empty");
    let variants = vec![boxed("anything", |input: &u32| *input)];
    let mut harness = Harness::new(ManualClock::operation_counts()).with_samples(1);
    let evaluations = harness.evaluate(&variants, &fixtures);

    assert_eq!(evaluations[0].score.total, 0);
    assert_eq!(evaluations[0].score.median_ns, 0);
    assert_eq!(evaluations[0].score.p95_ns, 0);
    assert!(evaluations[0].passed());
}
