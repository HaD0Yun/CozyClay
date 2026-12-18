//! src/motion3/compiler/validate-mend.js: slips the validator corrects instead of refusing the whole spec (#1126),
//! when the spec has one reading; each one is a "corrected: ..." note:
//!   a knee pole that points backward is mirrored forward on an upright body, left out on a body turned past upright;
//!   an agent key 1..3 frames past the last frame goes on the last frame (refused as before where it would merge with
//!   one there, or when an object key, grab or release lies past the end too);
//!   an anchor named <name>_l / <name>_r is <name>_left / <name>_right, with every ref, fit, appear and weight channel.
use super::compile::{entries, truthy};
use super::pose::tilt_frame;
use super::validate_common::{is_integer, is_plain, keys_of, merge_problems, text};
use super::vocab::{fmt, is_vec3};
use crate::js::JsVal;
use crate::math as jm;

const PAST: f64 = 2.0;
fn name_of(key: &JsVal, i: usize) -> String {
	let src = key.get("src");
	if truthy(src) {
		let s = text(src);
		if s.starts_with("keys[") {
			s
		} else {
			format!("{s} key")
		}
	} else {
		format!("keys[{i}]")
	}
}
fn own(key: &JsVal) -> bool {
	let src = key.get("src");
	!truthy(src) || text(src).starts_with("keys[")
}
fn finite(v: &JsVal) -> f64 {
	v.num().filter(|x| x.is_finite()).unwrap_or(0.0)
}

/// The object's fields, mutable (None for anything that is no plain object).
pub fn fields_mut(v: &mut JsVal) -> Option<&mut Vec<(String, JsVal)>> {
	match v {
		JsVal::Obj(f) => Some(&mut **f),
		_ => None,
	}
}
pub fn field_mut<'a>(v: &'a mut JsVal, k: &str) -> Option<&'a mut JsVal> {
	fields_mut(v)?.iter_mut().find(|(n, _)| n == k).map(|(_, x)| x)
}
/// v[k] = x on a plain object (kept in place when it is there).
pub fn set_field(v: &mut JsVal, k: &str, x: JsVal) {
	if let Some(f) = fields_mut(v) {
		match f.iter_mut().find(|(n, _)| n == k) {
			Some(slot) => slot.1 = x,
			None => f.push((k.to_string(), x)),
		}
	}
}
fn items_mut(v: &mut JsVal) -> Option<&mut Vec<JsVal>> {
	match v {
		JsVal::Arr(a) => Some(&mut **a),
		_ => None,
	}
}

fn mend_knees(spec: &mut JsVal, notes: &mut Vec<String>) {
	let n = spec.get("keys").arr().map(|a| a.len()).unwrap_or(0);
	for i in 0..n {
		for ch in ["knee_l", "knee_r"] {
			let keys = spec.get("keys").arr().unwrap().to_vec();
			let key = &keys[i];
			let v = key.get("set").get(ch).clone();
			if !is_vec3(&v) {
				continue;
			}
			let [x, y, z] = v.v3().unwrap();
			if !(z < -0.7 * jm::hypot3(x, y, z)) {
				continue;
			}
			// stateAt(keys.filter(plain), key.f): the pitch and roll keyed at or before it
			let f = key.get("f").num().unwrap_or(f64::NAN);
			let mut sorted: Vec<&JsVal> = keys.iter().filter(|k| is_plain(k)).collect();
			sorted.sort_by(|a, b| (a.get("f").num().unwrap_or(f64::NAN) - b.get("f").num().unwrap_or(f64::NAN)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
			let (mut pitch, mut roll) = (JsVal::Undef, JsVal::Undef);
			for k in sorted {
				if k.get("f").num().is_some_and(|kf| kf <= f) {
					for (name, val) in entries(k.get("set")) {
						if name == "pitch" {
							pitch = val;
						} else if name == "roll" {
							roll = val;
						}
					}
				}
			}
			let said = format!("corrected: {} (f{}) {ch} = {} points backward (knees bend toward +z)", name_of(key, i), text(key.get("f")), fmt(&v));
			let keys_mut = field_mut(spec, "keys").and_then(items_mut).unwrap();
			let key = &mut keys_mut[i];
			if tilt_frame(0.0, finite(&pitch), finite(&roll)).is_some() {
				if let Some(set) = field_mut(key, "set").and_then(fields_mut) {
					set.retain(|(n, _)| n != ch);
				}
				if let Some(step) = field_mut(key, "step").and_then(items_mut) {
					step.retain(|s| s.str() != Some(ch));
				}
				notes.push(format!("{said} on a body turned past upright, where a pole turns with the body: left out, so the knee follows the poles keyed around it"));
			} else {
				let mirrored = JsVal::from_v3([x, y, -z]);
				let shown = fmt(&mirrored);
				if let Some(set) = field_mut(key, "set") {
					set_field(set, ch, mirrored);
				}
				notes.push(format!("{said}: mirrored forward to {shown}"));
			}
		}
	}
}

fn clamp_last_keys(spec: &mut JsVal, notes: &mut Vec<String>) {
	let frames = spec.get("frames").clone();
	if !is_integer(&frames) || frames.num().unwrap() < 1.0 {
		return;
	}
	let frames = frames.num().unwrap();
	let last = frames - 1.0;
	let keys = spec.get("keys").arr().unwrap_or(&[]).to_vec();
	let usable = |k: &JsVal| is_plain(k) && is_plain(k.get("set")) && own(k);
	let mut past: Vec<usize> = (0..keys.len()).filter(|&i| usable(&keys[i]) && is_integer(keys[i].get("f")) && { let f = keys[i].get("f").num().unwrap(); f > last && f <= last + 1.0 + PAST }).collect();
	let objs = if is_plain(spec.get("objects")) { entries(spec.get("objects")) } else { Vec::new() };
	let object_frames: Vec<JsVal> = objs
		.iter()
		.flat_map(|(_, o)| {
			if !is_plain(o) {
				return Vec::new();
			}
			let mut v = vec![o.get("grab").clone(), o.get("release").clone()];
			if let Some(ks) = o.get("keys").arr() {
				v.extend(ks.iter().map(|k| k.get("f").clone()));
			}
			v
		})
		.collect();
	if past.is_empty() || object_frames.iter().any(|f| f.num().is_some_and(|x| x.is_finite() && x > last)) {
		return;
	}
	let mut taken: Vec<String> = Vec::new();
	for k in &keys {
		if usable(k) && k.get("f").num() == Some(last) {
			for c in keys_of(k.get("set")) {
				if !taken.contains(&c) {
					taken.push(c);
				}
			}
		}
	}
	past.sort_by(|a, b| (keys[*a].get("f").num().unwrap() - keys[*b].get("f").num().unwrap()).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	for i in past {
		let k = &keys[i];
		let channels = keys_of(k.get("set"));
		if channels.iter().any(|c| taken.contains(c)) {
			continue;
		}
		taken.extend(channels);
		notes.push(format!("corrected: {}.f = {} -> {}, the last frame (spec.frames {} runs 0..{})", name_of(k, i), text(k.get("f")), jm::num_str(last), jm::num_str(frames), jm::num_str(last)));
		let keys_mut = field_mut(spec, "keys").and_then(items_mut).unwrap();
		set_field(&mut keys_mut[i], "f", JsVal::Num(last));
	}
}

/// value with every anchor:<from> ref, anchor: <from> field and w_<from>_l / _r channel renamed to `to`.
fn rename_refs(value: &JsVal, from: &str, to: &str) -> JsVal {
	let s_of = |s: &str| -> String {
		if s == format!("anchor:{from}") {
			return format!("anchor:{to}");
		}
		// /^w_<from>_([lr])$/
		if let Some(rest) = s.strip_prefix("w_").and_then(|r| r.strip_prefix(from)) {
			if rest == "_l" || rest == "_r" {
				return format!("w_{to}{rest}");
			}
		}
		s.to_string()
	};
	match value {
		JsVal::Str(s) => JsVal::Str(s_of(s)),
		JsVal::Arr(a) => JsVal::array(a.iter().map(|x| rename_refs(x, from, to)).collect()),
		JsVal::Obj(f) => JsVal::object(f.iter().map(|(k, x)| (s_of(k), if k == "anchor" && x.str() == Some(from) { JsVal::Str(to.into()) } else { rename_refs(x, from, to) })).collect()),
		other => other.clone(),
	}
}

fn rename_sided_anchors(spec: &mut JsVal, notes: &mut Vec<String>) {
	if !is_plain(spec.get("anchors")) {
		return;
	}
	let names = keys_of(spec.get("anchors"));
	let mut plan: Vec<(String, String)> = Vec::new();
	for name in names.iter().filter(|n| n.ends_with("_l") || n.ends_with("_r")) {
		let to = format!("{}_{}", &name[..name.len() - 2], if name.ends_with("_l") { "left" } else { "right" });
		if !names.contains(&to) && !plan.iter().any(|(_, t)| *t == to) {
			plan.push((name.clone(), to));
		}
	}
	for (from, to) in plan {
		for field in keys_of(spec) {
			if field != "anchors" {
				let v = rename_refs(spec.get(&field), &from, &to);
				set_field(spec, &field, v);
			}
		}
		let anchors = JsVal::object(entries(spec.get("anchors")).into_iter().map(|(n, a)| (if n == from { to.clone() } else { n }, a)).collect());
		set_field(spec, "anchors", anchors);
		notes.push(format!("corrected: anchors.{from} -> anchors.{to}, and every ref to it (an anchor name may not end in _l or _r; the side goes on its weight channel, w_{to}_l / w_{to}_r)"));
	}
}

/// mendSpec(spec, notes): the corrections above, in place on spec; notes gets one line per correction.
pub fn mend_spec(spec: &mut JsVal, notes: &mut Vec<String>) {
	if !is_plain(spec) {
		return;
	}
	let mut said = Vec::new();
	// keys past the end move to the last frame first, so a knee is mended on the pose that frame really has
	clamp_last_keys(spec, &mut said);
	mend_knees(spec, &mut said);
	rename_sided_anchors(spec, &mut said);
	for line in merge_problems(&said) {
		if !notes.contains(&line) {
			notes.push(line);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn mends() {
		let mut spec = crate::js::parse(r#"{"frames":10,"keys":[{"f":0,"set":{"knee_l":[0,0,-1]}},{"f":11,"set":{"yaw":5}}],"anchors":{"cup_l":{"kind":"world","p":[0,1,0]}},"fits":[{"side":"l","anchor":"cup_l"}]}"#).unwrap();
		let mut notes = Vec::new();
		mend_spec(&mut spec, &mut notes);
		assert_eq!(notes[0], "corrected: keys[1].f = 11 -> 9, the last frame (spec.frames 10 runs 0..9)");
		assert_eq!(notes[1], "corrected: keys[0] (f0) knee_l = [0,0,-1] points backward (knees bend toward +z): mirrored forward to [0,0,1]");
		assert!(notes[2].starts_with("corrected: anchors.cup_l -> anchors.cup_left"));
		assert_eq!(spec.get("fits").get("0").get("anchor").str(), Some("cup_left"));
		assert_eq!(spec.get("keys").get("1").get("f").num(), Some(9.0));
	}
}
