use std::collections::HashMap;

use crate::ap::{AuditTrace, DualEnergyStatePool, Feedback, MemoryEvent, MemoryStore, TeacherMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    A,
    B,
    C,
    D,
}

pub const ACTIONS: [Action; 4] = [Action::A, Action::B, Action::C, Action::D];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicState {
    pub id: String,
    pub shape: &'static str,
    pub color: &'static str,
    pub mark: &'static str,
    pub slot: usize,
}

#[derive(Debug, Clone)]
pub struct RepeatMapWorld {
    context: String,
    states: Vec<PublicState>,
    examiner: PrivateExaminer,
}

impl RepeatMapWorld {
    pub fn new(context: impl Into<String>, seed: u64, state_count: usize) -> Self {
        let context = context.into();
        let states = build_public_states(state_count);
        let examiner = PrivateExaminer::new(seed, &context, &states);
        Self {
            context,
            states,
            examiner,
        }
    }

    pub fn context(&self) -> &str {
        &self.context
    }

    pub fn states(&self) -> &[PublicState] {
        &self.states
    }

    pub fn commit_action(&self, state: &PublicState, action: Action) -> Feedback {
        self.examiner.score(state, action)
    }
}

#[derive(Debug, Clone)]
struct PrivateExaminer {
    answer_table: HashMap<String, Action>,
}

impl PrivateExaminer {
    fn new(seed: u64, context: &str, states: &[PublicState]) -> Self {
        let mut answer_table = HashMap::new();
        for state in states {
            let idx = deterministic_answer_index(seed, context, state);
            answer_table.insert(state.id.clone(), ACTIONS[idx]);
        }
        Self { answer_table }
    }

    fn score(&self, state: &PublicState, action: Action) -> Feedback {
        match self.answer_table.get(&state.id).copied() {
            Some(expected) if expected == action => Feedback::Reward,
            Some(_) => Feedback::Punishment,
            None => panic!("unknown state {}", state.id),
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct RepeatMapLearner {
    pool: DualEnergyStatePool,
    memory: MemoryStore<Action>,
}

impl RepeatMapLearner {
    pub fn select_action(&mut self, context: &str, state: &PublicState) -> Action {
        self.pool.clear_tick();
        self.pool.observe(format!("context::{context}"));
        self.pool.observe(format!("state::{}", state.id));
        self.pool.observe(format!("shape::{}", state.shape));
        self.pool.observe(format!("color::{}", state.color));
        self.pool.observe(format!("mark::{}", state.mark));

        let action = self.memory.best_action(context, &state.id, &ACTIONS);
        self.pool.mark_action(format!("action::{action:?}"));

        let score = self.memory.score_action(context, &state.id, action);
        if score > 0 {
            self.pool.predict("feeling::grasp", score as f32);
        } else if score < 0 {
            self.pool.predict("feeling::mismatch", (-score) as f32);
        }

        action
    }

    pub fn receive_feedback(
        &mut self,
        context: &str,
        state: &PublicState,
        action: Action,
        feedback: Feedback,
        mode: TeacherMode,
    ) -> AuditTrace {
        match mode {
            TeacherMode::FeedbackOnly => {
                self.pool.mark_feedback(format!("feedback::{feedback:?}"));
                self.memory.write(MemoryEvent {
                    context: context.to_owned(),
                    state_id: state.id.clone(),
                    action,
                    feedback,
                });
                AuditTrace::feedback_only()
            }
            TeacherMode::TeacherOff => AuditTrace::teacher_off(),
        }
    }

    pub fn export_skill_package(&self, skill_id: impl Into<String>) -> SkillPackage {
        SkillPackage {
            skill_id: skill_id.into(),
            memory_events: self.memory.events().to_vec(),
        }
    }

    pub fn from_skill_package(package: SkillPackage) -> Self {
        let mut memory = MemoryStore::default();
        for event in package.memory_events {
            memory.write(event);
        }
        Self {
            pool: DualEnergyStatePool::default(),
            memory,
        }
    }

    pub fn memory_len(&self) -> usize {
        self.memory.events().len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillPackage {
    pub skill_id: String,
    pub memory_events: Vec<MemoryEvent<Action>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseResult {
    pub correct: usize,
    pub total: usize,
    pub accuracy: f32,
    pub traces: Vec<AuditTrace>,
}

pub fn run_phase(
    world: &RepeatMapWorld,
    learner: &mut RepeatMapLearner,
    mode: TeacherMode,
) -> PhaseResult {
    let mut correct = 0;
    let mut traces = Vec::with_capacity(world.states().len());

    for state in world.states() {
        let selected = learner.select_action(world.context(), state);
        let feedback = world.commit_action(state, selected);
        if feedback == Feedback::Reward {
            correct += 1;
        }
        traces.push(learner.receive_feedback(world.context(), state, selected, feedback, mode));
    }

    let total = world.states().len();
    PhaseResult {
        correct,
        total,
        accuracy: correct as f32 / total as f32,
        traces,
    }
}

pub fn train_repeats(
    world: &RepeatMapWorld,
    learner: &mut RepeatMapLearner,
    repeats: usize,
) -> Vec<PhaseResult> {
    (0..repeats)
        .map(|_| run_phase(world, learner, TeacherMode::FeedbackOnly))
        .collect()
}

fn build_public_states(state_count: usize) -> Vec<PublicState> {
    const SHAPES: [&str; 6] = ["circle", "square", "triangle", "diamond", "hexagon", "star"];
    const COLORS: [&str; 4] = ["orange", "blue", "yellow", "green"];
    const MARKS: [&str; 2] = ["edge", "top"];

    (0..state_count)
        .map(|slot| PublicState {
            id: format!("U{slot:02}"),
            shape: SHAPES[slot % SHAPES.len()],
            color: COLORS[(slot * 3 + 1) % COLORS.len()],
            mark: MARKS[slot % MARKS.len()],
            slot,
        })
        .collect()
}

fn deterministic_answer_index(seed: u64, context: &str, state: &PublicState) -> usize {
    let context_bias = context.bytes().fold(0_u64, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u64)
    });
    let mixed = seed
        .wrapping_mul(1_103_515_245)
        .wrapping_add(context_bias)
        .wrapping_add((state.slot as u64).wrapping_mul(2_654_435_761));
    (mixed % ACTIONS.len() as u64) as usize
}
