use crate::core::ap::TeacherMode;
use crate::learning::model::{
    FeedbackPolicy, LearningMaterial, Lesson, LessonTask, MaterialStimulus,
};
use crate::learning::protocol::{AgentLearningRequest, LlmBridge, PlannedLesson};
use crate::learning::runner::LessonRunReport;

pub fn generated_math_lesson(lesson_id: &str, values: impl IntoIterator<Item = u8>) -> Lesson {
    let values = values.into_iter().collect::<Vec<_>>();
    lesson_from_tasks(lesson_id, math_tasks(&values))
}

pub fn no_division_math_lesson(lesson_id: &str, left: u8, right: u8) -> Lesson {
    lesson_from_tasks(
        lesson_id,
        math_tasks_for_pair(left, right)
            .into_iter()
            .filter(|task| !task.task_id.starts_with("div-")),
    )
}

pub fn probe_lesson(
    lesson_id: &str,
    questions: impl IntoIterator<Item = (u8, &'static str, u8)>,
) -> Lesson {
    let mut request = AgentLearningRequest::probe_text(lesson_id, "probe generated arithmetic");
    request.material = LearningMaterial::TaskSet(
        questions
            .into_iter()
            .map(|(left, op, right)| ArithmeticQuestion::new("probe", left, op, right).task())
            .collect(),
    );
    PlannedLesson.plan_lesson(request).lesson
}

pub fn probe_answers(report: &LessonRunReport) -> Vec<String> {
    report
        .holdout_attempts
        .iter()
        .map(|attempt| attempt.response.clone())
        .collect()
}

fn lesson_from_tasks(lesson_id: &str, tasks: impl IntoIterator<Item = LessonTask>) -> Lesson {
    let mut request = AgentLearningRequest::user_text(lesson_id, "generated basic arithmetic");
    request.material = LearningMaterial::TaskSet(tasks.into_iter().collect());
    request.teacher_mode = TeacherMode::TeacherOn;
    request.feedback_policy = FeedbackPolicy::AutomaticExaminer;
    PlannedLesson.plan_lesson(request).lesson
}

fn math_tasks(values: &[u8]) -> Vec<LessonTask> {
    values
        .iter()
        .flat_map(|left| math_tasks_for_left(*left, values))
        .collect()
}

fn math_tasks_for_left(left: u8, values: &[u8]) -> Vec<LessonTask> {
    values
        .iter()
        .flat_map(|right| math_tasks_for_pair(left, *right))
        .collect()
}

fn math_tasks_for_pair(left: u8, right: u8) -> Vec<LessonTask> {
    arithmetic_questions(left, right)
        .into_iter()
        .map(|question| question.task())
        .collect()
}

fn arithmetic_questions(left: u8, right: u8) -> Vec<ArithmeticQuestion> {
    let mut questions = vec![
        ArithmeticQuestion::new("add", left, "+", right),
        ArithmeticQuestion::new("mul", left, "*", right),
    ];
    if left >= right {
        questions.push(ArithmeticQuestion::new("sub", left, "-", right));
    }
    if right != 0 && left.is_multiple_of(right) {
        questions.push(ArithmeticQuestion::new("div", left, "/", right));
    }
    questions
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ArithmeticQuestion {
    prefix: &'static str,
    left: u8,
    op: &'static str,
    right: u8,
}

impl ArithmeticQuestion {
    fn new(prefix: &'static str, left: u8, op: &'static str, right: u8) -> Self {
        Self {
            prefix,
            left,
            op,
            right,
        }
    }

    fn task(self) -> LessonTask {
        LessonTask::new(self.task_id(), MaterialStimulus::Text(self.expression()))
            .with_expected_action(self.expected_answer())
    }

    fn task_id(self) -> String {
        format!("{}-{}-{}-{}", self.prefix, self.left, self.op, self.right)
    }

    fn expression(self) -> String {
        format!("{} {} {}", self.left, self.op, self.right)
    }

    fn expected_answer(self) -> String {
        arithmetic_op(self.op)(self.left, self.right).to_string()
    }
}

fn arithmetic_op(op: &'static str) -> fn(u8, u8) -> u8 {
    ARITHMETIC_OPS
        .iter()
        .find(|candidate| candidate.symbol == op)
        .map(|candidate| candidate.apply)
        .expect("generated curriculum only uses arithmetic operators")
}

#[derive(Clone, Copy)]
struct ArithmeticOp {
    symbol: &'static str,
    apply: fn(u8, u8) -> u8,
}

const ARITHMETIC_OPS: [ArithmeticOp; 4] = [
    ArithmeticOp {
        symbol: "+",
        apply: |left, right| left + right,
    },
    ArithmeticOp {
        symbol: "-",
        apply: |left, right| left - right,
    },
    ArithmeticOp {
        symbol: "*",
        apply: |left, right| left * right,
    },
    ArithmeticOp {
        symbol: "/",
        apply: |left, right| left / right,
    },
];
