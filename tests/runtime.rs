use artificial_psyarch::ap::{Feedback, TeacherMode};
use artificial_psyarch::prediction::CognitiveFeelingKind;
use artificial_psyarch::runtime::{
    APV21Runtime, ActionFeedback, RuntimeObservation, RuntimeTickInput, TeacherSignal,
};

#[test]
fn runtime_learns_action_feedback_and_uses_it_teacher_off() {
    let mut runtime = APV21Runtime::default();
    let observation = RuntimeObservation::new("door", "closed", ["sensor::handle"]);

    let train = runtime.train_feedback(observation.clone(), "push", Feedback::Reward);
    assert!(train.memory_frame_written);
    assert_eq!(runtime.memory().frames().len(), 1);

    let probe = runtime.tick(RuntimeTickInput {
        observation,
        actions: vec!["pull".to_owned(), "push".to_owned()],
        teacher: TeacherSignal::new(TeacherMode::TeacherOff),
        feedback: None,
        actual_successor: None,
    });

    assert_eq!(probe.selected_action.as_deref(), Some("push"));
    assert!(!probe.memory_frame_written);
    assert!(!probe.teacher_audit.feedback_visible_to_learner);
    assert!(!probe.teacher_audit.memory_write_enabled);
    assert!(probe.prediction.energy_for("feedback::Reward") > 0.0);
    assert!(matches!(
        probe.feeling.kind,
        CognitiveFeelingKind::Closure | CognitiveFeelingKind::Uncertainty
    ));
}

#[test]
fn runtime_teacher_off_feedback_does_not_write_memory() {
    let mut runtime = APV21Runtime::default();
    let observation = RuntimeObservation::new("door", "closed", ["sensor::handle"]);

    let trace = runtime.tick(RuntimeTickInput {
        observation,
        actions: vec!["push".to_owned()],
        teacher: TeacherSignal::new(TeacherMode::TeacherOff),
        feedback: Some(ActionFeedback::reward("push")),
        actual_successor: Some("feedback::Reward".to_owned()),
    });

    assert!(trace.feedback_written);
    assert!(!trace.memory_frame_written);
    assert!(runtime.memory().frames().is_empty());
}

#[test]
fn runtime_teacher_action_bias_is_stripped_outside_teacher_on() {
    let observation = RuntimeObservation::new("door", "closed", ["sensor::handle"]);
    let actions = vec!["pull".to_owned(), "push".to_owned()];

    let mut fade_runtime = APV21Runtime::default();
    let fade = fade_runtime.tick(RuntimeTickInput {
        observation: observation.clone(),
        actions: actions.clone(),
        teacher: TeacherSignal::new(TeacherMode::Fade).with_suggested_action("push"),
        feedback: None,
        actual_successor: None,
    });
    assert_eq!(fade.selected_action.as_deref(), Some("pull"));

    let mut teacher_on_runtime = APV21Runtime::default();
    let teacher_on = teacher_on_runtime.tick(RuntimeTickInput {
        observation,
        actions,
        teacher: TeacherSignal::new(TeacherMode::TeacherOn).with_suggested_action("push"),
        feedback: None,
        actual_successor: None,
    });
    assert_eq!(teacher_on.selected_action.as_deref(), Some("push"));
}
