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

// ---- lane tr-m3edit: the second half of src/motion3's top level (physics-frames ... walk-plan) and the readers
// beats, views, sightline, shot-framing. `edit_lanes` names the calls into the other lanes' ports; `edit_vals` reads and
// writes the JSON values (spec, scene, QA) these modules pass on.
pub mod edit_lanes;
pub mod edit_vals;
pub mod beats;
pub mod physics_frames;
pub mod pipeline;
pub mod poses;
pub mod probes;
pub mod refs;
pub mod repair;
pub mod repair_tune;
pub mod repair_watch;
pub mod report;
pub mod scene;
pub mod search;
pub mod seat;
pub mod second_hand;
pub mod settle;
pub mod shapes;
pub mod shot_framing;
pub mod shot_shoulder;
pub mod sightline;
pub mod sockets;
pub mod spec_store;
pub mod take;
pub mod thin;
pub mod timeline;
pub mod use_shape;
pub mod views;
pub mod walk_plan;

#[cfg(test)]
mod edit_expect_tests;

// ---- lane m3-page: the predicates of carried.js the page reads (studio-support-gap.js)
pub mod carried;

// ---- lane rest-core: body, grip-choice, object-keys, free-motion, follow, object-pose, mass, load, lenient (the compiler's
// skeleton, pose state and Pose3; spec and scene as JSON values; the calls into the compile result through each
// module's own trait)
pub mod body;
pub mod grip_choice;
pub mod object_keys;
pub mod follow;
pub mod free_motion;
pub mod object_pose;
pub mod mass;
pub mod load;
pub mod lenient;
// ---- lane rest-edge: people.js, describe.js, key-edit.js, playback.js, hint-check.js, correct.js, compile-job.js
pub mod compile_job;
pub mod correct;
pub mod describe;
pub mod hint_check;
pub mod key_edit;
pub mod people;
pub mod playback;
#[cfg(test)]
mod edge_test_host;
// ---- wire 024j: the real types the seam traits are implemented for (Compiled, Ports) and the conversions between the
// lanes' shapes of the same JS object
pub mod bound;
pub mod saved;
pub mod qa_label;
// ---- lane m3-views 024k: shot-framing.js placedOut as a compile result (the moved joints over the compile's other reads)
pub mod placed_out;
