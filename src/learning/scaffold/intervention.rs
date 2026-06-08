use serde::{Deserialize, Serialize};

use super::phase::TeacherSignalPolicy;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EducationIntervention {
    pub state_items: Vec<String>,
    pub action_biases: Vec<ActionBias>,
    pub feedback: Option<ScaffoldFeedback>,
}

impl EducationIntervention {
    pub fn empty() -> Self {
        Self {
            state_items: Vec::new(),
            action_biases: Vec::new(),
            feedback: None,
        }
    }

    pub fn for_expected_action(expected_action: Option<&str>, strength: f32) -> Self {
        let Some(action) = expected_action else {
            return Self::empty();
        };
        Self {
            state_items: vec![format!("teacher.expected_action:{action}")],
            action_biases: vec![ActionBias {
                action: action.to_owned(),
                strength: strength.clamp(0.0, 1.0),
            }],
            feedback: None,
        }
    }

    pub fn apply_policy(self, policy: TeacherSignalPolicy) -> Self {
        Self {
            state_items: keep_when(policy.state_items, self.state_items),
            action_biases: keep_when(policy.action_biases, self.action_biases),
            feedback: policy.feedback.then_some(self.feedback).flatten(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.state_items.is_empty() && self.action_biases.is_empty() && self.feedback.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionBias {
    pub action: String,
    pub strength: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaffoldFeedback {
    Reward,
    Punishment,
}

fn keep_when<T>(condition: bool, value: Vec<T>) -> Vec<T> {
    if condition { value } else { Vec::new() }
}
