use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::ap::{AuditTrace, Feedback, TeacherMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CountAction {
    Add,
    Remove,
}

pub const COUNT_ACTIONS: [CountAction; 2] = [CountAction::Add, CountAction::Remove];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountState {
    pub id: String,
    pub object_count: u8,
    pub target_count: u8,
}

#[derive(Debug, Clone)]
pub struct CountLoopWorld {
    train_states: Vec<CountState>,
    holdout_states: Vec<CountState>,
    examiner: CountLoopExaminer,
}

impl CountLoopWorld {
    pub fn canonical() -> Self {
        Self {
            train_states: vec![
                CountState::new("T00", 0, 1),
                CountState::new("T01", 1, 2),
                CountState::new("T02", 3, 2),
                CountState::new("T03", 4, 3),
                CountState::new("T04", 2, 3),
                CountState::new("T05", 5, 4),
            ],
            holdout_states: vec![
                CountState::new("H00", 2, 1),
                CountState::new("H01", 3, 4),
                CountState::new("H02", 4, 5),
                CountState::new("H03", 1, 0),
            ],
            examiner: CountLoopExaminer,
        }
    }

    pub fn train_states(&self) -> &[CountState] {
        &self.train_states
    }

    pub fn holdout_states(&self) -> &[CountState] {
        &self.holdout_states
    }

    pub fn commit_action(&self, state: &CountState, action: CountAction) -> Feedback {
        self.examiner.score(state, action)
    }
}

impl CountState {
    fn new(id: impl Into<String>, object_count: u8, target_count: u8) -> Self {
        Self {
            id: id.into(),
            object_count,
            target_count,
        }
    }

    pub fn delta_sign(&self) -> DeltaSign {
        match self.target_count.cmp(&self.object_count) {
            std::cmp::Ordering::Greater => DeltaSign::NeedMore,
            std::cmp::Ordering::Less => DeltaSign::NeedFewer,
            std::cmp::Ordering::Equal => DeltaSign::Satisfied,
        }
    }
}

#[derive(Debug, Clone)]
struct CountLoopExaminer;

impl CountLoopExaminer {
    fn score(&self, state: &CountState, action: CountAction) -> Feedback {
        if action == expected_action(state) {
            Feedback::Reward
        } else {
            Feedback::Punishment
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct CountLoopLearner {
    delta_action_scores: HashMap<DeltaAction, i32>,
    state_action_attempts: HashMap<StateAction, usize>,
    memory_rows: usize,
}

impl CountLoopLearner {
    pub fn select_action(&self, state: &CountState) -> CountAction {
        self.best_scored_action(state)
    }

    pub fn select_action_for_mode(&self, state: &CountState, mode: TeacherMode) -> CountAction {
        match mode {
            TeacherMode::FeedbackOnly => self
                .first_untried_action(state)
                .unwrap_or_else(|| self.best_scored_action(state)),
            TeacherMode::TeacherOff => self.best_scored_action(state),
        }
    }

    pub fn receive_feedback(
        &mut self,
        state: &CountState,
        action: CountAction,
        feedback: Feedback,
        mode: TeacherMode,
    ) -> AuditTrace {
        match mode {
            TeacherMode::FeedbackOnly => {
                *self
                    .state_action_attempts
                    .entry(StateAction::new(state, action))
                    .or_default() += 1;
                *self
                    .delta_action_scores
                    .entry(DeltaAction::new(state.delta_sign(), action))
                    .or_default() += feedback.score();
                self.memory_rows += 1;
                AuditTrace::feedback_only()
            }
            TeacherMode::TeacherOff => AuditTrace::teacher_off(),
        }
    }

    pub fn score_action(&self, state: &CountState, action: CountAction) -> i32 {
        self.delta_action_scores
            .get(&DeltaAction::new(state.delta_sign(), action))
            .copied()
            .unwrap_or_default()
    }

    pub fn memory_rows(&self) -> usize {
        self.memory_rows
    }

    fn best_scored_action(&self, state: &CountState) -> CountAction {
        COUNT_ACTIONS
            .into_iter()
            .fold(
                (COUNT_ACTIONS[0], i32::MIN),
                |(best, best_score), action| {
                    let score = self.score_action(state, action);
                    if score > best_score {
                        (action, score)
                    } else {
                        (best, best_score)
                    }
                },
            )
            .0
    }

    fn first_untried_action(&self, state: &CountState) -> Option<CountAction> {
        COUNT_ACTIONS.into_iter().find(|action| {
            !self
                .state_action_attempts
                .contains_key(&StateAction::new(state, *action))
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountPhaseResult {
    pub correct: usize,
    pub total: usize,
    pub accuracy: f32,
    pub traces: Vec<AuditTrace>,
}

pub fn train_count_loop(
    world: &CountLoopWorld,
    learner: &mut CountLoopLearner,
    repeats: usize,
) -> Vec<CountPhaseResult> {
    (0..repeats)
        .map(|_| {
            run_count_phase(
                world.train_states(),
                world,
                learner,
                TeacherMode::FeedbackOnly,
            )
        })
        .collect()
}

pub fn run_count_phase(
    states: &[CountState],
    world: &CountLoopWorld,
    learner: &mut CountLoopLearner,
    mode: TeacherMode,
) -> CountPhaseResult {
    let mut correct = 0;
    let mut traces = Vec::with_capacity(states.len());

    for state in states {
        let action = learner.select_action_for_mode(state, mode);
        let feedback = world.commit_action(state, action);
        if feedback == Feedback::Reward {
            correct += 1;
        }
        traces.push(learner.receive_feedback(state, action, feedback, mode));
    }

    CountPhaseResult {
        correct,
        total: states.len(),
        accuracy: correct as f32 / states.len() as f32,
        traces,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeltaSign {
    NeedMore,
    NeedFewer,
    Satisfied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct DeltaAction {
    delta: DeltaSign,
    action: CountAction,
}

impl DeltaAction {
    fn new(delta: DeltaSign, action: CountAction) -> Self {
        Self { delta, action }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct StateAction {
    state_id: String,
    action: CountAction,
}

impl StateAction {
    fn new(state: &CountState, action: CountAction) -> Self {
        Self {
            state_id: state.id.clone(),
            action,
        }
    }
}

fn expected_action(state: &CountState) -> CountAction {
    match state.delta_sign() {
        DeltaSign::NeedMore | DeltaSign::Satisfied => CountAction::Add,
        DeltaSign::NeedFewer => CountAction::Remove,
    }
}
