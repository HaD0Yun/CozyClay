//! Slot `composite` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! To bind: the viewport's composite of the finish look (`composite::look_for`), into `f.out`.
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, _f: &mut Frame) -> Result<(), GpuError> {
	Ok(())
}
