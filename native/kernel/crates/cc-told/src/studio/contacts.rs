//! src/lowvis/studio/contacts.js (262 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_contacts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `frameOf(p, f)`.
pub fn frame_of(p: &JsVal, f: &JsVal) -> Res<JsVal> {
	todo!("studio/contacts.frameOf")
}

/// `contactsOf(clip, aux = null, look = null)`.
pub fn contacts_of(clip: &JsVal, aux: &JsVal, look: &JsVal) -> Res<JsVal> {
	todo!("studio/contacts.contactsOf")
}

/// `auxOf(scene, spec, clip)`.
pub fn aux_of(scene: &JsVal, spec: &JsVal, clip: &JsVal) -> Res<JsVal> {
	todo!("studio/contacts.auxOf")
}

/// `probesOf(clip, pid, rows, look = null)`.
pub fn probes_of(clip: &JsVal, pid: &JsVal, rows: &JsVal, look: &JsVal) -> Res<JsVal> {
	todo!("studio/contacts.probesOf")
}

/// `contactLine(label, rows)`.
pub fn contact_line(label: &JsVal, rows: &JsVal) -> Res<JsVal> {
	todo!("studio/contacts.contactLine")
}

/// `gapsOf(rows, probes, measured)`.
pub fn gaps_of(rows: &JsVal, probes: &JsVal, measured: &JsVal) -> Res<JsVal> {
	todo!("studio/contacts.gapsOf")
}

/// `gapLine(label, { gaps, within, free = [] })`.
pub fn gap_line(label: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("studio/contacts.gapLine")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("frameOf", |call: &mut Call| {
			let p: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let result_ = frame_of(&p, &f);
			call.done(result_)
		}),
		("contactsOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = contacts_of(&clip, &aux, &look);
			call.done(result_)
		}),
		("auxOf", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let spec: JsVal = call.arg(1);
			let clip: JsVal = call.arg(2);
			let result_ = aux_of(&scene, &spec, &clip);
			call.done(result_)
		}),
		("probesOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let pid: JsVal = call.arg(1);
			let rows: JsVal = call.arg(2);
			let look: JsVal = call.arg(3);
			let result_ = probes_of(&clip, &pid, &rows, &look);
			call.done(result_)
		}),
		("contactLine", |call: &mut Call| {
			let label: JsVal = call.arg(0);
			let rows: JsVal = call.arg(1);
			let result_ = contact_line(&label, &rows);
			call.done(result_)
		}),
		("gapsOf", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let probes: JsVal = call.arg(1);
			let measured: JsVal = call.arg(2);
			let result_ = gaps_of(&rows, &probes, &measured);
			call.done(result_)
		}),
		("gapLine", |call: &mut Call| {
			let label: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = gap_line(&label, &arg1);
			call.done(result_)
		}),
	]
}
