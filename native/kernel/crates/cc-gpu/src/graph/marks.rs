//! Slot `marks` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! To bind: stage-finish.js's mark pass (own lines, `finish::own_line`) into `f.marks`.
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, _f: &mut Frame) -> Result<(), GpuError> {
	Ok(())
}
