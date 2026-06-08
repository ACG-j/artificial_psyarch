use artificial_psyarch::ap::{Feedback, TeacherMode};
use artificial_psyarch::language_core::{
    LanguageFrame, LanguageGroundingLearner, LanguageGroundingWorld, run_language_grounding_phase,
    train_language_grounding,
};

#[test]
fn language_grounding_learns_state_frames_and_holds_teacher_off() {
    let world = LanguageGroundingWorld::canonical();
    let mut learner = LanguageGroundingLearner::default();

    let pretest = run_language_grounding_phase(
        world.holdout_items(),
        &world,
        &mut learner,
        TeacherMode::TeacherOff,
    );
    assert!(pretest.accuracy < 1.0);

    let train = train_language_grounding(&world, &mut learner, 5);
    assert_eq!(train.last().unwrap().accuracy, 1.0);
    assert!(learner.memory_rows() > 0);

    let memory_before_holdout = learner.memory_rows();
    let holdout = run_language_grounding_phase(
        world.holdout_items(),
        &world,
        &mut learner,
        TeacherMode::TeacherOff,
    );

    assert_eq!(holdout.accuracy, 1.0);
    assert_eq!(learner.memory_rows(), memory_before_holdout);
    assert!(holdout.traces.iter().all(|trace| {
        !trace.feedback_visible_to_learner
            && !trace.memory_write_enabled
            && !trace.answer_visible_to_learner
    }));
}

#[test]
fn language_grounding_uses_context_cues_not_stimulus_id_lookup() {
    let world = LanguageGroundingWorld::canonical();
    let mut learner = LanguageGroundingLearner::default();
    train_language_grounding(&world, &mut learner, 5);

    let regret = &world.holdout_items()[2];
    assert_eq!(learner.predict_frame(regret), LanguageFrame::REGRET);
    assert_eq!(
        world.commit_frame(regret, learner.predict_frame(regret)),
        Feedback::Reward
    );

    let fear = &world.holdout_items()[4];
    assert_eq!(learner.predict_frame(fear), LanguageFrame::FEAR);
    assert_eq!(
        world.commit_frame(fear, learner.predict_frame(fear)),
        Feedback::Reward
    );
}
