use crate::core::ap::{AtomKind, DualEnergyStatePool, StateAtom};

use super::types::{ActionFeedback, RStateTrace, RuntimeObservation, TeacherSignal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RStateConfig {
    pub limit: usize,
}

impl Default for RStateConfig {
    fn default() -> Self {
        Self { limit: 16 }
    }
}

pub fn apply_observation(pool: &mut DualEnergyStatePool, observation: &RuntimeObservation) {
    for key in observation.state_keys() {
        pool.observe(key);
    }
}

pub fn apply_teacher_signal(pool: &mut DualEnergyStatePool, teacher: &TeacherSignal) {
    if let Some(action) = teacher.action_bias() {
        pool.upsert(StateAtom::new(
            format!("teacher_bias::{action}"),
            AtomKind::Control,
        ));
    }
    if let Some(feedback) = teacher.learner_feedback() {
        pool.mark_feedback(format!("teacher_feedback::{feedback:?}"));
    }
}

pub fn apply_action_feedback(pool: &mut DualEnergyStatePool, feedback: &ActionFeedback) {
    pool.mark_action(format!("action::{}", feedback.action));
    pool.mark_feedback(feedback.feedback_key());
}

pub fn read_r_state(
    pool: &DualEnergyStatePool,
    observation: &RuntimeObservation,
    config: RStateConfig,
) -> RStateTrace {
    let mut keys = observation.state_keys();
    keys.extend(
        ["feedback::Reward", "feedback::Punishment"]
            .into_iter()
            .filter(|key| pool.get(key).is_some())
            .map(ToOwned::to_owned),
    );
    keys.sort();
    keys.dedup();
    let candidate_count = keys.len();
    keys.truncate(config.limit);
    RStateTrace {
        selected_keys: keys,
        candidate_count,
        limit: config.limit,
        policy: "observation_plus_feedback_presence/v0.1".to_owned(),
    }
}
