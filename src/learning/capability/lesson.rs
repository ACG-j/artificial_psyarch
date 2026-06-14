use serde::{Deserialize, Serialize};

use crate::core::ap::{Feedback, TeacherMode};
use crate::learning::model::{
    FeedbackPolicy, LearningInput, LearningMaterial, LearningSource, Lesson, LessonTask,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapabilityLesson {
    pub skill_id: String,
    pub domain: String,
    pub train: Lesson,
    pub probes: CapabilityProbeSet,
}

impl CapabilityLesson {
    pub fn new(
        skill_id: impl Into<String>,
        domain: impl Into<String>,
        train: Lesson,
        probes: CapabilityProbeSet,
    ) -> Self {
        Self {
            skill_id: skill_id.into(),
            domain: domain.into(),
            train,
            probes,
        }
    }

    pub fn from_tasks(
        skill_id: impl Into<String>,
        domain: impl Into<String>,
        train_id: impl Into<String>,
        train_tasks: Vec<LessonTask>,
        probes: CapabilityProbeSet,
    ) -> Self {
        let domain = domain.into();
        Self::new(
            skill_id,
            domain.clone(),
            feedback_lesson(train_id, domain, train_tasks),
            probes,
        )
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapabilityProbeSet {
    pub teacher_off: Vec<ProbeLesson>,
    pub cold_retest: Vec<ProbeLesson>,
    pub holdout: Vec<ProbeLesson>,
    pub feature_only: Vec<ProbeLesson>,
    pub no_feature: Vec<ProbeLesson>,
    pub shuffled_expected: Vec<ProbeLesson>,
}

impl CapabilityProbeSet {
    pub fn teacher_off(mut self, lesson: ProbeLesson) -> Self {
        self.teacher_off.push(lesson);
        self
    }

    pub fn holdout(mut self, lesson: ProbeLesson) -> Self {
        self.holdout.push(lesson);
        self
    }

    pub fn no_feature(mut self, lesson: ProbeLesson) -> Self {
        self.no_feature.push(lesson);
        self
    }

    pub fn shuffled_expected(mut self, lesson: ProbeLesson) -> Self {
        self.shuffled_expected.push(lesson);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProbeLesson {
    pub lesson: Lesson,
    pub expected_accuracy: AccuracyExpectation,
}

impl ProbeLesson {
    pub fn pass_all(
        id: impl Into<String>,
        domain: impl Into<String>,
        tasks: Vec<LessonTask>,
    ) -> Self {
        Self {
            lesson: teacher_off_lesson(id, domain, tasks),
            expected_accuracy: AccuracyExpectation::AtLeast(1.0),
        }
    }

    pub fn fail_at_most(
        id: impl Into<String>,
        domain: impl Into<String>,
        tasks: Vec<LessonTask>,
        max_accuracy: f32,
    ) -> Self {
        Self {
            lesson: teacher_off_lesson(id, domain, tasks),
            expected_accuracy: AccuracyExpectation::AtMost(max_accuracy),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AccuracyExpectation {
    AtLeast(f32),
    AtMost(f32),
}

impl AccuracyExpectation {
    pub fn passed(self, accuracy: f32) -> bool {
        match self {
            Self::AtLeast(minimum) => accuracy >= minimum,
            Self::AtMost(maximum) => accuracy <= maximum,
        }
    }
}

fn feedback_lesson(id: impl Into<String>, domain: String, tasks: Vec<LessonTask>) -> Lesson {
    LearningInput::new(
        LearningSource::User,
        LearningMaterial::TaskSet(tasks),
        format!("train capability::{domain}"),
        TeacherMode::FeedbackOnly,
        FeedbackPolicy::AutomaticExaminer,
    )
    .into_lesson(id)
}

fn teacher_off_lesson(
    id: impl Into<String>,
    domain: impl Into<String>,
    tasks: Vec<LessonTask>,
) -> Lesson {
    LearningInput::new(
        LearningSource::User,
        LearningMaterial::TaskSet(tasks),
        format!("probe capability::{}", domain.into()),
        TeacherMode::TeacherOff,
        FeedbackPolicy::NoFeedback,
    )
    .into_lesson(id)
}

pub fn probe_passed(feedback: Option<Feedback>) -> bool {
    feedback == Some(Feedback::Reward)
}
