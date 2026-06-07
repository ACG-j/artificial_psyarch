use std::fs;

use artificial_psyarch::experiments::local_runner::{
    ExperimentRunConfig, run_all_experiment_records,
};
use artificial_psyarch::key_suite::{ArtifactProvenance, build_key_suite_bundle_with_provenance};
use artificial_psyarch::learning::{
    LearnableAgent, LessonRunReport, LessonRunner, MathDifficulty, generated_generalization_probe,
    generated_math_lesson_for_level, probe_answers,
};
use artificial_psyarch::repeat_map::local_runner::{LocalRunConfig, run_local_records};
use artificial_psyarch::workspace::{WorkspacePaths, ensure_parent};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let report_path = WorkspacePaths::from_env().report("status", "ap_status_report.md");
    let report = render_status_report();
    ensure_parent(&report_path)?;
    fs::write(&report_path, report)?;
    println!("wrote {}", report_path.display());
    Ok(())
}

fn render_status_report() -> String {
    let math = run_math_status();
    let experiments = run_all_experiment_records(ExperimentRunConfig { train_repeats: 8 });
    let repeat_map = run_local_records(&LocalRunConfig::default());
    let key_suite = build_key_suite_bundle_with_provenance(
        &experiments,
        &repeat_map,
        ArtifactProvenance::new(None, None),
    );
    format!(
        "\
# AP Status Report

status: {status}

## Learning

- generated_math_train_accuracy: {train:.2}
- generated_math_holdout_accuracy: {holdout:.2}
- generated_math_generalization_accuracy: {generalization:.2}
- generated_math_answers: {answers:?}
- teacher_off_taint_audit: {taint}

## Experiments

- experiment_count: {experiment_count}
- event_count: {event_count}
- holdouts_passed: {holdouts_passed}
- validation_errors: {validation_errors}

## Key Suite

- suite_count: {suite_count}
- passed_suites: {passed_suites}
- claim_count: {claim_count}

## Current Scope

- Done: AP-Core slices, teacher modes, local experiments, skill package reload, external JSON learning bridge, TUI learning commands, generated math generalization.
- Still limited: open-ended conversation, real LLM provider calls, rich image/audio generation, broad mathematical reasoning beyond implemented expression parser.
",
        status = pass_fail(math.passed && experiments.summary.all_holdouts_passed),
        train = math.train.skill_report.train_accuracy(),
        holdout = math.train.skill_report.holdout_accuracy(),
        generalization = math.probe.skill_report.holdout_accuracy(),
        answers = math.answers,
        taint = pass_fail(math.train.taint_audit.passed() && math.probe.taint_audit.passed()),
        experiment_count = experiments.summary.experiment_count,
        event_count = experiments.summary.event_count,
        holdouts_passed = experiments.summary.all_holdouts_passed,
        validation_errors = experiments.validation_errors.len(),
        suite_count = key_suite.results.suite_count,
        passed_suites = key_suite.results.passed_count,
        claim_count = key_suite.claim_matrix.claims.len(),
    )
}

fn run_math_status() -> MathStatus {
    let train = generated_math_lesson_for_level("status-math-train", MathDifficulty::Mixed);
    let mut agent = LearnableAgent::new("generated_math");
    let runner = LessonRunner::new("generated_math");
    let train_report = runner.run_with_agent(&mut agent, &train);
    let probe = generated_generalization_probe("status-math-generalization");
    let probe_report = runner.run_probe_with_agent(&mut agent, &probe);
    let answers = probe_answers(&probe_report);
    MathStatus {
        passed: train_report.skill_report.holdout_accuracy() == 1.0
            && probe_report.skill_report.holdout_accuracy() == 1.0
            && train_report.taint_audit.passed()
            && probe_report.taint_audit.passed(),
        train: train_report,
        probe: probe_report,
        answers,
    }
}

struct MathStatus {
    passed: bool,
    train: LessonRunReport,
    probe: LessonRunReport,
    answers: Vec<String>,
}

fn pass_fail(passed: bool) -> &'static str {
    if passed { "PASS" } else { "FAIL" }
}
