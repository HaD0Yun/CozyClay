//! cc-render: a CPU rasteriser for the box-project look (CONTRACT.md, "Render look"). Measure lane.
//!
//! Draws what cc-measure measures: the interpreted objects' boxes and the box people at a frame, flat solid
//! colours, a ground plane and one fixed shade per face direction so depth reads. Integer and IEEE arithmetic
//! only (cc_doc::math for anything else), so the pixels are the same natively and in WASM.

use cc_doc::{Document, KernelError, KernelResult};
use cc_measure::Camera;

pub mod png;

/// An image: rows top to bottom, 4 bytes per pixel (red, green, blue, alpha), no premultiplication.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
}

/// What a picture looks through.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
	/// The camera of the shot with this id at the request's frame (cc_measure::camera_at).
	Shot(String),
	/// The shot that owns the request's frame; `NotFound` when none does.
	ShotAtFrame,
	/// Straight down on the whole set and cast, north (+z) up, fitted to the picture: a floor plan.
	Plan,
	/// A camera given in the request.
	Free(Camera),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderRequest {
	pub view: View,
	pub frame: u32,
	/// Pixels, 16 to 4096 each.
	pub width: u32,
	pub height: u32,
}

/// One frame. `InvalidArgument` for a size outside 16..4096, `NotFound` for an unknown shot.
pub fn render(_doc: &Document, _request: &RenderRequest) -> KernelResult<Image> {
	Err(KernelError::not_built("cc_render::render"))
}

/// Several frames of one view as tiles of one picture, left to right then top to bottom, each tile with its
/// frame number drawn in a corner: what the agent's `render sheet` shows. `frames` holds 1 to 8 frames.
pub fn render_sheet(_doc: &Document, _view: &View, _frames: &[u32], _width: u32, _height: u32) -> KernelResult<Image> {
	Err(KernelError::not_built("cc_render::render_sheet"))
}

/// Frames `from..=to` of a view as PNG files `<dir>/frame-000000.png` (the frame number, six digits), written
/// one by one; answers the file paths in frame order. Native only: `ErrorCode::Unsupported` in WASM.
pub fn render_frames(_doc: &Document, _view: &View, _from: u32, _to: u32, _width: u32, _height: u32, _dir: &str) -> KernelResult<Vec<String>> {
	Err(KernelError::not_built("cc_render::render_frames"))
}

/// The PNG bytes of an image (8-bit RGBA, no interlace). The same image gives the same bytes on every machine.
pub fn encode_png(image: &Image) -> Vec<u8> {
	png::encode(image.width, image.height, &image.rgba)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::model::Form;
	use cc_doc::ErrorCode;

	#[test]
	fn unbuilt_render_answers_an_error_value() {
		let request = RenderRequest { view: View::Plan, frame: 0, width: 64, height: 36 };
		assert_eq!(render(&Document::new_project(Form::Box), &request).unwrap_err().code, ErrorCode::NotBuilt);
	}
}
