use artificial_psyarch::learning::{
    LearnableAgent, LessonRunner, LlmBridge, PlannedLesson, read_learning_request,
    read_learning_request_text, read_skill_package, read_stdin, write_lesson_bundle,
    write_skill_package, write_stdout,
};
use artificial_psyarch::workspace::{WorkspacePaths, path_string};

const STDIO_PATH: &str = "-";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if print_help_if_requested() {
        println!("{}", usage());
        return Ok(());
    }
    let output = run_cli()?;
    if output != STDIO_PATH {
        println!("wrote {output}");
    }
    Ok(())
}

fn print_help_if_requested() -> bool {
    std::env::args().skip(1).any(|arg| is_help_arg(&arg))
}

fn is_help_arg(arg: &str) -> bool {
    arg == "--help" || arg == "-h"
}

fn run_cli() -> Result<String, Box<dyn std::error::Error>> {
    let args = LearnArgs::parse(std::env::args().skip(1).collect())?;
    run_with_args(args)
}

fn run_with_args(args: LearnArgs) -> Result<String, Box<dyn std::error::Error>> {
    let mut agent = args.load_agent()?;
    let request = args.read_request()?;
    let bundle = args.run_request(&mut agent, request);
    args.write_outputs(&agent, &bundle)?;
    Ok(args.output)
}

#[derive(Debug)]
struct LearnArgs {
    input: String,
    output: String,
    domain: String,
    agent_in: Option<String>,
    agent_out: Option<String>,
    mode: LearnMode,
}

impl LearnArgs {
    fn parse(args: Vec<String>) -> Result<Self, LearnArgError> {
        parse_flags(args)?.finish()
    }

    fn load_agent(&self) -> Result<LearnableAgent, artificial_psyarch::learning::LearningIoError> {
        match &self.agent_in {
            Some(path) => Ok(LearnableAgent::from_skill_package(read_skill_package(
                path,
            )?)),
            None => Ok(LearnableAgent::new(self.domain.clone())),
        }
    }

    fn read_request(
        &self,
    ) -> Result<
        artificial_psyarch::learning::AgentLearningRequest,
        artificial_psyarch::learning::LearningIoError,
    > {
        if self.input == STDIO_PATH {
            read_learning_request_text(&read_stdin()?)
        } else {
            read_learning_request(&self.input)
        }
    }

    fn run_lesson(
        &self,
        agent: &mut LearnableAgent,
        lesson: &artificial_psyarch::learning::Lesson,
    ) -> artificial_psyarch::learning::LessonRunReport {
        self.mode.run(agent, lesson, &self.domain)
    }

    fn run_request(
        &self,
        agent: &mut LearnableAgent,
        request: artificial_psyarch::learning::AgentLearningRequest,
    ) -> LearnBundle {
        let response = PlannedLesson.plan_lesson(request);
        let report = self.run_lesson(agent, &response.lesson);
        LearnBundle { response, report }
    }

    fn write_outputs(
        &self,
        agent: &LearnableAgent,
        bundle: &LearnBundle,
    ) -> Result<(), artificial_psyarch::learning::LearningIoError> {
        self.save_agent(agent, &bundle.response.lesson.lesson_id)?;
        if self.output == STDIO_PATH {
            write_stdout(bundle)
        } else {
            write_lesson_bundle(&self.output, bundle)
        }
    }

    fn save_agent(
        &self,
        agent: &LearnableAgent,
        lesson_id: &str,
    ) -> Result<(), artificial_psyarch::learning::LearningIoError> {
        match &self.agent_out {
            Some(path) => {
                write_skill_package(path, &agent.export_skill_package("ap-learn", lesson_id))
            }
            None => Ok(()),
        }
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
    agent_in: Option<String>,
    agent_out: Option<String>,
    mode: Option<LearnMode>,
}

impl LearnArgBuilder {
    fn finish(self) -> Result<LearnArgs, LearnArgError> {
        let domain = self.domain.unwrap_or_else(|| "interactive".to_owned());
        let paths = WorkspacePaths::from_env();
        Ok(LearnArgs {
            input: self.input.ok_or(LearnArgError::Missing("--input"))?,
            output: self
                .output
                .unwrap_or_else(|| path_string(&paths.export_bundle("ap-learning-bundle.json"))),
            domain: domain.clone(),
            agent_in: self.agent_in,
            agent_out: self.agent_out.or_else(|| {
                (self.mode.unwrap_or_default() == LearnMode::Learn)
                    .then(|| path_string(&paths.external_skill(&format!("{domain}-current.apbin"))))
            }),
            mode: self.mode.unwrap_or_default(),
        })
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum LearnMode {
    #[default]
    Learn,
    Probe,
}

impl LearnMode {
    fn parse(value: String) -> Result<Self, LearnArgError> {
        match value.as_str() {
            "learn" => Ok(Self::Learn),
            "probe" => Ok(Self::Probe),
            _ => Err(LearnArgError::InvalidValue("--mode", value)),
        }
    }

    fn run(
        self,
        agent: &mut LearnableAgent,
        lesson: &artificial_psyarch::learning::Lesson,
        domain: &str,
    ) -> artificial_psyarch::learning::LessonRunReport {
        match self {
            Self::Learn => LessonRunner::new(domain).run_with_agent(agent, lesson),
            Self::Probe => LessonRunner::new(domain).run_probe_with_agent(agent, lesson),
        }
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

fn set_agent_in(builder: &mut LearnArgBuilder, value: Option<String>) -> Result<(), LearnArgError> {
    builder.agent_in = Some(required_value(value, "--agent-in")?);
    Ok(())
}

fn set_agent_out(
    builder: &mut LearnArgBuilder,
    value: Option<String>,
) -> Result<(), LearnArgError> {
    builder.agent_out = Some(required_value(value, "--agent-out")?);
    Ok(())
}

fn set_mode(builder: &mut LearnArgBuilder, value: Option<String>) -> Result<(), LearnArgError> {
    builder.mode = Some(LearnMode::parse(required_value(value, "--mode")?)?);
    Ok(())
}

const CLI_FLAGS: [(&str, FlagSetter); 6] = [
    ("--input", set_input),
    ("--output", set_output),
    ("--domain", set_domain),
    ("--agent-in", set_agent_in),
    ("--agent-out", set_agent_out),
    ("--mode", set_mode),
];

fn required_value(value: Option<String>, key: &'static str) -> Result<String, LearnArgError> {
    value.ok_or(LearnArgError::MissingValue(key))
}

#[derive(Debug)]
enum LearnArgError {
    Help,
    Missing(&'static str),
    MissingValue(&'static str),
    InvalidValue(&'static str, String),
    Unknown(String),
}

impl std::fmt::Display for LearnArgError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.message())
    }
}

impl std::error::Error for LearnArgError {}

fn usage() -> &'static str {
    "usage: ap_learn --input request.json|- [--output bundle.json|-] [--domain name] [--agent-in skill.json|skill.apbin] [--agent-out skill.json|skill.apbin] [--mode learn|probe]"
}

impl LearnArgError {
    fn message(&self) -> String {
        match self.detail() {
            Some(detail) => error_with_usage(detail),
            None => usage().to_owned(),
        }
    }

    fn detail(&self) -> Option<String> {
        ERROR_DETAILS.iter().find_map(|formatter| formatter(self))
    }
}

fn error_with_usage(message: String) -> String {
    format!("{message}\n{}", usage())
}

type ErrorFormatter = fn(&LearnArgError) -> Option<String>;

const ERROR_DETAILS: [ErrorFormatter; 4] = [
    missing_error,
    missing_value_error,
    invalid_value_error,
    unknown_error,
];

fn missing_error(error: &LearnArgError) -> Option<String> {
    match error {
        LearnArgError::Missing(flag) => Some(format!("missing {flag}")),
        _ => None,
    }
}

fn missing_value_error(error: &LearnArgError) -> Option<String> {
    match error {
        LearnArgError::MissingValue(flag) => Some(format!("missing value for {flag}")),
        _ => None,
    }
}

fn invalid_value_error(error: &LearnArgError) -> Option<String> {
    match error {
        LearnArgError::InvalidValue(flag, value) => {
            Some(format!("invalid value {value} for {flag}"))
        }
        _ => None,
    }
}

fn unknown_error(error: &LearnArgError) -> Option<String> {
    match error {
        LearnArgError::Unknown(flag) => Some(format!("unknown flag {flag}")),
        _ => None,
    }
}

#[derive(serde::Serialize)]
struct LearnBundle {
    response: artificial_psyarch::learning::AgentLearningResponse,
    report: artificial_psyarch::learning::LessonRunReport,
}
