use crate::language_core::{DialogUnderstanding, ResponsePolicyDecision};
use crate::learning::{
    AgentLearningRequest, ArtifactRef, LessonRunReport, LlmBridge, PlannedLesson,
};

use super::app::AppState;

impl AppState {
    pub(super) fn answer_chat_message(&mut self, question: String) {
        let understanding = self.language_dialog.understand(&question);
        let policy = self
            .language_dialog
            .response_policy(&understanding, &question);
        let report = self.probe_question(&question);
        let answer = probe_answer(&report);
        self.chat.push(self.text().user_message(&question));
        self.chat.push(
            self.text()
                .ap_message(&grounded_chat_answer(&understanding, &policy)),
        );
        self.trace.push(understanding.trace_line());
        self.trace.push(format!(
            "response policy {} evidence={}",
            policy.policy_label,
            policy.evidence.join(",")
        ));
        self.trace
            .push(format!("teacher-off probe raw response={answer}"));
        self.trace.push(format!(
            "language grounding rows={}",
            self.language_dialog.learned_rows()
        ));
        self.trace
            .push("teacher-off chat probe completed".to_owned());
        self.language_dialog.record_turn("user", &question);
        self.language_dialog.record_turn("ap", &answer);
        self.sync_learning_outputs(std::slice::from_ref(&report));
    }

    pub(super) fn probe_question(&mut self, question: &str) -> LessonRunReport {
        let response = PlannedLesson.plan_lesson(AgentLearningRequest::probe_text(
            format!("probe-{}", self.reports.len()),
            question.to_owned(),
        ));
        self.learning.probe_lesson(&response.lesson)
    }
}

pub(super) fn report_summary(report: &LessonRunReport) -> String {
    format!(
        "{} train={:.2} holdout={:.2} status={:?}",
        report.lesson_id,
        report.skill_report.train_accuracy(),
        report.skill_report.holdout_accuracy(),
        report.skill_report.status
    )
}

pub(super) fn probe_answer(report: &LessonRunReport) -> String {
    report
        .holdout_attempts
        .first()
        .map(|attempt| attempt.response.clone())
        .unwrap_or_else(|| "NoAnswer".to_owned())
}

pub(super) fn grounded_chat_answer(
    understanding: &DialogUnderstanding,
    policy: &ResponsePolicyDecision,
) -> String {
    format!(
        "policy={} | grounded={} | frame={}",
        policy.policy_label,
        understanding.act.label(),
        understanding.frame_label
    )
}

pub(super) fn report_artifacts(reports: &[LessonRunReport]) -> Vec<ArtifactRef> {
    reports
        .iter()
        .flat_map(|report| report.skill_report.artifacts.iter().cloned())
        .collect()
}
