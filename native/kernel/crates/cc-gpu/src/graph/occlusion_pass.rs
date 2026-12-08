//! Slot `occlusion` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! To bind: stage-occlusion.js's contact shading (`occlusion::after_render`, `occlusion::WGSL`) over the picture
//! when the look turns it on, into `f.out`.
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, _f: &mut Frame) -> Result<(), GpuError> {
	Ok(())
}
