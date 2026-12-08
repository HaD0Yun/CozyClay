//! Slot `occlusion` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! Not bound: stage-occlusion.js's contact shading (`occlusion::after_render`, `occlusion::WGSL`) runs over the off
//! look when the stage's `ao` is above 0, but no list carries that yet (neither from_trace nor cc-view adds the pass)
//! and no measure reaches it (port/bind-finish.md). A list carrying [`PROGRAM`] is drawn without it, said in the log.
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

/// The screen pass a list carries for stage-occlusion.js (param `strength`, the stage look's `ao`).
pub const PROGRAM: &str = "stage-occlusion.js";

pub fn run(_r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	if f.list.look.passes.iter().any(|p| p.program == PROGRAM) {
		f.log.push(("occlusion", "not drawn: the contact shading is not bound".into()));
	}
	Ok(())
}
