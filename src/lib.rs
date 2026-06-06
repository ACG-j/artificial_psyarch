//! Clean-room AP-Core minimal prototype.
//!
//! This crate is not the original APV2.1 implementation. It is a small Rust
//! architecture sketch based on the public paper's concepts: state atoms,
//! dual-energy state pool, action-feedback memory, teacher-off evaluation, and
//! skill reload.

pub mod core;
pub mod experiments;
pub mod paper_artifact;
pub mod repeat_map;

pub use core::ap;
pub use core::prediction;
pub use core::runner as ap_core;
pub use core::skill_registry;
pub use experiments::count_loop;
pub use experiments::feature_combo;
pub use experiments::math_fullchain;
pub use experiments::math_slice;
pub use experiments::sensor_assoc;
