use serde::{Deserialize, Serialize};

use crate::core::ap::Feedback;
use crate::core::prediction::{
    BnRecall, ExperienceFrame, PredictionConfig, PredictionPackage, SuccessorMemory,
};

use super::types::{ActionFeedback, RuntimeObservation};

#[derive(Debug, Default, Clone)]
pub struct RuntimeMemoryStore {
    successor_memory: SuccessorMemory,
    snapshots: Vec<MemorySnapshot>,
}

impl RuntimeMemoryStore {
    pub fn frames(&self) -> &[ExperienceFrame] {
        self.successor_memory.frames()
    }

    pub fn snapshots(&self) -> &[MemorySnapshot] {
        &self.snapshots
    }

    pub fn predict_cstar(
        &self,
        current_keys: &[String],
        config: PredictionConfig,
    ) -> RuntimePredictionTrace {
        RuntimePredictionTrace::new(
            current_keys,
            &[],
            self.successor_memory.predict_cstar(current_keys, config),
        )
    }

    pub fn predict_cstar_with_required_keys(
        &self,
        current_keys: &[String],
        required_keys: &[String],
        config: PredictionConfig,
    ) -> RuntimePredictionTrace {
        RuntimePredictionTrace::new(
            current_keys,
            required_keys,
            self.successor_memory.predict_cstar_with_required_keys(
                current_keys,
                required_keys,
                config,
            ),
        )
    }

    pub fn write_feedback_snapshot(&mut self, input: FeedbackSnapshotInput<'_>) {
        let snapshot = MemorySnapshot::from_feedback_input(&input);
        self.successor_memory.write(ExperienceFrame::new(
            snapshot.state_field_items.clone(),
            snapshot.prediction_payload_items.clone(),
        ));
        self.snapshots.push(snapshot);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub tick: u64,
    pub state_field_items: Vec<String>,
    pub anchor_items: Vec<String>,
    pub prediction_payload_items: Vec<String>,
    pub action_feedback_items: Vec<String>,
    pub write_policy: String,
}

impl MemorySnapshot {
    fn from_feedback_input(input: &FeedbackSnapshotInput<'_>) -> Self {
        let mut state_field_items = input.observation.state_keys();
        state_field_items.push(format!("action::{}", input.action));
        state_field_items.sort();
        state_field_items.dedup();

        Self {
            tick: input.tick,
            state_field_items,
            anchor_items: input.observation.state_keys(),
            prediction_payload_items: vec![feedback_key(input.feedback.feedback).to_owned()],
            action_feedback_items: vec![format!(
                "action_feedback::{}::{:?}",
                input.feedback.action, input.feedback.feedback
            )],
            write_policy: "feedback_memory_snapshot/v0.1".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FeedbackSnapshotInput<'a> {
    pub tick: u64,
    pub observation: &'a RuntimeObservation,
    pub action: &'a str,
    pub feedback: &'a ActionFeedback,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimePredictionTrace {
    pub query_keys: Vec<String>,
    pub required_keys: Vec<String>,
    pub bn_trace: BnTrace,
    pub cstar_trace: CstarTrace,
    pub package: PredictionPackage,
}

impl RuntimePredictionTrace {
    fn new(current_keys: &[String], required_keys: &[String], package: PredictionPackage) -> Self {
        Self {
            query_keys: current_keys.to_vec(),
            required_keys: required_keys.to_vec(),
            bn_trace: BnTrace::from_recalls(&package.recalls),
            cstar_trace: CstarTrace::from_package(&package),
            package,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BnTrace {
    pub recall_count: usize,
    pub total_score: f32,
    pub recalls: Vec<BnRecallTrace>,
}

impl BnTrace {
    fn from_recalls(recalls: &[BnRecall]) -> Self {
        Self {
            recall_count: recalls.len(),
            total_score: recalls.iter().map(|recall| recall.score).sum(),
            recalls: recalls.iter().map(BnRecallTrace::from_recall).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BnRecallTrace {
    pub frame_index: usize,
    pub matched_keys: usize,
    pub score: f32,
    pub normalized_weight: f32,
    pub match_efficiency: f32,
}

impl BnRecallTrace {
    fn from_recall(recall: &BnRecall) -> Self {
        Self {
            frame_index: recall.frame_index,
            matched_keys: recall.matched_keys,
            score: recall.score,
            normalized_weight: recall.score,
            match_efficiency: recall.score.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CstarTrace {
    pub candidate_count: usize,
    pub strongest_key: Option<String>,
    pub energy_budget_semantics: String,
    pub candidates: Vec<CstarCandidateTrace>,
}

impl CstarTrace {
    fn from_package(package: &PredictionPackage) -> Self {
        Self {
            candidate_count: package.candidates.len(),
            strongest_key: package.strongest().map(|candidate| candidate.key.clone()),
            energy_budget_semantics: "virtual_energy_is_prediction_strength_not_event_count"
                .to_owned(),
            candidates: package
                .candidates
                .iter()
                .map(|candidate| CstarCandidateTrace {
                    key: candidate.key.clone(),
                    virtual_energy: candidate.energy,
                    payload_share: candidate.energy,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CstarCandidateTrace {
    pub key: String,
    pub virtual_energy: f32,
    pub payload_share: f32,
}

fn feedback_key(feedback: Feedback) -> &'static str {
    match feedback {
        Feedback::Reward => "feedback::Reward",
        Feedback::Punishment => "feedback::Punishment",
    }
}
