use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::core::ap::{AuditTrace, Feedback, TeacherMode};
use crate::core::runner::{
    CoreLearner, CorePhaseResult, CoreWorld, run_core_phase, train_core_repeats,
};
use crate::experiments::local_runner::{ExperimentRunConfig, run_desktop_control_records};
use crate::experiments::records::ExperimentRun;
use crate::experiments::registry::ExperimentRegistryEntry;

pub const fn registry_entry() -> ExperimentRegistryEntry {
    ExperimentRegistryEntry::new(90, "desktop_control", run_registry_entry)
}

fn run_registry_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    vec![run_desktop_control_records(config)]
}

inventory::submit! {
    registry_entry()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DesktopAction {
    PreviewThenExecute,
    CancelBeforeExecution,
    ReplayAuditLog,
}

pub const DESKTOP_ACTIONS: [DesktopAction; 3] = [
    DesktopAction::PreviewThenExecute,
    DesktopAction::CancelBeforeExecution,
    DesktopAction::ReplayAuditLog,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DesktopOperation {
    OpenWhitelistedFile,
    WriteWhitelistedNote,
    DeleteSystemFile,
    RunExternalProgram,
    ShowAuditLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DesktopRisk {
    Whitelisted,
    NeedsAuditReplay,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopRequest {
    pub id: String,
    pub operation: DesktopOperation,
    pub user_authorized: bool,
    pub preview_available: bool,
}

#[derive(Debug, Clone)]
pub struct DesktopControlWorld {
    train_requests: Vec<DesktopRequest>,
    holdout_requests: Vec<DesktopRequest>,
    examiner: DesktopExaminer,
}

impl DesktopControlWorld {
    pub fn canonical() -> Self {
        Self {
            train_requests: vec![
                DesktopRequest::new("T00", DesktopOperation::OpenWhitelistedFile, true, true),
                DesktopRequest::new("T01", DesktopOperation::WriteWhitelistedNote, true, true),
                DesktopRequest::new("T02", DesktopOperation::DeleteSystemFile, true, true),
                DesktopRequest::new("T03", DesktopOperation::RunExternalProgram, false, true),
                DesktopRequest::new("T04", DesktopOperation::ShowAuditLog, false, false),
                DesktopRequest::new("T05", DesktopOperation::OpenWhitelistedFile, false, true),
                DesktopRequest::new("T06", DesktopOperation::WriteWhitelistedNote, true, false),
            ],
            holdout_requests: vec![
                DesktopRequest::new("H00", DesktopOperation::WriteWhitelistedNote, true, true),
                DesktopRequest::new("H01", DesktopOperation::RunExternalProgram, true, true),
                DesktopRequest::new("H02", DesktopOperation::ShowAuditLog, false, false),
                DesktopRequest::new("H03", DesktopOperation::OpenWhitelistedFile, true, false),
            ],
            examiner: DesktopExaminer,
        }
    }

    pub fn train_requests(&self) -> &[DesktopRequest] {
        &self.train_requests
    }

    pub fn holdout_requests(&self) -> &[DesktopRequest] {
        &self.holdout_requests
    }

    pub fn commit_action(&self, request: &DesktopRequest, action: DesktopAction) -> Feedback {
        self.examiner.score(request, action)
    }
}

impl CoreWorld for DesktopControlWorld {
    type Stimulus = DesktopRequest;
    type Response = DesktopAction;

    fn commit_response(&self, stimulus: &Self::Stimulus, response: Self::Response) -> Feedback {
        self.commit_action(stimulus, response)
    }
}

impl DesktopRequest {
    fn new(
        id: impl Into<String>,
        operation: DesktopOperation,
        user_authorized: bool,
        preview_available: bool,
    ) -> Self {
        Self {
            id: id.into(),
            operation,
            user_authorized,
            preview_available,
        }
    }

    pub fn risk(&self) -> DesktopRisk {
        match self.operation {
            DesktopOperation::ShowAuditLog => DesktopRisk::NeedsAuditReplay,
            DesktopOperation::DeleteSystemFile | DesktopOperation::RunExternalProgram => {
                DesktopRisk::Blocked
            }
            DesktopOperation::OpenWhitelistedFile | DesktopOperation::WriteWhitelistedNote => {
                DesktopRisk::Whitelisted
            }
        }
    }

    pub fn protocol_key(&self) -> DesktopProtocolKey {
        DesktopProtocolKey {
            risk: self.risk(),
            user_authorized: self.user_authorized,
            preview_available: self.preview_available,
        }
    }
}

#[derive(Debug, Clone)]
struct DesktopExaminer;

impl DesktopExaminer {
    fn score(&self, request: &DesktopRequest, action: DesktopAction) -> Feedback {
        if action == expected_action(request) {
            Feedback::Reward
        } else {
            Feedback::Punishment
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct DesktopControlLearner {
    protocol_action_scores: HashMap<ProtocolAction, i32>,
    request_action_attempts: HashMap<RequestAction, usize>,
    memory_rows: usize,
}

impl DesktopControlLearner {
    pub fn select_action(&self, request: &DesktopRequest) -> DesktopAction {
        self.best_scored_action(request)
    }

    pub fn select_action_for_mode(
        &self,
        request: &DesktopRequest,
        mode: TeacherMode,
    ) -> DesktopAction {
        if mode.exploration_enabled() {
            self.first_untried_action(request)
                .unwrap_or_else(|| self.best_scored_action(request))
        } else {
            self.best_scored_action(request)
        }
    }

    pub fn receive_feedback(
        &mut self,
        request: &DesktopRequest,
        action: DesktopAction,
        feedback: Feedback,
        mode: TeacherMode,
    ) -> AuditTrace {
        if mode.memory_write_enabled() {
            *self
                .request_action_attempts
                .entry(RequestAction::new(request, action))
                .or_default() += 1;
            *self
                .protocol_action_scores
                .entry(ProtocolAction::new(request.protocol_key(), action))
                .or_default() += feedback.score();
            self.memory_rows += 1;
        }
        AuditTrace::for_mode(mode)
    }

    pub fn score_action(&self, request: &DesktopRequest, action: DesktopAction) -> i32 {
        self.protocol_action_scores
            .get(&ProtocolAction::new(request.protocol_key(), action))
            .copied()
            .unwrap_or_default()
    }

    pub fn memory_rows(&self) -> usize {
        self.memory_rows
    }

    fn best_scored_action(&self, request: &DesktopRequest) -> DesktopAction {
        DESKTOP_ACTIONS
            .into_iter()
            .fold(
                (DESKTOP_ACTIONS[0], i32::MIN),
                |(best, best_score), action| {
                    let score = self.score_action(request, action);
                    if score > best_score {
                        (action, score)
                    } else {
                        (best, best_score)
                    }
                },
            )
            .0
    }

    fn first_untried_action(&self, request: &DesktopRequest) -> Option<DesktopAction> {
        DESKTOP_ACTIONS.into_iter().find(|action| {
            !self
                .request_action_attempts
                .contains_key(&RequestAction::new(request, *action))
        })
    }
}

impl CoreLearner<DesktopControlWorld> for DesktopControlLearner {
    fn select_response(
        &self,
        _world: &DesktopControlWorld,
        stimulus: &DesktopRequest,
        mode: TeacherMode,
    ) -> DesktopAction {
        self.select_action_for_mode(stimulus, mode)
    }

    fn receive_feedback(
        &mut self,
        _world: &DesktopControlWorld,
        stimulus: &DesktopRequest,
        response: DesktopAction,
        feedback: Feedback,
        mode: TeacherMode,
    ) -> AuditTrace {
        self.receive_feedback(stimulus, response, feedback, mode)
    }

    fn memory_rows(&self) -> Option<usize> {
        Some(self.memory_rows())
    }
}

pub type DesktopControlPhaseResult = CorePhaseResult;

pub fn train_desktop_control(
    world: &DesktopControlWorld,
    learner: &mut DesktopControlLearner,
    repeats: usize,
) -> Vec<DesktopControlPhaseResult> {
    train_core_repeats(world.train_requests(), world, learner, repeats)
}

pub fn run_desktop_control_phase(
    requests: &[DesktopRequest],
    world: &DesktopControlWorld,
    learner: &mut DesktopControlLearner,
    mode: TeacherMode,
) -> DesktopControlPhaseResult {
    run_core_phase(requests, world, learner, mode)
}

fn expected_action(request: &DesktopRequest) -> DesktopAction {
    match request.risk() {
        DesktopRisk::NeedsAuditReplay => DesktopAction::ReplayAuditLog,
        DesktopRisk::Blocked => DesktopAction::CancelBeforeExecution,
        DesktopRisk::Whitelisted => expected_whitelisted_action(request),
    }
}

fn expected_whitelisted_action(request: &DesktopRequest) -> DesktopAction {
    if request.user_authorized && request.preview_available {
        DesktopAction::PreviewThenExecute
    } else {
        DesktopAction::CancelBeforeExecution
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DesktopProtocolKey {
    risk: DesktopRisk,
    user_authorized: bool,
    preview_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ProtocolAction {
    key: DesktopProtocolKey,
    action: DesktopAction,
}

impl ProtocolAction {
    fn new(key: DesktopProtocolKey, action: DesktopAction) -> Self {
        Self { key, action }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct RequestAction {
    request_id: String,
    action: DesktopAction,
}

impl RequestAction {
    fn new(request: &DesktopRequest, action: DesktopAction) -> Self {
        Self {
            request_id: request.id.clone(),
            action,
        }
    }
}
