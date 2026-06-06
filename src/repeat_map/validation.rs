use crate::repeat_map::records::{GroupRun, SeedRun, SeedSummary};

pub fn validate_local_records(
    seed_runs: &[SeedRun],
    seed_summaries: &[SeedSummary],
) -> Vec<String> {
    let mut errors = Vec::new();
    let expected_groups = [
        "G1A_RM_AP_STYLE",
        "G1B_RM_STRICT_CORE_BRIDGE",
        "G2_RM_FIXED_HEURISTIC",
    ];

    for seed_run in seed_runs {
        let actual_groups: Vec<_> = seed_run.groups.iter().map(|group| group.group_id).collect();
        if actual_groups != expected_groups {
            errors.push(format!(
                "seed {} groups mismatch: expected {:?}, got {:?}",
                seed_run.seed, expected_groups, actual_groups
            ));
        }

        for group in &seed_run.groups {
            validate_group_no_teacher_leakage(seed_run.seed, group, &mut errors);
            validate_group_summary(seed_run.seed, &group.summary, &mut errors);
        }
    }

    for summary in seed_summaries {
        if summary.real_llm_call_count != 0
            || summary.api_error_count != 0
            || summary.parse_failure_count != 0
            || summary.token_count != 0
            || summary.tool_call_count != 0
        {
            errors.push(format!(
                "seed {} group {} has non-local cost counters",
                summary.seed, summary.group_id
            ));
        }
    }

    errors
}

fn validate_group_no_teacher_leakage(seed: u64, group: &GroupRun, errors: &mut Vec<String>) {
    for phase_name in [
        "pretest_alpha",
        "alpha_holdout",
        "package_reload",
        "beta_holdout",
    ] {
        let Some(events) = group.phases.get(phase_name) else {
            errors.push(format!(
                "seed {} group {} missing phase {}",
                seed, group.group_id, phase_name
            ));
            continue;
        };

        for event in events {
            if event.feedback_to_learner.is_some()
                || event.learning_enabled
                || event.trace.audit.memory_write_enabled
                || event.trace.audit.answer_visible_to_learner
            {
                errors.push(format!(
                    "seed {} group {} event {} leaked teacher signal in {}",
                    seed, group.group_id, event.event_index, phase_name
                ));
            }
        }
    }
}

fn validate_group_summary(seed: u64, summary: &SeedSummary, errors: &mut Vec<String>) {
    match summary.group_id {
        "G1A_RM_AP_STYLE" | "G1B_RM_STRICT_CORE_BRIDGE" => {
            if summary.alpha_train_last_round_accuracy != 1.0
                || summary.alpha_holdout_accuracy != 1.0
                || summary.package_reload_accuracy != 1.0
                || summary.beta_train_last_round_accuracy != 1.0
                || summary.beta_holdout_accuracy != 1.0
            {
                errors.push(format!(
                    "seed {} group {} failed expected local learning/holdout thresholds",
                    seed, summary.group_id
                ));
            }
        }
        "G2_RM_FIXED_HEURISTIC" => {
            if summary.alpha_learning_gain != 0.0 || summary.beta_relearning_gain != 0.0 {
                errors.push(format!(
                    "seed {} group {} should not have learning gain",
                    seed, summary.group_id
                ));
            }
        }
        other => errors.push(format!("seed {} unknown group {}", seed, other)),
    }
}
