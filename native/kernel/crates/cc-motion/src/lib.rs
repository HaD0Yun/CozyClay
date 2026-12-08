//! cc-motion: the motion engine (src/lowvis/engine-simple, 54 modules) ported one to one, a Rust file per JS module
//! (src/m). The JS is the specification: for the same scene (def) and spec the port gives the same clip, report (aux)
//! and checks, numbers within 1e-5 and words exact (native/kernel/PORT-MOTION.md: the lanes, the pass line, the
//! behaviours ported as they are).
//!
//! Shared and read by every module, changed by none: `types` (scene, spec, clip, report), `state` (the working state
//! the modules pass among themselves), `math` (the JS's arithmetic), `rig` (the 17-joint figure), `js` and `trace`
//! (the check against the JS's recorded calls).
pub mod js;
pub mod oracle;
pub mod math;
pub mod rig;
pub mod state;
pub mod trace;
pub mod types;

pub mod m;
