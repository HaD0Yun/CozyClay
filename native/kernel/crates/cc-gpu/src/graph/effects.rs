//! Slot `effects` of the pass graph. Owner: lane bind-effects (PORT-BIND.md).
//!
//! To bind: the effect meshes (`effect_meshes.rs`: instanced quads, `Extras::instances`) and particles drawn into the
//! scene's colour and depth (`f.scene`: draw into `msaa` when there is one and resolve to `color`), with three's
//! transparent order against the scene's other transparent items, and their own depth program in the data passes.
//! Until then the device draws around their programs and names them in `GpuRenderer::skipped`.
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, _f: &mut Frame) -> Result<(), GpuError> {
	Ok(())
}
