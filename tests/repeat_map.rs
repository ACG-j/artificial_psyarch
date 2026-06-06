use artificial_psyarch::ap::TeacherMode;
use artificial_psyarch::repeat_map::{RepeatMapLearner, RepeatMapWorld, run_phase, train_repeats};

#[test]
fn feedback_memory_learns_and_holds_under_teacher_off() {
    let world = RepeatMapWorld::new("alpha", 1103, 12);
    let mut learner = RepeatMapLearner::default();

    let pretest = run_phase(&world, &mut learner, TeacherMode::TeacherOff);
    assert_eq!(pretest.total, 12);
    assert!(pretest.accuracy < 1.0);
    assert_eq!(learner.memory_len(), 0);
    assert!(pretest.traces.iter().all(|trace| {
        !trace.feedback_visible_to_learner
            && !trace.memory_write_enabled
            && trace.examiner_private_scoring
            && !trace.answer_visible_to_learner
    }));

    let train = train_repeats(&world, &mut learner, 4);
    assert_eq!(train.len(), 4);
    assert_eq!(train.last().unwrap().accuracy, 1.0);
    assert!(learner.memory_len() > 0);

    let holdout = run_phase(&world, &mut learner, TeacherMode::TeacherOff);
    assert_eq!(holdout.accuracy, 1.0);
    assert!(holdout.traces.iter().all(|trace| {
        !trace.feedback_visible_to_learner
            && !trace.memory_write_enabled
            && trace.examiner_private_scoring
            && !trace.answer_visible_to_learner
    }));
}

#[test]
fn skill_package_reload_preserves_acquired_mapping() {
    let world = RepeatMapWorld::new("alpha", 2207, 12);
    let mut learner = RepeatMapLearner::default();
    train_repeats(&world, &mut learner, 4);

    let package = learner.export_skill_package("repeat-map-alpha");
    let mut reloaded = RepeatMapLearner::from_skill_package(package);
    let reload_holdout = run_phase(&world, &mut reloaded, TeacherMode::TeacherOff);

    assert_eq!(reload_holdout.accuracy, 1.0);
}

#[test]
fn beta_context_relearning_does_not_need_hidden_answers() {
    let alpha = RepeatMapWorld::new("alpha", 3301, 12);
    let beta = RepeatMapWorld::new("beta", 3301, 12);
    let mut learner = RepeatMapLearner::default();

    train_repeats(&alpha, &mut learner, 4);
    let alpha_holdout = run_phase(&alpha, &mut learner, TeacherMode::TeacherOff);
    assert_eq!(alpha_holdout.accuracy, 1.0);

    let beta_first = run_phase(&beta, &mut learner, TeacherMode::FeedbackOnly);
    assert!(beta_first.accuracy < 1.0);

    let beta_train = train_repeats(&beta, &mut learner, 3);
    assert_eq!(beta_train.last().unwrap().accuracy, 1.0);

    let beta_holdout = run_phase(&beta, &mut learner, TeacherMode::TeacherOff);
    assert_eq!(beta_holdout.accuracy, 1.0);
}
