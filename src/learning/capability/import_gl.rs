use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::learning::capability::lesson::{CapabilityLesson, CapabilityProbeSet, ProbeLesson};
use crate::learning::model::{LessonTask, MaterialStimulus};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlPackageImport {
    pub metadata: GlPackageMetadata,
    pub audit: GlPackageAudit,
    pub capability: CapabilityLesson,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlPackageMetadata {
    pub artifact_id: String,
    pub package_schema: String,
    pub sha256: String,
    pub entry_count: usize,
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlPackageAudit {
    pub passed: bool,
    pub no_leakage: bool,
    pub student_side_llm: bool,
    pub answer_table_lookup: bool,
    pub regex_answer_route: bool,
    pub full_sentence_macro: bool,
    pub hidden_solver: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlImportError {
    Io(String),
    Json(String),
    MissingPackageObject,
    MissingEntries,
    LeakageRisk(Vec<String>),
}

impl std::fmt::Display for GlImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Self::Io(message) = self {
            return write!(f, "failed to read GL package: {message}");
        }
        if let Self::Json(message) = self {
            return write!(f, "failed to parse GL package JSON: {message}");
        }
        if let Self::LeakageRisk(notes) = self {
            return write!(
                f,
                "GL package failed no-leakage audit: {}",
                notes.join("; ")
            );
        }
        write!(f, "{self:?}")
    }
}

impl std::error::Error for GlImportError {}

pub fn import_gl_package_path(path: impl AsRef<Path>) -> Result<GlPackageImport, GlImportError> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|error| GlImportError::Io(error.to_string()))?;
    let text = String::from_utf8_lossy(&bytes);
    let mut imported = import_gl_package_text(&text)?;
    imported.metadata.sha256 = sha256_hex(&bytes);
    imported.metadata.source_path = Some(path.display().to_string());
    Ok(imported)
}

pub fn import_gl_package_text(text: &str) -> Result<GlPackageImport, GlImportError> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| GlImportError::Json(error.to_string()))?;
    import_gl_package_value(&value, sha256_hex(text.as_bytes()))
}

pub fn import_gl_package_value(
    value: &Value,
    sha256: String,
) -> Result<GlPackageImport, GlImportError> {
    let root = value
        .as_object()
        .ok_or(GlImportError::MissingPackageObject)?;
    let entries = package_entries(value);
    if entries.is_empty() {
        return Err(GlImportError::MissingEntries);
    }

    let audit = audit_package(value);
    if !audit.passed {
        return Err(GlImportError::LeakageRisk(audit.notes));
    }

    let metadata = metadata(root, entries.len(), sha256);
    let capability = capability_from_entries(&metadata, &entries);
    Ok(GlPackageImport {
        metadata,
        audit,
        capability,
    })
}

fn metadata(
    root: &serde_json::Map<String, Value>,
    entry_count: usize,
    sha256: String,
) -> GlPackageMetadata {
    GlPackageMetadata {
        artifact_id: string_field(root, "artifact_id")
            .unwrap_or_else(|| "gl.package.unknown".to_owned()),
        package_schema: string_field(root, "package_schema")
            .unwrap_or_else(|| "gl_package/unknown".to_owned()),
        sha256,
        entry_count,
        source_path: None,
    }
}

fn capability_from_entries(metadata: &GlPackageMetadata, entries: &[GlEntry]) -> CapabilityLesson {
    let domain = domain_from_artifact(&metadata.artifact_id);
    let train_tasks = entries.iter().map(GlEntry::train_task).collect::<Vec<_>>();
    let holdout_tasks = entries.iter().map(GlEntry::probe_task).collect::<Vec<_>>();
    let no_feature_tasks = entries
        .iter()
        .map(GlEntry::no_feature_task)
        .collect::<Vec<_>>();
    let shuffled_tasks = entries
        .iter()
        .map(GlEntry::shuffled_task)
        .collect::<Vec<_>>();
    let probes = CapabilityProbeSet::default()
        .teacher_off(ProbeLesson::pass_all(
            format!("{}::teacher_off", metadata.artifact_id),
            domain.clone(),
            train_tasks.clone(),
        ))
        .holdout(ProbeLesson::pass_all(
            format!("{}::holdout", metadata.artifact_id),
            domain.clone(),
            holdout_tasks,
        ))
        .no_feature(ProbeLesson::fail_at_most(
            format!("{}::no_feature", metadata.artifact_id),
            domain.clone(),
            no_feature_tasks,
            0.0,
        ))
        .shuffled_expected(ProbeLesson::fail_at_most(
            format!("{}::shuffled_expected", metadata.artifact_id),
            domain.clone(),
            shuffled_tasks,
            0.0,
        ));
    CapabilityLesson::from_tasks(
        format!("skill.gl.{}", metadata.artifact_id),
        domain,
        format!("{}::train", metadata.artifact_id),
        train_tasks,
        probes,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GlEntry {
    id: String,
    title: String,
    features: Vec<String>,
    action: String,
}

impl GlEntry {
    fn train_task(&self) -> LessonTask {
        self.task("train", &self.features, &self.action)
    }

    fn probe_task(&self) -> LessonTask {
        self.task("probe", &self.features, &self.action)
    }

    fn no_feature_task(&self) -> LessonTask {
        self.task(
            "no_feature",
            &[format!("gl_entry::{}", self.id)],
            &self.action,
        )
    }

    fn shuffled_task(&self) -> LessonTask {
        self.task("shuffled", &self.features, "GLShuffledExpected")
    }

    fn task(&self, suffix: &str, features: &[String], action: &str) -> LessonTask {
        LessonTask::new(
            format!("{}::{suffix}", self.id),
            MaterialStimulus::Text(features.join("|")),
        )
        .with_expected_action(action)
        .with_rubric(format!("GL package evidence import: {}", self.title))
    }
}

fn package_entries(value: &Value) -> Vec<GlEntry> {
    stage_entries(value)
        .into_iter()
        .chain(domain_entries(value))
        .filter(|entry| !entry.features.is_empty())
        .collect()
}

fn stage_entries(value: &Value) -> Vec<GlEntry> {
    value
        .get("stage_results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, row)| entry_from_value(row, "stage", index))
        .collect()
}

fn domain_entries(value: &Value) -> Vec<GlEntry> {
    value
        .get("domain_results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, row)| entry_from_value(row, "domain", index))
        .collect()
}

fn entry_from_value(value: &Value, prefix: &str, index: usize) -> GlEntry {
    let id = entry_id(value, prefix, index);
    let action = top_action(value).unwrap_or_else(|| format!("GLImportedAction::{prefix}_{index}"));
    GlEntry {
        id,
        title: entry_title(value, prefix, index),
        features: entry_features(value),
        action,
    }
}

fn entry_id(value: &Value, prefix: &str, index: usize) -> String {
    value
        .get("domain_id")
        .or_else(|| value.get("stage"))
        .map(value_token)
        .filter(|token| !token.is_empty())
        .unwrap_or_else(|| format!("{prefix}_{index}"))
}

fn entry_title(value: &Value, prefix: &str, index: usize) -> String {
    value
        .get("name_cn")
        .or_else(|| value.get("name"))
        .or_else(|| value.get("claim"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{prefix} {index}"))
}

fn entry_features(value: &Value) -> Vec<String> {
    let mut features = Vec::new();
    collect_named_features(value, &mut features);
    features.sort();
    features.dedup();
    features
}

fn collect_named_features(value: &Value, features: &mut Vec<String>) {
    match value {
        Value::Object(map) => collect_object_features(map, features),
        Value::Array(rows) => collect_array_features(rows, features),
        _ => {}
    }
}

fn collect_object_features(map: &serde_json::Map<String, Value>, features: &mut Vec<String>) {
    for (key, child) in map {
        collect_key_value_feature(key, child, features);
        collect_named_features(child, features);
    }
}

fn collect_array_features(rows: &[Value], features: &mut Vec<String>) {
    for row in rows {
        collect_named_features(row, features);
    }
}

fn collect_key_value_feature(key: &str, value: &Value, features: &mut Vec<String>) {
    if feature_key(key) {
        append_feature_values(key, value, features);
    } else if scalar_feature_key(key) {
        append_scalar_feature(key, value, features);
    }
}

fn append_feature_values(key: &str, value: &Value, features: &mut Vec<String>) {
    for token in value_tokens(value) {
        features.push(format!("gl::{key}::{token}"));
    }
}

fn append_scalar_feature(key: &str, value: &Value, features: &mut Vec<String>) {
    let token = value_token(value);
    if !token.is_empty() {
        features.push(format!("gl::{key}::{token}"));
    }
}

fn top_action(value: &Value) -> Option<String> {
    reply_family_action(value)
        .or_else(|| string_path(value, &["teacher_off", "top_family"]).map(action_token))
        .or_else(|| string_path(value, &["top_family"]).map(action_token))
}

fn reply_family_action(value: &Value) -> Option<String> {
    value
        .get("teacher_off")
        .and_then(|teacher_off| first_reply_family(teacher_off))
        .or_else(|| first_reply_family(value))
        .map(action_token)
}

fn first_reply_family(value: &Value) -> Option<&str> {
    value
        .get("rows")
        .and_then(Value::as_array)?
        .iter()
        .find_map(|row| {
            row.get("reply_families")
                .and_then(Value::as_array)?
                .first()
                .and_then(Value::as_str)
        })
}

fn feature_key(key: &str) -> bool {
    key.ends_with("_labels")
        || matches!(
            key,
            "event_types" | "predicted_labels" | "reply_families" | "matched_labels"
        )
}

fn scalar_feature_key(key: &str) -> bool {
    matches!(
        key,
        "domain_id" | "stage" | "verdict" | "top_family" | "cold_retest"
    )
}

fn audit_package(value: &Value) -> GlPackageAudit {
    let student_side_llm = bool_anywhere(value, "student_side_llm");
    let answer_table_lookup = bool_anywhere(value, "answer_table_lookup");
    let regex_answer_route = bool_anywhere(value, "regex_answer_route");
    let full_sentence_macro = bool_anywhere(value, "full_sentence_macro");
    let hidden_solver = bool_anywhere(value, "hidden_solver");
    let no_leakage = !(student_side_llm
        || answer_table_lookup
        || regex_answer_route
        || full_sentence_macro
        || hidden_solver);
    let notes = audit_notes(
        student_side_llm,
        answer_table_lookup,
        regex_answer_route,
        full_sentence_macro,
        hidden_solver,
    );
    GlPackageAudit {
        passed: no_leakage,
        no_leakage,
        student_side_llm,
        answer_table_lookup,
        regex_answer_route,
        full_sentence_macro,
        hidden_solver,
        notes,
    }
}

fn audit_notes(
    student_side_llm: bool,
    answer_table_lookup: bool,
    regex_answer_route: bool,
    full_sentence_macro: bool,
    hidden_solver: bool,
) -> Vec<String> {
    [
        (student_side_llm, "student_side_llm"),
        (answer_table_lookup, "answer_table_lookup"),
        (regex_answer_route, "regex_answer_route"),
        (full_sentence_macro, "full_sentence_macro"),
        (hidden_solver, "hidden_solver"),
    ]
    .into_iter()
    .filter_map(|(flag, note)| flag.then_some(note.to_owned()))
    .collect()
}

fn bool_anywhere(value: &Value, key: &str) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(candidate, child)| {
            (candidate == key && child == &Value::Bool(true)) || bool_anywhere(child, key)
        }),
        Value::Array(rows) => rows.iter().any(|row| bool_anywhere(row, key)),
        _ => false,
    }
}

fn value_tokens(value: &Value) -> Vec<String> {
    match value {
        Value::Array(rows) => rows
            .iter()
            .map(value_token)
            .filter(|token| !token.is_empty())
            .collect(),
        Value::String(text) => vec![text.clone()],
        Value::Number(_) | Value::Bool(_) => vec![value_token(value)],
        _ => Vec::new(),
    }
}

fn value_token(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        _ => String::new(),
    }
}

fn string_path<'a>(value: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter()
        .try_fold(value, |current, key| current.get(*key))
        .and_then(Value::as_str)
}

fn string_field(root: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    root.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn action_token(text: &str) -> String {
    text.replace("::", "_")
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .collect::<String>()
        .trim_matches('_')
        .to_owned()
}

fn domain_from_artifact(artifact_id: &str) -> String {
    artifact_id
        .split('_')
        .take(2)
        .collect::<Vec<_>>()
        .join("_")
        .trim_matches('_')
        .to_owned()
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
