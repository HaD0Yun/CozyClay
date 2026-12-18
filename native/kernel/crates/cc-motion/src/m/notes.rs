//! engine-simple/notes.js (15 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion notes` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const NOTES: [&str; 11] = ["simple engine: no collision between bodies, limbs and props; contacts are where the spec puts them", "no fingers: a hand is one box, along the forearm except around a hold", "with the feet side by side a kneel's two knees come to the floor a few frames apart at most, and a sit's or a stand's two knees fold a few degrees apart, whatever lag says (the pelvis rolls 8.5 degrees at most); lying down is one blended roll, not a hand-supported descent", "reach assist bends the hips and knees toward low targets only; it does not step toward a far target", "a slow walk beat arrives early and stands; it is not stretched to fill the beat", "a run's steps, pelvis, chest and arms follow captured runners of its speed, about 2 to 5 m/s for a body of scale 1 (slower or faster is not captured); its start and its stop (where it has one) take half a second, as a walk's do", "a held prop has no weight and pulls no body: it goes where the hands that hold it put it", "a pushed prop slides with the hands; friction and weight are in the gait's timing, not simulated", "a keyed prop follows its keys; nothing checks that it misses the figure, and the frame a rolling prop hits something is written in the spec by hand", "a released prop stays where it is let go, in the air too; one released with roll: true keeps the hand's velocity exactly, so a swing that is not straight sends it off line", "the side a knee bends to is the engine's: no spec word sets it; an elbow's too unless pose elbowL / elbowR gives it a target"];

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![

	]
}
