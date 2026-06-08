use serde::{Deserialize, Serialize};

use crate::ap::{Feedback, TeacherMode};
use crate::core::runner::{CorePhaseResult, CoreWorld, run_core_phase, train_core_repeats};

use super::frame::LanguageFrame;
use super::learner::LanguageGroundingLearner;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageGroundingStimulus {
    pub id: String,
    pub text: String,
    pub context: String,
    pub expected_frame: LanguageFrame,
}

impl LanguageGroundingStimulus {
    pub fn new(
        id: impl Into<String>,
        text: impl Into<String>,
        context: impl Into<String>,
        expected_frame: LanguageFrame,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            context: context.into(),
            expected_frame,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LanguageGroundingWorld {
    train_items: Vec<LanguageGroundingStimulus>,
    holdout_items: Vec<LanguageGroundingStimulus>,
}

impl LanguageGroundingWorld {
    pub fn canonical() -> Self {
        Self {
            train_items: train_items(),
            holdout_items: holdout_items(),
        }
    }

    pub fn train_items(&self) -> &[LanguageGroundingStimulus] {
        &self.train_items
    }

    pub fn holdout_items(&self) -> &[LanguageGroundingStimulus] {
        &self.holdout_items
    }

    pub fn commit_frame(
        &self,
        stimulus: &LanguageGroundingStimulus,
        frame: LanguageFrame,
    ) -> Feedback {
        if frame == stimulus.expected_frame {
            Feedback::Reward
        } else {
            Feedback::Punishment
        }
    }
}

impl CoreWorld for LanguageGroundingWorld {
    type Stimulus = LanguageGroundingStimulus;
    type Response = LanguageFrame;

    fn commit_response(&self, stimulus: &Self::Stimulus, response: Self::Response) -> Feedback {
        self.commit_frame(stimulus, response)
    }
}

pub type LanguageGroundingPhaseResult = CorePhaseResult;

pub fn train_language_grounding(
    world: &LanguageGroundingWorld,
    learner: &mut LanguageGroundingLearner,
    repeats: usize,
) -> Vec<LanguageGroundingPhaseResult> {
    train_core_repeats(world.train_items(), world, learner, repeats)
}

pub fn run_language_grounding_phase(
    stimuli: &[LanguageGroundingStimulus],
    world: &LanguageGroundingWorld,
    learner: &mut LanguageGroundingLearner,
    mode: TeacherMode,
) -> LanguageGroundingPhaseResult {
    run_core_phase(stimuli, world, learner, mode)
}

fn train_items() -> Vec<LanguageGroundingStimulus> {
    vec![
        greeting("T00", "你好", "初次见面，打开交流通道"),
        greeting("T01", "您好，见到你很高兴", "礼貌开场，建立关系"),
        greeting("T02", "hello", "conversation opening with a new person"),
        regret("T10", "我很后悔", "过去做错，想补救但无法重来"),
        regret("T11", "早知道我不该那样说", "自责并希望修复关系"),
        regret("T12", "我想道歉弥补", "承认自己造成了关系破裂"),
        fear("T20", "我有点害怕", "未知风险，需要确认安全"),
        fear("T21", "这件事让我担心", "未来可能有威胁，要保持警惕"),
        fear("T22", "我怕出危险", "外部情况不确定，需要保护自己"),
    ]
}

fn holdout_items() -> Vec<LanguageGroundingStimulus> {
    vec![
        greeting("H00", "嗨，第一次聊", "陌生人开场，想建立联系"),
        greeting("H01", "朋友你好", "熟人聊天开头，维持关系"),
        regret("H10", "如果能重来就好了", "过去选择造成伤害，现在想修复"),
        regret("H11", "我做错了，想补救", "自我原因导致关系破裂"),
        fear("H20", "前面情况不确定，我想先确认", "未知威胁下寻求安全"),
        fear("H21", "我担心会出事", "未来风险引发警惕和保护倾向"),
    ]
}

fn greeting(
    id: impl Into<String>,
    text: impl Into<String>,
    context: impl Into<String>,
) -> LanguageGroundingStimulus {
    LanguageGroundingStimulus::new(id, text, context, LanguageFrame::GREETING)
}

fn regret(
    id: impl Into<String>,
    text: impl Into<String>,
    context: impl Into<String>,
) -> LanguageGroundingStimulus {
    LanguageGroundingStimulus::new(id, text, context, LanguageFrame::REGRET)
}

fn fear(
    id: impl Into<String>,
    text: impl Into<String>,
    context: impl Into<String>,
) -> LanguageGroundingStimulus {
    LanguageGroundingStimulus::new(id, text, context, LanguageFrame::FEAR)
}
