use std::fmt::{Display, Formatter};
use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;

use crate::learning::protocol::AgentLearningRequest;

#[derive(Debug)]
pub enum LearningIoError {
    Io(io::Error),
    Json(serde_json::Error),
}

impl Display for LearningIoError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "io error: {error}"),
            Self::Json(error) => write!(formatter, "json error: {error}"),
        }
    }
}

impl std::error::Error for LearningIoError {}

impl From<io::Error> for LearningIoError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for LearningIoError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

pub fn read_learning_request(
    path: impl AsRef<Path>,
) -> Result<AgentLearningRequest, LearningIoError> {
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

pub fn write_lesson_bundle<T>(path: impl AsRef<Path>, bundle: &T) -> Result<(), LearningIoError>
where
    T: Serialize,
{
    if let Some(parent) = path.as_ref().parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(bundle)?;
    fs::write(path, text)?;
    Ok(())
}
