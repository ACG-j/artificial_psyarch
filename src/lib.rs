//! Clean-room AP-Core minimal prototype.
//!
//! This crate is not the original APV2.1 implementation. It is a small Rust
//! architecture sketch based on the public paper's concepts: state atoms,
//! dual-energy state pool, action-feedback memory, teacher-off evaluation, and
//! skill reload.

pub mod ap;
pub mod ap_core;
pub mod count_loop;
pub mod feature_combo;
pub mod math_slice;
pub mod prediction;
pub mod repeat_map;
pub mod sensor_assoc;
pub mod skill_registry;
