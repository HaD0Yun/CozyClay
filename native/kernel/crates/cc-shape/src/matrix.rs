//! `src/sculpt-matrix.js` (map, shared): column-major 4 × 4 transforms as plain arrays, laid out like three.js
//! `Matrix4.elements`, so a matrix goes to the geometry side without a transpose.

use crate::buffer::Mat4;

const DEG: f64 = std::f64::consts::PI / 180.0;

/// `composeMatrix`'s rotation argument as the JS reads it: an array (its items as numbers), else none, which is
/// `[0, 0, 0]` (`Array.isArray(rotationDeg) ? rotationDeg : [0, 0, 0]`).
pub fn rotation_arg(value: Option<&crate::Json>) -> Option<[f64; 3]> {
	value.filter(|v| v.as_arr().is_some()).map(|v| crate::recipe_read::vec3(Some(v)))
}

/// `composeMatrix(position, rotationDeg, scale = 1)`: translation × rotation (XYZ Euler, degrees) × uniform scale.
/// `rotation_deg` is `None` where the JS was given something that is not an array (it reads it as no turn).
pub fn compose_matrix(position: [f64; 3], rotation_deg: Option<[f64; 3]>, scale: f64) -> Mat4 {
	let [x, y, z] = rotation_deg.unwrap_or([0.0; 3]).map(|deg| deg * DEG);
	let (a, b) = (cc_doc::math::cos(x), cc_doc::math::sin(x));
	let (c, d) = (cc_doc::math::cos(y), cc_doc::math::sin(y));
	let (e, f) = (cc_doc::math::cos(z), cc_doc::math::sin(z));
	let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
	let s = scale;
	[
		s * c * e,
		s * (af + be * d),
		s * (bf - ae * d),
		0.0,
		s * -c * f,
		s * (ae - bf * d),
		s * (be + af * d),
		0.0,
		s * d,
		s * -b * c,
		s * a * c,
		0.0,
		position[0],
		position[1],
		position[2],
		1.0,
	]
}

/// `IDENTITY`: `composeMatrix([0, 0, 0], [0, 0, 0])` (its zeros are the JS's, including signs).
pub fn identity() -> Mat4 {
	compose_matrix([0.0; 3], Some([0.0; 3]), 1.0)
}

/// `multiply(m, n)`: m × n, summed in k order from 0.
pub fn multiply(m: &Mat4, n: &Mat4) -> Mat4 {
	let mut out = [0.0; 16];
	for col in 0..4 {
		for row in 0..4 {
			let mut sum = 0.0;
			for k in 0..4 {
				sum += m[k * 4 + row] * n[col * 4 + k];
			}
			out[col * 4 + row] = sum;
		}
	}
	out
}

/// `applyMatrix(m, [x, y, z])`: the point transformed (no divide).
pub fn apply_matrix(m: &Mat4, [x, y, z]: [f64; 3]) -> [f64; 3] {
	[m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]]
}

/// `invertRigid(m)`: the inverse of a rotation + translation, by the transpose.
pub fn invert_rigid(m: &Mat4) -> Mat4 {
	let mut out = [m[0], m[4], m[8], 0.0, m[1], m[5], m[9], 0.0, m[2], m[6], m[10], 0.0, 0.0, 0.0, 0.0, 1.0];
	let (tx, ty, tz) = (m[12], m[13], m[14]);
	out[12] = -(out[0] * tx + out[4] * ty + out[8] * tz);
	out[13] = -(out[1] * tx + out[5] * ty + out[9] * tz);
	out[14] = -(out[2] * tx + out[6] * ty + out[10] * tz);
	out
}

/// `reflectX(m)`: S × m × S with S the reflection across x = 0.
pub fn reflect_x(m: &Mat4) -> Mat4 {
	let mut out = *m;
	for i in [1, 2, 3, 4, 8, 12] {
		out[i] = -out[i];
	}
	out
}
