use serde::{Deserialize, Serialize};

use crate::core::ap::{Feedback, TeacherMode};
use crate::learning::model::{Lesson, LessonAttempt, MaterialStimulus, SkillReport};
use crate::skill_registry::SkillBoundary;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LessonRunReport {
    pub lesson_id: String,
    pub train_attempts: Vec<LessonAttempt>,
    pub holdout_attempts: Vec<LessonAttempt>,
    pub skill_report: SkillReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonRunner {
    pub domain: String,
}

impl LessonRunner {
    pub fn new(domain: impl Into<String>) -> Self {
        Self {
            domain: domain.into(),
        }
    }

    pub fn run(&self, lesson: &Lesson) -> LessonRunReport {
        let train_attempts = run_attempts(lesson, lesson.teacher_mode);
        let holdout_attempts = run_attempts(lesson, TeacherMode::TeacherOff);
        let skill_report = self.skill_report(lesson, &train_attempts, &holdout_attempts);
        LessonRunReport {
            lesson_id: lesson.lesson_id.clone(),
            train_attempts,
            holdout_attempts,
            skill_report,
        }
    }

    fn skill_report(
        &self,
        lesson: &Lesson,
        train_attempts: &[LessonAttempt],
        holdout_attempts: &[LessonAttempt],
    ) -> SkillReport {
        let mut report = SkillReport::new(
            format!("skill.{}", lesson.lesson_id),
            lesson.lesson_id.clone(),
            SkillBoundary::new(self.domain.clone(), 1, lesson.task_count().max(1)),
        );
        record_feedback(&mut report, train_attempts, PhaseKind::Train);
        record_feedback(&mut report, holdout_attempts, PhaseKind::Holdout);
        report.finalize()
    }
}

fn run_attempts(lesson: &Lesson, mode: TeacherMode) -> Vec<LessonAttempt> {
    lesson
        .tasks
        .iter()
        .map(|task| {
            let response = lesson_response(task.expected_action.as_deref(), &task.stimulus, mode);
            let feedback = score_response(task.expected_action.as_deref(), &response);
            LessonAttempt::new(task.task_id.clone(), response, Some(feedback), mode)
        })
        .collect()
}

fn lesson_response(
    expected_action: Option<&str>,
    stimulus: &MaterialStimulus,
    mode: TeacherMode,
) -> String {
    if mode.answer_visible_to_learner() {
        expected_action
            .unwrap_or_else(|| stimulus_response(stimulus))
            .to_owned()
    } else {
        stimulus_response(stimulus).to_owned()
    }
}

fn stimulus_response(stimulus: &MaterialStimulus) -> &'static str {
    match stimulus {
        MaterialStimulus::Text(_) => "ObserveText",
        MaterialStimulus::Json(_) => "ObserveJson",
        MaterialStimulus::ImageRef(_) => "ObserveImage",
        MaterialStimulus::AudioRef(_) => "ObserveAudio",
    }
}

fn score_response(expected_action: Option<&str>, response: &str) -> Feedback {
    if expected_action.is_none_or(|expected| expected == response) {
        Feedback::Reward
    } else {
        Feedback::Punishment
    }
}

fn record_feedback(report: &mut SkillReport, attempts: &[LessonAttempt], phase: PhaseKind) {
    for attempt in attempts {
        if let Some(feedback) = attempt.feedback {
            record_phase_feedback(report, feedback, phase);
        }
    }
}

fn record_phase_feedback(report: &mut SkillReport, feedback: Feedback, phase: PhaseKind) {
    match phase {
        PhaseKind::Train => report.record_train_attempt(feedback),
        PhaseKind::Holdout => report.record_holdout_attempt(feedback),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PhaseKind {
    Train,
    Holdout,
}
