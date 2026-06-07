use std::env;
use std::fs;
use std::path::PathBuf;

use artificial_psyarch::experiments::local_runner::{
    ExperimentRunConfig, run_all_experiment_records,
};
use artificial_psyarch::experiments::records::ExperimentRecords;
use artificial_psyarch::workspace::WorkspacePaths;

#[derive(Debug, Clone)]
struct CliConfig {
    run: ExperimentRunConfig,
    out: PathBuf,
}

impl Default for CliConfig {
    fn default() -> Self {
        Self {
            run: ExperimentRunConfig::default(),
            out: WorkspacePaths::from_env().report("experiments", "experiments_local_records.json"),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = parse_args()?;
    let records = run_all_experiment_records(config.run);

    write_records(&config.out, &records)?;
    println!("wrote {}", config.out.display());

    Ok(())
}

fn write_records(
    out: &PathBuf,
    records: &ExperimentRecords,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out, serde_json::to_string_pretty(records)?)?;
    Ok(())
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
            name: "--train-repeats",
            handler: apply_train_repeats,
        },
        CliFlag {
            name: "--out",
            handler: apply_out,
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

fn apply_train_repeats(
    config: &mut CliConfig,
    args: &mut dyn Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    config.run.train_repeats = next_arg(args, "--train-repeats")?.parse()?;
    Ok(())
}

fn apply_out(
    config: &mut CliConfig,
    args: &mut dyn Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    config.out = PathBuf::from(next_arg(args, "--out")?);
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
    if config.run.train_repeats == 0 {
        return Err("--train-repeats must be greater than 0".into());
    }
    Ok(())
}

fn print_help() {
    println!(
        "\
Usage: cargo run --bin experiments_local -- [OPTIONS]

Options:
  --train-repeats <N>       Default: 8
  --out <PATH>              Default: .ap/reports/experiments/experiments_local_records.json
"
    );
}
