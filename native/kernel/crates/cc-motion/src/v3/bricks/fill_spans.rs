//! Port of src/motion3/bricks/fill-spans.js: contact and flight classes for the fill route. A gap keeps the compiler's
//! curve only under a checks.clearance span (check_span); hand plants and flights go through the model. limbContact and
//! floorAnkle are the shared classifiers:
//!   contact: a hand on an anchor or a goal / checks.contacts naming a hand, or a foot off the floor (on a support)
//!   flight:  both feet more than 5 cm above the take's lowest authored ankle for 4+ frames
use super::{finite, kset, num, Baked};
use cc_doc::Value;

const LIFT: f64 = 0.05;
pub const FLIGHT_MIN: f64 = 4.0;

fn has_any(text: &str, words: &[&str]) -> bool {
	words.iter().any(|w| text.contains(w))
}

/// `limbContact(refs, [a, b], baked, floor)`: whether a goal or contacts check names a limb in contact over [a, b]: any
/// hand, or a foot that is off the floor there (more than 5 cm above the take's floor ankle). `refs` is the value the JS
/// stringifies (`refs ?? ""`).
pub fn limb_contact(refs: Option<&Value>, a: f64, b: f64, baked: &Baked, floor: Option<f64>) -> bool {
	let text = match refs {
		None | Some(Value::Null) => "\"\"".to_string(),
		Some(v) => v.to_json(),
	}
	.to_lowercase();
	if has_any(&text, &["hand", "wrist", "finger", "thumb", "index", "palm"]) {
		return true;
	}
	let Some(floor) = floor else { return false };
	if !has_any(&text, &["foot", "toe", "ankle"]) {
		return false;
	}
	let (left, right) = (text.contains("left"), text.contains("right"));
	let sides: &[&str] = if left && !right {
		&["foot_l"]
	} else if right && !left {
		&["foot_r"]
	} else {
		&["foot_l", "foot_r"]
	};
	let mut f = a.max(0.0);
	while f <= b {
		if sides.iter().any(|ch| baked.c(ch, f, 1).is_some_and(|y| y > floor + LIFT)) {
			return true;
		}
		f += 1.0;
	}
	false
}

fn range_of(at: Option<&Value>, frames: f64) -> (f64, f64) {
	match at {
		Some(Value::Arr(a)) => (a.first().map(num).unwrap_or(f64::NAN), a.get(1).map(num).unwrap_or(f64::NAN)),
		Some(Value::Num(n)) if n.is_finite() => (*n, *n),
		_ => (0.0, frames - 1.0),
	}
}

/// A span covers a gap when it overlaps its inside; a one-frame contact on a key frame touches both gaps beside it.
fn touches((a, b): (f64, f64), fa: f64, fb: f64) -> bool {
	if a == b {
		a >= fa && a <= fb
	} else {
		a < fb && b > fa
	}
}

/// `floorAnkle(keys)`: the ankle height of a foot on the floor in this take: the lowest foot target any authored key
/// sets.
pub fn floor_ankle(keys: &[Value]) -> Option<f64> {
	let mut low: Option<f64> = None;
	for k in keys {
		for ch in ["foot_l", "foot_r"] {
			if let Some(y) = finite(kset(k, ch).and_then(|v| v.as_arr()).and_then(|a| a.get(1))) {
				low = Some(low.map_or(y, |l: f64| l.min(y)));
			}
		}
	}
	low
}

/// `spanReason(spec, keys, baked, fa, fb)`: why gap fa-fb stays the compiler's ("check_span"), or None.
pub fn span_reason(spec: &Value, _keys: &[Value], _baked: &Baked, fa: f64, fb: f64) -> Option<&'static str> {
	let frames = finite(spec.get("frames")).unwrap_or(fb + 1.0);
	// a span is a clearance check with its own frames, under half the take; one over the whole take is a guard
	for check in spec.get("checks").and_then(|c| c.get("clearance")).and_then(Value::as_arr).unwrap_or(&[]) {
		let at = check.get("frames");
		if !matches!(at, Some(Value::Arr(_))) && finite(at).is_none() {
			continue;
		}
		let span = range_of(at, frames);
		if span.1 - span.0 + 1.0 <= frames / 2.0 && touches(span, fa, fb) {
			return Some("check_span");
		}
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn classifies_as_the_js_does() {
		let baked = parse(r#"{"foot_l":[[0,0.09,0],[0,0.3,0]],"foot_r":[[0,0.09,0],[0,0.09,0]]}"#).unwrap();
		let b = Baked(&baked);
		assert!(limb_contact(Some(&parse(r#"["LeftHand",null,null]"#).unwrap()), 0.0, 1.0, &b, None));
		assert!(limb_contact(Some(&parse(r#"["left foot",null,null]"#).unwrap()), 0.0, 1.0, &b, Some(0.087)));
		assert!(!limb_contact(Some(&parse(r#"["right foot",null,null]"#).unwrap()), 0.0, 1.0, &b, Some(0.087)));
		assert!(!limb_contact(None, 0.0, 1.0, &b, Some(0.087)));
		let keys = parse(r#"[{"f":0,"set":{"foot_l":[0,0.1,0],"foot_r":[0,0.087,0]}},{"f":9,"set":{"yaw":3}}]"#).unwrap();
		assert_eq!(floor_ankle(keys.as_arr().unwrap()), Some(0.087));
		assert_eq!(floor_ankle(&[]), None);
		let spec = parse(r#"{"frames":100,"checks":{"clearance":[{"frames":[10,20]},{"frames":[0,99]}]}}"#).unwrap();
		assert_eq!(span_reason(&spec, &[], &b, 0.0, 12.0), Some("check_span"));
		assert_eq!(span_reason(&spec, &[], &b, 20.0, 40.0), None);
		assert_eq!(span_reason(&parse(r#"{"checks":{"clearance":[{"frames":30}]}}"#).unwrap(), &[], &b, 30.0, 60.0), Some("check_span"));
	}

	#[test]
	fn span_cases_as_the_js_test_had_them() {
		let empty = parse("{}").unwrap();
		let b = Baked(&empty);
		assert_eq!(span_reason(&parse(r#"{"frames":100,"goals":[{"name":"feet still","still":"joint:LeftFoot","at":[60,96]}]}"#).unwrap(), &[], &b, 60.0, 72.0), None);
		assert_eq!(span_reason(&parse(r#"{"frames":100,"goals":[{"near":["joint:LeftHand","object:wall"],"at":[18,30]}]}"#).unwrap(), &[], &b, 18.0, 30.0), None);
		assert_eq!(span_reason(&parse(r#"{"frames":100,"checks":{"clearance":[{"part":"hips","object":"wall","min":0.05,"frames":[20,26]}]}}"#).unwrap(), &[], &b, 18.0, 30.0), Some("check_span"));
		assert_eq!(span_reason(&parse(r#"{"frames":100,"checks":{"clearance":[{"part":"hips","object":"wall","min":0.05}]}}"#).unwrap(), &[], &b, 18.0, 30.0), None);
		assert_eq!(span_reason(&parse(r#"{"frames":100,"checks":{"clearance":[{"part":"hips","object":"wall","min":0.05,"frames":[0,99]}]}}"#).unwrap(), &[], &b, 18.0, 30.0), None);
	}
}
