use std::env;
use std::fs;
use std::path::PathBuf;

use artificial_psyarch::repeat_map::local_runner::{LocalRunConfig, run_local_records};

#[derive(Debug, Clone)]
struct CliConfig {
    run: LocalRunConfig,
    out: PathBuf,
}

impl Default for CliConfig {
    fn default() -> Self {
        Self {
            run: LocalRunConfig::default(),
            out: PathBuf::from("outputs/repeatmap_local_records.json"),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = parse_args()?;
    let records = run_local_records(&config.run);

    if let Some(parent) = config.out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&config.out, serde_json::to_string_pretty(&records)?)?;
    println!("wrote {}", config.out.display());

    Ok(())
}

fn parse_args() -> Result<CliConfig, Box<dyn std::error::Error>> {
    let mut config = CliConfig::default();
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seeds" => {
                let value = args.next().ok_or("--seeds requires a value")?;
                config.run.seeds = value
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<Vec<u64>, _>>()?;
            }
            "--state-count" => {
                config.run.state_count = args
                    .next()
                    .ok_or("--state-count requires a value")?
                    .parse()?;
            }
            "--train-repeats" => {
                config.run.train_repeats = args
                    .next()
                    .ok_or("--train-repeats requires a value")?
                    .parse()?;
            }
            "--out" => {
                config.out = PathBuf::from(args.next().ok_or("--out requires a value")?);
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }

    if config.run.seeds.is_empty() {
        return Err("at least one seed is required".into());
    }
    if config.run.state_count == 0 {
        return Err("--state-count must be greater than 0".into());
    }
    if config.run.train_repeats == 0 {
        return Err("--train-repeats must be greater than 0".into());
    }

    Ok(config)
}

fn print_help() {
    println!(
        "\
Usage: cargo run --bin repeatmap_local -- [OPTIONS]

Options:
  --seeds <CSV>             Default: 1103,2207,3301,4409,5501
  --state-count <N>         Default: 12
  --train-repeats <N>       Default: 4
  --out <PATH>              Default: outputs/repeatmap_local_records.json
"
    );
}
