use super::local_runner::{
    ExperimentRunConfig, run_canvas_geometry_records, run_count_loop_records,
    run_desktop_control_records, run_feature_combo_records, run_long_run_records,
    run_math_fullchain_records, run_multimodal_revision_records, run_no_solver_math_records,
    run_sensor_assoc_records,
};
use super::records::ExperimentRun;

#[derive(Debug, Clone, Copy)]
pub struct ExperimentRegistryEntry {
    pub plugin_id: &'static str,
    pub run: fn(ExperimentRunConfig) -> Vec<ExperimentRun>,
}

impl ExperimentRegistryEntry {
    pub const fn new(
        plugin_id: &'static str,
        run: fn(ExperimentRunConfig) -> Vec<ExperimentRun>,
    ) -> Self {
        Self { plugin_id, run }
    }
}

pub fn registered_experiments() -> Vec<ExperimentRegistryEntry> {
    EXPERIMENT_REGISTRY.to_vec()
}

const EXPERIMENT_REGISTRY: &[ExperimentRegistryEntry] = &[
    ExperimentRegistryEntry::new("count_loop", run_count_loop_entry),
    ExperimentRegistryEntry::new("feature_combo", run_feature_combo_entry),
    ExperimentRegistryEntry::new("sensor_assoc", run_sensor_assoc_entry),
    ExperimentRegistryEntry::new("math_slice", run_no_solver_math_records),
    ExperimentRegistryEntry::new("math_fullchain", run_math_fullchain_entry),
    ExperimentRegistryEntry::new("long_run", run_long_run_entry),
    ExperimentRegistryEntry::new("canvas_geometry", run_canvas_geometry_entry),
    ExperimentRegistryEntry::new("multimodal_revision", run_multimodal_revision_entry),
    ExperimentRegistryEntry::new("desktop_control", run_desktop_control_entry),
];

fn one(run: ExperimentRun) -> Vec<ExperimentRun> {
    vec![run]
}

fn run_count_loop_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_count_loop_records(config))
}

fn run_feature_combo_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_feature_combo_records(config))
}

fn run_sensor_assoc_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_sensor_assoc_records(config))
}

fn run_math_fullchain_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_math_fullchain_records(config))
}

fn run_long_run_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_long_run_records(config))
}

fn run_canvas_geometry_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_canvas_geometry_records(config))
}

fn run_multimodal_revision_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_multimodal_revision_records(config))
}

fn run_desktop_control_entry(config: ExperimentRunConfig) -> Vec<ExperimentRun> {
    one(run_desktop_control_records(config))
}
