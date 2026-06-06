use artificial_psyarch::ap::{Feedback, TeacherMode};
use artificial_psyarch::learning::{
    ArtifactKind, ArtifactRef, FeedbackPolicy, LearningInput, LearningMaterial, LearningSource,
    LessonTask, MaterialStimulus, SkillReport, SkillReportStatus,
};
use artificial_psyarch::skill_registry::SkillBoundary;

#[test]
fn learning_input_from_llm_can_be_converted_to_trainable_lesson() {
    let input = LearningInput::new(
        LearningSource::Llm {
            provider: "local".to_owned(),
            model: "teacher".to_owned(),
        },
        LearningMaterial::TaskSet(vec![
            LessonTask::new(
                "shape-0",
                MaterialStimulus::Text("draw horizontal".to_owned()),
            )
            .with_expected_action("DrawHorizontal")
            .with_rubric("reward only if the action follows the relation"),
        ]),
        "learn coordinate relation actions",
        TeacherMode::FeedbackOnly,
        FeedbackPolicy::LlmScored,
    );

    let lesson = input.into_lesson("lesson-geometry-0");

    assert_eq!(lesson.lesson_id, "lesson-geometry-0");
    assert_eq!(lesson.task_count(), 1);
    assert!(lesson.is_trainable());
    assert!(lesson.allow_memory_write);
}

#[test]
fn teacher_off_learning_input_is_not_trainable() {
    let input = LearningInput::new(
        LearningSource::User,
        LearningMaterial::text("probe without feedback"),
        "probe AP without writing memory",
        TeacherMode::TeacherOff,
        FeedbackPolicy::NoFeedback,
    );

    let lesson = input.into_lesson("lesson-probe-0");

    assert!(!lesson.is_trainable());
    assert!(!lesson.allow_memory_write);
}

#[test]
fn skill_report_exports_manifest_only_after_verified_holdout() {
    let mut report = SkillReport::new(
        "skill.demo",
        "lesson-demo",
        SkillBoundary::new("demo", 1, 8),
    );
    report.record_train_attempt(Feedback::Reward);
    report.record_holdout_attempt(Feedback::Reward);

    let report = report.finalize();
    let manifest = report.to_manifest("demo").unwrap();

    assert_eq!(report.status, SkillReportStatus::Verified);
    assert_eq!(manifest.skill_id, "skill.demo");
    assert_eq!(manifest.evidence.train_accuracy, 1.0);
    assert_eq!(manifest.evidence.holdout_accuracy, 1.0);
    assert_eq!(manifest.evidence.sample_count, 2);
}

#[test]
fn artifact_refs_cover_image_and_audio_outputs() {
    let image = ArtifactRef::new("img-0", ArtifactKind::Image, "file:///tmp/result.png")
        .with_mime_type("image/png");
    let audio = ArtifactRef::new("aud-0", ArtifactKind::Audio, "file:///tmp/result.wav")
        .with_mime_type("audio/wav");

    assert_eq!(image.kind, ArtifactKind::Image);
    assert_eq!(image.mime_type.as_deref(), Some("image/png"));
    assert_eq!(audio.kind, ArtifactKind::Audio);
    assert_eq!(audio.mime_type.as_deref(), Some("audio/wav"));
}
