//! The motion3 port (src/motion3): one Rust module per JS module, by the JS's tree. The compiler (src/motion3/compiler)
//! is `compiler`; it meets the other motion3 modules through `compiler::seam`.
pub mod compiler;
pub mod qa;
pub mod fix;
pub mod schema;
pub mod rigs;
pub mod skills;
pub mod val;
pub mod jsv;

pub mod bricks;

// top-level modules, first half by name (auto_spec ... people)
pub mod auto_spec;
pub mod bones;
pub mod delta;
pub mod docs;
pub mod edit_carry;
pub mod face_lean;
pub mod flight;
pub mod hold_plan;
pub mod hybrid_hint;
pub mod install_verdict;
pub mod json_patch;
pub mod key_aim;
pub mod patch_guard;
