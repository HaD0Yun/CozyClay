//! src/object-made.js (137 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_object_made
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only madeArgs, the paths an install of a motion reaches.
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::js_trim;
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const NOTE_MAX: usize = 120;
const TEXT_MAX: usize = 80;
fn text(v: &JsVal, max: usize) -> Option<String> {
	let t = v.str()?;
	let t = js_trim(t);
	if t.is_empty() {
		return None;
	}
	Some(crate::agent::motion_left::slice16(t, 0, max))
}
/// madeArgs(args): the made (and note) a create call asks for, as record fields.
pub fn made_args_v(args: &JsVal) -> JsVal {
	let (motion, prop, note) = (text(args.get("made").get("motion"), TEXT_MAX), text(args.get("made").get("prop"), TEXT_MAX), text(args.get("note"), NOTE_MAX));
	let mut ob = Ob::new();
	if motion.is_some() || prop.is_some() {
		let mut m = Ob::new();
		if let Some(x) = motion {
			m.set("motion", s(x));
		}
		if let Some(x) = prop {
			m.set("prop", s(x));
		}
		ob.set("made", m.done());
	}
	if let Some(x) = note {
		ob.set("note", s(x));
	}
	ob.done()
}
/// `madeArgs(args)`.
pub fn made_args(args: &JsVal) -> Res<JsVal> {
	Ok(made_args_v(args))
}
/// freshObjectId(base, existing): the id ledger is the page's (none outside it).
pub fn fresh_object_id(base: &str, existing: &JsVal) -> String {
	let ids: Vec<JsVal> = arr(existing).iter().map(|r| r.get("id").clone()).collect();
	let mut id = base.to_string();
	let mut k = 2;
	while ids.iter().any(|x| x.str() == Some(id.as_str())) {
		id = format!("{base}-{k}");
		k += 1;
	}
	id
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("madeArgs", |call: &mut Call| {
		let args: JsVal = call.arg(0);
		let result_ = made_args(&args);
		call.done(result_)
	})]
}
