use crate::learning::{
    LessonRunReport, MathDifficulty, generated_generalization_probe,
    generated_math_lesson_for_level, probe_answers,
};

use super::app::AppState;

pub fn run_math_report(app: &mut AppState) {
    let train = generated_math_lesson_for_level("tui-math-mixed", MathDifficulty::Mixed);
    let train_report = app.learning.run_lessons(std::slice::from_ref(&train));
    let probe = generated_generalization_probe("tui-math-generalization");
    let probe_report = app.learning.probe_lesson(&probe);
    let answers = probe_answers(&probe_report);
    push_math_summary(app, &train_report[0], &probe_report);
    app.trace
        .push(format!("math generalization answers: {answers:?}"));
    app.sync_learning_outputs(&train_report);
    app.sync_learning_outputs(std::slice::from_ref(&probe_report));
    app.save_learning_session(&train_report);
}

pub fn push_learning_status(app: &mut AppState) {
    let latest = app
        .reports
        .last()
        .map(report_summary)
        .unwrap_or_else(|| "no lesson report yet".to_owned());
    app.trace.push(format!(
        "learning status: memory_rows={} reports={} skill_path={} latest={}",
        app.learning.agent().memory_rows(),
        app.reports.len(),
        app.skill_path.display(),
        latest
    ));
}

fn push_math_summary(app: &mut AppState, train: &LessonRunReport, probe: &LessonRunReport) {
    app.chat.push(format!(
        "math report: train={:.2} holdout={:.2} generalization={:.2}",
        train.skill_report.train_accuracy(),
        train.skill_report.holdout_accuracy(),
        probe.skill_report.holdout_accuracy()
    ));
}

fn report_summary(report: &LessonRunReport) -> String {
    format!(
        "{} train={:.2} holdout={:.2} status={:?}",
        report.lesson_id,
        report.skill_report.train_accuracy(),
        report.skill_report.holdout_accuracy(),
        report.skill_report.status
    )
}
