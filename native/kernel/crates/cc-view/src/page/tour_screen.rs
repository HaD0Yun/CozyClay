//! Port of `src/tour-screen.js` `screenRect` and `src/tour-object-cue.jsx` `cubeCorners` (lane tr-assets): where
//! things in the scene are on the page, for the tour's marks over the viewport. The React hooks that read these every
//! 200 ms and the cue's markup stay in the page; the projection and the cube's corners are here.
//!
//! `cube_corners` is the tour's pick step's own reader (it outlines "the cube" the tour put on the stage): per-case
//! code of the tour, ported as it is (rule 1, named in tr-tr-assets.md).
use crate::handles::three::{apply_m4, apply_quat, invert, quat_from_euler, M4, V3};
use cc_doc::json::Value;

/// JS `Math.round`: halves go up.
fn js_round(x: f64) -> f64 {
	(x + 0.5).floor()
}

/// JS truthiness of a JSON value (a missing field is falsy).
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// JS `a ?? d` for a number field: null and missing read as `d`; any other value as JS `Number` would (NaN for
/// what is not a number).
fn num_or(v: Option<&Value>, d: f64) -> f64 {
	match v {
		None | Some(Value::Null) => d,
		Some(x) => x.as_f64().unwrap_or(f64::NAN),
	}
}

/// JS `Number(v) || 0`.
fn number_or_zero(v: Option<&Value>) -> f64 {
	let n = match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Num(n)) => *n,
		Some(Value::Str(s)) => {
			let t = s.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().unwrap_or(f64::NAN)
			}
		}
		Some(_) => f64::NAN,
	};
	if n == 0.0 || n.is_nan() {
		0.0
	} else {
		n
	}
}

/// `cubeCorners(shell)`: the eight corners of the first cube on the stage (`objects`: the shell's sceneObjects), in
/// the world, as the Studio places a primitive (base pivot, scaled, turned on its own axes, XYZ); None without one.
pub fn cube_corners(objects: &[Value]) -> Option<Vec<V3>> {
	let cube = objects.iter().find(|o| o.get("renderer").and_then(Value::as_str) == Some("cube") && truthy(o.get("footprint")) && !truthy(o.get("hidden")))?;
	let fp = cube.get("footprint")?;
	let w = (num_or(fp.get("width"), f64::NAN) * num_or(cube.get("scaleX"), 1.0)) / 2.0;
	let d = (num_or(fp.get("depth"), f64::NAN) * num_or(cube.get("scaleZ"), 1.0)) / 2.0;
	let h = num_or(cube.get("height"), 1.0) * num_or(cube.get("scaleY"), 1.0);
	let rad = |k: &str| (num_or(cube.get(k), 0.0) * std::f64::consts::PI) / 180.0;
	let turn = quat_from_euler([rad("rotX"), rad("rot"), rad("rotZ")], "XYZ");
	let at = [number_or_zero(cube.get("x")), number_or_zero(cube.get("y")), number_or_zero(cube.get("z"))];
	let mut out = Vec::with_capacity(8);
	for x in [-w, w] {
		for y in [0.0, h] {
			for z in [-d, d] {
				let c = apply_quat([x, y, z], turn);
				out.push([c[0] + at[0], c[1] + at[1], c[2] + at[2]]);
			}
		}
	}
	Some(out)
}

/// The viewport pane's rectangle on the page (`getBoundingClientRect`).
#[derive(Debug, Clone, Copy)]
pub struct Pane {
	pub left: f64,
	pub top: f64,
	pub width: f64,
	pub height: f64,
}

/// `screenRect`'s projection: world points on the page through the camera (`world`: matrixWorld, `projection`:
/// projectionMatrix, column-major), as `[left, top, width, height]` in whole page pixels; None when any point is
/// behind the camera, or all are off the pane. (The JS's other refusals, no camera, no pane, looking through the
/// shot camera, no points, are the hook's: it does not ask then.)
pub fn screen_rect(world: &M4, projection: &M4, pane: Pane, points: &[V3]) -> Option<[f64; 4]> {
	if points.is_empty() {
		return None;
	}
	let inverse = invert(world);
	let (right_edge, bottom_edge) = (pane.left + pane.width, pane.top + pane.height);
	let (mut left, mut top, mut right, mut bottom) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
	for p in points {
		let at = apply_m4(apply_m4(*p, &inverse), projection);
		if at[2] >= 1.0 {
			return None;
		}
		let x = pane.left + ((at[0] + 1.0) / 2.0) * pane.width;
		let y = pane.top + ((1.0 - at[1]) / 2.0) * pane.height;
		left = left.min(x);
		right = right.max(x);
		top = top.min(y);
		bottom = bottom.max(y);
	}
	if right < pane.left || left > right_edge || bottom < pane.top || top > bottom_edge {
		return None;
	}
	Some([js_round(left), js_round(top), js_round(right - left), js_round(bottom - top)])
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json;

	#[test]
	fn the_first_shown_cube_corners() {
		let objects = json::parse(r#"[{"renderer":"sphere","footprint":{"width":1,"depth":1}},{"renderer":"cube","hidden":true,"footprint":{"width":9,"depth":9}},{"renderer":"cube","footprint":{"width":2,"depth":4},"height":1.5,"x":1,"y":0.5,"z":"-2"}]"#).unwrap();
		let c = cube_corners(objects.as_arr().unwrap()).unwrap();
		assert_eq!(c.len(), 8);
		assert_eq!(c[0], [0.0, 0.5, -4.0]);
		assert_eq!(c[7], [2.0, 2.0, 0.0]);
		assert!(cube_corners(&[]).is_none());
	}

	#[test]
	fn a_turned_cube() {
		// rot 90 about y: x -> -z, z -> x (three's applyEuler)
		let objects = json::parse(r#"[{"renderer":"cube","footprint":{"width":2,"depth":4},"rot":90}]"#).unwrap();
		let c = cube_corners(objects.as_arr().unwrap()).unwrap();
		let first = c[0]; // (-1, 0, -2) turned
		assert!((first[0] - -2.0).abs() < 1e-12 && first[1].abs() < 1e-12 && (first[2] - 1.0).abs() < 1e-12, "{first:?}");
	}

	#[test]
	fn projects_into_the_pane() {
		// identity camera at the origin looking down -z, an orthographic-like projection of [-1, 1]
		let world = crate::handles::three::IDENTITY;
		let projection = crate::handles::three::IDENTITY;
		let pane = Pane { left: 10.0, top: 20.0, width: 200.0, height: 100.0 };
		let r = screen_rect(&world, &projection, pane, &[[-0.5, 0.5, 0.0], [0.5, -0.5, 0.0]]).unwrap();
		assert_eq!(r, [60.0, 45.0, 100.0, 50.0]);
		// a point at depth 1 or beyond: behind
		assert!(screen_rect(&world, &projection, pane, &[[0.0, 0.0, 1.0]]).is_none());
		// all off the pane
		assert!(screen_rect(&world, &projection, pane, &[[5.0, 5.0, 0.0]]).is_none());
	}
}
