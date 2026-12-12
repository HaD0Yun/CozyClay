//! src/motion3/compiler ported one to one: a .rs per .js, the same names and structure (snake_case), so the two can be
//! laid side by side. pose-wasm.js and pose-rs.wasm have no port: they ran pose.js's own path in WebAssembly, which
//! pose.rs now is. What the compiler calls outside src/motion3/compiler goes through `seam`.
pub mod anchors;
pub mod arm_orient;
pub mod auto;
pub mod channels;
pub mod compile;
pub mod finger_close;
pub mod gait_rhythm;
pub mod grip;
pub mod head_lead;
pub mod head_steady;
pub mod hold;
pub mod idle;
pub mod limbs;
pub mod math;
pub mod overlap;
pub mod pose;
pub mod quat;
pub mod seam;
pub mod skeleton;
pub mod socket_grip;
pub mod spring;
pub mod support_hold;
pub mod validate;
pub mod validate_common;
pub mod validate_goals;
pub mod validate_mend;
pub mod validate_objects;
pub mod validate_parts;
pub mod vocab;
pub mod walk;
pub mod walk_pelvis;
pub mod wrist_clamp;
#[cfg(test)]
mod test_env;
#[cfg(test)]
mod tests;
