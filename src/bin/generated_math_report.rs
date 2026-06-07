use std::fs;

use artificial_psyarch::learning::{
    LearnableAgent, LessonRunReport, LessonRunner, generated_math_lesson, no_division_math_lesson,
    probe_answers, probe_lesson, read_skill_package, write_skill_package,
};

const REPORT_PATH: &str = "outputs/generated_math_training_report.md";
const SKILL_PATH: &str = "target/generated-math-report-skill.json";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let report = run_report()?;
    fs::create_dir_all("outputs")?;
    fs::write(REPORT_PATH, report)?;
    println!("wrote {REPORT_PATH}");
    Ok(())
}

fn run_report() -> Result<String, Box<dyn std::error::Error>> {
    let train = generated_math_lesson("generated-math-report-train", 0..=4);
    let mut agent = LearnableAgent::new("generated_math");
    let train_report = LessonRunner::new("generated_math").run_with_agent(&mut agent, &train);
    let generalization = run_probe(
        &mut agent,
        "generated-math-report-generalization",
        [(9, "+", 4), (9, "-", 7), (9, "*", 2), (8, "/", 2)],
    );
    let untrained_division = run_untrained_division_probe();
    let reload = run_reload_probe(&agent, &train.lesson_id)?;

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
    lesson_id: &str,
    questions: impl IntoIterator<Item = (u8, &'static str, u8)>,
) -> artificial_psyarch::learning::LessonRunReport {
    let probe = probe_lesson(lesson_id, questions);
    LessonRunner::new("generated_math").run_probe_with_agent(agent, &probe)
}

fn run_reload_probe(
    agent: &LearnableAgent,
    lesson_id: &str,
) -> Result<LessonRunReport, Box<dyn std::error::Error>> {
    write_skill_package(
        SKILL_PATH,
        &agent.export_skill_package("skill.generated.basic_math", lesson_id),
    )?;
    let mut reloaded = LearnableAgent::from_skill_package(read_skill_package(SKILL_PATH)?);
    Ok(run_probe(
        &mut reloaded,
        "generated-math-report-reload",
        [(11, "+", 4), (11, "-", 8), (7, "*", 3), (12, "/", 3)],
    ))
}

fn run_untrained_division_probe() -> LessonRunReport {
    let train = no_division_math_lesson("generated-math-report-no-division", 1, 2);
    let mut agent = LearnableAgent::new("generated_math");
    LessonRunner::new("generated_math").run_with_agent(&mut agent, &train);
    run_probe(
        &mut agent,
        "generated-math-report-untrained-div",
        [(8, "/", 2)],
    )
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

- questions: `9 + 4`, `9 - 7`, `9 * 2`, `8 / 2`
- answers: {generalization_answers:?}
- expected: `[\"13\", \"2\", \"18\", \"4\"]`

## Reload Probe

- questions: `11 + 4`, `11 - 8`, `7 * 3`, `12 / 3`
- answers: {reload_answers:?}
- expected: `[\"15\", \"3\", \"21\", \"4\"]`

## Boundary Probe

- untrained division answer: {untrained_answers:?}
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
