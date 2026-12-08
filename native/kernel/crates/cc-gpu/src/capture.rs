//! The capture and the video export: frame ranges, rows, frames into a sink.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/offscreen-export.js 245 (normalizeFrameRange, flipRows, frame order; the mp4 muxing is not ported: frames go raw to ffmpeg)`
//! - `src/stage-capture.jsx 272 (CaptureRig: camera clone, gizmo layer off, aspect, the capture fog push)`
//!
//! Measured by: module cases offscreen-export.jsonl.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::{GpuError, Pixels, VideoSink};

/// `normalizeFrameRange`: an inclusive range of whole frames, refused with the JS words.
pub fn normalize_frame_range(start: f64, end: f64) -> Result<(u32, u32, u32), String> {
	let _ = (start, end);
	unimplemented!("picture-core: capture::normalize_frame_range")
}

/// The fog range of an exported frame (`CAPTURE_FOG_NEAR` / `FAR`, or the haze's own, `scene.userData.stageCapture`).
pub fn capture_fog(stage_capture_fog: Option<(f64, f64)>) -> (f64, f64) {
	let _ = stage_capture_fog;
	unimplemented!("picture-core: capture::capture_fog")
}

/// A sink that writes raw RGBA frames to a writer (a file, or ffmpeg's stdin: `-f rawvideo -pix_fmt rgba`).
pub struct RawSink<W: std::io::Write> {
	pub out: W,
}

impl<W: std::io::Write> VideoSink for RawSink<W> {
	fn begin(&mut self, width: u32, height: u32, fps: f32, frames: u32) -> Result<(), GpuError> {
		let _ = (width, height, fps, frames);
		unimplemented!("picture-core: capture::RawSink::begin")
	}
	fn frame(&mut self, index: u32, pixels: &Pixels) -> Result<(), GpuError> {
		let _ = (index, pixels);
		unimplemented!("picture-core: capture::RawSink::frame")
	}
	fn end(&mut self) -> Result<(), GpuError> {
		unimplemented!("picture-core: capture::RawSink::end")
	}
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("capture ({} captures)", inputs.captures().len()), "not ported")]
}
