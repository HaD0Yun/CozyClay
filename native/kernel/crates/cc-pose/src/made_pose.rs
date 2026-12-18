//! Port of `src/made-pose.js` (67 lines; lane camera-rest): the poses of a made card (made-card-file.js), every record
//! of a group in the frame of its root, and back. Scene records are flat: each one's x, y, z and XYZ Euler degrees
//! (rotX, rot, rotZ) are its own world pose, its parent only moves it along (scene-objects.js). The card frame stands on
//! the root's floor point (x, z) and turns with the root's yaw, so a card keeps the root's height, tilt and every
//! child's pose relative to it, and a place at { x, y?, z, rot } puts it back anywhere. The JS is the specification.
//!
//! The answers are the poses only, one `{ x, y, z, rotX, rot, rotZ }` per record in order; the page's glue lays each
//! over its record (`{ ...record, ...pose }`), as the JS's `carry` spread did.

use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
const ROUND: f64 = 1e6;

/// `Math.round(value * 1e6) / 1e6`, a negative zero written as 0.
fn round(value: f64) -> f64 {
	let out = math::round(value * ROUND) / ROUND;
	if out == 0.0 {
		0.0
	} else {
		out
	}
}
fn wrap(deg: f64) -> f64 {
	round(((((deg + 180.0) % 360.0) + 360.0) % 360.0) - 180.0)
}

/// JS `Number(value)` for what a record holds: missing is NaN, null 0, a boolean 1 or 0, a string its number ("" 0).
fn number(v: Option<&Value>) -> f64 {
	match v {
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
	}
}
/// JS `num(value)`: the number, 0 where it is not a finite one.
fn num(v: Option<&Value>) -> f64 {
	let n = number(v);
	if n.is_finite() {
		n
	} else {
		0.0
	}
}

type Quat = [f64; 4];

fn from_euler(rot_x: f64, rot: f64, rot_z: f64) -> Quat {
	let (c1, c2, c3) = (math::cos(rot_x * DEG / 2.0), math::cos(rot * DEG / 2.0), math::cos(rot_z * DEG / 2.0));
	let (s1, s2, s3) = (math::sin(rot_x * DEG / 2.0), math::sin(rot * DEG / 2.0), math::sin(rot_z * DEG / 2.0));
	[s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3]
}
fn multiply(a: Quat, b: Quat) -> Quat {
	let [ax, ay, az, aw] = a;
	let [bx, by, bz, bw] = b;
	[ax * bw + aw * bx + ay * bz - az * by, ay * bw + aw * by + az * bx - ax * bz, az * bw + aw * bz + ax * by - ay * bx, aw * bw - ax * bx - ay * by - az * bz]
}
fn yaw_quat(deg: f64) -> Quat {
	[0.0, math::sin(deg * DEG / 2.0), 0.0, math::cos(deg * DEG / 2.0)]
}

/// The XYZ Euler triple of q nearest `near` (every orientation has two: (x, y, z) and (x+180, 180-y, z+180)), so a
/// plain yaw of 170 stays a yaw and does not read as "rotX 180, rot 10, rotZ 180".
fn to_euler(q: Quat, near: [f64; 3]) -> [f64; 3] {
	let [x, y, z, w] = q;
	let (m11, m12, m13) = (1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w));
	let (m22, m23, m32, m33) = (1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y));
	let ry = math::asin((-1f64).max(1f64.min(m13)));
	let (rx, rz) = if m13.abs() < 0.9999999 { (math::atan2(-m23, m33), math::atan2(-m12, m11)) } else { (math::atan2(m32, m22), 0.0) };
	let a = [wrap(rx / DEG), wrap(ry / DEG), wrap(rz / DEG)];
	let b = [wrap(a[0] + 180.0), wrap(180.0 - a[1]), wrap(a[2] + 180.0)];
	let distance = |t: &[f64; 3]| t.iter().zip(near).fold(0.0, |sum, (value, n)| sum + wrap(value - n).abs());
	if distance(&b) < distance(&a) {
		b
	} else {
		a
	}
}

/// The yaw (degrees) of a record's orientation: its turn about the vertical (swing-twist about +Y).
fn yaw_of(record: &Value) -> f64 {
	let q = from_euler(num(record.get("rotX")), num(record.get("rot")), num(record.get("rotZ")));
	wrap((2.0 * math::atan2(q[1], q[3])) / DEG)
}

struct Frame {
	x: f64,
	z: f64,
	yaw: f64,
	dy: f64,
}

/// One record's pose moved by the frame change: from world (fx, fz, yaw) to (tx, ty offset, tz, yaw').
fn carry(record: &Value, from: &Frame, to: &Frame) -> Value {
	let (dx, dz, turn) = (num(record.get("x")) - from.x, num(record.get("z")) - from.z, (to.yaw - from.yaw) * DEG);
	let (cos, sin) = (math::cos(turn), math::sin(turn));
	let (rot_x, rot, rot_z) = (num(record.get("rotX")), num(record.get("rot")), num(record.get("rotZ")));
	let q = multiply(yaw_quat(to.yaw - from.yaw), from_euler(rot_x, rot, rot_z));
	let e = to_euler(q, [rot_x, rot + to.yaw - from.yaw, rot_z]);
	Value::obj(vec![
		("x", Value::Num(round(to.x + cos * dx + sin * dz))),
		("y", Value::Num(round(num(record.get("y")) + to.dy))),
		("z", Value::Num(round(to.z - sin * dx + cos * dz))),
		("rotX", Value::Num(e[0])),
		("rot", Value::Num(e[1])),
		("rotZ", Value::Num(e[2])),
	])
}

/// JS `toRootFrame(records)`: the records' poses (the root first) in the root's frame: the root on x = z = 0 facing
/// yaw 0, its height and tilt kept. An empty list has no root (the JS throws).
pub fn to_root_frame(records: &[Value]) -> Result<Vec<Value>, String> {
	let root = records.first().ok_or("toRootFrame needs the root record first")?;
	let from = Frame { x: num(root.get("x")), z: num(root.get("z")), yaw: yaw_of(root), dy: 0.0 };
	let to = Frame { x: 0.0, z: 0.0, yaw: 0.0, dy: 0.0 };
	Ok(records.iter().map(|r| carry(r, &from, &to)).collect())
}

/// JS `fromRootFrame(records, position)`: root-frame records put at `{ x, y?, z, rot }` (the root's floor point and
/// yaw; y, when it is a number, is the root's height).
pub fn from_root_frame(records: &[Value], position: &Value) -> Result<Vec<Value>, String> {
	let root = records.first().ok_or("fromRootFrame needs the root record first")?;
	let y = number(position.get("y"));
	let to = Frame { x: num(position.get("x")), z: num(position.get("z")), yaw: num(position.get("rot")), dy: if y.is_finite() { y - num(root.get("y")) } else { 0.0 } };
	let from = Frame { x: 0.0, z: 0.0, yaw: 0.0, dy: 0.0 };
	Ok(records.iter().map(|r| carry(r, &from, &to)).collect())
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn list(text: &str) -> Vec<Value> {
		parse(text).unwrap().as_arr().unwrap().to_vec()
	}
	fn pose(v: &Value) -> [f64; 6] {
		["x", "y", "z", "rotX", "rot", "rotZ"].map(|k| v.get(k).and_then(Value::as_f64).unwrap())
	}

	// expected values: src/made-pose.js run once in Node on these records
	#[test]
	fn a_card_keeps_the_children_relative_to_its_root() {
		let records = list(r#"[{"x":2,"y":0.5,"z":3,"rot":90},{"x":3,"y":1,"z":3,"rot":90,"rotX":10}]"#);
		let local = to_root_frame(&records).unwrap();
		assert_eq!(pose(&local[0]), [0.0, 0.5, 0.0, 0.0, 0.0, 0.0]);
		assert_eq!(pose(&local[1]), [0.0, 1.0, 1.0, 0.0, 0.0, 10.0]);
		let back = from_root_frame(&local, &parse(r#"{"x":2,"z":3,"rot":90}"#).unwrap()).unwrap();
		assert_eq!(pose(&back[0]), [2.0, 0.5, 3.0, 0.0, 90.0, 0.0]);
		assert_eq!(pose(&back[1]), [3.0, 1.0, 3.0, 10.0, 89.999999, 0.0]);
		let at = from_root_frame(&local, &parse(r#"{"x":0,"y":2,"z":0,"rot":0}"#).unwrap()).unwrap();
		assert_eq!((pose(&at[0]), pose(&at[1])), ([0.0, 2.0, 0.0, 0.0, 0.0, 0.0], [0.0, 2.5, 1.0, 0.0, 0.0, 10.0]));
		// y: null reads as 0, as Number(null) does
		let null_y = from_root_frame(&local, &parse(r#"{"y":null}"#).unwrap()).unwrap();
		assert_eq!((pose(&null_y[0]), pose(&null_y[1])), ([0.0; 6], [0.0, 0.5, 1.0, 0.0, 0.0, 10.0]));
		assert!(to_root_frame(&[]).is_err());
	}

	#[test]
	fn a_plain_yaw_past_ninety_stays_a_yaw() {
		let local = list(r#"[{"x":0,"y":0,"z":0,"rot":0},{"x":0,"y":0,"z":1,"rot":80}]"#);
		let placed = from_root_frame(&local, &parse(r#"{"x":0,"z":0,"rot":90}"#).unwrap()).unwrap();
		assert_eq!((pose(&placed[0]), pose(&placed[1])), ([0.0, 0.0, 0.0, 0.0, 90.0, 0.0], [1.0, 0.0, 0.0, 0.0, 170.0, 0.0]));
		// strings are numbers, as Number() reads them
		let s = to_root_frame(&list(r#"[{"x":"1","z":"","rot":"0"}]"#)).unwrap();
		assert_eq!(pose(&s[0]), [0.0; 6]);
	}

	#[test]
	fn tilted_records_turned_and_placed() {
		let records = list(r#"[{"x":1.3,"y":0.2,"z":-0.7,"rotX":15,"rot":30,"rotZ":-20},{"x":2.1,"y":1.1,"z":0.4,"rotX":-40,"rot":170,"rotZ":65}]"#);
		let local = to_root_frame(&records).unwrap();
		assert_eq!(pose(&local[0]), [0.0, 0.2, 0.0, 12.956328, -1.373647, -12.053265]);
		assert_eq!(pose(&local[1]), [0.088967, 1.1, 1.357234, -49.267894, 146.655058, 89.261437]);
		let placed = from_root_frame(&local, &parse(r#"{"x":-4,"y":1,"z":2.5,"rot":-135}"#).unwrap()).unwrap();
		assert_eq!(pose(&placed[0]), [-4.0, 1.0, 2.5, -17.617154, -137.781816, -24.414302]);
		assert_eq!(pose(&placed[1]), [-5.022619, 1.9, 1.6032, 39.273696, -0.185385, 56.861473]);
	}
}
