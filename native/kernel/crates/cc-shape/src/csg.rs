//! `src/sculpt-csg.js` (288 lines). Lane shapes-cut.
//! The solid steps: a part's geometry joined, cut or clipped by its op children with the solid kernel (`solid/`),
//! each step skipped with the JS's warning where the JS skips it.

use crate::buffer::Geometry;
use crate::Json;

/// `cutSculptGeometry(geometry, part, parts, build)`: the part's geometry after its steps, warnings in `warn`
/// (the console.warn lines, word for word). Shared boundary: lane shapes-surface (group).
pub fn cut_sculpt_geometry(geometry: Geometry, part: &Json, parts: &[Json], _build: &dyn Fn(&Json) -> Result<Geometry, String>, _warn: &mut Vec<String>) -> Geometry {
	let id = part.get("id");
	let has_steps = parts.iter().any(|step| step.get("op").is_some() && step.get("parent") == id);
	if !has_steps {
		return geometry;
	}
	todo!("shapes-cut: sculpt-csg.js cutSculptGeometry")
}
