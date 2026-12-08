//! The finish: toon and plain looks over the frame.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-finish.js 268 (FINISH_LOOKS, createFinish: hidden lines, normal prepass, mark pass, the finish shader: lines from depth and normals, ink, saturation)`
//!
//! Measured by: traced captures: calls[0..3] read-backs in, the quad call's read-back out, by the picture measure.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// One finish look (FINISH_LOOKS.toon / .plain) as the frame pass reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishLook {
	pub tone: crate::frame::ToneMapping,
	pub exposure: f32,
	pub line_color: [f32; 3],
	pub line_amount: f32,
	pub line_width: f32,
	pub crease: f32,
	pub own: f32,
	pub occlusion: bool,
	pub saturation: f32,
}

pub fn finish_look(name: &str) -> Option<FinishLook> {
	let _ = name;
	unimplemented!("picture-finish: finish::finish_look")
}

/// The frame pass on the GPU: `color` (the beauty, half float RGBA), `normal` (the prepass, RGBA8), `depth` (the
/// prepass depth, 0..1), `marks` (RGBA8, or none) of `width` x `height`, rows bottom up as read back; answers RGBA8.
pub fn finish_pass(gpu: &crate::Gpu, look: &FinishLook, width: u32, height: u32, near: f32, far: f32, color: &[f32], normal: &[u8], depth: &[f32], marks: Option<&[u8]>) -> Vec<u8> {
	let _ = (gpu, look, width, height, near, far, color, normal, depth, marks);
	unimplemented!("picture-finish: finish::finish_pass")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("finish ({} captures)", inputs.captures().len()), "not ported")]
}
