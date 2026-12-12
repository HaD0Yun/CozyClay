//! bin/agent/motion-left.mjs (17 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_left
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use crate::studio::scene::{js_trim, local};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const LEFT: usize = 1200;
/// text.slice(0, room) on UTF-16 units.
pub fn slice16(text: &str, from: usize, to: usize) -> String {
	let u: Vec<u16> = text.encode_utf16().collect();
	let to = to.min(u.len());
	let from = from.min(to);
	String::from_utf16_lossy(&u[from..to])
}
pub fn len16(text: &str) -> usize {
	text.encode_utf16().count()
}
fn fit(text: &str, room: usize) -> String {
	let len = len16(text);
	if len <= room {
		return text.to_string();
	}
	js_trim(&format!("{} [cut: {} more characters not kept]", js_trim(&slice16(text, 0, room)), len - room)).to_string()
}
fn cut(text: &JsVal) -> Option<String> {
	let t = text.str()?;
	if js_trim(t).is_empty() {
		return None;
	}
	Some(fit(js_trim(t), LEFT))
}
/// leftOf(record): { report?, missing? } or null.
pub fn left_of_v(record: &JsVal) -> JsVal {
	let report = cut(record.get("report"));
	let missing = if local::x_has_missing_line(&report.clone().map(s).unwrap_or(U)) { None } else { cut(record.get("missing")) };
	if report.is_none() && missing.is_none() {
		return NULL;
	}
	let mut ob = Ob::new();
	if let Some(r) = report {
		ob.set("report", s(r));
	}
	if let Some(m) = missing {
		ob.set("missing", s(m));
	}
	ob.done()
}
/// `leftOf(record)`.
pub fn left_of(record: &JsVal) -> Res<JsVal> {
	Ok(left_of_v(record))
}
/// leftText(left).
pub fn left_text_of(left: &JsVal) -> String {
	if !truthy(left) {
		return String::new();
	}
	let mut parts = vec!["What the writer of that motion wrote (of the motion as it made it; anything changed since is not in it):".to_string()];
	for (k, label) in [("design", "its design: "), ("report", "its report: "), ("missing", "what it said the engine could not express: ")] {
		if truthy(left.get(k)) {
			parts.push(format!("{label}{}", js_string(left.get(k))));
		}
	}
	parts.join("\n")
}
/// `leftText(left)`.
pub fn left_text(left: &JsVal) -> Res<JsVal> {
	Ok(s(left_text_of(left)))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("leftOf", |call: &mut Call| {
			let record: JsVal = call.arg(0);
			let result_ = left_of(&record);
			call.done(result_)
		}),
		("leftText", |call: &mut Call| {
			let left: JsVal = call.arg(0);
			let result_ = left_text(&left);
			call.done(result_)
		}),
	]
}
