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
            .filter_map(|event| rewarded_expression(actions, event))
            .flat_map(|expression| expression.operators.into_iter())
            .collect();
        Self { operators }
    }

    pub fn answer(&self, task: &LessonTask) -> Option<String> {
        let expression = ArithmeticExpression::parse(task_text(task)?)?;
        expression
            .is_covered_by(&self.operators)
            .then(|| expression.value.to_string())
    }

    pub fn operator_count(&self) -> usize {
        self.operators.len()
    }
}

pub fn evaluate_arithmetic_expression(text: &str) -> Option<i16> {
    ArithmeticExpression::parse(text).map(|expression| expression.value)
}

fn rewarded_expression(
    actions: &[String],
    event: &MemoryEvent<usize>,
) -> Option<ArithmeticExpression> {
    let action = actions.get(event.action)?;
    let expression = ArithmeticExpression::parse_text_state(&event.state_id)?;
    (expression.value.to_string() == *action).then_some(expression)
}

fn task_text(task: &LessonTask) -> Option<&str> {
    match &task.stimulus {
        MaterialStimulus::Text(text) => Some(text),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArithmeticExpression {
    value: i16,
    operators: BTreeSet<ArithmeticOp>,
}

impl ArithmeticExpression {
    fn parse_text_state(state_id: &str) -> Option<Self> {
        Self::parse(state_id.strip_prefix("text:")?)
    }

    fn parse(text: &str) -> Option<Self> {
        let mut parser = ExpressionParser::new(lex_expression(text)?);
        let expression = parser.parse_expression()?;
        parser.is_finished().then_some(expression)
    }

    fn number(value: i16) -> Self {
        Self {
            value,
            operators: BTreeSet::new(),
        }
    }

    fn combine(self, op: ArithmeticOp, right: Self) -> Option<Self> {
        let value = op.apply(self.value, right.value)?;
        Some(Self {
            value,
            operators: combined_operators(self.operators, op, right.operators),
        })
    }

    fn is_covered_by(&self, learned: &BTreeSet<ArithmeticOp>) -> bool {
        self.operators.iter().all(|op| learned.contains(op))
    }
}

fn combined_operators(
    mut left: BTreeSet<ArithmeticOp>,
    op: ArithmeticOp,
    right: BTreeSet<ArithmeticOp>,
) -> BTreeSet<ArithmeticOp> {
    left.insert(op);
    left.extend(right);
    left
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ArithmeticOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl ArithmeticOp {
    fn parse_char(symbol: char) -> Option<Self> {
        ARITHMETIC_OPS
            .iter()
            .find(|candidate| candidate.symbol.starts_with(symbol))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExpressionLexeme {
    Number(i16),
    Op(ArithmeticOp),
    LeftParen,
    RightParen,
}

fn lex_expression(text: &str) -> Option<Vec<ExpressionLexeme>> {
    let mut chars = text.chars().peekable();
    let mut lexemes = Vec::new();
    while let Some(ch) = chars.peek().copied() {
        if let Some(lexeme) = read_lexeme(ch, &mut chars)? {
            lexemes.push(lexeme);
        }
    }
    (!lexemes.is_empty()).then_some(lexemes)
}

fn read_lexeme(
    ch: char,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Option<Option<ExpressionLexeme>> {
    if ch.is_ascii_digit() {
        return Some(Some(ExpressionLexeme::Number(read_number(chars)?)));
    }
    if ch.is_whitespace() {
        chars.next();
        return Some(None);
    }
    read_symbol_lexeme(ch, chars).map(Some)
}

fn read_symbol_lexeme(
    ch: char,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Option<ExpressionLexeme> {
    chars.next();
    match ch {
        '+' | '-' | '*' | '/' => ArithmeticOp::parse_char(ch).map(ExpressionLexeme::Op),
        '(' => Some(ExpressionLexeme::LeftParen),
        ')' => Some(ExpressionLexeme::RightParen),
        _ => None,
    }
}

fn read_number(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<i16> {
    let mut text = String::new();
    while let Some(ch) = chars.peek().filter(|ch| ch.is_ascii_digit()).copied() {
        text.push(ch);
        chars.next();
    }
    text.parse().ok()
}

#[derive(Debug, Clone)]
struct ExpressionParser {
    lexemes: Vec<ExpressionLexeme>,
    index: usize,
}

impl ExpressionParser {
    fn new(lexemes: Vec<ExpressionLexeme>) -> Self {
        Self { lexemes, index: 0 }
    }

    fn parse_expression(&mut self) -> Option<ArithmeticExpression> {
        self.parse_binary(Self::parse_term, &[ArithmeticOp::Add, ArithmeticOp::Sub])
    }

    fn parse_term(&mut self) -> Option<ArithmeticExpression> {
        self.parse_binary(Self::parse_factor, &[ArithmeticOp::Mul, ArithmeticOp::Div])
    }

    fn parse_factor(&mut self) -> Option<ArithmeticExpression> {
        match self.advance()? {
            ExpressionLexeme::Number(value) => Some(ArithmeticExpression::number(value)),
            ExpressionLexeme::LeftParen => self.parse_parenthesized(),
            _ => None,
        }
    }

    fn parse_parenthesized(&mut self) -> Option<ArithmeticExpression> {
        let expression = self.parse_expression()?;
        self.consume_right_paren().then_some(expression)
    }

    fn parse_binary(
        &mut self,
        next: fn(&mut Self) -> Option<ArithmeticExpression>,
        allowed: &[ArithmeticOp],
    ) -> Option<ArithmeticExpression> {
        let mut left = next(self)?;
        while let Some(op) = self.consume_allowed_op(allowed) {
            left = left.combine(op, next(self)?)?;
        }
        Some(left)
    }

    fn consume_allowed_op(&mut self, allowed: &[ArithmeticOp]) -> Option<ArithmeticOp> {
        match self.peek().copied()? {
            ExpressionLexeme::Op(op) if allowed.contains(&op) => {
                self.index += 1;
                Some(op)
            }
            _ => None,
        }
    }

    fn consume_right_paren(&mut self) -> bool {
        matches!(self.advance(), Some(ExpressionLexeme::RightParen))
    }

    fn advance(&mut self) -> Option<ExpressionLexeme> {
        let lexeme = self.lexemes.get(self.index).copied()?;
        self.index += 1;
        Some(lexeme)
    }

    fn peek(&self) -> Option<&ExpressionLexeme> {
        self.lexemes.get(self.index)
    }

    fn is_finished(&self) -> bool {
        self.index == self.lexemes.len()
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

    #[test]
    fn generalizes_multi_step_expression_after_learning_ops() {
        let actions = vec!["3".to_owned(), "6".to_owned(), "2".to_owned()];
        let skill = ArithmeticSkill::from_events(
            &actions,
            &[
                event("text:1 + 2", 0, Feedback::Reward),
                event("text:2 * 3", 1, Feedback::Reward),
                event("text:6 / 3", 2, Feedback::Reward),
            ],
        );
        let task = LessonTask::new("probe", MaterialStimulus::Text("2 + 3 * 4".to_owned()));

        assert_eq!(skill.answer(&task).as_deref(), Some("14"));
    }

    #[test]
    fn requires_all_expression_ops_to_be_learned() {
        let actions = vec!["3".to_owned()];
        let skill =
            ArithmeticSkill::from_events(&actions, &[event("text:1 + 2", 0, Feedback::Reward)]);
        let task = LessonTask::new("probe", MaterialStimulus::Text("2 + 3 * 4".to_owned()));

        assert_eq!(skill.answer(&task), None);
    }

    #[test]
    fn evaluates_parenthesized_expression() {
        assert_eq!(evaluate_arithmetic_expression("(2 + 3) * 4"), Some(20));
    }
}
