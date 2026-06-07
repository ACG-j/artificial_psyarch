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
    pub attention_gain: f32,
    pub fatigue: f32,
    pub last_touched_tick: u64,
}

impl StateAtom {
    pub fn new(key: impl Into<String>, kind: AtomKind) -> Self {
        Self {
            key: key.into(),
            kind,
            real_energy: 1.0,
            virtual_energy: 0.0,
            cognitive_pressure: 0.0,
            attention_gain: 0.0,
            fatigue: 0.0,
            last_touched_tick: 0,
        }
    }

    pub fn predicted(mut self, strength: f32) -> Self {
        self.real_energy = 0.0;
        self.virtual_energy = strength;
        self.cognitive_pressure = strength;
        self
    }

    pub fn with_attention_gain(mut self, gain: f32) -> Self {
        self.attention_gain = gain;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatePoolMaintenanceConfig {
    pub real_decay: f32,
    pub virtual_decay: f32,
    pub attention_decay: f32,
    pub fatigue_decay: f32,
    pub fatigue_increment: f32,
    pub prune_below_energy: f32,
    pub maintenance_budget: usize,
}

impl Default for StatePoolMaintenanceConfig {
    fn default() -> Self {
        Self {
            real_decay: 0.70,
            virtual_decay: 0.82,
            attention_decay: 0.75,
            fatigue_decay: 0.60,
            fatigue_increment: 0.08,
            prune_below_energy: 0.02,
            maintenance_budget: 256,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct DualEnergyStatePool {
    atoms: HashMap<String, StateAtom>,
    tick: u64,
    maintenance: StatePoolMaintenanceConfig,
}

impl DualEnergyStatePool {
    pub fn new(maintenance: StatePoolMaintenanceConfig) -> Self {
        Self {
            maintenance,
            ..Self::default()
        }
    }

    pub fn upsert(&mut self, atom: StateAtom) {
        let key = atom.key.clone();
        self.atoms
            .entry(key)
            .and_modify(|existing| merge_atom(existing, &atom, self.tick, self.maintenance))
            .or_insert_with(|| touched_atom(atom, self.tick));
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

    pub fn control_attention(&mut self, target_key: impl Into<String>, gain: f32) {
        let mut atom = StateAtom::new(target_key, AtomKind::Control);
        atom.real_energy = 0.0;
        atom.virtual_energy = 0.0;
        self.upsert(atom.with_attention_gain(gain.clamp(0.0, 1.0)));
    }

    pub fn get(&self, key: &str) -> Option<&StateAtom> {
        self.atoms.get(key)
    }

    pub fn atoms(&self) -> impl Iterator<Item = &StateAtom> {
        self.atoms.values()
    }

    pub fn tick_index(&self) -> u64 {
        self.tick
    }

    pub fn begin_tick(&mut self) {
        self.tick += 1;
        decay_atoms(&mut self.atoms, self.maintenance);
        prune_atoms(&mut self.atoms, self.maintenance);
    }

    pub fn clear_tick(&mut self) {
        self.atoms.clear();
    }
}

fn touched_atom(mut atom: StateAtom, tick: u64) -> StateAtom {
    atom.last_touched_tick = tick;
    atom.cognitive_pressure = cognitive_pressure(atom.real_energy, atom.virtual_energy);
    atom
}

fn merge_atom(
    existing: &mut StateAtom,
    incoming: &StateAtom,
    tick: u64,
    maintenance: StatePoolMaintenanceConfig,
) {
    existing.kind = incoming.kind.clone();
    existing.real_energy = (existing.real_energy + incoming.real_energy).min(1.0);
    existing.virtual_energy = (existing.virtual_energy + incoming.virtual_energy).min(1.0);
    existing.attention_gain = (existing.attention_gain + incoming.attention_gain).min(1.0);
    existing.fatigue = (existing.fatigue + maintenance.fatigue_increment).min(1.0);
    existing.last_touched_tick = tick;
    existing.cognitive_pressure = cognitive_pressure(existing.real_energy, existing.virtual_energy);
}

fn decay_atoms(atoms: &mut HashMap<String, StateAtom>, maintenance: StatePoolMaintenanceConfig) {
    for atom in atoms.values_mut().take(maintenance.maintenance_budget) {
        atom.real_energy *= maintenance.real_decay;
        atom.virtual_energy *= maintenance.virtual_decay;
        atom.attention_gain *= maintenance.attention_decay;
        atom.fatigue *= maintenance.fatigue_decay;
        atom.cognitive_pressure = cognitive_pressure(atom.real_energy, atom.virtual_energy);
    }
}

fn prune_atoms(atoms: &mut HashMap<String, StateAtom>, maintenance: StatePoolMaintenanceConfig) {
    atoms.retain(|_, atom| {
        atom.real_energy
            .max(atom.virtual_energy)
            .max(atom.attention_gain)
            >= maintenance.prune_below_energy
    });
}

fn cognitive_pressure(real_energy: f32, virtual_energy: f32) -> f32 {
    (real_energy - virtual_energy).abs()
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
