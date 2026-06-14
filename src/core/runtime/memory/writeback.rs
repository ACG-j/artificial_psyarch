use crate::core::ap::Feedback;
use crate::core::runtime::types::ActionFeedback;

use super::{FeedbackSnapshotInput, MemorySnapshot};

pub fn build_feedback_snapshot(input: &FeedbackSnapshotInput<'_>) -> MemorySnapshot {
    let state_field_items = state_field_items(input);
    let anchor_items = input.observation.state_keys();
    let prediction_payload_items = prediction_payload_items(input.feedback);
    let action_feedback_items = action_feedback_items(input.feedback);

    MemorySnapshot {
        tick: input.tick,
        state_field_items,
        anchor_items,
        prediction_payload_items,
        action_feedback_items,
        write_policy: "feedback_memory_snapshot/v0.3".to_owned(),
    }
}

fn state_field_items(input: &FeedbackSnapshotInput<'_>) -> Vec<String> {
    let mut items = input.observation.state_keys();
    items.push(format!("action::{}", input.action));
    items.push(input.feedback.feedback_key().to_owned());
    items.extend(action_feedback_items(input.feedback));
    items.sort();
    items.dedup();
    items
}

fn prediction_payload_items(feedback: &ActionFeedback) -> Vec<String> {
    vec![
        feedback.feedback_key().to_owned(),
        action_outcome_key(&feedback.action, feedback.feedback),
    ]
}

fn action_feedback_items(feedback: &ActionFeedback) -> Vec<String> {
    vec![
        format!(
            "action_feedback::{}::{:?}",
            feedback.action, feedback.feedback
        ),
        action_outcome_key(&feedback.action, feedback.feedback),
    ]
}

fn action_outcome_key(action: &str, feedback: Feedback) -> String {
    match feedback {
        Feedback::Reward => format!("action_outcome::{action}::rewarded"),
        Feedback::Punishment => format!("action_outcome::{action}::punished"),
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ap::Feedback;
    use crate::core::runtime::types::{ActionFeedback, RuntimeObservation};

    use super::*;

    #[test]
    fn feedback_snapshot_contains_action_feedback_and_outcome() {
        let observation = RuntimeObservation::new("ctx", "s0", ["feature::x"]);
        let feedback = ActionFeedback {
            action: "do_it".to_owned(),
            feedback: Feedback::Reward,
        };
        let snapshot = build_feedback_snapshot(&FeedbackSnapshotInput {
            tick: 1,
            observation: &observation,
            action: "do_it",
            feedback: &feedback,
        });

        assert!(
            snapshot
                .state_field_items
                .contains(&"action_outcome::do_it::rewarded".to_owned())
        );
        assert!(
            snapshot
                .prediction_payload_items
                .contains(&"feedback::Reward".to_owned())
        );
    }
}
