mod planner;
mod state;
mod types;

pub use planner::ActionEstimate;
use state::{
    RStateConfig, apply_action_feedback, apply_observation, apply_teacher_signal, read_r_state,
};
pub use types::{
    ActionFeedback, RuntimeObservation, RuntimeTickInput, RuntimeTickTrace, TeacherSignal,
};

use crate::core::ap::{AuditTrace, DualEnergyStatePool};
use crate::core::prediction::{
    CognitiveFeelingFactory, ExperienceFrame, PredictionConfig, SuccessorMemory,
};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct RuntimeConfig {
    pub r_state: RStateConfig,
    pub prediction: PredictionConfig,
}

#[derive(Debug, Default, Clone)]
pub struct APV21Runtime {
    tick: u64,
    pool: DualEnergyStatePool,
    memory: SuccessorMemory,
    config: RuntimeConfig,
}

impl APV21Runtime {
    pub fn new(config: RuntimeConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn memory(&self) -> &SuccessorMemory {
        &self.memory
    }

    pub fn state_pool(&self) -> &DualEnergyStatePool {
        &self.pool
    }

    pub fn tick(&mut self, input: RuntimeTickInput) -> RuntimeTickTrace {
        self.tick += 1;
        self.pool.clear_tick();
        self.apply_tick_inputs(&input);

        let r_state = read_r_state(&self.pool, &input.observation, self.config.r_state);
        let prediction = self.memory.predict_cstar(&r_state, self.config.prediction);
        prediction.inject_virtual_energy(&mut self.pool);

        let (selected_action, _estimates) = planner::choose_action(
            &self.memory,
            &input.observation,
            &input.actions,
            &input.teacher,
            self.config.prediction,
        )
        .unwrap_or((String::new(), Vec::new()));
        let selected_action = non_empty_action(selected_action);
        if let Some(action) = &selected_action {
            self.pool.mark_action(format!("action::{action}"));
        }

        let feeling = CognitiveFeelingFactory::from_prediction(
            &prediction,
            input.actual_successor.as_deref(),
        );
        let memory_frame_written = self.write_memory_frame(&input, selected_action.as_deref());
        let teacher_audit = AuditTrace::for_mode(input.teacher.mode);

        RuntimeTickTrace {
            tick: self.tick,
            r_state,
            selected_action,
            prediction,
            feeling,
            teacher_audit,
            feedback_written: input.feedback.is_some(),
            memory_frame_written,
        }
    }

    pub fn train_feedback(
        &mut self,
        observation: RuntimeObservation,
        action: impl Into<String>,
        feedback: crate::core::ap::Feedback,
    ) -> RuntimeTickTrace {
        let action = action.into();
        let input = RuntimeTickInput {
            observation,
            actions: vec![action.clone()],
            teacher: TeacherSignal::new(crate::core::ap::TeacherMode::FeedbackOnly)
                .with_feedback(feedback),
            feedback: Some(ActionFeedback { action, feedback }),
            actual_successor: Some(feedback_key(feedback).to_owned()),
        };
        self.tick(input)
    }

    fn apply_tick_inputs(&mut self, input: &RuntimeTickInput) {
        apply_observation(&mut self.pool, &input.observation);
        apply_teacher_signal(&mut self.pool, &input.teacher);
        if let Some(feedback) = &input.feedback {
            apply_action_feedback(&mut self.pool, feedback);
        }
    }

    fn write_memory_frame(
        &mut self,
        input: &RuntimeTickInput,
        selected_action: Option<&str>,
    ) -> bool {
        if !input.teacher.mode.memory_write_enabled() {
            return false;
        }
        let Some(feedback) = &input.feedback else {
            return false;
        };

        let action = selected_action.unwrap_or(&feedback.action);
        let mut state_keys = input.observation.state_keys();
        state_keys.push(format!("action::{action}"));
        self.memory.write(ExperienceFrame::new(
            state_keys,
            [feedback.feedback_key().to_owned()],
        ));
        true
    }
}

fn non_empty_action(action: String) -> Option<String> {
    (!action.is_empty()).then_some(action)
}

fn feedback_key(feedback: crate::core::ap::Feedback) -> &'static str {
    match feedback {
        crate::core::ap::Feedback::Reward => "feedback::Reward",
        crate::core::ap::Feedback::Punishment => "feedback::Punishment",
    }
}
