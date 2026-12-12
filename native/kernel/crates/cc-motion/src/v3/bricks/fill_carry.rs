//! Port of src/motion3/bricks/fill-carry.js: hands that hold a carried object keep the author's curve inside a
//! MotionBricks fill (the model does not see scene objects). From an object's grab to its release (spec.objects.<id> with
//! a prop on a hand), the carrying hand, and the other hand when the authored keys at both gap ends give it an IK target
//! (a two-hand hold), follow the compiled curve of the authored hand keys instead of the model's hand.
use super::{finite, get, gn, gv, kf, kset, num, put, ntext, Baked, Ch, Dense, V};
use cc_doc::math;
use cc_doc::Value;

/// Frames from the grab over which the hand blends from the model onto the author's curve.
const EASE: f64 = 4.0;
/// Frames after the grab over which the target goes from the world curve to the body frame.
const LIFT: f64 = 12.0;

fn smooth(t: f64) -> f64 {
	t * t * (3.0 - 2.0 * t)
}

struct Carry {
	hand: &'static str,
	f0: f64,
	f1: f64,
}

/// Carry spans of a spec: objects with a prop on a hand and a grab frame.
fn carry_spans(spec: &Value) -> Vec<Carry> {
	let mut out = Vec::new();
	for (_, o) in spec.get("objects").and_then(Value::as_obj).unwrap_or(&[]) {
		// spec.props?.[o?.prop]: the prop's name as a property key
		let prop = match o.get("prop") {
			None => "undefined".to_string(),
			Some(Value::Str(s)) => s.clone(),
			Some(Value::Null) => "null".to_string(),
			Some(Value::Num(n)) => ntext(*n),
			Some(Value::Bool(b)) => b.to_string(),
			Some(_) => continue,
		};
		let hand = match spec.get("props").and_then(|p| p.get(&prop)).and_then(|p| p.get("hand")).and_then(Value::as_str) {
			Some("l") => "l",
			Some("r") => "r",
			_ => continue,
		};
		let Some(grab) = finite(o.get("grab")) else { continue };
		out.push(Carry { hand, f0: grab, f1: finite(o.get("release")).unwrap_or(f64::INFINITY) });
	}
	out
}

fn turn(v: V, deg: f64) -> V {
	let a = deg * math::PI / 180.0;
	let (c, n) = (math::cos(a), math::sin(a));
	[v[0] * c + v[2] * n, v[1], -v[0] * n + v[2] * c]
}

/// A hand target in the body frame (root position, root yaw) at frame f of the compiled channels.
fn body_local(baked: &Baked, ch: &str, f: f64) -> Option<V> {
	let (r, h) = (baked.v("root", f)?, baked.v(ch, f)?);
	Some(turn([h[0] - r[0], h[1] - r[1], h[2] - r[2]], -baked.n("yaw", f).unwrap_or(0.0)))
}

/// A hand keyed at frame f on the IK arm (armw holds from the last key that set it).
fn ik_hand(authored: &[Value], f: f64, k: &str) -> bool {
	if !authored.iter().any(|key| kf(key) == f && matches!(kset(key, &format!("hand_{k}")), Some(Value::Arr(_)))) {
		return false;
	}
	let w = format!("armw_{k}");
	let mut setting: Vec<&Value> = authored.iter().filter(|key| kf(key) <= f && kset(key, &w).is_some()).collect();
	setting.sort_by(|a, b| kf(a).partial_cmp(&kf(b)).unwrap_or(std::cmp::Ordering::Equal));
	let weight = setting.last().and_then(|key| kset(key, &w));
	match weight {
		None | Some(Value::Null) => 0.0 >= 0.5,
		Some(v) => num(v) >= 0.5,
	}
}

/// `carryHands(dense, fa, fb, spec, authored, baked)`: row i is frame fa + i; baked the compiled channels of the spec
/// without this gap's fill. Changed in place.
pub fn carry_hands(dense: &mut Dense, fa: f64, fb: f64, spec: &Value, authored: &[Value], baked: &Baked) {
	for span in carry_spans(spec) {
		let (lo, hi) = (fa.max(span.f0), fb.min(span.f1));
		if lo > hi {
			continue;
		}
		let other = if span.hand == "l" { "r" } else { "l" };
		let hands: Vec<&str> = if ik_hand(authored, fa, other) && ik_hand(authored, fb, other) { vec![span.hand, other] } else { vec![span.hand] };
		for k in hands {
			let ch = format!("hand_{k}");
			if !baked.has(&ch) {
				continue;
			}
			let (a, b) = (body_local(baked, &ch, fa), body_local(baked, &ch, fb));
			let mut f = lo;
			while f <= hi {
				let i = f - fa;
				let row = if i >= 0.0 && i.fract() == 0.0 { dense.rows.get_mut(i as usize) } else { None };
				let u = if fb > fa { (f - fa) / (fb - fa) } else { 0.0 };
				let body = match (a, b, row.as_ref().and_then(|r| gv(r, "root")), row.as_ref().and_then(|r| gn(r, "yaw")).filter(|y| y.is_finite())) {
					(Some(a), Some(b), Some(root), Some(yaw)) => {
						let l = [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * u);
						let w = turn(l, yaw);
						Some([0, 1, 2].map(|c| w[c] + root[c]))
					}
					_ => None,
				};
				let t = smooth(1f64.min(0f64.max((f - span.f0) / LIFT)));
				let curve = baked.v(&ch, f);
				let want = match (body, curve) {
					(Some(body), Some(c)) => Some([0, 1, 2].map(|i| c[i] + (body[i] - c[i]) * t)),
					(Some(body), None) => Some(body),
					(None, c) => c,
				};
				if let (Some(row), Some(want)) = (row, want) {
					let w = smooth(1f64.min((f - span.f0 + 1.0) / EASE));
					let next = match get(row, &ch) {
						Some(Ch::Vec(h)) => [0, 1, 2].map(|i| h[i] + (want[i] - h[i]) * w),
						_ => want,
					};
					put(row, &ch, Ch::Vec(next));
				}
				f += 1.0;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn a_carrying_hand_follows_the_body() {
		let spec = parse(r#"{"objects":{"box":{"prop":"crate","grab":0}},"props":{"crate":{"hand":"r"}}}"#).unwrap();
		let baked = parse(r#"{"root":[[0,1,0],[0,1,0],[0,1,0],[0,1,0],[0,1,0],[0,1,0]],"yaw":[0,0,0,0,0,0],"hand_r":[[0.2,1,0.3],[0.2,1,0.3],[0.2,1,0.3],[0.2,1,0.3],[0.2,1,0.3],[0.2,1,0.3]]}"#).unwrap();
		let rows = (0..6).map(|_| vec![("root".to_string(), Ch::Vec([1.0, 1.0, 0.0])), ("yaw".to_string(), Ch::Num(90.0)), ("hand_r".to_string(), Ch::Vec([0.0, 0.0, 0.0]))]).collect();
		let mut dense = Dense { rows, holds: None };
		carry_hands(&mut dense, 0.0, 5.0, &spec, &[], &Baked(&baked));
		// frame 5: 5/12 of the way from the world curve to the body frame (turned 90 deg, on the model's root),
		// fully blended onto that target (w = 1 from frame 3)
		let h = gv(&dense.rows[5], "hand_r").unwrap();
		let t = smooth(5.0 / 12.0);
		let body = [1.0 + 0.3, 1.0, -0.2];
		let want = [0.2 + (body[0] - 0.2) * t, 1.0, 0.3 + (body[2] - 0.3) * t];
		assert!((0..3).all(|i| (h[i] - want[i]).abs() < 1e-9), "{h:?} {want:?}");
		// frame 0: a quarter blend toward the world curve
		let h0 = gv(&dense.rows[0], "hand_r").unwrap();
		assert!((h0[0] - 0.2 * smooth(0.25)).abs() < 1e-9, "{h0:?}");
	}

	#[test]
	fn carry_cases_as_the_js_test_had_them() {
		let rows = |n: usize| Dense { rows: (0..n).map(|_| vec![("hand_r".to_string(), Ch::Vec([9.0; 3])), ("hand_l".to_string(), Ch::Vec([9.0; 3])), ("root".to_string(), Ch::Vec([0.0, 1.0, 0.0]))]).collect(), holds: None };
		let curve = |x: f64| (0..40).map(|f| format!("[{x},1,{}]", f as f64 / 100.0)).collect::<Vec<_>>().join(",");
		let baked = parse(&format!(r#"{{"hand_r":[{}],"hand_l":[{}]}}"#, curve(-0.2), curve(0.2))).unwrap();
		let spec = parse(r#"{"props":{"grip":{"hand":"r"}},"objects":{"box":{"prop":"grip","grab":10,"release":30}}}"#).unwrap();
		let ik = parse(r#"[{"f":10,"set":{"armw_l":1,"armw_r":1,"hand_l":[0.2,1,0],"hand_r":[-0.2,1,0]}},{"f":30,"set":{"armw_l":1,"armw_r":1,"hand_l":[0.2,1,0],"hand_r":[-0.2,1,0]}}]"#).unwrap();
		let mut inside = rows(21);
		carry_hands(&mut inside, 10.0, 30.0, &spec, ik.as_arr().unwrap(), &Baked(&baked));
		let near = |a: V, b: V| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
		assert!(near(gv(&inside.rows[10], "hand_r").unwrap(), [-0.2, 1.0, 0.2]));
		assert!(near(gv(&inside.rows[10], "hand_l").unwrap(), [0.2, 1.0, 0.2]));
		assert_eq!(gv(&inside.rows[10], "root"), Some([0.0, 1.0, 0.0]));
		let inherited = parse(r#"[{"f":0,"set":{"armw_l":1,"armw_r":1}},{"f":10,"set":{"hand_l":[0.2,1,0],"hand_r":[-0.2,1,0]}},{"f":30,"set":{"hand_l":[0.2,1,0],"hand_r":[-0.2,1,0]}}]"#).unwrap();
		let mut two = rows(21);
		carry_hands(&mut two, 10.0, 30.0, &spec, inherited.as_arr().unwrap(), &Baked(&baked));
		assert!(near(gv(&two.rows[20], "hand_l").unwrap(), gv(&inside.rows[20], "hand_l").unwrap()));
		let released = parse(r#"[{"f":0,"set":{"armw_l":1}},{"f":10,"set":{"armw_l":0,"hand_l":[0.2,1,0]}},{"f":30,"set":{"hand_l":[0.2,1,0]}}]"#).unwrap();
		let mut one = rows(21);
		carry_hands(&mut one, 10.0, 30.0, &spec, released.as_arr().unwrap(), &Baked(&baked));
		assert_eq!(gv(&one.rows[20], "hand_l"), Some([9.0; 3]));
		let mut before = rows(10);
		carry_hands(&mut before, 0.0, 9.0, &spec, ik.as_arr().unwrap(), &Baked(&baked));
		assert_eq!(gv(&before.rows[5], "hand_r"), Some([9.0; 3]));
		let mut none = rows(3);
		carry_hands(&mut none, 0.0, 2.0, &parse("{}").unwrap(), &[], &Baked(&baked));
		assert_eq!(gv(&none.rows[1], "hand_r"), Some([9.0; 3]));
	}
}
