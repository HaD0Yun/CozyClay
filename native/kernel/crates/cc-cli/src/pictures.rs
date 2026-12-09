//! The Studio's pictures for the kernel (PORT-BIND.md, lane bind-video): a document at a frame through cc-view's draw
//! list (cc-viewport picture.rs) drawn by cc-gpu's pass graph on a headless device (Metal on macOS, Vulkan on Linux),
//! read back as RGBA rows top first. The device opens at the first picture asked, once per process. A machine with no
//! GPU adapter, or only a software one, is refused with the cause: nothing falls back to drawing on the CPU.
//!
//! With COZYKERNEL_PICTURES_LOG=<file> each range drawn appends one JSON line to that file: what drew it (`info`) and
//! the frames, so a run that talks to cozykernel through other code (the measuring harness) can record the renderer.
use cc_doc::{Document, ErrorCode, KernelError, KernelResult, Value};
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::{Output, Renderer, Target};
use cc_kernel::{PictureAsk, PictureView, Pictures};
// the exported frame's list: the picture chain's with the lettering of its text cards (export.rs)
use cc_viewport::export::export_list;
use cc_viewport::picture::{Picture, Refused, View};

/// The word a frames answer's `renderer` carries when these pictures drew the frames: only this file writes it.
pub const SIGN: &str = "kernel-picture-cc-gpu";
/// The word a COZYKERNEL_PICTURES_LOG line carries as `tool` when these pictures drew the plan from above (lane
/// plan-picture), and when they drew through a camera the caller gave: only this file writes them.
pub const PLAN_SIGN: &str = "kernel-plan-cc-gpu";
pub const CAMERA_SIGN: &str = "kernel-camera-cc-gpu";

thread_local! {
	/// The thread's device, opened once and kept for the thread's life (or why it could not be). cc-gpu keeps
	/// pipelines per device in thread-local caches keyed by `wgpu::Device`, whose equality compares ids that a later
	/// device can reuse: a second device on the same thread would meet the first one's pipelines. The renderer is never
	/// dropped: dropping a Metal queue while the thread's locals are torn down at exit aborted the process (exit 134
	/// after a written picture).
	static DEVICE: std::cell::RefCell<Option<Result<&'static mut GpuRenderer, String>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` on the thread's renderer, opening it on first use. Refused: no adapter, no device, or an adapter that
/// is the CPU.
pub fn with_renderer<T>(f: impl FnOnce(&mut GpuRenderer) -> KernelResult<T>) -> KernelResult<T> {
	DEVICE.with(|d| {
		let mut d = d.borrow_mut();
		if d.is_none() {
			cc_viewport::list::bind();
			*d = Some(match cc_gpu::Gpu::headless() {
				Ok(gpu) if gpu.adapter.get_info().device_type == wgpu::DeviceType::Cpu => Err(format!("the only GPU adapter is a software one ({}): the pictures are drawn on a GPU, not on the CPU", gpu.adapter.get_info().name)),
				Ok(gpu) => Ok(Box::leak(Box::new(GpuRenderer::new(gpu)))),
				Err(e) => Err(e),
			});
		}
		match d.as_mut().unwrap() {
			Ok(r) => f(r),
			Err(why) => Err(KernelError::new(ErrorCode::Unsupported, format!("no picture: {why}"))),
		}
	})
}

/// The GPU pictures: what the frames drawn so far skipped and took.
#[derive(Default)]
pub struct GpuPictures {
	/// programs the renderer drew around, by name, summed over the frames drawn
	skipped: Vec<(String, u32)>,
	frames: u64,
	draw_ms: f64,
}

impl GpuPictures {
	pub fn new() -> GpuPictures {
		GpuPictures::default()
	}

	/// One frame of `doc` (the project document's JSON) for `picture`: RGBA rows top first.
	pub fn draw_one(&mut self, doc: &Value, picture: &Picture) -> KernelResult<Vec<u8>> {
		let (list, _report, _lettered) = export_list(doc, picture).map_err(|e| match e {
			Refused::NotFound(m) => KernelError::new(ErrorCode::NotFound, m),
			Refused::Invalid(m) => KernelError::new(ErrorCode::InvalidArgument, m),
		})?;
		let target = Target { width: picture.width, height: picture.height };
		let t = std::time::Instant::now();
		let (pixels, skipped) = with_renderer(|r| {
			let pixels = r.render(&list, target, Output::Color).map_err(|e| KernelError::new(ErrorCode::Io, format!("frame {}: the GPU did not draw it: {}", picture.frame, e.0)))?;
			Ok((pixels, r.skipped.clone()))
		})?;
		self.draw_ms += t.elapsed().as_secs_f64() * 1000.0;
		self.frames += 1;
		for (k, n) in skipped {
			match self.skipped.iter_mut().find(|(s, _)| *s == k) {
				Some(e) => e.1 += n,
				None => self.skipped.push((k, n)),
			}
		}
		Ok(pixels.rgba)
	}
}

/// The view of the picture chain a kernel view names at `frame` (the plan's frame is the kernel's, per frame).
pub fn view_of(view: &PictureView, doc: &Document, frame: u32, width: u32, height: u32) -> KernelResult<View> {
	Ok(match view {
		PictureView::Shot(id) => View::Shot(Some(id.clone())),
		PictureView::ShotAtFrame => View::Shot(None),
		PictureView::Timeline => View::Timeline,
		PictureView::Plan => View::Plan(Some(cc_kernel::plan_frame(doc, frame, width, height)?)),
		PictureView::Camera(c) => View::Camera(cc_viewport::tool_picture::Given { eye: c.eye, quaternion: c.quaternion, fov_deg: c.fov_deg, near: c.near, far: c.far, fade: c.fade.clone(), only: c.only.clone() }),
	})
}

impl Pictures for GpuPictures {
	fn draw(&mut self, doc: &Document, ask: &PictureAsk, take: &mut dyn FnMut(u32, &[u8]) -> KernelResult<()>) -> KernelResult<()> {
		let drawn = (|| {
			for frame in ask.from..=ask.to {
				let view = view_of(&ask.view, doc, frame, ask.width, ask.height)?;
				let rgba = self.draw_one(&doc.root, &Picture { frame, view, width: ask.width, height: ask.height, toon: ask.toon })?;
				take(frame, &rgba)?;
			}
			Ok(())
		})();
		log(&self.info(), ask, &drawn);
		drawn
	}

	fn info(&self) -> Value {
		let mut out = vec![("sign", Value::str(SIGN))];
		DEVICE.with(|d| match &*d.borrow() {
			Some(Ok(r)) => {
				let i = r.gpu.info();
				out.push(("backend", Value::str(i.backend)));
				out.push(("adapter", Value::str(i.name)));
				out.push(("driver", Value::str(i.driver)));
				out.push(("deviceType", Value::str(format!("{:?}", r.gpu.adapter.get_info().device_type))));
			}
			Some(Err(why)) => out.push(("refused", Value::str(why.clone()))),
			None => out.push(("device", Value::str("not opened yet"))),
		});
		out.push(("frames", Value::num(self.frames as f64)));
		out.push(("drawMs", Value::num((self.draw_ms * 10.0).round() / 10.0)));
		out.push(("skipped", Value::Obj(self.skipped.iter().map(|(k, n)| (k.clone(), Value::num(*n as f64))).collect())));
		Value::obj(out)
	}
}

/// Installs the GPU pictures into this thread's kernel (the binary does at start; its tests do the same).
pub fn install() {
	cc_kernel::set_pictures(Some(Box::new(GpuPictures::new())));
}

/// One line into COZYKERNEL_PICTURES_LOG (when set): the renderer, the range asked and how it ended.
pub fn log(info: &Value, ask: &PictureAsk, drawn: &KernelResult<()>) {
	let Some(path) = std::env::var_os("COZYKERNEL_PICTURES_LOG") else { return };
	let line = Value::obj(vec![
		("renderer", info.clone()),
		("from", Value::num(ask.from as f64)),
		("to", Value::num(ask.to as f64)),
		("width", Value::num(ask.width as f64)),
		("height", Value::num(ask.height as f64)),
		("toon", Value::Bool(ask.toon)),
		(
			"tool",
			match ask.view {
				PictureView::Plan => Value::str(PLAN_SIGN),
				PictureView::Camera(_) => Value::str(CAMERA_SIGN),
				_ => Value::Null,
			},
		),
		("error", drawn.as_ref().err().map_or(Value::Null, |e| e.to_value())),
	]);
	use std::io::Write;
	if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
		let _ = writeln!(f, "{}", line.to_json());
	}
}
