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
/// order (a stable sort, as Array.prototype.sort).
pub fn placement_rows_json(ik_keys: &Value) -> Vec<PlacementRow> {
	let mut rows: Vec<PlacementRow> = ik_keys
		.as_arr()
		.unwrap_or(&[])
		.iter()
		.filter_map(|row| {
			let p = row.get("tracks")?.get(PLACEMENT_TRACK)?.get("p")?;
			if p.is_null() || p.as_bool() == Some(false) {
				return None;
			}
			let n = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
			Some(PlacementRow { frame: row.get("frame").and_then(Value::as_f64).unwrap_or(f64::NAN), at: Placement { x: n("x"), z: n("z"), rot: n("y") } })
		})
		.collect();
	rows.sort_by(|a, b| (a.frame - b.frame).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	rows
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

fn row_tval(r: &PlacementRow) -> TVal {
	TVal::Obj(vec![("frame".into(), TVal::Num(r.frame)), ("x".into(), TVal::Num(r.at.x)), ("z".into(), TVal::Num(r.at.z)), ("rot".into(), TVal::Num(r.at.rot))])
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
	TVal::Arr(placement_rows_json(&keys).iter().map(row_tval).collect())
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
