//! `src/sculpt-curve.js` (123 lines). Lane shapes-recipe.
//! Point curves: a monotone curve through knots, loop area, crossings, point in loop, ear clipping.

/// `monotoneCurve(points, steps, closed)`: knots of any dimension (2 or 3), `steps` samples per span.
pub fn monotone_curve(_points: &[Vec<f64>], _steps: usize, _closed: bool) -> Vec<Vec<f64>> {
	todo!("shapes-recipe: sculpt-curve.js monotoneCurve")
}

/// `signedArea(loop)` (x, y), counter-clockwise positive.
pub fn signed_area(_loop: &[[f64; 2]]) -> f64 {
	todo!("shapes-recipe: sculpt-curve.js signedArea")
}

/// `loopCrossing(loops)`: the first pair of edges that touch, or `None`.
pub fn loop_crossing(_loops: &[Vec<[f64; 2]>]) -> Option<(usize, usize)> {
	todo!("shapes-recipe: sculpt-curve.js loopCrossing")
}

/// `insideLoop([x, y], loop)`.
pub fn inside_loop(_point: [f64; 2], _loop: &[[f64; 2]]) -> bool {
	todo!("shapes-recipe: sculpt-curve.js insideLoop")
}

/// `earClip(loop)`: triangles as index triples.
pub fn ear_clip(_loop: &[[f64; 2]]) -> Vec<[usize; 3]> {
	todo!("shapes-recipe: sculpt-curve.js earClip")
}
