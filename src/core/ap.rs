use std::borrow::Borrow;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AtomKind {
    Observation,
    Action,
    Feedback,
    Feeling,
    Control,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateAtom {
    pub key: String,
    pub kind: AtomKind,
    pub real_energy: f32,
    pub virtual_energy: f32,
    pub cognitive_pressure: f32,
}

impl StateAtom {
    pub fn new(key: impl Into<String>, kind: AtomKind) -> Self {
        Self {
            key: key.into(),
            kind,
            real_energy: 1.0,
            virtual_energy: 0.0,
            cognitive_pressure: 0.0,
        }
    }

    pub fn predicted(mut self, strength: f32) -> Self {
        self.virtual_energy = strength;
        self
    }
}

#[derive(Debug, Default, Clone)]
pub struct DualEnergyStatePool {
    atoms: HashMap<String, StateAtom>,
}

impl DualEnergyStatePool {
    pub fn upsert(&mut self, atom: StateAtom) {
        self.atoms.insert(atom.key.clone(), atom);
    }

    pub fn observe(&mut self, key: impl Into<String>) {
        self.upsert(StateAtom::new(key, AtomKind::Observation));
    }

    pub fn mark_action(&mut self, key: impl Into<String>) {
        self.upsert(StateAtom::new(key, AtomKind::Action));
    }

    pub fn mark_feedback(&mut self, key: impl Into<String>) {
        self.upsert(StateAtom::new(key, AtomKind::Feedback));
    }

    pub fn predict(&mut self, key: impl Into<String>, strength: f32) {
        self.upsert(StateAtom::new(key, AtomKind::Feeling).predicted(strength));
    }

    pub fn get(&self, key: &str) -> Option<&StateAtom> {
        self.atoms.get(key)
    }

    pub fn clear_tick(&mut self) {
        self.atoms.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Feedback {
    Reward,
    Punishment,
}

impl Feedback {
    pub fn score(self) -> i32 {
        match self {
            Self::Reward => 1,
            Self::Punishment => -1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryEvent<A> {
    pub context: String,
    pub state_id: String,
    pub action: A,
    pub feedback: Feedback,
}

#[derive(Debug, Clone)]
pub struct MemoryStore<A> {
    events: Vec<MemoryEvent<A>>,
}

impl<A> Default for MemoryStore<A> {
    fn default() -> Self {
        Self { events: Vec::new() }
    }
}

impl<A> MemoryStore<A>
where
    A: Copy + Eq,
{
    pub fn write(&mut self, event: MemoryEvent<A>) {
        self.events.push(event);
    }

    pub fn events(&self) -> &[MemoryEvent<A>] {
        &self.events
    }

    pub fn score_action(&self, context: &str, state_id: &str, action: A) -> i32 {
        self.events
            .iter()
            .filter(|event| {
                event.context == context && event.state_id == state_id && event.action == action
            })
            .map(|event| event.feedback.score())
            .sum()
    }

    pub fn best_action(&self, context: &str, state_id: &str, actions: &[A]) -> A {
        self.best_action_first_tie(context, state_id, actions)
    }

    pub fn best_action_first_tie(&self, context: &str, state_id: &str, actions: &[A]) -> A {
        let mut iter = actions.iter().copied();
        let mut best = iter.next().expect("policy requires at least one action");
        let mut best_score = self.score_action(context, state_id, best);

        for action in iter {
            let score = self.score_action(context, state_id, action);
            if score > best_score {
                best = action;
                best_score = score;
            }
        }

        best
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TeacherMode {
    TeacherOn,
    FeedbackOnly,
    Fade,
    NoAnswerFeedback,
    TeacherOff,
}

impl TeacherMode {
    pub fn feedback_visible_to_learner(self) -> bool {
        matches!(
            self,
            Self::TeacherOn | Self::FeedbackOnly | Self::Fade | Self::NoAnswerFeedback
        )
    }

    pub fn memory_write_enabled(self) -> bool {
        matches!(self, Self::TeacherOn | Self::FeedbackOnly | Self::Fade)
    }

    pub fn answer_visible_to_learner(self) -> bool {
        matches!(self, Self::TeacherOn)
    }

    pub fn exploration_enabled(self) -> bool {
        !matches!(self, Self::TeacherOff)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditTrace {
    pub feedback_visible_to_learner: bool,
    pub memory_write_enabled: bool,
    pub examiner_private_scoring: bool,
    pub answer_visible_to_learner: bool,
}

impl AuditTrace {
    pub fn for_mode(mode: TeacherMode) -> Self {
        Self {
            feedback_visible_to_learner: mode.feedback_visible_to_learner(),
            memory_write_enabled: mode.memory_write_enabled(),
            examiner_private_scoring: true,
            answer_visible_to_learner: mode.answer_visible_to_learner(),
        }
    }

    pub fn teacher_on() -> Self {
        Self::for_mode(TeacherMode::TeacherOn)
    }

    pub fn feedback_only() -> Self {
        Self::for_mode(TeacherMode::FeedbackOnly)
    }

    pub fn fade() -> Self {
        Self::for_mode(TeacherMode::Fade)
    }

    pub fn no_answer_feedback() -> Self {
        Self::for_mode(TeacherMode::NoAnswerFeedback)
    }

    pub fn teacher_off() -> Self {
        Self::for_mode(TeacherMode::TeacherOff)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaintAuditSummary {
    pub visible_payload_has_hidden_truth: bool,
    pub package_has_hidden_truth: bool,
    pub solver_visible_to_learner: bool,
    pub teacher_off_feedback_visible: bool,
    pub teacher_off_memory_write: bool,
    pub examiner_private_scoring_only: bool,
}

impl TaintAuditSummary {
    pub fn clean_teacher_off() -> Self {
        Self {
            visible_payload_has_hidden_truth: false,
            package_has_hidden_truth: false,
            solver_visible_to_learner: false,
            teacher_off_feedback_visible: false,
            teacher_off_memory_write: false,
            examiner_private_scoring_only: true,
        }
    }

    pub fn from_teacher_off_traces<T>(traces: impl IntoIterator<Item = T>) -> Self
    where
        T: Borrow<AuditTrace>,
    {
        let mut summary = Self::clean_teacher_off();
        let mut saw_teacher_off = false;

        for trace in traces {
            let trace = trace.borrow();
            saw_teacher_off = true;
            summary.teacher_off_feedback_visible |= trace.feedback_visible_to_learner;
            summary.teacher_off_memory_write |= trace.memory_write_enabled;
            summary.visible_payload_has_hidden_truth |= trace.answer_visible_to_learner;
            summary.examiner_private_scoring_only &= trace.examiner_private_scoring;
        }

        if !saw_teacher_off {
            summary.examiner_private_scoring_only = false;
        }
        summary
    }

    pub fn passed(&self) -> bool {
        self.has_no_taint() && self.has_valid_private_scoring()
    }

    fn has_no_taint(&self) -> bool {
        ![
            self.visible_payload_has_hidden_truth,
            self.package_has_hidden_truth,
            self.solver_visible_to_learner,
            self.teacher_off_feedback_visible,
            self.teacher_off_memory_write,
        ]
        .into_iter()
        .any(|flag| flag)
    }

    fn has_valid_private_scoring(&self) -> bool {
        self.examiner_private_scoring_only
    }
}
