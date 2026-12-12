//! qa/object-checks.js. QA of scene objects the spec carries (C3 and 7.1), as plain issues { kind, msg, frame, value,
//! limit } (frame indexes out.frames):
//!   GRAB     "<id>: hand 12.0 cm from it at grab", frame = grab, limit = checks.limits.grab
//!   CATCH    "<id> missed by 4.2 cm": a carry that takes it out of the air (a fall with v before the grab) is more
//!            than CATCH_GAP m from it at the grab (#816, catchObject)
//!            (default 0.03 m); the distance runs from the prop origin to the part boxes' surface at their scene pose
//!            (where the hand finds them). An object its visible channel shows only from grab on appears in the hand
//!            (a cigarette out of a pocket), and one grabbed at frame 0 is in hand from the take's first frame (C3, as
//!            with no grab): nothing to pick up (session d5c110a7: a bat kit left on the floor, grab 0, "63.6 cm").
//!   COLLIDE  "<part> x <id>": a body capsule in a carried object (every part box of a group) at any frame it is
//!            shown, the holding hand and forearm excused (the fingers ride on the hand), and a second hand on the
//!            frames it grips the object (../second-hand.js): at weight 0.5 or more, or with its palm inside the object
//!            (a grip the arm turns only partly still holds the handle: session 6262a69c, f37-40, the agent allowed
//!            it); "<id> x <other>": a carried object in another scene box from grab on, the support it stood on at
//!            grab excused for +-3 frames around grab and release. The depths and checks.allow work as for the body
//!            (checks.js); <id> is the spec.objects key, so a group reads as one object.
//!   REACH    "<id>: 6.2 cm off its keys": a keyed object the hand could not hold where its keys ask (key-checks.js)
use super::key_checks::key_issues;
use super::seam_b::{baked_at, cm, entries, fx, fxn, ix, js_str, mat, nn, spread, truthy, v3_of, Issue, JsVal, Out, Pose, Sk, M3, V3};
use crate::math as jm;

const NEAR_SUPPORT: f64 = 3.0;
const CATCH_GAP: f64 = 0.03;

fn rot(b: &JsVal) -> M3 {
	mat(b.get("R")).unwrap_or([[f64::NAN; 3]; 3])
}
fn centre(b: &JsVal) -> V3 {
	cm::add(v3_of(b.get("pos")), cm::apply(rot(b), [0.0, v3_of(b.get("half"))[1], 0.0]))
}
fn col(r: M3, i: usize) -> V3 {
	[r[0][i], r[1][i], r[2][i]]
}

/// Overlap of two boxes (separating axes): (depth, axis) with depth > 0 when they overlap and axis the unit direction
/// that moves `a` out of `b` by depth; depth <= 0 when apart. With `side` (a direction from b toward where a came
/// from) the exit is taken on that side.
pub fn box_overlap(a: &JsVal, b: &JsVal, side: Option<V3>) -> (f64, V3) {
	let (ca, cb) = (centre(a), centre(b));
	let d = cm::sub(ca, cb);
	let (ra, rb) = (rot(a), rot(b));
	let big_a: Vec<V3> = (0..3).map(|i| col(ra, i)).collect();
	let big_b: Vec<V3> = (0..3).map(|i| col(rb, i)).collect();
	let mut axes: Vec<V3> = big_a.iter().chain(big_b.iter()).copied().collect();
	for u in &big_a {
		for v in &big_b {
			axes.push(cm::cross(*u, *v));
		}
	}
	let (ha, hb) = (v3_of(a.get("half")), v3_of(b.get("half")));
	let mut best = (f64::INFINITY, [0.0, 1.0, 0.0]);
	for raw in axes {
		if cm::len(raw) < 1e-6 {
			continue;
		}
		let l = cm::norm(raw);
		let r = |h: V3, us: &[V3]| us.iter().enumerate().fold(0.0, |s, (i, u)| s + cm::dot(*u, l).abs() * h[i]);
		let reach = r(ha, &big_a) + r(hb, &big_b);
		if reach - cm::dot(d, l).abs() <= 0.0 {
			return (reach - cm::dot(d, l).abs(), l);
		}
		let out = if cm::dot(side.unwrap_or(d), l) < 0.0 { cm::scale(l, -1.0) } else { l };
		let depth = reach - cm::dot(d, out);
		if depth < best.0 {
			best = (depth, out);
		}
	}
	best
}

/// True when the palm of hand k (between its index and middle finger, where a grip holds) is inside one of `boxes`: the
/// hand holds the object there.
fn palm_in(out: &dyn Out, sk: &dyn Sk, s: &Pose, k: &str, boxes: &[JsVal]) -> bool {
	let side = if k == "l" { "Left" } else { "Right" };
	let p = cm::scale(cm::add(s.p[ix(sk, &format!("{}HandIndex2", side))], s.p[ix(sk, &format!("{}HandMiddle2", side))]), 0.5);
	boxes.iter().any(|b| out.sd_box(p, b) <= 0.0)
}

/// True while entry o's record is shown (its `visible` channel above 0.5, or no channel) at absolute f.
fn shown_at(out: &dyn Out, o: &JsVal, f: i64) -> bool {
	!truthy(o.get("visible")) || nn(baked_at(out, &js_str(o.get("visible")), f), 0.0) > 0.5
}

/// The part boxes of `id` where the hand finds it (any frame f, the hint asks later ones too): its scene pose, or where
/// a fall before its grab left it (C17).
fn resting_boxes(out: &dyn Out, id: &str, f: i64) -> Vec<JsVal> {
	let scene = out.scene();
	out.parts_of(scene, id).iter().map(|part| super::seam_b::spread(scene.get("objects").get(part), &out.resting_at(part, f).unwrap_or(JsVal::Undef))).collect()
}

/// Prop origin to the nearest part box surface of `id` where it rests before grab, at absolute frame f (0 inside).
pub fn grab_gap(out: &dyn Out, id: &str, f: i64) -> Option<f64> {
	let i = f - out.f0();
	let fr = if i >= 0 { out.frames().get(i as usize)? } else { return None };
	let p = out.prop_origin(&fr.s, out.spec().get("objects").get(id));
	Some(jm::max(0.0, jm::min_of(&resting_boxes(out, id, f).iter().map(|b| out.sd_box(p, b)).collect::<Vec<_>>())))
}

/// The scene box right below `id` at grab (absolute frame), the support it may touch near grab and release.
fn support_of(out: &dyn Out, id: &str, grab: i64) -> Option<String> {
	let parts = resting_boxes(out, id, grab);
	if parts.is_empty() {
		return None;
	}
	let low = jm::min_of(&parts.iter().map(|b| {
		let (r, h) = (rot(b), v3_of(b.get("half")));
		v3_of(b.get("pos"))[1] - r[1][0].abs() * h[0] - r[1][2].abs() * h[2]
	}).collect::<Vec<_>>());
	let c = cm::scale(parts.iter().map(centre).fold([0.0, 0.0, 0.0], cm::add), 1.0 / parts.len() as f64);
	let probe = [c[0], low - 0.01, c[2]];
	let mut best: Option<(String, f64)> = None;
	for (oid, bx) in entries(&out.ctx_objects_at(grab)) {
		if truthy(bx.get("carried")) || !truthy(bx.get("half")) {
			continue;
		}
		let d = out.sd_box(probe, &bx);
		if d <= 0.02 && best.as_ref().is_none_or(|b| d < b.1) {
			best = Some((oid, d));
		}
	}
	best.map(|b| b.0)
}

/// objectChecks(sk, out, spec) -> issues; spec is the expanded spec QA measures (checks, objects).
pub fn object_checks(sk: &dyn Sk, out: &dyn Out, spec: &JsVal) -> Vec<Issue> {
	let carried: Vec<(String, JsVal)> = entries(out.spec().get("objects")).into_iter().filter(|(_, o)| out.is_carried(o)).collect();
	if carried.is_empty() {
		return Vec::new();
	}
	let checks = spec.get("checks");
	let l = spread(&out.qa_limits(), checks.get("limits"));
	let allow = checks.get("allow");
	let f0 = out.f0();
	let mut issues: Vec<Issue> = Vec::new();
	let mut push = |kind: &str, msg: String, f: i64, value: f64, limit: f64| issues.push(Issue::new(kind, msg, f, fxn(value, 4), limit));
	// checks.allow names the carried id or one of its parts, on either side
	let lim = |parts: &[String], objs: &[String]| -> f64 {
		for p in parts {
			for x in objs {
				if let Some(v) = out.allowance(allow, p, x) {
					return v;
				}
			}
		}
		nn(l.get("allow"), f64::NAN)
	};
	let caps = out.capsules_for(sk);
	for (id, o) in &carried {
		let (grab, release) = out.span_of(o);
		let k = js_str(spec.get("props").get(&js_str(o.get("prop"))).get("hand"));
		let excused = [format!("hand_{}", k), format!("farm_{}", k)];
		let has_grab = !matches!(o.get("grab"), JsVal::Undef);
		let gi = grab as i64;
		if has_grab && grab > 0.0 && gi - f0 >= 0 && out.frames().get((gi - f0) as usize).is_some() && shown_at(out, o, gi - 1) {
			let gap = grab_gap(out, id, gi);
			// a carry that takes a thing out of the air (a fall with v before its grab: catchObject) misses it: CATCH
			let falls: Vec<JsVal> = match o.get("fall") {
				JsVal::Undef | JsVal::Null => Vec::new(),
				JsVal::Arr(a) => a.iter().cloned().collect(),
				x => vec![x.clone()],
			};
			let flying = falls.iter().any(|fl| fl.get("v").arr().is_some() && nn(fl.get("at"), f64::NAN) < grab);
			if let Some(gap) = gap {
				if flying && gap > CATCH_GAP {
					push("CATCH", format!("{} missed by {} cm", id, fx(gap * 100.0, 1)), gi - f0, gap, CATCH_GAP);
				} else if !flying && gap > nn(l.get("grab"), f64::NAN) {
					push("GRAB", format!("{}: hand {} cm from it at grab", id, fx(gap * 100.0, 1)), gi - f0, gap, nn(l.get("grab"), f64::NAN));
				}
			}
		}
		let support = if has_grab { support_of(out, id, gi) } else { None };
		let has_release = !matches!(o.get("release"), JsVal::Undef);
		let near_support = |f: i64| (f as f64 - grab).abs() <= NEAR_SUPPORT || (has_release && (f as f64 - release).abs() <= NEAR_SUPPORT);
		for (i, fr) in out.frames().iter().enumerate() {
			let f = i as i64 + f0;
			let Some(boxes) = out.object_boxes_at(id, f) else { continue };
			if !shown_at(out, o, f) {
				continue;
			}
			let ids: Vec<String> = boxes.iter().map(|b| js_str(b.get("id"))).collect();
			let spheres: Vec<(&JsVal, V3, f64)> = boxes.iter().map(|b| (b, centre(b), cm::len(v3_of(b.get("half"))))).collect();
			let s = &fr.s;
			let grips: Vec<String> = entries(&fr.diag).into_iter().filter(|(key, v)| {
				(key == "hold_l" || key == "hold_r") && v.get("second").str() == Some(id.as_str()) && (nn(v.get("w"), f64::NAN) >= 0.5 || palm_in(out, sk, s, &key[5..], &boxes))
			}).map(|(key, _)| format!("hand_{}", &key[5..])).collect();
			let mut with_id = vec![id.clone()];
			with_id.extend(ids.iter().cloned());
			for c in &caps {
				if excused.contains(&c.part) || grips.contains(&c.part) {
					continue;
				}
				let (a, b) = (s.p[ix(sk, &c.a)], s.p[ix(sk, &c.b)]);
				let mid = cm::scale(cm::add(a, b), 0.5);
				let reach = c.r + cm::dist(a, b) / 2.0;
				let lv = lim(std::slice::from_ref(&c.part), &with_id);
				let mut pts: Option<Vec<V3>> = None;
				let mut pen = f64::NEG_INFINITY;
				for (bx, ctr, rb) in &spheres {
					if reach - (cm::dist(mid, *ctr) - rb) <= lv {
						continue;
					}
					let p = pts.get_or_insert_with(|| out.seg_points(a, b));
					pen = jm::max(pen, c.r - jm::min_of(&p.iter().map(|q| out.sd_box(*q, bx)).collect::<Vec<_>>()));
				}
				if pen > lv {
					push("COLLIDE", format!("{} x {}", c.part, id), i as i64, pen, lv);
				}
			}
			if (f as f64) < grab {
				continue;
			}
			for (oid, ob) in entries(&out.objects_at(i as i64)) {
				if !truthy(ob.get("half")) || truthy(ob.get("ignore")) || (support.as_deref() == Some(oid.as_str()) && near_support(f)) {
					continue;
				}
				let lv = lim(&with_id, std::slice::from_ref(&oid));
				let (oc, orad) = (centre(&ob), cm::len(v3_of(ob.get("half"))));
				let mut depth = f64::NEG_INFINITY;
				for (bx, ctr, rb) in &spheres {
					if cm::dist(*ctr, oc) < rb + orad + lv {
						depth = jm::max(depth, box_overlap(bx, &ob, None).0);
					}
				}
				if depth > lv {
					push("COLLIDE", format!("{} x {}", id, oid), i as i64, depth, lv);
				}
			}
		}
	}
	key_issues(out, &l, &mut push);
	issues
}

#[cfg(test)]
mod tests {
	use super::*;
	use super::super::seam_b::{from_mat, obj};
	fn bx(pos: V3, half: V3) -> JsVal {
		obj(vec![("pos", JsVal::from_v3(pos)), ("R", from_mat([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])), ("half", JsVal::from_v3(half))])
	}
	#[test]
	fn overlap() {
		let a = bx([0.0, 0.0, 0.0], [0.5, 0.5, 0.5]);
		let b = bx([0.8, 0.0, 0.0], [0.5, 0.5, 0.5]);
		let (d, axis) = box_overlap(&a, &b, None);
		assert!((d - 0.2).abs() < 1e-12);
		assert_eq!(axis, [-1.0, 0.0, 0.0]);
		let c = bx([2.0, 0.0, 0.0], [0.5, 0.5, 0.5]);
		assert!((box_overlap(&a, &c, None).0 + 1.0).abs() < 1e-12);
	}
}
