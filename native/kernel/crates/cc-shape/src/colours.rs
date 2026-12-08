//! `src/sculpt-colours.js` (65 lines). Lane shapes-surface.
//! Gradient vertex colours, and a scatter's per-item tint jitter.

use crate::buffer::Geometry;
use crate::Json;

/// `applySculptColours(mesh, part)` on a plain mesh: the `color` attribute a gradient adds (nothing without one).
/// Returns whether the material turns `vertexColors` on.
pub fn apply_gradient_colours(_geometry: &mut Geometry, _part: &Json) -> bool {
	todo!("shapes-surface: sculpt-colours.js applySculptColours (mesh)")
}

/// `applySculptColours(mesh, part)` on a scatter: one linear RGB per instance, from the instance matrices.
pub fn instance_colours(_matrices: &[f32], _count: usize, _part: &Json) -> Vec<f32> {
	todo!("shapes-surface: sculpt-colours.js applySculptColours (instanced)")
}
