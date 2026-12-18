//! The viewport module's request routing and the page's frame list, outside `web.rs` so that the same code answers
//! the page's module (wasm32) and a native twin of its session (the app's native stage, native/app): one request
//! text in, one answer text out; the session's draw list as the page paints it.
mod navigation;
pub use navigation::Navigation;

use crate::list::Report;
use crate::paint::{session_list, Frame};
use cc_doc::json::{self, Value};
use cc_gpu::frame::DrawList;

/// One request `{ id, method, params }` (JSON text) answered `{ id, ok, result }` or `{ id, ok: false, error }`, as the
/// scene kernel's envelope (CONTRACT.md 15): the `view.*` methods of cc-view's surface.
pub fn call(request: &str) -> String {
	let (req, answer) = receive(request);
	let id = req.get("id").cloned().unwrap_or(Value::Null);
	let out = match answer {
		Ok(result) => Value::obj(vec![("id", id), ("ok", Value::Bool(true)), ("result", result)]),
		Err(message) => Value::obj(vec![("id", id), ("ok", Value::Bool(false)), ("error", Value::obj(vec![("code", Value::str("INVALID_ARGUMENT")), ("message", Value::str(message))]))]),
	};
	out.to_json()
}

fn receive(request: &str) -> (Value, Result<Value, String>) {
	crate::list::bind();
	crate::pose::bind();
	crate::overlays::bind();
	match json::parse(request) {
		Ok(req) => {
			let method = req.get("method").and_then(Value::as_str).unwrap_or("");
			let empty = Value::Obj(Vec::new());
			let params = req.get("params").unwrap_or(&empty);
			let answer = if method == "view.launch" {
				crate::overlays::launch(params)
			} else if crate::stage::METHODS.contains(&method) {
				crate::stage::call(method, params)
			} else if crate::attach::METHODS.contains(&method) {
				crate::attach::call(method, params)
			} else if crate::model_file::METHODS.contains(&method) {
				crate::model_file::call(method, params)
			} else if crate::tr_assets::METHODS.contains(&method) {
				crate::tr_assets::call(method, params)
			} else if crate::sm_picture::METHODS.contains(&method) {
				crate::sm_picture::call(method, params)
			} else if crate::sm_parts::METHODS.contains(&method) {
				crate::sm_parts::call(method, params)
			} else if crate::pose::METHODS.contains(&method) {
				crate::pose::call(method, params)
			} else if crate::rig::METHODS.contains(&method) {
				crate::rig::call(method, params)
			} else if crate::take::METHODS.contains(&method) {
				crate::take::call(method, params)
			} else if crate::motion::METHODS.contains(&method) {
				crate::motion::call(method, params)
			} else if crate::app_math::METHODS.contains(&method) {
				crate::app_math::call(method, params)
			} else if crate::lowvis_viewer::METHODS.contains(&method) {
				crate::lowvis_viewer::call(method, params)
			} else if crate::cast::METHODS.contains(&method) {
				crate::cast::call(method, params)
			} else if crate::shape::METHODS.contains(&method) {
				crate::shape::call(method, params)
			} else if cc_measure::page::METHODS.contains(&method) {
				cc_measure::page::call(method, params)
			} else if cc_measure::page_facts::METHODS.contains(&method) || cc_measure::page_facts::MORE_METHODS.contains(&method) {
				cc_measure::page_facts::call(method, params)
			} else if cc_measure::placement::METHODS.contains(&method) {
				cc_measure::placement::call(method, params)
			} else if cc_measure::page_facts::EXPORT_METHODS.contains(&method) {
				cc_measure::page_facts::call_export(method, params)
			} else if cc_measure::physics::METHODS.contains(&method) {
				cc_measure::physics::call(method, params)
			} else if crate::cast_direction::METHODS.contains(&method) {
				crate::cast_direction::call(method, params)
			} else if crate::fix_read::METHODS.contains(&method) {
				crate::fix_read::call(method, params)
			} else if crate::raw_track::METHODS.contains(&method) {
				crate::raw_track::call(method, params)
			} else if crate::v4_sheet::METHODS.contains(&method) {
				crate::v4_sheet::call(method, params)
			} else if crate::annotate_pen::METHODS.contains(&method) {
				crate::annotate_pen::call(method, params)
			} else if crate::lowvis_studio::METHODS.contains(&method) {
				crate::lowvis_studio::call(method, params)
			} else if crate::shots::METHODS.contains(&method) {
				crate::shots::call(method, params)
			} else if crate::page_math::handles(method) {
				crate::page_math::call(method, params)
			} else if crate::page_camera::METHODS.contains(&method) {
				crate::page_camera::call(method, params)
			} else if crate::sculpt::METHODS.contains(&method) {
				crate::sculpt::call(method, params)
			} else if crate::contact_sheet::METHODS.contains(&method) {
				crate::contact_sheet::call(method, params)
			} else if crate::matte::METHODS.contains(&method) {
				crate::matte::call(method, params)
			} else if method == "poser.handles" {
				Ok(cc_pose::poser::panel_handles())
			} else {
				crate::pose::drawing(params.get("view").and_then(Value::as_str).unwrap_or("main"), || cc_view::page::surface::call(method, params))
			};
			(req, answer)
		}
		Err(e) => (Value::Null, Err(format!("the request is not JSON: {e:?}"))),
	}
}

/// The draw list the page paints for session `view` (web.rs `paint`): Sculpt mode's turntable picture while it is
/// open, else the session's own, with Pose mode's handles and Sculpt mode's part gizmo laid over it.
pub fn page_list(view: &str) -> Result<(DrawList, Report, Frame), String> {
	with_session(view, session_list)
}

fn with_session(view: &str, draw: impl FnOnce(&cc_view::page::session::Studio) -> (DrawList, Report, Frame)) -> Result<(DrawList, Report, Frame), String> {
	cc_view::page::surface::with_view(view, |s| {
		// Pose mode's posed rig in the figure, its handles over the picture (pose.rs)
		crate::pose::bind();
		crate::overlays::bind();
		// Sculpt mode's turntable picture, while it is open, in place of the session's (sm_picture.rs)
		let (mut list, report, frame) = crate::sm_picture::stage_list(view, s).unwrap_or_else(|| crate::pose::drawing(view, || draw(s)));
		crate::pose::decorate(view, s, &mut list);
		// Sculpt mode's part gizmo over the picture, the dragged part where its preview has it (sm_parts.rs)
		crate::sm_parts::decorate(view, s, &mut list);
		(list, report, frame)
	})
}
