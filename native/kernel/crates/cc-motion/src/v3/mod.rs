//! v3: the motion3 engine (src/motion3) ported one to one, a Rust module per JS module, keeping its names and structure
//! so the two read side by side. A spec is plain JSON (cc_doc::Value) as the JS reads it; vectors, matrices and
//! quaternions are the JS's arrays as [f64; 3], [[f64; 3]; 3] and [f64; 4]. `jsv` holds what the language decides
//! (String(), Number(), truthiness, sort and Set sameness).
pub mod jsv;

pub mod bricks;
pub mod compiler;
pub mod qa;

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
