//! `src/sculpt-curve.js` (123 lines). Lane shapes-recipe.
//! Point curves: a monotone curve through knots, loop area, crossings, point in loop, ear clipping.

const EPSILON: f64 = 1e-9;

/// Fritsch-Butland slope at a knot (`None` is the JS's null).
fn knot_slope(before: Option<f64>, after: Option<f64>) -> f64 {
	match (before, after) {
		(None, Some(a)) => a,
		(Some(b), None) => b,
		(None, None) => f64::NAN,
		(Some(b), Some(a)) => {
			if b * a <= 0.0 {
				0.0
			} else {
				(2.0 * b * a) / (b + a)
			}
		}
	}
}

/// `monotoneCurve(points, steps, closed)`: knots of any dimension (2 or 3), `steps` samples per span.
pub fn monotone_curve(points: &[Vec<f64>], steps: usize, closed: bool) -> Vec<Vec<f64>> {
	let n = points.len();
	let at = |i: isize| -> &Vec<f64> {
		if closed {
			&points[((i + n as isize) % n as isize) as usize]
		} else {
			&points[i as usize]
		}
	};
	let tangents: Vec<Vec<f64>> = points
		.iter()
		.enumerate()
		.map(|(k, point)| {
			point
				.iter()
				.enumerate()
				.map(|(axis, &value)| {
					knot_slope(
						if closed || k > 0 { Some(value - at(k as isize - 1)[axis]) } else { None },
						if closed || k + 1 < n { Some(at(k as isize + 1)[axis] - value) } else { None },
					)
				})
				.collect()
		})
		.collect();
	let mut out = Vec::new();
	let segments = if closed { n } else { n.saturating_sub(1) };
	for segment in 0..segments {
		let (a, b) = (at(segment as isize), at(segment as isize + 1));
		let (ta, tb) = (&tangents[segment], &tangents[(segment + 1) % n]);
		for i in 0..steps {
			let t = i as f64 / steps as f64;
			let t2 = t * t;
			let t3 = t2 * t;
			let (h00, h10, h01, h11) = (2.0 * t3 - 3.0 * t2 + 1.0, t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2);
			out.push(a.iter().enumerate().map(|(axis, &value)| h00 * value + h10 * ta[axis] + h01 * b[axis] + h11 * tb[axis]).collect());
		}
	}
	if !closed {
		out.push(points[n - 1].clone());
	}
	out
}

/// `signedArea(loop)` (x, y), counter-clockwise positive.
pub fn signed_area(lp: &[[f64; 2]]) -> f64 {
	let mut sum = 0.0;
	let n = lp.len();
	let mut j = n.wrapping_sub(1);
	for i in 0..n {
		sum += lp[j][0] * lp[i][1] - lp[i][0] * lp[j][1];
		j = i;
	}
	sum / 2.0
}

fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
	(a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn side(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
	let value = cross(o, a, b);
	if value.abs() <= EPSILON {
		0.0
	} else {
		crate::recipe_read::js_sign(value)
	}
}

fn within(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> bool {
	a[0].min(b[0]) - EPSILON <= p[0] && p[0] <= a[0].max(b[0]) + EPSILON && a[1].min(b[1]) - EPSILON <= p[1] && p[1] <= a[1].max(b[1]) + EPSILON
}

fn segments_touch(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
	let (o1, o2, o3, o4) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
	if o1 != o2 && o3 != o4 {
		return true;
	}
	(o1 == 0.0 && within(a, b, c)) || (o2 == 0.0 && within(a, b, d)) || (o3 == 0.0 && within(c, d, a)) || (o4 == 0.0 && within(c, d, b))
}

/// One edge of `loopCrossing`'s answer: `{ loop, edge }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopEdge {
	pub lp: usize,
	pub edge: usize,
}

/// `loopCrossing(loops)`: the first pair of edges that touch, `{ a, b }`, or `None`.
pub fn loop_crossing(loops: &[Vec<[f64; 2]>]) -> Option<(LoopEdge, LoopEdge)> {
	struct E {
		lp: usize,
		edge: usize,
		n: usize,
		a: [f64; 2],
		b: [f64; 2],
	}
	let edges: Vec<E> = loops
		.iter()
		.enumerate()
		.flat_map(|(index, lp)| lp.iter().enumerate().map(move |(edge, &p)| E { lp: index, edge, n: lp.len(), a: p, b: lp[(edge + 1) % lp.len()] }))
		.collect();
	for i in 0..edges.len() {
		for j in i + 1..edges.len() {
			let (e, f) = (&edges[i], &edges[j]);
			let follows = e.lp == f.lp && (e.edge + 1) % e.n == f.edge;
			let precedes = e.lp == f.lp && (f.edge + 1) % f.n == e.edge;
			let touch = if follows || precedes {
				let (shared, p, q) = if follows { (e.b, e.a, f.b) } else { (e.a, e.b, f.a) };
				side(shared, p, q) == 0.0 && (p[0] - shared[0]) * (q[0] - shared[0]) + (p[1] - shared[1]) * (q[1] - shared[1]) > 0.0
			} else {
				segments_touch(e.a, e.b, f.a, f.b)
			};
			if touch {
				return Some((LoopEdge { lp: e.lp, edge: e.edge }, LoopEdge { lp: f.lp, edge: f.edge }));
			}
		}
	}
	None
}

/// `insideLoop([x, y], loop)`: even-odd.
pub fn inside_loop([x, y]: [f64; 2], lp: &[[f64; 2]]) -> bool {
	let mut inside = false;
	let n = lp.len();
	let mut j = n.wrapping_sub(1);
	for i in 0..n {
		let ([xi, yi], [xj, yj]) = (lp[i], lp[j]);
		if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
			inside = !inside;
		}
		j = i;
	}
	inside
}

/// `earClip(loop)`: triangles as index triples.
pub fn ear_clip(lp: &[[f64; 2]]) -> Vec<Vec<usize>> {
	let mut ring: Vec<usize> = (0..lp.len()).collect();
	if signed_area(lp) < 0.0 {
		ring.reverse();
	}
	let mut triangles = Vec::new();
	while ring.len() > 3 {
		let len = ring.len();
		let corner = |ring: &[usize], i: usize| [ring[(i + len - 1) % len], ring[i], ring[(i + 1) % len]];
		let cut = (0..len).find(|&i| {
			let c = corner(&ring, i);
			let (a, b, cc) = (lp[c[0]], lp[c[1]], lp[c[2]]);
			if cross(a, b, cc) <= EPSILON {
				return false;
			}
			!ring.iter().any(|&k| !c.contains(&k) && cross(a, b, lp[k]) >= 0.0 && cross(b, cc, lp[k]) >= 0.0 && cross(cc, a, lp[k]) >= 0.0)
		});
		let cut = cut.unwrap_or(0);
		triangles.push(corner(&ring, cut).to_vec());
		ring.remove(cut);
	}
	triangles.push(ring);
	triangles
}
