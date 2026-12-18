//! `cozykernel video`: frames drawn on the GPU (the Studio's picture, src/pictures.rs) handed to ffmpeg as raw video through a pipe. The mp4 holds every frame asked, and it
//! decodes to the same pictures as the mp4 ffmpeg makes from the `frames` command's PNG files with the same
//! encoder settings. Refusals answer before ffmpeg starts or remove what it began. Skipped (and said) where ffmpeg
//! does not run.

use std::process::Command;

use cc_doc::json::{self, Value};

const BIN: &str = env!("CARGO_BIN_EXE_cozykernel");

fn fixture(name: &str) -> String {
	format!("{}/../../fixtures/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"))
}

fn scratch(name: &str) -> std::path::PathBuf {
	let dir = std::env::temp_dir().join(format!("cc-cli-video-pipe-{}-{name}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	dir
}

fn ffmpeg() -> bool {
	let ran = Command::new("ffmpeg").arg("-version").output().map(|o| o.status.success()).unwrap_or(false);
	if !ran {
		eprintln!("ffmpeg does not run here: the video pipe is not checked");
	}
	ran
}

fn video(args: &[&str]) -> (i32, Value) {
	let out = Command::new(BIN).arg("video").args(args).output().unwrap();
	let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
	(out.status.code().unwrap_or(-1), json::parse(&text).unwrap_or(Value::Null))
}

/// The decoded frames' checksums, one line a frame.
fn decoded(file: &std::path::Path) -> Vec<String> {
	let out = Command::new("ffmpeg").args(["-loglevel", "error", "-i"]).arg(file).args(["-f", "framemd5", "-"]).output().unwrap();
	String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect()
}

#[test]
fn the_pipe_gives_the_video_the_png_frames_give() {
	if !ffmpeg() {
		return;
	}
	let dir = scratch("same");
	let pipe = dir.join("pipe.mp4");
	let (code, answer) = video(&[&fixture("03-multi-shot"), "--out", pipe.to_str().unwrap(), "--view", "timeline", "--from", "40", "--to", "87", "--width", "160", "--height", "90", "--threads", "3"]);
	assert_eq!(code, 0, "{}", answer.to_json());
	assert_eq!(answer.get("frames").and_then(Value::as_finite), Some(48.0));
	assert_eq!(answer.get("pipe").and_then(Value::as_str), Some("rawvideo rgba"));
	// drawn by the GPU pictures (src/pictures.rs), not by a CPU stand-in
	assert_eq!(answer.path(&["renderer", "sign"]).and_then(Value::as_str), Some(cc_cli::pictures::SIGN), "{}", answer.to_json());
	let encoder = answer.get("encoder").and_then(Value::as_str).unwrap().to_string();
	let frames = dir.join("frames");
	let drawn = Command::new(BIN).args(["frames", &fixture("03-multi-shot"), "--dir", frames.to_str().unwrap(), "--view", "timeline", "--from", "40", "--to", "87", "--width", "160", "--height", "90"]).output().unwrap();
	assert!(drawn.status.success());
	let png = dir.join("png.mp4");
	let codec: &[&str] = if encoder == "libx264" { &["-c:v", "libx264", "-crf", "20", "-preset", "veryfast"] } else { &["-c:v", "mpeg4", "-q:v", "3"] };
	let made = Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-framerate", "24", "-start_number", "40", "-i"]).arg(frames.join("frame-%06d.png")).args(["-frames:v", "48", "-pix_fmt", "yuv420p"]).args(codec).arg(&png).status().unwrap();
	assert!(made.success());
	let (a, b) = (decoded(&pipe), decoded(&png));
	assert_eq!(a.len(), 48);
	assert_eq!(a, b);
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refusals_leave_no_video() {
	let dir = scratch("refused");
	let out = dir.join("x.mp4");
	let out = out.to_str().unwrap();
	let doc = fixture("03-multi-shot");
	assert_eq!(video(&[&doc, "--view", "plan", "--from", "0", "--to", "3"]).0, 2, "no --out");
	assert_eq!(video(&[&doc, "--out", out, "--colour", "red"]).0, 2, "an unknown flag");
	for (args, code) in [
		(vec!["--view", "plan", "--from", "0", "--to", "3", "--width", "15"], "INVALID_ARGUMENT"),
		(vec!["--view", "plan", "--from", "0", "--to", "3", "--fps", "0"], "INVALID_ARGUMENT"),
		(vec!["--view", "plan", "--to", "3"], "INVALID_ARGUMENT"),
		(vec!["--view", "plan", "--from", "4", "--to", "3"], "INVALID_ARGUMENT"),
		(vec!["--view", "sheet", "--from", "0", "--to", "3"], "INVALID_ARGUMENT"),
		(vec!["--view", "plan", "--from", "0", "--to", "28800"], "INVALID_ARGUMENT"),
	] {
		let mut all = vec![doc.as_str(), "--out", out];
		all.extend(args.iter());
		let (exit, answer) = video(&all);
		assert_eq!((exit, answer.path(&["error", "code"]).and_then(Value::as_str)), (1, Some(code)), "{args:?}: {}", answer.to_json());
		assert!(!std::path::Path::new(out).exists(), "{args:?}");
	}
	if ffmpeg() {
		// no shot owns frame 240: the kernel's error, and the part of a video ffmpeg began is removed
		let (exit, answer) = video(&[&doc, "--out", out, "--from", "230", "--to", "250", "--width", "64", "--height", "36", "--threads", "2"]);
		assert_eq!((exit, answer.path(&["error", "code"]).and_then(Value::as_str)), (1, Some("NOT_FOUND")), "{}", answer.to_json());
		assert!(!std::path::Path::new(out).exists());
	}
	let _ = std::fs::remove_dir_all(&dir);
}
