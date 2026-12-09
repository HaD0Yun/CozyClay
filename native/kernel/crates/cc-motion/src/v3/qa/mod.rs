//! src/motion3/qa, one Rust file per JS file, the same names and structure. `host` holds what these files read from
//! the rest of src/motion3 (the compile result and the functions of other modules), in one trait.
pub mod host;

// first half by name: arm-checks.js .. hints-floor.js
pub mod arm_checks;
pub mod asked;
pub mod ballistic;
pub mod blocking;
pub mod body_checks;
pub mod check_names;
pub mod checks;
pub mod com;
pub mod contact_checks;
pub mod explain;
pub mod finger_checks;
pub mod finger_collide;
pub mod flight_checks;
pub mod floor;
pub mod fmt;
pub mod foot_checks;
pub mod gait_observe;
pub mod geometry;
pub mod goals;
pub mod grasp_checks;
pub mod ground;
pub mod held_drift;
pub mod hints_contact;
pub mod hints_floor;
#[cfg(test)]
mod test_host;
