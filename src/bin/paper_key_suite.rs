use std::env;
use std::path::PathBuf;
use std::process::Command;

use artificial_psyarch::experiments::local_runner::{
    ExperimentRunConfig, run_all_experiment_records,
};
use artificial_psyarch::key_suite::{
    ArtifactProvenance, build_key_suite_bundle_with_provenance, write_key_suite_bundle,
};
use artificial_psyarch::repeat_map::local_runner::{LocalRunConfig, run_local_records};
use artificial_psyarch::workspace::WorkspacePaths;

#[derive(Debug, Clone)]
struct CliConfig {
    out_dir: PathBuf,
    experiment_train_repeats: usize,
    repeatmap_train_repeats: usize,
}

impl Default for CliConfig {
    fn default() -> Self {
        Self {
            out_dir: WorkspacePaths::from_env().report("key_suite", "paper_key_suite_local"),
            experiment_train_repeats: 8,
            repeatmap_train_repeats: 4,
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = parse_args()?;
    let experiments = run_all_experiment_records(ExperimentRunConfig {
        train_repeats: config.experiment_train_repeats,
    });
    let repeat_map = run_local_records(&LocalRunConfig {
        train_repeats: config.repeatmap_train_repeats,
        ..LocalRunConfig::default()
    });
    let bundle =
        build_key_suite_bundle_with_provenance(&experiments, &repeat_map, git_provenance());
    let written = write_key_suite_bundle(&config.out_dir, &bundle)?;

    println!(
        "wrote {} with {} manifest entries",
        written.out_dir.display(),
        written.manifest.files.len()
    );
    Ok(())
}

fn git_provenance() -> ArtifactProvenance {
    ArtifactProvenance::new(git_commit(), git_dirty())
}

fn git_commit() -> Option<String> {
    command_stdout(["rev-parse", "HEAD"]).ok()
}

fn git_dirty() -> Option<bool> {
    command_stdout(["status", "--porcelain"])
        .ok()
        .map(|stdout| !stdout.is_empty())
}

fn command_stdout<const N: usize>(args: [&str; N]) -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        return Err("git command failed".into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn parse_args() -> Result<CliConfig, Box<dyn std::error::Error>> {
    let mut config = CliConfig::default();
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        apply_arg(&mut config, &arg, &mut args)?;
    }
    validate_config(&config)?;
    Ok(config)
}

fn apply_arg(
    config: &mut CliConfig,
    arg: &str,
    args: &mut impl Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let handler = find_flag_handler(arg)?;
    handler(config, args)
}

type CliHandler =
    fn(&mut CliConfig, &mut dyn Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>>;

#[derive(Clone, Copy)]
struct CliFlag {
    name: &'static str,
    handler: CliHandler,
}

fn find_flag_handler(arg: &str) -> Result<CliHandler, Box<dyn std::error::Error>> {
    [
        CliFlag {
            name: "--out-dir",
            handler: apply_out_dir,
        },
        CliFlag {
            name: "--experiment-train-repeats",
            handler: apply_experiment_train_repeats,
        },
        CliFlag {
            name: "--repeatmap-train-repeats",
            handler: apply_repeatmap_train_repeats,
        },
        CliFlag {
            name: "--help",
            handler: exit_help,
        },
        CliFlag {
            name: "-h",
            handler: exit_help,
        },
    ]
    .into_iter()
    .find_map(|flag| (flag.name == arg).then_some(flag.handler))
    .ok_or_else(|| format!("unknown argument: {arg}").into())
}

fn apply_out_dir(
    config: &mut CliConfig,
    args: &mut dyn Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    config.out_dir = PathBuf::from(next_arg(args, "--out-dir")?);
    Ok(())
}

fn apply_experiment_train_repeats(
    config: &mut CliConfig,
    args: &mut dyn Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    config.experiment_train_repeats = next_arg(args, "--experiment-train-repeats")?.parse()?;
    Ok(())
}

fn apply_repeatmap_train_repeats(
    config: &mut CliConfig,
    args: &mut dyn Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    config.repeatmap_train_repeats = next_arg(args, "--repeatmap-train-repeats")?.parse()?;
    Ok(())
}

fn exit_help(
    _config: &mut CliConfig,
    _args: &mut dyn Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    print_help();
    std::process::exit(0);
}

fn next_arg(
    args: &mut dyn Iterator<Item = String>,
    name: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    args.next()
        .ok_or_else(|| format!("{name} requires a value").into())
}

fn validate_config(config: &CliConfig) -> Result<(), Box<dyn std::error::Error>> {
    if config.experiment_train_repeats == 0 {
        return Err("--experiment-train-repeats must be greater than 0".into());
    }
    if config.repeatmap_train_repeats == 0 {
        return Err("--repeatmap-train-repeats must be greater than 0".into());
    }
    Ok(())
}

fn print_help() {
    println!(
        "\
Usage: cargo run --bin paper_key_suite -- [OPTIONS]

Options:
  --out-dir <PATH>                    Default: .ap/reports/key_suite/paper_key_suite_local
  --experiment-train-repeats <N>       Default: 8
  --repeatmap-train-repeats <N>        Default: 4
"
    );
}
