use serde::{Deserialize, Serialize};

use crate::core::ap::TeacherMode;
use crate::learning::agent::{LearnableAgent, LearnedSkillPackage};
use crate::learning::runner::LessonRunner;

use super::lesson::{AccuracyExpectation, CapabilityLesson, ProbeLesson};
use super::report::{CapabilityProbeReport, CapabilityProbeSummary};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeKind {
    Train,
    Reload,
    TeacherOff,
    ColdRetest,
    Holdout,
    FeatureOnly,
    NoFeature,
    ShuffledExpected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityProbeRunner {
    pub domain: String,
}

impl CapabilityProbeRunner {
    pub fn new(domain: impl Into<String>) -> Self {
        Self {
            domain: domain.into(),
        }
    }

    pub fn run(&self, capability: &CapabilityLesson) -> CapabilityProbeReport {
        let mut agent = LearnableAgent::new(&self.domain);
        self.run_with_agent(&mut agent, capability)
    }

    pub fn run_with_agent(
        &self,
        agent: &mut LearnableAgent,
        capability: &CapabilityLesson,
    ) -> CapabilityProbeReport {
        let runner = LessonRunner::new(&self.domain);
        let train_report = runner.run_with_agent(agent, &capability.train);
        let package = agent.export_skill_package(&capability.skill_id, &capability.train.lesson_id);
        let reload = self.reload_summary(&runner, package, &capability.train);
        let probes = self.run_probe_set(&runner, agent, capability);

        CapabilityProbeReport {
            skill_id: capability.skill_id.clone(),
            domain: capability.domain.clone(),
            train: CapabilityProbeSummary::from_training_attempts(
                capability.train.lesson_id.clone(),
                train_report.train_attempts,
                AccuracyExpectation::AtLeast(1.0),
            ),
            reload,
            probes,
        }
    }

    fn reload_summary(
        &self,
        runner: &LessonRunner,
        package: LearnedSkillPackage,
        train_lesson: &crate::learning::model::Lesson,
    ) -> CapabilityProbeSummary {
        let mut reloaded = LearnableAgent::from_skill_package(package);
        let report = runner.run_probe_with_agent(&mut reloaded, train_lesson);
        CapabilityProbeSummary::from_attempts(
            ProbeKind::Reload,
            train_lesson.lesson_id.clone(),
            report.holdout_attempts,
            AccuracyExpectation::AtLeast(1.0),
        )
    }

    fn run_probe_set(
        &self,
        runner: &LessonRunner,
        agent: &mut LearnableAgent,
        capability: &CapabilityLesson,
    ) -> Vec<CapabilityProbeSummary> {
        [
            (ProbeKind::TeacherOff, &capability.probes.teacher_off),
            (ProbeKind::ColdRetest, &capability.probes.cold_retest),
            (ProbeKind::Holdout, &capability.probes.holdout),
            (ProbeKind::FeatureOnly, &capability.probes.feature_only),
            (ProbeKind::NoFeature, &capability.probes.no_feature),
            (
                ProbeKind::ShuffledExpected,
                &capability.probes.shuffled_expected,
            ),
        ]
        .into_iter()
        .flat_map(|(kind, lessons)| self.run_probe_group(runner, agent, kind, lessons))
        .collect()
    }

    fn run_probe_group(
        &self,
        runner: &LessonRunner,
        agent: &mut LearnableAgent,
        kind: ProbeKind,
        lessons: &[ProbeLesson],
    ) -> Vec<CapabilityProbeSummary> {
        lessons
            .iter()
            .map(|probe| self.run_probe(runner, agent, kind, probe))
            .collect()
    }

    fn run_probe(
        &self,
        runner: &LessonRunner,
        agent: &mut LearnableAgent,
        kind: ProbeKind,
        probe: &ProbeLesson,
    ) -> CapabilityProbeSummary {
        debug_assert_eq!(probe.lesson.teacher_mode, TeacherMode::TeacherOff);
        let report = runner.run_probe_with_agent(agent, &probe.lesson);
        CapabilityProbeSummary::from_attempts(
            kind,
            probe.lesson.lesson_id.clone(),
            report.holdout_attempts,
            probe.expected_accuracy,
        )
    }
}
