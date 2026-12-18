//! Port of `src/motion/placement-keys.js` (26 lines at 7ce50923), lane pose-rig: pose-mode placement keys, where the
//! whole character stands (world x, z) and faces (yaw, degrees) at a keyed frame. They ride the IK keys as the track
//! "placement", whose p is { x, y: yaw, z }; between keys the character travels in a straight line and turns the short
//! way round; before the first key and after the last it holds.
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::json::Value;

pub const PLACEMENT_TRACK: &str = "placement";

/// A placement: world x and z, and the yaw in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
	pub x: f64,
	pub z: f64,
	pub rot: f64,
}

/// A placement key row: its frame and placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacementRow {
	pub frame: f64,
	pub at: Placement,
}

/// `placementTrackKey({ x, z, rot })`: the track key character.setIkKey takes ({ p: { x, y: rot, z } }).
pub fn placement_track_key_typed(p: Placement) -> TrackKey {
	TrackKey { p: Some([p.x, p.rot, p.z]), ..TrackKey::default() }
}

/// `placementRows(ikKeys)`: the placement keys of the motion store's JSON IK keys ([{ frame, tracks }]), in frame
/// order (Array.prototype.sort with `a.frame - b.frame`).
pub fn placement_rows_json(ik_keys: &Value) -> Vec<PlacementRow> {
	placement_rows_raw(ik_keys).iter().map(|r| PlacementRow { frame: to_number(r[0].as_ref()), at: Placement { x: to_number(r[1].as_ref()), z: to_number(r[2].as_ref()), rot: to_number(r[3].as_ref()) } }).collect()
}

/// The rows as the JS writes them: frame, x, z, rot as the key holds them (None: undefined).
fn placement_rows_raw(ik_keys: &Value) -> Vec<[Option<Value>; 4]> {
	let mut rows: Vec<[Option<Value>; 4]> = ik_keys
		.as_arr()
		.unwrap_or(&[])
		.iter()
		.filter_map(|row| {
			let p = row.get("tracks")?.get(PLACEMENT_TRACK)?.get("p")?;
			if !truthy(p) {
				return None;
			}
			Some([row.get("frame").cloned(), p.get("x").cloned(), p.get("z").cloned(), p.get("y").cloned()])
		})
		.collect();
	js_sort(&mut rows, |a, b| to_number(a[0].as_ref()) - to_number(b[0].as_ref()));
	rows
}

/// JS truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
	match v {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Num(n) => *n != 0.0 && !n.is_nan(),
		Value::Str(s) => !s.is_empty(),
		_ => true,
	}
}

/// JS ToNumber of a JSON value (None: undefined).
fn to_number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Num(n)) => *n,
		Some(Value::Str(s)) => {
			let s = s.trim();
			let radix = |p: &str, r: u32| s.strip_prefix(p).or_else(|| s.strip_prefix(&p.to_uppercase())).map(|d| u64::from_str_radix(d, r).map(|x| x as f64).unwrap_or(f64::NAN));
			if s.is_empty() {
				0.0
			} else if let Some(n) = radix("0x", 16).or_else(|| radix("0o", 8)).or_else(|| radix("0b", 2)) {
				n
			} else {
				match s.trim_start_matches(['+', '-']) {
					"Infinity" => if s.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY },
					d if !d.is_empty() && d.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-')) => s.parse().unwrap_or(f64::NAN),
					_ => f64::NAN,
				}
			}
		}
		Some(_) => f64::NAN,
	}
}

/// Array.prototype.sort as V8 runs it on fewer than 64 elements (one run: the leading run, reversed when strictly
/// descending, then a binary insertion sort), with the comparator's NaN read as 0. A comparator that orders
/// consistently gives the stable sort at any length; one that does not (frames that are not numbers) gives V8's order
/// below 64 rows. It never panics.
fn js_sort<T>(a: &mut [T], cmp: impl Fn(&T, &T) -> f64) {
	let n = a.len();
	if n < 2 {
		return;
	}
	let order = |x: &T, y: &T| {
		let v = cmp(x, y);
		if v.is_nan() {
			0.0
		} else {
			v
		}
	};
	// CountAndMakeRun
	let mut run = 2;
	let descending = order(&a[1], &a[0]) < 0.0;
	while run < n {
		let o = order(&a[run], &a[run - 1]);
		if (descending && o >= 0.0) || (!descending && o < 0.0) {
			break;
		}
		run += 1;
	}
	if descending {
		a[..run].reverse();
	}
	// BinaryInsertionSort
	for start in run..n {
		let (mut left, mut right) = (0, start);
		while left < right {
			let mid = left + ((right - left) >> 1);
			if order(&a[start], &a[mid]) < 0.0 {
				right = mid;
			} else {
				left = mid + 1;
			}
		}
		a[left..=start].rotate_right(1);
	}
}

/// JS `((deg % 360) + 540) % 360 - 180`.
fn wrap(deg: f64) -> f64 {
	((deg % 360.0) + 540.0) % 360.0 - 180.0
}

/// `samplePlacement(rows, frame)`: the placement at `frame` (fractional frames too), or None without keys.
pub fn sample_placement_typed(rows: &[PlacementRow], frame: f64) -> Option<Placement> {
	if rows.is_empty() {
		return None;
	}
	let next = rows.iter().position(|row| row.frame >= frame);
	match next {
		Some(0) => return Some(rows[0].at),
		_ if rows.len() == 1 => return Some(rows[0].at),
		None => return Some(rows[rows.len() - 1].at),
		_ => {}
	}
	let next = next.unwrap();
	let (a, b) = (rows[next - 1], rows[next]);
	let t = (frame - a.frame) / (b.frame - a.frame);
	Some(Placement { x: a.at.x + (b.at.x - a.at.x) * t, z: a.at.z + (b.at.z - a.at.z) * t, rot: a.at.rot + wrap(b.at.rot - a.at.rot) * t })
}

// ---- JS values ----

fn row_tval(r: &[Option<Value>; 4]) -> TVal {
	let raw = |v: &Option<Value>| v.as_ref().map(tval_of_json).unwrap_or(TVal::Undef);
	TVal::Obj(vec![("frame".into(), raw(&r[0])), ("x".into(), raw(&r[1])), ("z".into(), raw(&r[2])), ("rot".into(), raw(&r[3]))])
}
fn tval_of_json(v: &Value) -> TVal {
	super::motion3_compiler_skeleton::tval_of_json(v)
}
fn placement_tval(p: Placement) -> TVal {
	TVal::Obj(vec![("x".into(), TVal::Num(p.x)), ("z".into(), TVal::Num(p.z)), ("rot".into(), TVal::Num(p.rot))])
}

/// A JS value as JSON (numbers, words, arrays, plain objects; anything else null).
fn json_of(v: &TVal) -> Value {
	match v {
		TVal::Bool(b) => Value::Bool(*b),
		TVal::Num(n) => Value::Num(*n),
		TVal::Str(s) => Value::Str(s.clone()),
		TVal::Arr(a) => Value::Arr(a.iter().map(json_of).collect()),
		TVal::Obj(f) => Value::Obj(f.iter().filter(|(_, x)| !matches!(x, TVal::Undef)).map(|(k, x)| (k.clone(), json_of(x))).collect()),
		_ => Value::Null,
	}
}

/// `placementRows` (motion/placement-keys.js).
pub fn placement_rows(ik_keys: &TVal) -> TVal {
	let keys = if matches!(ik_keys, TVal::Undef) { Value::Arr(Vec::new()) } else { json_of(ik_keys) };
	TVal::Arr(placement_rows_raw(&keys).iter().map(row_tval).collect())
}

/// `samplePlacement` (motion/placement-keys.js).
pub fn sample_placement(rows: &TVal, frame: f64) -> TVal {
	let rows: Vec<PlacementRow> = match rows {
		TVal::Arr(a) => a.iter().map(|r| PlacementRow { frame: r.get("frame").num(), at: Placement { x: r.get("x").num(), z: r.get("z").num(), rot: r.get("rot").num() } }).collect(),
		_ => Vec::new(),
	};
	sample_placement_typed(&rows, frame).map(placement_tval).unwrap_or(TVal::Null)
}

/// `placementTrackKey` (motion/placement-keys.js).
pub fn placement_track_key(arg0: &TVal) -> TVal {
	let p = Placement { x: arg0.get("x").num(), z: arg0.get("z").num(), rot: arg0.get("rot").num() };
	let k = placement_track_key_typed(p).p.unwrap();
	TVal::Obj(vec![("p".into(), TVal::Obj(vec![("x".into(), TVal::Num(k[0])), ("y".into(), TVal::Num(k[1])), ("z".into(), TVal::Num(k[2]))]))])
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("placementRows", |c: &mut Call| -> Res<TVal> { Ok(placement_rows(c.arg(0))) }),
	("samplePlacement", |c: &mut Call| -> Res<TVal> { Ok(sample_placement(c.arg(0), trace::num(c.arg(1)))) }),
	("placementTrackKey", |c: &mut Call| -> Res<TVal> { Ok(placement_track_key(c.arg(0))) }),
];

#[cfg(test)]
mod tests {
	use super::*;

	/// Between two keys: a straight line and the short way round (350 to 10 degrees turns +20, not -340).
	#[test]
	fn short_way_round() {
		let rows = [PlacementRow { frame: 0.0, at: Placement { x: 0.0, z: 0.0, rot: 350.0 } }, PlacementRow { frame: 10.0, at: Placement { x: 1.0, z: 2.0, rot: 10.0 } }];
		let p = sample_placement_typed(&rows, 5.0).unwrap();
		assert_eq!((p.x, p.z, p.rot), (0.5, 1.0, 360.0));
		assert_eq!(sample_placement_typed(&rows, -3.0).unwrap().rot, 350.0);
		assert_eq!(sample_placement_typed(&rows, 30.0).unwrap().x, 1.0);
		assert!(sample_placement_typed(&[], 1.0).is_none());
	}
}
