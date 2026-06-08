use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

use super::curriculum::{LanguageGroundingStimulus, LanguageGroundingWorld};
use super::frame::LanguageFrame;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageGroundingRecord {
    pub text: String,
    #[serde(default)]
    pub context: String,
    pub expected_frame: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default = "default_split")]
    pub split: LanguageGroundingSplit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageGroundingSplit {
    Train,
    Holdout,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageGroundingDataset {
    #[serde(default)]
    pub train: Vec<LanguageGroundingRecord>,
    #[serde(default)]
    pub holdout: Vec<LanguageGroundingRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageImportError {
    Json(String),
    UnknownFrame(String),
    EmptyDataset,
}

impl Display for LanguageImportError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "json error: {error}"),
            Self::UnknownFrame(frame) => write!(formatter, "unknown language frame: {frame}"),
            Self::EmptyDataset => write!(formatter, "language dataset has no train items"),
        }
    }
}

impl std::error::Error for LanguageImportError {}

pub fn language_world_from_json_text(
    text: &str,
) -> Result<LanguageGroundingWorld, LanguageImportError> {
    if looks_like_jsonl(text) {
        world_from_records(parse_jsonl_records(text)?)
    } else {
        parse_json_dataset(text)
    }
}

pub fn language_frame_from_label(label: &str) -> Option<LanguageFrame> {
    LanguageFrame::all()
        .into_iter()
        .find(|frame| frame.label() == label)
}

fn parse_json_dataset(text: &str) -> Result<LanguageGroundingWorld, LanguageImportError> {
    serde_json::from_str::<LanguageGroundingDataset>(text)
        .map(dataset_records)
        .or_else(|_| serde_json::from_str::<Vec<LanguageGroundingRecord>>(text))
        .map_err(|error| LanguageImportError::Json(error.to_string()))
        .and_then(world_from_records)
}

fn parse_jsonl_records(text: &str) -> Result<Vec<LanguageGroundingRecord>, LanguageImportError> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|error| LanguageImportError::Json(error.to_string()))
        })
        .collect()
}

fn world_from_records(
    records: Vec<LanguageGroundingRecord>,
) -> Result<LanguageGroundingWorld, LanguageImportError> {
    let train = records
        .iter()
        .filter(|record| record.split == LanguageGroundingSplit::Train)
        .enumerate()
        .map(|(index, record)| stimulus_from_record(record, "T", index))
        .collect::<Result<Vec<_>, _>>()?;
    let holdout = records
        .iter()
        .filter(|record| record.split == LanguageGroundingSplit::Holdout)
        .enumerate()
        .map(|(index, record)| stimulus_from_record(record, "H", index))
        .collect::<Result<Vec<_>, _>>()?;
    (!train.is_empty())
        .then(|| LanguageGroundingWorld::new(train, holdout))
        .ok_or(LanguageImportError::EmptyDataset)
}

fn dataset_records(dataset: LanguageGroundingDataset) -> Vec<LanguageGroundingRecord> {
    dataset
        .train
        .into_iter()
        .map(|record| record.with_split(LanguageGroundingSplit::Train))
        .chain(
            dataset
                .holdout
                .into_iter()
                .map(|record| record.with_split(LanguageGroundingSplit::Holdout)),
        )
        .collect()
}

fn stimulus_from_record(
    record: &LanguageGroundingRecord,
    prefix: &str,
    index: usize,
) -> Result<LanguageGroundingStimulus, LanguageImportError> {
    let frame = language_frame_from_label(&record.expected_frame)
        .ok_or_else(|| LanguageImportError::UnknownFrame(record.expected_frame.clone()))?;
    Ok(LanguageGroundingStimulus::new(
        record
            .id
            .clone()
            .unwrap_or_else(|| format!("{prefix}{index:03}")),
        record.text.clone(),
        record.context.clone(),
        frame,
    ))
}

fn looks_like_jsonl(text: &str) -> bool {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    lines.len() > 1
        && lines
            .iter()
            .all(|line| line.starts_with('{') && line.ends_with('}'))
}

fn default_split() -> LanguageGroundingSplit {
    LanguageGroundingSplit::Train
}

impl LanguageGroundingRecord {
    fn with_split(mut self, split: LanguageGroundingSplit) -> Self {
        self.split = split;
        self
    }
}
