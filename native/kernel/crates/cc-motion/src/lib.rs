//! cc-motion: the motion engine (src/lowvis/engine-simple, 54 modules) ported one to one, a Rust file per JS module
//! (src/m). The JS is the specification: for the same scene (def) and spec the port gives the same clip, report (aux)
//! and checks, numbers within 1e-5 and words exact (native/kernel/PORT-MOTION.md: the lanes, the pass line, the
//! behaviours ported as they are).
//!
//! Shared and read by every module, changed by none: `types` (scene, spec, clip, report), `state` (the working state
//! the modules pass among themselves), `math` (the JS's arithmetic), `rig` (the 17-joint figure), `js` and `trace`
//! (the check against the JS's recorded calls).
pub mod js;
pub mod oracle;
pub mod math;
pub mod rig;
pub mod state;
pub mod trace;
pub mod types;

pub mod m;
/// The motion3 port (src/motion3), module by module.
pub mod v3;

/// src/motion3 ported one to one, a Rust file per JS module (src/v3/<folder>/<module>.rs).
pub mod v3;

/// The motion3 engine (src/motion3), ported module by module.
pub mod v3;

/// The motion3 engine (src/motion3) ported one to one, a Rust file per JS module.
pub mod v3;

use std::cell::Cell;

thread_local! {
	/// The balance assist's switch for the builds of this thread: None reads the environment as balance.js reads
	/// process.env (LOWVIS_BALANCE_ASSIST=1); a host with no environment (the WASM module) says it per build.
	static BALANCE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// The balance assist's switch for this thread's builds, when a caller set it (`build`'s `balance`).
pub fn balance_switch() -> Option<bool> {
	BALANCE.with(|b| b.get())
}

/// A whole build as a host asks for it: the scene (buildClip's def) and the spec as JSON values, the demo name the
/// clip carries (the spec's own when None), and the balance assist's switch (None: the environment's).
/// -> `{ clip, aux }` in js-value forms (typed arrays `{"$": "f32", "v": [...]}`, NaN, infinities, -0 and undefined
/// as `{"$": ...}`), or `{ thrown: "refusal" | "other", message }` where the JS engine throws (a refusal: an Error
/// whose message starts "engine-simple:", the words the writer reads). Never panics: a panic is a thrown "other".
pub fn build(def: &cc_doc::Value, spec: &cc_doc::Value, demo: Option<&str>, balance: Option<bool>) -> cc_doc::Value {
	use cc_doc::Value;
	use js::{FromJs, ToJs};
	let none = |_: &str, _: usize, _: usize| Vec::new();
	let def_js = js::from_json(def, &none);
	let mut spec_js = js::from_json(spec, &none);
	if let (Some(d), js::JsVal::Obj(fields)) = (demo, &mut spec_js) {
		fields.retain(|(k, _)| k != "demo");
		fields.push(("demo".into(), js::JsVal::Str(d.to_string())));
	}
	let was = BALANCE.with(|b| b.replace(balance));
	let built = std::panic::catch_unwind(|| m::engine::build_clip(&types::Spec::from_js(&spec_js), &types::Def::from_js(&def_js)));
	BALANCE.with(|b| b.set(was));
	let thrown = |kind: &str, message: String| Value::obj(vec![("thrown", Value::str(kind)), ("message", Value::str(message))]);
	match built {
		Ok(Ok(b)) => {
			// clip.demo is the spec's demo as it is (createClip({ demo: spec.demo })): left out where the spec has none
			let mut clip = b.clip.to_js();
			if let js::JsVal::Obj(fields) = &mut clip {
				let demo = spec_js.get("demo").clone();
				fields.iter_mut().filter(|(k, _)| k == "demo").for_each(|(_, x)| *x = demo.clone());
			}
			Value::obj(vec![("clip", js::to_json(&clip)), ("aux", js::to_json(&b.aux.to_js()))])
		}
		Ok(Err(types::Thrown::Refusal(m))) => thrown("refusal", m),
		Ok(Err(types::Thrown::Other(m))) => thrown("other", m),
		Err(p) => thrown("other", format!("panicked: {}", p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())),
	}
}

pub mod v3;
