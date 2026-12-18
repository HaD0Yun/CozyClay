//! Small 3D arithmetic over plain arrays: vectors, 3 x 3 matrices, and solid boxes in any affine placement. Only
//! `+ - * /`, `sqrt` and `cc_doc::math`, so the numbers are the same natively and in WASM.

use cc_doc::math;

pub type V3 = [f64; 3];
/// Row-major: `m[row][col]`.
pub type M3 = [[f64; 3]; 3];

pub fn add(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn length(a: V3) -> f64 {
	math::sqrt(dot(a, a))
}
pub fn normalize(a: V3) -> V3 {
	let l = length(a);
	if l > 0.0 {
		scale(a, 1.0 / l)
	} else {
		a
	}
}
pub fn mul_v(m: &M3, v: V3) -> V3 {
	[dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}
pub fn mul_m(a: &M3, b: &M3) -> M3 {
	let mut out = [[0.0; 3]; 3];
	for (r, row) in out.iter_mut().enumerate() {
		for (c, cell) in row.iter_mut().enumerate() {
			*cell = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
		}
	}
	out
}
pub fn column(m: &M3, c: usize) -> V3 {
	[m[0][c], m[1][c], m[2][c]]
}
pub const IDENTITY: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The rotation of an Euler turn in degrees applied in XYZ order (three.js `Euler(x, y, z, "XYZ")`, the Studio's
/// sculpt-matrix.js composeMatrix): `Rx(x) Ry(y) Rz(z)`.
pub fn euler_xyz_deg(x: f64, y: f64, z: f64) -> M3 {
	let (x, y, z) = (math::rad(x), math::rad(y), math::rad(z));
	let (a, b) = (math::cos(x), math::sin(x));
	let (c, d) = (math::cos(y), math::sin(y));
	let (e, f) = (math::cos(z), math::sin(z));
	let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
	[[c * e, -c * f, d], [af + be * d, ae - bf * d, -b * c], [bf - ae * d, be + af * d, a * c]]
}

/// The rotation of a camera turn in radians applied in YXZ order (three.js `Euler(pitch, yaw, roll, "YXZ")`, the
/// Studio's shot camera): `Ry(yaw) Rx(pitch) Rz(roll)`.
pub fn euler_yxz(pitch: f64, yaw: f64, roll: f64) -> M3 {
	let (a, b) = (math::cos(pitch), math::sin(pitch));
	let (c, d) = (math::cos(yaw), math::sin(yaw));
	let (e, f) = (math::cos(roll), math::sin(roll));
	let (ce, cf, de, df) = (c * e, c * f, d * e, d * f);
	[[ce + df * b, de * b - cf, a * d], [a * f, a * e, -b], [cf * b - de, df + ce * b, a * c]]
}

pub fn det(m: &M3) -> f64 {
	m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

pub fn inverse(m: &M3) -> Option<M3> {
	let d = det(m);
	if !(d.abs() > 1e-15) || !d.is_finite() {
		return None;
	}
	let i = 1.0 / d;
	Some([
		[(m[1][1] * m[2][2] - m[1][2] * m[2][1]) * i, (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * i, (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * i],
		[(m[1][2] * m[2][0] - m[1][0] * m[2][2]) * i, (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * i, (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * i],
		[(m[1][0] * m[2][1] - m[1][1] * m[2][0]) * i, (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * i, (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * i],
	])
}

/// A solid box in the world: `center + axes * u` for every `u` in [-1, 1]^3. The columns of `axes` are the box's
/// half sides as world vectors (a turned, tilted or sheared box alike).
#[derive(Clone, Debug, PartialEq)]
pub struct SolidBox {
	pub center: V3,
	pub axes: M3,
	pub inverse: M3,
}

/// Parameters within this of a slab's edge count as on it.
const SLAB_EPS: f64 = 1e-12;

impl SolidBox {
	pub fn new(center: V3, axes: M3) -> Option<SolidBox> {
		let inverse = inverse(&axes)?;
		Some(SolidBox { center, axes, inverse })
	}
	/// An axis-aligned box.
	pub fn aligned(min: V3, max: V3) -> Option<SolidBox> {
		let c = scale(add(min, max), 0.5);
		let h = scale(sub(max, min), 0.5);
		SolidBox::new(c, [[h[0], 0.0, 0.0], [0.0, h[1], 0.0], [0.0, 0.0, h[2]]])
	}
	/// The box's own coordinates of a world point (inside when every one is within [-1, 1]).
	pub fn local(&self, p: V3) -> V3 {
		mul_v(&self.inverse, sub(p, self.center))
	}
	pub fn contains(&self, p: V3) -> bool {
		self.local(p).iter().all(|u| u.abs() <= 1.0)
	}
	/// The eight corners, `u` in {-1, 1}^3 with x slowest.
	pub fn corners(&self) -> [V3; 8] {
		let mut out = [[0.0; 3]; 8];
		let mut i = 0;
		for sx in [-1.0, 1.0] {
			for sy in [-1.0, 1.0] {
				for sz in [-1.0, 1.0] {
					out[i] = add(self.center, mul_v(&self.axes, [sx, sy, sz]));
					i += 1;
				}
			}
		}
		out
	}
	pub fn aabb(&self) -> (V3, V3) {
		let mut lo = [f64::INFINITY; 3];
		let mut hi = [f64::NEG_INFINITY; 3];
		for c in self.corners() {
			for k in 0..3 {
				lo[k] = lo[k].min(c[k]);
				hi[k] = hi[k].max(c[k]);
			}
		}
		(lo, hi)
	}
	/// Where the line `origin + t * dir` is inside the box: `(t_in, t_out)` with `t_in <= t_out`, or none.
	pub fn line(&self, origin: V3, dir: V3) -> Option<(f64, f64)> {
		let o = self.local(origin);
		let d = mul_v(&self.inverse, dir);
		let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
		for k in 0..3 {
			if d[k].abs() < SLAB_EPS {
				if o[k].abs() > 1.0 {
					return None;
				}
				continue;
			}
			let (t0, t1) = ((-1.0 - o[k]) / d[k], (1.0 - o[k]) / d[k]);
			lo = lo.max(t0.min(t1));
			hi = hi.min(t0.max(t1));
			if lo > hi {
				return None;
			}
		}
		Some((lo, hi))
	}
	/// The world unit normals of the six faces with the face middles: (normal, middle).
	pub fn faces(&self) -> [(V3, V3, usize, f64); 6] {
		let inv_t = [[self.inverse[0][0], self.inverse[1][0], self.inverse[2][0]], [self.inverse[0][1], self.inverse[1][1], self.inverse[2][1]], [self.inverse[0][2], self.inverse[1][2], self.inverse[2][2]]];
		let mut out = [([0.0; 3], [0.0; 3], 0usize, 0.0f64); 6];
		let mut i = 0;
		for k in 0..3 {
			for s in [-1.0, 1.0] {
				let mut e = [0.0; 3];
				e[k] = s;
				let n = normalize(mul_v(&inv_t, e));
				out[i] = (n, add(self.center, mul_v(&self.axes, e)), k, s);
				i += 1;
			}
		}
		out
	}
}

/// The vertical interval a solid fills on the line through (x, z): (bottom, top), or none.
pub fn column_interval(b: &SolidBox, x: f64, z: f64) -> Option<(f64, f64)> {
	b.line([x, 0.0, z], [0.0, 1.0, 0.0])
}

/// `Math.hypot` of three, through cc_doc::math.
pub fn hypot3(a: f64, b: f64, c: f64) -> f64 {
	math::hypot3(a, b, c)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn close(a: V3, b: V3) -> bool {
		(0..3).all(|k| (a[k] - b[k]).abs() < 1e-12)
	}

	#[test]
	fn euler_xyz_turns_like_three() {
		// yaw 90: local +z goes to world +x (the Studio's convention: yaw 0 faces +z, positive toward +x)
		let m = euler_xyz_deg(0.0, 90.0, 0.0);
		assert!(close(mul_v(&m, [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]));
		// pitch 90 about x: +y goes to +z
		let m = euler_xyz_deg(90.0, 0.0, 0.0);
		assert!(close(mul_v(&m, [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]));
	}

	#[test]
	fn the_shot_camera_looks_along_its_forward() {
		let (yaw, pitch) = (0.7, -0.3);
		let m = euler_yxz(pitch, yaw, 0.0);
		let f = mul_v(&m, [0.0, 0.0, -1.0]);
		let want = [-math::sin(yaw) * math::cos(pitch), math::sin(pitch), -math::cos(yaw) * math::cos(pitch)];
		assert!(close(f, want));
		// positive roll turns the camera's top toward screen left
		let m = euler_yxz(0.0, 0.0, 0.3);
		let up = mul_v(&m, [0.0, 1.0, 0.0]);
		assert!(up[0] < 0.0);
	}

	#[test]
	fn a_line_through_a_turned_box() {
		let b = SolidBox::new([0.0, 0.5, 0.0], mul_m(&euler_xyz_deg(0.0, 45.0, 0.0), &[[0.5, 0.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 0.5]])).unwrap();
		let (lo, hi) = column_interval(&b, 0.6, 0.0).unwrap();
		assert!((lo - 0.0).abs() < 1e-12 && (hi - 1.0).abs() < 1e-12);
		assert!(column_interval(&b, 0.71, 0.0).is_none());
	}
}
