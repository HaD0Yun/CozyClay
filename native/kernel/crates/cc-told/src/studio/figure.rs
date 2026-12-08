//! src/lowvis/studio/figure.js (91 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_figure
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): FIGURE.
//! Left to the host (not ported, PORT-told.md "Not ported"): workerName; lookClash is ported (it has traces).
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;

/// The rig the looks are drawn over.
pub const LOOK_RIG: &str = "x-bot-tpose";
/// The body of each look, as a share of the rig's own body.
const BODY: [(&str, f64); 1] = [("cube", 0.943)];
/// How tall each look stands at the rig's own body with the arms down.
const STANDS: [(&str, f64); 9] = [("block", 1.7385), ("box", 1.8104), ("capsule", 1.8111), ("stick", 1.8046), ("man", 1.7679), ("woman", 1.7635), ("cube", 1.7524), ("slab", 1.7526), ("slab-core", 1.7526)];
const DEFAULT_LOOK: &str = "cube";

fn table(t: &[(&str, f64)], k: &JsVal) -> Option<f64> {
	let key = text(k);
	t.iter().find(|(n, _)| *n == key).map(|(_, v)| *v)
}
/// launchLook(value).
fn launch_look(value: &JsVal) -> JsVal {
	let name = match value {
		JsVal::Str(t) => trim(t).to_string(),
		_ => String::new(),
	};
	if name.is_empty() {
		s(DEFAULT_LOOK)
	} else if name == "block" {
		JsVal::Null
	} else {
		s(name)
	}
}
/// The process environment as the JS reads globalThis.process.env (the two names it reads).
fn process_env() -> JsVal {
	let mut f = Vec::new();
	for k in ["COZYCLAY_FIGURE", "COZYCLAY_MOTION_ENGINE"] {
		if let Ok(v) = std::env::var(k) {
			f.push((k, s(v)));
		}
	}
	obj(f)
}
/// launchValue(env).
fn launch_value(env: &JsVal) -> JsVal {
	let named = match get(env, "COZYCLAY_FIGURE") {
		JsVal::Str(t) => trim(&t).to_string(),
		_ => String::new(),
	};
	if !named.is_empty() {
		s(named)
	} else if same(&get(env, "COZYCLAY_MOTION_ENGINE"), &s("old")) {
		s("block")
	} else {
		s("")
	}
}
/// LAUNCHED: the look of this process's environment (a node process: no page, no worker).
pub fn launched() -> JsVal {
	launch_look(&launch_value(&process_env()))
}
/// `look = LAUNCHED`.
fn look_or(look: &JsVal) -> JsVal {
	if *look == JsVal::Undef {
		launched()
	} else {
		look.clone()
	}
}
/// lookBody as a number.
pub fn body_of(look: &JsVal) -> f64 {
	table(&BODY, &look_or(look)).unwrap_or(1.0)
}
/// The figure as compile-tool reads it: lookBody(figure).
pub fn look_body_n(look: &JsVal) -> f64 {
	body_of(look)
}
/// lookClash(read, env).
pub fn look_clash(read: &JsVal, env: &JsVal) -> Res<JsVal> {
	let drawn = get(read, "figure");
	let own = figure_of(env)?;
	let own = if own.is_nullish() { s("block") } else { own };
	match &drawn {
		JsVal::Str(d) if !same(&drawn, &own) => Ok(s(format!("The Studio page draws rig characters in the look \"{d}\" and this Studio was started for the look \"{}\": a motion is built for the body and the drawn parts of one look, so none was made. Open the page again from this Studio without ?figure= in its address, or start the Studio with COZYCLAY_FIGURE={d}.", text(&own)))),
		_ => Ok(JsVal::Null),
	}
}

/// `standingHeight(character = { model: LOOK_RIG }, drawn = FIGURE)`.
pub fn standing_height(character: &JsVal, drawn: &JsVal) -> Res<JsVal> {
	let character = if *character == JsVal::Undef { obj(vec![("model", s(LOOK_RIG))]) } else { character.clone() };
	let drawn = look_or(drawn);
	if same(&get(&character, "model"), &s(LOOK_RIG)) {
		let st = table(&STANDS, &drawn).unwrap_or(1.7385);
		let bs = num(&body_scale(&character, &JsVal::Undef)?);
		Ok(n(round(st * bs * 1000.0) / 1000.0))
	} else {
		Ok(JsVal::Null)
	}
}

/// `scaleRoom({ min, max }, model, look = LAUNCHED)`.
pub fn scale_room(arg0: &JsVal, model: &JsVal, look: &JsVal) -> Res<JsVal> {
	let (min, max) = (get(arg0, "min"), get(arg0, "max"));
	if !same(model, &s(LOOK_RIG)) {
		return Ok(obj(vec![("min", min), ("max", max)]));
	}
	let m = num(&max);
	let most = max_of(&[1.0, 0.943]);
	Ok(obj(vec![("min", min), ("max", n(max_of(&[m, m * most / body_of(look)])))]))
}

/// `carriedOver(row, stored, look = LAUNCHED)`.
pub fn carried_over(row: &JsVal, stored: &JsVal, look: &JsVal) -> Res<JsVal> {
	let from = match stored {
		JsVal::Num(x) if x.is_finite() && *x > 0.0 => *x,
		_ => 1.0,
	};
	let to = body_of(look);
	if from == to || !same(&get(row, "model"), &s(LOOK_RIG)) {
		return Ok(row.clone());
	}
	let sc = match get(row, "scale") {
		JsVal::Num(x) if x.is_finite() => x,
		_ => 1.0,
	};
	Ok(spread(row, vec![("scale", n(sc * from / to))]))
}

/// `oldMotionEngine(env)`.
pub fn old_motion_engine(env: &JsVal) -> Res<JsVal> {
	Ok(b(same(&get(env, "COZYCLAY_MOTION_ENGINE"), &s("old"))))
}

/// `figureOf(env = globalThis.process?.env)`.
pub fn figure_of(env: &JsVal) -> Res<JsVal> {
	let env = if *env == JsVal::Undef { process_env() } else { env.clone() };
	Ok(launch_look(&launch_value(&env)))
}

/// `lookBody(look = LAUNCHED)`.
pub fn look_body(look: &JsVal) -> Res<JsVal> {
	Ok(n(body_of(look)))
}

/// `bodyScale(character, look = LAUNCHED)`.
pub fn body_scale(character: &JsVal, look: &JsVal) -> Res<JsVal> {
	let sc = match get(character, "scale") {
		JsVal::Num(x) if x.is_finite() => x,
		_ => 1.0,
	};
	Ok(n(sc * if same(&get(character, "model"), &s(LOOK_RIG)) { body_of(look) } else { 1.0 }))
}

/// `scaleOf(size, body = 1)`.
pub fn scale_of(size: &JsVal, body: &JsVal) -> Res<JsVal> {
	let body = if *body == JsVal::Undef { 1.0 } else { num(body) };
	if body == 1.0 {
		return Ok(size.clone());
	}
	Ok(n(round(num(size) / body * 1e6) / 1e6))
}

/// `takeScaleOf(source, model, look = LAUNCHED)`.
pub fn take_scale_of(source: &JsVal, model: &JsVal, look: &JsVal) -> Res<JsVal> {
	let raw = get(&get(source, "spec"), "raw");
	if !truthy(&raw) {
		return Ok(JsVal::Null);
	}
	let sc = or(&get(&raw, "scale"), n(1.0));
	scale_of(&sc, &n(if same(model, &s(LOOK_RIG)) { body_of(look) } else { 1.0 }))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("standingHeight", |call: &mut Call| {
			let character: JsVal = call.arg(0);
			let drawn: JsVal = call.arg(1);
			let result_ = standing_height(&character, &drawn);
			call.done(result_)
		}),
		("scaleRoom", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let model: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = scale_room(&arg0, &model, &look);
			call.done(result_)
		}),
		("carriedOver", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let stored: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = carried_over(&row, &stored, &look);
			call.done(result_)
		}),
		("oldMotionEngine", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = old_motion_engine(&env);
			call.done(result_)
		}),
		("figureOf", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = figure_of(&env);
			call.done(result_)
		}),
		("lookBody", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let result_ = look_body(&look);
			call.done(result_)
		}),
		("bodyScale", |call: &mut Call| {
			let character: JsVal = call.arg(0);
			let look: JsVal = call.arg(1);
			let result_ = body_scale(&character, &look);
			call.done(result_)
		}),
		("scaleOf", |call: &mut Call| {
			let size: JsVal = call.arg(0);
			let body: JsVal = call.arg(1);
			let result_ = scale_of(&size, &body);
			call.done(result_)
		}),
		("takeScaleOf", |call: &mut Call| {
			let source: JsVal = call.arg(0);
			let model: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = take_scale_of(&source, &model, &look);
			call.done(result_)
		}),
		("lookClash", |call: &mut Call| {
			let read: JsVal = call.arg(0);
			let env: JsVal = call.arg(1);
			let result_ = look_clash(&read, &env);
			call.done(result_)
		}),
	]
}
