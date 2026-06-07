use std::collections::BTreeSet;

use crate::core::ap::{Feedback, MemoryEvent};
use crate::learning::model::{LessonTask, MaterialStimulus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArithmeticSkill {
    operators: BTreeSet<ArithmeticOp>,
}

impl ArithmeticSkill {
    pub fn from_events(actions: &[String], events: &[MemoryEvent<usize>]) -> Self {
        let operators = events
            .iter()
            .filter(|event| event.feedback == Feedback::Reward)
            .filter_map(|event| rewarded_operator(actions, event))
            .collect();
        Self { operators }
    }

    pub fn answer(&self, task: &LessonTask) -> Option<String> {
        let expression = task_text(task)?;
        let problem = ArithmeticProblem::parse(expression)?;
        self.operators
            .contains(&problem.op)
            .then(|| problem.answer())
            .flatten()
            .map(|answer| answer.to_string())
    }

    pub fn operator_count(&self) -> usize {
        self.operators.len()
    }
}

fn rewarded_operator(actions: &[String], event: &MemoryEvent<usize>) -> Option<ArithmeticOp> {
    let action = actions.get(event.action)?;
    let problem = ArithmeticProblem::parse_text_state(&event.state_id)?;
    (problem.answer()?.to_string() == *action).then_some(problem.op)
}

fn task_text(task: &LessonTask) -> Option<&str> {
    match &task.stimulus {
        MaterialStimulus::Text(text) => Some(text),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ArithmeticProblem {
    left: i16,
    op: ArithmeticOp,
    right: i16,
}

impl ArithmeticProblem {
    fn parse_text_state(state_id: &str) -> Option<Self> {
        Self::parse(state_id.strip_prefix("text:")?)
    }

    fn parse(text: &str) -> Option<Self> {
        let [left, op, right] = expression_parts(text)?;
        parse_problem(left, op, right)
    }

    fn answer(self) -> Option<i16> {
        self.op.apply(self.left, self.right)
    }
}

fn expression_parts(text: &str) -> Option<[&str; 3]> {
    text.split_whitespace().collect::<Vec<_>>().try_into().ok()
}

fn parse_problem(left: &str, op: &str, right: &str) -> Option<ArithmeticProblem> {
    Some(ArithmeticProblem {
        left: left.parse().ok()?,
        op: ArithmeticOp::parse(op)?,
        right: right.parse().ok()?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ArithmeticOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl ArithmeticOp {
    fn parse(symbol: &str) -> Option<Self> {
        ARITHMETIC_OPS
            .iter()
            .find(|candidate| candidate.symbol == symbol)
            .map(|candidate| candidate.op)
    }

    fn apply(self, left: i16, right: i16) -> Option<i16> {
        ARITHMETIC_OPS
            .iter()
            .find(|candidate| candidate.op == self)
            .map(|candidate| (candidate.apply)(left, right))
            .expect("all arithmetic ops have an implementation")
    }
}

#[derive(Debug, Clone, Copy)]
struct ArithmeticOpSpec {
    symbol: &'static str,
    op: ArithmeticOp,
    apply: fn(i16, i16) -> Option<i16>,
}

const ARITHMETIC_OPS: [ArithmeticOpSpec; 4] = [
    ArithmeticOpSpec {
        symbol: "+",
        op: ArithmeticOp::Add,
        apply: |left, right| Some(left + right),
    },
    ArithmeticOpSpec {
        symbol: "-",
        op: ArithmeticOp::Sub,
        apply: |left, right| Some(left - right),
    },
    ArithmeticOpSpec {
        symbol: "*",
        op: ArithmeticOp::Mul,
        apply: |left, right| Some(left * right),
    },
    ArithmeticOpSpec {
        symbol: "/",
        op: ArithmeticOp::Div,
        apply: |left, right| (right != 0).then_some(left / right),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn event(state_id: &str, action: usize, feedback: Feedback) -> MemoryEvent<usize> {
        MemoryEvent {
            context: "math".to_owned(),
            state_id: state_id.to_owned(),
            action,
            feedback,
        }
    }

    #[test]
    fn learns_operator_from_rewarded_examples() {
        let actions = vec!["3".to_owned()];
        let skill =
            ArithmeticSkill::from_events(&actions, &[event("text:1 + 2", 0, Feedback::Reward)]);
        let task = LessonTask::new("probe", MaterialStimulus::Text("9 + 4".to_owned()));

        assert_eq!(skill.answer(&task).as_deref(), Some("13"));
    }

    #[test]
    fn ignores_unrewarded_or_mismatched_examples() {
        let actions = vec!["wrong".to_owned(), "3".to_owned()];
        let skill = ArithmeticSkill::from_events(
            &actions,
            &[
                event("text:1 + 2", 0, Feedback::Reward),
                event("text:1 * 3", 1, Feedback::Punishment),
            ],
        );
        let task = LessonTask::new("probe", MaterialStimulus::Text("9 + 4".to_owned()));

        assert_eq!(skill.answer(&task), None);
    }
}
