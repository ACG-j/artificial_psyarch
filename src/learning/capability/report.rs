use serde::{Deserialize, Serialize};

use crate::core::ap::Feedback;
use crate::learning::model::LessonAttempt;

use super::lesson::{AccuracyExpectation, probe_passed};
use super::probe::ProbeKind;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapabilityProbeReport {
    pub skill_id: String,
    pub domain: String,
    pub train: CapabilityProbeSummary,
    pub reload: CapabilityProbeSummary,
    pub probes: Vec<CapabilityProbeSummary>,
}

impl CapabilityProbeReport {
    pub fn passed(&self) -> bool {
        self.train.passed
            && self.reload.passed
            && self.probes.iter().all(|probe| probe.passed)
            && self.probes.iter().all(|probe| probe.clean)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapabilityProbeSummary {
    pub kind: ProbeKind,
    pub lesson_id: String,
    pub attempts: Vec<CapabilityProbeAttempt>,
    pub accuracy: f32,
    pub clean: bool,
    pub passed: bool,
}

impl CapabilityProbeSummary {
    pub fn from_attempts(
        kind: ProbeKind,
        lesson_id: impl Into<String>,
        attempts: Vec<LessonAttempt>,
        expectation: AccuracyExpectation,
    ) -> Self {
        Self::from_attempts_with_clean(kind, lesson_id, attempts, expectation, true)
    }

    pub fn from_training_attempts(
        lesson_id: impl Into<String>,
        attempts: Vec<LessonAttempt>,
        expectation: AccuracyExpectation,
    ) -> Self {
        Self::from_attempts_with_clean(ProbeKind::Train, lesson_id, attempts, expectation, false)
    }

    fn from_attempts_with_clean(
        kind: ProbeKind,
        lesson_id: impl Into<String>,
        attempts: Vec<LessonAttempt>,
        expectation: AccuracyExpectation,
        require_clean: bool,
    ) -> Self {
        let attempts = attempts
            .into_iter()
            .map(CapabilityProbeAttempt::from_lesson_attempt)
            .collect::<Vec<_>>();
        let accuracy = accuracy(&attempts);
        let clean = !require_clean || attempts.iter().all(CapabilityProbeAttempt::clean);
        Self {
            kind,
            lesson_id: lesson_id.into(),
            attempts,
            accuracy,
            clean,
            passed: expectation.passed(accuracy) && clean,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityProbeAttempt {
    pub task_id: String,
    pub response: String,
    pub feedback: Option<Feedback>,
    pub memory_write_enabled: bool,
}

impl CapabilityProbeAttempt {
    fn from_lesson_attempt(attempt: LessonAttempt) -> Self {
        Self {
            task_id: attempt.task_id,
            response: attempt.response,
            feedback: attempt.feedback,
            memory_write_enabled: attempt.memory_write_enabled,
        }
    }

    fn clean(&self) -> bool {
        !self.memory_write_enabled
    }
}

fn accuracy(attempts: &[CapabilityProbeAttempt]) -> f32 {
    if attempts.is_empty() {
        return 0.0;
    }
    let rewards = attempts
        .iter()
        .filter(|attempt| probe_passed(attempt.feedback))
        .count();
    rewards as f32 / attempts.len() as f32
}
