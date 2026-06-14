mod candidate;
mod cstar;
mod scoring;

use crate::core::prediction::{CnCandidate, ExperienceFrame, PredictionConfig};

use super::MemorySnapshot;
use super::online::OnlineAssociationStore;
use super::trace::{BnTrace, CstarTrace, RuntimePredictionTrace};
use super::transition::TransitionMemory;
pub use candidate::{CandidateSource, FrameIndexes, RecallCandidate, build_recall_candidates};
pub use cstar::RuntimeCstarCandidate;
use cstar::build_cstar_candidates;
pub use scoring::RuntimeRecall;
use scoring::{limit_recalls, score_recalls};

pub struct RuntimePredictionInput<'a> {
    pub query_keys: &'a [String],
    pub required_keys: &'a [String],
    pub frames: &'a [ExperienceFrame],
    pub snapshots: &'a [MemorySnapshot],
    pub candidates: Vec<RecallCandidate>,
    pub online: &'a OnlineAssociationStore,
    pub transitions: &'a TransitionMemory,
    pub config: PredictionConfig,
    pub current_tick: u64,
}

pub fn build_runtime_prediction(input: RuntimePredictionInput<'_>) -> RuntimePredictionTrace {
    let recalls = score_recalls(
        input.query_keys,
        input.frames,
        input.snapshots,
        input.candidates,
        input.online,
        input.transitions,
        input.current_tick,
    );
    let recalls = limit_recalls(recalls, input.config.bn_limit);
    let cstar = build_cstar_candidates(
        input.query_keys,
        &recalls,
        input.frames,
        input.transitions,
        input.config.cstar_budget,
    );
    let package = crate::core::prediction::PredictionPackage {
        recalls: recalls.iter().map(|recall| recall.bn.clone()).collect(),
        candidates: cstar
            .iter()
            .map(|candidate| CnCandidate {
                key: candidate.key.clone(),
                energy: candidate.virtual_energy,
            })
            .collect(),
    };

    RuntimePredictionTrace {
        query_keys: input.query_keys.to_vec(),
        required_keys: input.required_keys.to_vec(),
        bn_trace: BnTrace::from_runtime_recalls(&recalls),
        cstar_trace: CstarTrace::from_runtime_candidates(&recalls, &cstar),
        package,
    }
}
