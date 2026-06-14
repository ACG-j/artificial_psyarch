use std::collections::{HashMap, HashSet};

const SUPPORT_FLOOR: f32 = 1.0;
const PAIR_LIMIT: usize = 24;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct OnlineAssociationStore {
    support: HashMap<String, f32>,
    positive: HashMap<(String, String), f32>,
    negative: HashMap<(String, String), f32>,
}

impl OnlineAssociationStore {
    pub fn observe_rewarded_frame(&mut self, state_keys: &[String], successor_keys: &[String]) {
        self.observe_pairs(state_keys, successor_keys, FeedbackPolarity::Positive);
    }

    pub fn observe_punished_frame(&mut self, state_keys: &[String], successor_keys: &[String]) {
        self.observe_pairs(state_keys, successor_keys, FeedbackPolarity::Negative);
    }

    pub fn learned_similarity(&self, query_keys: &[String], candidate_keys: &[String]) -> f32 {
        let query = unique_limited(query_keys);
        let candidates = unique_limited(candidate_keys);
        if query.is_empty() || candidates.is_empty() {
            return 0.0;
        }

        let (score, evidence) = query
            .iter()
            .flat_map(|query_key| {
                candidates
                    .iter()
                    .map(move |candidate_key| self.pair_score(query_key, candidate_key))
            })
            .filter(|score| *score != 0.0)
            .fold((0.0, 0), |(total, count), score| (total + score, count + 1));

        if evidence == 0 {
            0.0
        } else {
            (score / evidence as f32).clamp(-1.0, 1.0)
        }
    }

    fn observe_pairs(
        &mut self,
        state_keys: &[String],
        successor_keys: &[String],
        polarity: FeedbackPolarity,
    ) {
        let state = unique_limited(state_keys);
        let successors = unique_limited(successor_keys);
        for left in &state {
            self.observe_key_pairs(left, &successors, polarity);
        }
    }

    fn observe_key_pairs(&mut self, left: &str, successors: &[String], polarity: FeedbackPolarity) {
        *self.support.entry(left.to_owned()).or_default() += 1.0;
        for right in successors {
            *self.support.entry(right.clone()).or_default() += 1.0;
            self.observe_pair(left, right, polarity);
        }
    }

    fn observe_pair(&mut self, left: &str, right: &str, polarity: FeedbackPolarity) {
        match polarity {
            FeedbackPolarity::Positive => add_pair(&mut self.positive, left, right),
            FeedbackPolarity::Negative => add_pair(&mut self.negative, left, right),
        }
    }

    fn pair_score(&self, left: &str, right: &str) -> f32 {
        let key = ordered_pair(left, right);
        let positive = *self.positive.get(&key).unwrap_or(&0.0);
        let negative = *self.negative.get(&key).unwrap_or(&0.0);
        if positive == 0.0 && negative == 0.0 {
            return 0.0;
        }
        let support = self
            .support
            .get(left)
            .copied()
            .unwrap_or(SUPPORT_FLOOR)
            .max(SUPPORT_FLOOR);
        ((positive - negative) / support).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FeedbackPolarity {
    Positive,
    Negative,
}

fn add_pair(index: &mut HashMap<(String, String), f32>, left: &str, right: &str) {
    let key = ordered_pair(left, right);
    *index.entry(key).or_default() += 1.0;
}

fn ordered_pair(left: &str, right: &str) -> (String, String) {
    if left <= right {
        (left.to_owned(), right.to_owned())
    } else {
        (right.to_owned(), left.to_owned())
    }
}

fn unique_limited(keys: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    keys.iter()
        .filter(|key| seen.insert((*key).clone()))
        .take(PAIR_LIMIT)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reward_and_punishment_move_similarity_in_opposite_directions() {
        let state = vec!["state::math".to_owned(), "action::add".to_owned()];
        let reward = vec!["feedback::Reward".to_owned()];
        let punishment = vec!["feedback::Punishment".to_owned()];
        let mut store = OnlineAssociationStore::default();

        store.observe_rewarded_frame(&state, &reward);
        let positive = store.learned_similarity(&state, &reward);

        store.observe_punished_frame(&state, &punishment);
        let negative = store.learned_similarity(&state, &punishment);

        assert!(positive > 0.0);
        assert!(negative < positive);
    }
}
