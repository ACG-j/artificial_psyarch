use serde::{Deserialize, Serialize};

use crate::core::prediction::{ActionConsequenceEvaluator, PredictionConfig};

use super::memory::RuntimeMemoryStore;
use super::types::{RuntimeObservation, TeacherSignal};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionEstimate {
    pub action: String,
    pub drive: f32,
    pub expected_reward: f32,
    pub expected_punishment: f32,
    pub teacher_bias: bool,
}

pub fn choose_action(
    memory: &RuntimeMemoryStore,
    observation: &RuntimeObservation,
    actions: &[String],
    teacher: &TeacherSignal,
    prediction_config: PredictionConfig,
    current_tick: u64,
) -> Option<(String, Vec<ActionEstimate>)> {
    let estimates = action_estimates(
        memory,
        observation,
        actions,
        teacher,
        prediction_config,
        current_tick,
    );
    let selected = estimates
        .iter()
        .max_by(|left, right| {
            left.drive
                .total_cmp(&right.drive)
                .then(right.action.cmp(&left.action))
        })
        .map(|estimate| estimate.action.clone());
    selected.map(|action| (action, estimates))
}

fn action_estimates(
    memory: &RuntimeMemoryStore,
    observation: &RuntimeObservation,
    actions: &[String],
    teacher: &TeacherSignal,
    prediction_config: PredictionConfig,
    current_tick: u64,
) -> Vec<ActionEstimate> {
    actions
        .iter()
        .map(|action| {
            action_estimate(
                memory,
                observation,
                action,
                teacher,
                prediction_config,
                current_tick,
            )
        })
        .collect()
}

fn action_estimate(
    memory: &RuntimeMemoryStore,
    observation: &RuntimeObservation,
    action: &str,
    teacher: &TeacherSignal,
    prediction_config: PredictionConfig,
    current_tick: u64,
) -> ActionEstimate {
    let keys = action_query_keys(observation, action);
    let required = vec![format!("action::{action}")];
    let prediction =
        memory.predict_cstar_at_tick(&keys, &required, prediction_config, current_tick);
    let consequence = ActionConsequenceEvaluator::evaluate(&prediction.package);
    let teacher_bias = teacher.action_bias() == Some(action);

    ActionEstimate {
        action: action.to_owned(),
        drive: consequence.drive + f32::from(teacher_bias),
        expected_reward: consequence.expected_reward,
        expected_punishment: consequence.expected_punishment,
        teacher_bias,
    }
}

fn action_query_keys(observation: &RuntimeObservation, action: &str) -> Vec<String> {
    let mut keys = observation.state_keys();
    keys.push(format!("action::{action}"));
    keys
}
