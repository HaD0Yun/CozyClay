//! The three.js math App.jsx did itself (lane pose-app), answered by the kernel with cc-view's three.js math
//! (`cc_view::camera::three_math`, r187's order of operations). The page's glue is `src/kernel/app-math.js`.
//!
//! - `app.groundHit` { camera: { matrixWorld, projectionMatrix }, x, y }: the point where the ray through the
//!   normalized device point (x, y) of a perspective camera meets the ground plane y = 0 (`Raycaster.setFromCamera`,
//!   then `ray.intersectPlane(new Plane((0, 1, 0), 0))`), { x, y, z }, or null when the ray misses it. The matrices
//!   are the cameras' 16 column-major elements.
//! - `app.boxBounds` { frame?, matrix?, position, rotationDeg, scale, min, max }: the world box of the local box
//!   (min, max) (`new Box3(min, max).applyMatrix4(world)`), { min, max }. `world` is `matrix` when given, else
//!   `compose(position, setFromEuler(rotationDeg * PI / 180, "XYZ"), scale)`, carried by `frame` when given
//!   (`frame.multiply(composed)`). A missing number is NaN, as `undefined` is in three.js.
//! - `app.lookAngles` { quaternion }: `new Euler().setFromQuaternion(q, "YXZ")` as { x, y, z } (radians).
use cc_doc::json::Value;
use cc_view::camera::three_math::{js_max, js_min, Euler, EulerOrder, Matrix4, Quaternion, Vector3};

pub const METHODS: [&str; 3] = ["app.groundHit", "app.boxBounds", "app.lookAngles"];

fn nums<const N: usize>(v: Option<&Value>) -> [f64; N] {
	let mut out = [f64::NAN; N];
	if let Some(a) = v.and_then(Value::as_arr) {
		for (i, x) in a.iter().take(N).enumerate() {
			out[i] = x.as_f64().unwrap_or(f64::NAN);
		}
	}
	out
}

fn matrix(v: Option<&Value>) -> Option<Matrix4> {
	v.and_then(Value::as_arr).filter(|a| a.len() == 16).map(|_| Matrix4 { e: nums::<16>(v) })
}

fn vec3(v: Vector3) -> Value {
	Value::obj(vec![("x", Value::Num(v.x)), ("y", Value::Num(v.y)), ("z", Value::Num(v.z))])
}

/// `Raycaster.setFromCamera(coords, perspectiveCamera)` then `ray.intersectPlane(ground, target)`.
pub fn ground_hit(matrix_world: &Matrix4, projection: &Matrix4, x: f64, y: f64) -> Option<Vector3> {
	let origin = Vector3::new(matrix_world.e[12], matrix_world.e[13], matrix_world.e[14]);
	let direction = Vector3::new(x, y, 0.5).apply_matrix4(&projection.invert()).apply_matrix4(matrix_world).sub(origin).normalize();
	let normal = Vector3::new(0.0, 1.0, 0.0);
	let constant = 0.0;
	// Ray.distanceToPlane
	let denominator = normal.dot(direction);
	let t = if denominator == 0.0 {
		if normal.dot(origin) + constant == 0.0 {
			0.0
		} else {
			return None;
		}
	} else {
		let t = -(origin.dot(normal) + constant) / denominator;
		if t >= 0.0 {
			t
		} else {
			return None;
		}
	};
	// Ray.at: direction * t + origin
	Some(direction.multiply_scalar(t).add(origin))
}

/// `box.applyMatrix4(m)`: the eight corners (000 .. 111) transformed, then `setFromPoints`; an empty box stays as it is.
pub fn box_apply(min: Vector3, max: Vector3, m: &Matrix4) -> (Vector3, Vector3) {
	if max.x < min.x || max.y < min.y || max.z < min.z {
		return (min, max);
	}
	let corners = [
		Vector3::new(min.x, min.y, min.z),
		Vector3::new(min.x, min.y, max.z),
		Vector3::new(min.x, max.y, min.z),
		Vector3::new(min.x, max.y, max.z),
		Vector3::new(max.x, min.y, min.z),
		Vector3::new(max.x, min.y, max.z),
		Vector3::new(max.x, max.y, min.z),
		Vector3::new(max.x, max.y, max.z),
	];
	let mut lo = Vector3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
	let mut hi = Vector3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
	for c in corners {
		let p = c.apply_matrix4(m);
		lo = Vector3::new(js_min(lo.x, p.x), js_min(lo.y, p.y), js_min(lo.z, p.z));
		hi = Vector3::new(js_max(hi.x, p.x), js_max(hi.y, p.y), js_max(hi.z, p.z));
	}
	(lo, hi)
}

/// The world matrix `app.boxBounds` measures with (see the module notes).
pub fn world_of(params: &Value) -> Matrix4 {
	if let Some(m) = matrix(params.get("matrix")) {
		return m;
	}
	let [px, py, pz] = nums::<3>(params.get("position"));
	let [rx, ry, rz] = nums::<3>(params.get("rotationDeg"));
	let [sx, sy, sz] = nums::<3>(params.get("scale"));
	let pi = cc_doc::math::PI;
	let q = Quaternion::from_euler(Euler::new(rx * pi / 180.0, ry * pi / 180.0, rz * pi / 180.0, EulerOrder::XYZ));
	let composed = Matrix4::compose(Vector3::new(px, py, pz), q, Vector3::new(sx, sy, sz));
	match matrix(params.get("frame")) {
		Some(frame) => Matrix4::multiply(&frame, &composed),
		None => composed,
	}
}

/// One `app.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"app.groundHit" => {
			let camera = params.get("camera").ok_or("camera is required")?;
			let (Some(world), Some(projection)) = (matrix(camera.get("matrixWorld")), matrix(camera.get("projectionMatrix"))) else {
				return Err("camera needs matrixWorld and projectionMatrix (16 numbers each)".into());
			};
			let n = |k: &str| params.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
			Ok(ground_hit(&world, &projection, n("x"), n("y")).map(vec3).unwrap_or(Value::Null))
		}
		"app.boxBounds" => {
			let [ax, ay, az] = nums::<3>(params.get("min"));
			let [bx, by, bz] = nums::<3>(params.get("max"));
			let (lo, hi) = box_apply(Vector3::new(ax, ay, az), Vector3::new(bx, by, bz), &world_of(params));
			Ok(Value::obj(vec![("min", vec3(lo)), ("max", vec3(hi))]))
		}
		"app.lookAngles" => {
			let [x, y, z, w] = nums::<4>(params.get("quaternion"));
			let e = Euler::from_quaternion(Quaternion { x, y, z, w }, EulerOrder::YXZ);
			Ok(Value::obj(vec![("x", Value::Num(e.x)), ("y", Value::Num(e.y)), ("z", Value::Num(e.z))]))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}
	fn close(a: f64, b: f64) -> bool {
		(a - b).abs() < 1e-9
	}

	// A camera at (0, 2, 5) looking down -z (identity rotation), fov 90, aspect 1, near 0.1, far 100.
	fn camera() -> String {
		let p = cc_view::camera::three_math::perspective_projection(90.0, 1.0, 0.1, 100.0, 1.0, None);
		let e: Vec<String> = p.e.iter().map(|x| format!("{x}")).collect();
		format!(r#"{{"matrixWorld":[1,0,0,0,0,1,0,0,0,0,1,0,0,2,5,1],"projectionMatrix":[{}]}}"#, e.join(","))
	}

	#[test]
	fn ground_hit_as_three() {
		// straight ahead: the ray runs parallel to the ground, no hit
		assert_eq!(call("app.groundHit", &v(&format!(r#"{{"camera":{},"x":0,"y":0}}"#, camera()))).unwrap(), Value::Null);
		// the bottom edge of a 90 degree view: down 45 degrees from y = 2 meets the ground 2 m ahead
		let hit = call("app.groundHit", &v(&format!(r#"{{"camera":{},"x":0,"y":-1}}"#, camera()))).unwrap();
		let n = |k: &str| hit.get(k).and_then(Value::as_f64).unwrap();
		assert!(close(n("x"), 0.0) && n("y").abs() < 1e-9 && close(n("z"), 3.0), "{hit:?}");
		// pointing up: behind the origin, no hit
		assert_eq!(call("app.groundHit", &v(&format!(r#"{{"camera":{},"x":0,"y":0.5}}"#, camera()))).unwrap(), Value::Null);
	}

	#[test]
	fn box_bounds_as_three() {
		// a 2 x 1 x 4 footprint box turned 90 degrees about y at (3, 0, 0): x spans 2..4 (depth), z -1..1 (width)
		let out = call("app.boxBounds", &v(r#"{"position":[3,0,0],"rotationDeg":[0,90,0],"scale":[1,1,1],"min":[-1,0,-2],"max":[1,1,2]}"#)).unwrap();
		let at = |a: &str, k: &str| out.get(a).and_then(|p| p.get(k)).and_then(Value::as_f64).unwrap();
		assert!(close(at("min", "x"), 1.0) && close(at("max", "x"), 5.0) && close(at("min", "z"), -1.0) && close(at("max", "z"), 1.0));
		assert!(close(at("min", "y"), 0.0) && close(at("max", "y"), 1.0));
		// carried by a frame lifted 2 m: frame * composed
		let out = call("app.boxBounds", &v(r#"{"frame":[1,0,0,0,0,1,0,0,0,0,1,0,0,2,0,1],"position":[0,0,0],"rotationDeg":[0,0,0],"scale":[2,2,2],"min":[-1,0,-1],"max":[1,1,1]}"#)).unwrap();
		let at = |a: &str, k: &str| out.get(a).and_then(|p| p.get(k)).and_then(Value::as_f64).unwrap();
		assert!(close(at("min", "y"), 2.0) && close(at("max", "y"), 4.0) && close(at("max", "x"), 2.0));
		// a matrix given is used as it is; an empty box stays empty
		let out = call("app.boxBounds", &v(r#"{"matrix":[1,0,0,0,0,1,0,0,0,0,1,0,5,0,0,1],"min":[0,0,0],"max":[1,-1,1]}"#)).unwrap();
		assert_eq!(out.get("max").and_then(|p| p.get("y")).and_then(Value::as_f64), Some(-1.0));
	}

	#[test]
	fn look_angles_yxz() {
		// a yaw of 90 degrees about y
		let h = std::f64::consts::FRAC_1_SQRT_2;
		let out = call("app.lookAngles", &v(&format!(r#"{{"quaternion":[0,{h},0,{h}]}}"#))).unwrap();
		assert!(close(out.get("y").and_then(Value::as_f64).unwrap(), std::f64::consts::FRAC_PI_2));
		assert!(out.get("x").and_then(Value::as_f64).unwrap().abs() < 1e-9);
	}
}
