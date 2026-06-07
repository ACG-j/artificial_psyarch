use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::core::ap::{AuditTrace, TaintAuditSummary};
use crate::experiments::records::{ExperimentRecords, ExperimentRun};
use crate::repeat_map::records::{Records as RepeatMapRecords, SeedSummary};

mod case_snapshot;
mod reproduction;

pub use case_snapshot::{CaseSnapshot, CaseSnapshotBundle};
pub use reproduction::ReproductionRecord;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PaperArtifactBundle {
    pub results: KeySuiteResults,
    pub claim_matrix: ClaimMatrix,
    pub taint_audit: KeySuiteTaintAudit,
    pub case_snapshots: CaseSnapshotBundle,
    pub reproduction: ReproductionRecord,
    pub provenance: ArtifactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArtifactProvenance {
    pub schema_id: &'static str,
    pub generator: &'static str,
    pub git_commit: Option<String>,
    pub git_dirty: Option<bool>,
    pub archive_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeySuiteResults {
    pub schema_id: &'static str,
    pub route: &'static str,
    pub evidence_level: &'static str,
    pub status: &'static str,
    pub suite_count: usize,
    pub passed_count: usize,
    pub suites: Vec<KeySuiteResult>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeySuiteResult {
    pub id: &'static str,
    pub claim_id: &'static str,
    pub title: &'static str,
    pub status: &'static str,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaimMatrix {
    pub schema_id: &'static str,
    pub route: &'static str,
    pub claims: Vec<ClaimEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaimEntry {
    pub suite_id: &'static str,
    pub claim_id: &'static str,
    pub evidence_topic: &'static str,
    pub status: &'static str,
    pub supports: &'static str,
    pub does_not_support: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeySuiteTaintAudit {
    pub schema_id: &'static str,
    pub route: &'static str,
    pub status: &'static str,
    pub summary: TaintAuditSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManifestSha256 {
    pub schema_id: &'static str,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManifestFile {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenPaperArtifact {
    pub out_dir: PathBuf,
    pub manifest: ManifestSha256,
}

pub fn build_paper_artifact_bundle(
    experiments: &ExperimentRecords,
    repeat_map: &RepeatMapRecords,
) -> PaperArtifactBundle {
    build_paper_artifact_bundle_with_provenance(
        experiments,
        repeat_map,
        ArtifactProvenance::unknown(),
    )
}

pub fn build_paper_artifact_bundle_with_provenance(
    experiments: &ExperimentRecords,
    repeat_map: &RepeatMapRecords,
    provenance: ArtifactProvenance,
) -> PaperArtifactBundle {
    let suites = build_key_suite_results(experiments, repeat_map);
    PaperArtifactBundle {
        results: KeySuiteResults::new(suites),
        claim_matrix: ClaimMatrix::from_claims(CLAIM_SPECS),
        taint_audit: KeySuiteTaintAudit::from_records(experiments, repeat_map),
        case_snapshots: case_snapshot::build_case_snapshot_bundle(experiments, repeat_map),
        reproduction: ReproductionRecord::from_inputs(experiments, repeat_map, &provenance),
        provenance,
    }
}

pub fn write_paper_artifact_bundle(
    out_dir: &Path,
    bundle: &PaperArtifactBundle,
) -> Result<WrittenPaperArtifact, Box<dyn std::error::Error>> {
    fs::create_dir_all(out_dir)?;
    let files = artifact_files(bundle)?;
    write_artifact_files(out_dir, &files)?;
    let manifest = build_manifest(&files);
    write_manifest(out_dir, &manifest)?;

    Ok(WrittenPaperArtifact {
        out_dir: out_dir.to_path_buf(),
        manifest,
    })
}

fn artifact_files(
    bundle: &PaperArtifactBundle,
) -> Result<Vec<ArtifactFile>, Box<dyn std::error::Error>> {
    Ok(vec![
        ArtifactFile::json("KEY_SUITE_RESULTS.json", &bundle.results)?,
        ArtifactFile::json("CLAIM_MATRIX.json", &bundle.claim_matrix)?,
        ArtifactFile::json("TAINT_AUDIT_SUMMARY.json", &bundle.taint_audit)?,
        ArtifactFile::json("CASE_SNAPSHOTS.json", &bundle.case_snapshots)?,
        ArtifactFile::json("REPRODUCTION_RECORD.json", &bundle.reproduction)?,
        ArtifactFile::json("PROVENANCE.json", &bundle.provenance)?,
        ArtifactFile::text(
            "KEY_SUITE_REPORT.md",
            render_key_suite_report(
                &bundle.results,
                &bundle.taint_audit,
                &bundle.case_snapshots,
                &bundle.reproduction,
            ),
        ),
    ])
}

fn write_artifact_files(
    out_dir: &Path,
    files: &[ArtifactFile],
) -> Result<(), Box<dyn std::error::Error>> {
    for file in files {
        fs::write(out_dir.join(file.name), &file.bytes)?;
    }
    Ok(())
}

fn build_manifest(files: &[ArtifactFile]) -> ManifestSha256 {
    ManifestSha256 {
        schema_id: "paper_artifact_manifest/v0.1",
        files: files.iter().map(ManifestFile::from_artifact_file).collect(),
    }
}

fn write_manifest(
    out_dir: &Path,
    manifest: &ManifestSha256,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::write(
        out_dir.join("MANIFEST_SHA256.json"),
        serde_json::to_vec_pretty(manifest)?,
    )?;
    Ok(())
}

impl ManifestFile {
    fn from_artifact_file(file: &ArtifactFile) -> Self {
        Self {
            path: file.name.to_owned(),
            sha256: sha256_hex(&file.bytes),
            bytes: file.bytes.len() as u64,
        }
    }
}

impl KeySuiteResults {
    fn new(suites: Vec<KeySuiteResult>) -> Self {
        let passed_count = suites.iter().filter(|suite| suite.status == "PASS").count();
        let suite_count = suites.len();
        Self {
            schema_id: "canonical_key_suite_local/v0.1",
            route: "AP-Core clean-room local",
            evidence_level: "E4-local",
            status: if passed_count == suite_count {
                "PASS"
            } else {
                "FAIL"
            },
            suite_count,
            passed_count,
            suites,
        }
    }
}

impl ArtifactProvenance {
    pub fn new(git_commit: Option<String>, git_dirty: Option<bool>) -> Self {
        Self {
            schema_id: "paper_artifact_provenance/v0.1",
            generator: "paper_key_suite",
            git_commit,
            git_dirty,
            archive_sha256: None,
        }
    }

    pub fn unknown() -> Self {
        Self::new(None, None)
    }
}

impl ClaimMatrix {
    fn from_claims(specs: &[ClaimSpec]) -> Self {
        Self {
            schema_id: "claim_matrix/v0.1",
            route: "AP-Core clean-room local",
            claims: specs
                .iter()
                .map(|spec| ClaimEntry {
                    suite_id: spec.suite_id,
                    claim_id: spec.claim_id,
                    evidence_topic: spec.title,
                    status: "tracked",
                    supports: spec.supports,
                    does_not_support: spec.does_not_support,
                })
                .collect(),
        }
    }
}

impl KeySuiteTaintAudit {
    fn from_records(experiments: &ExperimentRecords, repeat_map: &RepeatMapRecords) -> Self {
        let summary = TaintAuditSummary::from_teacher_off_traces(
            experiment_teacher_off_traces(experiments)
                .chain(repeat_map_teacher_off_traces(repeat_map)),
        );
        Self {
            schema_id: "taint_audit_summary/v0.1",
            route: "AP-Core clean-room local",
            status: if summary.passed() { "PASS" } else { "FAIL" },
            summary,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ClaimSpec {
    suite_id: &'static str,
    claim_id: &'static str,
    title: &'static str,
    supports: &'static str,
    does_not_support: &'static str,
}

const CLAIM_SPECS: &[ClaimSpec] = &[
    ClaimSpec {
        suite_id: "KS-001",
        claim_id: "CORE-001",
        title: "StrictCore-0 foundation boundary suite",
        supports: "minimal action-feedback-memory and reload boundary",
        does_not_support: "open-world general learning",
    },
    ClaimSpec {
        suite_id: "KS-002",
        claim_id: "CORE-002",
        title: "LoopLearn-1 blind action-feedback closed loop",
        supports: "action consequences can bias later choices",
        does_not_support: "blind learning for arbitrary tasks",
    },
    ClaimSpec {
        suite_id: "KS-003",
        claim_id: "CORE-003",
        title: "LoopLearn-2 compositional feature generalization",
        supports: "local numeric feature contribution composition",
        does_not_support: "complete semantic representation",
    },
    ClaimSpec {
        suite_id: "KS-004",
        claim_id: "CORE-004",
        title: "CountLoop-0 object quantity and add/remove acquisition",
        supports: "small controlled quantity and add/remove transfer",
        does_not_support: "unbounded natural number concept",
    },
    ClaimSpec {
        suite_id: "KS-005",
        claim_id: "CORE-005",
        title: "Multimodal NoInject0 raw sensor feature association",
        supports: "raw byte feature to label association under teacher-off query",
        does_not_support: "open-world OCR, ASR, or object recognition",
    },
    ClaimSpec {
        suite_id: "KS-006",
        claim_id: "CORE-006",
        title: "ElementaryMath NoSolver 0-4",
        supports: "controlled no-solver arithmetic process slices",
        does_not_support: "complete elementary mathematics",
    },
    ClaimSpec {
        suite_id: "KS-007",
        claim_id: "CORE-007",
        title: "Math-FullChain0/1 equation word problem chain",
        supports: "controlled linear equation word-problem process chain",
        does_not_support: "arbitrary natural-language algebra word problems",
    },
    ClaimSpec {
        suite_id: "KS-008",
        claim_id: "CORE-008",
        title: "AP learned skill registry",
        supports: "validated skill dependency declaration and reload boundary",
        does_not_support: "universal solver or answer table",
    },
];

fn build_key_suite_results(
    experiments: &ExperimentRecords,
    repeat_map: &RepeatMapRecords,
) -> Vec<KeySuiteResult> {
    let experiment_index = index_experiments(experiments);
    vec![
        suite_result(
            CLAIM_SPECS[0],
            repeat_map.validation_errors.is_empty() && strict_core_reload_passes(repeat_map),
            strict_core_evidence(repeat_map),
        ),
        suite_result(
            CLAIM_SPECS[1],
            repeat_map.validation_errors.is_empty() && loop_learn_passes(repeat_map),
            loop_learn_evidence(repeat_map),
        ),
        experiment_suite_result(CLAIM_SPECS[2], &experiment_index, &["feature_combo"]),
        experiment_suite_result(CLAIM_SPECS[3], &experiment_index, &["count_loop"]),
        experiment_suite_result(CLAIM_SPECS[4], &experiment_index, &["sensor_assoc"]),
        experiment_suite_result(
            CLAIM_SPECS[5],
            &experiment_index,
            &[
                "math_slice_add_sub",
                "math_slice_mul_div",
                "math_slice_vertical_add_sub",
                "math_slice_vertical_multiply",
                "math_slice_vertical_division",
            ],
        ),
        experiment_suite_result(CLAIM_SPECS[6], &experiment_index, &["math_fullchain"]),
        suite_result(
            CLAIM_SPECS[7],
            experiment_passes(&experiment_index, "math_fullchain")
                && repeat_map.validation_errors.is_empty(),
            vec![
                "math_fullchain exports dependency-declared skill manifest".to_owned(),
                "repeat_map validates package reload under teacher-off".to_owned(),
            ],
        ),
    ]
}

fn suite_result(spec: ClaimSpec, passed: bool, evidence: Vec<String>) -> KeySuiteResult {
    KeySuiteResult {
        id: spec.suite_id,
        claim_id: spec.claim_id,
        title: spec.title,
        status: if passed { "PASS" } else { "FAIL" },
        evidence,
    }
}

fn experiment_suite_result(
    spec: ClaimSpec,
    index: &BTreeMap<&'static str, &ExperimentRun>,
    required_ids: &[&'static str],
) -> KeySuiteResult {
    let evidence = required_ids
        .iter()
        .map(|id| experiment_evidence(index, id))
        .collect::<Vec<_>>();
    let passed = required_ids.iter().all(|id| experiment_passes(index, id));
    suite_result(spec, passed, evidence)
}

fn index_experiments(records: &ExperimentRecords) -> BTreeMap<&'static str, &ExperimentRun> {
    records
        .experiments
        .iter()
        .map(|run| (run.experiment_id, run))
        .collect()
}

fn experiment_passes(index: &BTreeMap<&'static str, &ExperimentRun>, id: &str) -> bool {
    index
        .get(id)
        .map(|run| {
            run.summary.train_last_round_accuracy == 1.0 && run.summary.holdout_accuracy == 1.0
        })
        .unwrap_or(false)
}

fn experiment_evidence(index: &BTreeMap<&'static str, &ExperimentRun>, id: &str) -> String {
    match index.get(id) {
        Some(run) => format!(
            "{id}: train_last={:.3}, holdout={:.3}, memory_rows={}",
            run.summary.train_last_round_accuracy,
            run.summary.holdout_accuracy,
            run.summary.memory_rows_final
        ),
        None => format!("{id}: missing"),
    }
}

fn strict_core_reload_passes(records: &RepeatMapRecords) -> bool {
    summaries_for_group(records, "G1B_RM_STRICT_CORE_BRIDGE").all(|summary| {
        summary.alpha_holdout_accuracy == 1.0 && summary.package_reload_accuracy == 1.0
    })
}

fn loop_learn_passes(records: &RepeatMapRecords) -> bool {
    ["G1A_RM_AP_STYLE", "G1B_RM_STRICT_CORE_BRIDGE"]
        .into_iter()
        .flat_map(|group_id| summaries_for_group(records, group_id))
        .all(|summary| {
            summary.alpha_holdout_accuracy == 1.0 && summary.beta_holdout_accuracy == 1.0
        })
}

fn strict_core_evidence(records: &RepeatMapRecords) -> Vec<String> {
    summaries_for_group(records, "G1B_RM_STRICT_CORE_BRIDGE")
        .map(|summary| {
            format!(
                "seed {} strict_core alpha_holdout={:.3}, reload={:.3}",
                summary.seed, summary.alpha_holdout_accuracy, summary.package_reload_accuracy
            )
        })
        .collect()
}

fn loop_learn_evidence(records: &RepeatMapRecords) -> Vec<String> {
    ["G1A_RM_AP_STYLE", "G1B_RM_STRICT_CORE_BRIDGE"]
        .into_iter()
        .flat_map(|group_id| summaries_for_group(records, group_id))
        .map(|summary| {
            format!(
                "{} seed {} alpha_holdout={:.3}, beta_holdout={:.3}",
                summary.group_id,
                summary.seed,
                summary.alpha_holdout_accuracy,
                summary.beta_holdout_accuracy
            )
        })
        .collect()
}

fn summaries_for_group<'a>(
    records: &'a RepeatMapRecords,
    group_id: &'static str,
) -> impl Iterator<Item = &'a SeedSummary> {
    records
        .summary
        .seed_summaries
        .iter()
        .filter(move |summary| summary.group_id == group_id)
}

fn experiment_teacher_off_traces(records: &ExperimentRecords) -> impl Iterator<Item = &AuditTrace> {
    records
        .experiments
        .iter()
        .flat_map(|run| run.phases.iter())
        .filter(|phase| teacher_off_phase(phase.phase))
        .flat_map(|phase| phase.events.iter())
        .map(|event| &event.trace)
}

fn repeat_map_teacher_off_traces(records: &RepeatMapRecords) -> impl Iterator<Item = &AuditTrace> {
    records
        .seed_runs
        .iter()
        .flat_map(|seed| seed.groups.iter())
        .flat_map(|group| group.phases.iter())
        .filter(|(phase, _)| teacher_off_phase(phase))
        .flat_map(|(_, events)| events.iter())
        .map(|event| &event.trace.audit)
}

fn teacher_off_phase(phase: &str) -> bool {
    matches!(
        phase,
        "pretest" | "holdout" | "wake_probe" | "package_reload"
    )
}

fn render_key_suite_report(
    results: &KeySuiteResults,
    taint_audit: &KeySuiteTaintAudit,
    snapshots: &CaseSnapshotBundle,
    reproduction: &ReproductionRecord,
) -> String {
    let mut report = format!(
        "# Canonical-KeySuite Local Report\n\nstatus: {}\nsuites: {}\npassed: {}\nroute: {}\nevidence_level: {}\ntaint_audit: {}\ncase_snapshots: {}\nrepository_status: {}\nvalidation_command: {}\n\n",
        results.status,
        results.suite_count,
        results.passed_count,
        results.route,
        results.evidence_level,
        taint_audit.status,
        snapshots.snapshots.len(),
        reproduction.repository_status.status,
        reproduction.validation_command
    );

    report.push_str("## Taint Audit Summary\n\n");
    report.push_str(&format!(
        "- visible_payload_has_hidden_truth: {}\n- package_has_hidden_truth: {}\n- solver_visible_to_learner: {}\n- teacher_off_feedback_visible: {}\n- teacher_off_memory_write: {}\n- examiner_private_scoring_only: {}\n\n",
        taint_audit.summary.visible_payload_has_hidden_truth,
        taint_audit.summary.package_has_hidden_truth,
        taint_audit.summary.solver_visible_to_learner,
        taint_audit.summary.teacher_off_feedback_visible,
        taint_audit.summary.teacher_off_memory_write,
        taint_audit.summary.examiner_private_scoring_only,
    ));

    for suite in &results.suites {
        report.push_str(&format!(
            "## {} {} {}\n\nclaim: {}\n\n",
            suite.id, suite.status, suite.title, suite.claim_id
        ));
        for evidence in &suite.evidence {
            report.push_str(&format!("- {evidence}\n"));
        }
        report.push('\n');
    }

    report
}

struct ArtifactFile {
    name: &'static str,
    bytes: Vec<u8>,
}

impl ArtifactFile {
    fn json<T: Serialize>(
        name: &'static str,
        value: &T,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            name,
            bytes: serde_json::to_vec_pretty(value)?,
        })
    }

    fn text(name: &'static str, value: String) -> Self {
        Self {
            name,
            bytes: value.into_bytes(),
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
