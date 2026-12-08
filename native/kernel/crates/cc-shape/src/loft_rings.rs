//! `src/sculpt-loft-rings.js` (225 lines). Lane shapes-recipe.
//! A loft's section outlines resampled into rings of one point count, bottom to top.

use crate::Json;

/// `loftRings(part)`: `{ rings, at }`, rings as `[x, y, z]` metres in the part's frame, `at` the ring each authored
/// section became. Shared boundary: lane shapes-cut (loft geometry).
#[derive(Clone, Debug, PartialEq)]
pub struct LoftRings {
	pub rings: Vec<Vec<[f64; 3]>>,
	pub at: Vec<usize>,
}

pub fn loft_rings(_part: &Json) -> LoftRings {
	todo!("shapes-recipe: sculpt-loft-rings.js loftRings")
}

/// `signedArea(ring)` of this file (x, z outline).
pub fn signed_area(_ring: &[[f64; 2]]) -> f64 {
	todo!("shapes-recipe: sculpt-loft-rings.js signedArea")
}
