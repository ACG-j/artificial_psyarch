use artificial_psyarch::learning::{
    default_relation_skill_path, probe_relation_scene_json, read_stdin, write_stdout,
};
use artificial_psyarch::workspace::path_string;

const STDIO: &str = "-";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if print_help_if_requested() {
        println!("{}", usage());
    } else {
        run_cli()?;
    }
    Ok(())
}

fn run_cli() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse(std::env::args().skip(1).collect())?;
    let scene = args.read_scene()?;
    let report = probe_relation_scene_json(&args.skill, &scene)?;
    args.write_report(&report)?;
    Ok(())
}

fn print_help_if_requested() -> bool {
    std::env::args()
        .skip(1)
        .any(|arg| arg == "--help" || arg == "-h")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Args {
    scene: SceneInput,
    skill: String,
    output: String,
}

impl Args {
    fn parse(args: Vec<String>) -> Result<Self, ArgError> {
        parse_flags(args)?.finish()
    }

    fn read_scene(&self) -> Result<String, artificial_psyarch::learning::LearningIoError> {
        self.scene.read()
    }

    fn write_report(
        &self,
        report: &artificial_psyarch::learning::RelationProbeReport,
    ) -> Result<(), artificial_psyarch::learning::LearningIoError> {
        if self.output == STDIO {
            write_stdout(report)
        } else {
            let text = serde_json::to_string_pretty(report)?;
            artificial_psyarch::workspace::ensure_parent(std::path::Path::new(&self.output))?;
            std::fs::write(&self.output, text)?;
            println!("wrote {}", self.output);
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SceneInput {
    Inline(String),
    Path(String),
}

impl SceneInput {
    fn read(&self) -> Result<String, artificial_psyarch::learning::LearningIoError> {
        match self {
            Self::Inline(text) => Ok(text.clone()),
            Self::Path(path) if path == STDIO => read_stdin(),
            Self::Path(path) => Ok(std::fs::read_to_string(path)?),
        }
    }
}

#[derive(Debug, Default)]
struct ArgsBuilder {
    scene: Option<SceneInput>,
    skill: Option<String>,
    output: Option<String>,
}

impl ArgsBuilder {
    fn finish(self) -> Result<Args, ArgError> {
        Ok(Args {
            scene: self.scene.ok_or(ArgError::MissingScene)?,
            skill: self
                .skill
                .unwrap_or_else(|| path_string(&default_relation_skill_path())),
            output: self.output.unwrap_or_else(|| STDIO.to_owned()),
        })
    }
}

fn parse_flags(args: Vec<String>) -> Result<ArgsBuilder, ArgError> {
    let mut builder = ArgsBuilder::default();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        apply_flag(&mut builder, &args[index], value)?;
        index += 2;
    }
    Ok(builder)
}

fn apply_flag(
    builder: &mut ArgsBuilder,
    flag: &str,
    value: Option<String>,
) -> Result<(), ArgError> {
    flag_setter(flag)?(builder, required_value(value, flag)?);
    Ok(())
}

type FlagSetter = fn(&mut ArgsBuilder, String);

fn flag_setter(flag: &str) -> Result<FlagSetter, ArgError> {
    FLAG_SETTERS
        .iter()
        .find(|(candidate, _)| *candidate == flag)
        .map(|(_, setter)| *setter)
        .ok_or_else(|| ArgError::UnknownFlag(flag.to_owned()))
}

const FLAG_SETTERS: [(&str, FlagSetter); 4] = [
    ("--scene", set_scene),
    ("--scene-file", set_scene_file),
    ("--skill", set_skill),
    ("--output", set_output),
];

fn set_scene(builder: &mut ArgsBuilder, value: String) {
    builder.scene = Some(SceneInput::Inline(value));
}

fn set_scene_file(builder: &mut ArgsBuilder, value: String) {
    builder.scene = Some(SceneInput::Path(value));
}

fn set_skill(builder: &mut ArgsBuilder, value: String) {
    builder.skill = Some(value);
}

fn set_output(builder: &mut ArgsBuilder, value: String) {
    builder.output = Some(value);
}

fn required_value(value: Option<String>, flag: &str) -> Result<String, ArgError> {
    value.ok_or_else(|| ArgError::MissingValue(flag.to_owned()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ArgError {
    MissingScene,
    MissingValue(String),
    UnknownFlag(String),
}

impl std::fmt::Display for ArgError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingScene => write!(formatter, "missing --scene or --scene-file"),
            Self::MissingValue(flag) => write!(formatter, "missing value for {flag}"),
            Self::UnknownFlag(flag) => write!(formatter, "unknown flag {flag}"),
        }
    }
}

impl std::error::Error for ArgError {}

fn usage() -> &'static str {
    "usage: relation_probe --scene '<json>'|--scene-file path|- [--skill skill.apbin] [--output report.json|-]"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_default_to_relation_skill_and_stdout() {
        let args = Args::parse(vec!["--scene".to_owned(), "{\"objects\":[]}".to_owned()]).unwrap();

        assert_eq!(args.output, "-");
        assert!(
            args.skill
                .ends_with("skill.relation.spatial_words.zh.v1.apbin")
        );
    }
}
