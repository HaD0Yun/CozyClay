//! `src/sculpt-geometry.js`, the shape builders (lines 1-115: blob, box, cylinder, torus, frame, the builder table
//! and `sculptPartGeometry`). Lane shapes-solids. The group assembly of the same file is `group.rs`.

use crate::buffer::Geometry;
use crate::Json;

/// Whether `BUILDERS` has the shape (every shape but scatter, which draws its own mesh).
pub fn has_builder(shape: &str) -> bool {
	matches!(shape, "blob" | "box" | "cylinder" | "torus" | "frame" | "lathe" | "tube" | "extrude" | "loft" | "convex")
}

/// The shape's geometry before detail (`BUILDERS[part.shape](part)`). Lathe, tube, loft and convex take their
/// points from lane shapes-recipe (`lathe_rows`, `tube_centre`, `tube_radii`) or are built by lane shapes-cut
/// (`geometry_loft_convex`).
pub fn build_raw(_part: &Json) -> Result<Geometry, String> {
	todo!("shapes-solids: sculpt-geometry.js BUILDERS")
}

/// `sculptPartGeometry(part)`: the builder's geometry with the part's `detail` applied (detail.rs, lane
/// shapes-surface). `Err` with the JS's message for an unknown shape. Shared boundary: lanes shapes-surface (group)
/// and shapes-cut (a cutter's geometry).
pub fn sculpt_part_geometry(part: &Json) -> Result<Geometry, String> {
	let raw = build_raw(part)?;
	Ok(crate::detail::apply_sculpt_detail(raw, part))
}
