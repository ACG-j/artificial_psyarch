use artificial_psyarch::learning::{
    LessonRunner, LlmBridge, PlannedLesson, read_learning_request, write_lesson_bundle,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = LearnArgs::parse(std::env::args().skip(1).collect())?;
    let request = read_learning_request(&args.input)?;
    let response = PlannedLesson.plan_lesson(request);
    let report = LessonRunner::new(args.domain).run(&response.lesson);
    let bundle = LearnBundle { response, report };
    write_lesson_bundle(&args.output, &bundle)?;
    println!("wrote {}", args.output);
    Ok(())
}

#[derive(Debug)]
struct LearnArgs {
    input: String,
    output: String,
    domain: String,
}

impl LearnArgs {
    fn parse(args: Vec<String>) -> Result<Self, LearnArgError> {
        parse_flags(args)?.finish()
    }
}

fn parse_flags(args: Vec<String>) -> Result<LearnArgBuilder, LearnArgError> {
    let mut builder = LearnArgBuilder::default();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        apply_flag(&mut builder, &args[index], value)?;
        index += 2;
    }
    Ok(builder)
}

#[derive(Debug, Default)]
struct LearnArgBuilder {
    input: Option<String>,
    output: Option<String>,
    domain: Option<String>,
}

impl LearnArgBuilder {
    fn finish(self) -> Result<LearnArgs, LearnArgError> {
        Ok(LearnArgs {
            input: self.input.ok_or(LearnArgError::Missing("--input"))?,
            output: self
                .output
                .unwrap_or_else(|| "target/ap-learning-bundle.json".to_owned()),
            domain: self.domain.unwrap_or_else(|| "interactive".to_owned()),
        })
    }
}

fn apply_flag(
    builder: &mut LearnArgBuilder,
    key: &str,
    value: Option<String>,
) -> Result<(), LearnArgError> {
    let setter = cli_flag(key)?;
    setter(builder, value)
}

type FlagSetter = fn(&mut LearnArgBuilder, Option<String>) -> Result<(), LearnArgError>;

fn cli_flag(key: &str) -> Result<FlagSetter, LearnArgError> {
    help_flag(key)?;
    known_cli_flag(key).ok_or_else(|| LearnArgError::Unknown(key.to_owned()))
}

fn help_flag(key: &str) -> Result<(), LearnArgError> {
    if key == "--help" || key == "-h" {
        Err(LearnArgError::Help)
    } else {
        Ok(())
    }
}

fn known_cli_flag(key: &str) -> Option<FlagSetter> {
    CLI_FLAGS
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, setter)| *setter)
}

fn set_input(builder: &mut LearnArgBuilder, value: Option<String>) -> Result<(), LearnArgError> {
    builder.input = Some(required_value(value, "--input")?);
    Ok(())
}

fn set_output(builder: &mut LearnArgBuilder, value: Option<String>) -> Result<(), LearnArgError> {
    builder.output = Some(required_value(value, "--output")?);
    Ok(())
}

fn set_domain(builder: &mut LearnArgBuilder, value: Option<String>) -> Result<(), LearnArgError> {
    builder.domain = Some(required_value(value, "--domain")?);
    Ok(())
}

const CLI_FLAGS: [(&str, FlagSetter); 3] = [
    ("--input", set_input),
    ("--output", set_output),
    ("--domain", set_domain),
];

fn required_value(value: Option<String>, key: &'static str) -> Result<String, LearnArgError> {
    value.ok_or(LearnArgError::MissingValue(key))
}

#[derive(Debug)]
enum LearnArgError {
    Help,
    Missing(&'static str),
    MissingValue(&'static str),
    Unknown(String),
}

impl std::fmt::Display for LearnArgError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Help => write!(formatter, "{}", usage()),
            Self::Missing(flag) => write!(formatter, "missing {flag}\n{}", usage()),
            Self::MissingValue(flag) => write!(formatter, "missing value for {flag}\n{}", usage()),
            Self::Unknown(flag) => write!(formatter, "unknown flag {flag}\n{}", usage()),
        }
    }
}

impl std::error::Error for LearnArgError {}

fn usage() -> &'static str {
    "usage: ap_learn --input request.json [--output bundle.json] [--domain name]"
}

#[derive(serde::Serialize)]
struct LearnBundle {
    response: artificial_psyarch::learning::AgentLearningResponse,
    report: artificial_psyarch::learning::LessonRunReport,
}
