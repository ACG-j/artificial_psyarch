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
    assert!(train.memory_snapshot.is_some());
    assert_eq!(runtime.memory().frames().len(), 1);
    assert_eq!(runtime.memory().snapshots().len(), 1);
    assert!(
        runtime.memory().snapshots()[0]
            .state_field_items
            .contains(&"action::push".to_owned())
    );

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
    assert!(probe.prediction.package.energy_for("feedback::Reward") > 0.0);
    assert_eq!(probe.prediction.bn_trace.recall_count, 1);
    assert_eq!(
        probe.prediction.cstar_trace.strongest_key.as_deref(),
        Some("feedback::Reward")
    );
    assert!(
        probe
            .r_state
            .heads
            .iter()
            .any(|head| head.head == "high_real")
    );
    assert!(
        probe
            .r_state
            .heads
            .iter()
            .any(|head| head.head == "high_virtual")
    );
    assert!(
        probe
            .r_state
            .selected_keys
            .contains(&"state::closed".to_owned())
    );
    assert!(probe.prediction_validation.actual.is_none());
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
    assert!(trace.memory_snapshot.is_none());
    assert_eq!(
        trace.prediction_validation.unexpected,
        vec!["feedback::Reward".to_owned()]
    );
    assert!(runtime.memory().frames().is_empty());
}

#[test]
fn runtime_prediction_validation_reports_matched_successor() {
    let mut runtime = APV21Runtime::default();
    let observation = RuntimeObservation::new("door", "closed", ["sensor::handle"]);
    runtime.train_feedback(observation.clone(), "push", Feedback::Reward);

    let trace = runtime.tick(RuntimeTickInput {
        observation,
        actions: vec!["push".to_owned()],
        teacher: TeacherSignal::new(TeacherMode::TeacherOff),
        feedback: None,
        actual_successor: Some("feedback::Reward".to_owned()),
    });

    assert_eq!(
        trace.prediction_validation.matched,
        vec!["feedback::Reward".to_owned()]
    );
    assert!(trace.prediction_validation.mismatch_ratio < 1.0);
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
