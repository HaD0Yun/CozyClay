//! The final picture's draw list of a document at a frame (PORT-BIND.md). Owner: lane bind-video.
//!
//! The chain the kernel's video and stills and the page's export draw: the document at a frame -> cc-view's draw
//! (`scene::draw_at`, the export camera of the frame, no editor furniture, `Layer::PictureOnly`) -> bound as the
//! viewport binds it (list.rs: looks, sculpt meshes from cc-shape, lights with their shadows) -> the finish look of
//! the stage (`Look::passes`) -> cc-gpu's pass graph. Refused until bound.
use cc_doc::json::Value;
use cc_gpu::frame::DrawList;

/// Which camera the picture is drawn through (the kernel's `--view`).
#[derive(Debug, Clone, PartialEq)]
pub enum View {
	/// The shot that owns the frame, or the named shot.
	Shot(Option<String>),
	/// The whole timeline's video: the camera of the shot that owns each frame.
	Timeline,
	/// The plan from above.
	Plan,
}

/// One picture: frame, view and size in pixels.
#[derive(Debug, Clone)]
pub struct Picture {
	pub frame: u32,
	pub view: View,
	pub width: u32,
	pub height: u32,
}

/// The draw list of `doc` (a project document, as the kernel holds it) for `picture`.
pub fn picture_list(doc: &Value, picture: &Picture) -> Result<DrawList, String> {
	let _ = (doc, picture);
	Err("the picture chain is not bound yet (lane bind-video, PORT-BIND.md)".into())
}
