//! Furniture slot `shot_inset` (furniture/mod.rs). Owner: lane bind-furniture-stage (PORT-BIND.md).
//!
//! The JS original: dualview.jsx `DualRender`'s second pictures: in the editor view and in look-through the inset
//! pane (`insetPane`) shows the plan camera's draw (`drawVisibleInset(planCam, planPane)`: the document and the plan
//! board on PLAN_LAYER, no GIZMO_LAYER); the shot preview card (`drawPreviewCard`) shows the shot camera's draw
//! without GIZMO_LAYER, fitted to the output aspect. Both are the same scene drawn a second time with another camera.
//!
//! The choice (PORT-BIND.md "an Overlay::Image of a second picture or a second draw"): a SECOND DRAW. The inset is
//! the same draw list drawn again by the same pass graph with the inset's camera and layers into its own target,
//! then laid on the main picture as an `Overlay::Image` at the inset's rectangle. This slot answers what that
//! second draw is (`inset`): the pane, the camera, which furniture it carries. Drawing it is the page binder's
//! (cc-viewport paint.rs, lane bind-input: a slot cannot render); until the binder draws it, `draw` adds nothing.
use super::plan_board;
use super::shot_ghost::stage_graph::Stage;
use super::{Ctx, Furniture};
use crate::page::session::Studio;
use crate::types::CamState;
use cc_doc::json::Value;

/// Which camera an inset draws with.
#[derive(Debug, Clone, PartialEq)]
pub enum InsetCamera {
	/// The plan camera (the session's `plan`), PLAN_LAYER furniture (the board) and no GIZMO_LAYER.
	Plan(Option<CamState>),
}

/// The second draw of the page: where it goes (CSS pixels of the page, as `Setup` keeps the panes) and with what.
#[derive(Debug, Clone)]
pub struct Inset {
	pub pane: [f64; 4],
	pub camera: InsetCamera,
}

/// dualview.jsx: the inset is drawn when its pane is at least 2 px wide (`drawVisibleInset`), with the plan camera
/// in the editor and look-through branches (the poser branch, IK mode, is the pose plan's).
pub fn inset(studio: &Studio) -> Option<Inset> {
	let pane = studio.setup.inset_pane;
	(pane[2] >= 2.0 && pane[3] >= 2.0).then(|| Inset { pane, camera: InsetCamera::Plan(studio.plan.clone()) })
}

/// The plan board the inset's draw carries (PLAN_LAYER furniture).
pub fn inset_furniture(studio: &Studio) -> Vec<Stage> {
	match inset(studio) {
		Some(_) => plan_board::stages(studio),
		None => Vec::new(),
	}
}

/// What the measure reads: the inset pane, whether it is drawn, and its camera.
pub fn record(studio: &Studio) -> Value {
	let i = inset(studio);
	Value::obj(vec![
		("insetPane", Value::Arr(studio.setup.inset_pane.iter().map(|v| Value::Num(*v)).collect())),
		("shown", Value::Bool(i.is_some())),
		("camera", Value::str(if i.is_some() { "plan" } else { "none" })),
	])
}

pub fn draw(_ctx: &Ctx) -> Furniture {
	Furniture::default()
}
