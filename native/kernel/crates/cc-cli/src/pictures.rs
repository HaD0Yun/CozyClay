//! The Studio's pictures for the kernel (PORT-BIND.md, lane bind-video): a document at a frame through cc-view's draw
//! list (cc-viewport picture.rs) drawn by cc-gpu's pass graph on a headless device (Metal on macOS, Vulkan on Linux),
//! read back as RGBA rows top first. The device opens at the first picture asked, once per process. A machine with no
//! GPU adapter, or only a software one, is refused with the cause. A test-only build can opt into a software
//! Vulkan adapter to exercise the same renderer on headless CI runners.
//!
//! The plan is not drawn on the GPU: it is the Studio's plan diagram (cc-viewport tool_picture/plan_diagram.rs), drawn
//! on the CPU from the document's records.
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
/// The word a COZYKERNEL_PICTURES_LOG line carries as `tool` when these pictures drew the plan (the Studio's plan
/// diagram, lane plan), and when they drew through a camera the caller gave: only this file writes them.
pub const PLAN_SIGN: &str = "kernel-plan-diagram";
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
/// is the CPU (except in the test build).
pub fn with_renderer<T>(f: impl FnOnce(&mut GpuRenderer) -> KernelResult<T>) -> KernelResult<T> {
	DEVICE.with(|d| {
		let mut d = d.borrow_mut();
		if d.is_none() {
			cc_viewport::list::bind();
			*d = Some(match cc_gpu::Gpu::headless() {
				#[cfg(not(feature = "test-software-adapter"))]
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
	/// plan diagrams drawn (on the CPU) and their milliseconds
	plans: u64,
	plan_ms: f64,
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

	/// The plans of `doc` (the project document's JSON) at frames `from..=to`: the Studio's plan diagram, RGBA rows top
	/// first, handed to `take` in frame order. Drawn on the CPU, one frame a core at a time (each frame alone: the same
	/// bytes on any number of cores).
	pub fn draw_plans(&mut self, doc: &Value, from: u32, to: u32, width: u32, height: u32, take: &mut dyn FnMut(u32, &[u8]) -> KernelResult<()>) -> KernelResult<()> {
		let one = |frame: u32| -> KernelResult<Vec<u8>> {
			let (canvas, _) = cc_viewport::tool_picture::plan_diagram::document_plan(doc, frame, width, height, false).map_err(|e| match e {
				Refused::NotFound(m) => KernelError::new(ErrorCode::NotFound, m),
				Refused::Invalid(m) => KernelError::new(ErrorCode::InvalidArgument, m),
			})?;
			Ok(canvas.rgba)
		};
		let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as u32;
		let mut frame = from;
		while frame <= to {
			let last = to.min(frame.saturating_add(cores - 1));
			let t = std::time::Instant::now();
			let drawn: Vec<KernelResult<Vec<u8>>> = if last == frame {
				vec![one(frame)]
			} else {
				std::thread::scope(|s| {
					let jobs: Vec<_> = (frame..=last).map(|f| s.spawn(move || one(f))).collect();
					jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err(KernelError::new(ErrorCode::Io, "a plan drawing thread stopped")))).collect()
				})
			};
			self.plan_ms += t.elapsed().as_secs_f64() * 1000.0;
			for (f, rgba) in (frame..=last).zip(drawn) {
				let rgba = rgba?;
				self.plans += 1;
				take(f, &rgba)?;
			}
			if last == u32::MAX {
				break;
			}
			frame = last + 1;
		}
		Ok(())
	}
}

/// The view of the picture chain a kernel view names (the plan is not one: `draw_plan`).
pub fn view_of(view: &PictureView) -> KernelResult<View> {
	Ok(match view {
		PictureView::Shot(id) => View::Shot(Some(id.clone())),
		PictureView::ShotAtFrame => View::Shot(None),
		PictureView::Timeline => View::Timeline,
		PictureView::Plan => return Err(KernelError::new(ErrorCode::InvalidArgument, "the plan is drawn by draw_plan")),
		PictureView::Camera(c) => View::Camera(cc_viewport::tool_picture::Given { eye: c.eye, quaternion: c.quaternion, fov_deg: c.fov_deg, near: c.near, far: c.far, fade: c.fade.clone(), only: c.only.clone() }),
	})
}

impl Pictures for GpuPictures {
	fn draw(&mut self, doc: &Document, ask: &PictureAsk, take: &mut dyn FnMut(u32, &[u8]) -> KernelResult<()>) -> KernelResult<()> {
		let drawn = (|| {
			if ask.view == PictureView::Plan {
				return self.draw_plans(&doc.root, ask.from, ask.to, ask.width, ask.height, take);
			}
			for frame in ask.from..=ask.to {
				let view = view_of(&ask.view)?;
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
		if self.plans > 0 {
			out.push(("plans", Value::obj(vec![("tool", Value::str(PLAN_SIGN)), ("drawnOn", Value::str("CPU")), ("frames", Value::num(self.plans as f64)), ("drawMs", Value::num((self.plan_ms * 10.0).round() / 10.0))])));
		}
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
	let line = log_line(info, ask, drawn);
	use std::io::Write;
	if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
		let _ = writeln!(f, "{}", line.to_json());
	}
}

/// The COZYKERNEL_PICTURES_LOG line of a range: what drew it on the line itself (sign, backend, adapter, driver,
/// device type, or why no device opened), the size, the frames the range drew (none when it ended in an error), the
/// whole renderer record (`renderer`, with the totals of the process) and how it ended.
pub fn log_line(info: &Value, ask: &PictureAsk, drawn: &KernelResult<()>) -> Value {
	let mut fields: Vec<(&str, Value)> = ["sign", "backend", "adapter", "driver", "deviceType", "device", "refused"].into_iter().filter_map(|k| info.get(k).map(|v| (k, v.clone()))).collect();
	fields.push(("frames", if drawn.is_ok() { Value::num(ask.to.saturating_sub(ask.from) as f64 + 1.0) } else { Value::Null }));
	fields.extend(vec![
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
	Value::obj(fields)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_log_line_says_what_drew_it() {
		let info = Value::obj(vec![("sign", Value::str(SIGN)), ("backend", Value::str("Vulkan")), ("adapter", Value::str("a card")), ("driver", Value::str("a driver")), ("deviceType", Value::str("DiscreteGpu")), ("frames", Value::num(0.0))]);
		let ask = PictureAsk { view: PictureView::Timeline, from: 10, to: 57, width: 1920, height: 1080, toon: true };
		let line = log_line(&info, &ask, &Ok(()));
		for (k, v) in [("sign", SIGN), ("backend", "Vulkan"), ("adapter", "a card"), ("driver", "a driver"), ("deviceType", "DiscreteGpu")] {
			assert_eq!(line.get(k).and_then(Value::as_str), Some(v), "{k}");
		}
		assert_eq!(line.get("frames").and_then(Value::as_f64), Some(48.0));
		assert_eq!(line.get("width").and_then(Value::as_f64), Some(1920.0));
		assert_eq!(line.get("height").and_then(Value::as_f64), Some(1080.0));
		// the whole record stays under `renderer`, as the readers of earlier logs find it
		assert_eq!(line.path(&["renderer", "adapter"]).and_then(Value::as_str), Some("a card"));
		assert!(line.get("error").is_some_and(Value::is_null));
		// a range that ended in an error drew no frames it can count; a device that never opened says so
		let refused = Value::obj(vec![("sign", Value::str(SIGN)), ("refused", Value::str("no adapter"))]);
		let line = log_line(&refused, &ask, &Err(KernelError::new(ErrorCode::Unsupported, "no picture: no adapter")));
		assert!(line.get("frames").is_some_and(Value::is_null));
		assert_eq!(line.get("refused").and_then(Value::as_str), Some("no adapter"));
		assert!(line.get("backend").is_none());
		assert!(!line.get("error").is_some_and(Value::is_null));
	}
}
