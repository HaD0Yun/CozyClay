//! One immutable project per export, contact sheet or still. The CLI borrows the
//! open project, and the web module owns it until the caller closes its handle.
//! Reuse the normalized scene and camera tracks. Each picture still poses its
//! cast, applies the requested camera, and draws its own lights and overlays.
use super::{camera_with_tracks, view_doc, Picture, Refused, View};
use cc_doc::json::Value;
use cc_view::page::session::ViewDocument;
use cc_view::scene::{EditorShow, SceneDraw};
use cc_view::types::{CamState, Setup, ViewCams};
use std::borrow::Cow;
use std::cell::OnceCell;

pub struct PictureSource<'a> {
	project: Cow<'a, Value>,
	active: OnceCell<ViewDocument>,
}

impl<'a> PictureSource<'a> {
	pub fn new(project: &'a Value) -> Self {
		Self { project: Cow::Borrowed(project), active: OnceCell::new() }
	}

	#[cfg(target_arch = "wasm32")]
	pub(crate) fn owned(project: Value) -> PictureSource<'static> {
		PictureSource { project: Cow::Owned(project), active: OnceCell::new() }
	}

	pub(crate) fn project(&self) -> &Value {
		self.project.as_ref()
	}

	pub(crate) fn view(&self) -> Result<&ViewDocument, Refused> {
		let doc = self.active.get_or_init(|| ViewDocument::new(view_doc(self.project())));
		if doc.scene().is_null() {
			return Err(Refused::Invalid("the document has no scene".into()));
		}
		Ok(doc)
	}

	pub(crate) fn camera(&self, p: &Picture) -> Result<CamState, Refused> {
		let doc = self.view()?;
		let tracks = (!matches!(p.view, View::Camera(_))).then(|| doc.tracks());
		camera_with_tracks(doc.scene(), &p.view, p.frame, p.width, p.height, tracks)
	}

	pub(crate) fn draw(&self, p: &Picture, cam: CamState) -> Result<SceneDraw, Refused> {
		let doc = self.view()?;
		let (w, h) = (p.width as f64, p.height as f64);
		let frame_count = doc.scene().path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32;
		let setup = Setup {
			window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h],
			main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count,
		};
		let cams = ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
		Ok(cc_view::scene::draw_at(doc, p.frame, &cams, &setup, &EditorShow::default()))
	}
}
