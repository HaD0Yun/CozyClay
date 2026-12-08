//! three.js r187 `src/math/Quaternion.js` (setFromAxisAngle, setFromUnitVectors, multiply) and `Matrix4.compose`
//! / `decompose`. Lane shapes-surface.

/// `[x, y, z, w]`.
pub type Quat = [f64; 4];

/// `Quaternion.setFromAxisAngle(axis, angle)`.
pub fn from_axis_angle(_axis: [f64; 3], _angle: f64) -> Quat {
	todo!("shapes-surface: three Quaternion.setFromAxisAngle")
}
