//! The motion3 engine (src/motion3) ported one to one, a Rust file per JS module, by the lanes of round 024h3 (each
//! lane's part below its heading; a lane adds its own lines and changes no other's).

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
