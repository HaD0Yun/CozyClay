//! The finish look of the viewport's and the picture's list (PORT-BIND.md). Owner: lane bind-finish.
//!
//! stage-finish-view.jsx chooses it (`FinishSetting`: plain for a box project, toon by the view setting, else none;
//! cc-gpu `composite::look_for`) and stage-finish.js runs it; in the list it is `Look::passes`: one `stage-finish.js`
//! pass (`cc_gpu::finish::stage_pass`) the graph's slots prepass, marks and toon read. The list keeps the stage's own
//! tone and exposure and its own lines: the graph draws the finish's beauty from it as `render` does. With the look off,
//! the stage's contact occlusion (stage-sky.jsx installs stage-occlusion.js while the stage look's `ao` > 0) is the
//! `stage-occlusion.js` pass (`cc_gpu::graph::occlusion_pass::pass`) the graph's slot occlusion reads.
use super::EditorShow;
use cc_doc::json::Value;
use cc_gpu::frame::Pass;

/// The view setting's default ("Toon look", remembered per browser, on unless switched off).
pub const TOON_DEFAULT: bool = true;

/// The screen passes of the look for `stage` (the active scene's `stage`) in a project of `form` (the document's
/// `form`: "box" or "human") with the view setting `toon_on`: the finish, or with no finish the contact occlusion
/// when normalizeLighting's `ao` is above 0 (both finish looks turn it off).
pub fn passes_for(stage: &Value, form: Option<&str>, toon_on: bool) -> Vec<Pass> {
	match cc_gpu::composite::look_for(form, toon_on) {
		Some(look) => cc_gpu::finish::stage_pass(look).into_iter().collect(),
		None => {
			let lighting = cc_gpu::lights::normalize_lighting_opt(stage.get("lighting"));
			cc_gpu::graph::occlusion_pass::pass(lighting.get("ao").and_then(Value::as_f64).unwrap_or(0.0)).into_iter().collect()
		}
	}
}

/// The screen passes of the look for `stage` (the active scene's `stage`) as the editor shows it. Neither the stage
/// nor `EditorShow` holds the project's form or the view setting: this answers the setting's default for a human
/// project (toon). A caller that has the document calls [`passes_for`] with its `form` and the setting.
pub fn passes(stage: &Value, show: &EditorShow) -> Vec<Pass> {
	let _ = show;
	passes_for(stage, None, TOON_DEFAULT)
}
