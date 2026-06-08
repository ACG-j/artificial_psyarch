use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::core::ap::{Feedback, MemoryEvent, MemoryStore, TeacherMode};
use crate::learning::math::ArithmeticSkill;
use crate::learning::model::{ArtifactKind, ArtifactRef, Lesson, LessonTask, MaterialStimulus};
use crate::learning::scaffold::EducationIntervention;

#[derive(Debug, Clone)]
pub struct LearnableAgent {
    domain: String,
    memory: MemoryStore<usize>,
    actions: Vec<String>,
}

impl LearnableAgent {
    pub fn new(domain: impl Into<String>) -> Self {
        Self {
            domain: domain.into(),
            memory: MemoryStore::default(),
            actions: Vec::new(),
        }
    }

    pub fn domain(&self) -> &str {
        &self.domain
    }

    pub fn memory_rows(&self) -> usize {
        self.memory.events().len()
    }

    pub fn prepare_lesson(&mut self, lesson: &Lesson) {
        for action in lesson.tasks.iter().filter_map(expected_action) {
            self.intern_action(action);
        }
    }

    pub fn respond(&mut self, task: &LessonTask, mode: TeacherMode) -> String {
        match visible_expected_action(task, mode) {
            Some(action) => action.to_owned(),
            None if mode.exploration_enabled() => self.explore_action(task),
            None => self.recall_action(task),
        }
    }

    pub fn respond_with_intervention(
        &mut self,
        task: &LessonTask,
        mode: TeacherMode,
        intervention: &EducationIntervention,
    ) -> String {
        self.biased_action(intervention)
            .unwrap_or_else(|| self.respond_without_answer_visibility(task, mode))
    }

    pub fn learn_from_feedback(
        &mut self,
        lesson: &Lesson,
        task: &LessonTask,
        response: &str,
        feedback: Feedback,
        mode: TeacherMode,
    ) {
        if !lesson.allows_learning(mode) {
            return;
        }
        let action = self.intern_action(response);
        self.memory.write(MemoryEvent {
            context: self.domain.clone(),
            state_id: stimulus_key(&task.stimulus),
            action,
            feedback,
        });
    }

    pub fn export_skill_package(
        &self,
        skill_id: impl Into<String>,
        lesson_id: impl Into<String>,
    ) -> LearnedSkillPackage {
        LearnedSkillPackage {
            skill_id: skill_id.into(),
            lesson_id: lesson_id.into(),
            domain: self.domain.clone(),
            actions: self.actions.clone(),
            memory_events: self.memory.events().to_vec(),
        }
    }

    pub fn from_skill_package(package: LearnedSkillPackage) -> Self {
        let mut agent = Self::new(package.domain);
        agent.actions = package.actions;
        for event in package.memory_events {
            agent.memory.write(event);
        }
        agent
    }

    pub fn merge_skill_package(&mut self, package: LearnedSkillPackage) {
        let action_map = self.merge_actions(package.actions);
        for event in package.memory_events {
            self.merge_memory_event(event, &action_map, &package.domain);
        }
    }

    pub fn artifact_ref(&self, lesson_id: &str) -> ArtifactRef {
        ArtifactRef::new(
            format!("skill-package-{lesson_id}"),
            ArtifactKind::SkillPackage,
            format!("memory://{}/{}", self.domain, lesson_id),
        )
    }

    fn recall_action(&self, task: &LessonTask) -> String {
        self.positive_action_ids(task)
            .map(|ids| self.best_action(task, ids))
            .or_else(|| self.arithmetic_answer(task))
            .unwrap_or_else(|| fallback_response(&task.stimulus).to_owned())
    }

    fn respond_without_answer_visibility(&self, task: &LessonTask, mode: TeacherMode) -> String {
        if mode.exploration_enabled() {
            self.explore_action(task)
        } else {
            self.recall_action(task)
        }
    }

    fn biased_action(&mut self, intervention: &EducationIntervention) -> Option<String> {
        let action = strongest_action_bias(intervention)?;
        self.intern_action(action);
        Some(action.to_owned())
    }

    fn arithmetic_answer(&self, task: &LessonTask) -> Option<String> {
        ArithmeticSkill::from_events(&self.actions, self.memory.events()).answer(task)
    }

    fn explore_action(&self, task: &LessonTask) -> String {
        self.action_ids()
            .map(|ids| self.best_action(task, ids))
            .unwrap_or_else(|| fallback_response(&task.stimulus).to_owned())
    }

    fn best_action(&self, task: &LessonTask, ids: Vec<usize>) -> String {
        let action = self
            .memory
            .best_action(&self.domain, &stimulus_key(&task.stimulus), &ids);
        self.actions[action].clone()
    }

    fn action_ids(&self) -> Option<Vec<usize>> {
        (!self.actions.is_empty()).then(|| (0..self.actions.len()).collect())
    }

    fn positive_action_ids(&self, task: &LessonTask) -> Option<Vec<usize>> {
        let state_id = stimulus_key(&task.stimulus);
        let ids: Vec<_> = (0..self.actions.len())
            .filter(|action| self.memory.score_action(&self.domain, &state_id, *action) > 0)
            .collect();
        (!ids.is_empty()).then_some(ids)
    }

    fn intern_action(&mut self, action: &str) -> usize {
        self.actions
            .iter()
            .position(|candidate| candidate == action)
            .unwrap_or_else(|| self.push_action(action))
    }

    fn push_action(&mut self, action: &str) -> usize {
        self.actions.push(action.to_owned());
        self.actions.len() - 1
    }

    fn merge_actions(&mut self, actions: Vec<String>) -> Vec<usize> {
        actions
            .iter()
            .map(|action| self.intern_action(action))
            .collect()
    }

    fn merge_memory_event(
        &mut self,
        event: MemoryEvent<usize>,
        action_map: &[usize],
        package_domain: &str,
    ) {
        let Some(action) = action_map.get(event.action).copied() else {
            return;
        };
        self.memory.write(MemoryEvent {
            context: merged_context(&event.context, package_domain, &self.domain),
            state_id: event.state_id,
            action,
            feedback: event.feedback,
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedSkillPackage {
    pub skill_id: String,
    pub lesson_id: String,
    pub domain: String,
    pub actions: Vec<String>,
    pub memory_events: Vec<MemoryEvent<usize>>,
}

fn merged_context(event_context: &str, package_domain: &str, agent_domain: &str) -> String {
    if event_context == package_domain {
        agent_domain.to_owned()
    } else {
        event_context.to_owned()
    }
}

trait LessonLearningGate {
    fn allows_learning(&self, mode: TeacherMode) -> bool;
}

impl LessonLearningGate for Lesson {
    fn allows_learning(&self, mode: TeacherMode) -> bool {
        self.is_trainable() && mode.memory_write_enabled()
    }
}

pub fn lesson_action_candidates(lesson: &Lesson) -> Vec<String> {
    lesson
        .tasks
        .iter()
        .filter_map(expected_action)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn visible_expected_action(task: &LessonTask, mode: TeacherMode) -> Option<&str> {
    mode.answer_visible_to_learner()
        .then(|| expected_action(task))
        .flatten()
}

fn expected_action(task: &LessonTask) -> Option<&str> {
    task.expected_action.as_deref()
}

fn strongest_action_bias(intervention: &EducationIntervention) -> Option<&str> {
    intervention
        .action_biases
        .iter()
        .max_by(|left, right| left.strength.total_cmp(&right.strength))
        .map(|bias| bias.action.as_str())
}

fn fallback_response(stimulus: &MaterialStimulus) -> &'static str {
    match stimulus_kind(stimulus) {
        StimulusKind::Text => "ObserveText",
        StimulusKind::Json => "ObserveJson",
        StimulusKind::Image => "ObserveImage",
        StimulusKind::Audio => "ObserveAudio",
    }
}

fn stimulus_key(stimulus: &MaterialStimulus) -> String {
    format!(
        "{}:{}",
        stimulus_kind(stimulus).key_prefix(),
        stimulus_value(stimulus)
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StimulusKind {
    Text,
    Json,
    Image,
    Audio,
}

impl StimulusKind {
    fn key_prefix(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Json => "json",
            Self::Image => "image",
            Self::Audio => "audio",
        }
    }
}

fn stimulus_kind(stimulus: &MaterialStimulus) -> StimulusKind {
    match stimulus {
        MaterialStimulus::Text(_) => StimulusKind::Text,
        MaterialStimulus::Json(_) => StimulusKind::Json,
        MaterialStimulus::ImageRef(_) => StimulusKind::Image,
        MaterialStimulus::AudioRef(_) => StimulusKind::Audio,
    }
}

fn stimulus_value(stimulus: &MaterialStimulus) -> String {
    match stimulus {
        MaterialStimulus::Text(text) => text.clone(),
        MaterialStimulus::Json(value) => value.to_string(),
        MaterialStimulus::ImageRef(artifact) | MaterialStimulus::AudioRef(artifact) => {
            artifact.uri.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learning::model::{FeedbackPolicy, LearningInput, LearningMaterial, LearningSource};

    #[test]
    fn agent_learns_mapping_and_recalls_teacher_off() {
        let lesson = LearningInput::new(
            LearningSource::User,
            LearningMaterial::TaskSet(vec![
                LessonTask::new("shape-0", MaterialStimulus::Text("red circle".to_owned()))
                    .with_expected_action("ClassifyRedCircle"),
            ]),
            "classify shape",
            TeacherMode::FeedbackOnly,
            FeedbackPolicy::AutomaticExaminer,
        )
        .into_lesson("lesson-shape");
        let mut agent = LearnableAgent::new("test");

        let before = agent.respond(&lesson.tasks[0], TeacherMode::TeacherOff);
        agent.learn_from_feedback(
            &lesson,
            &lesson.tasks[0],
            "ClassifyRedCircle",
            Feedback::Reward,
            TeacherMode::FeedbackOnly,
        );
        let after = agent.respond(&lesson.tasks[0], TeacherMode::TeacherOff);

        assert_eq!(before, "ObserveText");
        assert_eq!(after, "ClassifyRedCircle");
        assert_eq!(agent.memory_rows(), 1);
    }

    #[test]
    fn teacher_off_feedback_does_not_write_memory() {
        let lesson = LearningInput::new(
            LearningSource::User,
            LearningMaterial::TaskSet(vec![
                LessonTask::new("shape-0", MaterialStimulus::Text("red circle".to_owned()))
                    .with_expected_action("ClassifyRedCircle"),
            ]),
            "probe",
            TeacherMode::FeedbackOnly,
            FeedbackPolicy::AutomaticExaminer,
        )
        .into_lesson("lesson-shape");
        let mut agent = LearnableAgent::new("test");

        agent.learn_from_feedback(
            &lesson,
            &lesson.tasks[0],
            "ClassifyRedCircle",
            Feedback::Reward,
            TeacherMode::TeacherOff,
        );

        assert_eq!(agent.memory_rows(), 0);
    }

    #[test]
    fn teacher_off_intervention_without_bias_does_not_reveal_expected_action() {
        let task = LessonTask::new("shape-0", MaterialStimulus::Text("red circle".to_owned()))
            .with_expected_action("ClassifyRedCircle");
        let mut agent = LearnableAgent::new("test");

        let response = agent.respond_with_intervention(
            &task,
            TeacherMode::TeacherOff,
            &EducationIntervention::empty(),
        );

        assert_eq!(response, "ObserveText");
    }
}
