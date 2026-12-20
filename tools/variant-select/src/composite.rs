//! Crossover: a variant assembled from one choice per stage.
//!
//! When the implementation space is a product of small decisions (how to
//! split, how to measure, how to pack), enumerating the combinations beats
//! arguing about them. The space is evaluated exhaustively while it is small
//! (64 combinations by default) and the best split is reported with its score.

use crate::clock::Clock;
use crate::harness::Harness;
use crate::variant::{FnVariant, Score, Variant};
use crate::FixtureSet;

use std::fmt;
use std::sync::Arc;

/// One implementation choice for one stage.
pub struct StageOption<I, S> {
    pub name: &'static str,
    apply_fn: Arc<dyn Fn(&I, &mut S)>,
}

impl<I, S> Clone for StageOption<I, S> {
    fn clone(&self) -> Self {
        Self {
            name: self.name,
            apply_fn: Arc::clone(&self.apply_fn),
        }
    }
}

impl<I, S> StageOption<I, S> {
    pub fn new(name: &'static str, apply: impl Fn(&I, &mut S) + 'static) -> Self {
        Self {
            name,
            apply_fn: Arc::new(apply),
        }
    }

    pub fn apply(&self, input: &I, state: &mut S) {
        (self.apply_fn)(input, state)
    }
}

/// A named decision point with its candidate choices.
pub struct Stage<I, S> {
    pub name: &'static str,
    pub options: Vec<StageOption<I, S>>,
}

impl<I, S> Clone for Stage<I, S> {
    fn clone(&self) -> Self {
        Self {
            name: self.name,
            options: self.options.clone(),
        }
    }
}

impl<I, S> Stage<I, S> {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            options: Vec::new(),
        }
    }

    pub fn option(mut self, name: &'static str, apply: impl Fn(&I, &mut S) + 'static) -> Self {
        self.options.push(StageOption::new(name, apply));
        self
    }
}

/// A ranked fully-qualified variant name and its score.
#[derive(Clone, Debug)]
pub struct PlanScore {
    pub plan: String,
    pub score: Score,
}

/// Result of an exhaustive stage search.
#[derive(Clone, Debug)]
pub struct CompositeSelection {
    /// Number of stage combinations evaluated.
    pub combinations: usize,
    /// Every plan, best first.
    pub ranked: Vec<PlanScore>,
    /// The best plan, when there is one.
    pub winner: Option<PlanScore>,
}

impl CompositeSelection {
    pub fn best_plan(&self) -> Option<&str> {
        self.winner.as_ref().map(|winner| winner.plan.as_str())
    }
}

/// The space refused the search because it would explode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompositeError {
    pub combinations: usize,
    pub max: usize,
}

impl fmt::Display for CompositeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} stage combinations exceed the limit of {} - narrow a stage",
            self.combinations, self.max
        )
    }
}

impl std::error::Error for CompositeError {}

/// A product of per-stage choices over a shared state type.
///
/// Each stage option sees the input and mutates the state; `finalize` turns
/// the state into the output. The same space yields both the individual
/// variants and the exhaustive search over them.
pub struct CompositeSpace<I, S, O> {
    name: &'static str,
    stages: Vec<Stage<I, S>>,
    make_state: Arc<dyn Fn() -> S>,
    finalize: Arc<dyn Fn(&mut S) -> O>,
    max_combinations: usize,
}

impl<I, S, O> CompositeSpace<I, S, O>
where
    I: 'static,
    S: 'static,
    O: 'static,
{
    pub fn new(
        name: &'static str,
        make_state: impl Fn() -> S + 'static,
        finalize: impl Fn(&mut S) -> O + 'static,
    ) -> Self {
        Self {
            name,
            stages: Vec::new(),
            make_state: Arc::new(make_state),
            finalize: Arc::new(finalize),
            max_combinations: 64,
        }
    }

    pub fn stage(mut self, stage: Stage<I, S>) -> Self {
        self.stages.push(stage);
        self
    }

    pub fn max_combinations(mut self, max: usize) -> Self {
        self.max_combinations = max;
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn stage_count(&self) -> usize {
        self.stages.len()
    }

    pub fn combinations(&self) -> usize {
        self.stages
            .iter()
            .fold(1usize, |acc, stage| acc.saturating_mul(stage.options.len()))
    }

    pub fn max(&self) -> usize {
        self.max_combinations
    }

    /// The fully-qualified plan name, e.g. `manual-scan+incremental`.
    pub fn plan_name(&self, choices: &[usize]) -> String {
        self.stages
            .iter()
            .zip(choices)
            .map(|(stage, &choice)| stage.options[choice].name)
            .collect::<Vec<_>>()
            .join("+")
    }

    /// Every stage combination, in mixed-radix order.
    pub fn plans(&self) -> Vec<Vec<usize>> {
        let mut plans = vec![Vec::new()];
        for stage in &self.stages {
            let mut next = Vec::with_capacity(plans.len() * stage.options.len());
            for prefix in &plans {
                for option in 0..stage.options.len() {
                    let mut plan = prefix.clone();
                    plan.push(option);
                    next.push(plan);
                }
            }
            plans = next;
        }
        plans
    }

    /// Materialise one variant per combination.
    ///
    /// Names are leaked to satisfy `Variant::name -> &'static str`; a harness
    /// process builds a bounded number of them and exits.
    pub fn variants(&self) -> Vec<Box<dyn Variant<I, O>>> {
        let mut variants = Vec::with_capacity(self.combinations());
        for choices in self.plans() {
            let name: &'static str = Box::leak(self.plan_name(&choices).into_boxed_str());
            let stages = self.stages.clone();
            let make_state = Arc::clone(&self.make_state);
            let finalize = Arc::clone(&self.finalize);
            let run = move |input: &I| {
                let mut state = make_state();
                for (stage, &choice) in stages.iter().zip(choices.iter()) {
                    stage.options[choice].apply(input, &mut state);
                }
                finalize(&mut state)
            };
            variants.push(Box::new(FnVariant::new(name, run)) as Box<dyn Variant<I, O>>);
        }
        variants
    }

    /// Evaluate every combination and rank them.
    ///
    /// Refuses to enumerate past [`CompositeSpace::max`].
    pub fn select<C: Clock>(
        &self,
        harness: &mut Harness<C>,
        fixtures: &FixtureSet<I, O>,
    ) -> Result<CompositeSelection, CompositeError>
    where
        O: PartialEq + fmt::Debug,
    {
        let combinations = self.combinations();
        if combinations > self.max_combinations {
            return Err(CompositeError {
                combinations,
                max: self.max_combinations,
            });
        }

        let variants = self.variants();
        let evaluations = harness.evaluate(&variants, fixtures);
        let ranked: Vec<PlanScore> = evaluations
            .into_iter()
            .map(|evaluation| PlanScore {
                plan: evaluation.name.to_string(),
                score: evaluation.score,
            })
            .collect();
        let winner = ranked.first().cloned();

        Ok(CompositeSelection {
            combinations,
            ranked,
            winner,
        })
    }
}
