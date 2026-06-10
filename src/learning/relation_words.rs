use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::learning::agent::LearnableAgent;
use crate::learning::io::{LearningIoError, read_skill_package, write_skill_package};
use crate::learning::scaffold::{
    ScaffoldPhaseId, ScaffoldSpecRunBundle, ScaffoldSpecRunner, ScaffoldStep, SkillScaffoldSpec,
};
use crate::workspace::ensure_parent;

pub const DEFAULT_RELATION_SKILL_ID: &str = "skill.relation.spatial_words.zh.v1";
pub const DEFAULT_RELATION_DOMAIN: &str = "relation_words";
pub const DEFAULT_RELATION_SPEC: &str = "scaffold-relation-zh-v1-strict.json";
pub const DEFAULT_RELATION_BUNDLE: &str = "scaffold-relation-zh-v1-strict-bundle.json";
pub const DEFAULT_RELATION_SKILL: &str = "skill.relation.spatial_words.zh.v1.apbin";

const MIN_STEPS: usize = 24;
const MIN_PER_RELATION: usize = 3;

const REQUIRED_ACTIONS: [&str; 6] = [
    "RelationWordLeft",
    "RelationWordRight",
    "RelationWordParallel",
    "RelationWordPerpendicular",
    "RelationWordAbove",
    "RelationWordBelow",
];

const REQUIRED_SCENARIOS: [&str; 3] = ["point_point", "line_line", "shape_shape"];

const LEAKAGE_TERMS: [&str; 18] = [
    "relation::left",
    "relation::right",
    "relation::parallel",
    "relation::perpendicular",
    "relation::above",
    "relation::below",
    "answer::",
    "action::",
    "RelationWordLeft",
    "RelationWordRight",
    "RelationWordParallel",
    "RelationWordPerpendicular",
    "RelationWordAbove",
    "RelationWordBelow",
    "left_",
    "right_",
    "parallel_",
    "perp_",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelationWordTrainingReport {
    pub spec_path: String,
    pub skill_path: String,
    pub bundle_path: String,
    pub skill_id: String,
    pub domain: String,
    pub steps: usize,
    pub image_refs: usize,
    pub unique_image_refs: usize,
    pub action_counts: BTreeMap<String, usize>,
    pub scenario_counts: BTreeMap<String, usize>,
    pub audit: RelationWordAuditReport,
    pub scaffold: ScaffoldMetricSummary,
    pub reload_probe: Option<ReloadProbeSummary>,
}

impl RelationWordTrainingReport {
    pub fn passed(&self) -> bool {
        self.pass_checks().into_iter().all(|passed| passed)
    }

    fn pass_checks(&self) -> [bool; 6] {
        [
            self.audit.passed,
            self.scaffold.teacher_off_clean,
            self.scaffold.cold_retest_clean,
            self.scaffold.teacher_off_accuracy >= 1.0,
            self.scaffold.cold_retest_accuracy >= 1.0,
            self.reload_probe_passed(),
        ]
    }

    fn reload_probe_passed(&self) -> bool {
        self.reload_probe
            .as_ref()
            .is_none_or(ReloadProbeSummary::passed)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScaffoldMetricSummary {
    pub teacher_off_accuracy: f32,
    pub cold_retest_accuracy: f32,
    pub teacher_off_clean: bool,
    pub cold_retest_clean: bool,
    pub mastery_estimate: f32,
    pub mastery_success_steps: usize,
    pub mastery_failure_steps: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReloadProbeSummary {
    pub accuracy: f32,
    pub clean: bool,
    pub attempts: usize,
    pub answers: Vec<String>,
}

impl ReloadProbeSummary {
    fn passed(&self) -> bool {
        self.accuracy >= 1.0 && self.clean
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationWordAuditReport {
    pub passed: bool,
    pub issues: Vec<String>,
}

impl RelationWordAuditReport {
    pub fn pass() -> Self {
        Self {
            passed: true,
            issues: Vec::new(),
        }
    }

    fn from_issues(issues: Vec<String>) -> Self {
        Self {
            passed: issues.is_empty(),
            issues,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationWordTrainingConfig {
    pub spec_path: PathBuf,
    pub bundle_path: PathBuf,
    pub skill_path: PathBuf,
    pub domain: String,
    pub fail_on_audit: bool,
    pub reload_probe: bool,
}

pub fn audit_relation_word_spec(spec: &SkillScaffoldSpec) -> RelationWordAuditReport {
    RelationWordAudit::new(spec).run()
}

pub fn run_relation_word_training(
    spec: SkillScaffoldSpec,
    config: &RelationWordTrainingConfig,
) -> Result<(RelationWordTrainingReport, ScaffoldSpecRunBundle), LearningIoError> {
    let audit = audit_relation_word_spec(&spec);
    if let Some(result) = audit_failure_result(&spec, config, &audit) {
        return Ok(result);
    }
    run_audited_relation_word_training(spec, config, audit)
}

fn audit_failure_result(
    spec: &SkillScaffoldSpec,
    config: &RelationWordTrainingConfig,
    audit: &RelationWordAuditReport,
) -> Option<(RelationWordTrainingReport, ScaffoldSpecRunBundle)> {
    (config.fail_on_audit && !audit.passed).then(|| {
        (
            report_without_training(spec, config, audit.clone()),
            empty_bundle(spec.clone()),
        )
    })
}

fn run_audited_relation_word_training(
    spec: SkillScaffoldSpec,
    config: &RelationWordTrainingConfig,
    audit: RelationWordAuditReport,
) -> Result<(RelationWordTrainingReport, ScaffoldSpecRunBundle), LearningIoError> {
    let mut agent = LearnableAgent::new(config.domain.clone());
    let bundle = ScaffoldSpecRunner::new(&config.domain).run(&mut agent, &spec);
    save_trained_skill(&agent, &spec, &config.skill_path)?;
    let reload_probe = maybe_run_reload_probe(config, &bundle)?;
    let report = build_report(spec, config, audit, &bundle, reload_probe);
    Ok((report, bundle))
}

fn save_trained_skill(
    agent: &LearnableAgent,
    spec: &SkillScaffoldSpec,
    skill_path: &Path,
) -> Result<(), LearningIoError> {
    ensure_parent(skill_path)?;
    write_skill_package(
        skill_path,
        &agent.export_skill_package(&spec.skill_id, &spec.skill_id),
    )
}

fn maybe_run_reload_probe(
    config: &RelationWordTrainingConfig,
    bundle: &ScaffoldSpecRunBundle,
) -> Result<Option<ReloadProbeSummary>, LearningIoError> {
    config
        .reload_probe
        .then(|| run_reload_probe(&config.skill_path, bundle, &config.domain))
        .transpose()
}

fn run_reload_probe(
    skill_path: &Path,
    bundle: &ScaffoldSpecRunBundle,
    domain: &str,
) -> Result<ReloadProbeSummary, LearningIoError> {
    let mut agent = LearnableAgent::from_skill_package(read_skill_package(skill_path)?);
    let probe_bundle = ScaffoldSpecRunner::new(domain).run(&mut agent, &bundle.spec);
    Ok(ReloadProbeSummary {
        accuracy: probe_bundle.report.teacher_off_accuracy(),
        clean: probe_bundle.report.teacher_off_clean(),
        attempts: phase_attempt_count(&probe_bundle, ScaffoldPhaseId::TeacherOff),
        answers: phase_answers(&probe_bundle, ScaffoldPhaseId::TeacherOff),
    })
}

fn build_report(
    spec: SkillScaffoldSpec,
    config: &RelationWordTrainingConfig,
    audit: RelationWordAuditReport,
    bundle: &ScaffoldSpecRunBundle,
    reload_probe: Option<ReloadProbeSummary>,
) -> RelationWordTrainingReport {
    RelationWordTrainingReport {
        spec_path: config.spec_path.display().to_string(),
        skill_path: config.skill_path.display().to_string(),
        bundle_path: config.bundle_path.display().to_string(),
        skill_id: spec.skill_id.clone(),
        domain: config.domain.clone(),
        steps: spec.steps.len(),
        image_refs: image_refs(&spec).len(),
        unique_image_refs: image_refs(&spec).into_iter().collect::<BTreeSet<_>>().len(),
        action_counts: action_counts(&spec),
        scenario_counts: scenario_counts(&spec),
        audit,
        scaffold: ScaffoldMetricSummary::from(bundle),
        reload_probe,
    }
}

fn report_without_training(
    spec: &SkillScaffoldSpec,
    config: &RelationWordTrainingConfig,
    audit: RelationWordAuditReport,
) -> RelationWordTrainingReport {
    RelationWordTrainingReport {
        spec_path: config.spec_path.display().to_string(),
        skill_path: config.skill_path.display().to_string(),
        bundle_path: config.bundle_path.display().to_string(),
        skill_id: spec.skill_id.clone(),
        domain: config.domain.clone(),
        steps: spec.steps.len(),
        image_refs: image_refs(spec).len(),
        unique_image_refs: image_refs(spec).into_iter().collect::<BTreeSet<_>>().len(),
        action_counts: action_counts(spec),
        scenario_counts: scenario_counts(spec),
        audit,
        scaffold: ScaffoldMetricSummary::default(),
        reload_probe: None,
    }
}

fn empty_bundle(spec: SkillScaffoldSpec) -> ScaffoldSpecRunBundle {
    ScaffoldSpecRunBundle {
        spec: spec.clone(),
        report: crate::learning::scaffold::ScaffoldRunReport {
            skill_id: spec.skill_id.clone(),
            phases: Vec::new(),
        },
        mastery: crate::learning::scaffold::ScaffoldMasterySummary {
            skill_id: spec.skill_id,
            mastery_estimate: 0.0,
            success_steps: 0,
            failure_steps: 0,
            last_step_id: String::new(),
            last_effective_strength: 0.0,
        },
    }
}

impl Default for ScaffoldMetricSummary {
    fn default() -> Self {
        Self {
            teacher_off_accuracy: 0.0,
            cold_retest_accuracy: 0.0,
            teacher_off_clean: false,
            cold_retest_clean: false,
            mastery_estimate: 0.0,
            mastery_success_steps: 0,
            mastery_failure_steps: 0,
        }
    }
}

impl From<&ScaffoldSpecRunBundle> for ScaffoldMetricSummary {
    fn from(bundle: &ScaffoldSpecRunBundle) -> Self {
        Self {
            teacher_off_accuracy: bundle.report.teacher_off_accuracy(),
            cold_retest_accuracy: bundle.report.cold_retest_accuracy(),
            teacher_off_clean: bundle.report.teacher_off_clean(),
            cold_retest_clean: cold_retest_clean(bundle),
            mastery_estimate: bundle.mastery.mastery_estimate,
            mastery_success_steps: bundle.mastery.success_steps,
            mastery_failure_steps: bundle.mastery.failure_steps,
        }
    }
}

fn cold_retest_clean(bundle: &ScaffoldSpecRunBundle) -> bool {
    bundle
        .report
        .phases
        .iter()
        .filter(|phase| phase.phase_id == ScaffoldPhaseId::ColdRetest)
        .all(|phase| phase.teacher_packet_empty())
}

fn phase_attempt_count(bundle: &ScaffoldSpecRunBundle, phase_id: ScaffoldPhaseId) -> usize {
    bundle
        .report
        .phases
        .iter()
        .find(|phase| phase.phase_id == phase_id)
        .map(|phase| phase.attempts.len())
        .unwrap_or_default()
}

fn phase_answers(bundle: &ScaffoldSpecRunBundle, phase_id: ScaffoldPhaseId) -> Vec<String> {
    bundle
        .report
        .phases
        .iter()
        .find(|phase| phase.phase_id == phase_id)
        .map(|phase| {
            phase
                .attempts
                .iter()
                .map(|attempt| attempt.response.clone())
                .collect()
        })
        .unwrap_or_default()
}

struct RelationWordAudit<'a> {
    spec: &'a SkillScaffoldSpec,
    issues: Vec<String>,
}

impl<'a> RelationWordAudit<'a> {
    fn new(spec: &'a SkillScaffoldSpec) -> Self {
        Self {
            spec,
            issues: Vec::new(),
        }
    }

    fn run(mut self) -> RelationWordAuditReport {
        self.require_step_count();
        self.require_phase_contracts();
        self.require_actions();
        self.require_scenarios();
        self.require_visual_refs();
        self.reject_leakage_terms();
        RelationWordAuditReport::from_issues(self.issues)
    }

    fn require_step_count(&mut self) {
        self.require(
            self.spec.steps.len() >= MIN_STEPS,
            format!("steps must be >= {MIN_STEPS}"),
        );
    }

    fn require_phase_contracts(&mut self) {
        self.require_phase_silence(ScaffoldPhaseId::TeacherOff);
        self.require_phase_silence(ScaffoldPhaseId::ColdRetest);
        let feedback_only = self.spec.phase(ScaffoldPhaseId::FeedbackOnly);
        self.require(
            !feedback_only.teacher_signal.state_items
                && !feedback_only.teacher_signal.action_biases
                && feedback_only.teacher_signal.feedback,
            "feedback_only must hide state/action bias and keep feedback".to_owned(),
        );
    }

    fn require_phase_silence(&mut self, phase_id: ScaffoldPhaseId) {
        let phase = self.spec.phase(phase_id);
        self.require(
            !phase.teacher_signal.state_items
                && !phase.teacher_signal.action_biases
                && !phase.teacher_signal.feedback,
            format!("{phase_id:?} teacher_signal must be all false"),
        );
    }

    fn require_actions(&mut self) {
        for action in REQUIRED_ACTIONS {
            self.require(
                action_count(self.spec, action) >= MIN_PER_RELATION,
                format!("{action} must have at least {MIN_PER_RELATION} steps"),
            );
        }
    }

    fn require_scenarios(&mut self) {
        for scenario in REQUIRED_SCENARIOS {
            self.require(
                self.spec
                    .steps
                    .iter()
                    .any(|step| step.scenario_tags.iter().any(|tag| tag == scenario)),
                format!("missing scenario tag {scenario}"),
            );
        }
    }

    fn require_visual_refs(&mut self) {
        let refs = image_refs(self.spec);
        self.require(
            refs.len() == self.spec.steps.len(),
            "each step must contain exactly one image:: state item".to_owned(),
        );
        self.require(
            refs.iter().collect::<BTreeSet<_>>().len() == refs.len(),
            "image:: refs must be unique per step".to_owned(),
        );
    }

    fn reject_leakage_terms(&mut self) {
        for step in &self.spec.steps {
            self.reject_step_leakage(step);
        }
    }

    fn reject_step_leakage(&mut self, step: &ScaffoldStep) {
        for item in &step.state_items {
            if let Some(term) = leakage_term(item) {
                self.issues.push(format!(
                    "{} state item leaks term {term}: {item}",
                    step.step_id
                ));
            }
        }
    }

    fn require(&mut self, passed: bool, issue: String) {
        if !passed {
            self.issues.push(issue);
        }
    }
}

fn leakage_term(item: &str) -> Option<&'static str> {
    LEAKAGE_TERMS
        .iter()
        .find(|term| item.contains(**term))
        .copied()
}

fn image_refs(spec: &SkillScaffoldSpec) -> Vec<String> {
    spec.steps
        .iter()
        .filter_map(step_image_ref)
        .collect::<Vec<_>>()
}

fn step_image_ref(step: &ScaffoldStep) -> Option<String> {
    let refs = step
        .state_items
        .iter()
        .filter_map(|item| item.strip_prefix("image::"))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    (refs.len() == 1).then(|| refs[0].clone())
}

fn action_counts(spec: &SkillScaffoldSpec) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for action in spec
        .steps
        .iter()
        .flat_map(|step| step.action_biases.iter().map(|bias| bias.action.clone()))
    {
        *counts.entry(action).or_default() += 1;
    }
    counts
}

fn action_count(spec: &SkillScaffoldSpec, action: &str) -> usize {
    spec.steps
        .iter()
        .filter(|step| step.action_biases.iter().any(|bias| bias.action == action))
        .count()
}

fn scenario_counts(spec: &SkillScaffoldSpec) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for tag in spec.steps.iter().flat_map(|step| step.scenario_tags.iter()) {
        *counts.entry(tag.clone()).or_default() += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learning::scaffold::{
        ScaffoldPhase, StepActionBias, StepFeedback, TeacherSignalPolicy,
    };

    #[test]
    fn audit_rejects_label_leaking_image_names() {
        let spec = spec_with_steps(|index| {
            format!("image::.ap/exports/media/relation/left_pp_{index:03}.svg")
        });

        let audit = audit_relation_word_spec(&spec);

        assert!(!audit.passed);
        assert!(
            audit
                .issues
                .iter()
                .any(|issue| issue.contains("leaks term left_"))
        );
    }

    #[test]
    fn audit_accepts_neutral_visual_feature_spec() {
        let spec = spec_with_steps(|index| {
            format!("image::.ap/exports/media/relation/asset_{index:03}.svg")
        });

        let audit = audit_relation_word_spec(&spec);

        assert_eq!(audit, RelationWordAuditReport::pass());
    }

    fn spec_with_steps(image: impl Fn(usize) -> String) -> SkillScaffoldSpec {
        let mut spec = SkillScaffoldSpec::new(DEFAULT_RELATION_SKILL_ID);
        spec.phases = phases();
        spec.steps = REQUIRED_ACTIONS
            .iter()
            .flat_map(|action| (0..4).map(move |index| (*action, index)))
            .enumerate()
            .map(|(index, (action, local_index))| step(index, local_index, action, &image))
            .collect();
        spec
    }

    fn phases() -> Vec<ScaffoldPhase> {
        vec![
            phase(ScaffoldPhaseId::Demonstrate, true, true, true),
            phase(ScaffoldPhaseId::StrongScaffold, true, true, true),
            phase(ScaffoldPhaseId::WeakScaffold, true, true, true),
            phase(ScaffoldPhaseId::FeedbackOnly, false, false, true),
            phase(ScaffoldPhaseId::TeacherOff, false, false, false),
            phase(ScaffoldPhaseId::ColdRetest, false, false, false),
        ]
    }

    fn phase(
        phase_id: ScaffoldPhaseId,
        state_items: bool,
        action_biases: bool,
        feedback: bool,
    ) -> ScaffoldPhase {
        ScaffoldPhase {
            phase_id,
            strength: phase_id.default_strength(),
            teacher_signal: TeacherSignalPolicy {
                state_items,
                action_biases,
                feedback,
            },
        }
    }

    fn step(
        index: usize,
        local_index: usize,
        action: &str,
        image: &impl Fn(usize) -> String,
    ) -> ScaffoldStep {
        ScaffoldStep {
            step_id: format!("step-{index:03}"),
            title: format!("visual relation {index}"),
            scenario_tags: vec![scenario_tag(local_index).to_owned()],
            state_items: vec![
                image(index),
                format!("object::a center=({},10)", 10 + index),
                format!("object::b center=({},20)", 20 + index),
            ],
            action_biases: vec![StepActionBias::new(action, 1.0)],
            feedback: Some(StepFeedback::Reward),
            expected_evidence: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn scenario_tag(index: usize) -> &'static str {
        REQUIRED_SCENARIOS[index % REQUIRED_SCENARIOS.len()]
    }
}
