use std::collections::HashMap;

use crate::core::prediction::ExperienceFrame;
use crate::core::runtime::memory::transition::TransitionMemory;

use super::scoring::RuntimeRecall;

const VIRTUAL_ENERGY_BUDGET: f32 = 1.0;
const TRANSITION_BIAS_WEIGHT: f32 = 0.22;

pub fn build_cstar_candidates(
    query_keys: &[String],
    recalls: &[RuntimeRecall],
    frames: &[ExperienceFrame],
    transitions: &TransitionMemory,
    budget: usize,
) -> Vec<RuntimeCstarCandidate> {
    let mut energy = HashMap::<String, f32>::new();
    for recall in recalls {
        let Some(frame) = frames.get(recall.bn.frame_index) else {
            continue;
        };
        let total_weight = frame
            .successor_keys
            .iter()
            .map(|successor| successor_weight(successor))
            .sum::<f32>()
            .max(1.0);
        for successor in &frame.successor_keys {
            let successor_share =
                recall.normalized_weight * successor_weight(successor) / total_weight;
            *energy.entry(successor.clone()).or_default() += successor_share;
        }
    }
    for (successor, bias) in transitions.successor_biases(query_keys) {
        *energy.entry(successor).or_default() += bias * TRANSITION_BIAS_WEIGHT;
    }

    let normalizer = energy.values().sum::<f32>().max(VIRTUAL_ENERGY_BUDGET);
    let mut candidates = energy
        .into_iter()
        .map(|(key, payload_share)| RuntimeCstarCandidate {
            key,
            payload_share: payload_share / normalizer,
            virtual_energy: payload_share / normalizer * VIRTUAL_ENERGY_BUDGET,
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| {
        right
            .virtual_energy
            .total_cmp(&left.virtual_energy)
            .then(left.key.cmp(&right.key))
    });
    candidates.truncate(budget);
    candidates
}

fn successor_weight(key: &str) -> f32 {
    if key.starts_with("feedback::") {
        1.0
    } else if key.starts_with("action_outcome::") {
        0.45
    } else {
        0.70
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeCstarCandidate {
    pub key: String,
    pub payload_share: f32,
    pub virtual_energy: f32,
}
