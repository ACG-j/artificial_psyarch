mod intervention;
mod phase;
mod report;
mod runner;

pub use intervention::{ActionBias, EducationIntervention, ScaffoldFeedback};
pub use phase::{ScaffoldPhase, ScaffoldPhaseId, TeacherSignalPolicy};
pub use report::{ScaffoldAttempt, ScaffoldPhaseReport, ScaffoldRunReport};
pub use runner::ScaffoldRunner;

#[cfg(test)]
mod tests {
    use crate::core::ap::TeacherMode;
    use crate::learning::agent::LearnableAgent;
    use crate::learning::model::{
        FeedbackPolicy, LearningInput, LearningMaterial, LearningSource, LessonTask,
        MaterialStimulus,
    };

    use super::*;

    #[test]
    fn default_scaffold_path_matches_teacher_fade_protocol() {
        let phases = ScaffoldPhase::default_path();

        assert_eq!(
            phases
                .iter()
                .map(|phase| phase.phase_id)
                .collect::<Vec<_>>(),
            vec![
                ScaffoldPhaseId::Demonstrate,
                ScaffoldPhaseId::StrongScaffold,
                ScaffoldPhaseId::WeakScaffold,
                ScaffoldPhaseId::FeedbackOnly,
                ScaffoldPhaseId::TeacherOff,
                ScaffoldPhaseId::ColdRetest,
            ]
        );
        assert!(phases[4].teacher_signal.is_empty());
        assert!(phases[5].teacher_signal.is_empty());
    }

    #[test]
    fn scaffold_runner_strips_teacher_packet_in_teacher_off() {
        let lesson = simple_lesson();
        let mut agent = LearnableAgent::new("scaffold-test");

        let report = ScaffoldRunner::new("skill.shape").run(&mut agent, &lesson);

        assert!(report.teacher_off_clean());
        assert_eq!(report.teacher_off_accuracy(), 1.0);
        assert_eq!(report.cold_retest_accuracy(), 1.0);
    }

    #[test]
    fn feedback_only_phase_has_no_action_bias_but_writes_memory() {
        let lesson = simple_lesson();
        let mut agent = LearnableAgent::new("feedback-only-scaffold");
        let phases = vec![ScaffoldPhase::new(ScaffoldPhaseId::FeedbackOnly, 0.72)];

        let report = ScaffoldRunner::new("skill.feedback")
            .with_phases(phases)
            .run(&mut agent, &lesson);
        let attempt = &report.phases[0].attempts[0];

        assert!(attempt.teacher_packet.state_items.is_empty());
        assert!(attempt.teacher_packet.action_biases.is_empty());
        assert!(attempt.memory_write_enabled);
        assert_eq!(agent.memory_rows(), 1);
    }

    fn simple_lesson() -> crate::learning::Lesson {
        LearningInput::new(
            LearningSource::User,
            LearningMaterial::TaskSet(vec![
                LessonTask::new("shape-0", MaterialStimulus::Text("red circle".to_owned()))
                    .with_expected_action("ClassifyRedCircle"),
            ]),
            "classify shape",
            TeacherMode::FeedbackOnly,
            FeedbackPolicy::AutomaticExaminer,
        )
        .into_lesson("shape-scaffold")
    }
}
