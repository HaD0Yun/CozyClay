//! Slot `prepass` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! To bind: stage-finish.js's normal prepass and depth (`finish::hidden_in_prepass` decides who is drawn), into
//! `f.normal` and `f.prepass_depth`, when the look has a finish (`Look::passes`, `composite::look_for`).
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, _f: &mut Frame) -> Result<(), GpuError> {
	Ok(())
}
