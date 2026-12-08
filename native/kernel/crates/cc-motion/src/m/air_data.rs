//! engine-simple/air-data.js (19 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion air_data` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const FLIGHT: f64 = 11.0;
pub const LEAD: f64 = 4.0;
pub const LEAD_AIR: [[f64; 4]; 9] = [[0.147, -0.414, 0.092, 0.466], [0.171, -0.348, 0.235, 0.046], [0.157, -0.297, 0.308, -0.137], [0.136, -0.318, 0.373, -0.159], [0.124, -0.396, 0.407, -0.101], [0.119, -0.5, 0.384, 0.012], [0.112, -0.598, 0.326, 0.123], [0.098, -0.675, 0.25, 0.236], [0.077, -0.73, 0.172, 0.104]];
pub const LEAD_BEFORE: [[f64; 4]; 5] = [[-0.084, -0.674, -0.539, 0.736], [-0.074, -0.543, -0.539, 1.323], [-0.012, -0.396, -0.356, 1.497], [0.081, -0.376, -0.131, 1.099], [0.147, -0.414, 0.092, 0.466]];
pub const PUSH_AIR: [[f64; 4]; 9] = [[-0.092, -0.898, -0.054, 0.311], [-0.137, -0.828, -0.146, 0.89], [-0.162, -0.591, -0.199, 1.247], [-0.138, -0.338, -0.115, 1.244], [-0.117, -0.237, 0.008, 0.832], [-0.099, -0.299, 0.135, 0.554], [-0.052, -0.428, 0.24, 0.318], [0.022, -0.566, 0.308, 0.191], [0.071, -0.639, 0.327, 0.048]];
pub const SECOND_DOWN: [[f64; 4]; 5] = [[0.146, -0.469, 0.414, -0.241], [0.133, -0.533, 0.529, -0.426], [0.075, -0.623, 0.595, -0.566], [0.02, -0.714, 0.535, -0.51], [-0.005, -0.769, 0.42, -0.235]];

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![

	]
}
