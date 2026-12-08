//! The finish look of the viewport's and the picture's list (PORT-BIND.md). Owner: lane bind-finish.
//!
//! stage-finish-view.jsx chooses it (plain for a box project, toon by the view setting, else none) and stage-finish.js
//! runs it; in the list it is `Look::passes` (cc-gpu graph slots prepass, marks, toon, occlusion, composite read them).
//! Answers no pass until bound: the list draws the stock look, as before.
use super::EditorShow;
use cc_doc::json::Value;
use cc_gpu::frame::Pass;

/// The screen passes of the look for `stage` (the active scene's `stage`) as the editor shows it.
pub fn passes(stage: &Value, show: &EditorShow) -> Vec<Pass> {
	let _ = (stage, show);
	Vec::new()
}
