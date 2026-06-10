use artificial_psyarch::learning::{
    DEFAULT_RELATION_BUNDLE, DEFAULT_RELATION_DOMAIN, DEFAULT_RELATION_HOLDOUT_SPEC,
    DEFAULT_RELATION_SKILL, DEFAULT_RELATION_SPEC, RelationWordTrainingConfig, read_scaffold_spec,
    run_relation_word_training, write_scaffold_bundle, write_stdout,
};
use artificial_psyarch::workspace::{WorkspacePaths, ensure_parent, path_string};

const STDIO_PATH: &str = "-";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if print_help_if_requested() {
        println!("{}", usage());
        return Ok(());
    }
    let args = Args::parse(std::env::args().skip(1).collect())?;
    run(args)
}

fn print_help_if_requested() -> bool {
    std::env::args()
        .skip(1)
        .any(|arg| arg == "--help" || arg == "-h")
}

fn run(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    let (report, bundle) = run_training(&args)?;
    write_scaffold_bundle(&args.bundle, &bundle)?;
    write_report(&args.report, &report)?;
    print_written_report(&args.report);
    Ok(())
}

fn run_training(
    args: &Args,
) -> Result<
    (
        artificial_psyarch::learning::RelationWordTrainingReport,
        artificial_psyarch::learning::ScaffoldSpecRunBundle,
    ),
    artificial_psyarch::learning::LearningIoError,
> {
    let spec = read_scaffold_spec(&args.spec)?;
    let holdout = args.read_holdout_spec()?;
    run_relation_word_training(spec, holdout, &args.training_config())
}

fn print_written_report(report: &str) {
    if report != STDIO_PATH {
        println!("wrote {report}");
    }
}

fn write_report(
    path: &str,
    report: &artificial_psyarch::learning::RelationWordTrainingReport,
) -> Result<(), artificial_psyarch::learning::LearningIoError> {
    if path == STDIO_PATH {
        write_stdout(report)
    } else {
        let path = std::path::Path::new(path);
        ensure_parent(path)?;
        std::fs::write(path, serde_json::to_string_pretty(report)?)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Args {
    spec: String,
    holdout_spec: Option<String>,
    bundle: String,
    skill: String,
    report: String,
    domain: String,
    fail_on_audit: bool,
    reload_probe: bool,
    control_probes: bool,
}

impl Args {
    fn parse(args: Vec<String>) -> Result<Self, ArgError> {
        let mut builder = ArgsBuilder::default();
        let mut index = 0;
        while index < args.len() {
            let consumed = apply_flag(&mut builder, &args, index)?;
            index += consumed;
        }
        Ok(builder.finish())
    }

    fn training_config(&self) -> RelationWordTrainingConfig {
        RelationWordTrainingConfig {
            spec_path: self.spec.clone().into(),
            holdout_spec_path: self.holdout_spec.clone().map(Into::into),
            bundle_path: self.bundle.clone().into(),
            skill_path: self.skill.clone().into(),
            domain: self.domain.clone(),
            fail_on_audit: self.fail_on_audit,
            reload_probe: self.reload_probe,
            control_probes: self.control_probes,
        }
    }

    fn read_holdout_spec(
        &self,
    ) -> Result<
        Option<artificial_psyarch::learning::SkillScaffoldSpec>,
        artificial_psyarch::learning::LearningIoError,
    > {
        self.holdout_spec
            .as_ref()
            .map(read_scaffold_spec)
            .transpose()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArgsBuilder {
    spec: String,
    holdout_spec: Option<String>,
    bundle: String,
    skill: String,
    report: String,
    domain: String,
    fail_on_audit: bool,
    reload_probe: bool,
    control_probes: bool,
}

impl Default for ArgsBuilder {
    fn default() -> Self {
        let paths = WorkspacePaths::from_env();
        let holdout = paths.agent_request(DEFAULT_RELATION_HOLDOUT_SPEC);
        Self {
            spec: path_string(&paths.agent_request(DEFAULT_RELATION_SPEC)),
            holdout_spec: Some(path_string(&holdout)),
            bundle: path_string(&paths.export_bundle(DEFAULT_RELATION_BUNDLE)),
            skill: path_string(&paths.external_skill(DEFAULT_RELATION_SKILL)),
            report: path_string(&paths.report("learning", "relation-word-report.json")),
            domain: DEFAULT_RELATION_DOMAIN.to_owned(),
            fail_on_audit: true,
            reload_probe: true,
            control_probes: true,
        }
    }
}

impl ArgsBuilder {
    fn finish(self) -> Args {
        Args {
            spec: self.spec,
            holdout_spec: self.holdout_spec,
            bundle: self.bundle,
            skill: self.skill,
            report: self.report,
            domain: self.domain,
            fail_on_audit: self.fail_on_audit,
            reload_probe: self.reload_probe,
            control_probes: self.control_probes,
        }
    }
}

type FlagSetter = fn(&mut ArgsBuilder, Option<String>, &str) -> Result<(), ArgError>;

fn apply_flag(builder: &mut ArgsBuilder, args: &[String], index: usize) -> Result<usize, ArgError> {
    let flag = &args[index];
    let setter = flag_setter(flag)?;
    let value = args.get(index + 1).filter(|value| !value.starts_with("--"));
    setter(builder, value.cloned(), flag)?;
    Ok(1 + usize::from(value.is_some()))
}

fn flag_setter(flag: &str) -> Result<FlagSetter, ArgError> {
    FLAG_SETTERS
        .iter()
        .find(|(name, _)| *name == flag)
        .map(|(_, setter)| *setter)
        .ok_or_else(|| ArgError::UnknownFlag(flag.to_owned()))
}

const FLAG_SETTERS: [(&str, FlagSetter); 10] = [
    ("--spec", set_spec),
    ("--holdout-spec", set_holdout_spec),
    ("--bundle", set_bundle),
    ("--skill", set_skill),
    ("--report", set_report),
    ("--domain", set_domain),
    ("--allow-audit-fail", set_allow_audit_fail),
    ("--no-reload-probe", set_no_reload_probe),
    ("--no-holdout-probe", set_no_holdout_probe),
    ("--no-control-probes", set_no_control_probes),
];

fn set_spec(builder: &mut ArgsBuilder, value: Option<String>, flag: &str) -> Result<(), ArgError> {
    builder.spec = required_value(value, flag)?;
    Ok(())
}

fn set_holdout_spec(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    builder.holdout_spec = Some(required_value(value, flag)?);
    Ok(())
}

fn set_bundle(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    builder.bundle = required_value(value, flag)?;
    Ok(())
}

fn set_skill(builder: &mut ArgsBuilder, value: Option<String>, flag: &str) -> Result<(), ArgError> {
    builder.skill = required_value(value, flag)?;
    Ok(())
}

fn set_report(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    builder.report = required_value(value, flag)?;
    Ok(())
}

fn set_domain(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    builder.domain = required_value(value, flag)?;
    Ok(())
}

fn set_allow_audit_fail(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    reject_value(value, flag)?;
    builder.fail_on_audit = false;
    Ok(())
}

fn set_no_reload_probe(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    reject_value(value, flag)?;
    builder.reload_probe = false;
    Ok(())
}

fn set_no_holdout_probe(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    reject_value(value, flag)?;
    builder.holdout_spec = None;
    Ok(())
}

fn set_no_control_probes(
    builder: &mut ArgsBuilder,
    value: Option<String>,
    flag: &str,
) -> Result<(), ArgError> {
    reject_value(value, flag)?;
    builder.control_probes = false;
    Ok(())
}

fn required_value(value: Option<String>, flag: &str) -> Result<String, ArgError> {
    value.ok_or_else(|| ArgError::MissingValue(flag.to_owned()))
}

fn reject_value(value: Option<String>, flag: &str) -> Result<(), ArgError> {
    match value {
        Some(_) => Err(ArgError::UnexpectedValue(flag.to_owned())),
        None => Ok(()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ArgError {
    MissingValue(String),
    UnexpectedValue(String),
    UnknownFlag(String),
}

impl std::fmt::Display for ArgError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingValue(flag) => write!(formatter, "missing value for {flag}"),
            Self::UnexpectedValue(flag) => write!(formatter, "{flag} does not take a value"),
            Self::UnknownFlag(flag) => write!(formatter, "unknown flag: {flag}"),
        }
    }
}

impl std::error::Error for ArgError {}

fn usage() -> &'static str {
    "usage: relation_word_report [--spec path] [--holdout-spec path] [--bundle path] [--skill path] [--report path|-] [--domain name] [--allow-audit-fail] [--no-reload-probe] [--no-holdout-probe] [--no-control-probes]"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_default_to_workspace_paths() {
        let args = Args::parse(Vec::new()).unwrap();

        assert_eq!(
            args.spec,
            ".ap/exports/lessons/scaffold-relation-zh-v1-strict.json"
        );
        assert_eq!(
            args.skill,
            ".ap/skills/external/skill.relation.spatial_words.zh.v1.apbin"
        );
        assert!(args.fail_on_audit);
        assert!(args.reload_probe);
        assert!(args.control_probes);
    }
}
