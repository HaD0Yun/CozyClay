//! The finish look of the viewport's and the picture's list (PORT-BIND.md). Owner: lane bind-finish.
//!
//! stage-finish-view.jsx chooses it (`FinishSetting`: plain for a box project, toon by the view setting, else none;
//! cc-gpu `composite::look_for`) and stage-finish.js runs it; in the list it is `Look::passes`: one `stage-finish.js`
//! pass (`cc_gpu::finish::stage_pass`) the graph's slots prepass, marks and toon read. The list keeps the stage's own
//! tone and exposure and its own lines: the graph draws the finish's beauty from it as `render` does.
use super::EditorShow;
use cc_doc::json::Value;
use cc_gpu::frame::Pass;

/// The view setting's default ("Toon look", remembered per browser, on unless switched off).
pub const TOON_DEFAULT: bool = true;

/// The screen passes of the look for a project of `form` (the document's `form`: "box" or "human") with the view
/// setting `toon_on`.
pub fn passes_for(form: Option<&str>, toon_on: bool) -> Vec<Pass> {
	cc_gpu::composite::look_for(form, toon_on).and_then(cc_gpu::finish::stage_pass).into_iter().collect()
}

/// The screen passes of the look for `stage` (the active scene's `stage`) as the editor shows it. Neither the stage
/// nor `EditorShow` holds the project's form or the view setting: this answers the setting's default for a human
/// project (toon). A caller that has the document calls [`passes_for`] with its `form`.
pub fn passes(stage: &Value, show: &EditorShow) -> Vec<Pass> {
	let _ = (stage, show);
	passes_for(None, TOON_DEFAULT)
}
