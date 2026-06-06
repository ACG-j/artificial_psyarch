use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::core::ap::{AuditTrace, Feedback, TeacherMode};
use crate::core::runner::{
    CoreLearner, CorePhaseResult, CoreWorld, run_core_phase, train_core_repeats,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MathOp {
    Add,
    Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MathAnswer(pub u8);

pub const MATH_ANSWERS: [MathAnswer; 7] = [
    MathAnswer(0),
    MathAnswer(1),
    MathAnswer(2),
    MathAnswer(3),
    MathAnswer(4),
    MathAnswer(5),
    MathAnswer(6),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MathQuestion {
    pub id: String,
    pub left: u8,
    pub op: MathOp,
    pub right: u8,
    pub result: u8,
}

#[derive(Debug, Clone)]
pub struct NoSolverMathWorld {
    train_questions: Vec<MathQuestion>,
    holdout_questions: Vec<MathQuestion>,
    examiner: NoSolverMathExaminer,
}

impl NoSolverMathWorld {
    pub fn canonical() -> Self {
        Self {
            train_questions: vec![
                MathQuestion::new("T00", 0, MathOp::Add, 1, 1),
                MathQuestion::new("T01", 1, MathOp::Add, 1, 2),
                MathQuestion::new("T02", 2, MathOp::Add, 1, 3),
                MathQuestion::new("T03", 3, MathOp::Add, 1, 4),
                MathQuestion::new("T04", 4, MathOp::Add, 1, 5),
                MathQuestion::new("T05", 5, MathOp::Add, 1, 6),
                MathQuestion::new("T06", 0, MathOp::Add, 2, 2),
                MathQuestion::new("T07", 1, MathOp::Add, 2, 3),
                MathQuestion::new("T08", 2, MathOp::Add, 2, 4),
                MathQuestion::new("T09", 1, MathOp::Add, 0, 1),
                MathQuestion::new("T10", 1, MathOp::Sub, 1, 0),
                MathQuestion::new("T11", 2, MathOp::Sub, 1, 1),
                MathQuestion::new("T12", 3, MathOp::Sub, 1, 2),
                MathQuestion::new("T13", 4, MathOp::Sub, 1, 3),
                MathQuestion::new("T14", 5, MathOp::Sub, 1, 4),
                MathQuestion::new("T15", 2, MathOp::Sub, 2, 0),
                MathQuestion::new("T16", 3, MathOp::Sub, 2, 1),
                MathQuestion::new("T17", 4, MathOp::Sub, 2, 2),
                MathQuestion::new("T18", 1, MathOp::Sub, 0, 1),
            ],
            holdout_questions: vec![
                MathQuestion::new("H00", 3, MathOp::Add, 2, 5),
                MathQuestion::new("H01", 4, MathOp::Add, 2, 6),
                MathQuestion::new("H02", 5, MathOp::Sub, 2, 3),
                MathQuestion::new("H03", 6, MathOp::Sub, 2, 4),
                MathQuestion::new("H04", 4, MathOp::Add, 0, 4),
                MathQuestion::new("H05", 4, MathOp::Sub, 0, 4),
            ],
            examiner: NoSolverMathExaminer,
        }
    }

    pub fn train_questions(&self) -> &[MathQuestion] {
        &self.train_questions
    }

    pub fn holdout_questions(&self) -> &[MathQuestion] {
        &self.holdout_questions
    }

    pub fn commit_answer(&self, question: &MathQuestion, answer: MathAnswer) -> Feedback {
        self.examiner.score(question, answer)
    }
}

impl CoreWorld for NoSolverMathWorld {
    type Stimulus = MathQuestion;
    type Response = MathAnswer;

    fn commit_response(&self, stimulus: &Self::Stimulus, response: Self::Response) -> Feedback {
        self.commit_answer(stimulus, response)
    }
}

impl MathQuestion {
    fn new(id: impl Into<String>, left: u8, op: MathOp, right: u8, result: u8) -> Self {
        Self {
            id: id.into(),
            left,
            op,
            right,
            result,
        }
    }
}

#[derive(Debug, Clone)]
struct NoSolverMathExaminer;

impl NoSolverMathExaminer {
    fn score(&self, question: &MathQuestion, answer: MathAnswer) -> Feedback {
        if answer.0 == question.result {
            Feedback::Reward
        } else {
            Feedback::Punishment
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct NoSolverMathLearner {
    slices: HashMap<OperationSlice, MathSlice>,
    successors: HashMap<u8, u8>,
    predecessors: HashMap<u8, u8>,
    question_answer_attempts: HashMap<QuestionAnswer, usize>,
    memory_rows: usize,
}

impl NoSolverMathLearner {
    pub fn select_answer(&self, question: &MathQuestion) -> MathAnswer {
        self.best_scored_answer(question)
    }

    pub fn select_answer_for_mode(&self, question: &MathQuestion, mode: TeacherMode) -> MathAnswer {
        if mode.exploration_enabled() {
            self.first_untried_answer(question)
                .unwrap_or_else(|| self.best_scored_answer(question))
        } else {
            self.best_scored_answer(question)
        }
    }

    pub fn receive_feedback(
        &mut self,
        question: &MathQuestion,
        answer: MathAnswer,
        feedback: Feedback,
        mode: TeacherMode,
    ) -> AuditTrace {
        if mode.memory_write_enabled() {
            *self
                .question_answer_attempts
                .entry(QuestionAnswer::new(question, answer))
                .or_default() += 1;
            if feedback == Feedback::Reward {
                self.learn_rewarded_answer(question, answer);
            }
            self.memory_rows += 1;
        }
        AuditTrace::for_mode(mode)
    }

    pub fn score_answer(&self, question: &MathQuestion, answer: MathAnswer) -> i32 {
        match self.apply_learned_slice(question) {
            Some(predicted) if predicted == answer.0 => 1,
            Some(_) => -1,
            None => 0,
        }
    }

    pub fn learned_slice(&self, op: MathOp, right: u8) -> Option<MathSlice> {
        self.slices.get(&OperationSlice::new(op, right)).copied()
    }

    pub fn memory_rows(&self) -> usize {
        self.memory_rows
    }

    fn best_scored_answer(&self, question: &MathQuestion) -> MathAnswer {
        MATH_ANSWERS
            .into_iter()
            .fold((MATH_ANSWERS[0], i32::MIN), |(best, best_score), answer| {
                let score = self.score_answer(question, answer);
                if score > best_score {
                    (answer, score)
                } else {
                    (best, best_score)
                }
            })
            .0
    }

    fn first_untried_answer(&self, question: &MathQuestion) -> Option<MathAnswer> {
        MATH_ANSWERS.into_iter().find(|answer| {
            !self
                .question_answer_attempts
                .contains_key(&QuestionAnswer::new(question, *answer))
        })
    }

    fn learn_rewarded_answer(&mut self, question: &MathQuestion, answer: MathAnswer) {
        let slice = MathSlice::from_observed_pair(question.left, answer.0);
        self.slices
            .insert(OperationSlice::new(question.op, question.right), slice);
        if question.left.abs_diff(answer.0) == 1 {
            self.remember_adjacent_pair(question.left, answer.0);
        }
    }

    fn remember_adjacent_pair(&mut self, left: u8, right: u8) {
        let lower = left.min(right);
        let higher = left.max(right);
        self.successors.insert(lower, higher);
        self.predecessors.insert(higher, lower);
    }

    fn apply_learned_slice(&self, question: &MathQuestion) -> Option<u8> {
        let slice = self.learned_slice(question.op, question.right)?;
        let mut cursor = question.left;

        for _ in 0..slice.steps {
            cursor = self.step_once(cursor, slice.direction)?;
        }

        Some(cursor)
    }

    fn step_once(&self, cursor: u8, direction: MathDirection) -> Option<u8> {
        match direction {
            MathDirection::Forward => self.successors.get(&cursor).copied(),
            MathDirection::Backward => self.predecessors.get(&cursor).copied(),
            MathDirection::Still => Some(cursor),
        }
    }
}

impl CoreLearner<NoSolverMathWorld> for NoSolverMathLearner {
    fn select_response(
        &self,
        _world: &NoSolverMathWorld,
        stimulus: &MathQuestion,
        mode: TeacherMode,
    ) -> MathAnswer {
        self.select_answer_for_mode(stimulus, mode)
    }

    fn receive_feedback(
        &mut self,
        _world: &NoSolverMathWorld,
        stimulus: &MathQuestion,
        response: MathAnswer,
        feedback: Feedback,
        mode: TeacherMode,
    ) -> AuditTrace {
        self.receive_feedback(stimulus, response, feedback, mode)
    }

    fn memory_rows(&self) -> Option<usize> {
        Some(self.memory_rows())
    }
}

pub type NoSolverMathPhaseResult = CorePhaseResult;

pub fn train_no_solver_math(
    world: &NoSolverMathWorld,
    learner: &mut NoSolverMathLearner,
    repeats: usize,
) -> Vec<NoSolverMathPhaseResult> {
    train_core_repeats(world.train_questions(), world, learner, repeats)
}

pub fn run_no_solver_math_phase(
    questions: &[MathQuestion],
    world: &NoSolverMathWorld,
    learner: &mut NoSolverMathLearner,
    mode: TeacherMode,
) -> NoSolverMathPhaseResult {
    run_core_phase(questions, world, learner, mode)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MathDirection {
    Forward,
    Backward,
    Still,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MathSlice {
    pub direction: MathDirection,
    pub steps: u8,
}

impl MathSlice {
    fn from_observed_pair(left: u8, result: u8) -> Self {
        let direction = match result.cmp(&left) {
            std::cmp::Ordering::Greater => MathDirection::Forward,
            std::cmp::Ordering::Less => MathDirection::Backward,
            std::cmp::Ordering::Equal => MathDirection::Still,
        };
        Self {
            direction,
            steps: left.abs_diff(result),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct OperationSlice {
    op: MathOp,
    right: u8,
}

impl OperationSlice {
    fn new(op: MathOp, right: u8) -> Self {
        Self { op, right }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct QuestionAnswer {
    question_id: String,
    answer: MathAnswer,
}

impl QuestionAnswer {
    fn new(question: &MathQuestion, answer: MathAnswer) -> Self {
        Self {
            question_id: question.id.clone(),
            answer,
        }
    }
}
