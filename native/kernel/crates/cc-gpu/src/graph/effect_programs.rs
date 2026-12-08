//! Program slots 3 and 4 (graph/programs.rs): object glow halos (object-glow.js) and the effect programs
//! (effect-meshes.js). Owner: lane bind-effects (PORT-BIND.md). Claims nothing until bound.
use crate::device::DrawOf;
use crate::frame::{DrawList, MaterialBase, Param};

/// The WGSL body of slot 3 or 4.
pub fn wgsl(i: u16) -> Option<&'static str> {
	let _ = i;
	None
}

/// Slot 3 or 4 reads the lights.
pub fn is_lit(i: u16) -> bool {
	let _ = i;
	false
}

/// The draw of `name` when slot 3 or 4 claims it (see `programs::draw_of`).
pub fn draw_of(name: &str, base: &MaterialBase, uniforms: &[(String, Param)], list: &DrawList) -> Option<Result<DrawOf, String>> {
	let _ = (name, base, uniforms, list);
	None
}
