//! qa/key-checks.js. QA of held-object keys (C14, ../object-keys.js). From the first to the last key the object leads
//! the hand; the object is drawn in the hand, so what the arm or the wrist could not reach leaves the object off the
//! pose its keys ask for. That residual is measured on the object, as the farthest corner of its part boxes from where
//! the keys put it:
//!   REACH  "<id>: 6.2 cm off its keys", value metres, limit checks.limits.reach (default 0.01)
//! The hint names the key and why the hand fell short (diag.hold_<side>, compiler/hold.js): the arm out of reach, the
//! grip nearer the shoulder than the elbow folds (compiler/limbs.js), or a wrist turn past its limit after the elbow
//! swung and the forearm turned (lane K8: the whole arm follows the object, compiler/arm-orient.js).
//! Measured, not judged (C16, output.observations.held): every key as drawn, so the agent sees how far each one is from
//! what the hand can hold without a probe. Both read the pose before a spring swings it (object-pose.js basePoseAt): the
//! swing rides on the keys, it is not the hand falling short.
use super::seam_b::{cm, fx, items, js_str, mat, nn, ns, num, obj, truthy, v3_of, Explain, Group, Hint, JsVal, Out, M3, V3};
use super::style::Push;
use crate::math as jm;

/// SUBJECT /^(.+): [\d.]+ cm off its keys$/: the id.
fn subject_id(s: &str) -> Option<&str> {
	let head = s.strip_suffix(" cm off its keys")?;
	let (id, d) = head.rsplit_once(": ")?;
	(!id.is_empty() && !d.is_empty() && d.chars().all(|c| c.is_ascii_digit() || c == '.')).then_some(id)
}
fn wrist_words(n: &str) -> &'static str {
	match n {
		"twist" => "twist about the forearm",
		"flex" => "flex",
		"dev" => "deviation (+ toward the thumb)",
		_ => "undefined",
	}
}

/// The corners of id's part boxes in its root frame (the box spans y 0..2 half on its base pivot).
fn corners_of(out: &dyn Out, scene: &JsVal, id: &str) -> Vec<V3> {
	let own = scene.get("objects").get(id);
	let root = if own.is_nullish() { out.groups_of(scene).get(id).clone() } else { own.clone() };
	let mut corners = Vec::new();
	for p in out.parts_of(scene, id) {
		let bx = scene.get("objects").get(&p);
		let (pos, r) = out.relative(&root, bx);
		let [x, y, z] = v3_of(bx.get("half"));
		for a in [-x, x] {
			for b in [0.0, 2.0 * y] {
				for c in [-z, z] {
					corners.push(cm::add(pos, cm::apply(r, [a, b, c])));
				}
			}
		}
	}
	corners
}

fn pose_of(v: &JsVal) -> (V3, M3) {
	(v3_of(v.get("pos")), mat(v.get("R")).unwrap_or([[f64::NAN; 3]; 3]))
}

/// REACH issues of every keyed carry, frames as out.frames indexes.
pub fn key_issues(out: &dyn Out, l: &JsVal, push: Push) {
	let scene = out.scene();
	let f0 = out.f0();
	let reach = nn(l.get("reach"), f64::NAN);
	for (id, _) in out.keyed_entries(out.spec()) {
		let curve = out.curve_in(&id);
		let corners = corners_of(out, scene, &id);
		if corners.is_empty() {
			continue;
		}
		let t = items(curve.get("t"));
		let first = t.first().map(|x| nn(x, f64::NAN)).unwrap_or(f64::NAN);
		let last = t.last().map(|x| nn(x, f64::NAN)).unwrap_or(f64::NAN);
		let a = jm::max(f0 as f64, jm::ceil(first));
		let b = jm::min((f0 + out.frames().len() as i64 - 1) as f64, jm::floor(last));
		let mut f = a;
		while f <= b {
			let fi = f as i64;
			let (wp, wr) = out.keyed_pose(&curve, fi);
			let (gp, gr) = pose_of(&out.base_pose_at(&id, fi).expect("keyIssues: the drawn pose"));
			let off = jm::max_of(&corners.iter().map(|c| cm::dist(cm::add(wp, cm::apply(wr, *c)), cm::add(gp, cm::apply(gr, *c)))).collect::<Vec<_>>());
			if off > reach {
				push("REACH", format!("{}: {} cm off its keys", id, fx(off * 100.0, 1)), fi - f0, off, reach);
			}
			f += 1.0;
		}
	}
}

/// REACH for a keyed object ("<id>: 6.2 cm off its keys") -> { cause, hint }, else None.
pub fn key_hint(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let id = subject_id(&g.subject).unwrap_or("undefined");
	let o = x.spec().get("objects").get(id);
	let keys = items(o.get("keys"));
	if keys.is_empty() {
		return None;
	}
	let f = g.worst_frame;
	let k = js_str(x.spec().get("props").get(&js_str(o.get("prop"))).get("hand"));
	let hd = x.fr(f).diag.get(&format!("hold_{}", k));
	let h = if hd.is_nullish() { obj(vec![]) } else { hd.clone() };
	let hn = |n: &str| nn(h.get(n), f64::NAN);
	let kf = |i: usize| nn(keys[i].get("f"), f64::NAN);
	let near = (0..keys.len()).fold(0, |best, i| if (kf(i) - f as f64).abs() < (kf(best) - f as f64).abs() { i } else { best });
	let out = x.out();
	let mut wrist: Vec<String> = out.wrist_limits().into_iter().filter(|(n, lo, hi)| hn(n) < *lo || hn(n) > *hi)
		.map(|(n, lo, hi)| format!("the wrist {} needs {}deg (limit {}..{})", wrist_words(&n), ns(jm::round(hn(&n))), ns(lo), ns(hi))).collect();
	// the arm already swung the elbow and turned the forearm (compiler/arm-orient.js): say so with what the wrist still needs
	if let Some(last) = wrist.last_mut() {
		last.push_str(&format!(" after the elbow swung {}deg and the forearm turned", ns(jm::round(nn(h.get("swivel"), 0.0)))));
	}
	// the grip nearer the shoulder than the elbow folds (h.fold, the flexion it asked): out from the shoulder, not nearer the hand
	let miss = hn("miss");
	let fold = miss > 0.005 && truthy(h.get("fold"));
	let short = if fold {
		format!("the grip is {} cm inside the forearm's reach (the elbow would fold {}deg; it bends to {}deg and stops at {}deg)", fx(miss * 100.0, 1), ns(jm::round(hn("fold"))), ns(out.elbow_fold()), ns(out.elbow_stop()))
	} else {
		format!("the arm is {} cm short", fx(miss * 100.0, 1))
	};
	let mut why: Vec<String> = if miss > 0.005 { vec![short] } else { Vec::new() };
	why.extend(wrist);
	let kn = &keys[near];
	let roll = if truthy(kn.get("aim")) && matches!(kn.get("roll"), JsVal::Undef) { "" } else { "; an aim key without roll takes the roll the arm holds most easily" };
	Some(Hint {
		cause: format!("objects.{}.keys[{}] f{}", id, near, js_str(kn.get("f"))),
		hint: format!("{} at f{}: {}; {} (root, yaw, spine_yaw){}", id, f, if why.is_empty() { "the hand cannot hold it there".to_string() } else { why.join(", ") },
			if fold { "key a pose farther from the shoulder, or turn or move the body away from it" } else { "key a pose nearer the hand, or bring the body to it" }, roll),
		fix: None,
	})
}

fn r1(v: f64) -> f64 {
	jm::round(v * 10.0) / 10.0
}
fn r2(v: f64) -> f64 {
	jm::round(v * 100.0) / 100.0
}
/// observations.held units: what a row of a keyed object says.
pub const HELD_UNITS: &str = "held: per key, deg = the drawn +Y off the asked one (aim, or rot's +Y), cm = the drawn base off pos, got = the drawn +Y (when 1 deg off or more), rot = what an aim key used, lean = the lean a mouth key took by default (give lean 0 to hold aim exactly)";

/// Every key of every keyed carry as drawn: { <id>: [{ f, deg, cm, got?, rot? }] } in key order (frames as the spec
/// writes them), or None when nothing is keyed.
pub fn held_readings(out: &dyn Out) -> Option<JsVal> {
	let held = out.keyed_entries(out.spec());
	if held.is_empty() {
		return None;
	}
	Some(JsVal::object(held.into_iter().map(|(id, o)| {
		// the keys as the compile holds them: a mouth key the compile leaned says so (object-keys.js faceLeaned)
		let curve = out.curve_in(&id);
		let entry = out.hold_entry(&id).unwrap_or(o);
		let mut keys: Vec<JsVal> = items(entry.get("keys")).to_vec();
		keys.sort_by(|a, b| (nn(a.get("f"), f64::NAN) - nn(b.get("f"), f64::NAN)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
		let rows: Vec<JsVal> = keys.iter().enumerate().map(|(i, k)| {
			let t = nn(curve.get("t").get(&i.to_string()), f64::NAN);
			let (gp, gr) = pose_of(&out.base_pose_at(&id, jm::round(t) as i64).expect("heldReadings: the drawn pose"));
			let y = [gr[0][1], gr[1][1], gr[2][1]];
			let want = if truthy(k.get("aim")) { cm::norm(v3_of(k.get("aim"))) } else { cm::apply(cm::mat_from_quat(curve.get("q").get(&i.to_string()).q4().unwrap_or([f64::NAN; 4])), [0.0, 1.0, 0.0]) };
			let deg = r1(cm::angle(want, y));
			let mut row = vec![
				("f".to_string(), k.get("f").clone()),
				("deg".to_string(), num(deg)),
				("cm".to_string(), num(r1(cm::dist(v3_of(k.get("pos")), gp) * 100.0))),
			];
			if deg >= 1.0 {
				row.push(("got".into(), JsVal::array(y.iter().map(|v| num(r2(*v))).collect())));
			}
			if truthy(k.get("aim")) {
				row.push(("rot".into(), curve.get("rots").get(&i.to_string()).clone()));
			}
			if truthy(k.get("leaned")) {
				row.push(("lean".into(), k.get("lean").clone()));
			}
			JsVal::object(row)
		}).collect();
		(id, JsVal::array(rows))
	}).collect()))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn subjects() {
		assert_eq!(subject_id("cup: 6.2 cm off its keys"), Some("cup"));
		assert_eq!(subject_id("a: b: 6.2 cm off its keys"), Some("a: b"));
		assert_eq!(subject_id("cup: x cm off its keys"), None);
	}
}
