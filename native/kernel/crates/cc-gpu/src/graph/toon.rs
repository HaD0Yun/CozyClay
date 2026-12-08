//! Slot `toon` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! To bind: the finish quad (`finish::finish_pass` on the GPU textures of the frame, not a read-back: lines, ink,
//! saturation) over the scene's beauty, into `f.out`; the beauty drawn as the finish wants it (half float, the
//! surface look). Until then a list whose look has screen passes is refused with the cause, as before the graph.
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	if !f.list.look.passes.is_empty() {
		return Err(GpuError(format!("the look's screen passes ({}) are picture-finish's (finish::finish_pass), not landed", f.list.look.passes.iter().map(|p| p.program.as_str()).collect::<Vec<_>>().join(", "))));
	}
	Ok(())
}
