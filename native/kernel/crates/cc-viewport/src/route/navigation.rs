//! Held editor navigation changes the camera, never the time or document.
//! The stage owns this state and passes all its view requests through it.
use super::{receive, with_session};
use crate::list::Report;
use crate::paint::{session_draw, session_list, session_picture, Frame};
use cc_doc::json::Value;
use cc_gpu::frame::DrawList;
use cc_view::scene::{build::camera_of, SceneDraw};
use std::borrow::Cow;

#[derive(Default)]
pub struct Navigation {
	view: Option<String>,
	scene: Option<(u32, SceneDraw)>,
}

impl Navigation {
	/// A new asset or surface arrives outside the view protocol.
	pub fn clear(&mut self) {
		self.view = None;
		self.scene = None;
	}

	/// Consume the typed answer directly. Only the input handler knows if all
	/// events were pure camera moves. A request's cameraOnly hint is insufficient.
	pub fn apply(&mut self, text: &str) -> Result<(), String> {
		let (request, answer) = receive(text);
		let view = answer.as_ref().ok().and_then(|a| moving_view(&request, a));
		if self.view.as_deref() != view {
			self.clear();
			self.view = view.map(String::from);
		}
		answer.map(|_| ())
	}

	pub fn list(&mut self, view: &str) -> Result<(DrawList, Report, Frame), String> {
		with_session(view, |s| {
			if self.view.as_deref() != Some(view) || s.look_through_shot || !s.pressed || s.eye.gesture.is_none() {
				self.clear();
				return session_list(s);
			}
			if self.scene.as_ref().is_some_and(|(frame, _)| *frame != s.frame) {
				self.scene = None;
			}
			let (_, draw) = self.scene.get_or_insert_with(|| (s.frame, session_draw(s)));
			draw.list.camera = camera_of(&s.eye.cam);
			// Rebuild handles, labels, crop and editor marks for this camera.
			session_picture(s, Cow::Borrowed(draw))
		})
	}
}

fn moving_view<'a>(request: &'a Value, result: &Value) -> Option<&'a str> {
	if request.get("method")?.as_str()? != "view.event"
		|| !result.get("navigating")?.as_bool()?
		|| result.get("cursor").is_none() || result.get("state").is_some()
	{
		return None;
	}
	request.get("params")?.get("view")?.as_str()
}

#[cfg(test)]
mod tests {
	use super::*;

	const OPEN: &str = r#"{"id":1,"method":"view.open","params":{"view":"nav",
		"setup":{"window":[800,600],"dpr":1,"canvas":[0,0,800,600],"buffer":[800,600],"mainPane":[0,0,800,600],"frameCount":48},
		"state":{"activeIs":"editor","frame":0,"doc":{"activeSceneId":"s","scene":{"id":"s","name":"s","objects":[]}}},
		"chrome":{"leftColumn":null,"rightColumn":null,"topbar":null,"dock":null},"planZoom":1}}"#;

	fn event(nav: &mut Navigation, event: &str) {
		let text = format!(r#"{{"method":"view.event","params":{{"view":"nav","cameraOnly":true,"events":[{event}]}}}}"#);
		nav.apply(&text).unwrap();
	}

	#[test]
	fn only_held_moves_reuse_the_scene_and_each_camera_is_current() {
		let mut nav = Navigation::default();
		nav.apply(OPEN).unwrap();
		event(&mut nav, r#"{"type":"mousePressed","button":"right","buttons":2,"x":400,"y":300}"#);
		assert!(nav.view.is_none());
		let mut last = nav.list("nav").unwrap().0.camera.world;
		for x in [410, 430, 475] {
			event(&mut nav, &format!(r#"{{"type":"mouseMoved","button":"right","buttons":2,"x":{x},"y":300}}"#));
			assert_eq!(nav.view.as_deref(), Some("nav"));
			let actual = nav.list("nav").unwrap();
			assert!(nav.scene.is_some());
			assert_ne!(actual.0.camera.world, last);
			last = actual.0.camera.world;
			let fresh = crate::route::page_list("nav").unwrap();
			assert_eq!(format!("{actual:?}"), format!("{fresh:?}"));
		}
		// A mixed input batch must invalidate even if the caller requested cameraOnly.
		event(&mut nav, r#"{"type":"mouseMoved","button":"right","buttons":2,"x":490,"y":300},{"type":"frame","frame":7}"#);
		assert!(nav.scene.is_none());
		event(&mut nav, r#"{"type":"mouseMoved","button":"right","buttons":2,"x":500,"y":300}"#);
		nav.list("nav").unwrap();
		assert_eq!(nav.scene.as_ref().unwrap().0, 7);
		event(&mut nav, r#"{"type":"mouseReleased","button":"right","buttons":0,"x":500,"y":300}"#);
		assert!(nav.scene.is_none());
	}

	#[test]
	fn external_changes_and_rejected_requests_discard_the_scene() {
		let mut nav = Navigation::default();
		for invalid in [None, Some("{"), Some(r#"{"method":"unknown"}"#)] {
			nav.apply(OPEN).unwrap();
			event(&mut nav, r#"{"type":"mousePressed","button":"left","modifiers":1,"buttons":1,"x":400,"y":300}"#);
			event(&mut nav, r#"{"type":"mouseMoved","button":"left","modifiers":1,"buttons":1,"x":430,"y":300}"#);
			nav.list("nav").unwrap();
			assert!(nav.scene.is_some());
			if let Some(request) = invalid {
				assert!(nav.apply(request).is_err());
			} else {
				nav.clear();
			}
			assert!(nav.view.is_none() && nav.scene.is_none());
		}
	}
}
