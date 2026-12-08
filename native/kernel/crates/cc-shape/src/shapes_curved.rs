//! `src/sculpt-shapes-curved.js` (223 lines). Lane shapes-recipe.
//! lathe, tube and extrude: their readers and mirrors, and the drawn points the geometry (lane shapes-solids) and
//! the silhouette samples are made from.

use crate::Json;

/// `latheRows(part, steps)`: the drawn profile, `[r fraction, y metres from the part's centre]`.
/// Shared boundary: lane shapes-solids (lathe geometry).
pub fn lathe_rows(_part: &Json, _steps: usize) -> Vec<[f64; 2]> {
	todo!("shapes-recipe: sculpt-shapes-curved.js latheRows")
}

/// `tubeCentre(part, steps)`: the centreline samples in metres. Shared boundary: lane shapes-solids.
pub fn tube_centre(_part: &Json, _steps: usize) -> Vec<[f64; 3]> {
	todo!("shapes-recipe: sculpt-shapes-curved.js tubeCentre")
}

/// `tubeRadii(part, centre)`: the radius at each centreline sample. Shared boundary: lane shapes-solids.
pub fn tube_radii(_part: &Json, _centre: &[[f64; 3]]) -> Vec<f64> {
	todo!("shapes-recipe: sculpt-shapes-curved.js tubeRadii")
}
