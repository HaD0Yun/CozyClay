//! Slot `shadow_maps` of the pass graph. Owner: lane bind-shadow (PORT-BIND.md).
//!
//! To bind: three's WebGLShadowMap for every light the list casts with (`frame::Light` with `shadow`), in the order
//! `device::light_records` numbers them: a depth map per directional and spot light, six faces per point light, the
//! settings of `shadow.rs` / `shadow_fit.rs` / `lights.rs`, the records `shadow::shadow_records` lays out, into
//! `f.res.shadow`. Until then the lit programs read the device's 1 x 1 cleared layer (no shadow anywhere).
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, _f: &mut Frame) -> Result<(), GpuError> {
	Ok(())
}
