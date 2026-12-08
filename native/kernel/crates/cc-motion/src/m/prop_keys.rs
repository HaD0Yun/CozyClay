//! engine-simple/prop-keys.js (41 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion prop_keys` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

const SHOWN: [&str; 2] = ["hide", "show"];

/// A JS sort comparator's answer as an order (NaN: equal, as the JS's sort reads it).
pub fn order(v: f64) -> std::cmp::Ordering {
	if v < 0.0 {
		std::cmp::Ordering::Less
	} else if v > 0.0 {
		std::cmp::Ordering::Greater
	} else {
		std::cmp::Ordering::Equal
	}
}

/// `eased(k, f, from = k.f)`: how far key k is through its change on frame f, eased.
pub fn eased(k: &PropKey, f: f64, from: f64) -> Res<f64> {
	let over = k.over.unwrap_or(12.0);
	let name = k.ease.clone().unwrap_or_else(|| "inout".into());
	let Some(e) = Ease::by_name(&name) else { return jsv::fail("EASE[k.ease] is not a function") };
	Ok(e.at(if over > 0.0 { (f - from) / over } else { 1.0 }))
}

/// placeOf(k, f): the place and turn { c, q } key k gives its prop on frame f.
fn place_of(k: &PropKey, f: f64) -> Res<(V3, Q)> {
	let u = eased(k, f, k.f.unwrap_or(f64::NAN))?;
	let r = match k.axis {
		Some(axis) => q_axis_angle(norm(axis), rad(k.deg.unwrap_or(f64::NAN)) * u),
		None => Q_IDENTITY,
	};
	let c0 = k.c0.unwrap_or([f64::NAN; 3]);
	let c = if k.verb.as_deref() == Some("tip") {
		let pivot = k.pivot.unwrap_or([f64::NAN; 3]);
		add(pivot, q_rotate(r, sub(c0, pivot)))
	} else if let Some(to) = k.to {
		mix_v(c0, to, u)
	} else {
		c0
	};
	Ok((c, q_mul(r, k.q0.unwrap_or([f64::NAN; 4]))))
}

/// `keyPose(p, k, f)`: the place and turn { c, q } that key k (one of p.keys, driving free prop p on frame f) gives p.
/// k gets its start (c0, q0) on the first frame it drives p.
pub fn key_pose(p: &mut Prop, k: &mut PropKey, f: f64) -> Res<JsVal> {
	if k.c0.is_none() {
		let me = k.to_js();
		let mine = p.keys.as_ref().and_then(|ks| ks.iter().position(|x| x == &*k)); // k is one of p.keys: the same object
		let prev = if p.drove_at == Some(f - 1.0) && p.drove.as_ref().is_some_and(|d| *d != me) { p.drove.clone() } else { None };
		let (c, q) = match prev {
			Some(d) => place_of(&PropKey::from_js(&d), f)?,
			None => (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4])),
		};
		k.c0 = Some(c);
		k.q0 = Some(q);
		if let (Some(i), Some(ks)) = (mine, p.keys.as_mut()) {
			ks[i] = k.clone();
		}
	}
	p.drove = Some(k.to_js());
	p.drove_at = Some(f);
	let (c, q) = place_of(k, f)?;
	Ok(jsv::obj(vec![("c", jsv::v3(c)), ("q", jsv::q4(q))]))
}

/// `propKeys(acts)`: a prop's actions as { keys: its motion keys, shownKeys: its hide / show keys }, each by frame.
pub fn prop_keys(acts: &JsVal) -> Res<JsVal> {
	let list = jsv::items(acts);
	let verb = |a: &JsVal| a.get("1").str().is_some_and(|v| SHOWN.contains(&v));
	let mut keys: Vec<JsVal> = list
		.iter()
		.filter(|a| !verb(a))
		.map(|a| {
			let o = a.get("2");
			jsv::merge(&jsv::obj(vec![("f", a.get("0").clone()), ("verb", a.get("1").clone())]), if *o == JsVal::Undef { &JsVal::Undef } else { o })
		})
		.collect();
	keys.sort_by(|a, b| order(jsv::num(a.get("f")) - jsv::num(b.get("f"))));
	let mut shown: Vec<JsVal> = list.iter().filter(|a| verb(a)).map(|a| jsv::obj(vec![("f", a.get("0").clone()), ("verb", a.get("1").clone())])).collect();
	shown.sort_by(|a, b| order(jsv::num(a.get("f")) - jsv::num(b.get("f"))));
	Ok(jsv::obj(vec![("keys", jsv::arr(keys)), ("shownKeys", jsv::arr(shown))]))
}

/// `shownAt(p, f)`: 1 when prop p is drawn on frame f, else 0 (shown until a hide key).
pub fn shown_at(p: &Prop, f: f64) -> Res<f64> {
	let Some(keys) = &p.shown_keys else { return jsv::fail("p.shownKeys is undefined") };
	let k = keys.iter().rev().find(|k| k.f.unwrap_or(f64::NAN) <= f);
	Ok(if k.and_then(|k| k.verb.as_deref()) == Some("hide") { 0.0 } else { 1.0 })
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("eased", |call: &mut Call| {
	let mut k: PropKey = call.arg(0);
	let mut f: f64 = call.arg(1);
	let from: Option<f64> = if call.args.get(2).is_none_or(|v| *v == JsVal::Undef) { None } else { Some(call.arg(2)) };
	let result_ = eased(&k, f, from.unwrap_or(k.f.unwrap_or(f64::NAN)));
	call.done(result_)
	}),
	("keyPose", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut k: PropKey = call.arg(1);
	let mut f: f64 = call.arg(2);
	let result_ = key_pose(&mut p, &mut k, f);
	call.put(0, &p);
	call.put(1, &k);
	call.done(result_)
	}),
	("propKeys", |call: &mut Call| {
	let mut acts: JsVal = call.arg(0);
	let result_ = prop_keys(&acts);
	call.done(result_)
	}),
	("shownAt", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut f: f64 = call.arg(1);
	let result_ = shown_at(&p, f);
	call.done(result_)
	}),
	]
}
