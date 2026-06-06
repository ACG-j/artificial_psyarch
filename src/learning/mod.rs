pub mod agent;
pub mod io;
pub mod model;
pub mod protocol;
pub mod runner;

pub use agent::{LearnableAgent, LearnedSkillPackage};
pub use io::{LearningIoError, read_learning_request, write_lesson_bundle};
pub use model::{
    ArtifactKind, ArtifactRef, FeedbackPolicy, LearningInput, LearningMaterial, LearningSource,
    Lesson, LessonAttempt, LessonTask, MaterialStimulus, SkillReport, SkillReportStatus,
};
pub use protocol::{
    AgentLearningRequest, AgentLearningResponse, ConversationTurn, LlmBridge, MediaOutput,
    PlannedLesson,
};
pub use runner::{LessonRunReport, LessonRunner};
