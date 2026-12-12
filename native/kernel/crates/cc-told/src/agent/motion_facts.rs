//! bin/agent/motion-facts.mjs (83 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_facts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use crate::studio::scene_pick::cmp_num;
use cc_motion::math::{atan2, q_rotate};
use cc_motion::rig::JOINT_COUNT;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const MAX_FRAMES: usize = 8;
const MAX_ROWS: usize = 8;
const UPRIGHT: f64 = 0.5;
fn r2(v: f64) -> f64 {
	round(v * 100.0) / 100.0
}
/// framesOf(actions, last) -> [(frame, [verbs])] by frame.
fn frames_of(actions: &JsVal, last: f64) -> Vec<(f64, Vec<String>)> {
	let mut at: Vec<(f64, Vec<String>)> = Vec::new();
	for x in arr(actions) {
		if is_arr(x) && is_fin(x.get("0")) && x.get("1").str().is_some() {
			let f = max2(0.0, min2(last, round(x.get("0").num().unwrap())));
			let verb = x.get("1").str().unwrap().to_string();
			match at.iter_mut().find(|(k, _)| *k == f) {
				Some(e) => e.1.push(verb),
				None => at.push((f, vec![verb])),
			}
		}
	}
	// a Map's entries: integer keys keep insertion order (no index-key reordering for a Map)
	at.sort_by(|x, y| cmp_num(x.0 - y.0));
	at
}
fn hips_at(pos: &[f64], quat: &[f64], f: usize) -> String {
	let p = f * JOINT_COUNT * 3;
	let q = f * JOINT_COUNT * 4;
	let ahead = q_rotate([quat[q], quat[q + 1], quat[q + 2], quat[q + 3]], [0.0, 0.0, 1.0]);
	let facing = if hypot(&[ahead[0], ahead[2]]) < UPRIGHT { if ahead[1] > 0.0 { "up".to_string() } else { "down".to_string() } } else { ns(rem(round(atan2(ahead[0], ahead[2]) * 180.0 / std::f64::consts::PI) + 360.0, 360.0)) };
	format!("hips [{}] facing {}", [pos[p], pos[p + 1], pos[p + 2]].map(r2).iter().map(|x| ns(*x)).collect::<Vec<_>>().join(", "), facing)
}
fn thin(frames: &[f64], k: usize) -> Vec<f64> {
	if frames.len() <= k {
		return frames.to_vec();
	}
	(0..k).map(|i| frames[round(i as f64 * (frames.len() - 1) as f64 / (k - 1) as f64) as usize]).collect()
}
/// factsOf({ clip, spec, told, ids }).
pub fn facts_of_v(clip: &JsVal, spec: &JsVal, told: &[JsVal], ids: &JsVal) -> JsVal {
	let frames = or_n(clip.get("frameCount"), 0.0);
	let last = max2(0.0, frames - 1.0);
	let name = |id: &str| { let v = ids.get(id); if truthy(v) && v.str() != Some(id) { format!("{id} ({})", js_string(v)) } else { id.to_string() } };
	let mut actions = Ob::new();
	let mut bodies = Ob::new();
	for (id, list) in entries(spec) {
		let at = frames_of(&list, last);
		if !at.is_empty() {
			let text = at.iter().enumerate().map(|(k, (f, verbs))| format!("{}-{} {}", ns(*f), ns(if k + 1 < at.len() { max2(*f, at[k + 1].0 - 1.0) } else { last }), verbs.join(", "))).collect::<Vec<_>>().join("; ");
			actions.set(&name(&id), s(text));
		}
	}
	for c in arr(clip.get("characters")) {
		let (pos, quat) = (fl(c.get("pos")), fl(c.get("quat")));
		let fu = frames as usize;
		if frames == 0.0 || frames.is_nan() || pos.len() < fu * JOINT_COUNT * 3 || quat.len() < fu * JOINT_COUNT * 4 {
			continue;
		}
		let cid = js_string(c.get("id"));
		let mut list: Vec<f64> = vec![0.0];
		list.extend(frames_of(spec.get(&cid), last).iter().map(|(f, _)| *f));
		list.push(last);
		let mut uniq: Vec<f64> = Vec::new();
		for f in list {
			if !uniq.contains(&f) {
				uniq.push(f);
			}
		}
		uniq.sort_by(|x, y| cmp_num(x - y));
		let fr = thin(&uniq, MAX_FRAMES);
		bodies.set(&name(&cid), s(fr.iter().map(|f| format!("f{} {}", ns(*f), hips_at(&pos, &quat, *f as usize))).collect::<Vec<_>>().join("; ")));
	}
	let rows: Vec<JsVal> = if told.len() > MAX_ROWS { let mut r = told[..MAX_ROWS].to_vec(); r.push(s(format!("and {} more", told.len() - MAX_ROWS))); r } else { told.to_vec() };
	let mut ob = Ob::new().with("frames", n(frames)).with("seconds", n(round(frames / or_n(clip.get("fps"), 24.0) * 10.0) / 10.0)).with("actions", actions.done()).with("bodies", bodies.done());
	if !rows.is_empty() {
		ob.set("rows", a(rows));
	}
	ob.done()
}
/// `factsOf({ clip, spec, told = [], ids = {} })`.
pub fn facts_of(arg0: &JsVal) -> Res<JsVal> {
	let told = if arg0.get("told").is_nullish() && matches!(arg0.get("told"), JsVal::Undef) { vec![] } else { arr(arg0.get("told")).to_vec() };
	let ids = if matches!(arg0.get("ids"), JsVal::Undef) { o(vec![]) } else { arg0.get("ids").clone() };
	Ok(facts_of_v(arg0.get("clip"), arg0.get("spec"), &told, &ids))
}
fn facts_since(was: &JsVal, now: &JsVal) -> JsVal {
	let differ = |key: &str| {
		let mut all: Vec<String> = keys(was.get(key));
		for k in keys(now.get(key)) {
			if !all.contains(&k) {
				all.push(k);
			}
		}
		all.into_iter().filter(|id| !crate::studio::attach::same_key(was.get(key).get(id), now.get(key).get(id))).collect::<Vec<_>>()
	};
	let (bodies, actions) = (differ("bodies"), differ("actions"));
	let frames = !crate::studio::attach::same_key(was.get("frames"), now.get("frames"));
	if frames || !bodies.is_empty() || !actions.is_empty() {
		let mut ob = Ob::new();
		if frames {
			ob.set("frames", s(format!("{} to {}", js_string(was.get("frames")), js_string(now.get("frames")))));
		}
		if !bodies.is_empty() {
			ob.set("bodies", strs(&bodies));
		}
		if !actions.is_empty() {
			ob.set("actions", strs(&actions));
		}
		ob.done()
	} else {
		o(vec![("same", b(true))])
	}
}
/// factsAnswer(job, done, first): the fields of the answer; job.toldFacts is set as the JS sets it.
pub fn facts_answer_v(job: &mut JsVal, done: &JsVal, first: bool) -> JsVal {
	let latest = job.get("facts").clone();
	let told = job.get("toldFacts").clone();
	if !truthy(&latest) || (if first { truthy(&told) } else { !truthy(done.get("frames")) }) {
		return o(vec![]);
	}
	set(job, "toldFacts", latest.clone());
	let lf = latest.get("facts");
	let rows = lf.get("rows").clone();
	let mut facts = lf.clone();
	del(&mut facts, "rows");
	if first {
		return o(vec![("facts", Ob::new().with("compile", latest.get("n").clone()).spread(&facts).done())]);
	}
	if !truthy(&told) {
		return o(vec![("facts", Ob::new().with("compile", latest.get("n").clone()).spread(lf).done())]);
	}
	let since = facts_since(told.get("facts"), lf);
	let mut f = Ob::new().with("compile", latest.get("n").clone());
	if !truthy(since.get("same")) {
		f = f.spread(&facts);
	}
	if truthy(&rows) {
		f.set("rows", rows);
	}
	o(vec![("facts", f.done()), ("factsSince", Ob::new().with("compile", told.get("n").clone()).spread(&since).done())])
}
/// `factsAnswer(job, done = null, first = false)`.
pub fn facts_answer(job: &JsVal, done: &JsVal, first: &JsVal) -> Res<JsVal> {
	let mut j = job.clone();
	Ok(facts_answer_v(&mut j, done, truthy(first)))
}
/// `stateOf(job)`.
pub fn state_of(job: &JsVal) -> Res<JsVal> {
	Ok(s(if truthy(job.get("ended")) {
		"the writer has ended; the install waits for the scene, and motion_result answers it".to_string()
	} else {
		format!(
			"being written, not installed: {}{}",
			if truthy(job.get("drafted")) && !truthy(job.get("told")) { "draft made (motion_result answers it), " } else { "" },
			if truthy(job.get("facts")) { format!("compile {} went through", js_string(job.get("facts").get("n"))) } else { "no compile yet".into() }
		)
	}))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("factsOf", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = facts_of(&arg0);
			call.done(result_)
		}),
		("factsAnswer", |call: &mut Call| {
			let mut job: JsVal = call.arg(0);
			let done: JsVal = call.arg(1);
			let first: JsVal = call.arg(2);
			let r = facts_answer_v(&mut job, &done, truthy(&first));
			call.put(0, &job);
			call.done::<JsVal>(Ok(r))
		}),
		("stateOf", |call: &mut Call| {
			let job: JsVal = call.arg(0);
			let result_ = state_of(&job);
			call.done(result_)
		}),
	]
}
