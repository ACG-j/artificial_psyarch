use std::collections::{HashMap, HashSet};

const TOKEN_LIMIT: usize = 24;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct TransitionMemory {
    outgoing: HashMap<String, HashMap<String, f32>>,
    source_support: HashMap<String, f32>,
}

impl TransitionMemory {
    pub fn observe_transition(&mut self, state_keys: &[String], successor_keys: &[String]) {
        let sources = unique_limited(state_keys);
        let successors = unique_limited(successor_keys);
        for source in &sources {
            *self.source_support.entry(source.clone()).or_default() += 1.0;
            let bucket = self.outgoing.entry(source.clone()).or_default();
            for successor in &successors {
                *bucket.entry(successor.clone()).or_default() += 1.0;
            }
        }
    }

    pub fn transition_score(&self, query_keys: &[String], candidate_keys: &[String]) -> f32 {
        let query = unique_limited(query_keys);
        let candidates = unique_limited(candidate_keys);
        if query.is_empty() || candidates.is_empty() {
            return 0.0;
        }

        let (score, evidence) = query
            .iter()
            .flat_map(|source| {
                candidates
                    .iter()
                    .map(move |candidate| self.single_score(source, candidate))
            })
            .filter(|score| *score > 0.0)
            .fold((0.0, 0), |(total, count), score| (total + score, count + 1));

        if evidence == 0 {
            0.0
        } else {
            (score / evidence as f32).clamp(0.0, 1.0)
        }
    }

    pub fn successor_biases(&self, query_keys: &[String]) -> HashMap<String, f32> {
        let mut totals = HashMap::<String, f32>::new();
        for source in unique_limited(query_keys) {
            let Some(bucket) = self.outgoing.get(&source) else {
                continue;
            };
            let support = self
                .source_support
                .get(&source)
                .copied()
                .unwrap_or(1.0)
                .max(1.0);
            for (successor, count) in bucket {
                *totals.entry(successor.clone()).or_default() += count / support;
            }
        }
        totals
    }

    fn single_score(&self, source: &str, candidate: &str) -> f32 {
        let count = self
            .outgoing
            .get(source)
            .and_then(|bucket| bucket.get(candidate))
            .copied()
            .unwrap_or(0.0);
        if count <= 0.0 {
            return 0.0;
        }
        let support = self
            .source_support
            .get(source)
            .copied()
            .unwrap_or(1.0)
            .max(1.0);
        (count / support).clamp(0.0, 1.0)
    }
}

fn unique_limited(keys: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    keys.iter()
        .filter(|key| seen.insert((*key).clone()))
        .take(TOKEN_LIMIT)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_score_tracks_successor_evidence() {
        let mut memory = TransitionMemory::default();
        memory.observe_transition(&["state::ask".to_owned()], &["action::reply".to_owned()]);

        let score =
            memory.transition_score(&["state::ask".to_owned()], &["action::reply".to_owned()]);

        assert!(score > 0.0);
    }
}
