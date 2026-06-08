use std::fs;

use artificial_psyarch::ap::TeacherMode;
use artificial_psyarch::language_core::{
    LanguageGroundingLearner, language_world_from_json_text, run_language_grounding_phase,
    train_language_grounding,
};
use serde::Serialize;

const STDIO_PATH: &str = "-";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let raw_args = std::env::args().skip(1).collect::<Vec<_>>();
    if has_help(&raw_args) {
        println!("{}", usage());
        return Ok(());
    }
    run_cli(Args::parse(raw_args)?)
}

fn run_cli(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    let report = run_report(&args)?;
    write_report(&args.output, &report)?;
    Ok(())
}

fn write_report(
    output: &str,
    report: &LanguageGroundingReport,
) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string_pretty(report)?;
    if output == STDIO_PATH {
        println!("{json}");
    } else {
        fs::write(output, json)?;
        println!("wrote {output}");
    }
    Ok(())
}

fn has_help(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--help" || arg == "-h")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Args {
    input: String,
    output: String,
    repeats: usize,
}

impl Args {
    fn parse(args: Vec<String>) -> Result<Self, ArgError> {
        let mut builder = ArgsBuilder::default();
        let mut iter = args.into_iter();
        while let Some(flag) = iter.next() {
            builder.apply_flag(flag, iter.next())?;
        }
        builder.finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArgsBuilder {
    input: Option<String>,
    output: String,
    repeats: usize,
}

impl Default for ArgsBuilder {
    fn default() -> Self {
        Self {
            input: None,
            output: STDIO_PATH.to_owned(),
            repeats: 5,
        }
    }
}

impl ArgsBuilder {
    fn apply_flag(&mut self, flag: String, value: Option<String>) -> Result<(), ArgError> {
        let setter = flag_setter(&flag)?;
        setter(self, value, &flag)?;
        Ok(())
    }

    fn finish(self) -> Result<Args, ArgError> {
        Ok(Args {
            input: self.input.ok_or(ArgError::MissingInput)?,
            output: self.output,
            repeats: self.repeats,
        })
    }
}

type FlagSetter = fn(&mut ArgsBuilder, Option<String>, &str) -> Result<(), ArgError>;

fn flag_setter(flag: &str) -> Result<FlagSetter, ArgError> {
    FLAG_SETTERS
        .iter()
        .find(|(name, _)| *name == flag)
        .map(|(_, setter)| *setter)
        .ok_or_else(|| ArgError::UnknownFlag(flag.to_owned()))
}

const FLAG_SETTERS: [(&str, FlagSetter); 3] = [
    ("--input", set_input),
    ("--output", set_output),
    ("--repeats", set_repeats),
];

fn set_input(builder: &mut ArgsBuilder, value: Option<String>, flag: &str) -> Result<(), ArgError> {
    builder.input = Some(required_value(value, flag)?);
    Ok(())
}

fn set_output(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    builder.output = required_value(value, flag)?;
    Ok(())
}

fn set_repeats(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    builder.repeats = parse_repeats(value, flag)?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ArgError {
    MissingInput,
    MissingValue(String),
    InvalidRepeats(String),
    UnknownFlag(String),
}

impl std::fmt::Display for ArgError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingInput => write!(formatter, "missing --input"),
            Self::MissingValue(flag) => write!(formatter, "missing value for {flag}"),
            Self::InvalidRepeats(value) => write!(formatter, "invalid --repeats value: {value}"),
            Self::UnknownFlag(flag) => write!(formatter, "unknown flag: {flag}"),
        }
    }
}

impl std::error::Error for ArgError {}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct LanguageGroundingReport {
    train_items: usize,
    holdout_items: usize,
    memory_rows: usize,
    train_accuracy: f32,
    holdout_accuracy: f32,
    holdout_passed: bool,
}

fn run_report(args: &Args) -> Result<LanguageGroundingReport, Box<dyn std::error::Error>> {
    let text = read_input(&args.input)?;
    let world = language_world_from_json_text(&text)?;
    let mut learner = LanguageGroundingLearner::default();
    let train = train_language_grounding(&world, &mut learner, args.repeats);
    let holdout = run_language_grounding_phase(
        world.holdout_items(),
        &world,
        &mut learner,
        TeacherMode::TeacherOff,
    );
    Ok(LanguageGroundingReport {
        train_items: world.train_items().len(),
        holdout_items: world.holdout_items().len(),
        memory_rows: learner.memory_rows(),
        train_accuracy: train.last().map(|phase| phase.accuracy).unwrap_or_default(),
        holdout_accuracy: holdout.accuracy,
        holdout_passed: holdout.accuracy >= 1.0,
    })
}

fn read_input(path: &str) -> std::io::Result<String> {
    if path == STDIO_PATH {
        std::io::read_to_string(std::io::stdin())
    } else {
        fs::read_to_string(path)
    }
}

fn parse_repeats(value: Option<String>, flag: &str) -> Result<usize, ArgError> {
    let value = required_value(value, flag)?;
    value.parse().map_err(|_| ArgError::InvalidRepeats(value))
}

fn required_value(value: Option<String>, flag: &str) -> Result<String, ArgError> {
    value.ok_or_else(|| ArgError::MissingValue(flag.to_owned()))
}

fn usage() -> &'static str {
    "usage: language_grounding_report --input dataset.jsonl|- [--output report.json|-] [--repeats n]"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_parse_required_input_and_defaults() {
        let args = Args::parse(vec!["--input".to_owned(), "data.jsonl".to_owned()]).unwrap();

        assert_eq!(args.input, "data.jsonl");
        assert_eq!(args.output, STDIO_PATH);
        assert_eq!(args.repeats, 5);
    }
}
