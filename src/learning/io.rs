use std::fmt::{Display, Formatter};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

use serde::{Serialize, de::DeserializeOwned};

use crate::learning::agent::LearnedSkillPackage;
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
    read_json(path)
}

pub fn read_learning_request_text(text: &str) -> Result<AgentLearningRequest, LearningIoError> {
    Ok(serde_json::from_str(text)?)
}

pub fn write_lesson_bundle<T>(path: impl AsRef<Path>, bundle: &T) -> Result<(), LearningIoError>
where
    T: Serialize,
{
    write_json(path, bundle)
}

pub fn read_skill_package(path: impl AsRef<Path>) -> Result<LearnedSkillPackage, LearningIoError> {
    read_json(path)
}

pub fn write_skill_package(
    path: impl AsRef<Path>,
    package: &LearnedSkillPackage,
) -> Result<(), LearningIoError> {
    write_json(path, package)
}

pub fn read_stdin() -> Result<String, LearningIoError> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    Ok(text)
}

pub fn write_stdout<T>(value: &T) -> Result<(), LearningIoError>
where
    T: Serialize,
{
    let text = serde_json::to_string_pretty(value)?;
    println!("{text}");
    Ok(())
}

fn read_json<T>(path: impl AsRef<Path>) -> Result<T, LearningIoError>
where
    T: DeserializeOwned,
{
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn write_json<T>(path: impl AsRef<Path>, value: &T) -> Result<(), LearningIoError>
where
    T: Serialize,
{
    if let Some(parent) = path.as_ref().parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(value)?;
    fs::write(path, text)?;
    Ok(())
}
