use artificial_psyarch::experiments::local_runner::{
    ExperimentRunConfig, run_all_experiment_records,
};

#[test]
fn local_experiment_records_cover_all_core_experiments() {
    let records = run_all_experiment_records(ExperimentRunConfig { train_repeats: 8 });

    assert_eq!(records.schema_id, "experiments_local/v0.1");
    assert_eq!(records.experiments.len(), 4);
    assert!(records.validation_errors.is_empty());
    assert!(records.summary.all_holdouts_passed);
    assert_eq!(records.summary.experiment_count, 4);
    assert!(records.summary.event_count > 0);
}

#[test]
fn teacher_off_phases_do_not_leak_feedback_or_write_memory() {
    let records = run_all_experiment_records(ExperimentRunConfig { train_repeats: 8 });

    for run in &records.experiments {
        for phase in run
            .phases
            .iter()
            .filter(|phase| phase.phase == "pretest" || phase.phase == "holdout")
        {
            assert!(phase.events.iter().all(|event| {
                event.feedback_to_learner.is_none()
                    && !event.learning_enabled
                    && !event.trace.memory_write_enabled
                    && !event.trace.answer_visible_to_learner
            }));
        }
    }
}
