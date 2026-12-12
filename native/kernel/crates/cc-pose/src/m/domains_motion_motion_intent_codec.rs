//! Port of `src/domains/motion/motion-intent-codec.js` (64 lines at 7ce50923), lane pose-take: the motion layer's
//! intent as a project saves it. IK keys (frame -> track -> key, with THREE quaternions and vectors in memory, plain
//! { x, y, z(, w) } when saved), range pins and their residuals, encoded and decoded with the JSON key order and the
//! optional fields exactly as the JS writes them, since a project saves them. A saved key, pin or residual the Studio
//! cannot read is left out when the layer is read.
use super::motion3_take_edit::js;
use crate::trace::{self, Call, Res, TVal};
use cc_doc::math;

/// `sameMotionIntent(a, b)`: `JSON.stringify(a) === JSON.stringify(b)`.
pub fn same_motion_intent(a: &TVal, b: &TVal) -> bool {
	js::json_same(a, b)
}

/// `emptyMotionLayer(id)`.
pub fn empty_motion_layer(id: &str) -> TVal {
	let empty = || TVal::Arr(Vec::new());
	js::obj(vec![
		("id", TVal::Str(id.into())),
		("take", TVal::Null),
		("fullTake", TVal::Null),
		("ikKeys", empty()),
		("ikPins", empty()),
		("ikPinResiduals", empty()),
		("committedIkEdits", empty()),
		("takeRecipe", TVal::Null),
		("takeVersions", empty()),
	])
}

/// A component of a THREE vector or quaternion, or a plain object's field (`v.x`).
fn comp(v: &TVal, name: &str) -> TVal {
	let i = match name {
		"x" => 0,
		"y" => 1,
		"z" => 2,
		_ => 3,
	};
	match v {
		TVal::V3(a) if i < 3 => TVal::Num(a[i]),
		TVal::V3(_) => TVal::Undef,
		TVal::V4(a) | TVal::Quat(a) => TVal::Num(a[i]),
		_ => v.get(name).clone(),
	}
}
fn key_vector(p: &TVal) -> TVal {
	js::obj(vec![("x", comp(p, "x")), ("y", comp(p, "y")), ("z", comp(p, "z"))])
}
fn key_quaternion(q: &TVal) -> TVal {
	js::obj(vec![("x", comp(q, "x")), ("y", comp(q, "y")), ("z", comp(q, "z")), ("w", comp(q, "w"))])
}
/// `list.map(read)` of a key's list: an engine error where it is not a list, or an item is null or undefined (`p.x`).
fn map_list(list: &TVal, read: fn(&TVal) -> TVal) -> Res<TVal> {
	match list {
		TVal::Arr(a) => a.iter().map(|item| if item.is_nullish() { Err(js::type_error("Cannot read properties of null (reading 'x')")) } else { Ok(read(item)) }).collect::<Res<Vec<_>>>().map(TVal::Arr),
		_ => Err(js::type_error("key.q.map is not a function")),
	}
}
/// The entries of a Map (or of an array of pairs) as (key, value).
fn entries(v: &TVal) -> Vec<(TVal, TVal)> {
	match v {
		TVal::Map(e) => e.clone(),
		TVal::Arr(a) => a.iter().map(|p| (p.at(0).clone(), p.at(1).clone())).collect(),
		_ => Vec::new(),
	}
}
/// `Object.entries(o)`.
fn object_entries(o: &TVal) -> Vec<(String, TVal)> {
	match o {
		TVal::Obj(f) | TVal::Inst(_, f) => f.clone(),
		TVal::Arr(a) => a.iter().enumerate().map(|(i, v)| (i.to_string(), v.clone())).collect(),
		_ => Vec::new(),
	}
}
/// `new Map(pairs)`: a repeated key keeps its first place and takes the last value (SameValueZero keys).
fn new_map(pairs: impl IntoIterator<Item = (TVal, TVal)>) -> TVal {
	let mut out: Vec<(TVal, TVal)> = Vec::new();
	for (k, v) in pairs {
		match out.iter_mut().find(|(x, _)| same_value_zero(x, &k)) {
			Some(e) => e.1 = v,
			None => out.push((k, v)),
		}
	}
	TVal::Map(out)
}
fn same_value_zero(a: &TVal, b: &TVal) -> bool {
	match (a, b) {
		(TVal::Num(x), TVal::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
		_ => a == b,
	}
}

/// The optional fields of a key, in the codec's order, after `q` and `p`.
fn optional_fields(key: &TVal, out: &mut TVal, base_q: Option<TVal>, base_pos: Option<TVal>, chain_p: Option<TVal>) {
	if let Some(v) = base_q {
		js::set(out, "baseQ", v);
	}
	if let Some(v) = base_pos {
		js::set(out, "basePos", v);
	}
	if let Some(v) = chain_p {
		js::set(out, "chainP", v);
	}
	if key.get("keepTranslations").truthy() {
		js::set(out, "keepTranslations", TVal::Bool(true));
	}
	let range = key.get("correctionRange");
	if range.truthy() {
		js::set(out, "correctionRange", js::obj(vec![("start", range.get("start").clone()), ("end", range.get("end").clone())]));
	}
	if !key.get("blend").is_nullish() {
		js::set(out, "blend", key.get("blend").clone());
	}
	if key.get("pin").truthy() {
		js::set(out, "pin", key.get("pin").clone());
	}
	if key.get("fix").truthy() {
		js::set(out, "fix", js::copy(key.get("fix")));
	}
}

fn sort_by_frame(mut rows: Vec<(TVal, TVal)>) -> Vec<(TVal, TVal)> {
	js::sort_by(&mut rows, |(a, _), (b, _)| js::to_number(a) - js::to_number(b));
	rows
}

/// `encodeMotionKeys(keys)`: frame -> (track -> key) as the saved rows [{ frame, tracks: { track: key } }], frames in
/// order (undefined where the JS throws: a key whose quaternions are not a list).
pub fn encode_motion_keys(keys: &TVal) -> TVal {
	try_encode_motion_keys(keys).unwrap_or(TVal::Undef)
}

/// `encodeMotionKeys(keys)`, its throw kept.
pub fn try_encode_motion_keys(keys: &TVal) -> Res<TVal> {
	let mut rows = Vec::new();
	for (frame, tracks) in sort_by_frame(entries(keys)) {
		let mut out_tracks = Vec::new();
		for (track, key) in entries(&tracks) {
			let mut k = TVal::Obj(Vec::new());
			if key.get("q").truthy() {
				js::set(&mut k, "q", map_list(key.get("q"), key_quaternion)?);
			}
			if key.get("p").truthy() {
				js::set(&mut k, "p", key_vector(key.get("p")));
			}
			let base_q = if key.get("baseQ").truthy() { Some(map_list(key.get("baseQ"), key_quaternion)?) } else { None };
			let base_pos = key.get("basePos").truthy().then(|| key_vector(key.get("basePos")));
			let chain_p = if key.get("chainP").truthy() { Some(map_list(key.get("chainP"), key_vector)?) } else { None };
			optional_fields(&key, &mut k, base_q, base_pos, chain_p);
			out_tracks.push((js::text(&track), k));
		}
		rows.push(js::obj(vec![("frame", frame), ("tracks", TVal::Obj(out_tracks))]));
	}
	Ok(TVal::Arr(rows))
}

/// `finite(value, names)`: an object whose named fields are all finite numbers.
fn finite_fields(v: &TVal, names: &[&str]) -> bool {
	js::object(v) && names.iter().all(|n| js::finite(&comp(v, n)))
}
/// `new THREE.Quaternion(x, y, z, w).normalize()`, or None.
fn read_q(v: &TVal) -> Option<TVal> {
	if !finite_fields(v, &["x", "y", "z", "w"]) {
		return None;
	}
	let q = [comp(v, "x").num(), comp(v, "y").num(), comp(v, "z").num(), comp(v, "w").num()];
	let l = math::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
	Some(TVal::Quat(if l == 0.0 {
		[0.0, 0.0, 0.0, 1.0]
	} else {
		let r = 1.0 / l;
		q.map(|x| x * r)
	}))
}
/// `new THREE.Vector3(x, y, z)`, or None.
fn read_p(v: &TVal) -> Option<TVal> {
	finite_fields(v, &["x", "y", "z"]).then(|| TVal::V3([comp(v, "x").num(), comp(v, "y").num(), comp(v, "z").num()]))
}
/// `all(list, read)`: every item read, or None.
fn all(list: &TVal, read: fn(&TVal) -> Option<TVal>) -> Option<TVal> {
	match list {
		TVal::Arr(a) => a.iter().map(read).collect::<Option<Vec<_>>>().map(TVal::Arr),
		_ => None,
	}
}

/// `decodeMotionKeys(rows)`: the saved rows as frame -> (track -> key) with THREE values; rows and keys the Studio
/// cannot read are left out.
/// (An empty Map where the JS throws: saved rows that are neither a list nor null; `try_decode_motion_keys` keeps the
/// throw.)
pub fn decode_motion_keys(rows: &TVal) -> TVal {
	try_decode_motion_keys(rows).unwrap_or(TVal::Map(Vec::new()))
}

/// `decodeMotionKeys(rows)`, its throw kept (`(rows ?? []).filter` of a value that is not a list).
pub fn try_decode_motion_keys(rows: &TVal) -> Res<TVal> {
	if !matches!(rows, TVal::Arr(_) | TVal::Undef | TVal::Null) {
		return Err(js::type_error("(rows ?? []).filter is not a function"));
	}
	let readable = |row: &TVal| js::object(row) && js::finite(row.get("frame")) && js::object(row.get("tracks"));
	let list: &[TVal] = match rows {
		TVal::Arr(a) => a,
		_ => &[],
	};
	Ok(new_map(list.iter().filter(|r| readable(r)).map(|row| {
		let tracks = new_map(object_entries(row.get("tracks")).into_iter().filter(|(_, key)| js::object(key)).map(|(track, key)| {
			let q = if key.get("q").truthy() { all(key.get("q"), read_q).unwrap_or(TVal::Null) } else { TVal::Null };
			let p = if key.get("p").truthy() { read_p(key.get("p")).unwrap_or(TVal::Null) } else { TVal::Null };
			let mut k = js::obj(vec![("q", q), ("p", p)]);
			let base_q = if key.get("baseQ").truthy() { all(key.get("baseQ"), read_q) } else { None };
			let base_pos = if key.get("basePos").truthy() { read_p(key.get("basePos")) } else { None };
			let chain_p = if key.get("chainP").truthy() { all(key.get("chainP"), read_p) } else { None };
			optional_fields(&key, &mut k, base_q, base_pos, chain_p);
			(TVal::Str(track), k)
		}));
		(row.get("frame").clone(), tracks)
	})))
}

/// `cloneRangePin(pin)`: the pin with its own copy of the target (undefined where the JS throws: no target).
pub fn clone_range_pin(pin: &TVal) -> TVal {
	try_clone_range_pin(pin).unwrap_or(TVal::Undef)
}

/// `cloneRangePin(pin)`, its throw kept.
pub fn try_clone_range_pin(pin: &TVal) -> Res<TVal> {
	let target = pin.get("target");
	if target.is_nullish() {
		return Err(js::type_error("Cannot read properties of undefined (reading 'space')"));
	}
	let copy_list = |v: &TVal| match v {
		TVal::Arr(a) => Ok(TVal::Arr(a.clone())),
		_ => Err(js::type_error("not iterable")),
	};
	let target = if target.get("space") == &TVal::Str("world".into()) {
		js::obj(vec![("space", TVal::Str("world".into())), ("position", copy_list(target.get("position"))?)])
	} else {
		js::obj(vec![("space", TVal::Str("object".into())), ("objectId", target.get("objectId").clone()), ("local", copy_list(target.get("local"))?)])
	};
	let mut out = js::copy(pin);
	js::set(&mut out, "target", target);
	Ok(out)
}

fn numbers(list: &TVal, count: usize) -> bool {
	matches!(list, TVal::Arr(a) if a.len() == count && a.iter().all(js::finite))
}
fn readable_pin(pin: &TVal) -> bool {
	let t = pin.get("target");
	js::object(pin)
		&& js::is_str(pin.get("id"))
		&& js::object(t)
		&& if t.get("space") == &TVal::Str("world".into()) { numbers(t.get("position"), 3) } else { js::is_str(t.get("objectId")) && numbers(t.get("local"), 3) }
}
fn readable_residual(row: &TVal) -> bool {
	let TVal::Arr(a) = row else { return false };
	js::is_str(row.at(0))
		&& match row.at(1) {
			TVal::Undef | TVal::Null => true,
			TVal::Arr(e) => e.iter().all(js::object),
			_ => false,
		}
		&& !a.is_empty()
}
/// `listOf(values)`: a Map's values, an array, else none.
fn list_of(v: &TVal) -> Vec<TVal> {
	match v {
		TVal::Map(e) => e.iter().map(|(_, x)| x.clone()).collect(),
		TVal::Arr(a) => a.clone(),
		_ => Vec::new(),
	}
}
/// `entriesOf(values)`: a Map's entries as [key, value] arrays, an array, else none.
fn entries_of(v: &TVal) -> Vec<TVal> {
	match v {
		TVal::Map(e) => e.iter().map(|(k, x)| TVal::Arr(vec![k.clone(), x.clone()])).collect(),
		TVal::Arr(a) => a.clone(),
		_ => Vec::new(),
	}
}

/// `encodeRangePins(pins)` (the pins the Studio can read, each cloned).
pub fn encode_range_pins(pins: &TVal) -> TVal {
	try_encode_range_pins(pins).unwrap_or(TVal::Undef)
}
fn try_encode_range_pins(pins: &TVal) -> Res<TVal> {
	list_of(pins).iter().filter(|p| readable_pin(p)).map(try_clone_range_pin).collect::<Res<Vec<_>>>().map(TVal::Arr)
}

/// `decodeRangePins(rows)`: id -> pin.
pub fn decode_range_pins(rows: &TVal) -> TVal {
	try_decode_range_pins(rows).unwrap_or(TVal::Undef)
}
fn try_decode_range_pins(rows: &TVal) -> Res<TVal> {
	let pins = list_of(rows).iter().filter(|p| readable_pin(p)).map(|p| Ok((p.get("id").clone(), try_clone_range_pin(p)?))).collect::<Res<Vec<_>>>()?;
	Ok(new_map(pins))
}

fn residual_entries(row: &TVal) -> TVal {
	TVal::Arr(js::arr(row.at(1)).iter().map(js::copy).collect())
}

/// `encodeRangePinResiduals(values)`: [[pin id, [entry]]].
pub fn encode_range_pin_residuals(values: &TVal) -> TVal {
	TVal::Arr(entries_of(values).iter().filter(|r| readable_residual(r)).map(|row| TVal::Arr(vec![row.at(0).clone(), residual_entries(row)])).collect())
}

/// `decodeRangePinResiduals(rows)`: pin id -> [entry].
pub fn decode_range_pin_residuals(rows: &TVal) -> TVal {
	new_map(entries_of(rows).iter().filter(|r| readable_residual(r)).map(|row| (row.at(0).clone(), residual_entries(row))))
}

/// `motionKeyStamp(keys)`: a stamp of the live key map's content (frames in order, tracks by name; equal stamps, equal
/// keys): JSON of [frame, [[track, p, q, basePos, baseQ, keepTranslations, chainP, correctionRange]]], each vector and
/// quaternion as its [x, y, z(, w)] (`toArray`), a missing field as null. `keys` is a Map or an array of [frame,
/// tracks] pairs, `tracks` a Map or an array of [track, key] pairs (lane pose-app; the JS sorted the tracks by
/// `localeCompare`, this by code unit).
pub fn motion_key_stamp(keys: &TVal) -> String {
	use super::domains_motion::js as dj;
	let array = |v: &TVal| -> TVal {
		match v {
			TVal::V3(a) => TVal::Arr(a.iter().map(|x| TVal::Num(*x)).collect()),
			TVal::V4(a) | TVal::Quat(a) => TVal::Arr(a.iter().map(|x| TVal::Num(*x)).collect()),
			v if js::object(v) => {
				let names: &[&str] = if v.get("w").is_nullish() { &["x", "y", "z"] } else { &["x", "y", "z", "w"] };
				TVal::Arr(names.iter().map(|n| v.get(n).clone()).collect())
			}
			_ => TVal::Undef,
		}
	};
	let opt = |v: &TVal| if v.is_nullish() { TVal::Undef } else { array(v) };
	let list = |v: &TVal| match v {
		TVal::Arr(a) => TVal::Arr(a.iter().map(array).collect()),
		_ => TVal::Undef,
	};
	let mut frames = sort_by_frame(entries(keys));
	let mut out = Vec::new();
	for (frame, tracks) in frames.drain(..) {
		let mut rows = entries(&tracks);
		rows.sort_by(|(a, _), (b, _)| js::text(a).cmp(&js::text(b)));
		let rows = rows
			.into_iter()
			.map(|(id, k)| TVal::Arr(vec![id, opt(k.get("p")), list(k.get("q")), opt(k.get("basePos")), list(k.get("baseQ")), k.get("keepTranslations").clone(), list(k.get("chainP")), k.get("correctionRange").clone()]))
			.collect();
		out.push(TVal::Arr(vec![frame, TVal::Arr(rows)]));
	}
	dj::stringify(&TVal::Arr(out))
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("sameMotionIntent", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(same_motion_intent(c.arg(0), c.arg(1)))) }),
	("emptyMotionLayer", |c: &mut Call| -> Res<TVal> { Ok(empty_motion_layer(trace::string(c.arg(0)))) }),
	("encodeMotionKeys", |c: &mut Call| -> Res<TVal> { try_encode_motion_keys(c.arg(0)) }),
	("decodeMotionKeys", |c: &mut Call| -> Res<TVal> { try_decode_motion_keys(c.arg(0)) }),
	("cloneRangePin", |c: &mut Call| -> Res<TVal> { try_clone_range_pin(c.arg(0)) }),
	("encodeRangePins", |c: &mut Call| -> Res<TVal> { try_encode_range_pins(c.arg(0)) }),
	("decodeRangePins", |c: &mut Call| -> Res<TVal> { try_decode_range_pins(c.arg(0)) }),
	("encodeRangePinResiduals", |c: &mut Call| -> Res<TVal> { Ok(encode_range_pin_residuals(c.arg(0))) }),
	("decodeRangePinResiduals", |c: &mut Call| -> Res<TVal> { Ok(decode_range_pin_residuals(c.arg(0))) }),
];

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json;

	/// A decoded Map as [[key, value]] pairs, THREE values as plain { x, y, z(, w) } (how codec-cases.mjs writes them).
	fn flat(v: &TVal) -> TVal {
		match v {
			TVal::Map(e) => TVal::Arr(e.iter().map(|(k, x)| TVal::Arr(vec![k.clone(), flat(x)])).collect()),
			TVal::Quat(_) | TVal::V4(_) => key_quaternion(v),
			TVal::V3(_) => key_vector(v),
			TVal::Arr(a) => TVal::Arr(a.iter().map(flat).collect()),
			TVal::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), flat(x))).collect()),
			other => other.clone(),
		}
	}

	/// decode and encode of saved key rows, range pins and residuals with every optional field and with fields the
	/// Studio cannot read, against the JS's answers (made by the review's codec-cases.mjs):
	///   CC_POSE_CODEC_CASES=<codec-cases.json> cargo test -j 2 -p cc-pose --lib codec_cases -- --nocapture
	#[test]
	fn codec_cases() {
		let Some(path) = std::env::var_os("CC_POSE_CODEC_CASES") else { return };
		let cases = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let (mut same, mut differ) = (0, Vec::new());
		let mut kinds: Vec<(String, usize)> = Vec::new();
		for (i, c) in cases.as_arr().unwrap().iter().enumerate() {
			let g = |k: &str| js::from_case(c.get(k).unwrap());
			let (rows, pins, residuals) = (g("rows"), g("pins"), g("residuals"));
			let decoded = decode_motion_keys(&rows);
			let input: Vec<(TVal, TVal)> = js::arr(&rows)
				.iter()
				.filter(|r| r.truthy() && js::object(r) && r.get("tracks").truthy() && js::object(r.get("tracks")))
				.map(|r| (r.get("frame").clone(), new_map(object_entries(r.get("tracks")).into_iter().filter(|(_, k)| k.truthy() && js::object(k)).map(|(t, k)| (TVal::Str(t), k)))))
				.collect();
			let got: Vec<(&str, Res<TVal>)> = vec![
				("decoded", try_decode_motion_keys(&rows).map(|d| flat(&d))),
				("again", try_encode_motion_keys(&decoded)),
				("encodedRows", try_encode_motion_keys(&new_map(input))),
				("pinsOut", try_encode_range_pins(&pins)),
				("pinsIn", try_decode_range_pins(&pins).map(|m| flat(&m))),
				("resOut", Ok(encode_range_pin_residuals(&residuals))),
				("resIn", Ok(flat(&decode_range_pin_residuals(&residuals)))),
			];
			for (k, v) in got {
				let want = g(k);
				if want.is_nullish() {
					continue;
				}
				let ok = match (&v, want.get("thrown").is_nullish()) {
					(Err(_), false) => true,
					(Ok(v), true) => crate::trace::same(want.get("ret"), v).is_none(),
					_ => false,
				};
				if ok {
					same += 1;
				} else {
					match kinds.iter_mut().find(|(n, _)| n == k) {
						Some(e) => e.1 += 1,
						None => kinds.push((k.to_string(), 1)),
					}
					differ.push(format!("case {i} {k}: want {:?} got {v:?}", want));
				}
			}
		}
		println!("codec cases: {same} same, {} differ {kinds:?}", differ.len());
		for d in differ.iter().take(8) {
			println!("  {}", d.chars().take(400).collect::<String>());
		}
		assert!(differ.is_empty());
	}
}
