//! Program slots (PORT-BIND.md): page `ShaderMaterial`s and `onBeforeCompile` changes the scene pass draws, each a
//! WGSL body (defining `vs_main` and `fs_main`) registered by name. The device asks `draw_of` for every
//! `frame::Material::Program` it has no built-in program for; a name no slot claims is drawn around and named in
//! `GpuRenderer::skipped`, as before the graph.
//!
//! | slot | program name(s) (`Material::Program::program`) | owner |
//! |---|---|---|
//! | 0 | the deck's grid (room.jsx `makeDeckMaterial`) | bind-stage |
//! | 1 | the grid floor view (grid-floor.jsx) | bind-stage |
//! | 2 | a material's pattern (material-textures.js) | bind-stage |
//! | 3 | object glow halos (object-glow.js), in effect_programs.rs | bind-effects |
//! | 4 | effect programs (effect-meshes.js), in effect_programs.rs | bind-effects |
//! | 5..15 | free: a lane adds a row here and a match arm below in the change that binds it | - |
use crate::device::{DrawOf, Program};
use crate::frame::{DrawList, MaterialBase, Param};

/// The WGSL body of slot `i` (after `device::PRELUDE` and `output::WGSL`; a lit slot also after the lit program).
pub fn wgsl(i: u16) -> Option<&'static str> {
	match i {
		3 | 4 => super::effect_programs::wgsl(i),
		_ => None,
	}
}

/// Slot `i` reads the lights (group 3).
pub fn is_lit(i: u16) -> bool {
	match i {
		3 | 4 => super::effect_programs::is_lit(i),
		_ => false,
	}
}

/// The draw of the page program `name` with its uniforms, when a slot claims it: `Some(Ok(draw))` with
/// `Program::Slot(i)`, `Some(Err(why))` for a claimed program the slot refuses, `None` when no slot claims it.
pub fn draw_of(name: &str, base: &MaterialBase, uniforms: &[(String, Param)], list: &DrawList) -> Option<Result<DrawOf, String>> {
	if let Some(d) = super::effect_programs::draw_of(name, base, uniforms, list) {
		return Some(d);
	}
	let _ = Program::Slot(0);
	None
}
