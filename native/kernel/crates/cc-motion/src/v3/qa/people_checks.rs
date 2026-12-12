//! qa/people-checks.js. PERSON: the compiled body against the other people in the scene (people.js), capsule against
//! capsule (geometry.js CAPSULES on both bodies, at the same timeline frame). "<part> x person:<id>": how deep the part
//! goes into the other body (its deepest capsule there; the hint names which), past QA_LIMITS.allow. An intended touch
//! (a push, a hand on a shoulder) is allowed like any contact: checks.allow [{ part, object: "person:<id>", depth }].
use super::seam_b::{cm, entries, fxn, items, ix, nn, spread, Cap, Issue, JsVal, Out, Sk, V3};
use crate::math as jm;

/// Two bodies whose hips are this far apart (m) cannot touch: a body is under 1 m from its hips to any skin.
const APART: f64 = 2.2;
/// That distance for person p: a person drawn larger than the rig (p.scale over 1, people.js) reaches that much further.
pub fn apart_of(p: &JsVal) -> f64 {
	APART * jm::max(1.0, nn(p.get("scale"), 1.0))
}

/// The person's capsule endpoints at timeline frame f: [part, A, B, r] with the joints read from P, r the rig's radius
/// times the person's scale.
pub fn person_capsules(out: &dyn Out, p: &JsVal, f: i64) -> Vec<(String, V3, V3, f64)> {
	let names: Vec<String> = items(p.get("names")).iter().map(super::seam_b::js_str).collect();
	let pp = items(p.get("P"));
	let frames = nn(p.get("frames"), f64::NAN);
	let at = jm::max(0.0, jm::min(frames - 1.0, f as f64)) * names.len() as f64;
	let joint = |name: &str| {
		let j = names.iter().position(|n| n == name).map(|j| j as f64).unwrap_or(-1.0);
		let i = (at + j) * 3.0;
		let v = |k: f64| if k >= 0.0 { pp.get(k as usize).and_then(|x| x.num()).unwrap_or(f64::NAN) } else { f64::NAN };
		[v(i), v(i + 1.0), v(i + 2.0)]
	};
	let k = nn(p.get("scale"), 1.0);
	out.capsules().into_iter().map(|Cap { part, a, b, r }| (part, joint(&a), joint(&b), if k == 1.0 { r } else { r * k })).collect()
}

/// PERSON issues of compile result out (frames indexed in out.frames; reported at their absolute frame by qa/index.js).
pub fn people_checks(sk: &dyn Sk, out: &dyn Out, checks: &JsVal) -> Vec<Issue> {
	let people = entries(out.scene().get("people"));
	let mut issues = Vec::new();
	if people.is_empty() {
		return issues;
	}
	let f0 = out.f0();
	let lim = nn(spread(&out.qa_limits(), checks.get("limits")).get("allow"), f64::NAN);
	let capsules = out.capsules();
	for (i, fr) in out.frames().iter().enumerate() {
		let f = i as i64 + f0;
		let s = &fr.s;
		let mine: Vec<(String, V3, V3, f64)> = out.capsules_for(sk).into_iter().map(|c| (c.part, s.p[ix(sk, &c.a)], s.p[ix(sk, &c.b)], c.r)).collect();
		for (id, p) in &people {
			// a saved take keeps only the joints its anchors read (people.js keptPeople): no body to collide with there
			let names: Vec<String> = items(p.get("names")).iter().map(super::seam_b::js_str).collect();
			if !capsules.iter().all(|c| names.contains(&c.a) && names.contains(&c.b)) {
				continue;
			}
			let theirs = person_capsules(out, p, f);
			let hips = theirs.iter().find(|c| c.0 == "hips").map(|c| c.1).unwrap_or([f64::NAN; 3]);
			if cm::dist(s.p[ix(sk, "Hips")], hips) > apart_of(p) {
				continue;
			}
			for (part, a, b, r) in &mine {
				let depth = jm::max_of(&theirs.iter().map(|(_, c, d, q)| r + q - out.seg_dist(*a, *b, *c, *d)).collect::<Vec<_>>());
				let allow = out.allowance(checks.get("allow"), part, &format!("person:{}", id)).unwrap_or(lim);
				if depth > allow {
					issues.push(Issue::new("PERSON", format!("{} x person:{}", part, id), i as i64, fxn(depth, 4), allow));
				}
			}
		}
	}
	issues
}
