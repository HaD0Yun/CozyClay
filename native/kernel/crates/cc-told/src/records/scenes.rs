//! src/scenes.js (501 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_scenes
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only createCharacterEntry, the paths an install of a motion reaches.
//! Exported values of the JS (constants and tables the port defines here): SCENES_VERSION, SCENES_STORAGE_KEY, SCENES_QUARANTINE_KEY, PREVIOUS_SCENES_STORAGE_KEY, LEGACY_SCENE_STORAGE_KEY, LEGACY_SCENES_STORAGE_KEYS, CHARACTER_MODEL_IDS, DEFAULT_CHARACTER_MODEL, NEW_CHARACTER_MODEL, PROXY_FIGURE_MODEL, CHARACTER_KIND_IDS, POSTURES.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `createCharacterEntry(source = null, index = 0)`.
pub fn create_character_entry(source: &JsVal, index: &JsVal) -> Res<JsVal> {
	todo!("records/scenes.createCharacterEntry")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("createCharacterEntry", |call: &mut Call| {
			let source: JsVal = call.arg(0);
			let index: JsVal = call.arg(1);
			let result_ = create_character_entry(&source, &index);
			call.done(result_)
		}),
	]
}
