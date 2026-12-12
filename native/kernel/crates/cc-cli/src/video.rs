//! `cozykernel video`: the frames of a view handed to ffmpeg as raw video through a pipe, in frame order, with no
//! picture file between. A view through a shot camera (a shot, the shot that owns each frame, the whole timeline) is
//! the Studio's picture: each frame's draw list from the document (cc-viewport picture.rs) drawn by cc-gpu's pass
//! graph (`Renderer::render_range` into a `capture::RawSink`, RGBA rows top first); the plan is the Studio's plan
//! diagram of each frame, drawn on the CPU (cc-viewport tool_picture/plan_diagram.rs). ffmpeg is an outside program found on the PATH; the encoding is the one the box harness gives
//! numbered PNG frames: H.264 (libx264, crf 20, preset veryfast) in yuv420p, or MPEG-4 part 2 (q 3) when this ffmpeg
//! lists no libx264 encoder.
//!
//!   cozykernel video <project file> --out <mp4> [--from a --to b] [--view plan|shot|timeline] [--shot s]
//!       [--width w] [--height h] [--threads n] [--fps n] [--toon on|off]
//!
//! The frames, the view and the defaults are the `frames` command's (640 x 360; --view timeline without a range is
//! the whole timeline the Studio records). --threads is accepted for the frames command's sake (the GPU draws the
//! frames in order). --fps: 24 unless given, 1 to 240. Answers `{ ok, file, frames, width, height, fps, encoder,
//! pipe: "rawvideo rgba", renderer }` on stdout; a kernel error as the kernel answers it, and an encoder that fails as
//! `{ ok: false, error: { code: "IO" } }`.

use std::io::{Read, Write};
use std::process::{Command, Stdio};

use cc_doc::{ErrorCode, KernelError, Value};
use cc_gpu::capture::RawSink;
use cc_gpu::frame::{DrawList, FrameSource, GpuError, Renderer, Target};
use cc_kernel::Kernel;
// the exported frame's list: the picture chain's with the lettering of its text cards (export.rs)
use cc_viewport::picture::PictureSource;
use cc_viewport::picture::{Picture, Refused, View};

use super::{open_file, toon_value, usage, Flags};

fn refused(code: &str, message: &str) -> i32 {
	println!("{}", Value::obj(vec![("ok", Value::Bool(false)), ("error", Value::obj(vec![("code", Value::str(code)), ("message", Value::str(message))]))]).to_json());
	1
}

/// A whole number flag in `lo..=hi`, `fallback` when absent; Err with the sentence when it is not one.
fn whole(flags: &Flags, name: &str, fallback: u32, lo: u32, hi: u32) -> Result<u32, String> {
	match flags.get(name) {
		None => Ok(fallback),
		Some(text) => text.parse::<u32>().ok().filter(|n| (lo..=hi).contains(n)).ok_or_else(|| format!("--{name} is a whole number from {lo} to {hi}")),
	}
}

/// The encoder arguments: libx264 when this ffmpeg lists it, else mpeg4. None when ffmpeg does not run.
fn encoder() -> Option<(&'static str, Vec<&'static str>)> {
	let listed = Command::new("ffmpeg").args(["-hide_banner", "-encoders"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
	let text = String::from_utf8_lossy(&listed.stdout);
	if text.lines().any(|l| l.split_whitespace().nth(1) == Some("libx264")) {
		Some(("libx264", vec!["-c:v", "libx264", "-crf", "20", "-preset", "veryfast"]))
	} else {
		Some(("mpeg4", vec!["-c:v", "mpeg4", "-q:v", "3"]))
	}
}

/// Each frame's draw list from the document; the first refusal kept with its kind for the answer.
struct Lists<'a> {
	source: PictureSource<'a>,
	view: View,
	width: u32,
	height: u32,
	toon: bool,
	refusal: Option<KernelError>,
}

impl FrameSource for Lists<'_> {
	fn frame(&mut self, frame: u32) -> Result<DrawList, GpuError> {
		let view = self.view.clone();
		self.source.export(&Picture { frame, view, width: self.width, height: self.height, toon: self.toon }).map(|(list, _, _)| list).map_err(|e| {
			let error = match e {
				Refused::NotFound(m) => KernelError::new(ErrorCode::NotFound, m),
				Refused::Invalid(m) => KernelError::new(ErrorCode::InvalidArgument, m),
			};
			let said = GpuError(error.message.clone());
			self.refusal.get_or_insert(error);
			said
		})
	}
}

pub fn video_file(flags: &Flags) -> i32 {
	if flags.positional.len() != 2 || !flags.only(&["out", "view", "shot", "from", "to", "width", "height", "threads", "fps", "toon"]) {
		return usage();
	}
	let Some(out) = flags.get("out") else { return usage() };
	let numbers = (|| -> Result<_, String> { Ok((whole(flags, "width", 640, 16, 4096)?, whole(flags, "height", 360, 16, 4096)?, whole(flags, "threads", 0, 0, 256)?, whole(flags, "fps", 24, 1, 240)?)) })();
	let (width, height, _threads, fps) = match numbers {
		Ok(n) => n,
		Err(message) => return refused("INVALID_ARGUMENT", &message),
	};
	let toon = match flags.get("toon").map(toon_value) {
		None => true,
		Some(Value::Bool(b)) => b,
		Some(_) => return refused("INVALID_ARGUMENT", "--toon is on or off"),
	};
	let mut kernel = Kernel::new();
	if let Err(code) = open_file(&mut kernel, &flags.positional[1]) {
		return code;
	}
	let Some(session) = kernel.session("s") else { return refused("NOT_FOUND", "the project did not open") };
	let doc = session.document();
	// the view as the frames command reads it (cc-kernel's view_of): plan, timeline, a shot by script name or id, or
	// the shot that owns each frame
	// the plan: the Studio's plan diagram, drawn on the CPU (no picture chain); its frames go through `view` unused
	let plan = flags.get("view") == Some("plan");
	let view = match (flags.get("view"), flags.get("shot")) {
		(Some("plan"), _) => View::Shot(None),
		(Some("timeline"), _) => View::Timeline,
		(None | Some("shot"), Some(shot)) => View::Shot(Some(session.record_id(shot))),
		(None | Some("shot"), None) => View::Shot(None),
		_ => return refused("INVALID_ARGUMENT", "--view is plan, shot or timeline"),
	};
	let whole_timeline = view == View::Timeline;
	let from = match whole(flags, "from", u32::MAX, 0, 28800) {
		Ok(u32::MAX) if whole_timeline => 0,
		Ok(u32::MAX) => return refused("INVALID_ARGUMENT", "--from is the first frame"),
		Ok(n) => n,
		Err(message) => return refused("INVALID_ARGUMENT", &message),
	};
	let to = match whole(flags, "to", u32::MAX, 0, 28800) {
		Ok(u32::MAX) if whole_timeline => cc_kernel::timeline_frames(doc).saturating_sub(1),
		Ok(u32::MAX) => return refused("INVALID_ARGUMENT", "--to is the last frame"),
		Ok(n) => n,
		Err(message) => return refused("INVALID_ARGUMENT", &message),
	};
	if to < from {
		return refused("INVALID_ARGUMENT", "\"to\" is before \"from\"");
	}
	if to - from >= 28800 {
		return refused("INVALID_ARGUMENT", "at most 28800 frames");
	}
	// the device before ffmpeg: a machine without a GPU is refused before any file is begun
	let mut pictures = cc_cli::pictures::GpuPictures::new();
	if !plan {
		if let Err(e) = cc_cli::pictures::with_renderer(|_| Ok(())) {
			return refused(e.code.as_str(), &e.message);
		}
	}
	let Some((name, codec)) = encoder() else { return refused("IO", "ffmpeg did not run: it is not on the PATH") };
	let size = format!("{width}x{height}");
	let (rate, count) = (fps.to_string(), (to - from + 1).to_string());
	let mut args = vec!["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-framerate", &rate, "-i", "-", "-frames:v", &count, "-pix_fmt", "yuv420p"];
	args.extend(codec);
	args.push(out);
	let mut ffmpeg = match Command::new("ffmpeg").args(&args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn() {
		Ok(child) => child,
		Err(e) => return refused("IO", &format!("ffmpeg did not start: {e}")),
	};
	// ffmpeg's error lines are read while the frames go in, so a full pipe never stops it
	let mut errors = ffmpeg.stderr.take();
	let said = std::thread::spawn(move || {
		let mut text = String::new();
		if let Some(e) = errors.as_mut() {
			let _ = e.read_to_string(&mut text);
		}
		text
	});
	// the frames the GPU drew and its milliseconds (render_range's report)
	let mut timing = (0u32, 0f64);
	let drawn: Result<u32, KernelError> = {
		let Some(pipe) = ffmpeg.stdin.take() else { return refused("IO", "ffmpeg took no input") };
		let mut pipe = std::io::BufWriter::with_capacity(1 << 20, pipe);
		let drawn = if plan {
			let t = std::time::Instant::now();
			let drawn = pictures.draw_plans(&doc.root, from, to, width, height, &mut |_, rgba| pipe.write_all(rgba).map_err(|e| KernelError::new(ErrorCode::Io, format!("the encoder stopped taking frames: {e}")))).map(|_| to - from + 1);
			timing = (drawn.as_ref().copied().unwrap_or(0), t.elapsed().as_secs_f64() * 1000.0);
			let ask = cc_kernel::PictureAsk { view: cc_kernel::PictureView::Plan, from, to, width, height, toon };
			cc_cli::pictures::log(&cc_kernel::Pictures::info(&pictures), &ask, &drawn.as_ref().map(|_| ()).map_err(Clone::clone));
			drawn
		} else {
			let mut lists = Lists { source: PictureSource::new(&doc.root), view: view.clone(), width, height, toon, refusal: None };
			let mut sink = RawSink::new(&mut pipe);
			let range = cc_cli::pictures::with_renderer(|r| r.render_range(&mut lists, from, to, fps as f32, Target { width, height }, &mut sink).map_err(|e| KernelError::new(ErrorCode::Io, e.0)));
			let drawn = match (range, lists.refusal) {
				(Ok(report), _) => {
					timing = (report.frames, report.draw_ms);
					Ok(report.frames)
				}
				(Err(_), Some(first)) => Err(first),
				(Err(e), None) => Err(e),
			};
			let ask = cc_kernel::PictureAsk { view: match &view { View::Timeline => cc_kernel::PictureView::Timeline, View::Shot(Some(id)) => cc_kernel::PictureView::Shot(id.clone()), _ => cc_kernel::PictureView::ShotAtFrame }, from, to, width, height, toon };
			cc_cli::pictures::log(&cc_kernel::Pictures::info(&pictures), &ask, &drawn.as_ref().map(|_| ()).map_err(Clone::clone));
			drawn
		};
		drop(pipe);
		drawn
	};
	if drawn.is_err() {
		let _ = ffmpeg.kill();
	}
	let status = ffmpeg.wait();
	let said = said.join().unwrap_or_default();
	let last = said.trim().lines().last().unwrap_or("").to_string();
	match drawn {
		Err(e) => {
			let _ = std::fs::remove_file(out);
			let message = if last.is_empty() { e.message.clone() } else { format!("{} (ffmpeg: {last})", e.message) };
			refused(e.code.as_str(), &message)
		}
		Ok(frames) => match status {
			Ok(s) if s.success() => {
				let renderer = {
					let mut info = cc_kernel::Pictures::info(&pictures);
					info.set("frames", Value::num(timing.0 as f64));
					info.set("drawMs", Value::num((timing.1 * 10.0).round() / 10.0));
					info
				};
				println!(
					"{}",
					Value::obj(vec![
						("ok", Value::Bool(true)),
						("file", Value::str(out)),
						("frames", Value::num(frames as f64)),
						("width", Value::num(width as f64)),
						("height", Value::num(height as f64)),
						("fps", Value::num(fps as f64)),
						("encoder", Value::str(name)),
						("pipe", Value::str("rawvideo rgba")),
						("renderer", renderer),
					])
					.to_json()
				);
				0
			}
			_ => {
				let _ = std::fs::remove_file(out);
				refused("IO", &format!("ffmpeg could not encode the frames: {last}"))
			}
		},
	}
}
