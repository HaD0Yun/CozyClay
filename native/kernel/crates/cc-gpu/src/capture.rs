//! The capture and the video export: frame ranges, rows, frames into a sink.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/offscreen-export.js 245` (normalizeFrameRange, flipRows, frame order; the mp4 muxing and the WebCodecs
//!   encoder are not ported: frames go raw to an outside encoder)
//! - `src/stage-capture.jsx 272` (CaptureRig: camera clone, gizmo layer off, aspect, the capture fog push, which target
//!   a draw goes into)
//!
//! Measured by: module cases offscreen-export.jsonl.
use crate::cases::Inputs;
use crate::frame::{GpuError, Pixels, VideoSink};
use crate::measure::CaseResult;
use cc_doc::json::{fmt_number, Value};

/// `CAPTURE_W`, `CAPTURE_H`: the export's frame size.
pub const CAPTURE_W: u32 = 1920;
pub const CAPTURE_H: u32 = 1080;
/// `MCP_CAPTURE_W`, `MCP_CAPTURE_H`: the agent's capture size.
pub const MCP_CAPTURE_W: u32 = 640;
pub const MCP_CAPTURE_H: u32 = 360;
/// `GIZMO_LAYER` (dualview.jsx): the transform gizmo's layer, disabled on the capture camera.
pub const GIZMO_LAYER: u32 = 5;
/// `WORLD.horizon` of the room scale (world-scale.js): `CAPTURE_FOG_NEAR`, `CAPTURE_FOG_FAR`.
pub const CAPTURE_FOG_ROOM: (f64, f64) = (55.0, 95.0);
/// `WORLD.horizon` of the large scale.
pub const CAPTURE_FOG_LARGE: (f64, f64) = (3300.0, 5700.0);

/// `normalizeFrameRange`: an inclusive range of whole frames `(startFrame, endFrame, frameCount)`, refused with the JS
/// words.
pub fn normalize_frame_range(start: f64, end: f64) -> Result<(u32, u32, u32), String> {
	if !start.is_finite() || !end.is_finite() {
		return Err("Offscreen export needs an inclusive non-negative range of finite frames".into());
	}
	let (s, e) = (crate::passes::js_round(start), crate::passes::js_round(end));
	if s < 0.0 || e < s {
		return Err(format!("Offscreen export needs an inclusive non-negative range, got {}..{}", fmt_number(s), fmt_number(e)));
	}
	Ok((s as u32, e as u32, (e - s + 1.0) as u32))
}

/// The fog range of an exported frame: the haze's own (`scene.userData.stageCapture.fog`, set by stage-sky.jsx) or
/// the room's horizon (`CAPTURE_FOG_NEAR`, `CAPTURE_FOG_FAR`).
pub fn capture_fog(stage_capture_fog: Option<(f64, f64)>) -> (f64, f64) {
	capture_fog_of(stage_capture_fog.map(|f| f.0), stage_capture_fog.map(|f| f.1), CAPTURE_FOG_ROOM)
}

/// As the rig reads it: `fog.near = look?.fog?.near ?? CAPTURE_FOG_NEAR`, the same for far, the horizon of the world
/// scale the page was loaded with.
pub fn capture_fog_of(near: Option<f64>, far: Option<f64>, horizon: (f64, f64)) -> (f64, f64) {
	(near.unwrap_or(horizon.0), far.unwrap_or(horizon.1))
}

/// The capture camera's layers: `cam.layers.disable(GIZMO_LAYER)`.
pub fn capture_layers(camera_layers: u32) -> u32 {
	camera_layers & !(1 << GIZMO_LAYER)
}

/// Which target a capture draws into (`render`): the precise half-float target for a pass that asks for it, the plain
/// sRGB target for the finish look or a pass (an override material), else the canvas-like target (tone mapped and
/// encoded in the material, three's `isXRRenderTarget`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTarget {
	Precise,
	Plain,
	Canvas,
}

pub fn capture_target(precise: bool, finish_look: bool, override_material: bool) -> CaptureTarget {
	if precise {
		CaptureTarget::Precise
	} else if finish_look || override_material {
		CaptureTarget::Plain
	} else {
		CaptureTarget::Canvas
	}
}

/// `flipRows`: WebGL reads rows bottom-up; video frames are top-down.
pub fn flip_rows(source: &[u8], width: u32, height: u32) -> Vec<u8> {
	let stride = width as usize * 4;
	let mut out = vec![0u8; source.len()];
	for row in 0..height as usize {
		let from = (height as usize - 1 - row) * stride;
		out[row * stride..(row + 1) * stride].copy_from_slice(&source[from..from + stride]);
	}
	out
}

/// A sink that writes raw RGBA frames, rows top down, in frame order, to a writer (a file, or an outside encoder's standard input:
/// `-f rawvideo -pix_fmt rgba -s <w>x<h> -r <fps> -i -`).
pub struct RawSink<W: std::io::Write> {
	pub out: W,
	pub width: u32,
	pub height: u32,
	pub fps: f32,
	pub frames: u32,
	pub written: u32,
}

impl<W: std::io::Write> RawSink<W> {
	pub fn new(out: W) -> RawSink<W> {
		RawSink { out, width: 0, height: 0, fps: 0.0, frames: 0, written: 0 }
	}
	/// The encoder input arguments that read this sink's bytes (raw video, RGBA, size, rate, standard input).
	pub fn encoder_input_args(&self) -> Vec<String> {
		["-f", "rawvideo", "-pix_fmt", "rgba", "-s"].iter().map(|s| s.to_string()).chain([format!("{}x{}", self.width, self.height), "-r".into(), format!("{}", self.fps), "-i".into(), "-".into()]).collect()
	}
}

impl<W: std::io::Write> VideoSink for RawSink<W> {
	fn begin(&mut self, width: u32, height: u32, fps: f32, frames: u32) -> Result<(), GpuError> {
		if width == 0 || height == 0 || !(fps > 0.0) {
			return Err(GpuError(format!("a video needs a size and a rate, got {width} x {height} at {fps}")));
		}
		(self.width, self.height, self.fps, self.frames, self.written) = (width, height, fps, frames, 0);
		Ok(())
	}
	fn frame(&mut self, index: u32, pixels: &Pixels) -> Result<(), GpuError> {
		if index != self.written {
			return Err(GpuError(format!("frame {index} out of order (next is {})", self.written)));
		}
		if pixels.width != self.width || pixels.height != self.height || pixels.rgba.len() != (self.width * self.height * 4) as usize {
			return Err(GpuError(format!("frame {index} is {} x {}, the video {} x {}", pixels.width, pixels.height, self.width, self.height)));
		}
		self.out.write_all(&pixels.rgba).map_err(|e| GpuError(e.to_string()))?;
		self.written += 1;
		Ok(())
	}
	fn end(&mut self) -> Result<(), GpuError> {
		if self.written != self.frames {
			return Err(GpuError(format!("{} frames written of {}", self.written, self.frames)));
		}
		self.out.flush().map_err(|e| GpuError(e.to_string()))
	}
}

/// The module against the JS original's records: every call of offscreen-export.js the module cases hold.
pub fn check(inputs: &Inputs) -> Vec<CaseResult> {
	let cases = match inputs.module_cases("offscreen-export") {
		Ok(c) => c,
		Err(e) => return vec![CaseResult::differs("offscreen-export", e)],
	};
	cases
		.iter()
		.enumerate()
		.map(|(i, c)| {
			let name = format!("offscreen-export #{i} {}({})", c.fn_name, c.args.to_json());
			let a = |k: usize| c.args.as_arr().and_then(|x| x.get(k)).map(crate::passes::arg_num).unwrap_or(f64::NAN);
			let got = match c.fn_name.as_str() {
				"normalizeFrameRange" => normalize_frame_range(a(0), a(1)).map(|(s, e, n)| Value::obj(vec![("startFrame", Value::Num(s as f64)), ("endFrame", Value::Num(e as f64)), ("frameCount", Value::Num(n as f64))])),
				f => return CaseResult::differs(name, format!("no port of {f}")),
			};
			match crate::passes::compare(&got, c) {
				None => CaseResult::same(name),
				Some(why) => CaseResult::differs(name, why),
			}
		})
		.collect()
}
