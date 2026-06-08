use std::fs;

use artificial_psyarch::learning::{
    LearnableAgent, LessonRunReport, LessonRunner, MathDifficulty, expression_probe_lesson,
    generated_generalization_probe, generated_math_lesson_for_level, no_division_math_lesson,
    probe_answers, read_skill_package, write_skill_package,
};
use artificial_psyarch::workspace::{WorkspacePaths, ensure_parent};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths = WorkspacePaths::from_env();
    let report_path = paths.report("learning", "generated_math_training_report.md");
    let skill_path = paths.external_skill("generated-math-report-skill.apbin");
    let report = run_report(&skill_path)?;
    ensure_parent(&report_path)?;
    fs::write(&report_path, report)?;
    println!("wrote {}", report_path.display());
    Ok(())
}

fn run_report(skill_path: &std::path::Path) -> Result<String, Box<dyn std::error::Error>> {
    let train =
        generated_math_lesson_for_level("generated-math-report-train", MathDifficulty::Mixed);
    let mut agent = LearnableAgent::new("generated_math");
    let train_report = LessonRunner::new("generated_math").run_with_agent(&mut agent, &train);
    let generalization = run_probe(&mut agent, generated_generalization_probe);
    let untrained_division = run_untrained_division_probe();
    let reload = run_reload_probe(&agent, &train.lesson_id, skill_path)?;

    Ok(render_report(ReportData {
        train_tasks: train.task_count(),
        memory_rows: agent.memory_rows(),
        train_accuracy: train_report.skill_report.train_accuracy(),
        holdout_accuracy: train_report.skill_report.holdout_accuracy(),
        generalization_answers: probe_answers(&generalization),
        generalization_accuracy: generalization.skill_report.holdout_accuracy(),
        reload_answers: probe_answers(&reload),
        reload_accuracy: reload.skill_report.holdout_accuracy(),
        untrained_answers: probe_answers(&untrained_division),
        untrained_accuracy: untrained_division.skill_report.holdout_accuracy(),
        taint_passed: train_report.taint_audit.passed()
            && generalization.taint_audit.passed()
            && reload.taint_audit.passed()
            && untrained_division.taint_audit.passed(),
    }))
}

fn run_probe(
    agent: &mut LearnableAgent,
    build_lesson: impl FnOnce(&str) -> artificial_psyarch::learning::Lesson,
) -> artificial_psyarch::learning::LessonRunReport {
    let probe = build_lesson("generated-math-report-generalization");
    LessonRunner::new("generated_math").run_probe_with_agent(agent, &probe)
}

fn run_reload_probe(
    agent: &LearnableAgent,
    lesson_id: &str,
    skill_path: &std::path::Path,
) -> Result<LessonRunReport, Box<dyn std::error::Error>> {
    ensure_parent(skill_path)?;
    write_skill_package(
        skill_path,
        &agent.export_skill_package("skill.generated.basic_math", lesson_id),
    )?;
    let mut reloaded = LearnableAgent::from_skill_package(read_skill_package(skill_path)?);
    let probe = expression_probe_lesson(
        "generated-math-report-reload",
        [
            "11 + 4",
            "11 - 8",
            "7 * 3",
            "12 / 3",
            "2 + 3 * 5",
            "(2 + 3) * 5",
        ],
    );
    Ok(LessonRunner::new("generated_math").run_probe_with_agent(&mut reloaded, &probe))
}

fn run_untrained_division_probe() -> LessonRunReport {
    let train = no_division_math_lesson("generated-math-report-no-division", 1, 2);
    let mut agent = LearnableAgent::new("generated_math");
    LessonRunner::new("generated_math").run_with_agent(&mut agent, &train);
    let probe = expression_probe_lesson("generated-math-report-untrained-div", ["8 / 2 + 1"]);
    LessonRunner::new("generated_math").run_probe_with_agent(&mut agent, &probe)
}

struct ReportData {
    train_tasks: usize,
    memory_rows: usize,
    train_accuracy: f32,
    holdout_accuracy: f32,
    generalization_answers: Vec<String>,
    generalization_accuracy: f32,
    reload_answers: Vec<String>,
    reload_accuracy: f32,
    untrained_answers: Vec<String>,
    untrained_accuracy: f32,
    taint_passed: bool,
}

fn render_report(data: ReportData) -> String {
    format!(
        "\
# Generated Math Training Report

status: {status}
closed_loop: {closed_loop}
train_tasks: {train_tasks}
memory_rows: {memory_rows}
train_accuracy: {train_accuracy:.2}
teacher_off_holdout_accuracy: {holdout_accuracy:.2}
teacher_off_generalization_accuracy: {generalization_accuracy:.2}
skill_reload_generalization_accuracy: {reload_accuracy:.2}
untrained_operator_accuracy: {untrained_accuracy:.2}
taint_audit: {taint}

## Generalization Probe

- questions: `9 + 4`, `9 - 7`, `9 * 2`, `8 / 2`, `2 + 3 * 4`, `(2 + 3) * 4`
- answers: {generalization_answers:?}
- expected: `[\"13\", \"2\", \"18\", \"4\", \"14\", \"20\"]`

## Reload Probe

- questions: `11 + 4`, `11 - 8`, `7 * 3`, `12 / 3`, `2 + 3 * 5`, `(2 + 3) * 5`
- answers: {reload_answers:?}
- expected: `[\"15\", \"3\", \"21\", \"4\", \"17\", \"25\"]`

## Boundary Probe

- untrained division expression answer: {untrained_answers:?}
- expected boundary behavior: `ObserveText`, no false positive

## Interpretation

The generic learning loop is usable for this generated arithmetic slice: it trains from generated examples, audits teacher-off holdout, generalizes to unseen questions for operators observed with rewarded feedback, persists skill memory, and reloads it for later teacher-off probes. It does not claim unrestricted mathematics; untrained operators remain unavailable.
",
        status = pass_fail(data.closed_loop_passed()),
        closed_loop = data.closed_loop_passed(),
        train_tasks = data.train_tasks,
        memory_rows = data.memory_rows,
        train_accuracy = data.train_accuracy,
        holdout_accuracy = data.holdout_accuracy,
        generalization_accuracy = data.generalization_accuracy,
        reload_accuracy = data.reload_accuracy,
        untrained_accuracy = data.untrained_accuracy,
        taint = pass_fail(data.taint_passed),
        generalization_answers = data.generalization_answers,
        reload_answers = data.reload_answers,
        untrained_answers = data.untrained_answers,
    )
}

impl ReportData {
    fn closed_loop_passed(&self) -> bool {
        self.pass_checks().into_iter().all(|passed| passed)
    }

    fn pass_checks(&self) -> [bool; 6] {
        [
            self.train_accuracy == 1.0,
            self.holdout_accuracy == 1.0,
            self.generalization_accuracy == 1.0,
            self.reload_accuracy == 1.0,
            self.untrained_accuracy == 0.0,
            self.taint_passed,
        ]
    }
}

fn pass_fail(passed: bool) -> &'static str {
    if passed { "PASS" } else { "FAIL" }
}
