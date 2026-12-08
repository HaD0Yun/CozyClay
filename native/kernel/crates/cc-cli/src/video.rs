//! `cozykernel video`: the frames of a view drawn on threads and handed to ffmpeg as raw video through a pipe, in
//! frame order, with no picture file between (cc_render::render_video). ffmpeg is an outside program found on the
//! PATH; the encoding is the one the box harness gives numbered PNG frames: H.264 (libx264, crf 20, preset veryfast)
//! in yuv420p, or MPEG-4 part 2 (q 3) when this ffmpeg lists no libx264 encoder.
//!
//!   cozykernel video <project file> --out <mp4> [--from a --to b] [--view plan|shot|timeline] [--shot s]
//!       [--width w] [--height h] [--threads n] [--fps n]
//!
//! The frames, the view and the defaults are the `frames` command's (640 x 360; --view timeline without a range is
//! the whole timeline the Studio records), except --threads, which defaults to 0 (one thread per core). --fps: 24
//! unless given, 1 to 240. Answers `{ ok, file, frames, width, height, fps, threads, encoder, pipe: "rawvideo rgb24" }`
//! on stdout; a kernel error as the kernel answers it, and an encoder that fails as `{ ok: false, error: { code: "IO" } }`.

use std::io::Read;
use std::process::{Command, Stdio};

use cc_doc::Value;
use cc_kernel::Kernel;

use super::{open_file, usage, Flags};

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

pub fn video_file(flags: &Flags) -> i32 {
	if flags.positional.len() != 2 || !flags.only(&["out", "view", "shot", "from", "to", "width", "height", "threads", "fps"]) {
		return usage();
	}
	let Some(out) = flags.get("out") else { return usage() };
	let numbers = (|| -> Result<_, String> { Ok((whole(flags, "width", 640, 16, 4096)?, whole(flags, "height", 360, 16, 4096)?, whole(flags, "threads", 0, 0, 256)?, whole(flags, "fps", 24, 1, 240)?)) })();
	let (width, height, threads, fps) = match numbers {
		Ok(n) => n,
		Err(message) => return refused("INVALID_ARGUMENT", &message),
	};
	let mut kernel = Kernel::new();
	if let Err(code) = open_file(&mut kernel, &flags.positional[1]) {
		return code;
	}
	let Some(session) = kernel.session("s") else { return refused("NOT_FOUND", "the project did not open") };
	let doc = session.document();
	// the view as the frames command reads it (cc-kernel's view_of): plan, timeline, a shot by script name or id, or
	// the shot that owns each frame
	let view = match (flags.get("view"), flags.get("shot")) {
		(Some("plan"), _) => cc_render::View::Plan,
		(Some("timeline"), _) => cc_render::View::Timeline,
		(None | Some("shot"), Some(shot)) => cc_render::View::Shot(session.record_id(shot)),
		(None | Some("shot"), None) => cc_render::View::ShotAtFrame,
		_ => return refused("INVALID_ARGUMENT", "--view is plan, shot or timeline"),
	};
	let whole_timeline = view == cc_render::View::Timeline;
	let from = match whole(flags, "from", u32::MAX, 0, 28800) {
		Ok(u32::MAX) if whole_timeline => 0,
		Ok(u32::MAX) => return refused("INVALID_ARGUMENT", "--from is the first frame"),
		Ok(n) => n,
		Err(message) => return refused("INVALID_ARGUMENT", &message),
	};
	let to = match whole(flags, "to", u32::MAX, 0, 28800) {
		Ok(u32::MAX) if whole_timeline => cc_render::timeline_frames(doc).saturating_sub(1),
		Ok(u32::MAX) => return refused("INVALID_ARGUMENT", "--to is the last frame"),
		Ok(n) => n,
		Err(message) => return refused("INVALID_ARGUMENT", &message),
	};
	if to < from {
		return refused("INVALID_ARGUMENT", "\"to\" is before \"from\"");
	}
	let Some((name, codec)) = encoder() else { return refused("IO", "ffmpeg did not run: it is not on the PATH") };
	let size = format!("{width}x{height}");
	let (rate, count) = (fps.to_string(), (to - from + 1).to_string());
	let mut args = vec!["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &size, "-framerate", &rate, "-i", "-", "-frames:v", &count, "-pix_fmt", "yuv420p"];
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
	let drawn = {
		let Some(mut pipe) = ffmpeg.stdin.take() else { return refused("IO", "ffmpeg took no input") };
		let drawn = cc_render::render_video(doc, &view, from, to, width, height, threads, &mut pipe);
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
				let used = cc_render::thread_count(threads, frames);
				println!(
					"{}",
					Value::obj(vec![
						("ok", Value::Bool(true)),
						("file", Value::str(out)),
						("frames", Value::num(frames as f64)),
						("width", Value::num(width as f64)),
						("height", Value::num(height as f64)),
						("fps", Value::num(fps as f64)),
						("threads", Value::num(used as f64)),
						("encoder", Value::str(name)),
						("pipe", Value::str("rawvideo rgb24")),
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
