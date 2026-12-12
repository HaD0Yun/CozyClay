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
// second half by name (hints-goal ... wrist-obs), with the seam to the rest of the port
pub mod hints_goal;
pub mod hints_grasp;
pub mod hints_knee;
pub mod hints_motion;
pub mod hints_object;
pub mod hints_self;
pub mod index;
pub mod inertia;
pub mod key_checks;
pub mod key_reach;
pub mod motion_life;
pub mod near;
pub mod object_checks;
pub mod patch;
pub mod people_checks;
pub mod relaxed;
pub mod seam_b;
pub mod severity;
pub mod spec_checks;
pub mod spring_pivot;
pub mod style;
pub mod support;
pub mod verdict;
pub mod wrist_checks;
pub mod wrist_obs;
