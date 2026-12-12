//! The native application and the command line share the project, camera
//! sampling and GPU path. Each platform supplies its own encoder.
use super::{pipe, with_renderer};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_gpu::frame::{DrawList, FrameSource, GpuError, RangeReport, Renderer, Target, VideoSink};
use cc_viewport::picture::{Picture, PictureSource, Refused};

pub(super) fn refused(error: Refused) -> KernelError {
	match error {
		Refused::NotFound(m) => KernelError::new(ErrorCode::NotFound, m),
		Refused::Invalid(m) => KernelError::new(ErrorCode::InvalidArgument, m),
	}
}

struct Sequence<'a> {
	source: PictureSource<'a>,
	picture: Picture,
	refusal: Option<KernelError>,
}

impl FrameSource for Sequence<'_> {
	fn frame(&mut self, frame: u32) -> Result<DrawList, GpuError> {
		self.picture.frame = frame;
		self.source.export(&self.picture).map(|(list, _, _)| list).map_err(|why| {
			let error = self.refusal.get_or_insert_with(|| refused(why));
			GpuError(error.message.clone())
		})
	}
}

/// Render through the last frame, inclusive. The encoder lives entirely on
/// the encoding thread, including setup and teardown of any native runtime.
/// Only its finished product crosses back to the device thread.
pub fn render_video<S: VideoSink, T: Send>(
	doc: &Value,
	first: Picture,
	last: u32,
	fps: f32,
	open: impl FnOnce() -> Result<S, String> + Send,
	finish: impl FnOnce(S) -> Result<T, String> + Send,
) -> KernelResult<(RangeReport, T)> {
	let start = first.frame;
	let target = Target { width: first.width, height: first.height };
	let mut sequence = Sequence { source: PictureSource::new(doc), picture: first, refusal: None };
	with_renderer(|renderer| {
		pipe::encode(open, finish, |sink| {
			renderer.render_range(&mut sequence, start, last, fps, target, sink).map_err(|e| {
				sequence.refusal.take().unwrap_or_else(|| KernelError::new(ErrorCode::Io, e.0))
			})
		})
	})
}
