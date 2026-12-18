//! Port of `src/motion/physics-review.js` (118 lines at 7ce50923), lane pose-drag: only the IK key copy and stamp
//! pose editing reaches (copyPhysicsKeys, physicsKeyStamp). The contact measurement (createSupportSampler,
//! supportIntervals, physicsMetrics) belongs to the agent's motion facts (another group, PORT-pose.md, not ported).
use crate::trace::{self, Call, Res, TVal};
use cc_doc::json::Value;

/// `copyPhysicsKeys(keys)`: a deep copy of an IK key map (frame -> Map(track -> key)): q and p always present (null
/// when absent), baseQ, basePos, chainP and correctionRange copied when set, every other field kept as it is.
pub fn copy_physics_keys(keys: &TVal) -> TVal {
	let TVal::Map(frames) = keys else { return TVal::Map(Vec::new()) };
	TVal::Map(
		frames
			.iter()
			.map(|(f, entries)| {
				let copied = match entries {
					TVal::Map(e) => e.iter().map(|(id, k)| (id.clone(), copy_key(k))).collect(),
					_ => Vec::new(),
				};
				(f.clone(), TVal::Map(copied))
			})
			.collect(),
	)
}

fn copy_key(k: &TVal) -> TVal {
	// `{ ...k, q: k.q?.map(clone) ?? null, p: k.p?.clone() ?? null, ... }`: a spread keeps k's own fields in order and
	// the named ones overwrite in place (or are appended); a copied value is the same value here
	let mut fields: Vec<(String, TVal)> = match k {
		TVal::Obj(f) | TVal::Inst(_, f) => f.clone(),
		_ => Vec::new(),
	};
	let mut put = |key: &str, v: TVal| {
		if let Some(slot) = fields.iter_mut().find(|(n, _)| n == key) {
			slot.1 = v;
		} else {
			fields.push((key.to_string(), v));
		}
	};
	put("q", if k.get("q").is_nullish() { TVal::Null } else { k.get("q").clone() });
	put("p", if k.get("p").is_nullish() { TVal::Null } else { k.get("p").clone() });
	for key in ["baseQ", "basePos", "chainP", "correctionRange"] {
		if k.get(key).truthy() {
			put(key, k.get(key).clone());
		}
	}
	TVal::Obj(fields)
}

fn arr(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

/// `x?.toArray()` of a vector or quaternion; `undefined` (written null) otherwise.
fn to_array(v: &TVal) -> Value {
	match v {
		TVal::V3(a) => arr(a),
		TVal::Quat(a) | TVal::V4(a) => arr(a),
		_ => Value::Null,
	}
}

/// `list?.map((x) => x.toArray())`.
fn to_arrays(v: &TVal) -> Value {
	match v {
		TVal::Arr(items) => Value::Arr(items.iter().map(to_array).collect()),
		_ => Value::Null,
	}
}

/// A plain value as JSON.stringify writes it (a field holding undefined left out).
fn plain(v: &TVal) -> Value {
	crate::m::motion_range_pin::to_value(v)
}

/// The order `a.localeCompare(b)` gives track ids under the page's collation: letters compare without case first
/// (punctuation, then digits, then letters), then lower case before upper case, then the code points.
#[cfg(test)]
fn locale_compare(a: &str, b: &str) -> std::cmp::Ordering {
	collation_key(a).cmp(&collation_key(b))
}

/// The key `locale_compare` orders by (primary, tertiary, code points).
fn collation_key(s: &str) -> (Vec<(u8, char)>, Vec<u8>, String) {
	let primary = s.chars().map(|c| (if c.is_alphabetic() { 2 } else if c.is_numeric() { 1 } else { 0 }, c.to_lowercase().next().unwrap_or(c))).collect();
	let tertiary = s.chars().map(|c| if c.is_uppercase() { 1 } else { 0 }).collect();
	(primary, tertiary, s.to_string())
}

/// `physicsKeyStamp(keys)`: the JSON text of the keys sorted by frame and track id: per key its p, q, basePos,
/// baseQ, keepTranslations, chainP and correctionRange.
pub fn physics_key_stamp(keys: &TVal) -> String {
	let mut frames: Vec<&(TVal, TVal)> = match keys {
		TVal::Map(f) => f.iter().collect(),
		_ => Vec::new(),
	};
	// Array.prototype.sort is stable; (a, b) => a[0] - b[0]
	frames.sort_by(|a, b| {
		let d = a.0.num() - b.0.num();
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	let out: Vec<Value> = frames
		.into_iter()
		.map(|(f, e)| {
			let mut entries: Vec<&(TVal, TVal)> = match e {
				TVal::Map(x) => x.iter().collect(),
				_ => Vec::new(),
			};
			// a stable sort by the collation (sort_by_cached_key keeps equal keys in order)
			entries.sort_by_cached_key(|e| collation_key(e.0.str()));
			let rows: Vec<Value> = entries
				.into_iter()
				.map(|(id, k)| {
					Value::Arr(vec![
						plain(id),
						to_array(k.get("p")),
						to_arrays(k.get("q")),
						to_array(k.get("basePos")),
						to_arrays(k.get("baseQ")),
						plain(k.get("keepTranslations")),
						to_arrays(k.get("chainP")),
						plain(k.get("correctionRange")),
					])
				})
				.collect();
			Value::Arr(vec![plain(f), Value::Arr(rows)])
		})
		.collect();
	let mut text = String::new();
	write_json(&mut text, &Value::Arr(out));
	text
}

/// A number as a JS engine writes it. cc-doc's fmt_number takes the shortest digits Rust finds; where two strings of
/// that length read back the same double (a float32 value widened sits on an exact decimal tie) the JS takes the
/// one nearest the value, a tie going to the even digit, which is the correctly rounded form of that length.
pub fn js_number(x: f64) -> String {
	if !x.is_finite() || x == 0.0 {
		return cc_doc::json::fmt_number(x);
	}
	// Rust's shortest digits are the nearest to the value but break a tie upward; the JS breaks it to the even digit.
	// Two strings of the shortest length can both read back only at 16 or 17 digits (a double's precision), and a
	// tie needs an odd last digit whose lower neighbour reads back: then the correctly rounded form of that length
	// (Rust's `{:.Ne}`, ties to even) decides
	let sci = format!("{:e}", x.abs());
	let (mantissa, exponent) = sci.split_once('e').unwrap_or((&sci, "0"));
	let mut digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
	let exp: i32 = exponent.parse().unwrap_or(0);
	let last = digits.as_bytes().last().copied().unwrap_or(b'0');
	if digits.len() >= 16 && (last - b'0') % 2 == 1 {
		let mut lower = sci.clone().into_bytes();
		lower[mantissa.len() - 1] = last - 1;
		if String::from_utf8(lower).ok().and_then(|t| t.parse::<f64>().ok()) == Some(x.abs()) {
			let exact = format!("{:.*e}", digits.len() - 1, x.abs());
			if exact.parse::<f64>().ok() == Some(x.abs()) {
				let m = exact.split_once('e').map(|(m, _)| m).unwrap_or(&exact);
				digits = m.chars().filter(|c| c.is_ascii_digit()).collect::<String>().trim_end_matches('0').to_string();
			}
		}
	}
	let n = exp + 1; // the value is 0.digits x 10^n
	let k = digits.len() as i32;
	let mut out = String::from(if x < 0.0 { "-" } else { "" });
	// Number::toString's notation (ECMAScript Number::toString), as cc-doc's fmt_number writes it
	if k <= n && n <= 21 {
		out.push_str(&digits);
		out.push_str(&"0".repeat((n - k) as usize));
	} else if 0 < n && n <= 21 {
		out.push_str(&digits[..n as usize]);
		out.push('.');
		out.push_str(&digits[n as usize..]);
	} else if -6 < n && n <= 0 {
		out.push_str("0.");
		out.push_str(&"0".repeat((-n) as usize));
		out.push_str(&digits);
	} else {
		out.push_str(&digits[..1]);
		if k > 1 {
			out.push('.');
			out.push_str(&digits[1..]);
		}
		out.push('e');
		out.push(if n - 1 < 0 { '-' } else { '+' });
		out.push_str(&(n - 1).abs().to_string());
	}
	out
}

fn write_json(out: &mut String, v: &Value) {
	match v {
		Value::Null => out.push_str("null"),
		Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
		Value::Num(n) => out.push_str(&if n.is_finite() { js_number(*n) } else { "null".to_string() }),
		Value::Str(_) => out.push_str(&v.to_json()),
		Value::Arr(items) => {
			out.push('[');
			for (i, x) in items.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				write_json(out, x);
			}
			out.push(']');
		}
		Value::Obj(fields) => {
			out.push('{');
			for (i, (k, x)) in fields.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				out.push_str(&Value::Str(k.clone()).to_json());
				out.push(':');
				write_json(out, x);
			}
			out.push('}');
		}
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("copyPhysicsKeys", |c: &mut Call| -> Res<TVal> { Ok(copy_physics_keys(c.arg(0))) }),
	("physicsKeyStamp", |c: &mut Call| -> Res<TVal> { Ok(TVal::Str(physics_key_stamp(c.arg(0)))) }),
];

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn collation_orders_ids_as_the_page() {
		let mut ids = vec!["rightHand", "hips", "leftFoot", "Hips", "leftHand", "chest"];
		ids.sort_by(|a, b| locale_compare(a, b));
		assert_eq!(ids, vec!["chest", "hips", "Hips", "leftFoot", "leftHand", "rightHand"]);
	}
	/// js_number against the text node writes (`CC_POSE_DRAG_NUMBERS=<numbers.json>` from the lane notes'
	/// numbers.mjs: [[x, String(x)]]; run with --ignored).
	#[test]
	#[ignore]
	fn numbers_against_node() {
		let Some(file) = std::env::var_os("CC_POSE_DRAG_NUMBERS") else { return };
		let doc = cc_doc::json::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
		let rows = doc.as_arr().unwrap();
		let (mut ours, mut doc_fmt) = (0, 0);
		for row in rows {
			let a = row.as_arr().unwrap();
			let (x, want) = (a[0].as_f64().unwrap(), a[1].as_str().unwrap());
			if js_number(x) != want {
				ours += 1;
			}
			if cc_doc::json::fmt_number(x) != want {
				doc_fmt += 1;
			}
		}
		println!("NUMBERS {} js_number differs {ours} fmt_number differs {doc_fmt}", rows.len());
		assert_eq!(ours, 0);
	}
	#[test]
	fn numbers_as_the_page_writes_them() {
		// 1.45026397705078125 is a float32 value: its two 17-digit forms both read back; JS takes the even one
		assert_eq!(js_number(1.45026397705078125), "1.4502639770507812");
		// not a tie once scaled: node writes -1.4502639770507813e-9
		assert_eq!(js_number(-1.45026397705078125e-9), "-1.4502639770507813e-9");
		assert_eq!(js_number(0.99076080322265625), "0.9907608032226562");
		assert_eq!(js_number(0.1), "0.1");
		assert_eq!(js_number(1e-7), "1e-7");
		assert_eq!(js_number(2.5e21), "2.5e+21");
		assert_eq!(js_number(123.0), "123");
	}
}
