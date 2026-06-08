use super::local_runner::ExperimentRunConfig;
use super::records::ExperimentRun;
use super::{
    canvas_geometry, count_loop, desktop_control, feature_combo, long_run, math_fullchain,
    math_slice, multimodal_revision, sensor_assoc,
};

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
    vec![
        count_loop::registry_entry(),
        feature_combo::registry_entry(),
        sensor_assoc::registry_entry(),
        math_slice::registry_entry(),
        math_fullchain::registry_entry(),
        long_run::registry_entry(),
        canvas_geometry::registry_entry(),
        multimodal_revision::registry_entry(),
        desktop_control::registry_entry(),
    ]
}
